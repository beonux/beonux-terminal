// SPDX-License-Identifier: MIT OR Apache-2.0
//! Views behind other tabs. Nobody sees what their programs write, but some of it is for the window:
//! a title, a bell, a sign. They are all heard in one common round, so that the work does not grow
//! with the number of tabs: a program only asks for a round if none is planned yet.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use gtk::glib;
use gtk::prelude::*;

use super::View;
use crate::budget::Watcher;

/// From the first piece that somebody wrote to the round.
const WAIT: Duration = Duration::from_millis(100);

/// Whether a round is planned.
static IS_PLANNED: AtomicBool = AtomicBool::new(false);

thread_local! {
    static VIEWS: RefCell<Vec<glib::WeakRef<View>>> = const { RefCell::new(Vec::new()) };
}

/// Plans a round, unless there is one. Any thread may ask.
pub fn ask() {
    if !IS_PLANNED.swap(true, Ordering::AcqRel) {
        glib::MainContext::default().invoke(|| {
            glib::timeout_add_local_once(WAIT, hear_all);
        });
    }
}

/// Who writes from now on asks for the next round, so nothing is missed.
fn hear_all() {
    // A swap also sees what the last one who asked had written before.
    IS_PLANNED.swap(false, Ordering::AcqRel);
    let views: Vec<View> = VIEWS.with_borrow_mut(|views| {
        views.retain(|view| view.upgrade().is_some());
        views.iter().filter_map(glib::WeakRef::upgrade).collect()
    });
    views.iter().for_each(View::hear_in_round);
}

impl View {
    /// From now on this view is heard with the others while it is hidden.
    pub(super) fn join_round(&self) {
        VIEWS.with_borrow_mut(|views| views.push(self.downgrade()));
    }

    /// A view may have come to the front since its program asked. Then it is drawn instead.
    fn hear_in_round(&self) {
        if !self.has_untold_news() {
            return;
        }
        if !self.is_mapped() {
            self.take_news(true);
        } else if self.is_up_to_date() {
            self.hear();
        }
    }

    fn has_untold_news(&self) -> bool {
        let is_told = |state: &mut super::state::State| {
            let session = state.session.as_ref();
            session.is_some_and(crate::session::Session::is_told)
        };
        self.with(is_told) == Some(true)
    }

    /// Says whether the view is behind another one. Its program is then read in larger pieces.
    pub(super) fn set_behind(&self, is_behind: bool) {
        self.with(|state| {
            let session = state.session.as_ref();
            session.inspect(|session| {
                session.set_behind(is_behind);
                session.collect_for(if is_behind {
                    Watcher::Elsewhere
                } else {
                    Watcher::Reading
                });
            });
        });
    }
}
