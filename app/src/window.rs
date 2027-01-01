// SPDX-License-Identifier: MIT OR Apache-2.0
//! A window: the "b" with its menu, the tabs, and the program of one of them.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use gtk::prelude::*;
use gtk::{gio, glib};

use crate::bar;
use crate::program::Program;
use crate::start::Start;
use crate::tab::{self, Tab};
use crate::texts::say;
use crate::view::View;
use beonux_terminal::places;
use beonux_terminal::settings::{Settings, LETTERS};

mod back;
mod heard;
mod shared;

/// The rules that only this app has.
pub const STYLE: &str = include_str!("style.css");
/// One step of the size of letters.
const STEP: f64 = 1.0;

type ForTab = fn(&Tab);

/// What a tab does on request.
const FOR_TABS: [(&str, ForTab); 11] = [
    ("find", |tab| {
        if !tab.view().passes(gtk::gdk::Key::F) {
            tab.pane().find();
        }
    }),
    ("copy", |tab| {
        if !tab.view().passes(gtk::gdk::Key::C) {
            tab.view().copy();
        }
    }),
    ("copy-command", |tab| tab.view().copy_command()),
    ("run-again", |tab| tab.view().run_again()),
    ("paste", |tab| {
        if !tab.view().passes(gtk::gdk::Key::V) {
            tab.view().paste(false);
        }
    }),
    ("block-above", |tab| tab.view().choose_next(true)),
    ("block-below", |tab| tab.view().choose_next(false)),
    ("block-menu", |tab| tab.pane().open_menu()),
    ("window-up", |tab| tab.view().scroll_window(true)),
    ("window-down", |tab| tab.view().scroll_window(false)),
    ("end", |tab| tab.view().scroll_to_end()),
];

/// What a window is made of.
#[derive(Debug)]
pub struct Window {
    /// The window of GTK.
    pub window: gtk::ApplicationWindow,
    program: Rc<Program>,
    tabs: RefCell<Vec<Tab>>,
    seen: Cell<usize>,
    letters: Cell<f64>,
    bar: gtk::Box,
    stack: gtk::Stack,
    /// A person has said that what still runs may stop.
    may_close: Cell<bool>,
}

/// The size of a new window in pixels, unless the desktop has another one for it.
const WIDTH: i32 = 987;
const HEIGHT: i32 = 610;

impl Window {
    /// A window with one tab that runs this program.
    #[must_use]
    pub fn new(app: &gtk::Application, program: &Rc<Program>, start: Start) -> Rc<Self> {
        Self::with(app, program, (WIDTH, HEIGHT), |window| {
            window.open(start);
            window.start_early();
        })
    }

    /// A window as it was before a restart.
    #[must_use]
    pub fn again(app: &gtk::Application, program: &Rc<Program>, kept: &places::Window) -> Rc<Self> {
        Self::with(app, program, kept.size, |window| {
            kept.tabs.iter().for_each(|tab| window.bring_back(tab));
            window.choose(kept.seen.min(window.count().saturating_sub(1)));
        })
    }

    fn with(
        app: &gtk::Application,
        program: &Rc<Program>,
        (width, height): (i32, i32),
        fill: impl FnOnce(&Rc<Self>),
    ) -> Rc<Self> {
        let window = gtk::ApplicationWindow::builder()
            .application(app)
            .title(say("Terminal"))
            .default_width(width)
            .default_height(height)
            .css_classes(["beonux"])
            .build();
        let stack = gtk::Stack::new();
        window.set_child(Some(&stack));
        let tabs = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        let menu = bar::main_menu();
        window.set_titlebar(Some(&bar::head(&menu, &tabs, program.has_buttons)));
        let made = Rc::new(Self {
            window,
            program: Rc::clone(program),
            tabs: RefCell::default(),
            seen: Cell::new(0),
            letters: Cell::new(program.settings.borrow().letters),
            bar: tabs,
            stack,
            may_close: Cell::new(false),
        });
        made.add_actions();
        made.connect_closing();
        made.follow_keyboard();
        made.return_after(&menu);
        fill(&made);
        made.window.present();
        made.follow_width();
        let weak = Rc::downgrade(&made);
        made.window.connect_is_active_notify(move |_| {
            let window = weak.upgrade().filter(|window| window.window.is_active());
            window.inspect(|window| window.see());
        });
        made
    }

    /// Starts the program before the window is there, at the size that it will most likely have.
    fn start_early(&self) {
        let bar = self.window.titlebar();
        let bar = bar.map_or(0, |bar| bar.measure(gtk::Orientation::Vertical, -1).1);
        let tab = self.tab();
        tab.inspect(|tab| tab.view().settle(WIDTH, HEIGHT - bar));
    }

    /// The tabs grow and shrink with the window.
    fn follow_width(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        let before = Cell::new(0);
        self.window.surface().inspect(|surface| {
            surface.connect_layout(move |_, width, _| {
                let Some(window) = weak.upgrade() else { return };
                window.share_bar();
                // Only then: a person may have rolled the bar.
                if before.replace(width) != width {
                    window.uncover();
                }
            });
        });
    }

    /// What is typed goes to the program again once this menu is closed.
    fn return_after(self: &Rc<Self>, menu: &gtk::MenuButton) {
        let weak = Rc::downgrade(self);
        menu.popover().inspect(|popover| {
            popover.connect_closed(move |_| {
                let tab = weak.upgrade().and_then(|window| window.tab());
                tab.inspect(|tab| tab.view().focus_soon());
            });
        });
    }

    /// Opens another tab with this program.
    pub fn open(self: &Rc<Self>, start: Start) {
        let pane = self.pane(start);
        self.connect_pane(&pane);
        self.add_tab(Tab::new(pane));
        self.choose(self.count() - 1);
    }

    fn add_tab(self: &Rc<Self>, tab: Tab) {
        tab.rename();
        self.stack.add_child(&tab.page);
        self.bar.append(&tab.head);
        self.connect_tab(&tab);
        self.tabs.borrow_mut().push(tab);
        self.share_bar();
    }

    /// Gives each tab its part of the bar.
    fn share_bar(&self) {
        let (width, count) = (self.window.width(), self.count());
        for tab in self.tabs.borrow().iter() {
            tab.fit(width, count);
        }
    }

    /// Finds the place of a tab each time, because it changes when others close.
    fn connect_tab(self: &Rc<Self>, tab: &Tab) {
        let number = tab.number;
        let with = move |weak: &Weak<Self>, work: fn(&Rc<Self>, usize)| {
            let window = weak.upgrade();
            let at = window.as_ref().and_then(|window| window.place(number));
            window.zip(at).inspect(|(window, at)| work(window, *at));
        };
        let (weak, other) = (Rc::downgrade(self), Rc::downgrade(self));
        tab.connect(
            move || with(&weak, |window, at| window.choose(at)),
            move || with(&other, |window, at| window.ask_to_close_tab(at)),
        );
    }

    /// The place of the tab with this number.
    fn place(&self, number: u32) -> Option<usize> {
        self.tabs
            .borrow()
            .iter()
            .position(|tab| tab.number == number)
    }

    /// Shows this tab.
    pub fn choose(&self, at: usize) {
        let tabs = self.tabs.borrow();
        let Some(tab) = tabs.get(at) else { return };
        self.seen.set(at);
        self.stack.set_visible_child(&tab.page);
        for (other, tab) in tabs.iter().enumerate() {
            tab.mark(other == at);
        }
        self.window.set_title(Some(&tab.rename()));
        tab.view().grab_focus();
        self.see();
        self.uncover();
    }

    /// Scrolls the bar until the tab in use is seen, once it has its place.
    fn uncover(&self) {
        let width = f64::from(tab::width(self.window.width(), self.count()));
        let (bar, wanted) = (self.bar.downgrade(), self.seen.get() as f64);
        glib::idle_add_local_once(move || {
            let view = bar
                .upgrade()
                .and_then(|bar| bar.parent())
                .and_downcast::<gtk::Viewport>();
            let Some(place) = view.and_then(|view| view.hadjustment()) else {
                return;
            };
            let start = wanted * width;
            place.clamp_page(start, start + width);
        });
    }

    /// The tab that is seen.
    #[must_use]
    pub fn tab(&self) -> Option<Tab> {
        self.tabs.borrow().get(self.seen.get()).cloned()
    }

    /// How many tabs there are.
    #[must_use]
    pub fn count(&self) -> usize {
        self.tabs.borrow().len()
    }

    /// Closes a tab, and the window with the last one.
    fn close_tab(self: &Rc<Self>, at: usize) {
        if at >= self.count() {
            return;
        }
        let tab = self.tabs.borrow_mut().remove(at);
        self.take_out(&tab);
        if self.count() == 0 {
            self.may_close.set(true);
            self.window.close();
            return;
        }
        let seen = self.seen.get();
        let next = if at < seen {
            seen - 1
        } else {
            seen.min(self.count() - 1)
        };
        self.choose(next);
        self.share_bar();
    }

    fn take_out(&self, tab: &Tab) {
        self.forget_note(tab);
        self.bar.remove(&tab.head);
        self.stack.remove(&tab.page);
    }

    fn connect_closing(self: &Rc<Self>) {
        // The window keeps this, and so all of it lives as long as the window.
        let own = RefCell::new(Some(Rc::clone(self)));
        let weak = Rc::downgrade(self);
        self.window.connect_close_request(move |_| {
            let Some(window) = weak.upgrade() else {
                return glib::Propagation::Proceed;
            };
            if window.may_close.get() || !window.views().iter().any(View::is_busy) {
                window.tabs.borrow_mut().clear();
                window.program.keep_soon();
                own.take();
                return glib::Propagation::Proceed;
            }
            window.ask_to_close(window.views());
            glib::Propagation::Stop
        });
    }

    fn resize_letters(&self, by: f64) {
        if by == 0.0 {
            return self.renew_letters();
        }
        let usual = self.program.settings.borrow().letters;
        let width = |letters| {
            let settings = Settings {
                letters,
                ..self.settings()
            };
            self.tab().map(|tab| tab.view().letter_width(&settings))
        };
        self.letters
            .set(next_size(self.letters.get(), by, usual, width));
        self.show_letters();
    }

    /// The settings of the person, with the size of letters of this window.
    fn settings(&self) -> Settings {
        Settings {
            letters: self.letters.get(),
            ..self.program.settings.borrow().clone()
        }
    }

    /// Takes the usual letters.
    pub fn renew_letters(&self) {
        self.letters.set(self.program.settings.borrow().letters);
        self.show_letters();
    }

    fn show_letters(&self) {
        let settings = self.settings();
        for view in self.views() {
            view.set_letters(&settings);
        }
    }

    /// Takes the colours of another theme.
    pub fn renew_colours(&self) {
        for view in self.views() {
            view.set_palette(self.program.palette.get());
        }
    }

    fn step(&self, by: isize) {
        let count = self.count().cast_signed();
        self.choose(
            (self.seen.get().cast_signed() + by)
                .rem_euclid(count.max(1))
                .cast_unsigned(),
        );
    }

    fn add_actions(self: &Rc<Self>) {
        self.add("new-tab", |window| {
            let folder = window.tab().and_then(|tab| tab.view().folder());
            window.open(window.program.shell(folder));
        });
        self.add("close-tab", |window| {
            let view = window.tab().map(|tab| tab.view());
            window.ask_to_close(view.into_iter().collect());
        });
        for (name, by) in [("next-tab", 1), ("previous-tab", -1)] {
            self.add(name, move |window| window.step(by));
        }
        for (name, by) in [("larger", STEP), ("smaller", -STEP), ("usual-size", 0.0)] {
            self.add(name, move |window| window.resize_letters(by));
        }
        self.add_shared();
        self.add_for_tabs();
    }

    fn add_for_tabs(self: &Rc<Self>) {
        for (name, work) in FOR_TABS {
            self.add(name, move |window| {
                window.tab().inspect(work);
            });
        }
    }

    fn add(self: &Rc<Self>, name: &str, work: impl Fn(&Rc<Self>) + 'static) {
        let action = gio::SimpleAction::new(name, None);
        let weak = Rc::downgrade(self);
        action.connect_activate(move |_, _| {
            weak.upgrade().inspect(|window| work(window));
        });
        self.window.add_action(&action);
    }
}

/// This size of letters and those after it, as far as they are allowed.
fn sizes(from: f64, by: f64) -> impl Iterator<Item = f64> {
    let is_allowed = |size: &f64| (LETTERS.0..=LETTERS.1).contains(size);
    std::iter::successors(Some(from), move |size| Some(size + by).filter(is_allowed))
}

/// The size of letters after `now`. A letter is whole pixels wide, so a single step can leave its
/// width alone: this goes on until the width changes. Each width has one size, the usual one or else
/// the smallest, so that the way back leads through the same sizes.
fn next_size<W: PartialEq>(now: f64, by: f64, usual: f64, width: impl Fn(f64) -> W) -> f64 {
    let are_alike = |one: f64, other: f64| width(one) == width(other);
    let next = sizes(now, by).find(|size| !are_alike(*size, now));
    let next = next.unwrap_or(now);
    let alike = sizes(next, -STEP).take_while(|size| are_alike(*size, next));
    if are_alike(next, usual) {
        usual
    } else {
        alike.last().unwrap_or(next)
    }
}
