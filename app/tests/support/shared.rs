// SPDX-License-Identifier: MIT OR Apache-2.0
//! Several shells in one tab.

use std::time::{Duration, Instant};

use beonux_terminal_app::view::View;
use gtk::prelude::*;

use crate::acts::act;
use crate::stage::Stage;

fn views(stage: &Stage) -> Vec<View> {
    let panes = stage.window.tab().unwrap().panes();
    panes.into_iter().map(|pane| pane.view).collect()
}

/// Opens another shell with this action, and waits for it.
fn divide(stage: &Stage, name: &str) -> View {
    stage.settle();
    let count = views(stage).len();
    act(stage, name);
    assert_eq!(views(stage).len(), count + 1);
    stage.wait("a shell", Stage::has_prompt);
    stage.settle();
    stage.view()
}

fn columns(view: &View) -> usize {
    let size = view.with_terminal(|terminal| terminal.screen().size());
    size.expect("a shell").1
}

pub fn shares_a_tab_between_shells() {
    let stage = Stage::new("shared", "$ ");
    stage.run("mkdir inner; cd inner; echo first");
    let first = stage.view();
    let whole = columns(&first);
    let second = divide(&stage, "shell-beside");
    let inner = stage.home.join("inner");
    stage.wait("the same folder", |_| {
        second.folder().as_ref() == Some(&inner)
    });
    assert!(second.is_focus());
    assert!(columns(&first) < whole / 2 && columns(&second) < whole / 2);
    let uneven = (first.width() - second.width()).abs();
    assert!(uneven <= 1, "one half has {uneven} points more");
    let third = divide(&stage, "shell-below");
    stage.shoot("shared");
    // From one to the next.
    act(&stage, "go-up");
    assert!(stage.view() == second && second.is_focus());
    act(&stage, "go-left");
    assert!(stage.view() == first && first.is_focus());
    act(&stage, "go-left");
    assert!(stage.view() == first, "there is nothing further left");
    // The keyboard follows a click, and the tab follows the keyboard.
    third.grab_focus();
    assert!(stage.view() == third);
    // What was there before is still there, and works.
    act(&stage, "go-left");
    stage.run("echo again");
    assert!(stage.text().contains("\nfirst\n") && stage.text().contains("\nagain\n"));
}

/// Writes much in a shell that nobody uses, and comes back to it while its picture is late.
fn come_back(stage: &Stage, shell: &View, leave: impl Fn(), come: impl Fn()) {
    let mut times = Vec::new();
    for round in 0..8 {
        leave();
        shell.write(format!("sleep .5; seq 200000; echo end$(({round}))\r").into_bytes());
        let end = format!("end{round}");
        stage.wait("the end", |_| {
            let has_ended = shell.with_terminal(|terminal| {
                let screen = terminal.screen();
                let mut last = screen.numbers().rev().take(4);
                last.any(|at| screen.line(at).is_some_and(|line| *line.text == *end))
            });
            has_ended == Some(true)
        });
        if shell.is_up_to_date() {
            continue;
        }
        let start = Instant::now();
        come();
        stage.wait("the picture", |_| shell.is_up_to_date());
        times.push(start.elapsed());
    }
    assert!(times.len() > 2, "{times:?}");
    // All together, as one wait for the beat may be short by chance, and one picture slow.
    let usual = times.iter().sum::<Duration>() / times.len() as u32;
    assert!(usual < Duration::from_millis(89), "{times:?}");
}

/// After a large output a shell that nobody uses waits for the common beat. A person who goes there
/// sees the end of it at once, as the keyboard comes with them and that asks for a picture.
pub fn shows_the_end_to_who_comes_back() {
    let stage = Stage::new("return", "$ ");
    let first = stage.view();
    let second = divide(&stage, "shell-beside");
    let leave = || assert!(second.grab_focus());
    come_back(&stage, &first, leave, || act(&stage, "go-left"));
}

/// The same for a window whose search field has the keyboard, and for the shell beside. No window on
/// the hidden screen becomes active, so this calls what the window does then, and not the signal.
pub fn shows_the_end_to_who_searches() {
    let stage = Stage::new("return-search", "$ ");
    let first = stage.view();
    let second = divide(&stage, "shell-beside");
    act(&stage, "find");
    assert!(!first.has_focus() && !second.has_focus());
    for shell in [&first, &second] {
        come_back(&stage, shell, || (), || stage.window.see());
    }
}

pub fn moves_the_border_between_shells() {
    let stage = Stage::new("border", "$ ");
    let first = stage.view();
    let second = divide(&stage, "shell-beside");
    let before = (columns(&first), columns(&second));
    act(&stage, "border-right");
    stage.settle();
    assert!(columns(&first) > before.0 && columns(&second) < before.1);
    for _ in 0..40 {
        act(&stage, "border-left");
    }
    stage.settle();
    assert!(first.width() > 40, "no shell is lost behind the border");
    // There is no room for a half of so little.
    act(&stage, "go-left");
    act(&stage, "shell-beside");
    assert_eq!(views(&stage).len(), 2);
}

pub fn shows_one_shell_alone() {
    let stage = Stage::new("alone", "$ ");
    let whole = columns(&stage.view());
    let first = stage.view();
    let second = divide(&stage, "shell-beside");
    act(&stage, "one-or-all");
    stage.settle();
    assert!(!first.is_mapped() && columns(&second) + 1 >= whole);
    let title = stage.window.window.title().unwrap();
    assert!(title.starts_with("(1 of 2)"), "{title}");
    stage.shoot("alone");
    // Another shell gets half of the usual place, not of the whole tab.
    act(&stage, "shell-below");
    stage.settle();
    let (above, below) = (second.height(), stage.view().height());
    assert!(
        second.is_mapped() && (above - below).abs() <= 5,
        "{above} {below}"
    );
    act(&stage, "close-tab");
    act(&stage, "one-or-all");
    // Going to another one shows all of them.
    act(&stage, "go-left");
    stage.settle();
    assert!(first.is_mapped() && second.is_mapped());
    assert!(stage.view() == first);
}

pub fn closes_one_shell_of_a_tab() {
    let stage = Stage::new("closes", "$ ");
    let whole = columns(&stage.view());
    let first = stage.view();
    divide(&stage, "shell-beside");
    let third = divide(&stage, "shell-below");
    act(&stage, "close-tab");
    assert_eq!(views(&stage).len(), 2);
    assert!(!views(&stage).contains(&third));
    // One that ends by itself makes room too.
    stage.view().write(b"exit\r".to_vec());
    stage.wait("one shell", |stage| views(stage).len() == 1);
    stage.settle();
    assert!(stage.view() == first && first.is_focus());
    assert_eq!(columns(&first), whole);
    stage.run("echo still here");
}

pub fn brings_a_window_back() {
    let stage = Stage::new("back", "$ ");
    stage.run("mkdir inner; cd inner");
    let inner = stage.home.join("inner");
    divide(&stage, "shell-beside");
    act(&stage, "border-left");
    divide(&stage, "shell-below");
    act(&stage, "new-tab");
    stage.wait("a shell", Stage::has_prompt);
    act(&stage, "next-tab");
    act(&stage, "go-up");
    let kept = stage.window.kept().expect("shells");
    assert_eq!((kept.tabs.len(), kept.seen, kept.tabs[0].used), (2, 0, 1));

    let again = stage.again(&kept);
    again.wait("a shell", |stage| stage.view().is_ready());
    again.settle();
    assert_eq!(again.window.kept().as_ref(), Some(&kept), "nothing drifts");
    assert_eq!(views(&again).len(), 3);
    // The other tab has its name, and no shell before somebody looks at it.
    act(&again, "next-tab");
    let waiting = again.view();
    assert_eq!(waiting.title().as_deref(), Some("inner"));
    again.wait("a shell", |_| waiting.is_ready());
    assert_eq!(waiting.folder(), Some(inner));
}
