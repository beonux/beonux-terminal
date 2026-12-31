// SPDX-License-Identifier: MIT OR Apache-2.0
//! A window: the "b" with its menu, the tabs, and the program of one of them.

use std::cell::{Cell, RefCell};
use std::process::Command;
use std::rc::Rc;

use beonux_look::{button, menu};
use gtk::prelude::*;
use gtk::{gio, glib};

use crate::program::{Program, SHORTCUTS};
use crate::question::Question;
use crate::tab::{self, Tab};
use crate::texts::say;
use crate::view::Notice;
use beonux_terminal::settings::{Settings, LETTERS};

/// The rules that only this app has.
pub const STYLE: &str = include_str!("style.css");
/// One step of the size of letters.
const STEP: f64 = 1.0;

type ForTab = fn(&Tab);
/// Work for a window and the place of one of its tabs.
type ForPlace<'w> = dyn Fn(&Rc<Window>, usize) + 'w;

/// What a tab does on request.
const FOR_TABS: [(&str, ForTab); 11] = [
    ("find", |tab| {
        if !tab.view.passes(gtk::gdk::Key::F) {
            tab.find();
        }
    }),
    ("copy", |tab| {
        if !tab.view.passes(gtk::gdk::Key::C) {
            tab.view.copy();
        }
    }),
    ("copy-command", |tab| tab.view.copy_command()),
    ("run-again", |tab| tab.view.run_again()),
    ("paste", |tab| {
        if !tab.view.passes(gtk::gdk::Key::V) {
            tab.view.paste(false);
        }
    }),
    ("block-above", |tab| tab.view.choose_next(true)),
    ("block-below", |tab| tab.view.choose_next(false)),
    ("block-menu", Tab::open_menu),
    ("window-up", |tab| tab.view.scroll_window(true)),
    ("window-down", |tab| tab.view.scroll_window(false)),
    ("end", |tab| tab.view.scroll_to_end()),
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

impl Window {
    /// A window with one tab that runs this program.
    #[must_use]
    pub fn new(app: &gtk::Application, program: &Rc<Program>, command: Command) -> Rc<Self> {
        let window = gtk::ApplicationWindow::builder()
            .application(app)
            .title(say("Terminal"))
            .default_width(987)
            .default_height(610)
            .css_classes(["beonux"])
            .build();
        let stack = gtk::Stack::new();
        window.set_child(Some(&stack));
        let bar = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        let menu = main_menu();
        window.set_titlebar(Some(&head(&menu, &bar, program.has_buttons)));
        let made = Rc::new(Self {
            window,
            program: Rc::clone(program),
            tabs: RefCell::default(),
            seen: Cell::new(0),
            letters: Cell::new(program.settings.borrow().letters),
            bar,
            stack,
            may_close: Cell::new(false),
        });
        made.add_actions();
        made.connect_closing();
        made.return_after(&menu);
        made.open(command);
        made.window.present();
        made.follow_width();
        made
    }

    /// The tabs grow and shrink with the window.
    fn follow_width(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        self.window.surface().inspect(|surface| {
            surface.connect_layout(move |_, _, _| {
                weak.upgrade().inspect(|window| window.share_bar());
            });
        });
    }

    /// What is typed goes to the program again once this menu is closed.
    fn return_after(self: &Rc<Self>, menu: &gtk::MenuButton) {
        let weak = Rc::downgrade(self);
        menu.popover().inspect(|popover| {
            popover.connect_closed(move |_| {
                let tab = weak.upgrade().and_then(|window| window.tab());
                tab.inspect(|tab| tab.view.focus_soon());
            });
        });
    }

    /// Opens another tab with this program.
    pub fn open(self: &Rc<Self>, command: Command) {
        let tab = Tab::new(command, self.program.palette.get(), &self.settings());
        self.stack.add_child(&tab.page);
        self.bar.append(&tab.head);
        self.connect_tab(&tab);
        self.tabs.borrow_mut().push(tab);
        self.choose(self.count() - 1);
        self.share_bar();
    }

    /// Gives each tab its part of the bar.
    fn share_bar(&self) {
        let width = tab::width(self.window.width(), self.count());
        for tab in self.tabs.borrow().iter() {
            tab.head.set_width_request(width);
        }
    }

    /// Finds the place of a tab each time, because it changes when others close.
    fn connect_tab(self: &Rc<Self>, tab: &Tab) {
        let with = self.finder(tab);
        let (choose, close, hear) = (with.clone(), with.clone(), with);
        tab.connect(
            move || choose(&|window, at| window.choose(at)),
            move || close(&|window, at| window.ask_to_close(Some(at))),
            move |notice| hear(&|window, at| window.hear(at, notice.clone())),
        );
    }

    fn finder(self: &Rc<Self>, tab: &Tab) -> impl Fn(&ForPlace) + Clone + 'static {
        let (weak, view) = (Rc::downgrade(self), tab.view.downgrade());
        move |work| {
            if let Some((window, view)) = weak.upgrade().zip(view.upgrade()) {
                let at = window.tabs.borrow().iter().position(|tab| tab.view == view);
                at.into_iter().for_each(|at| work(&window, at));
            }
        }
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
        tab.view.grab_focus();
        self.uncover(at);
    }

    /// Scrolls the bar until this tab is seen, once it has its place.
    fn uncover(&self, at: usize) {
        let width = f64::from(tab::width(self.window.width(), self.count()));
        let (bar, wanted) = (self.bar.downgrade(), at as f64);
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

    fn hear(self: &Rc<Self>, at: usize, notice: Notice) {
        match notice {
            Notice::Title => {
                let name = self.tabs.borrow().get(at).map(Tab::rename);
                if let Some(name) = name.filter(|_| at == self.seen.get()) {
                    self.window.set_title(Some(&name));
                }
            }
            Notice::Bell => {
                WidgetExt::display(&self.window).beep();
            }
            Notice::Ended => {
                let stays = self
                    .tabs
                    .borrow()
                    .get(at)
                    .is_some_and(|tab| tab.view.stays());
                if !stays {
                    self.close(at);
                }
            }
            Notice::Failed(error) => self.say_failure(at, &error),
            Notice::Chosen(_) => {}
        }
    }

    fn say_failure(self: &Rc<Self>, at: usize, error: &str) {
        let question = Question {
            text: &say(&format!("This program cannot start: {error}")),
            detail: "",
            danger: None,
            main: &say("Close"),
        };
        let weak = Rc::downgrade(self);
        question.ask(&self.window, move |_| {
            weak.upgrade().inspect(|window| window.close(at));
        });
    }

    /// Closes a tab, and the window with the last one.
    fn close(self: &Rc<Self>, at: usize) {
        if at >= self.count() {
            return;
        }
        let tab = self.tabs.borrow_mut().remove(at);
        self.bar.remove(&tab.head);
        self.stack.remove(&tab.page);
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

    /// Whether a command still runs in this tab, or in any.
    fn is_busy(&self, at: Option<usize>) -> bool {
        let tabs = self.tabs.borrow();
        let mut wanted = tabs
            .iter()
            .enumerate()
            .filter(|(place, _)| at.is_none_or(|at| at == *place));
        wanted.any(|(_, tab)| tab.view.is_busy())
    }

    /// Closes a tab, or the window, after a question if a command still runs.
    fn ask_to_close(self: &Rc<Self>, at: Option<usize>) {
        let weak = Rc::downgrade(self);
        let close = move || {
            let Some(window) = weak.upgrade() else { return };
            match at {
                Some(at) => window.close(at),
                None => {
                    window.may_close.set(true);
                    window.window.close();
                }
            }
        };
        if !self.is_busy(at) {
            close();
            return;
        }
        let question = Question {
            text: &say("A command is still running."),
            detail: &say("It stops if you close it."),
            danger: Some(&say("Close")),
            main: &say("Keep it open"),
        };
        let weak = Rc::downgrade(self);
        question.ask(&self.window, move |is_taken| {
            if is_taken {
                return close();
            }
            let tab = weak.upgrade().and_then(|window| window.tab());
            tab.inspect(|tab| tab.view.focus_soon());
        });
    }

    fn connect_closing(self: &Rc<Self>) {
        // The window keeps this, and so all of it lives as long as the window.
        let own = RefCell::new(Some(Rc::clone(self)));
        let weak = Rc::downgrade(self);
        self.window.connect_close_request(move |_| {
            let Some(window) = weak.upgrade() else {
                return glib::Propagation::Proceed;
            };
            if window.may_close.get() || !window.is_busy(None) {
                window.tabs.borrow_mut().clear();
                own.take();
                return glib::Propagation::Proceed;
            }
            window.ask_to_close(None);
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
            self.tab().map(|tab| tab.view.letter_width(&settings))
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
        for tab in self.tabs.borrow().iter() {
            tab.view.set_letters(&settings);
        }
    }

    /// Takes the colours of another theme.
    pub fn renew_colours(&self) {
        for tab in self.tabs.borrow().iter() {
            tab.view.set_palette(self.program.palette.get());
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
            let folder = window.tab().and_then(|tab| tab.view.folder());
            window.open(window.program.shell(folder));
        });
        self.add("close-tab", |window| {
            window.ask_to_close(Some(window.seen.get()))
        });
        for (name, by) in [("next-tab", 1), ("previous-tab", -1)] {
            self.add(name, move |window| window.step(by));
        }
        for (name, by) in [("larger", STEP), ("smaller", -STEP), ("usual-size", 0.0)] {
            self.add(name, move |window| window.resize_letters(by));
        }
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

/// The bar at the top. The tabs stay in its left half, because Beonux has a control in the middle
/// of the upper edge of every window.
fn head(menu: &gtk::MenuButton, tabs: &gtk::Box, has_buttons: bool) -> gtk::WindowHandle {
    let half = |align| gtk::Box::builder().hexpand(true).halign(align).build();
    let (left, right) = (half(gtk::Align::Fill), half(gtk::Align::End));
    left.append(menu);
    let scroller = gtk::ScrolledWindow::builder()
        .child(tabs)
        .vscrollbar_policy(gtk::PolicyType::Never)
        .hscrollbar_policy(gtk::PolicyType::External)
        .propagate_natural_width(true)
        .build();
    left.append(&scroller);
    let more = button::round("list-add-symbolic", &say("New tab"));
    more.set_action_name(Some("win.new-tab"));
    left.append(&more);
    if has_buttons {
        right.append(&gtk::WindowControls::new(gtk::PackType::End));
    }
    let bar = gtk::Box::builder()
        .homogeneous(true)
        .css_classes(["bar"])
        .build();
    bar.append(&left);
    bar.append(&right);
    gtk::WindowHandle::builder().child(&bar).build()
}

fn main_menu() -> gtk::MenuButton {
    let lines = [
        ("tab-new-symbolic", "New tab", "win.new-tab"),
        ("window-new-symbolic", "New window", "app.new-window"),
        ("edit-find-symbolic", "Find", "win.find"),
        ("zoom-in-symbolic", "Larger text", "win.larger"),
        ("zoom-out-symbolic", "Smaller text", "win.smaller"),
    ];
    let texts = lines.map(|(_, name, action)| {
        let keys = SHORTCUTS.iter().find(|(own, _, _)| *own == action);
        (say(name), keys.map_or("", |(_, _, shown)| shown))
    });
    let lines: Vec<menu::Line<'_>> = lines
        .iter()
        .zip(&texts)
        .map(|(&(symbol, _, action), (name, keys))| menu::Line {
            symbol,
            name,
            keys,
            action,
        })
        .collect();
    menu::of(&say("Menu"), &lines)
}
