// SPDX-License-Identifier: MIT OR Apache-2.0
//! One tab: its button in the bar, and the programs that share its page.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};

use beonux_terminal::places;
use beonux_terminal::terminal::Progress;
use gtk::accessible::Property;
use gtk::prelude::*;

use crate::notices::Teller;
use crate::pane::Pane;
use crate::panes::{self, Way};
use crate::texts::say;
use crate::view::View;

/// The width of a tab in the bar, a golden step.
const TAB: i32 = 144;
/// The least width: some letters of the name, and room for a finger on the button that closes it.
const NARROWEST: i32 = 89;
/// The width of a finger.
const FINGER: i32 = 44;
/// What else is in the left half of the bar: its edge, the menu, and the button for a new tab.
const BESIDE: i32 = 5 + 44 + 44;

/// The room for tabs in a window of this width. A window that has none yet gets the usual tabs.
fn room(window: i32) -> i32 {
    if window > 0 {
        window / 2 - BESIDE
    } else {
        i32::MAX
    }
}

/// How wide each of so many tabs is, in a window of this width.
#[must_use]
pub fn width(window: i32, count: usize) -> i32 {
    let count = i32::try_from(count).unwrap_or(i32::MAX).max(1);
    // In a quarter of a small screen one tab is all that can be seen.
    let least = room(window).clamp(FINGER, NARROWEST);
    (room(window) / count).clamp(least, TAB)
}

/// A number that no tab has had.
fn next_number() -> u32 {
    static LAST: AtomicU32 = AtomicU32::new(0);
    LAST.fetch_add(1, Ordering::Relaxed)
}

/// A tab of a window.
#[derive(Clone, Debug)]
pub struct Tab {
    /// The place that its programs share.
    pub page: gtk::Box,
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
    panes: Rc<RefCell<Vec<Pane>>>,
    seen: Rc<Cell<usize>>,
    /// The others are hidden, and the program in use had this width and height before.
    hidden: Rc<Cell<Option<(i32, i32)>>>,
}

impl Tab {
    /// A tab with this program.
    #[must_use]
    pub fn new(pane: Pane) -> Self {
        Self::with(&pane.page.clone().upcast(), vec![pane])
    }

    /// A tab with these programs, which already share this place. There is at least one.
    #[must_use]
    pub fn with(place: &gtk::Widget, panes: Vec<Pane>) -> Self {
        let page = gtk::Box::builder().build();
        page.append(place);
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
            page,
            head,
            number: next_number(),
            teller: Teller::default(),
            name,
            progress,
            title,
            close,
            panes: Rc::new(RefCell::new(panes)),
            seen: Rc::default(),
            hidden: Rc::default(),
        }
    }

    /// Takes its part of the bar in a window of this width with so many tabs. Without room for it, the button that
    /// closes the tab goes, and the keys and the end of the shell still close it.
    pub fn fit(&self, window: i32, count: usize) {
        self.close.set_visible(room(window) >= NARROWEST);
        self.head.set_width_request(width(window, count));
    }

    /// Calls these when a person chooses the tab, or closes it.
    pub fn connect(&self, choose: impl Fn() + 'static, close: impl Fn() + 'static) {
        self.title.connect_clicked(move |_| choose());
        self.close.connect_clicked(move |_| close());
    }

    /// Its programs, in the order in which they came.
    #[must_use]
    pub fn panes(&self) -> Vec<Pane> {
        self.panes.borrow().clone()
    }

    /// The program in use.
    ///
    /// # Panics
    ///
    /// If the last program was taken out. The tab is closed then.
    #[must_use]
    pub fn pane(&self) -> Pane {
        self.panes.borrow()[self.seen.get()].clone()
    }

    /// What shows the program in use.
    #[must_use]
    pub fn view(&self) -> View {
        self.pane().view
    }

    /// Whether this program is in the tab.
    #[must_use]
    pub fn has(&self, view: &View) -> bool {
        self.panes.borrow().iter().any(|pane| pane.view == *view)
    }

    /// Puts another program beside the one in use, or below it. Says whether there is room.
    pub fn divide(&self, along: gtk::Orientation, pane: Pane) -> bool {
        let own = self.pane().page;
        let now = (own.width(), own.height());
        let (width, height) = self.hidden.get().unwrap_or(now);
        let size = if along == gtk::Orientation::Horizontal {
            width
        } else {
            height
        };
        self.show_all();
        let has_room = panes::divide(own.upcast_ref(), pane.page.upcast_ref(), along, size);
        if has_room {
            let view = pane.view.clone();
            self.panes.borrow_mut().push(pane);
            self.enter(&view);
        }
        has_room
    }

    /// Takes a program out. Says whether others are left.
    pub fn take_out(&self, view: &View) -> bool {
        self.show_all();
        let used = self.view();
        let at = self.panes().iter().position(|pane| pane.view == *view);
        if let Some(at) = at {
            let pane = self.panes.borrow_mut().remove(at);
            let last = self.panes.borrow().len().saturating_sub(1);
            self.seen.set(at.saturating_sub(1).min(last));
            panes::take_out(pane.page.upcast_ref());
        }
        if self.panes.borrow().is_empty() {
            return false;
        }
        let next = if used == *view { self.view() } else { used };
        self.enter(&next);
        true
    }

    /// Makes this program the one in use.
    pub fn enter(&self, view: &View) {
        let panes = self.panes();
        let Some(at) = panes.iter().position(|pane| pane.view == *view) else {
            return;
        };
        self.seen.set(at);
        for (other, pane) in panes.iter().enumerate() {
            let is_beside = other != at;
            pane.view.set_beside(is_beside);
            if is_beside || panes.len() == 1 {
                pane.page.remove_css_class("on");
            } else {
                pane.page.add_css_class("on");
            }
        }
        if panes.len() > 1 {
            self.page.add_css_class("shared");
        } else {
            self.page.remove_css_class("shared");
        }
    }

    /// The next program in this way.
    #[must_use]
    pub fn next(&self, way: Way) -> Option<View> {
        let panes = self.panes();
        let places = panes
            .iter()
            .map(|pane| panes::place(pane.page.upcast_ref()));
        let places: Vec<_> = places.collect();
        let at = panes::next(places.get(self.seen.get())?, &places, way)?;
        Some(panes[at].view.clone())
    }

    /// Moves the border of the program in use.
    pub fn move_border(&self, way: Way) {
        panes::move_border(self.pane().page.upcast_ref(), way);
    }

    /// Shows the program in use alone, or all of them again.
    pub fn show_one_or_all(&self) {
        let page = self.pane().page;
        let hides = self.hidden.get().is_none() && self.panes.borrow().len() > 1;
        self.hidden
            .set(hides.then(|| (page.width(), page.height())));
        panes::show_others(page.upcast_ref(), !hides);
    }

    /// Shows all of its programs.
    pub fn show_all(&self) {
        if self.hidden.get().is_some() {
            self.show_one_or_all();
        }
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

    /// Keeps how far this program has come, and shows it.
    pub fn take_progress(&self, view: &View, progress: Option<Progress>) {
        let panes = self.panes();
        let own = panes.iter().find(|pane| pane.view == *view);
        own.inspect(|pane| pane.progress.set(progress));
        self.show_progress();
    }

    /// Shows how far the program in use has come, or else the first of the others that says so. The
    /// line stands still when nothing changes, so it costs no work.
    pub fn show_progress(&self) {
        let others = self.panes();
        let mut others = others.iter().filter_map(|pane| pane.progress.get());
        let progress = self.pane().progress.get().or_else(|| others.next());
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

    /// What comes back of it, if a shell is in it.
    #[must_use]
    pub fn kept(&self, has_text: bool) -> Option<places::Tab> {
        let panes = self.panes();
        // The places are walked through from the left and from above.
        let found = RefCell::new(Vec::new());
        let shell = |page: &gtk::Widget| {
            let pane = panes.iter().find(|pane| *page == pane.page)?;
            let kept = pane.view.kept(has_text)?;
            found.borrow_mut().push(pane.view.clone());
            Some(kept)
        };
        let place = panes::kept(&self.page.first_child()?, &shell)?;
        let own = self.view();
        let used = found.borrow().iter().position(|view| *view == own);
        let used = used.unwrap_or(0);
        Some(places::Tab { place, used })
    }

    /// Reads the name anew, and says it. If other programs are hidden, it says how many there are.
    pub fn rename(&self) -> String {
        let mut name = self.view().title().unwrap_or_else(|| say("Terminal"));
        if self.hidden.get().is_some() {
            let count = self.panes.borrow().len();
            name = format!("{} {name}", say(&format!("(1 of {count})")));
        }
        if self.name.label() != name {
            self.name.set_label(&name);
            self.title.set_tooltip_text(Some(&name));
        }
        name
    }
}
