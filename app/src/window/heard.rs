// SPDX-License-Identifier: MIT OR Apache-2.0
//! What a window hears from the programs in its tabs.

use std::rc::Rc;

use beonux_terminal::terminal::{Note, Status};
use gtk::prelude::*;

use super::Window;
use crate::question::Question;
use crate::tab::Tab;
use crate::texts::say;
use crate::view::{Notice, View};

impl Window {
    pub(super) fn hear(self: &Rc<Self>, tab: &Tab, view: &View, notice: Notice) {
        self.program.keep_soon();
        match notice {
            Notice::Bell => WidgetExt::display(&self.window).beep(),
            Notice::Ended => self.end(view),
            Notice::Failed(error) => self.say_failure(view, &error),
            Notice::Title => self.rename(tab),
            Notice::Note(note) => self.show_note(tab, view, &note),
            Notice::Progress(progress) => {
                tab.take_progress(view, progress);
                self.show_list();
            }
            Notice::Status(status) => self.take_status(tab, view, status),
            Notice::Chosen(_) => {}
        }
    }

    fn end(self: &Rc<Self>, view: &View) {
        if view.was_killed() {
            self.program.keeper.wait_for_the_end();
        }
        if !view.stays() {
            self.close(view);
        }
    }

    /// Reads the name of a tab anew, and that of the window with it.
    pub(super) fn rename(&self, tab: &Tab) {
        let name = tab.rename();
        if self.tab().is_some_and(|seen| seen.number == tab.number) {
            self.window.set_title(Some(&name));
        }
        self.show_list();
    }

    /// Shows what a program says that it does. That it is done is news for who looks elsewhere.
    fn take_status(&self, tab: &Tab, view: &View, status: Option<Status>) {
        tab.take_status(view, status);
        if status == Some(Status::Done) && !view.is_looked_at() {
            tab.mark_news(true);
        }
        self.show_list();
    }

    /// Shows a notice of a program that nobody looks at.
    fn show_note(&self, tab: &Tab, view: &View, note: &Note) {
        if view.is_looked_at() {
            return;
        }
        tab.mark_news(true);
        self.show_list();
        let app = self.window.application();
        if let Some(app) = app.filter(|_| self.program.settings.borrow().has_notices) {
            tab.teller
                .show(app.upcast_ref(), tab.number, &tab.rename(), note);
        }
    }

    /// Somebody looks at the tab that is shown: its notice is no news any more, and what is new is
    /// drawn at once, also while the keyboard is in the search field.
    pub fn see(&self) {
        self.tab().inspect(|tab| {
            self.forget_note(tab);
            tab.panes().iter().for_each(|pane| pane.view.draw_soon());
        });
    }

    pub(super) fn forget_note(&self, tab: &Tab) {
        tab.mark_news(false);
        if let Some(app) = self.window.application() {
            tab.teller.take_away(app.upcast_ref(), tab.number);
        }
    }

    /// Goes to the tab with this number, if it is in this window.
    pub fn go_to(self: &Rc<Self>, number: u32) {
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

    /// Tells once that a program cannot start. Where files have run out, a window for each of many
    /// would take the last ones, and GTK ends the process then.
    fn say_failure(self: &Rc<Self>, view: &View, error: &str) {
        if self.program.tells(error) {
            return self.close(view);
        }
        let question = Question {
            text: &say(&format!("This program cannot start: {error}")),
            detail: "",
            danger: None,
            main: &say("Close"),
        };
        let (weak, view) = (Rc::downgrade(self), view.clone());
        let told = question.ask(&self.window, move |_| {
            weak.upgrade().inspect(|window| window.close(&view));
        });
        self.program.note_failure(error, &told);
    }
}
