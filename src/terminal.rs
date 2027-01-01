// SPDX-License-Identifier: MIT OR Apache-2.0
//! A whole terminal: it obeys what programs write, and answers what they ask.

mod commands;
mod kept;
mod links;
mod modes;
mod notices;
mod orders;
mod pictures;

pub use modes::{Modes, Mouse};
pub use notices::{is_shown, Note, Progress, Status};
pub use pictures::Shown;

use crate::block::Blocks;
use crate::colours::{Colours, Theme};
use crate::history::History;
use crate::line::Marks;
use crate::pictures::Pictures;
use crate::reader::{Reader, Receiver, Sequence};
use crate::screen::{Cursor, Screen};
use crate::selection::{text_of, Place};
use links::Links;
use notices::Pieces;
use pictures::Coming;

/// The most answers, in bytes, that wait for a program that does not read them.
pub const MOST_ANSWERS: usize = 1 << 16;
/// The size of a cell, until the window says it.
const CELL: [u32; 2] = [8, 21];
/// The most events that wait for the window.
const MOST_EVENTS: usize = 256;

/// Something that the window should know or do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// The program asks for attention.
    Bell,
    /// The title has changed.
    Title,
    /// The program wants this text on the clipboard.
    Copy(String),
    /// A block began, ran or ended.
    Block,
    /// The command of this block has ended.
    Ended(u32),
    /// The program tells a person something.
    Note(Note),
    /// The program has come further, or shows no progress any more.
    Progress,
    /// The program does something else, or does not say any more what it does.
    Status,
}

/// The shape of the cursor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Shape {
    #[default]
    Block,
    Underline,
    Bar,
}

/// The state of one session.
#[derive(Debug)]
pub struct Terminal {
    reader: Option<Reader>,
    state: State,
}

/// Everything except the reader, which calls it.
#[derive(Debug)]
struct State {
    main: Screen,
    alternate: Option<Screen>,
    /// The cursors that `ESC 7` keeps, one for each screen.
    kept: [Cursor; 2],
    modes: Modes,
    title: String,
    titles: Vec<String>,
    folder: Option<String>,
    shape: Shape,
    blinks: bool,
    colours: Colours,
    blocks: Blocks,
    links: Links,
    /// Where the typed command begins: the number of its line, and its column.
    typed_from: Option<(u64, usize)>,
    /// Which of the two sets of characters draw lines, and which is in use.
    draws_lines: [bool; 2],
    set_in_use: usize,
    last_character: char,
    answers: Vec<u8>,
    events: Vec<Event>,
    progress: Option<Progress>,
    status: Option<Status>,
    /// The notice that comes in pieces.
    pieces: Pieces,
    /// The picture that comes in pieces.
    coming: Option<Coming>,
    pictures: Pictures,
    /// Width and height of a cell in pixels.
    cell: [u32; 2],
}

impl Terminal {
    /// A new session of this size, which keeps this many lines above the screen.
    #[must_use]
    pub fn new(rows: usize, columns: usize, kept_lines: usize, theme: Theme) -> Self {
        let main = Screen::new(rows, columns, Some(History::new(kept_lines)));
        let state = State {
            main,
            alternate: None,
            kept: Default::default(),
            modes: Modes::default(),
            title: String::new(),
            titles: Vec::new(),
            folder: None,
            shape: Shape::default(),
            blinks: true,
            colours: Colours::new(theme),
            blocks: Blocks::default(),
            links: Links::default(),
            typed_from: None,
            draws_lines: [false; 2],
            set_in_use: 0,
            last_character: ' ',
            answers: Vec::new(),
            events: Vec::new(),
            progress: None,
            status: None,
            pieces: Pieces::default(),
            coming: None,
            pictures: Pictures::default(),
            cell: CELL,
        };
        Self {
            reader: Some(Reader::new()),
            state,
        }
    }

    /// Obeys what a program has written.
    pub fn write(&mut self, bytes: &[u8]) {
        let mut reader = self.reader.take().unwrap_or_default();
        reader.read(bytes, &mut self.state);
        self.reader = Some(reader);
    }

    /// Takes a new size.
    pub fn resize(&mut self, rows: usize, columns: usize) {
        self.resize_following(rows, columns, &mut []);
    }

    /// Takes a new size. These places of the usual screen stay at their characters.
    pub fn resize_following(&mut self, rows: usize, columns: usize, places: &mut [Place]) {
        let old = *self.state.main.cursor();
        self.state.main.resize(rows, columns, places);
        self.state.move_kept(old.row);
        self.state
            .alternate
            .iter_mut()
            .for_each(|screen| screen.resize(rows, columns, &mut []));
        self.state.typed_from = None;
    }

    /// The screen that is shown.
    #[must_use]
    pub fn screen(&self) -> &Screen {
        self.state.alternate.as_ref().unwrap_or(&self.state.main)
    }

    /// The screen that is shown, to give its rows their stamps.
    pub fn screen_mut(&mut self) -> &mut Screen {
        self.state.screen()
    }

    /// Whether a program uses the whole window, such as an editor.
    #[must_use]
    pub const fn is_alternate(&self) -> bool {
        self.state.alternate.is_some()
    }

    /// What programs have switched on.
    #[must_use]
    pub const fn modes(&self) -> &Modes {
        &self.state.modes
    }

    /// The title that the program has chosen, or nothing.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.state.title
    }

    /// The folder that the shell is in, if it has told it.
    #[must_use]
    pub fn folder(&self) -> Option<&str> {
        self.state.folder.as_deref()
    }

    /// The shape of the cursor, and whether it blinks.
    #[must_use]
    pub const fn cursor_look(&self) -> (Shape, bool) {
        (self.state.shape, self.state.blinks)
    }

    /// The colours in use.
    #[must_use]
    pub const fn colours(&self) -> &Colours {
        &self.state.colours
    }

    /// Takes the colours of another theme.
    pub fn set_theme(&mut self, theme: Theme) {
        let was_dark = self.state.is_dark();
        self.state.colours.set_theme(theme);
        if self.state.modes.tells_theme && self.state.is_dark() != was_dark {
            self.state.answer_theme();
        }
    }

    /// The commands of this session.
    #[must_use]
    pub const fn blocks(&self) -> &Blocks {
        &self.state.blocks
    }

    /// The number of the block that this line belongs to, if there is one.
    #[must_use]
    pub fn block_at(&self, line: u64) -> Option<u32> {
        let main = &self.state.main;
        let lines = main.numbers().start..=line;
        let marks = lines.rev().filter_map(|number| main.marks(number));
        marks.map(|marks| marks.block).find(|&block| block > 0)
    }

    /// The line where this block begins, if it is still there.
    #[must_use]
    pub fn start(&self, block: u32) -> Option<u64> {
        let main = &self.state.main;
        let is_start = |number: &u64| {
            main.marks(*number)
                .is_some_and(|marks| marks.block == block)
        };
        main.numbers().find(is_start)
    }

    /// What the command of this block has written, as far as the lines are still there.
    #[must_use]
    pub fn output(&self, block: u32) -> Option<String> {
        let main = &self.state.main;
        let start = self.start(block)?;
        let begins =
            |number: u64, wanted: fn(Marks) -> bool| main.marks(number).is_some_and(wanted);
        let end = main.numbers().end;
        let after = (start + 1..end).find(|&number| begins(number, |marks| marks.block > 0));
        // A command that wrote nothing has no output line before the next prompt.
        let after = after.unwrap_or(end);
        let first = (start + 1..after).find(|&number| begins(number, |marks| marks.is_output))?;
        let last = after - 1;
        let text = text_of(main, first..=last, |_, _| 0..usize::MAX);
        Some(text.trim_end_matches('\n').to_owned())
    }

    /// How far the program has come, if it says so.
    #[must_use]
    pub const fn progress(&self) -> Option<Progress> {
        self.state.progress
    }

    /// What the program does, if it says so.
    #[must_use]
    pub const fn status(&self) -> Option<Status> {
        self.state.status
    }

    /// The address behind a link number of a style.
    #[must_use]
    pub fn link(&self, number: u16) -> Option<&str> {
        self.state.links.address(number)
    }

    /// Takes the answers, which the window then writes to the program.
    pub fn take_answers(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.state.answers)
    }

    /// Takes the events since the last call.
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.state.events)
    }
}

impl State {
    fn screen(&mut self) -> &mut Screen {
        self.alternate.as_mut().unwrap_or(&mut self.main)
    }

    fn answer(&mut self, text: &str) {
        if self.answers.len() + text.len() <= MOST_ANSWERS {
            self.answers.extend_from_slice(text.as_bytes());
        }
    }

    /// Tells the window. The same news twice in a row is told once.
    fn tell(&mut self, event: Event) {
        if self.events.last() != Some(&event) && self.events.len() < MOST_EVENTS {
            self.events.push(event);
        }
    }

    /// Everything as at the start, but the history and the blocks stay.
    fn reset(&mut self) {
        self.alternate = None;
        self.modes = Modes::default();
        self.kept = Default::default();
        self.draws_lines = [false; 2];
        self.set_in_use = 0;
        (self.shape, self.blinks) = (Shape::default(), true);
        self.show_progress(None);
        self.show_status(None);
        self.coming = None;
        self.pictures.clear();
        self.main.reset();
    }
}

impl Receiver for State {
    fn print(&mut self, text: &str) {
        let draws_lines = self.draws_lines[self.set_in_use];
        let screen = self.alternate.as_mut().unwrap_or(&mut self.main);
        if draws_lines {
            text.chars()
                .map(line_character)
                .for_each(|character| screen.put(character));
        } else {
            screen.print(text);
        }
        self.last_character = text.chars().next_back().unwrap_or(self.last_character);
    }

    fn control(&mut self, byte: u8) {
        match byte {
            0x07 => self.tell(Event::Bell),
            0x08 => self.screen().move_left(1),
            b'\t' => self.screen().move_to_next_tab(1),
            b'\n' | 0x0B | 0x0C => self.feed_line(),
            b'\r' => self.screen().move_to_column(0),
            0x0E => self.set_in_use = 1,
            0x0F => self.set_in_use = 0,
            _ => {}
        }
    }

    fn escape(&mut self, between: Option<u8>, last: u8) {
        self.obey_escape(between, last);
    }

    fn sequence(&mut self, sequence: &Sequence) {
        self.obey_sequence(sequence);
    }

    fn command(&mut self, bytes: &[u8]) {
        self.obey_command(bytes);
    }

    fn device(&mut self, bytes: &[u8]) {
        self.obey_device(bytes);
    }

    fn application(&mut self, bytes: &[u8]) {
        self.obey_application(bytes);
    }
}

/// The character that the line drawing set of the VT100 has in the place of this one.
fn line_character(character: char) -> char {
    const LINES: [char; 31] = [
        '◆', '▒', '␉', '␌', '␍', '␊', '°', '±', '␤', '␋', '┘', '┐', '┌', '└', '┼', '⎺', '⎻', '─',
        '⎼', '⎽', '├', '┤', '┴', '┬', '│', '≤', '≥', 'π', '≠', '£', '·',
    ];
    let place = (character as usize).checked_sub('`' as usize);
    place
        .and_then(|place| LINES.get(place).copied())
        .unwrap_or(character)
}
