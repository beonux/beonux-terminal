// SPDX-License-Identifier: MIT OR Apache-2.0
//! What a view knows.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::process::Command;
use std::rc::Rc;
use std::time::Instant;

use beonux_terminal::colours::Colours;
use beonux_terminal::layout::{Measures, Placed, Position};
use beonux_terminal::selection::{Place, Selection};
use beonux_terminal::settings::Settings;
use beonux_terminal_session::Size;
use gtk::gsk::RenderNode;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, glib};

use super::ending::Hold;
use super::glyphs::{self, Fonts};
use super::paint::Drawn;
use super::Notice;
use crate::session::Session;
use crate::theme::Palette;

/// Left and right of the text.
pub const SIDE: f64 = 21.0;

/// Hears what the window should know.
type Listener = Rc<dyn Fn(Notice)>;

/// What [`super::View`] is made of.
#[derive(Default)]
pub struct Imp {
    pub state: RefCell<Option<State>>,
    pub notice: RefCell<Option<Listener>>,
    /// A new picture is on its way.
    pub is_waiting: Cell<bool>,
    /// The program has written something that no picture shows yet.
    pub is_late: Cell<bool>,
    pub hold: Cell<Hold>,
    pub method: gtk::IMMulticontext,
}

#[glib::object_subclass]
impl ObjectSubclass for Imp {
    const NAME: &'static str = "BeonuxTerminalView";
    type Type = super::View;
    type ParentType = gtk::Widget;

    fn class_init(class: &mut Self::Class) {
        class.set_accessible_role(gtk::AccessibleRole::Terminal);
    }
}

impl ObjectImpl for Imp {}

impl WidgetImpl for Imp {
    fn size_allocate(&self, width: i32, height: i32, baseline: i32) {
        self.parent_size_allocate(width, height, baseline);
        let view = self.obj();
        let scale = view
            .native()
            .and_then(|native| native.surface())
            .map_or(1.0, |surface| surface.scale());
        let letters = view.with(|state| state.settings.letters);
        letters.inspect(|letters| glyphs::keep_whole(letters * scale));
        let context = view.pango_context();
        let size = view.with(|state| {
            let size = state.fit(&context, scale, width.into(), height.into());
            (size != state.size || state.command.is_some()).then_some(size)
        });
        if let Some(size) = size.flatten() {
            view.take_size(size);
        }
        view.draw_soon();
    }

    fn snapshot(&self, snapshot: &gtk::Snapshot) {
        let state = self.state.borrow();
        if let Some(picture) = state.as_ref().and_then(|state| state.picture.as_ref()) {
            snapshot.append_node(picture);
        }
    }
}

pub struct State {
    pub session: Option<Session>,
    /// The program, until it starts.
    pub command: Option<Command>,
    pub size: Size,
    pub palette: Palette,
    /// The letters, and how many lines are kept above the screen.
    pub settings: Settings,
    pub fonts: Option<Fonts>,
    pub scale: f64,
    pub position: Position,
    pub selection: Option<Selection>,
    pub chosen: Option<u32>,
    /// What an input method has not finished.
    pub unfinished: String,
    /// Lines that did not change since the last picture, by their number, with their stamp.
    pub lines: HashMap<u64, (u64, Drawn)>,
    pub colours: Option<Colours>,
    pub was_alternate: bool,
    /// Where the lines are in the last picture.
    pub placed: Vec<Placed>,
    pub picture: Option<RenderNode>,
    /// Since when a program has been in the middle of a picture.
    pub drawing_since: Option<Instant>,
    /// Pixels that a wheel has turned and that are less than a line.
    pub turned: f64,
    /// Where the cursor is, for an input method.
    pub cursor: Option<gdk::Rectangle>,
    /// Where the button went down.
    pub pointer: Option<Place>,
    /// When the last picture was made.
    pub drawn_at: Option<Instant>,
    /// When a person has typed the last time.
    pub acted_at: Option<Instant>,
    /// A person has typed since the last picture.
    pub awaits_answer: bool,
    /// Where a finger or button went down, until it goes up.
    pub pressed: Option<Place>,
    /// Where on the view a finger went down.
    pub touched: (f64, f64),
    /// Where the pointer is, for a program that hears the wheel.
    pub hovered: (f64, f64),
}

impl State {
    pub fn new(command: Command, palette: Palette, settings: Settings) -> Self {
        Self {
            session: None,
            command: Some(command),
            size: Size::default(),
            palette,
            settings,
            fonts: None,
            scale: 1.0,
            position: Position::default(),
            selection: None,
            chosen: None,
            unfinished: String::new(),
            lines: HashMap::new(),
            colours: None,
            was_alternate: false,
            placed: Vec::new(),
            picture: None,
            drawing_since: None,
            turned: 0.0,
            cursor: None,
            pointer: None,
            drawn_at: None,
            acted_at: None,
            awaits_answer: false,
            pressed: None,
            touched: (0.0, 0.0),
            hovered: (0.0, 0.0),
        }
    }

    /// Draws every line anew with the next picture.
    pub fn forget(&mut self) {
        self.lines.clear();
    }

    /// The sizes around the lines, all golden steps.
    pub fn measures(&self) -> Measures {
        let line = self
            .fonts
            .as_ref()
            .map_or(21.0, |fonts| f64::from(fonts.height));
        Measures {
            line,
            around_block: 13.0,
            above_output: 5.0,
            below_last: 21.0,
        }
    }

    /// How many letters fit.
    fn fit(&mut self, context: &gtk::pango::Context, scale: f64, width: f64, height: f64) -> Size {
        if self.fonts.is_none() || (self.scale - scale).abs() > f64::EPSILON {
            self.fonts = Some(Fonts::new(context, &self.settings, scale));
            self.scale = scale;
            self.forget();
        }
        let cell = self
            .fonts
            .as_ref()
            .map_or(8.0, |fonts| f64::from(fonts.width));
        let columns = ((width - 2.0 * SIDE) / cell).max(1.0);
        Size {
            rows: self.measures().rows(height) as u16,
            columns: columns as u16,
            width: (width * scale) as u16,
            height: (height * scale) as u16,
        }
    }

    /// Scrolls until this line can be seen.
    pub fn show(&mut self, line: u64) {
        let is_seen = |placed: &Placed| placed.number == line && placed.top >= 0.0;
        if !self.placed.iter().any(is_seen) {
            self.position = Position::at(line + u64::from(self.size.rows / 2));
        }
    }
}
