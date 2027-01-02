// SPDX-License-Identifier: GPL-3.0-or-later
//! One tab: its line in the list, and the programs that share its page.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use beonux_terminal::places;
use beonux_terminal::terminal::{Progress, Status};
use gtk::accessible::Property;
use gtk::prelude::*;

use crate::list::Entry;
use crate::naming::Naming;
use crate::notices::Teller;
use crate::pane::Pane;
use crate::panes::{self, Way};
use crate::sign::Sign;
use crate::texts::say;
use crate::view::{names, Notice, View};

/// A number that no tab has had.
fn next_number() -> u32 {
    static LAST: AtomicU32 = AtomicU32::new(0);
    LAST.fetch_add(1, Ordering::Relaxed)
}

/// The folder with a `.git` in it or above it, or else this folder itself.
fn project(folder: &Path) -> String {
    let mut above = folder.ancestors();
    let root = above.find(|folder| folder.join(".git").exists());
    names::of_folder(root.unwrap_or(folder))
}

/// A tab of a window.
#[derive(Clone, Debug)]
pub struct Tab {
    /// The place that its programs share.
    pub page: gtk::Box,
    /// Its line in the list.
    pub head: gtk::Box,
    /// No other tab of this program has this number.
    pub number: u32,
    /// What shows its notices.
    pub teller: Teller,
    /// The name that a person gave it.
    pub naming: Naming,
    name: gtk::Label,
    within: gtk::Label,
    sign: gtk::Image,
    /// Nobody has seen its news yet.
    is_new: Rc<Cell<bool>>,
    /// A program has told another name, which is not shown yet.
    pub has_new_name: Rc<Cell<bool>>,
    /// The last folder, and the project of the last one that the disk has told.
    project: Rc<RefCell<(PathBuf, String)>>,
    /// The disk has been asked for a project and has not answered yet.
    is_learning: Rc<Cell<bool>>,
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
        let text = |class: &str| {
            gtk::Label::builder()
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .css_classes([class])
                .build()
        };
        let (name, within) = (text("name"), text("within"));
        name.set_label(&say("Terminal"));
        let sign = gtk::Image::builder()
            .halign(gtk::Align::End)
            .valign(gtk::Align::Center)
            .hexpand(true)
            .visible(false)
            .build();
        let named = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        named.append(&name);
        named.append(&within);
        named.append(&sign);
        let title = gtk::Button::builder()
            .child(&named)
            .css_classes(["choose"])
            .hexpand(true)
            .build();
        let close = gtk::Button::from_icon_name("window-close-symbolic");
        close.add_css_class("close");
        close.set_visible(false);
        close.set_tooltip_text(Some(&say("Close tab")));
        close.update_property(&[Property::Label(&say("Close tab"))]);
        let head = gtk::Box::builder()
            .css_classes(["tab"])
            .accessible_role(gtk::AccessibleRole::ListItem)
            .build();
        let naming = Naming::default();
        head.append(&title);
        head.append(&naming.field);
        head.append(&close);
        Self {
            page,
            head,
            number: next_number(),
            teller: Teller::default(),
            naming,
            name,
            within,
            sign,
            is_new: Rc::default(),
            has_new_name: Rc::default(),
            project: Rc::default(),
            is_learning: Rc::default(),
            title,
            close,
            panes: Rc::new(RefCell::new(panes)),
            seen: Rc::default(),
            hidden: Rc::default(),
        }
    }

    /// Calls these when a person chooses the tab, or closes it.
    pub fn connect(&self, choose: impl Fn() + 'static, close: impl Fn() + 'static) {
        self.title.connect_clicked(move |_| choose());
        self.close.connect_clicked(move |_| close());
    }

    /// Lets this gesture take its line along.
    pub fn lead(&self, source: gtk::DragSource) {
        self.title.add_controller(source);
    }

    /// Calls this when a person presses its name twice. The first press has chosen the tab already.
    /// The button keeps each press for itself, so no gesture beside it could count them.
    pub fn connect_rename(&self, ask: impl Fn() + 'static) {
        let pressed = Cell::new(None::<Instant>);
        self.title.connect_clicked(move |title| {
            let most = title.settings().gtk_double_click_time();
            let most = Duration::from_millis(most.unsigned_abs().into());
            let now = Instant::now();
            let before = pressed.replace(Some(now));
            if before.is_some_and(|before| now - before <= most) {
                pressed.set(None);
                ask();
            }
        });
    }

    /// Lets a person write its name in the list.
    pub fn ask_name(&self) {
        self.title.set_visible(false);
        self.close.set_visible(false);
        self.naming.open(&self.name());
    }

    /// Shows its name again.
    pub fn show_name(&self) {
        self.title.set_visible(true);
        self.close.set_visible(self.head.has_css_class("on"));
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

    /// Marks the tab in the list as the one that is seen. Only that one has a button to close it, so a
    /// finger that chooses another one cannot end it.
    pub fn mark(&self, is_seen: bool) {
        if is_seen {
            self.head.add_css_class("on");
        } else {
            self.head.remove_css_class("on");
        }
        self.close.set_visible(is_seen);
        let state = gtk::accessible::State::Selected(Some(is_seen));
        self.title.update_state(&[state]);
    }

    /// Keeps how far this program has come, for the next picture of the list.
    pub fn take_progress(&self, view: &View, progress: Option<Progress>) {
        self.pane_of(view)
            .inspect(|pane| pane.progress.set(progress));
    }

    /// Keeps what this program says that it does, for the next picture of the list.
    pub fn take_status(&self, view: &View, status: Option<Status>) {
        self.pane_of(view).inspect(|pane| pane.status.set(status));
    }

    fn pane_of(&self, view: &View) -> Option<Pane> {
        self.panes
            .borrow()
            .iter()
            .find(|pane| pane.view == *view)
            .cloned()
    }

    /// What its programs say: that which counts most.
    #[must_use]
    pub fn sign(&self) -> Sign {
        let panes = self.panes.borrow();
        let signs = panes.iter().map(|pane| pane.sign(self.is_new.get()));
        signs.max().unwrap_or_default()
    }

    /// Shows what its programs say.
    pub fn show_sign(&self) {
        let sign = self.sign();
        sign.show(&self.sign);
        let meaning = sign.meaning();
        let text = if meaning.is_empty() {
            meaning
        } else {
            say(&meaning)
        };
        // A screen reader says it with the name of the line, because the sign lies in its button.
        self.sign.set_tooltip_text(Some(&text));
    }

    /// Whether the list has to make it stand out.
    pub fn mark_news(&self, is_new: bool) {
        if self.is_new.replace(is_new) == is_new {
            return;
        }
        if is_new {
            self.head.add_css_class("news");
        } else {
            self.head.remove_css_class("news");
        }
        self.show_sign();
    }

    /// What the list has to know of it.
    #[must_use]
    pub fn entry(&self) -> Entry {
        Entry {
            number: self.number,
            project: self.project(),
            needs: self.sign() == Sign::Needs,
        }
    }

    /// The project that its first shell works in.
    #[must_use]
    pub fn project(&self) -> String {
        let (learnt, name) = self.project.borrow().clone();
        let folder = self.first().told_folder().unwrap_or_default();
        // The disk of the folder before may never answer, and then its name must not stay.
        let is_late = self.is_learning.get() && learnt != folder;
        if name.is_empty() || is_late {
            return names::of_folder(&folder);
        }
        name
    }

    /// Looks for the project of another folder, and lets the window hear of it. The disk may be that of
    /// a computer that does not answer, so the window does not wait for it. One question at a time: a
    /// program could name ever new folders.
    fn learn_project(&self) {
        let Some(folder) = self.first().told_folder() else {
            return;
        };
        if self.project.borrow().0 == folder || self.is_learning.replace(true) {
            return;
        }
        self.project.borrow_mut().0.clone_from(&folder);
        let (kept, view) = (Rc::downgrade(&self.project), self.first().downgrade());
        let is_learning = Rc::clone(&self.is_learning);
        gtk::glib::spawn_future_local(async move {
            let wanted = folder.clone();
            let name = gtk::gio::spawn_blocking(move || project(&wanted)).await;
            is_learning.set(false);
            if let (Some(kept), Ok(name)) = (kept.upgrade(), name) {
                kept.borrow_mut().1 = name;
                // The window then asks for the folder of now, if it is another one.
                view.upgrade()
                    .inspect(|view| view.tell_later(Notice::Title));
            }
        });
    }

    fn first(&self) -> View {
        self.panes.borrow()[0].view.clone()
    }

    /// Says the project in its line, where no heading does.
    pub fn show_project(&self, is_shown: bool) {
        self.within.set_label(&self.project());
        self.within.set_visible(is_shown);
    }

    /// Shows or hides the lines over its programs. Several of them always have their own.
    pub fn show_heads(&self, has_list: bool) {
        let panes = self.panes.borrow();
        let is_shown = has_list || panes.len() > 1;
        panes.iter().for_each(|pane| pane.show_head(is_shown));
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
        let name = self.naming.name().unwrap_or_default();
        Some(places::Tab { place, used, name })
    }

    /// Its name in the list: that which a person gave it, or what its first program says, or the folder. Under the heading of the same
    /// name that would say nothing, so the program stands there.
    fn name(&self) -> String {
        let first = self.first();
        let own = self.naming.name().or_else(|| first.told_title());
        let name = own.or_else(|| {
            let folder = first.title()?;
            (folder != self.project()).then_some(folder)
        });
        name.unwrap_or_else(|| first.runs())
    }

    /// Reads the name anew, and says that of the program in use. If other programs are hidden, it says
    /// how many there are.
    pub fn rename(&self) -> String {
        self.learn_project();
        self.panes.borrow().iter().for_each(Pane::rename);
        let seen = self.naming.name().or_else(|| self.view().title());
        let (mut name, mut seen) = (self.name(), seen);
        if self.hidden.get().is_some() {
            let count = self.panes.borrow().len();
            let count = say(&format!("(1 of {count})"));
            name = format!("{count} {name}");
            seen = seen.map(|seen| format!("{count} {seen}"));
        }
        if self.name.label() != name {
            self.name.set_label(&name);
            self.title.set_tooltip_text(Some(&name));
        }
        seen.unwrap_or_else(|| say("Terminal"))
    }
}
