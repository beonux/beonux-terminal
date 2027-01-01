// SPDX-License-Identifier: MIT OR Apache-2.0
//! What a person does with the window.

use beonux_terminal::mouse::Button;
use beonux_terminal_app::view::View;
use gtk::gdk::{Key, ModifierType};
use gtk::glib::translate::IntoGlib;
use gtk::prelude::*;

use crate::stage::{save, Stage};

const NONE: ModifierType = ModifierType::empty();

/// Does one of the acts of a window.
pub fn act(stage: &Stage, name: &str) {
    stage
        .window
        .window
        .lookup_action(name)
        .expect(name)
        .activate(None);
}

fn press(view: &View, key: Key, state: ModifierType) {
    let _ = view.press(None, key, state);
}

/// The place of the first letter of a text on the screen, a little inside of it.
fn point(stage: &Stage, text: &str) -> (f64, f64) {
    stage.settle();
    // The first picture takes longer where the graphics chip has nothing prepared.
    stage.wait(text, |stage| stage.view().place_of(text).is_some());
    stage.view().place_of(text).unwrap()
}

fn copied(stage: &Stage) -> String {
    let found = std::rc::Rc::new(std::cell::RefCell::new(None));
    let own = found.clone();
    stage
        .view()
        .clipboard()
        .read_text_async(gtk::gio::Cancellable::NONE, move |text| {
            *own.borrow_mut() = Some(text.ok().flatten().map(|text| text.to_string()));
        });
    stage.wait("clipboard", |_| found.borrow().is_some());
    let text = found.take().flatten();
    text.unwrap_or_default()
}

pub fn types() {
    let stage = Stage::new("types", "$ ");
    stage.view().paste_text("echo one-two");
    press(&stage.view(), Key::Return, NONE);
    stage.wait("output", |stage| stage.text().contains("\none-two\n"));
    // Save, cut and undo never reach the shell, where Control and S would stop everything.
    let both = ModifierType::CONTROL_MASK | ModifierType::SHIFT_MASK;
    for key in [Key::S, Key::X, Key::Z, Key::A] {
        press(&stage.view(), key, both);
    }
    stage.run("echo alive");
    assert!(stage.text().contains("\nalive\n"));
}

/// The view gives a program a moment to answer a key, so that the next picture has the answer.
pub fn has_the_answer_with_the_key() {
    let stage = Stage::new("answer", "$ ");
    let view = stage.view();
    view.write(b"cat\r".to_vec());
    stage.wait("cat", |_| view.is_busy());
    let answered = (1..=20).filter(|&keys| {
        press(&view, Key::Up, NONE);
        // Nothing has let the window work since the key. The line of a program shows it like this.
        let is_there = stage.text().trim_end().ends_with(&"^[[A".repeat(keys));
        stage.settle();
        is_there
    });
    let answered = answered.count();
    // A busy computer may be late now and then.
    assert!(answered >= 10, "only {answered} of 20 were in time");
}

pub fn stops_with_control() {
    let stage = Stage::new("stops", "$ ");
    stage
        .view()
        .write(b"sh -c 'sleep 0.1; echo going; exec sleep 60'\r".to_vec());
    // Before that, the shell itself would get the signal. The reader collects output for some
    // milliseconds, and a command that seems faster than 10 ms has no time in its note.
    stage.wait("the program", |stage| stage.text().contains("\ngoing\n"));
    assert!(stage.view().is_busy());
    press(&stage.view(), Key::c, ModifierType::CONTROL_MASK);
    stage.wait("a calm tab", |stage| !stage.view().is_busy());
    // The person stopped it: that is no failure.
    let note = |stage: &Stage| {
        let last = |terminal: &beonux_terminal::terminal::Terminal| {
            terminal.blocks().last()?.number.checked_sub(1)
        };
        stage
            .view()
            .note(stage.view().with_terminal(last).flatten()?)
    };
    stage.wait("the note", |stage| note(stage).is_some());
    let (text, has_failed) = note(&stage).expect("a note");
    assert!(text.starts_with("Stopped after ") && !has_failed, "{text}");
    stage.run("sh -c 'sleep 0.1; exit 3'");
    let (text, has_failed) = note(&stage).expect("a note");
    assert!(
        text.starts_with("Failed after ") && text.ends_with("(code 3)") && has_failed,
        "{text}"
    );
}

pub fn marks_and_copies() {
    let stage = Stage::new("marks", "$ ");
    stage.run("echo alpha beta gamma");
    let (view, start) = (stage.view(), point(&stage, "\nalpha"));
    view.button_down(Some(Button::Left), 1, start, 0);
    view.moved(Some(Button::Left), (start.0 + 9.0 * 8.0, start.1), 0);
    view.button_up(Some(Button::Left), (start.0 + 9.0 * 8.0, start.1), 0);
    act(&stage, "copy");
    assert_eq!(copied(&stage), "alpha beta");
    view.button_down(Some(Button::Left), 2, (start.0 + 6.0 * 8.0, start.1), 0);
    view.button_up(Some(Button::Left), (start.0 + 6.0 * 8.0, start.1), 0);
    act(&stage, "copy");
    assert_eq!(copied(&stage), "beta");
    stage.shoot("marked");
}

pub fn chooses_a_block() {
    let stage = Stage::new("chooses", "$ ");
    stage.run("echo first; echo more");
    stage.run("echo second");
    let (view, place) = (stage.view(), point(&stage, "\nmore"));
    view.button_down(Some(Button::Left), 1, place, 0);
    view.button_up(Some(Button::Left), place, 0);
    act(&stage, "copy");
    assert_eq!(copied(&stage), "first\nmore");
    act(&stage, "copy-command");
    assert_eq!(copied(&stage), "echo first; echo more");
    act(&stage, "run-again");
    stage.wait("the same output again", |stage| {
        stage.text().matches("\nfirst\nmore\n").count() == 2
    });
    // Escape lets go of the block, and the shell does not see it: an Escape before a letter
    // would be Alt and that letter there.
    view.button_down(Some(Button::Left), 1, place, 0);
    view.button_up(Some(Button::Left), place, 0);
    act(&stage, "copy");
    press(&view, Key::Escape, NONE);
    act(&stage, "copy-command");
    assert_eq!(
        copied(&stage),
        "first\nmore",
        "no block is chosen, so no command is copied"
    );
    stage.run("echo ok");
    assert!(
        stage.text().contains("\nok\n"),
        "the shell saw Escape, then e"
    );
    // With no block chosen, a program has its Escape.
    press(&view, Key::Escape, NONE);
    stage.run("echo there");
    assert!(
        !stage.text().contains("\nthere\n"),
        "the shell had no Escape"
    );
}

pub fn walks_over_blocks() {
    let stage = Stage::new("walks", "$ ");
    stage.run("echo first");
    stage.run("echo second");
    act(&stage, "block-above");
    act(&stage, "copy-command");
    assert_eq!(copied(&stage), "echo second");
    act(&stage, "block-above");
    act(&stage, "copy-command");
    assert_eq!(copied(&stage), "echo first");
    act(&stage, "block-below");
    act(&stage, "copy");
    assert_eq!(copied(&stage), "second");
}

pub fn finds() {
    let stage = Stage::new("finds", "$ ");
    stage.run("seq 1 300");
    assert!(stage.view().find("17", true, true));
    act(&stage, "copy");
    assert_eq!(copied(&stage), "17");
    stage.settle();
    assert!(
        stage.view().place_of("\n217").is_some(),
        "the last one is shown first"
    );
    assert!(stage.view().find("17", true, false));
    assert!(!stage.view().find("no such text", true, true));
    act(&stage, "find");
    stage.shoot("find");
}

pub fn scrolls_and_returns() {
    let stage = Stage::new("scrolls", "$ ");
    stage.run("seq 1 300");
    act(&stage, "window-up");
    act(&stage, "window-up");
    stage.settle();
    assert!(stage.view().place_of("\n299").is_none());
    // Typing shows the end again.
    press(&stage.view(), Key::Escape, NONE);
    stage.settle();
    assert!(stage.view().place_of("\n299").is_some());
}

pub fn opens_and_closes_tabs() {
    let stage = Stage::new("tabs", "$ ");
    stage.run("mkdir inner; cd inner");
    act(&stage, "new-tab");
    assert_eq!(stage.window.count(), 2);
    let inner = stage.home.join("inner");
    stage.wait("the same folder", |stage| {
        stage.view().folder().as_ref() == Some(&inner)
    });
    act(&stage, "next-tab");
    stage.run("echo in the first tab");
    act(&stage, "previous-tab");
    assert!(!stage.text().contains("in the first tab"));
    act(&stage, "close-tab");
    stage.wait("one tab", |stage| stage.window.count() == 1);
    stage.run("echo still here");
    assert!(stage.text().contains("in the first tab"));
}

pub fn asks_before_it_stops_a_command() {
    let stage = Stage::new("asks", "$ ");
    act(&stage, "new-tab");
    stage.wait("a shell", Stage::has_prompt);
    stage.view().write(b"sleep 60\r".to_vec());
    stage.wait("a busy tab", |stage| stage.view().is_busy());
    act(&stage, "close-tab");
    stage.wait("a question", |_| question().is_some());
    assert_eq!(stage.window.count(), 2, "it waits for an answer");
    let main = question().unwrap().default_widget().unwrap();
    assert!(main.has_css_class("main"), "Return keeps the tab");
    stage.settle();
    save(&question().unwrap(), "question");
    answer("main");
    stage.wait("no question", |_| question().is_none());
    assert_eq!(stage.window.count(), 2, "the tab stays");
    act(&stage, "close-tab");
    stage.wait("a second question", |_| question().is_some());
    escape();
    stage.wait("no question", |_| question().is_none());
    assert_eq!(stage.window.count(), 2, "Escape keeps it too");
    act(&stage, "close-tab");
    stage.wait("a third question", |_| question().is_some());
    answer("danger");
    stage.wait("one tab", |stage| stage.window.count() == 1);
    assert!(question().is_none());
}

/// The window that asks, if there is one.
fn question() -> Option<gtk::Window> {
    let windows = gtk::Window::list_toplevels().into_iter();
    windows
        .filter_map(|window| window.downcast::<gtk::Window>().ok())
        .find(|window| window.has_css_class("question") && window.is_visible())
}

/// Presses Escape in the question.
fn escape() {
    let heard = question().unwrap().observe_controllers();
    let mut keys = (0..heard.n_items())
        .filter_map(|at| heard.item(at).and_downcast::<gtk::EventControllerKey>());
    let is_heard = keys.any(|keys| {
        let given: [&dyn ToValue; 3] = [&Key::Escape.into_glib(), &0_u32, &NONE];
        keys.emit_by_name::<bool>("key-pressed", &given)
    });
    assert!(is_heard);
}

/// Presses the button of the question with this class.
fn answer(class: &str) {
    let row = question().and_then(|window| window.child()?.last_child());
    let mut button = row.and_then(|row| row.first_child());
    while let Some(one) = button {
        if one.has_css_class(class) {
            return one.downcast::<gtk::Button>().unwrap().emit_clicked();
        }
        button = one.next_sibling();
    }
    panic!("no button is {class}");
}

pub fn waits_after_the_end() {
    let stage = Stage::new("held", "$ ");
    stage.view().hold();
    stage.view().write(b"echo last words; exit\r".to_vec());
    stage.wait("the last line", |stage| {
        stage.text().contains("Press a key to close.")
    });
    assert!(stage.text().contains("\nlast words\n"), "{}", stage.text());
    press(&stage.view(), Key::Shift_L, NONE);
    assert!(stage.window.tab().is_some());
    press(&stage.view(), Key::space, NONE);
    stage.wait("the end", |stage| stage.window.tab().is_none());
}

pub fn gives_letters_to_an_editor() {
    let stage = Stage::new("editor", "$ ");
    let show = "stty raw -echo; printf '\\033]1337;SetUserVar=beonux_editor=MQ==\\007ready'; head -c 4 | od -An -c; stty sane\r";
    stage.view().write(show.as_bytes().to_vec());
    stage.wait("the editor", |stage| stage.text().contains("\nready"));
    let both = ModifierType::CONTROL_MASK | ModifierType::SHIFT_MASK;
    act(&stage, "copy");
    act(&stage, "find");
    press(&stage.view(), Key::A, both);
    press(&stage.view(), Key::S, both);
    stage.wait("four letters", |stage| {
        stage.text().contains("003 006 001 023")
    });
}

pub fn reads_its_file_again() {
    // Never the file of a person: only a hidden screen has a folder of its own for it.
    assert!(
        std::env::var_os("BEONUX_HIDDEN").is_some(),
        "no hidden screen"
    );
    let stage = Stage::new("file", "$ ");
    let seen = |stage: &Stage| {
        let look = |terminal: &beonux_terminal::terminal::Terminal| {
            let ground = terminal
                .colours()
                .named(beonux_terminal::colours::Name::Ground);
            (terminal.screen().size().1, ground)
        };
        stage.view().with_terminal(look).unwrap()
    };
    stage.settle();
    let (columns, ground) = seen(&stage);
    let other = if ground[0] < 128 { "light" } else { "dark" };
    let place = beonux_terminal_app::choices::place();
    std::fs::create_dir_all(place.parent().unwrap()).unwrap();
    std::fs::write(&place, format!("letters = 26\ntheme = {other}\nnonsense\n")).unwrap();
    stage.wait("the file", |stage| {
        let now = seen(stage);
        now.0 < columns && now.1 != ground
    });
    std::fs::remove_file(&place).unwrap();
    stage.wait("the usual look", |stage| seen(stage) == (columns, ground));
}

pub fn gives_the_mouse_to_a_program() {
    let stage = Stage::new("mouse", "$ ");
    stage.view().write(
        b"printf '\\033[?1000h\\033[?1006hready'; head -c 9 | od -c; printf '\\033[?1000l'\r"
            .to_vec(),
    );
    stage.wait("the program", |stage| stage.text().contains("\nready"));
    let place = point(&stage, "\nready");
    stage.view().button_down(Some(Button::Left), 1, place, 0);
    stage.view().button_up(Some(Button::Left), place, 0);
    press(&stage.view(), Key::Return, NONE);
    stage.wait("the report", |stage| {
        stage.text().contains("033   [   <   0   ;   1   ;")
    });
}

/// On a screen that is touched, only the prompt opens the keyboard.
pub fn knows_what_a_finger_means() {
    let stage = Stage::new("finger", "$ ");
    // The empty part above the first prompt is no place to write, but a finger may be a little off.
    let prompt = point(&stage, "\n$");
    assert!(stage.view().is_for_program(prompt));
    assert!(stage.view().is_for_program((prompt.0, prompt.1 - 15.0)));
    assert!(!stage.view().is_for_program((prompt.0, prompt.1 / 2.0)));
    assert!(!stage.view().is_for_program((prompt.0, 1.0)));
    stage.run("echo old text");
    let old = point(&stage, "\nold text");
    assert!(!stage.view().is_for_program(old));
    assert!(stage
        .view()
        .is_for_program((old.0, f64::from(stage.view().height()) - 12.0)));
    stage
        .view()
        .write(b"printf '\\033[?1049h\\033[Hfull'; read; printf '\\033[?1049l'\r".to_vec());
    let full = {
        stage.wait("an editor", |stage| stage.text().starts_with("full"));
        point(&stage, "\nfull")
    };
    assert!(stage.view().is_for_program(full));
    stage.view().write(b"\r".to_vec());
}

pub fn marks_with_a_finger() {
    let stage = Stage::new("finger-marks", "$ ");
    stage.run("echo alpha beta gamma");
    let (view, start) = (stage.view(), point(&stage, "\nalpha"));
    let at = |column: f64| (start.0 + column * 8.0, start.1);
    // Resting on a word takes it, and moving on takes the next one whole.
    view.finger_down(at(7.0));
    view.finger_rests(at(7.0));
    view.finger_up(at(7.0));
    act(&stage, "copy");
    assert_eq!(copied(&stage), "beta");
    view.finger_down(at(7.0));
    view.finger_rests(at(7.0));
    view.finger_moved(at(12.0), 0.0);
    view.finger_up(at(12.0));
    act(&stage, "copy");
    assert_eq!(copied(&stage), "beta gamma");
    // A tap marks nothing: it chooses the block, whose output is copied.
    view.finger_down(at(7.0));
    view.finger_up(at(7.0));
    act(&stage, "copy");
    assert_eq!(copied(&stage), "alpha beta gamma");
    // One that moves on scrolls. It does not tap, so the block stays chosen.
    view.finger_down(at(7.0));
    view.finger_moved((start.0, start.1 + 30.0), 30.0);
    view.finger_up((start.0, start.1 + 30.0));
    act(&stage, "copy-command");
    assert_eq!(copied(&stage), "echo alpha beta gamma");
}

pub fn taps_in_a_program() {
    let stage = Stage::new("finger-program", "$ ");
    let program = "printf '\\033[?1000h\\033[?1006hready\\n'; read -rsn 18 told; printf '\\033[?1000l%q\\n' \"$told\"\r";
    stage.view().write(program.as_bytes().to_vec());
    let place = {
        stage.wait("the program", |stage| stage.text().contains("\nready"));
        point(&stage, "\nready")
    };
    // The program hears nothing of a finger that has moved, but all of a tap.
    let aside = (place.0 + 40.0, place.1);
    stage.view().finger_down(place);
    stage.view().finger_moved(aside, 0.0);
    stage.view().finger_up(aside);
    stage.view().finger_down(place);
    stage.view().finger_up(place);
    stage.wait("both halves of a tap", |stage| {
        let text = stage.text();
        text.contains("[<0;1;") && text.contains("M") && text.contains("m'")
    });
}

pub fn types_on_after_a_menu() {
    let stage = Stage::new("menu-focus", "$ ");
    stage.run("echo first");
    let focus = |stage: &Stage| gtk::prelude::GtkWindowExt::focus(&stage.window.window);
    act(&stage, "block-above");
    stage.settle();
    act(&stage, "block-menu");
    stage.wait("the menu", |stage| {
        focus(stage) != Some(stage.view().upcast())
    });
    stage.shoot("menu");
    stage.window.tab().unwrap().pane().close_menu();
    stage.wait("the keyboard", |stage| {
        focus(stage) == Some(stage.view().upcast())
    });
}

/// The keyboard on the screen makes the window smaller between the two halves of a tap.
pub fn taps_while_the_window_changes() {
    let stage = Stage::new("tap-size", "$ ");
    stage.run("echo first");
    stage.run("echo second");
    let (view, place) = (stage.view(), point(&stage, "\nfirst"));
    view.finger_down(place);
    let before = view.height();
    stage.window.tab().unwrap().page.set_margin_bottom(120);
    stage.wait("a smaller view", |stage| stage.view().height() < before);
    stage.settle();
    view.finger_up(place);
    act(&stage, "copy-command");
    assert_eq!(copied(&stage), "echo first");
}

pub fn gives_each_shortcut_one_meaning() {
    let mut taken = std::collections::HashMap::new();
    for (action, keys, _) in beonux_terminal_app::program::SHORTCUTS {
        for name in keys {
            let key = gtk::accelerator_parse(*name).expect(name);
            assert_eq!(taken.insert(key, action), None, "{name} of {action}");
        }
    }
    let control = |key| taken.get(&(key, ModifierType::CONTROL_MASK)).copied();
    // Those of the number pad too, which a shell would take for text and for undo.
    assert_eq!(control(Key::KP_Add), Some("win.larger"));
    assert_eq!(control(Key::KP_Subtract), Some("win.smaller"));
    assert_eq!(control(Key::KP_0), Some("win.usual-size"));
}
