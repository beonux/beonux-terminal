// SPDX-License-Identifier: GPL-3.0-or-later
//! The part of a window that shows a program.
//!
//! Everything is drawn once for each picture of the screen: `frame` makes the picture while the
//! terminal is held for a moment, and GTK only shows it.

mod behind;
mod blocks;
mod cursor;
mod ending;
mod finger;
mod following;
mod frame;
pub mod glyphs;
mod hand;
mod keeping;
pub mod names;
mod news;
pub mod paint;
mod pictures;
mod reading;
mod state;
mod typing;

use std::cell::Cell;
use std::time::{Duration, Instant};

use beonux_terminal::block::Stage;
use beonux_terminal::selection::{find, Selection};
use beonux_terminal::settings::Settings;
use beonux_terminal::terminal::{Note, Progress, Status, Terminal};
use beonux_terminal_session::clock::used;
use beonux_terminal_session::Size;
use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

use crate::budget::{Budget, Watcher};
use crate::program::starter;
use crate::session::Session;
use crate::start::{reason, Start};
use crate::theme::Palette;
use glyphs::Fonts;
use state::State;

/// What the window should know.
#[derive(Clone, Debug, PartialEq)]
pub enum Notice {
    /// The title, the folder or the size may be another one.
    Title,
    /// The program asks for attention.
    Bell,
    /// The program tells a person something.
    Note(Note),
    /// The program has come so far, or shows no progress any more.
    Progress(Option<Progress>),
    /// The program does something else, or does not say any more what it does.
    Status(Option<Status>),
    /// The program has ended.
    Ended,
    /// The program could not start.
    Failed(String),
    /// The chosen block has its first line this far from the top, or nothing is chosen.
    Chosen(Option<f64>),
}

glib::wrapper! {
    /// Shows a program and takes what is typed.
    pub struct View(ObjectSubclass<state::Imp>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::AccessibleText, gtk::Buildable, gtk::ConstraintTarget;
}

thread_local! {
    /// All views draw in one thread, so one budget holds them all.
    static BUDGET: Cell<Budget> = Cell::new(Budget::new(Instant::now()));
}

impl View {
    /// A view that starts this program as soon as it has a size.
    #[must_use]
    pub fn new(start: Start, palette: Palette, settings: Settings) -> Self {
        let view: Self = glib::Object::new();
        view.set_focusable(true);
        view.set_hexpand(true);
        view.set_vexpand(true);
        view.set_overflow(gtk::Overflow::Hidden);
        view.note_start(&start);
        let state = State::new(start, palette, settings);
        *view.imp().state.borrow_mut() = Some(state);
        hand::connect(&view);
        typing::connect(&view);
        view
    }

    /// Keeps what is asked about the program after its start.
    fn note_start(&self, start: &Start) {
        let imp = self.imp();
        if start.is_shell {
            imp.first_folder.replace(start.folder());
        }
        let program = start.command.get_program().to_string_lossy();
        imp.starts.replace(names::of_program(&program));
        imp.is_shell.set(start.is_shell);
    }

    /// Starts this where the first program could not.
    pub(crate) fn start_instead(&self, start: Start) {
        self.note_start(&start);
        let size = self.with(|state| state.size);
        size.inspect(|&size| self.start(&start, size));
        self.tell_later(Notice::Title);
    }

    /// Calls this with everything that the window should know.
    pub fn connect_notice(&self, notice: impl Fn(Notice) + 'static) {
        *self.imp().notice.borrow_mut() = Some(std::rc::Rc::new(notice));
    }

    fn tell(&self, notice: Notice) {
        let tell = self.imp().notice.borrow().clone();
        if let Some(tell) = tell {
            tell(notice);
        }
    }

    /// Works with the state. Nothing in `work` may call this view again.
    fn with<T>(&self, work: impl FnOnce(&mut State) -> T) -> Option<T> {
        self.imp().state.borrow_mut().as_mut().map(work)
    }

    /// Works with the terminal, once the program has started.
    pub fn with_terminal<T>(&self, work: impl FnOnce(&Terminal) -> T) -> Option<T> {
        self.with(|state| {
            state
                .session
                .as_ref()
                .map(|session| work(&session.terminal()))
        })
        .flatten()
    }

    /// Writes to the program.
    pub fn write(&self, bytes: Vec<u8>) {
        self.with(|state| {
            state.acted_at = Some(Instant::now());
            if let Some(session) = &state.session {
                session.write(bytes);
            }
        });
    }

    /// Finds how many letters fit into so many pixels. A new window calls it before it is there: the
    /// shell then starts while the graphics chip gets ready.
    pub fn settle(&self, width: i32, height: i32) {
        let surface = self.native().and_then(|native| native.surface());
        let scale = surface.map_or(self.scale_factor().into(), |surface| surface.scale());
        let letters = self.with(|state| state.settings.letters);
        letters.inspect(|letters| glyphs::keep_whole(letters * scale));
        let context = self.pango_context();
        let size = self.with(|state| {
            let size = state.fit(&context, scale, width.into(), height.into());
            let before = std::mem::replace(&mut state.height, height.into());
            (size != state.size || state.start.is_some()).then_some((size, before))
        });
        size.flatten()
            .inspect(|&(size, before)| self.take_size(size, before));
    }

    /// Starts the program at its first size, and tells it every later one.
    fn take_size(&self, size: Size, height_before: f64) {
        let start = self.with(|state| {
            state.resize(size, height_before);
            state.start.take()
        });
        if let Some(start) = start.flatten() {
            self.start(&start, size);
        }
        // The window may want to keep another size.
        self.tell_later(Notice::Title);
    }

    fn start(&self, start: &Start, size: Size) {
        let look = self.with(|state| (state.settings.lines, state.palette.theme));
        let Some(look) = look else {
            return;
        };
        let weak: glib::SendWeakRef<Self> = self.downgrade().into();
        let tell = move |is_behind: bool| {
            if is_behind {
                return behind::ask();
            }
            let weak = weak.clone();
            glib::MainContext::default().invoke(move || {
                weak.upgrade().inspect(Self::hear);
            });
        };
        match Session::start(&starter(), start, size, look, tell) {
            Ok(session) => {
                self.watch(session.process_number());
                self.with(|state| state.session = Some(session));
                self.join_round();
            }
            Err(error) => {
                // A shell in its place starts there too.
                self.imp().first_folder.replace(start.folder());
                self.tell_later(Notice::Failed(reason(&error)));
            }
        }
    }

    /// Tells the window when the program has ended.
    fn watch(&self, process: u32) {
        let weak = self.downgrade();
        glib::child_watch_add_local(glib::Pid(process.cast_signed()), move |_, status| {
            weak.upgrade().inspect(|view| {
                view.note_end(status);
                view.tell(Notice::Ended);
            });
        });
    }

    /// Tells it once all that is under way is done.
    pub fn tell_later(&self, notice: Notice) {
        let weak = self.downgrade();
        glib::idle_add_local_once(move || {
            weak.upgrade().inspect(|view| view.tell(notice));
        });
    }

    /// Draws what a program has written, as soon as the budget allows it.
    fn draw_when_affordable(&self) {
        self.imp().is_late.set(true);
        let wait = self.wait();
        if wait.is_zero() {
            self.draw_soon();
            return;
        }
        let weak = self.downgrade();
        // GTK cuts a part of a millisecond off, and the picture would come before its time.
        let wait = Duration::from_millis(wait.as_micros().div_ceil(1000) as u64);
        glib::timeout_add_local_once(wait, move || {
            weak.upgrade().inspect(Self::draw_soon);
        });
    }

    /// How long the next picture waits.
    fn wait(&self) -> Duration {
        let now = Instant::now();
        let (drawn, acted) = self
            .with(|state| (state.drawn_at, state.acted_at))
            .unwrap_or_default();
        let ago = acted.map(|acted| now.saturating_duration_since(acted));
        let watcher = Watcher::of(ago, self.is_elsewhere() || self.imp().is_beside.get());
        self.with(|state| {
            let session = state.session.as_ref();
            session.inspect(|session| session.collect_for(watcher));
        });
        if self.with(|state| state.awaits_answer) == Some(true) {
            return Duration::ZERO;
        }
        BUDGET.with(|budget| budget.get().wait(now, drawn, watcher))
    }

    /// Whether the picture shows all that the program has written.
    pub fn is_up_to_date(&self) -> bool {
        !self.imp().is_late.get()
    }

    /// Makes one new picture, with the next one of the screen.
    pub fn draw_soon(&self) {
        if self.imp().is_waiting.replace(true) {
            return;
        }
        self.add_tick_callback(|view, _| {
            view.imp().is_waiting.set(false);
            pay();
            view.make_frame();
            glib::ControlFlow::Break
        });
    }

    fn make_frame(&self) {
        self.take_news(false);
        let (width, height) = (f64::from(self.width()), f64::from(self.height()));
        let has_focus = self.has_focus();
        let Some(frame) = self.with(|state| state.frame(width, height, has_focus)) else {
            return;
        };
        let Some(frame) = frame else {
            // The program is in the middle of a picture. Should it stop there, show what is there.
            let weak = self.downgrade();
            glib::timeout_add_local_once(Duration::from_millis(50), move || {
                weak.upgrade().inspect(Self::draw_soon);
            });
            return;
        };
        self.read_wanted();
        self.imp().is_late.set(false);
        self.with(|state| {
            state.drawn_at = Some(Instant::now());
            state.awaits_answer = false;
        });
        self.tell(Notice::Chosen(frame));
        self.tell_reader();
        self.queue_draw();
    }

    /// Takes another theme.
    pub fn set_palette(&self, palette: Palette) {
        self.with(|state| {
            state.palette = palette;
            if let Some(session) = &state.session {
                let mut terminal = session.terminal();
                terminal.set_theme(palette.theme);
                // A program may have asked to hear of it.
                let news = terminal.take_answers();
                drop(terminal);
                session.write(news);
            }
            state.forget();
        });
        self.draw_soon();
    }

    /// How wide a letter is with these settings, on the screen of this view.
    #[must_use]
    pub fn letter_width(&self, settings: &Settings) -> f32 {
        let scale = self.with(|state| state.scale).unwrap_or(1.0);
        Fonts::new(&self.pango_context(), settings, scale).width
    }

    /// Takes another font or another size of letters.
    pub fn set_letters(&self, settings: &Settings) {
        self.with(|state| {
            state.settings = settings.clone();
            state.fonts = None;
            state.forget();
        });
        self.queue_allocate();
        self.draw_soon();
    }

    /// Whether a command runs that a person would miss.
    #[must_use]
    pub fn is_busy(&self) -> bool {
        self.with_terminal(|terminal| {
            let last = terminal.blocks().last();
            terminal.is_alternate()
                || last.is_some_and(|block| matches!(block.stage, Stage::Running(_)))
        })
        .unwrap_or(false)
    }

    /// Copies the marked text, or the output of the chosen block.
    pub fn copy(&self) {
        let text = self.with(|state| {
            let terminal = state.session.as_ref()?.terminal();
            let marked = state.selection.map(|marked| marked.text(terminal.screen()));
            marked.or_else(|| terminal.output(state.chosen?))
        });
        if let Some(text) = text.flatten().filter(|text| !text.is_empty()) {
            self.clipboard().set_text(&text);
        }
    }

    /// Copies what was typed in the chosen block.
    pub fn copy_command(&self) {
        if let Some(command) = self.chosen_command() {
            self.clipboard().set_text(&command);
        }
    }

    /// Runs the command of the chosen block again, if the shell waits for one.
    pub fn run_again(&self) {
        let is_ready = self.with_terminal(|terminal| {
            terminal
                .blocks()
                .last()
                .is_some_and(|block| block.stage == Stage::Asking)
        });
        if let Some(command) = self.chosen_command().filter(|_| is_ready == Some(true)) {
            self.write([b"\x15", command.as_bytes(), b"\r"].concat());
            self.choose(None);
        }
    }

    fn chosen_command(&self) -> Option<String> {
        let chosen = self.with(|state| state.chosen).flatten()?;
        let command = |terminal: &Terminal| {
            terminal
                .blocks()
                .numbered(chosen)
                .map(|block| block.command.clone())
        };
        self.with_terminal(command)
            .flatten()
            .filter(|command| !command.is_empty())
    }

    /// Chooses a block, or none.
    pub fn choose(&self, block: Option<u32>) {
        self.with(|state| state.chosen = block);
        self.draw_soon();
    }

    /// Chooses the block before the chosen one, or the one after it.
    pub fn choose_next(&self, is_up: bool) {
        let chosen = self.with(|state| state.chosen).flatten();
        let next = self.with_terminal(|terminal| {
            let next = beside(chosen, terminal.blocks().last()?.number, is_up)?;
            Some((next, terminal.start(next)?))
        });
        if let Some((next, line)) = next.flatten() {
            self.with(|state| state.show(line));
            self.choose(Some(next));
        } else if !is_up {
            self.choose(None);
        }
    }

    /// Looks for a text, from the last place found or from the end. Says whether it is there.
    pub fn find(&self, text: &str, is_up: bool, is_new: bool) -> bool {
        let found = self.with(|state| {
            let terminal = state.session.as_ref()?.terminal();
            let screen = terminal.screen();
            let from = state.selection.filter(|_| !is_new).map(|last| last.start);
            let from = from.unwrap_or((screen.numbers().end, 0));
            let around = if is_up {
                (screen.numbers().end, 0)
            } else {
                (0, 0)
            };
            let found =
                find(screen, text, from, is_up).or_else(|| find(screen, text, around, is_up));
            drop(terminal);
            if let Some(Selection { start, .. }) = found {
                state.show(start.0);
            }
            state.selection = found;
            found
        });
        self.draw_soon();
        found.flatten().is_some()
    }
}

/// Takes the work since the last picture out of the budget.
fn pay() {
    BUDGET.with(|budget| {
        let mut paid = budget.get();
        paid.pay(Instant::now(), used());
        budget.set(paid);
    });
}

/// The number of the block above or below the chosen one. The first way up is to the one before
/// the last, which still waits for a command.
fn beside(chosen: Option<u32>, last: u32, is_up: bool) -> Option<u32> {
    if is_up {
        chosen.unwrap_or(last).checked_sub(1)
    } else {
        chosen
            .filter(|&chosen| chosen < last)
            .map(|chosen| chosen + 1)
    }
}
