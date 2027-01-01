// SPDX-License-Identifier: MIT OR Apache-2.0
//! The list of sessions: when it is there, and what lies where.

use gtk::prelude::*;

use crate::acts::{act, copied};
use crate::pointer::Pointer;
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

/// The field for the name of the session in use, while it is open.
fn field(stage: &Stage) -> Option<gtk::Entry> {
    let tab = stage.window.tab().unwrap();
    Some(tab.naming.field.clone()).filter(WidgetExt::is_visible)
}

fn title(stage: &Stage) -> String {
    stage.window.window.title().unwrap_or_default().into()
}

/// The name by hand stays, whatever programs say, until a person takes it away.
pub fn takes_a_name_by_hand() {
    let stage = Stage::new("name", "$ ");
    let view = stage.view();
    act(&stage, "rename");
    assert!(stage.list().is_some(), "also one session has a line then");
    stage.shoot("rename");
    let written = field(&stage).expect("a field");
    written.set_text("Release\u{202e} notes");
    written.emit_activate();
    assert!(field(&stage).is_none());
    assert_eq!(title(&stage), "Release notes");
    stage.wait("the keys in the shell", |_| view.is_focus());
    stage.run("printf '\\e]0;Another\\a'");
    assert_eq!(title(&stage), "Release notes");
    let kept = stage.window.kept().unwrap();
    assert_eq!(kept.tabs[0].name, "Release notes");
    assert_eq!(title(&stage.again(&kept)), "Release notes");
    // Nothing in the field is the way back.
    act(&stage, "rename");
    let written = field(&stage).expect("a field");
    assert_eq!(written.text(), "Release notes");
    written.set_text("");
    written.emit_activate();
    stage.wait("the name of the program", |stage| {
        title(stage) != "Release notes"
    });
}

/// A line that stands under a name that is written stays there, and a click elsewhere keeps the name.
pub fn keeps_a_name_when_another_session_is_chosen() {
    let stage = Stage::new("name-two", "$ ");
    act(&stage, "new-tab");
    stage.wait("its shell", Stage::has_prompt);
    let (view, before) = (stage.view(), stage.window.order());
    act(&stage, "rename");
    field(&stage).expect("a field").set_text("Mine");
    view.write(b"printf '\\e]7501;state=blocked:app=x\\a'; read -r\r".to_vec());
    std::thread::sleep(std::time::Duration::from_millis(200));
    stage.settle();
    assert_eq!(stage.window.order(), before, "no line moves under the name");
    act(&stage, "next-tab");
    act(&stage, "next-tab");
    assert!(field(&stage).is_none());
    assert_eq!(title(&stage), "Mine");
    stage.wait("the top", |stage| stage.window.order()[0] == before[1]);
}

/// The keys and a dragged line do the same. The session in use stays in use.
pub fn moves_a_session_in_the_list() {
    let stage = Stage::new("order", "$ ");
    act(&stage, "new-tab");
    act(&stage, "new-tab");
    stage.settle();
    let order = stage.window.order();
    let &[one, two, three] = order.as_slice() else {
        panic!("{order:?}");
    };
    act(&stage, "session-up");
    assert_eq!(stage.window.order(), [one, three, two]);
    assert_eq!(stage.window.tab().unwrap().number, three);
    act(&stage, "session-up");
    act(&stage, "session-up");
    assert_eq!(stage.window.order(), [three, one, two]);
    act(&stage, "session-down");
    assert_eq!(stage.window.order(), [one, three, two]);
    let drop = |onto: u32, number: u32| {
        let line = stage.window.line(onto).unwrap();
        let all = line.observe_controllers();
        let mut all = (0..all.n_items()).filter_map(|at| all.item(at));
        let target = all.find_map(|one| one.downcast::<gtk::DropTarget>().ok());
        let words: [&dyn gtk::glib::value::ToValue; 3] =
            [&gtk::glib::BoxedValue(number.to_value()), &0.0, &0.0];
        target.unwrap().emit_by_name::<bool>("drop", &words)
    };
    assert!(drop(one, two));
    assert_eq!(stage.window.order(), [two, one, three]);
    assert!(!drop(one, 9999), "a line of another window");
    assert_eq!(stage.window.tab().unwrap().number, three);
    assert_eq!(stage.window.kept().unwrap().seen, 2);
}

/// A true pointer takes a line along, and a click still chooses one.
pub fn is_changed_by_a_pointer() {
    let stage = Stage::new("pointer", "$ ");
    act(&stage, "new-tab");
    act(&stage, "new-tab");
    let pointer = Pointer::over(&stage);
    let order = stage.window.order();
    let all = stage.window.window.child().unwrap();
    let top = |number: u32| {
        let line = stage.window.line(number).unwrap();
        f64::from(line.compute_bounds(&all).unwrap().y()) + 22.0
    };
    pointer.go(&stage, 55.0, top(order[0]));
    pointer.press(&stage, true);
    pointer.press(&stage, false);
    stage.wait("a click", |stage| {
        stage.window.tab().unwrap().number == order[0]
    });
    let far = top(order[2]) - top(order[0]);
    pointer.press(&stage, true);
    pointer.pull(&stage, 0.0, far);
    stage.shoot("dragged");
    pointer.press(&stage, false);
    let wanted = [order[1], order[2], order[0]];
    stage.wait("the new order", |stage| stage.window.order() == wanted);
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

/// Who cannot see the window gets the text of the shell, and hears of what comes after it.
pub fn is_read_by_a_screen_reader() {
    let stage = Stage::new("reader", "$ ");
    stage.wait("the prompt", Stage::has_prompt);
    let view = stage.view();
    stage.wait("its text", |_| view.read().0.contains('$'));
    view.write(b"seq 99; echo last\r".to_vec());
    // The cursor stands behind the next prompt, which comes a moment after the text.
    stage.wait("the new text, and the prompt", |_| {
        let (text, cursor) = view.read();
        text.contains("99\nlast\n") && text.chars().take(cursor).last() == Some(' ')
    });
}

/// Whoever reads old lines goes on reading them when the window gets narrow, and wide again.
pub fn keeps_the_text_in_sight() {
    let stage = Stage::new("in sight", "$ ");
    narrow(&stage, 800);
    let words = "and so many words that it stands on more than one row of the window each time";
    stage.run(&format!(
        "for i in $(seq 1 900); do echo \"line $i of 900 {words}\"; done"
    ));
    let is_seen = |text: &str| stage.view().place_of(text).is_some();
    assert!(stage.view().find("line 300 of", true, true));
    stage.settle();
    for width in [320, 500, 800] {
        narrow(&stage, width);
        assert!(is_seen("line 300 of"), "the found text at {width}");
        act(&stage, "copy");
        assert_eq!(copied(&stage), "line 300 of");
    }
    // Without a mark the line at the top stays. The very first may be cut by the edge.
    stage.view().scroll_to_end();
    act(&stage, "window-up");
    stage.settle();
    let cut = (1..900).find(|line| is_seen(&format!("line {line} of")));
    let first = cut.unwrap() + 1;
    for width in [320, 500, 320, 800] {
        narrow(&stage, width);
        assert!(is_seen(&format!("line {first} of")), "{first} at {width}");
        let above = format!("line {} of", first - 2);
        assert!(!is_seen(&above), "{above} at {width}");
    }
    // At the end the newest lines stay in sight.
    stage.view().scroll_to_end();
    narrow(&stage, 320);
    assert!(is_seen("line 900 of"));
}
