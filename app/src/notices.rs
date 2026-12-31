// SPDX-License-Identifier: MIT OR Apache-2.0
//! Notices on the desktop, for what a program says while nobody looks at it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use beonux_terminal::terminal::Note;
use gtk::prelude::*;
use gtk::{gio, glib};

/// Goes to the tab that a notice is from.
pub const SHOW: &str = "show-tab";
/// The time between two notices of one tab. Of those that come meanwhile the last one is shown.
const BETWEEN: Duration = Duration::from_secs(1);

/// What shows the notices of one tab.
#[derive(Clone, Debug, Default)]
pub struct Teller(Rc<Kept>);

#[derive(Debug, Default)]
struct Kept {
    shown_at: Cell<Option<Instant>>,
    waiting: RefCell<Option<gio::Notification>>,
}

/// One name for each tab, so that a new notice takes the place of the last one.
fn name(tab: u32) -> String {
    format!("tab-{tab}")
}

/// Many desktops read a notice as HTML. No program may put a picture or a link into it.
fn plain(text: &str) -> String {
    text.replace('<', "‹").replace('>', "›")
}

/// The notice with this title, unless it has its own. A click on it goes to the tab.
fn made(tab: u32, title: &str, note: &Note) -> gio::Notification {
    let has_title = !note.title.is_empty();
    let title = if has_title { &note.title } else { title };
    let notice = gio::Notification::new(&plain(title));
    notice.set_body(Some(&plain(&note.text)));
    notice.set_default_action_and_target_value(&format!("app.{SHOW}"), Some(&tab.to_variant()));
    notice
}

impl Teller {
    /// Shows a notice of this tab, at once or when the last one is old enough.
    pub fn show(&self, app: &gio::Application, tab: u32, title: &str, note: &Note) {
        // Without a name of its own the desktop could not come back to the app.
        if app.application_id().is_none() {
            return;
        }
        let is_first = self
            .0
            .waiting
            .replace(Some(made(tab, title, note)))
            .is_none();
        if !is_first {
            return;
        }
        let ago = self.0.shown_at.get().map(|shown| shown.elapsed());
        let wait = ago.map_or(Duration::ZERO, |ago| BETWEEN.saturating_sub(ago));
        let (own, app) = (self.clone(), app.clone());
        glib::timeout_add_local_once(wait, move || {
            if let Some(notice) = own.0.waiting.take() {
                own.0.shown_at.set(Some(Instant::now()));
                app.send_notification(Some(&name(tab)), &notice);
            }
        });
    }

    /// Takes the notice of this tab away, because somebody has gone there.
    pub fn take_away(&self, app: &gio::Application, tab: u32) {
        self.0.waiting.take();
        if self.0.shown_at.get().is_some() {
            app.withdraw_notification(&name(tab));
        }
    }
}

/// The action behind a click on a notice.
pub fn action(show: impl Fn(u32) + 'static) -> gio::SimpleAction {
    let action = gio::SimpleAction::new(SHOW, Some(glib::VariantTy::UINT32));
    action.connect_activate(move |_, tab| {
        tab.and_then(glib::Variant::get).into_iter().for_each(&show);
    });
    action
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_program_puts_html_into_a_notice() {
        assert_eq!(plain("<img src=x> & done"), "‹img src=x› & done");
    }
}
