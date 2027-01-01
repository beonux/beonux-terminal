// SPDX-License-Identifier: MIT OR Apache-2.0
//! The list of sessions: when it is there, and what lies where.

use gtk::prelude::*;

use crate::acts::act;
use crate::stage::{find, Stage};

/// Brings the window to this width.
fn narrow(stage: &Stage, width: i32) {
    stage.wait("this width", |stage| {
        stage.window.window.set_default_size(width, 377);
        stage.window.window.width() == width
    });
    stage.settle();
}

/// Whether a press at this point of the window reaches a button.
fn is_button(stage: &Stage, x: i32, y: i32) -> bool {
    let all = stage.window.window.child().unwrap();
    let hit = all.pick(f64::from(x), f64::from(y), gtk::PickFlags::DEFAULT);
    let button = hit.and_then(|hit| {
        let is_one = hit.is::<gtk::Button>() || hit.is::<gtk::ToggleButton>();
        let own = is_one.then(|| hit.clone());
        own.or_else(|| hit.ancestor(gtk::Button::static_type()))
            .or_else(|| hit.ancestor(gtk::ToggleButton::static_type()))
    });
    button.is_some_and(|button| !button.has_css_class("veil"))
}

/// The desktop has a handle in the middle of the upper edge, 144 wide and for a finger 23 high.
pub fn leaves_the_handle_of_the_desktop_free() {
    let stage = Stage::new("handle", "$ ");
    act(&stage, "new-tab");
    act(&stage, "shell-beside");
    for width in [320, 480, 609, 610, 987, 1280] {
        narrow(&stage, width);
        check_handle(&stage, width);
        act(&stage, "list");
        stage.settle();
        check_handle(&stage, width);
        act(&stage, "list");
        stage.settle();
    }
}

fn check_handle(stage: &Stage, width: i32) {
    for x in (width / 2 - 71..width / 2 + 71).step_by(5) {
        for y in [0, 5, 13, 22] {
            assert!(!is_button(stage, x, y), "a button at {x},{y} of {width}");
        }
    }
}

/// A finger needs 44 points each way, and a line has them.
pub fn has_lines_for_a_finger() {
    let stage = Stage::new("finger-list", "$ ");
    act(&stage, "new-tab");
    stage.settle();
    for number in stage.window.order() {
        let line = stage.window.line(number).unwrap();
        assert!(line.height() >= 44, "{}", line.height());
    }
}

/// A program hears of one new size when the list comes, and not of several.
pub fn tells_a_program_its_new_size_once() {
    let stage = Stage::new("once", "$ ");
    let first = stage.view();
    let program =
        "bash -c 'trap \"echo new size\" WINCH; echo ready; while :; do sleep 0.1; done'\r";
    first.write(program.as_bytes().to_vec());
    stage.wait("the program", |stage| stage.text().contains("\nready"));
    act(&stage, "new-tab");
    stage.wait("the list", |stage| stage.list().is_some());
    act(&stage, "next-tab");
    assert!(stage.view() == first);
    let count = |stage: &Stage| stage.text().matches("\nnew size").count();
    stage.wait("the new size", |stage| count(stage) > 0);
    std::thread::sleep(std::time::Duration::from_millis(300));
    stage.settle();
    assert_eq!(count(&stage), 1, "{}", stage.text());
}

/// Who walks through the list with the keys keeps the place, also when the order changes. Escape
/// gives the keys back to the shell.
pub fn is_walked_through_with_the_keys() {
    let stage = Stage::new("walk", "$ ");
    act(&stage, "new-tab");
    stage.wait("its shell", Stage::has_prompt);
    let (view, number) = (stage.view(), stage.window.tab().unwrap().number);
    act(&stage, "list");
    stage.wait("the keys back", |_| view.is_focus());
    stage.settle();
    act(&stage, "list");
    let line = stage.window.line(number).unwrap();
    stage.wait("the keys in the list", |_| line.focus_child().is_some());
    view.write(b"printf '\\e]7501;state=blocked:app=x\\a'; read -r\r".to_vec());
    stage.wait("the top", |stage| stage.window.order()[0] == number);
    let focus = gtk::prelude::GtkWindowExt::focus(&stage.window.window);
    assert!(
        line.focus_child().is_some(),
        "the keys stay at the line, not at {focus:?}"
    );
    let sign = find(&line, "sign").unwrap();
    let meaning = sign.tooltip_text().unwrap_or_default();
    assert!(
        meaning.contains("Needs you"),
        "no words for the sign: {meaning}"
    );
    act(&stage, "list");
    assert!(stage.list().is_none());
    stage.wait("the keys in the shell", |_| view.is_focus());
}
