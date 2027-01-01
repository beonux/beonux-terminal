// SPDX-License-Identifier: MIT OR Apache-2.0
//! The name that a person gives a session, and the field for it in the list.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::gdk::Key;
use gtk::glib;
use gtk::prelude::*;

use crate::texts::say;

/// More signs than this fit into no list.
const LONGEST: usize = 89;

/// The name by hand. While it is empty, a session is named after what its program says.
#[derive(Clone, Debug)]
pub struct Naming {
    /// Where it is written, in the place of the name.
    pub field: gtk::Entry,
    name: Rc<RefCell<String>>,
    is_open: Rc<Cell<bool>>,
}

impl Default for Naming {
    fn default() -> Self {
        let field = gtk::Entry::builder()
            .hexpand(true)
            .visible(false)
            .width_chars(1)
            .max_length(i32::try_from(LONGEST).unwrap_or(i32::MAX))
            .build();
        field.update_property(&[gtk::accessible::Property::Label(&say("Rename"))]);
        Self {
            field,
            name: Rc::default(),
            is_open: Rc::default(),
        }
    }
}

impl Naming {
    /// The name, if a person has given one.
    #[must_use]
    pub fn name(&self) -> Option<String> {
        Some(self.name.borrow().clone()).filter(|name| !name.is_empty())
    }

    /// Takes this name, or none if nothing of it can be seen.
    pub fn set(&self, name: &str) {
        self.name.replace(seen(name));
    }

    /// Whether a person writes in it.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.is_open.get()
    }

    /// Lets a person write the name, which was this one until now.
    pub fn open(&self, now: &str) {
        self.field.set_text(now);
        self.is_open.set(true);
        self.field.set_visible(true);
        self.field.grab_focus();
    }

    /// Calls this when the field closes, and says whether it was by a key. Return and another place of
    /// the keyboard keep the name, and Escape forgets it.
    pub fn connect(&self, closed: impl Fn(bool) + 'static) {
        let closed = Rc::new(closed);
        let (own, tell) = (self.clone(), Rc::clone(&closed));
        self.field
            .connect_activate(move |_| own.close(true, true, &*tell));
        let (own, tell) = (self.clone(), Rc::clone(&closed));
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        keys.connect_key_pressed(move |_, key, _, _| {
            if key != Key::Escape {
                return glib::Propagation::Proceed;
            }
            own.close(false, true, &*tell);
            glib::Propagation::Stop
        });
        self.field.add_controller(keys);
        let own = self.clone();
        let focus = gtk::EventControllerFocus::new();
        focus.connect_leave(move |_| own.close(true, false, &*closed));
        self.field.add_controller(focus);
    }

    fn close(&self, keeps: bool, by_key: bool, closed: &dyn Fn(bool)) {
        // To hide the field takes the keyboard from it, and that would close it once more.
        if !self.is_open.replace(false) {
            return;
        }
        if keeps {
            self.set(&self.field.text());
        }
        self.field.set_visible(false);
        closed(by_key);
    }
}

/// The part of a name that reads as it is written: a file could hold anything.
fn seen(name: &str) -> String {
    let is_shown = |sign: &char| beonux_terminal::terminal::is_shown(*sign);
    let name: String = name.chars().filter(is_shown).collect();
    name.trim().chars().take(LONGEST).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_holds_only_what_can_be_seen() {
        assert_eq!(seen("  Release notes \n"), "Release notes");
        assert_eq!(seen("safe\u{202e}txt"), "safetxt");
        assert_eq!(seen("\u{1b}\u{7}"), "");
        assert_eq!(seen(&"é".repeat(100)).chars().count(), LONGEST);
    }
}
