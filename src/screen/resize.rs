// SPDX-License-Identifier: MIT OR Apache-2.0
//! A new size. Text that was wrapped is wrapped again. Everything down to the cursor is kept; text
//! below it is lost when it no longer fits, as the cursor stays on the screen.

use super::following::Following;
use super::rows::Rows;
use super::wrapping::Wrapping;
use super::{usual_tabs, Cursor, Screen, LARGEST};
use crate::history::History;
use crate::line::{Cell, Line};
use crate::selection::Place;
use crate::width::width;
use std::ops::Range;

impl Screen {
    /// Takes a new size. Without a history the text is cut, as its program draws it again. With
    /// one, these places stay at their characters.
    pub fn resize(&mut self, rows: usize, columns: usize, places: &mut [Place]) {
        let (rows, columns) = (rows.clamp(1, LARGEST), columns.clamp(1, LARGEST));
        if (rows, columns) == self.size() {
            return;
        }
        if self.history.is_some() {
            self.wrap_again(rows, columns, places);
        } else {
            self.cut(rows, columns);
        }
        self.columns = columns;
        self.region = 0..rows;
        self.tabs = usual_tabs(columns);
        self.restore_cursor(Cursor {
            is_past_end: false,
            ..self.cursor
        });
    }

    fn cut(&mut self, rows: usize, columns: usize) {
        for row in 0..self.rows.len() {
            self.split_wide(row, columns);
            self.rows[row].resize(columns);
        }
        self.rows.resize(rows, columns);
    }

    fn wrap_again(&mut self, rows: usize, columns: usize, places: &mut [Place]) {
        let mut wrapping = Wrapping::new(columns);
        let old = self.history.as_mut().map(History::take).unwrap_or_default();
        let mut following = Following::new(places, old.numbers().start);
        let numbered = |number| old.line(number).map(|line| (number, line));
        for (number, line) in old.numbers().filter_map(numbered) {
            following.meet(number, &wrapping);
            let before = wrapping.lines.len();
            wrapping.add(&line, None, false);
            following.find(before, &wrapping);
            // The cursor comes later, so all but the last rows are in the history already.
            let ready = wrapping.lines.len().saturating_sub(rows);
            wrapping
                .lines
                .drain(..ready)
                .for_each(|line| self.keep_line(line));
            following.leave(ready);
        }
        self.wrap_rows(old.numbers().end, &mut wrapping, &mut following);
        self.show(wrapping, rows, columns);
    }

    /// Adds the rows of the screen, of which the first has this number.
    fn wrap_rows(&self, first: u64, wrapping: &mut Wrapping, following: &mut Following<'_>) {
        let last = self.last_used_row();
        for (row, number) in (0..=last).zip(first..) {
            let column = self.cursor.column + usize::from(self.cursor.is_past_end);
            let cursor = (row == self.cursor.row).then_some(column);
            following.meet(number, wrapping);
            let before = wrapping.lines.len();
            wrapping.add(&self.rows[row].line(&self.looks), cursor, row == last);
            following.find(before, wrapping);
        }
    }

    fn last_used_row(&self) -> usize {
        let is_used = |row| !self.rows[row].is_empty();
        let last = (0..self.rows.len()).rev().find(|&row| is_used(row));
        last.unwrap_or(0).max(self.cursor.row)
    }

    /// Puts the last lines on the screen, and the others into the history.
    fn show(&mut self, mut wrapping: Wrapping, rows: usize, columns: usize) {
        let (row, column) = wrapping.cursor.unwrap_or_default();
        // The cursor stays on the screen, even if there is text below it.
        let above = wrapping.lines.len().saturating_sub(rows).min(row);
        wrapping
            .lines
            .drain(..above)
            .for_each(|line| self.keep_line(line));
        self.rows = Rows::new(rows, columns);
        for (row, line) in wrapping.lines.iter().take(rows).enumerate() {
            self.show_line(row, line, columns);
        }
        (self.cursor.row, self.cursor.column) = (row - above, column);
    }

    fn keep_line(&mut self, mut line: Line) {
        self.last_stamp += 1;
        line.stamp = self.last_stamp;
        self.history
            .iter_mut()
            .for_each(|history| history.push_line(&line));
    }

    /// Shows characters of one look in these columns, and says where the next one goes.
    fn show_run(&mut self, row: usize, place: Range<usize>, text: &str, style: u16) -> usize {
        let mut column = place.start;
        for character in text.chars().filter(|&character| width(character) > 0) {
            let end = column + width(character);
            if end <= place.end {
                let cells = &mut self.rows[row].cells_to(end)[column..];
                cells.fill(Cell::new('\0', style));
                cells[0].character = character;
                column = end;
            }
        }
        column
    }

    fn show_marks(&mut self, row: usize, line: &Line) {
        let is_mark = |&(_, character): &(usize, char)| width(character) == 0;
        for (column, mark) in line.characters().filter(is_mark) {
            self.mark_cell(row, column, mark);
        }
    }

    /// Writes a line into an empty row. The marks come last, as each may give the styles new
    /// numbers.
    fn show_line(&mut self, row: usize, line: &Line, columns: usize) {
        let (mut column, mut rest) = (0, &*line.text);
        for run in &line.runs {
            let (own, after) = rest.split_at(run.bytes as usize);
            rest = after;
            let style = self.numbered(|looks| looks.of_style(run.style));
            column = self.show_run(row, column..columns, own, style);
        }
        self.show_marks(row, line);
        let row = &mut self.rows[row];
        (row.is_wrapped, row.is_short) = (line.is_wrapped, line.is_wrapped && column < columns);
        row.marks = line.marks;
    }
}
