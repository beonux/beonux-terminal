// SPDX-License-Identifier: MIT OR Apache-2.0
//! The search over the text of a tab.

use beonux_look::button;
use gtk::glib;
use gtk::prelude::*;

use crate::texts::say;
use crate::view::View;

mod fold;

/// An entry and its buttons.
#[derive(Clone, Debug)]
pub struct Search {
    /// All of it, to lay it over the text.
    pub bar: gtk::Box,
    entry: gtk::Entry,
    view: View,
}

impl Search {
    /// A closed search for this view.
    #[must_use]
    pub fn new(view: &View) -> Self {
        let bar = gtk::Box::builder()
            .css_classes(["find"])
            .halign(gtk::Align::End)
            .valign(gtk::Align::Start)
            .visible(false)
            .layout_manager(&fold::Fold::default())
            .build();
        let entry = gtk::Entry::builder()
            .placeholder_text(say("Find"))
            // Shorter in a narrow window.
            .width_chars(3)
            .max_width_chars(21)
            .build();
        bar.append(&entry);
        let made = Self {
            bar,
            entry,
            view: view.clone(),
        };
        made.add_buttons();
        made.connect_entry();
        made
    }

    /// Opens it, with the last text marked.
    pub fn open(&self) {
        self.bar.set_visible(true);
        self.entry.grab_focus();
        self.entry.select_region(0, -1);
    }

    /// Closes it. The place that was found stays marked.
    pub fn close(&self) {
        self.bar.set_visible(false);
        self.view.grab_focus();
    }

    fn add_buttons(&self) {
        self.add_button("go-up-symbolic", "Previous", |search| {
            search.look(true, false)
        });
        self.add_button("go-down-symbolic", "Next", |search| {
            search.look(false, false)
        });
        self.add_button("window-close-symbolic", "Close", Self::close);
    }

    fn add_button(&self, symbol: &str, name: &str, work: impl Fn(&Self) + 'static) {
        let button = button::round(symbol, &say(name));
        let weak = self.weak();
        button.connect_clicked(move |_| {
            weak().inspect(|search| work(search));
        });
        self.bar.append(&button);
    }

    /// Finds this again without keeping it, as its own buttons would.
    fn weak(&self) -> impl Fn() -> Option<Self> + 'static {
        let (bar, entry) = (self.bar.downgrade(), self.entry.downgrade());
        let view = self.view.downgrade();
        move || {
            Some(Self {
                bar: bar.upgrade()?,
                entry: entry.upgrade()?,
                view: view.upgrade()?,
            })
        }
    }

    fn connect_entry(&self) {
        let weak = self.weak();
        self.entry.connect_changed(move |_| {
            weak().inspect(|search| search.look(true, true));
        });
        let weak = self.weak();
        self.entry.connect_activate(move |_| {
            weak().inspect(|search| search.look(true, false));
        });
        let keys = gtk::EventControllerKey::new();
        let weak = self.weak();
        keys.connect_key_pressed(move |_, key, _, _| {
            let is_end = key == gtk::gdk::Key::Escape;
            weak().filter(|_| is_end).inspect(Self::close);
            if is_end {
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
        self.bar.add_controller(keys);
    }

    /// Looks for the text, up from the last place or down, and says when it is not there.
    fn look(&self, is_up: bool, is_new: bool) {
        let text = self.entry.text();
        let is_found = self.view.find(&text, is_up, is_new) || text.is_empty();
        let sign = (!is_found).then_some("dialog-warning-symbolic");
        self.entry.set_secondary_icon_name(sign);
        if !is_found {
            let hint = say("Nothing found");
            self.entry.set_secondary_icon_tooltip_text(Some(&hint));
            self.entry
                .announce(&hint, gtk::AccessibleAnnouncementPriority::Medium);
        }
    }
}
