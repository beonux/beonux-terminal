// SPDX-License-Identifier: MIT OR Apache-2.0
//! What the window looks like.

use gtk::gio;
use gtk::prelude::*;

use crate::acts::act;
use crate::stage::Stage;

pub const PROMPT: &str = r"\[\e[36m\]~/recipes\[\e[m\] \[\e[32m\]main\[\e[m\] ";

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

/// The pixels of the page, four bytes for each, and how many bytes a row has.
pub fn pixels(stage: &Stage) -> (Vec<u8>, usize) {
    stage.settle();
    let view = stage.view();
    let (width, height) = (view.width(), view.height());
    let snapshot = gtk::Snapshot::new();
    gtk::WidgetPaintable::new(Some(&view)).snapshot(&snapshot, width.into(), height.into());
    let whole = gtk::graphene::Rect::new(0.0, 0.0, width as f32, height as f32);
    let renderer = stage.window.window.renderer().unwrap();
    let texture = renderer.render_texture(snapshot.to_node().unwrap(), Some(&whole));
    let line = width as usize * 4;
    let mut bytes = vec![0; line * height as usize];
    texture.download(&mut bytes, line);
    (bytes, line)
}

/// How light the pixels of one column of the page are, from the top.
fn column(stage: &Stage, at: usize) -> Vec<u8> {
    let (bytes, line) = pixels(stage);
    bytes.chunks(line).map(|row| row[at * 4 + 1]).collect()
}

/// How dark each line is that crosses this column.
fn lines(column: &[u8]) -> Vec<u32> {
    let darkness = |light: &u8| u32::from(column[0].abs_diff(*light));
    column
        .split(|light| darkness(light) <= 5)
        .map(|line| line.iter().map(darkness).sum())
        .filter(|dark| *dark > 0)
        .collect()
}

/// GTK cut off the upper row of those that hinting makes taller, such as a D of 26 pixels.
pub fn shows_large_letters_whole() {
    dark(false);
    let stage = Stage::new("whole", "");
    for _ in 13..26 {
        gtk::prelude::ActionGroupExt::activate_action(&stage.window.window, "larger", None);
    }
    stage.run("clear; printf '\\033[?25lD\\n'");
    // The middle of the first letter.
    let lines = lines(&column(&stage, 21 + 7));
    let [upper, lower] = lines[..2] else {
        panic!("{lines:?}");
    };
    println!("    {upper} above, {lower} below");
    assert!(upper.abs_diff(lower) * 6 < lower, "{upper} {lower}");
}

/// The list stands beside the shells only where there is room, and the shells get the rest.
pub fn has_a_list_with_the_second_session() {
    let stage = Stage::new("list", "$ ");
    let usual = columns(&stage);
    assert!(stage.list().is_none(), "one session needs no list");
    act(&stage, "new-tab");
    stage.wait("the list", |stage| stage.list().is_some());
    stage.wait("its shell", Stage::has_prompt);
    stage.wait("fewer columns", |stage| columns(stage) < usual);
    act(&stage, "list");
    assert!(stage.list().is_none(), "a person can take it away");
    stage.wait("all columns", |stage| columns(stage) == usual);
    act(&stage, "list");
    assert!(stage.list().is_some());
    stage.wait("a narrow window", |stage| {
        stage.window.window.set_default_size(377, 377);
        stage.window.window.width() == 377
    });
    stage.wait("no list", |stage| stage.list().is_none());
    act(&stage, "list");
    assert!(stage.list().is_some(), "it lies over the shells");
    act(&stage, "list");
    assert!(stage.list().is_none());
    stage.wait("the keyboard in the shell", |stage| stage.view().is_focus());
}

fn columns(stage: &Stage) -> usize {
    stage.settle();
    size(stage).1
}

/// Of more sessions than there is room for, the one in use is in sight.
pub fn rolls_to_the_session_in_use() {
    let stage = Stage::new("rolls", "$ ");
    (0..21).for_each(|_| act(&stage, "new-tab"));
    let is_seen = |stage: &Stage| {
        let (tab, list) = (stage.window.tab().unwrap(), stage.list().unwrap());
        let place = tab.head.compute_bounds(&list).unwrap();
        place.y() >= 44.0 && place.y() + place.height() <= list.height() as f32 + 1.0
    };
    stage.wait("the last one", is_seen);
    act(&stage, "next-tab");
    stage.wait("the first one", is_seen);
    stage.shoot("rolls");
}

/// In a quarter of a small screen the search stays over its own shell, and no button is cut.
pub fn fits_a_quarter_of_a_small_screen() {
    fits("quarter");
}

/// The same for a person who has chosen the largest letters for the desktop.
pub fn fits_with_the_largest_letters() {
    let settings = gtk::Settings::default().unwrap();
    let usual = settings.gtk_xft_dpi();
    // 1.5 times 96 points, in parts of 1024.
    settings.set_gtk_xft_dpi(147_456);
    fits("largest");
    settings.set_gtk_xft_dpi(usual);
}

fn fits(name: &str) {
    let stage = Stage::new(name, "$ ");
    stage.shoot(&format!("{name}-wide"));
    stage.wait("a narrow window", |stage| {
        stage.window.window.set_default_size(302, 372);
        stage.window.window.width() == 302
    });
    let tab = stage.window.tab().unwrap();
    for name in ["find", "shell-beside", "find"] {
        act(&stage, name);
        stage.settle();
    }
    stage.shoot(name);
    for pane in tab.panes() {
        pane.find();
        stage.settle();
        let page = pane.page.width() as f32;
        let place = pane
            .page
            .last_child()
            .and_then(|over| over.last_child())
            .unwrap()
            .compute_bounds(&pane.page)
            .unwrap();
        assert!(place.x() >= 0.0, "{place:?} in {page}");
        assert!(place.x() + place.width() <= page, "{place:?} in {page}");
    }
}

/// The rows and the columns of the screen.
fn size(stage: &Stage) -> (usize, usize) {
    let of = |terminal: &beonux_terminal::terminal::Terminal| terminal.screen().size();
    stage.view().with_terminal(of).unwrap()
}

/// Presses three times, and says which sizes were seen.
///
/// The width of a letter is a whole number of pixels, so a step of one point can leave it alone.
/// Each press must show.
fn sizes_seen(stage: &Stage, act_name: &str) -> Vec<(usize, usize)> {
    let mut seen = vec![size(stage)];
    for last in 0..3 {
        act(stage, act_name);
        stage.wait(act_name, |stage| size(stage).1 != seen[last].1);
        seen.push(size(stage));
    }
    seen
}

pub fn changes_the_size_of_letters() {
    let stage = Stage::new("letters", "$ ");
    // The program starts at the size that the window will most likely have.
    stage.settle();
    let usual = size(&stage);
    // Pango once said that a digit has no width, after another text size.
    assert!(usual.1 < 200, "{usual:?}");
    for (there, back) in [("larger", "smaller"), ("smaller", "larger")] {
        let seen = sizes_seen(&stage, there);
        assert_eq!(seen[0], usual);
        assert_eq!(seen[3].1 < usual.1, there == "larger");
        let mut again = sizes_seen(&stage, back);
        again.reverse();
        assert_eq!(seen, again, "the way back leads through the same sizes");
    }
    act(&stage, "larger");
    act(&stage, "usual-size");
    stage.wait("the usual size", |stage| size(stage) == usual);
}

/// The size that a person chose with a key grows by the same share, and comes back with the desktop.
pub fn grows_with_the_text_size_of_the_desktop() {
    let settings = gtk::Settings::default().unwrap();
    let usual = settings.gtk_xft_dpi();
    let stage = Stage::new("growing", "$ ");
    let change = |stage: &Stage, before: usize, points: i32| {
        settings.set_gtk_xft_dpi(points);
        stage.wait("another text size", |stage| columns(stage) != before);
        stage.settle();
        columns(stage)
    };
    let first = columns(&stage);
    let larger = change(&stage, first, 147_456);
    // 13 and 19.5 pixels: a letter is two thirds as often in a line.
    assert!(
        larger.abs_diff(first * 2 / 3) <= first / 13,
        "{first} {larger}"
    );
    // One step alone may leave a letter as many whole pixels wide at the usual text size.
    for _ in 0..3 {
        act(&stage, "larger");
    }
    stage.wait("a size of its own", |stage| columns(stage) < larger);
    let own = columns(&stage);
    let small = change(&stage, own, 98_304);
    assert!(
        (larger + 1..first).contains(&small),
        "{first} {larger} {own} {small}"
    );
    assert_eq!(change(&stage, small, 147_456), own);
    settings.set_gtk_xft_dpi(usual);
}

/// Under the title of a card no line is cut in half, however high the window is.
pub fn shows_whole_lines_only_at_the_end() {
    let stage = Stage::new("whole", "$ ");
    stage.run("seq 1 300");
    for height in 400..421 {
        stage.wait("another height", |stage| {
            stage.window.window.set_default_size(700, height);
            stage.window.window.height() == height
        });
        stage.settle();
        let places = (1..300).filter_map(|line| stage.view().place_of(&format!("\n{line}")));
        let first = places.map(|(_, top)| top).fold(f64::MAX, f64::min);
        assert!(
            first >= 3.0,
            "half of a line at the top: {first} in {height}"
        );
    }
}
