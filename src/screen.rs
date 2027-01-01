// SPDX-License-Identifier: MIT OR Apache-2.0
//! The rows that programs write to, and the place where they write.

mod edit;
mod following;
mod look;
mod resize;
mod rows;
mod wrapping;

pub use edit::Part;

use crate::history::History;
use crate::line::{Cell, Line, Marks, Row, GROUP};
use crate::looks::Looks;
use crate::style::Style;
use crate::width::width;
use rows::Rows;
use std::ops::Range;

const TAB: usize = 8;
/// The largest screen in each direction, so that a wrong size cannot ask for all memory.
pub const LARGEST: usize = 1000;

/// Where the next character goes, and how it will look.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cursor {
    /// From the top, beginning with 0.
    pub row: usize,
    /// From the left, beginning with 0.
    pub column: usize,
    /// The look of the next character.
    pub style: Style,
    /// Whether the last column is full, so that the next character begins a new row.
    pub is_past_end: bool,
}

/// A screen, with or without a history.
#[derive(Debug)]
pub struct Screen {
    rows: Rows,
    columns: usize,
    /// The cursor. Its place is always on the screen.
    cursor: Cursor,
    /// The rows that scroll.
    region: Range<usize>,
    tabs: Vec<bool>,
    history: Option<History>,
    last_stamp: u64,
    looks: Looks,
    /// The number of the style of the cursor, once it is known.
    look: Option<u16>,
    /// Whether a full row goes on in the next one (DECAWM).
    pub wraps: bool,
    /// Whether a new character pushes the others to the right (IRM).
    pub inserts: bool,
    /// Whether places count from the top of the region (DECOM).
    pub is_origin_in_region: bool,
}

/// Writes one character into as many cells as it is wide. The second one of two holds nothing.
fn write_character(cells: &mut [Cell], character: char, style: u16) {
    cells.fill(Cell::new('\0', style));
    cells[0] = Cell::new(character, style);
}

impl Screen {
    /// An empty screen. The size is kept between 1 and [`LARGEST`].
    #[must_use]
    pub fn new(rows: usize, columns: usize, history: Option<History>) -> Self {
        let (rows, columns) = (rows.clamp(1, LARGEST), columns.clamp(1, LARGEST));
        Self {
            rows: Rows::new(rows, columns),
            columns,
            cursor: Cursor::default(),
            region: 0..rows,
            tabs: usual_tabs(columns),
            history,
            last_stamp: 0,
            looks: Looks::default(),
            look: Some(0),
            wraps: true,
            inserts: false,
            is_origin_in_region: false,
        }
    }

    /// How many rows and columns it has.
    #[must_use]
    pub fn size(&self) -> (usize, usize) {
        (self.rows.len(), self.columns)
    }

    /// Where the next character goes.
    #[must_use]
    pub const fn cursor(&self) -> &Cursor {
        &self.cursor
    }

    /// The look of the next characters.
    pub fn style_mut(&mut self) -> &mut Style {
        self.look = None;
        &mut self.cursor.style
    }

    /// The numbers of all lines, from the oldest in the history to the last on the screen.
    #[must_use]
    pub fn numbers(&self) -> Range<u64> {
        let first = self
            .history
            .as_ref()
            .map_or(0, |history| history.numbers().start);
        first..self.top() + self.rows.len() as u64
    }

    /// The number after the last line that has text or the cursor.
    #[must_use]
    pub fn end(&self) -> u64 {
        let used = self
            .rows
            .iter()
            .rposition(|row| !row.is_empty())
            .unwrap_or(0);
        self.top() + used.max(self.cursor.row) as u64 + 1
    }

    /// The number of the first line on the screen.
    #[must_use]
    pub fn top(&self) -> u64 {
        self.history
            .as_ref()
            .map_or(0, |history| history.numbers().end)
    }

    /// The line with this number, from the history or the screen.
    #[must_use]
    pub fn line(&self, number: u64) -> Option<Line> {
        match number.checked_sub(self.top()) {
            Some(row) => self
                .rows
                .get(usize::try_from(row).unwrap_or(usize::MAX))
                .map(|row| row.line(&self.looks)),
            None => self
                .history
                .as_ref()
                .and_then(|history| history.line(number)),
        }
    }

    /// What begins at the line with this number.
    #[must_use]
    pub fn marks(&self, number: u64) -> Option<Marks> {
        match number.checked_sub(self.top()) {
            Some(row) => self
                .rows
                .get(usize::try_from(row).unwrap_or(usize::MAX))
                .map(|row| row.marks),
            None => self
                .history
                .as_ref()
                .and_then(|history| history.marks(number)),
        }
    }

    /// The stamp of the line with this number. The same stamp means the same look.
    #[must_use]
    pub fn stamp(&self, number: u64) -> Option<u64> {
        match number.checked_sub(self.top()) {
            Some(row) => self
                .rows
                .get(usize::try_from(row).unwrap_or(usize::MAX))
                .map(|row| row.stamp),
            None => self
                .history
                .as_ref()
                .and_then(|history| history.stamp(number)),
        }
    }

    /// Gives every row that has changed a new stamp. Call it before drawing.
    pub fn stamp_changes(&mut self) {
        for row in self.rows.iter_mut().filter(|row| row.stamp == 0) {
            self.last_stamp += 1;
            row.stamp = self.last_stamp;
        }
    }

    /// The row of the cursor, which is then changed.
    pub(crate) fn current_row(&mut self) -> &mut Row {
        self.row(self.cursor.row)
    }

    /// Takes the mark of this block away from the rows of the screen.
    pub(crate) fn unmark(&mut self, block: u32) {
        let marked = self.rows.iter_mut().filter(|row| row.marks.block == block);
        for row in marked {
            row.marks.block = 0;
            row.marks.is_output = false;
            row.stamp = 0;
        }
    }

    fn row(&mut self, row: usize) -> &mut Row {
        let row = &mut self.rows[row];
        row.stamp = 0;
        row
    }

    /// Writes text without controls.
    pub fn print(&mut self, mut text: &str) {
        while !text.is_empty() {
            let length = ascii_length(text);
            let (simple, rest) = text.split_at(length);
            self.print_simple(simple.as_bytes());
            let length = rest
                .bytes()
                .position(|byte| byte.is_ascii())
                .unwrap_or(rest.len());
            let (other, rest) = rest.split_at(length);
            self.print_other(other);
            text = rest;
        }
    }

    /// Writes text of other languages. Characters for which there is room are written together.
    fn print_other(&mut self, text: &str) {
        let mut ready = [Cell::PLAIN; GROUP];
        let mut length = 0;
        for character in text.chars() {
            let columns = width(character);
            let end = length + columns;
            if columns == 0 || end > self.room().min(GROUP) {
                self.write_ready(&ready[..length]);
                length = 0;
                self.put(character);
                continue;
            }
            write_character(&mut ready[length..end], character, self.look());
            length = end;
        }
        self.write_ready(&ready[..length]);
    }

    /// How many columns can be written at once, without a new row or a push to the right.
    fn room(&self) -> usize {
        if self.inserts || self.cursor.is_past_end {
            0
        } else {
            self.columns - self.cursor.column
        }
    }

    /// Writes cells for which there is room.
    fn write_ready(&mut self, ready: &[Cell]) {
        if ready.is_empty() {
            return;
        }
        let Cursor { row, column, .. } = self.cursor;
        let end = column + ready.len();
        self.split_wide(row, column);
        self.split_wide(row, end);
        self.rows[row].cells_to(end)[column..].copy_from_slice(ready);
        self.move_past(end);
    }

    /// Writes ASCII, as much of a row at once as there is room for.
    fn print_simple(&mut self, mut text: &[u8]) {
        if self.inserts || !self.wraps {
            return text.iter().for_each(|&byte| self.put(char::from(byte)));
        }
        while !text.is_empty() {
            if self.cursor.is_past_end {
                self.wrap();
            }
            let room = self.columns - self.cursor.column;
            let (now, rest) = text.split_at(text.len().min(room));
            self.write_simple(now);
            text = rest;
        }
    }

    /// Writes ASCII for which there is room.
    #[inline]
    fn write_simple(&mut self, text: &[u8]) {
        let style = self.look();
        let Cursor { row, column, .. } = self.cursor;
        let end = column + text.len();
        self.split_wide(row, column);
        self.split_wide(row, end);
        let cells = &mut self.rows[row].cells_to(end)[column..];
        for (cell, &byte) in cells.iter_mut().zip(text) {
            *cell = Cell::new(char::from(byte), style);
        }
        self.move_past(end);
    }

    /// Goes to the start of the next row, because this one is full.
    fn wrap(&mut self) {
        self.current_row().is_wrapped = true;
        self.cursor.column = 0;
        self.feed_line();
    }

    /// The cursor after a character that ends before this column.
    fn move_past(&mut self, end: usize) {
        self.cursor.is_past_end = end == self.columns;
        self.cursor.column = end.min(self.columns - 1);
    }

    /// Writes one character and moves on.
    pub fn put(&mut self, character: char) {
        let columns = width(character);
        if columns == 0 {
            self.add_mark(character);
            return;
        }
        // On a screen of one column nothing wide has room.
        if columns > self.columns {
            return;
        }
        self.make_room(columns);
        if self.inserts {
            self.insert_cells(columns);
        }
        self.write_cells(character, columns);
    }

    /// Moves the cursor to where a character with this many columns fits.
    fn make_room(&mut self, columns: usize) {
        let last = self.columns - columns;
        let has_room = !self.cursor.is_past_end && self.cursor.column <= last;
        if self.wraps && !has_room {
            self.current_row().is_short = !self.cursor.is_past_end;
            self.wrap();
        }
        self.cursor.column = self.cursor.column.min(last);
    }

    fn write_cells(&mut self, character: char, columns: usize) {
        let style = self.look();
        let Cursor { row, column, .. } = self.cursor;
        self.split_wide(row, column);
        self.split_wide(row, column + columns);
        let cells = self.rows[row].cells_to(column + columns);
        write_character(&mut cells[column..], character, style);
        self.move_past(column + columns);
    }

    /// Blanks a wide character that a change at this column would cut in two.
    fn split_wide(&mut self, row: usize, column: usize) {
        let row = &mut self.rows[row];
        if column > 0 && row.cells().get(column).is_some_and(Cell::is_second_half) {
            let cells = row.cells_to(column + 1);
            cells[column - 1].character = ' ';
            cells[column].character = ' ';
        }
    }

    fn add_mark(&mut self, mark: char) {
        let Cursor {
            row,
            column,
            is_past_end,
            ..
        } = self.cursor;
        let Some(column) = (column + usize::from(is_past_end)).checked_sub(1) else {
            return;
        };
        let is_second = self.rows[row].cells()[column].is_second_half();
        self.mark_cell(row, column.saturating_sub(usize::from(is_second)), mark);
    }

    /// Adds a mark to a character that is there, if it has room for one more.
    fn mark_cell(&mut self, row: usize, column: usize, mark: char) {
        let mut marks = self.looks.marks(self.rows[row].cells()[column].marks);
        let Some(room) = marks.iter_mut().find(|room| **room == '\0') else {
            return;
        };
        *room = mark;
        let marks = self.numbered(|looks| looks.of_marks(marks));
        self.rows[row].cells_to(column + 1)[column].marks = marks;
    }

    /// Goes one row down, and scrolls at the end of the region.
    pub fn feed_line(&mut self) {
        self.cursor.is_past_end = false;
        if self.cursor.row + 1 == self.region.end {
            self.scroll_up(1);
        } else if self.cursor.row + 1 < self.rows.len() {
            self.cursor.row += 1;
        }
    }

    /// Goes one row up, and scrolls at the start of the region.
    pub fn feed_line_back(&mut self) {
        self.cursor.is_past_end = false;
        if self.cursor.row == self.region.start {
            self.scroll_down(1);
        } else {
            self.cursor.row = self.cursor.row.saturating_sub(1);
        }
    }

    /// Moves the text of the region up. What leaves the top of the screen goes into the history.
    pub fn scroll_up(&mut self, count: usize) {
        let region = self.region.clone();
        let count = count.min(region.len());
        if region.start == 0 {
            (0..count).for_each(|row| self.keep_row(row));
        }
        self.close_gap(region, count);
    }

    /// Moves the text of the region down. What leaves it is lost.
    pub fn scroll_down(&mut self, count: usize) {
        self.open_gap(self.region.clone(), count);
    }

    /// Writes a row into the history, if this screen has one.
    fn keep_row(&mut self, row: usize) {
        let Some(history) = &mut self.history else {
            return;
        };
        let row = &mut self.rows[row];
        if row.stamp == 0 {
            self.last_stamp += 1;
            row.stamp = self.last_stamp;
        }
        history.push(row, &self.looks);
    }

    /// Takes the first rows of this range away, and leaves empty ones at its end.
    fn close_gap(&mut self, range: Range<usize>, count: usize) {
        let count = count.min(range.len());
        self.rows.rotate_up(range.clone(), count);
        self.clear_rows(range.end - count..range.end);
    }

    /// Makes empty rows at the start of this range, and loses the last ones.
    fn open_gap(&mut self, range: Range<usize>, count: usize) {
        let count = count.min(range.len());
        self.rows.rotate_down(range.clone(), count);
        self.clear_rows(range.start..range.start + count);
    }

    fn clear_rows(&mut self, rows: Range<usize>) {
        let style = self.erased_look();
        rows.for_each(|row| self.rows[row].clear(style));
    }
}

/// How many bytes come before the first character that is not ASCII. Nearly always all of them,
/// which the standard library finds out many bytes at a time.
fn ascii_length(text: &str) -> usize {
    if text.is_ascii() {
        text.len()
    } else {
        text.bytes().take_while(u8::is_ascii).count()
    }
}

fn usual_tabs(columns: usize) -> Vec<bool> {
    (0..columns).map(|column| column % TAB == 0).collect()
}
