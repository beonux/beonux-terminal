// SPDX-License-Identifier: MIT OR Apache-2.0
//! What a window hears from the programs in its tabs.

use std::rc::Rc;

use beonux_terminal::terminal::Note;
use gtk::prelude::*;

use super::Window;
use crate::question::Question;
use crate::tab::Tab;
use crate::texts::say;
use crate::view::Notice;

impl Window {
    pub(super) fn hear(self: &Rc<Self>, at: usize, notice: Notice) {
        let Some(tab) = self.tabs.borrow().get(at).cloned() else {
            return;
        };
        match notice {
            Notice::Bell => WidgetExt::display(&self.window).beep(),
            Notice::Ended if tab.view.stays() => {}
            Notice::Ended => self.close(at),
            Notice::Failed(error) => self.say_failure(at, &error),
            Notice::Title => self.rename(at, &tab),
            Notice::Note(note) => self.show_note(&tab, &note),
            Notice::Progress(progress) => tab.show_progress(progress),
            Notice::Chosen(_) => {}
        }
    }

    fn rename(&self, at: usize, tab: &Tab) {
        let name = tab.rename();
        if at == self.seen.get() {
            self.window.set_title(Some(&name));
        }
    }

    /// Shows a notice of a tab that nobody looks at.
    fn show_note(&self, tab: &Tab, note: &Note) {
        if tab.view.is_looked_at() {
            return;
        }
        tab.mark_news(true);
        let app = self.window.application();
        if let Some(app) = app.filter(|_| self.program.settings.borrow().has_notices) {
            tab.teller
                .show(app.upcast_ref(), tab.number, &tab.rename(), note);
        }
    }

    /// Somebody looks at the tab that is shown: its notice is no news any more.
    pub(super) fn see(&self) {
        self.tab().inspect(|tab| self.forget_note(tab));
    }

    pub(super) fn forget_note(&self, tab: &Tab) {
        tab.mark_news(false);
        if let Some(app) = self.window.application() {
            tab.teller.take_away(app.upcast_ref(), tab.number);
        }
    }

    /// Goes to the tab with this number, if it is in this window.
    pub fn go_to(&self, number: u32) {
        let at = self
            .tabs
            .borrow()
            .iter()
            .position(|tab| tab.number == number);
        if let Some(at) = at {
            self.choose(at);
            self.window.present();
        }
    }

    fn say_failure(self: &Rc<Self>, at: usize, error: &str) {
        let question = Question {
            text: &say(&format!("This program cannot start: {error}")),
            detail: "",
            danger: None,
            main: &say("Close"),
        };
        let weak = Rc::downgrade(self);
        question.ask(&self.window, move |_| {
            weak.upgrade().inspect(|window| window.close(at));
        });
    }
}
