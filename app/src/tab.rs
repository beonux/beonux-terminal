// SPDX-License-Identifier: MIT OR Apache-2.0
//! One tab: its button in the bar, and the program with what lies over it.

use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

use beonux_look::menu;
use beonux_terminal::settings::Settings;
use beonux_terminal::terminal::Progress;
use gtk::accessible::Property;
use gtk::prelude::*;

use crate::notices::Teller;
use crate::search::Search;
use crate::texts::say;
use crate::theme::Palette;
use crate::view::{Notice, View};

/// The width of a tab in the bar, a golden step.
const TAB: i32 = 144;
/// The least width: some letters of the name, and room for a finger on the button that closes it.
const NARROWEST: i32 = 89;
/// What else is in the left half of the bar: its edge, the menu, and the button for a new tab.
const BESIDE: i32 = 5 + 44 + 44;

/// How wide each of so many tabs is, in a window of this width. A window that has none yet gets
/// the usual tabs.
#[must_use]
pub fn width(window: i32, count: usize) -> i32 {
    let count = i32::try_from(count).unwrap_or(i32::MAX).max(1);
    let room = if window > 0 {
        window / 2 - BESIDE
    } else {
        i32::MAX
    };
    (room / count).clamp(NARROWEST, TAB)
}

/// A number that no tab has had.
fn next_number() -> u32 {
    static LAST: AtomicU32 = AtomicU32::new(0);
    LAST.fetch_add(1, Ordering::Relaxed)
}

/// A tab of a window.
#[derive(Clone, Debug)]
pub struct Tab {
    /// The program.
    pub view: View,
    /// The program, with the menu of a block and the search over it.
    pub page: gtk::Overlay,
    /// Its place in the bar.
    pub head: gtk::Box,
    /// No other tab of this program has this number.
    pub number: u32,
    /// What shows its notices.
    pub teller: Teller,
    name: gtk::Label,
    progress: gtk::ProgressBar,
    title: gtk::Button,
    close: gtk::Button,
    more: gtk::MenuButton,
    search: Search,
}

impl Tab {
    /// A tab that starts this program.
    #[must_use]
    pub fn new(command: Command, palette: Palette, settings: &Settings) -> Self {
        let view = View::new(command, palette, settings.clone());
        let page = gtk::Overlay::builder().child(&view).build();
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
        let name = gtk::Label::builder()
            .xalign(0.0)
            // As wide as the tab, whatever the name is.
            .max_width_chars(1)
            .hexpand(true)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .label(say("Terminal"))
            .build();
        let progress = gtk::ProgressBar::builder()
            .valign(gtk::Align::End)
            .visible(false)
            .can_target(false)
            .build();
        progress.update_property(&[Property::Label(&say("Progress"))]);
        let named = gtk::Overlay::builder().child(&name).build();
        named.add_overlay(&progress);
        let title = gtk::Button::builder()
            .child(&named)
            .css_classes(["choose"])
            .hexpand(true)
            .build();
        let close = gtk::Button::from_icon_name("window-close-symbolic");
        close.add_css_class("close");
        close.set_tooltip_text(Some(&say("Close tab")));
        close.update_property(&[Property::Label(&say("Close tab"))]);
        let head = gtk::Box::builder()
            .css_classes(["tab"])
            .width_request(TAB)
            .hexpand(false)
            .build();
        head.append(&title);
        head.append(&close);
        Self {
            view,
            page,
            head,
            number: next_number(),
            teller: Teller::default(),
            name,
            progress,
            title,
            close,
            more,
            search,
        }
    }

    /// Calls these when a person chooses the tab, closes it, or something happens in it.
    pub fn connect(
        &self,
        choose: impl Fn() + 'static,
        close: impl Fn() + 'static,
        notice: impl Fn(Notice) + 'static,
    ) {
        self.title.connect_clicked(move |_| choose());
        self.close.connect_clicked(move |_| close());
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

    /// Marks the tab in the bar as the one that is seen.
    pub fn mark(&self, is_seen: bool) {
        if is_seen {
            self.head.add_css_class("on");
        } else {
            self.head.remove_css_class("on");
        }
        let state = gtk::accessible::State::Selected(Some(is_seen));
        self.title.update_state(&[state]);
    }

    /// Shows how far the program has come. The line stands still when nothing changes, so it costs
    /// no work.
    pub fn show_progress(&self, progress: Option<Progress>) {
        let (class, hundredths) = match progress {
            Some(Progress::Working(hundredths)) => ("working", hundredths),
            Some(Progress::Failed(hundredths)) => ("failed", hundredths),
            Some(Progress::Waiting(hundredths)) => ("waiting", hundredths),
            Some(Progress::Unknown) => ("unknown", 100),
            None => ("", 0),
        };
        self.progress.set_css_classes(&[class]);
        self.progress.set_fraction(f64::from(hundredths) / 100.0);
        self.progress.set_visible(progress.is_some());
    }

    /// Marks the tab as one with a notice that nobody has seen, or as one without.
    pub fn mark_news(&self, has_news: bool) {
        if has_news {
            self.head.add_css_class("news");
        } else {
            self.head.remove_css_class("news");
        }
        let text = if has_news {
            say("Has a notice")
        } else {
            String::new()
        };
        self.title.update_property(&[Property::Description(&text)]);
    }

    /// Reads the name anew, and says it.
    pub fn rename(&self) -> String {
        let name = self.view.title().unwrap_or_else(|| say("Terminal"));
        if self.name.label() != name {
            self.name.set_label(&name);
            self.title.set_tooltip_text(Some(&name));
        }
        name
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
