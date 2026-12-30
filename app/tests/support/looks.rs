// SPDX-License-Identifier: MIT OR Apache-2.0
//! What the window looks like.

use gtk::gio;
use gtk::prelude::*;

use beonux_terminal_app::logo::Logo;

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

/// Another desktop has a logo of its own in its icons, which must not stand in our window.
pub fn has_its_own_logo() {
    let stage = Stage::new("logo", "$ ");
    stage.settle();
    let mut waiting: Vec<gtk::Widget> = vec![stage.window.window.clone().upcast()];
    let mut logos = 0;
    while let Some(widget) = waiting.pop() {
        let mut child = widget.first_child();
        while let Some(one) = child {
            child = one.next_sibling();
            waiting.push(one);
        }
        let icon = widget.downcast_ref::<gtk::Image>();
        let name = icon.and_then(gtk::Image::icon_name).unwrap_or_default();
        assert!(!name.starts_with("start-here"), "{name}");
        logos += usize::from(widget.is::<Logo>() && widget.width() > 0);
    }
    assert_eq!(logos, 1);
}
