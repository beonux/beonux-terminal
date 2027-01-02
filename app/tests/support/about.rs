// SPDX-License-Identifier: MIT OR Apache-2.0
//! What the last lines of the menu do.

use gtk::prelude::*;

use beonux_terminal_app::texts::say;

use crate::acts::act;
use crate::pointer::Pointer;
use crate::questions::{escape, question};
use crate::stage::{save, Stage};

/// The window that stands beside the terminal with this title.
fn beside(title: &str) -> Option<gtk::Window> {
    let windows = gtk::Window::list_toplevels().into_iter();
    windows
        .filter_map(|window| window.downcast::<gtk::Window>().ok())
        .find(|window| window.title().is_some_and(|said| said == title) && window.is_visible())
}

/// Opens the first menu in this part of the window.
fn open_menu(part: &gtk::Widget) -> bool {
    if let Some(menu) = part.downcast_ref::<gtk::MenuButton>() {
        menu.popup();
        return true;
    }
    let mut parts = std::iter::successors(part.first_child(), WidgetExt::next_sibling);
    parts.any(|part| open_menu(&part))
}

/// The guide and the window on the app, both inside the program.
pub fn tells_about_itself() {
    let stage = Stage::new("about", "$ ");
    assert!(open_menu(&stage.window.window.clone().upcast()));
    stage.shoot_menus("menu");
    let focus = gtk::prelude::GtkWindowExt::focus(&stage.window.window).unwrap();
    let action = focus.downcast_ref::<gtk::Button>().unwrap().action_name();
    assert_eq!(action.unwrap(), "win.new-tab", "Return must not quit");
    for (name, title) in [
        ("guide", "Terminal User Guide"),
        ("about", "About Terminal"),
    ] {
        let title = &say(title);
        act(&stage, name);
        stage.wait(title, |_| beside(title).is_some());
        let window = beside(title).unwrap();
        stage.settle();
        save(&window, name);
        window.close();
        stage.wait("its end", |_| beside(title).is_none());
    }
}

/// The way out asks where a command still runs, and closes the window where none does.
pub fn leaves_only_when_nothing_is_lost() {
    let stage = Stage::new("leave", "$ ");
    let app = stage.window.window.application().unwrap();
    stage.view().write(b"sleep 60\r".to_vec());
    stage.wait("a command", |stage| stage.view().is_busy());
    app.activate_action("quit", None);
    stage.wait("a question", |_| question().is_some());
    escape();
    stage.wait("no question", |_| question().is_none());
    assert!(stage.window.window.is_visible(), "the command goes on");
    stage.view().write(vec![3]);
    stage.wait("its end", |stage| !stage.view().is_busy());
    app.activate_action("quit", None);
    stage.wait("the way out", |stage| !stage.window.window.is_visible());
}

/// Two presses on a name open the field for it, and one does not.
pub fn renames_with_two_presses() {
    let stage = Stage::new("twice", "$ ");
    act(&stage, "new-tab");
    stage.wait("the list", |stage| stage.list().is_some());
    let pointer = Pointer::over(&stage);
    let tab = stage.window.tab().unwrap();
    let all = stage.window.window.child().unwrap();
    let line = tab.head.compute_bounds(&all).unwrap();
    pointer.go(&stage, 55.0, f64::from(line.y()) + 22.0);
    pointer.press(&stage, true);
    pointer.press(&stage, false);
    std::thread::sleep(std::time::Duration::from_millis(500));
    stage.settle();
    assert!(!tab.naming.is_open(), "one press only chooses");
    pointer.press_twice(&stage);
    stage.wait("the field", |_| tab.naming.is_open());
}
