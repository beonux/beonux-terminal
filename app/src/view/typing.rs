// SPDX-License-Identifier: MIT OR Apache-2.0
//! Keys and input methods.

use std::time::Instant;

use beonux_terminal::keys::{bytes, pasted, Key};
use beonux_terminal::layout::Position;
use gtk::glib::Propagation;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, gio};

use super::View;
use crate::input;

pub fn connect(view: &View) {
    let keys = gtk::EventControllerKey::new();
    let method = view.imp().method.clone();
    let weak = view.downgrade();
    keys.connect_key_pressed(move |keys, key, _, state| {
        let Some(view) = weak.upgrade() else {
            return Propagation::Proceed;
        };
        view.press(keys.current_event(), key, state)
    });
    let own = method.clone();
    keys.connect_key_released(move |keys, _, _, _| {
        keys.current_event().inspect(|event| {
            own.filter_keypress(event);
        });
    });
    view.add_controller(keys);
    connect_method(view, &method);
    connect_focus(view, &method);
}

fn connect_method(view: &View, method: &gtk::IMMulticontext) {
    let weak = view.downgrade();
    method.connect_commit(move |_, text| {
        weak.upgrade()
            .inspect(|view| view.send(text.as_bytes().to_vec()));
    });
    let weak = view.downgrade();
    method.connect_preedit_changed(move |method| {
        let (text, _, _) = method.preedit_string();
        if let Some(view) = weak.upgrade() {
            view.with(|state| state.unfinished = text.to_string());
            view.draw_soon();
        }
    });
    let own = method.clone();
    view.connect_realize(move |view| own.set_client_widget(Some(view)));
    let own = method.clone();
    view.connect_unrealize(move |_| own.set_client_widget(gtk::Widget::NONE));
}

fn connect_focus(view: &View, method: &gtk::IMMulticontext) {
    let focus = gtk::EventControllerFocus::new();
    for is_in in [true, false] {
        let (weak, method) = (view.downgrade(), method.clone());
        let change = move |_: &gtk::EventControllerFocus| {
            if is_in {
                method.focus_in();
            } else {
                method.focus_out();
            }
            weak.upgrade().inspect(|view| view.tell_focus(is_in));
        };
        if is_in {
            focus.connect_enter(change);
        } else {
            focus.connect_leave(change);
        }
    }
    view.add_controller(focus);
}

/// Beonux sends Super with these letters as Control and Shift: all, save, cut and undo. They mean
/// something to an editor, but a shell would take them for Control alone.
fn is_kept(key: gdk::Key, state: gdk::ModifierType) -> bool {
    let both = gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK;
    let letter = key.to_unicode().map(|letter| letter.to_ascii_lowercase());
    state.contains(both) && matches!(letter, Some('a' | 's' | 'x' | 'z'))
}

impl View {
    fn tell_focus(&self, is_in: bool) {
        if self.with_terminal(|terminal| terminal.modes().reports_focus) == Some(true) {
            self.write(if is_in {
                b"\x1b[I".to_vec()
            } else {
                b"\x1b[O".to_vec()
            });
        }
        self.draw_soon();
    }

    /// Writes what was typed, and shows the end, where it appears.
    fn send(&self, bytes: Vec<u8>) {
        if bytes.is_empty() {
            return;
        }
        let shows_change = self.with(|state| {
            state.acted_at = Some(Instant::now());
            state.awaits_answer = true;
            let session = state.session.as_ref();
            let is_answered = session.is_some_and(|session| session.ask(bytes));
            let is_marked = state.selection.take().is_some();
            let was_above = std::mem::take(&mut state.position) != Position::default();
            is_answered || is_marked || was_above
        });
        // A picture without the answer would only hold up the one that has it.
        if shows_change == Some(true) {
            self.draw_soon();
        }
    }

    /// Takes the keyboard once GTK has given it back to the button of a menu.
    pub fn focus_soon(&self) {
        let weak = self.downgrade();
        gtk::glib::idle_add_local_once(move || {
            weak.upgrade().inspect(|view| {
                view.grab_focus();
            });
        });
    }

    /// Lets the input method read a key that writes text. Whether it took the key.
    fn is_for_method(&self, event: Option<gdk::Event>, own: Option<Key>) -> bool {
        // An accent that waits for its letter has the next key, whatever it is.
        let is_unfinished = self.with(|state| !state.unfinished.is_empty()) == Some(true);
        if own.is_some() && !is_unfinished {
            return false;
        }
        let method = &self.imp().method;
        let cursor = self.with(|state| state.cursor).flatten();
        cursor.inspect(|cursor| method.set_cursor_location(cursor));
        event.is_some_and(|event| method.filter_keypress(event))
    }

    /// Lets go of the chosen block. Whether there was one: then Escape is not for the shell, which
    /// would take it and the next letter for Alt and that letter. A program that fills the
    /// screen has its Escape always.
    fn lets_go(&self) -> bool {
        let is_shell = self.with_terminal(|terminal| !terminal.is_alternate()) == Some(true);
        let had_one = is_shell && self.with(|state| state.chosen).flatten().is_some();
        if had_one {
            self.choose(None);
        }
        had_one
    }

    /// Does what a key asks. `event` is what an input method reads.
    pub fn press(
        &self,
        event: Option<gdk::Event>,
        key: gdk::Key,
        state: gdk::ModifierType,
    ) -> Propagation {
        if self.ends_with(key) || (is_kept(key, state) && !self.has_editor()) {
            return Propagation::Stop;
        }
        if key == gdk::Key::Escape && self.lets_go() {
            return Propagation::Stop;
        }
        let own = input::key(key, state);
        if self.is_for_method(event, own) {
            return Propagation::Stop;
        }
        let Some(own) = own else {
            return Propagation::Proceed;
        };
        let holding = input::holding(state);
        let bytes = self.with_terminal(|terminal| {
            bytes(own, holding, terminal.modes(), terminal.is_alternate())
        });
        self.send(bytes.unwrap_or_default());
        Propagation::Stop
    }

    /// Writes text as if it were pasted.
    pub fn paste_text(&self, text: &str) {
        let bytes = self.with_terminal(|terminal| pasted(text, terminal.modes()));
        self.send(bytes.unwrap_or_default());
    }

    /// Pastes what was copied, or marked if `is_marked`.
    pub fn paste(&self, is_marked: bool) {
        let clipboard = if is_marked {
            self.primary_clipboard()
        } else {
            self.clipboard()
        };
        let weak = self.downgrade();
        clipboard.read_text_async(gio::Cancellable::NONE, move |text| {
            let text = text.ok().flatten();
            weak.upgrade()
                .zip(text)
                .inspect(|(view, text)| view.paste_text(text));
        });
    }
}
