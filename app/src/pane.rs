// SPDX-License-Identifier: MIT OR Apache-2.0
//! One program in a tab, with what lies over it: the menu of a block, and the search.

use std::cell::Cell;
use std::rc::Rc;

use beonux_look::menu;
use beonux_terminal::settings::Settings;
use beonux_terminal::terminal::{Progress, Status};
use gtk::prelude::*;

use crate::search::Search;
use crate::sign::Sign;
use crate::start::Start;
use crate::texts::say;
use crate::theme::Palette;
use crate::view::{names, Notice, View};

/// A program in a tab.
#[derive(Clone, Debug)]
pub struct Pane {
    /// The program.
    pub view: View,
    /// The program, with the menu of a block and the search over it.
    pub page: gtk::Box,
    /// How far the program has come.
    pub progress: Rc<Cell<Option<Progress>>>,
    /// What the program says that it does.
    pub status: Rc<Cell<Option<Status>>>,
    /// The line over the program.
    head: gtk::WindowHandle,
    name: gtk::Label,
    place: gtk::Label,
    runs: gtk::Label,
    /// The program, and what lies over it.
    over: gtk::Overlay,
    more: gtk::MenuButton,
    search: Search,
}

impl Pane {
    /// Starts this program, as soon as it has a place.
    #[must_use]
    pub fn new(start: Start, palette: Palette, settings: &Settings) -> Self {
        let view = View::new(start, palette, settings.clone());
        let over = gtk::Overlay::builder().child(&view).build();
        let more = more();
        over.add_overlay(&more);
        let weak = view.downgrade();
        more.popover().inspect(|popover| {
            popover.connect_closed(move |_| {
                weak.upgrade().inspect(View::focus_soon);
            });
        });
        let search = Search::new(&view);
        over.add_overlay(&search.bar);
        let (name, place, runs) = (label("name"), label("place"), label("runs"));
        let head = head(&name, &place, &runs);
        let page = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            // The corners of the card are round, so nothing may be drawn over them.
            .overflow(gtk::Overflow::Hidden)
            .css_classes(["pane"])
            .build();
        page.append(&head);
        page.append(&over);
        Self {
            view,
            page,
            progress: Rc::default(),
            status: Rc::default(),
            head,
            name,
            place,
            runs,
            over,
            more,
            search,
        }
    }

    /// Calls this when something happens in the program.
    pub fn connect(&self, notice: impl Fn(Notice) + 'static) {
        let (more, over) = (self.more.downgrade(), self.over.downgrade());
        self.view.connect_notice(move |news| {
            if let Notice::Chosen(top) = news {
                if let (Some(more), Some(over)) = (more.upgrade(), over.upgrade()) {
                    place(&more, top, over.height());
                }
            } else {
                notice(news);
            }
        });
    }

    /// Shows or hides the line over the program.
    pub fn show_head(&self, is_shown: bool) {
        self.head.set_visible(is_shown);
    }

    /// Says anew what runs here, and where.
    pub fn rename(&self) {
        let title = self.view.title().unwrap_or_else(|| say("Terminal"));
        set(&self.name, &title);
        self.view
            .update_property(&[gtk::accessible::Property::Label(&title)]);
        set(&self.place, &self.place());
        set(&self.runs, &self.view.runs());
        // What has no room would only be dots. A card without a width yet will have one of some size.
        let has_room = |least: i32| self.page.width() == 0 || self.page.width() >= least;
        // A shell at its question is named after its folder already.
        let has_title = self.view.told_title().is_some();
        self.place.set_visible(has_title && has_room(377));
        self.runs
            .set_visible(self.view.has_program() && has_room(233));
    }

    /// The folder, from that of the person on.
    #[must_use]
    pub fn place(&self) -> String {
        let folder = self.view.told_folder().unwrap_or_default();
        let place = match folder.strip_prefix(gtk::glib::home_dir()) {
            Ok(inner) if inner.as_os_str().is_empty() => "~".to_owned(),
            Ok(inner) => format!("~/{}", inner.display()),
            Err(_) => folder.display().to_string(),
        };
        names::clean(&place)
    }

    /// What its program says that it does. `is_new` is whether nobody has seen it.
    #[must_use]
    pub fn sign(&self, is_new: bool) -> Sign {
        Sign::of(self.status.get(), self.progress.get(), is_new)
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

/// Writes a text that has changed. GTK would also draw one anew that has not.
fn set(label: &gtk::Label, text: &str) {
    if label.label() != text {
        label.set_label(text);
    }
}

fn label(class: &str) -> gtk::Label {
    gtk::Label::builder()
        .css_classes([class])
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .valign(gtk::Align::Center)
        .build()
}

/// The line over a program: its name, its folder, and what runs. It moves the window like a bar.
fn head(name: &gtk::Label, place: &gtk::Label, runs: &gtk::Label) -> gtk::WindowHandle {
    // Of a folder the end says most.
    place.set_ellipsize(gtk::pango::EllipsizeMode::Start);
    runs.set_hexpand(true);
    runs.set_halign(gtk::Align::End);
    let line = gtk::Box::builder().css_classes(["head"]).build();
    line.append(name);
    line.append(place);
    line.append(runs);
    gtk::WindowHandle::builder().child(&line).build()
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
