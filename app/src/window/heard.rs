// SPDX-License-Identifier: GPL-3.0-or-later
//! What a window hears from the programs in its tabs.

use std::rc::Rc;
use std::time::Duration;

use beonux_look::button::Weight;
use beonux_terminal::terminal::{Note, Status};
use gtk::glib;
use gtk::prelude::*;

use super::Window;
use crate::question::Question;
use crate::tab::Tab;
use crate::texts::say;
use crate::view::{Notice, View};

/// From the first thing that a program tells to the picture of it. A program can tell a thousand
/// times a second, and nobody reads so fast.
const ROUND: Duration = Duration::from_millis(100);

impl Window {
    pub(super) fn hear(self: &Rc<Self>, tab: &Tab, view: &View, notice: Notice) {
        self.program.keep_soon();
        match notice {
            Notice::Bell => WidgetExt::display(&self.window).beep(),
            Notice::Ended => self.end(view),
            Notice::Failed(error) => self.say_failure(view, &error),
            Notice::Title => {
                tab.has_new_name.set(true);
                self.show_soon();
            }
            Notice::Note(note) => self.show_note(tab, view, &note),
            Notice::Progress(progress) => {
                tab.take_progress(view, progress);
                self.show_soon();
            }
            Notice::Status(status) => self.take_status(tab, view, status),
            Notice::Chosen(_) => {}
        }
    }

    /// Shows what programs have told, all of it at once.
    fn show_soon(self: &Rc<Self>) {
        if self.is_told.replace(true) {
            return;
        }
        let weak = Rc::downgrade(self);
        glib::timeout_add_local_once(ROUND, move || {
            weak.upgrade().inspect(|window| window.show_told());
        });
    }

    fn show_told(&self) {
        self.is_told.set(false);
        let tabs = self.tabs.borrow().clone();
        for tab in &tabs {
            tab.show_sign();
            if tab.has_new_name.replace(false) {
                self.show_name(tab);
            }
        }
        self.show_list();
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
        self.show_name(tab);
        self.show_list();
    }

    fn show_name(&self, tab: &Tab) {
        let name = tab.rename();
        if self.tab().is_some_and(|seen| seen.number == tab.number) {
            self.window.set_title(Some(&name));
        }
    }

    /// Shows what a program says that it does. That it is done is news for who looks elsewhere.
    fn take_status(self: &Rc<Self>, tab: &Tab, view: &View, status: Option<Status>) {
        tab.take_status(view, status);
        if status == Some(Status::Done) && !view.is_looked_at() {
            tab.mark_news(true);
        }
        self.show_soon();
    }

    /// Shows a notice of a program that nobody looks at.
    fn show_note(self: &Rc<Self>, tab: &Tab, view: &View, note: &Note) {
        if view.is_looked_at() {
            return;
        }
        tab.mark_news(true);
        self.show_soon();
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

    /// Tells once that a program cannot start, and offers a shell in its place. Where files have run out, a window for each of many
    /// would take the last ones, and GTK ends the process then.
    fn say_failure(self: &Rc<Self>, view: &View, error: &str) {
        if self.program.tells(error) {
            return self.close(view);
        }
        let question = Question {
            text: &say("This program cannot start."),
            detail: &say(error),
            other: Some((&say("Open a shell"), Weight::Plain)),
            main: &say("Close"),
        };
        let (weak, view) = (Rc::downgrade(self), view.clone());
        let told = question.ask(&self.window, move |wants_shell| {
            let Some(window) = weak.upgrade() else { return };
            if wants_shell {
                view.start_instead(window.program.other_shell(&view));
                view.focus_soon();
            } else {
                window.close(&view);
            }
        });
        self.program.note_failure(error, &told);
    }
}
