// SPDX-License-Identifier: MIT OR Apache-2.0
//! Moving the cursor, erasing, and making or closing gaps.

use super::{Cursor, Screen};
use crate::history::History;
use crate::line::{Cell, COVERED};
use std::ops::Range;

/// Which part to erase, seen from the cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// From the cursor to the end.
    After,
    /// From the start to the cursor.
    Before,
    /// All of it.
    All,
}

impl Screen {
    /// Moves the cursor to a place, or as near to it as the screen allows.
    pub fn move_to(&mut self, row: usize, column: usize) {
        let rows = if self.is_origin_in_region {
            self.region.clone()
        } else {
            0..self.rows.len()
        };
        self.cursor.row = rows.start.saturating_add(row).min(rows.end - 1);
        self.move_to_column(column);
    }

    /// Moves the cursor to a row, and leaves its column.
    pub fn move_to_row(&mut self, row: usize) {
        self.move_to(row, self.cursor.column);
    }

    /// The place of the cursor as programs count it.
    #[must_use]
    pub fn place_in_region(&self) -> (usize, usize) {
        let start = if self.is_origin_in_region {
            self.region.start
        } else {
            0
        };
        (self.cursor.row.saturating_sub(start), self.cursor.column)
    }

    /// Moves the cursor inside its row.
    pub fn move_to_column(&mut self, column: usize) {
        self.cursor.column = column.min(self.columns - 1);
        self.cursor.is_past_end = false;
    }

    /// Moves up, but not over the start of the region.
    pub fn move_up(&mut self, count: usize) {
        let start = self.region.start;
        let least = if self.cursor.row >= start { start } else { 0 };
        self.cursor.row = self.cursor.row.saturating_sub(count).max(least);
        self.cursor.is_past_end = false;
    }

    /// Moves down, but not over the end of the region.
    pub fn move_down(&mut self, count: usize) {
        let end = self.region.end;
        let most = if self.cursor.row < end {
            end - 1
        } else {
            self.rows.len() - 1
        };
        self.cursor.row = self.cursor.row.saturating_add(count).min(most);
        self.cursor.is_past_end = false;
    }

    /// Moves left, and stays in the row.
    pub fn move_left(&mut self, count: usize) {
        self.move_to_column(self.cursor.column.saturating_sub(count));
    }

    /// Moves right, and stays in the row.
    pub fn move_right(&mut self, count: usize) {
        self.move_to_column(self.cursor.column.saturating_add(count));
    }

    /// Puts back a cursor that was kept. The screen may be smaller by now.
    pub fn restore_cursor(&mut self, kept: Cursor) {
        self.cursor = kept;
        self.look = None;
        self.cursor.row = kept.row.min(self.rows.len() - 1);
        self.cursor.column = kept.column.min(self.columns - 1);
    }

    /// Sets the rows that scroll. Fewer than two rows are refused.
    pub fn set_region(&mut self, start: usize, end: usize) {
        let end = end.min(self.rows.len());
        if start + 1 < end {
            self.region = start..end;
            self.move_to(0, 0);
        }
    }

    /// Goes to the tab stop after this many others.
    pub fn move_to_next_tab(&mut self, count: usize) {
        for _ in 0..count.min(self.columns) {
            let after = self.cursor.column + 1;
            let next = (after..self.columns).find(|&column| self.tabs[column]);
            self.cursor.column = next.unwrap_or(self.columns - 1);
        }
    }

    /// Goes back to the tab stop before this many others.
    pub fn move_to_tab_before(&mut self, count: usize) {
        for _ in 0..count.min(self.columns) {
            let before = (0..self.cursor.column)
                .rev()
                .find(|&column| self.tabs[column]);
            self.move_to_column(before.unwrap_or(0));
        }
    }

    /// Sets or removes a tab stop at the cursor.
    pub fn set_tab(&mut self, is_set: bool) {
        self.tabs[self.cursor.column] = is_set;
    }

    /// Removes every tab stop.
    pub fn clear_tabs(&mut self) {
        self.tabs.fill(false);
    }

    /// Erases part of the row of the cursor.
    pub fn erase_in_row(&mut self, part: Part) {
        let Cursor { row, column, .. } = self.cursor;
        match part {
            Part::After => self.erase_cells(row, column..self.columns),
            Part::Before => self.erase_cells(row, 0..column + 1),
            Part::All => self.erase_cells(row, 0..self.columns),
        }
    }

    /// Erases part of the screen.
    pub fn erase_in_screen(&mut self, part: Part) {
        let row = self.cursor.row;
        let rows = match part {
            Part::After => row + 1..self.rows.len(),
            Part::Before => 0..row,
            Part::All => 0..self.rows.len(),
        };
        if part != Part::All {
            self.erase_in_row(part);
        }
        self.clear_rows(rows);
        self.cursor.is_past_end = false;
    }

    /// Erases this many cells from the cursor on.
    pub fn erase_from_cursor(&mut self, count: usize) {
        let Cursor { row, column, .. } = self.cursor;
        self.erase_cells(row, column..column.saturating_add(count).min(self.columns));
    }

    fn erase_cells(&mut self, row: usize, columns: Range<usize>) {
        self.split_wide(row, columns.start);
        self.split_wide(row, columns.end);
        let blank = Cell::new(' ', self.erased_look());
        let is_to_end = columns.end == self.columns;
        let row = &mut self.rows[row];
        row.cells_to(columns.end)[columns].fill(blank);
        row.is_wrapped &= !is_to_end;
        row.is_short &= !is_to_end;
        self.cursor.is_past_end = false;
    }

    /// Puts a picture over so many cells from the cursor on.
    pub(crate) fn cover(&mut self, count: usize) {
        let Cursor { row, column, .. } = self.cursor;
        let end = column.saturating_add(count).min(self.columns);
        self.erase_cells(row, column..end);
        self.rows[row].cells_to(end)[column..].fill(Cell::new(COVERED, 0));
    }

    /// Makes room at the cursor. What goes over the end of the row is lost.
    pub fn insert_cells(&mut self, count: usize) {
        let (row, column, count) = self.part_at_cursor(count);
        self.split_wide(row, self.columns - count);
        self.cells_after(row, column).rotate_right(count);
        self.erase_cells(row, column..column + count);
    }

    /// The row and column of the cursor, and how many of these cells there are. No wide character
    /// crosses the start.
    fn part_at_cursor(&mut self, count: usize) -> (usize, usize, usize) {
        let Cursor { row, column, .. } = self.cursor;
        self.split_wide(row, column);
        (row, column, count.min(self.columns - column))
    }

    /// Takes cells away at the cursor, and the rest of the row moves left.
    pub fn delete_cells(&mut self, count: usize) {
        let (row, column, count) = self.part_at_cursor(count);
        self.split_wide(row, column + count);
        let emptied = self.columns - count;
        self.cells_after(row, column).rotate_left(count);
        self.erase_cells(row, emptied..self.columns);
    }

    fn cells_after(&mut self, row: usize, column: usize) -> &mut [Cell] {
        &mut self.rows[row].cells_to(self.columns)[column..]
    }

    /// Makes empty rows at the cursor, if it is in the region.
    pub fn insert_rows(&mut self, count: usize) {
        if self.region.contains(&self.cursor.row) {
            self.open_gap(self.cursor.row..self.region.end, count);
            self.move_to_column(0);
        }
    }

    /// Takes rows away at the cursor, if it is in the region.
    pub fn delete_rows(&mut self, count: usize) {
        if self.region.contains(&self.cursor.row) {
            self.close_gap(self.cursor.row..self.region.end, count);
            self.move_to_column(0);
        }
    }

    /// Fills the screen with the letter E, by which people once set up their tubes (DECALN).
    pub fn fill_with_test_letters(&mut self) {
        self.region = 0..self.rows.len();
        for row in 0..self.rows.len() {
            self.rows[row]
                .cells_to(self.columns)
                .fill(Cell::new('E', 0));
        }
        self.move_to(0, 0);
    }

    /// Puts every switch and the region back, and leaves the text.
    pub fn reset_switches(&mut self) {
        self.region = 0..self.rows.len();
        *self.style_mut() = Default::default();
        (self.wraps, self.inserts, self.is_origin_in_region) = (true, false, false);
    }

    /// Empties the screen and puts everything back. The history stays.
    pub fn reset(&mut self) {
        self.reset_switches();
        self.tabs = super::usual_tabs(self.columns);
        self.erase_in_screen(Part::All);
        self.move_to(0, 0);
    }

    /// Forgets the lines above the screen.
    pub fn clear_history(&mut self) {
        self.history.iter_mut().for_each(History::clear);
    }
}
