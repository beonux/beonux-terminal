// SPDX-License-Identifier: MIT OR Apache-2.0
//! What the window looks like.

use gtk::gio;
use gtk::prelude::*;

use crate::stage::Stage;

const PROMPT: &str = r"\[\e[36m\]~/recipes\[\e[m\] \[\e[32m\]main\[\e[m\] ";

/// Changes the setting of the desktop, which only this program sees here.
pub fn dark(is_dark: bool) {
    let settings = gio::Settings::new("org.gnome.desktop.interface");
    settings
        .set_string(
            "color-scheme",
            if is_dark { "prefer-dark" } else { "default" },
        )
        .unwrap();
    let icons = if is_dark { "beonux-dark" } else { "beonux" };
    gtk::Settings::default()
        .unwrap()
        .set_gtk_icon_theme_name(Some(icons));
}

/// The same session as in the drawings that the owner has approved.
pub fn as_drawn() {
    dark(true);
    let stage = Stage::new("drawn", PROMPT);
    let print = "#!/bin/sh\necho Reading bread.md\nprintf '\\033[31mThe printer does not answer.\\033[m Is it switched on?\\n'\nexit 1\n";
    std::fs::write(stage.home.join("print.sh"), print).unwrap();
    stage.run("chmod +x print.sh; mkdir pictures; touch soup.md bread.md; clear");
    stage.run("ls --color");
    stage.run("./print.sh bread.md");
    stage.run("printf '┌──┬──┐  ╭──╮ ╔═╦═╗ ┏━┓\\n│ a│日│  │ok│ ║ ║ ║ ┃ ┃\\n└──┴──┘  ╰──╯ ╚═╩═╝ ┗━┛ ▁▂▃▄▅▆▇█ ░▒▓\\n'");
    stage.run("printf '\\033[1mbold\\033[m \\033[3mslanted\\033[m \\033[4mline\\033[m \\033[4:3mwave\\033[m \\033[9mstruck\\033[m \\033[7minverse\\033[m \\033[2mfaint\\033[m \\033[41mred\\033[m 🙂 e\\u0301 العربية\\n'");
    stage
        .view()
        .write(b"git commit -m \"Less salt in the bread".to_vec());
    stage.shoot("work-dark");
    stage.view().choose_next(true);
    stage.view().choose_next(true);
    stage.view().choose_next(true);
    stage.shoot("block-dark");
    stage
        .window
        .window
        .lookup_action("block-menu")
        .unwrap()
        .activate(None);
    stage.shoot("menu-dark");
    stage.shoot_menus("block-menu-dark");
    gtk::prelude::WidgetExt::activate_action(&stage.window.window, "menu.popup", None).ok();
    stage
        .window
        .window
        .lookup_action("find")
        .unwrap()
        .activate(None);
    dark(false);
    stage.shoot("block-light");
    stage
        .window
        .window
        .lookup_action("new-tab")
        .unwrap()
        .activate(None);
    stage.wait("second tab", |stage| stage.window.count() == 2);
    stage.shoot("tabs");
}

/// How dark the upper and the lower line of the first D on the screen are, in its middle.
fn lines_of_a_letter(stage: &Stage) -> Vec<u32> {
    stage.settle();
    let view = stage.view();
    let (width, height) = (view.width() as usize, view.height() as usize);
    let snapshot = gtk::Snapshot::new();
    gtk::WidgetPaintable::new(Some(&view)).snapshot(&snapshot, width as f64, height as f64);
    let renderer = stage.window.window.renderer().unwrap();
    let whole = gtk::graphene::Rect::new(0.0, 0.0, width as f32, height as f32);
    let texture = renderer.render_texture(snapshot.to_node().unwrap(), Some(&whole));
    let mut bytes = vec![0; width * height * 4];
    texture.download(&mut bytes, width * 4);
    let column = 21 + 7;
    let green = |row: usize| u32::from(bytes[(row * width + column) * 4 + 1]);
    let ground = green(0);
    let mut lines = vec![0];
    for row in 0..height {
        match ground.abs_diff(green(row)) {
            0..=5 if lines.last() == Some(&0) => {}
            0..=5 => lines.push(0),
            dark => *lines.last_mut().unwrap() += dark,
        }
    }
    lines.retain(|dark| *dark > 0);
    lines
}

/// GTK cut off the upper row of those that hinting makes taller, such as a D of 26 pixels.
pub fn shows_large_letters_whole() {
    dark(false);
    let stage = Stage::new("whole", "");
    for _ in 13..26 {
        gtk::prelude::ActionGroupExt::activate_action(&stage.window.window, "larger", None);
    }
    stage.run("clear; printf '\\033[?25lD\\n'");
    let lines = lines_of_a_letter(&stage);
    let [upper, lower] = lines[..2] else {
        panic!("{lines:?}");
    };
    println!("    {upper} above, {lower} below");
    assert!(upper.abs_diff(lower) * 6 < lower, "{upper} {lower}");
}

/// The button that closes the only tab must be reached in a quarter of a small screen too.
pub fn keeps_tabs_whole_in_a_narrow_window() {
    let stage = Stage::new("narrow", "$ ");
    let tab = stage.window.tab().unwrap();
    assert_eq!(tab.head.width(), 144);
    stage.window.window.set_default_size(377, 377);
    stage.wait("a narrow window", |stage| {
        stage.window.window.width() == 377
    });
    stage.settle();
    assert_eq!(tab.head.width(), 95);
    let bar = tab.head.parent().and_then(|bar| bar.parent()).unwrap();
    assert!(bar.width() >= 95, "{}", bar.width());
    stage.window.window.set_default_size(987, 610);
    stage.wait("the usual tab", |_| tab.head.width() == 144);
}
