// SPDX-License-Identifier: MIT OR Apache-2.0
//! What happens when a program has ended, and which keys an editor has for itself.

use std::time::Duration;

use gtk::gdk::{self, ModifierType};
use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

use super::{Notice, View};
use crate::input;
use crate::texts::say;

/// The last words of a program may come after the news of its end.
const LAST_WORDS: Duration = Duration::from_millis(89);

/// Whether a program that was started with `--hold` has ended.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hold {
    /// The tab closes with its program.
    #[default]
    No,
    /// The tab waits for a key after the end.
    Asked,
    /// It waits now.
    Waiting,
}

impl View {
    /// Keeps the text to be read after the program has ended, until a key is pressed.
    pub fn hold(&self) {
        self.imp().hold.set(Hold::Asked);
    }

    /// The program has ended. Whether the tab stays for now.
    pub fn stays(&self) -> bool {
        if self.imp().hold.get() != Hold::Asked {
            return false;
        }
        self.imp().hold.set(Hold::Waiting);
        let weak = self.downgrade();
        glib::timeout_add_local_once(LAST_WORDS, move || {
            weak.upgrade().inspect(Self::say_that_it_ended);
        });
        true
    }

    fn say_that_it_ended(&self) {
        let text = format!("\r\n\x1b[m\x1b[?25l{}", say("Press a key to close."));
        self.with(|state| {
            let session = state.session.as_ref();
            session.inspect(|session| session.terminal().write(text.as_bytes()));
        });
        self.draw_soon();
    }

    /// Closes a tab whose program has ended. Whether this was one, and the key one that counts.
    pub(super) fn ends_with(&self, key: gdk::Key) -> bool {
        let is_real = input::special(key).is_some() || key.to_unicode().is_some();
        let is_over = is_real && self.imp().hold.get() == Hold::Waiting;
        if is_over {
            self.imp().hold.set(Hold::No);
            self.tell(Notice::Ended);
        }
        is_over
    }

    /// Whether an editor runs that wants the letters which Beonux sends for Super.
    pub(super) fn has_editor(&self) -> bool {
        self.with_terminal(|terminal| terminal.modes().has_editor) == Some(true)
    }

    /// Gives a letter with Control and Shift to an editor. Whether there was one.
    pub fn passes(&self, letter: gdk::Key) -> bool {
        let has_editor = self.has_editor();
        if has_editor {
            let held = ModifierType::CONTROL_MASK | ModifierType::SHIFT_MASK;
            let _ = self.press(None, letter, held);
        }
        has_editor
    }
}
