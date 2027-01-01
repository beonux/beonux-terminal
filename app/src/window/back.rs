// SPDX-License-Identifier: MIT OR Apache-2.0
//! Windows that come back after a restart.

use std::rc::Rc;

use beonux_terminal::places::{self, Place};
use gtk::prelude::*;

use super::Window;
use crate::pane::Pane;
use crate::panes;
use crate::start::Start;
use crate::tab::Tab;

impl Window {
    /// Opens a tab as it was. Its shells start when somebody looks at it.
    pub(super) fn bring_back(self: &Rc<Self>, tab: &places::Tab) {
        let name = tab.name.clone();
        let mut found = Vec::new();
        let page = self.build(&tab.place, &mut found);
        let used = found.get(tab.used).or_else(|| found.first());
        let used = used.map(|pane| pane.view.clone());
        let tab = Tab::with(&page, found);
        used.inspect(|used| tab.enter(used));
        tab.naming.set(&name);
        self.add_tab(tab);
    }

    fn build(self: &Rc<Self>, place: &Place, found: &mut Vec<Pane>) -> gtk::Widget {
        match place {
            Place::Shell(shell) => {
                let start = Start {
                    text: shell.text.clone(),
                    ..self.program.shell(Some(shell.folder.clone()))
                };
                let pane = self.pane(start);
                self.connect_pane(&pane);
                found.push(pane.clone());
                pane.page.upcast()
            }
            Place::Divided(divided) => {
                let first = self.build(&divided.first, found);
                let second = self.build(&divided.second, found);
                let paned = panes::halves(&first, &second, divided.is_beside, divided.part);
                paned.upcast()
            }
        }
    }

    /// What comes back of this window, if a shell is in it.
    pub fn kept(&self) -> Option<places::Window> {
        let has_text = self.program.settings.borrow().keeps_text;
        let tabs = self.tabs.borrow();
        let seen = self.tab().map(|tab| tab.number);
        let mut kept = places::Window {
            size: self.window.default_size(),
            seen: 0,
            tabs: Vec::new(),
        };
        for tab in tabs.iter() {
            if Some(tab.number) == seen {
                kept.seen = kept.tabs.len();
            }
            kept.tabs.extend(tab.kept(has_text));
        }
        kept.seen = kept.seen.min(kept.tabs.len().saturating_sub(1));
        (!kept.tabs.is_empty()).then_some(kept)
    }
}
