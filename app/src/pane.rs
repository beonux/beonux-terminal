// SPDX-License-Identifier: MIT OR Apache-2.0
//! One program in a tab, with what lies over it: the menu of a block, and the search.

use std::cell::Cell;
use std::process::Command;
use std::rc::Rc;

use beonux_look::menu;
use beonux_terminal::settings::Settings;
use beonux_terminal::terminal::Progress;
use gtk::prelude::*;

use crate::search::Search;
use crate::texts::say;
use crate::theme::Palette;
use crate::view::{Notice, View};

/// A program in a tab.
#[derive(Clone, Debug)]
pub struct Pane {
    /// The program.
    pub view: View,
    /// The program, with the menu of a block and the search over it.
    pub page: gtk::Overlay,
    /// How far the program has come.
    pub progress: Rc<Cell<Option<Progress>>>,
    more: gtk::MenuButton,
    search: Search,
}

impl Pane {
    /// Starts this program, as soon as it has a place.
    #[must_use]
    pub fn new(command: Command, palette: Palette, settings: &Settings) -> Self {
        let view = View::new(command, palette, settings.clone());
        let page = gtk::Overlay::builder()
            .child(&view)
            .css_classes(["pane"])
            .build();
        let more = more();
        page.add_overlay(&more);
        let weak = view.downgrade();
        more.popover().inspect(|popover| {
            popover.connect_closed(move |_| {
                weak.upgrade().inspect(View::focus_soon);
            });
        });
        let search = Search::new(&view);
        page.add_overlay(&search.bar);
        Self {
            view,
            page,
            progress: Rc::default(),
            more,
            search,
        }
    }

    /// Calls this when something happens in the program.
    pub fn connect(&self, notice: impl Fn(Notice) + 'static) {
        let (more, page) = (self.more.downgrade(), self.page.downgrade());
        self.view.connect_notice(move |news| {
            if let Notice::Chosen(top) = news {
                if let (Some(more), Some(page)) = (more.upgrade(), page.upgrade()) {
                    place(&more, top, page.height());
                }
            } else {
                notice(news);
            }
        });
    }

    /// Opens the menu of the chosen block.
    pub fn open_menu(&self) {
        if self.more.is_visible() {
            self.more.popup();
        }
    }

    /// Closes the menu of the chosen block.
    pub fn close_menu(&self) {
        self.more.popdown();
    }

    /// Opens the search.
    pub fn find(&self) {
        self.search.open();
    }
}

/// Puts the button of the chosen block at the right of its first line.
fn place(more: &gtk::MenuButton, top: Option<f64>, height: i32) {
    // 44 high, round a line of 21.
    let top = top
        .map(|top| top as i32 - 12)
        .filter(|&top| top > -44 && top < height - 21);
    if let Some(top) = top {
        more.set_margin_top(top.max(0));
    }
    let is_seen = top.is_some();
    if more.is_visible() != is_seen {
        more.set_visible(is_seen);
    }
}

/// The menu of a block, behind three dots.
fn more() -> gtk::MenuButton {
    let names = [say("Copy output"), say("Copy command"), say("Run again")];
    let line = |at: usize, symbol, action| menu::Line {
        symbol,
        name: &names[at],
        keys: "",
        action,
    };
    let more = menu::of(
        &say("Block menu"),
        &[
            line(0, "edit-copy-symbolic", "win.copy"),
            line(1, "utilities-terminal-symbolic", "win.copy-command"),
            line(2, "view-refresh-symbolic", "win.run-again"),
        ],
    );
    more.set_icon_name("view-more-horizontal-symbolic");
    more.set_primary(false);
    more.set_halign(gtk::Align::End);
    more.set_valign(gtk::Align::Start);
    more.set_margin_end(8);
    more.set_visible(false);
    if let Some(popover) = more.popover() {
        popover.set_halign(gtk::Align::End);
    }
    more
}
