// SPDX-License-Identifier: MIT OR Apache-2.0
//! The question before a command is stopped.

use gtk::gdk::{Key, ModifierType};
use gtk::glib::translate::IntoGlib;
use gtk::prelude::*;

use crate::acts::act;
use crate::stage::{save, Stage};

const NONE: ModifierType = ModifierType::empty();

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
    has_room_for_its_words(&stage);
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
pub fn question() -> Option<gtk::Window> {
    let windows = gtk::Window::list_toplevels().into_iter();
    windows
        .filter_map(|window| window.downcast::<gtk::Window>().ok())
        .find(|window| window.has_css_class("question") && window.is_visible())
}

/// Presses Escape in the question.
pub fn escape() {
    let heard = question().unwrap().observe_controllers();
    let mut keys = (0..heard.n_items())
        .filter_map(|at| heard.item(at).and_downcast::<gtk::EventControllerKey>());
    let is_heard = keys.any(|keys| {
        let given: [&dyn ToValue; 3] = [&Key::Escape.into_glib(), &0_u32, &NONE];
        keys.emit_by_name::<bool>("key-pressed", &given)
    });
    assert!(is_heard);
}

/// Each button has its words in one line, also where small letters leave room for two.
fn has_room_for_its_words(stage: &Stage) {
    let settings = gtk::Settings::default().unwrap();
    let usual: i32 = settings.property("gtk-xft-dpi");
    for size in [72, 88, 96, 144] {
        settings.set_property("gtk-xft-dpi", size * 1024);
        stage.settle();
        for button in buttons() {
            let label = button.child().and_downcast::<gtk::Label>().unwrap();
            let lines = label.layout().line_count();
            assert_eq!(lines, 1, "{} at {size}", label.text());
        }
    }
    settings.set_property("gtk-xft-dpi", usual);
    stage.settle();
}

/// The buttons of the question.
fn buttons() -> impl Iterator<Item = gtk::Button> {
    let row = question().and_then(|window| window.child()?.last_child());
    let first = row.and_then(|row| row.first_child());
    std::iter::successors(first, WidgetExt::next_sibling).filter_map(|one| one.downcast().ok())
}

/// Presses the button of the question with this class.
pub fn answer(class: &str) {
    let button = buttons().find(|button| button.has_css_class(class));
    button.expect("a button of this class").emit_clicked();
}
