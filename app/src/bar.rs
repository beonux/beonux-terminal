// SPDX-License-Identifier: GPL-3.0-or-later
//! What stands at the top: the "b" with its menu, and the buttons beside it. It stands over the list,
//! or over the shell while there is no list.

use beonux_look::{button, menu};
use gtk::prelude::*;

use crate::program::SHORTCUTS;
use crate::texts::say;

/// A button that does this.
fn round(symbol: &str, name: &str, action: &str) -> gtk::Button {
    let button = button::round(symbol, &say(name));
    button.set_action_name(Some(action));
    button
}

/// The line over the list, and its buttons at the right.
#[must_use]
pub fn top(menu: &gtk::MenuButton) -> (gtk::WindowHandle, gtk::Box) {
    let line = gtk::Box::builder().css_classes(["top"]).build();
    line.append(menu);
    line.append(&gtk::Box::builder().hexpand(true).build());
    let acts = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    acts.append(&round("edit-find-symbolic", "Find", "win.find"));
    acts.append(&round("list-add-symbolic", "New tab", "win.new-tab"));
    line.append(&acts);
    (gtk::WindowHandle::builder().child(&line).build(), acts)
}

/// The line over the shells while there is no list. Beonux has a control in the middle of the upper
/// edge of every window, 144 wide: no button lies there, also in a quarter of a small screen.
#[derive(Debug)]
pub struct Bar {
    /// All of it.
    pub whole: gtk::WindowHandle,
    own: gtk::Box,
    list: gtk::Button,
    name: gtk::Label,
    place: gtk::Label,
}

impl Bar {
    /// A bar with this menu. A desktop without buttons for its windows gets them here.
    #[must_use]
    pub fn new(menu: &gtk::MenuButton, has_buttons: bool) -> Self {
        let label = |class| {
            gtk::Label::builder()
                .css_classes([class])
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .build()
        };
        let (name, place) = (label("name"), label("place"));
        // Of a folder the end says most.
        place.set_ellipsize(gtk::pango::EllipsizeMode::Start);
        let list = round("view-list-symbolic", "Sessions", "win.list");
        let named = gtk::Box::builder()
            .hexpand(true)
            .halign(gtk::Align::Center)
            .css_classes(["named"])
            .build();
        named.append(&name);
        named.append(&place);
        let own = gtk::Box::builder().hexpand(true).build();
        own.append(menu);
        own.append(&list);
        own.append(&named);
        own.append(&round("edit-find-symbolic", "Find", "win.find"));
        own.append(&round("list-add-symbolic", "New tab", "win.new-tab"));
        let line = gtk::Box::builder().css_classes(["bar"]).build();
        line.append(&own);
        if has_buttons {
            let buttons = gtk::WindowControls::new(gtk::PackType::End);
            buttons.set_hexpand(true);
            buttons.set_halign(gtk::Align::End);
            line.append(&buttons);
        }
        let whole = gtk::WindowHandle::builder().child(&line).build();
        Self {
            whole,
            own,
            list,
            name,
            place,
        }
    }

    /// Shows what is over the shells: nothing of its own beside the list.
    pub fn fit(&self, has_list: bool, has_others: bool, has_buttons: bool) {
        self.own.set_visible(!has_list);
        self.list.set_visible(has_others);
        self.whole.set_visible(!has_list || has_buttons);
    }

    /// Says which session is seen, and where it is.
    pub fn say(&self, name: &str, place: &str) {
        self.name.set_label(name);
        self.place.set_label(place);
        self.place.set_visible(!place.is_empty());
    }

    /// Marks the button of the list, if a session behind it has something for a person.
    pub fn mark(&self, meaning: &str) {
        if meaning.is_empty() {
            self.list.remove_css_class("news");
        } else {
            self.list.add_css_class("news");
        }
        let text = if meaning.is_empty() {
            String::new()
        } else {
            say(meaning)
        };
        self.list
            .update_property(&[gtk::accessible::Property::Description(&text)]);
    }
}

/// The menu of the window, behind the "b", with the keys for each line: what opens something, the
/// guide, the window on the app and the way out. The rest is where it works, and has its keys.
#[must_use]
pub fn main_menu() -> gtk::MenuButton {
    let lines = [
        ("tab-new-symbolic", "New tab", "win.new-tab"),
        ("window-new-symbolic", "New window", "app.new-window"),
        ("view-dual-symbolic", "Shell beside", "win.shell-beside"),
        ("view-paged-symbolic", "Shell below", "win.shell-below"),
        ("help-browser-symbolic", "Terminal User Guide", "win.guide"),
        ("help-about-symbolic", "About Terminal", "win.about"),
        ("application-exit-symbolic", "Quit Terminal", "app.quit"),
    ];
    let texts = lines.map(|(_, name, action)| {
        let keys = SHORTCUTS.iter().find(|(own, _, _)| *own == action);
        (say(name), keys.map_or("", |(_, _, shown)| shown))
    });
    let lines: Vec<menu::Line<'_>> = lines
        .iter()
        .zip(&texts)
        .map(|(&(symbol, _, action), (name, keys))| menu::Line {
            symbol,
            name,
            keys,
            action,
        })
        .collect();
    menu::of(&say("Menu"), &lines)
}
