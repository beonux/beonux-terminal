// SPDX-License-Identifier: MIT OR Apache-2.0
//! Cuts lines of one width into lines of another.

use crate::line::{Line, Marks, Run, COVERED};
use crate::width::width;
use std::collections::VecDeque;

/// A line as the program wrote it, collected from the rows that it was wrapped into.
#[derive(Default)]
struct Open {
    text: String,
    runs: Vec<Run>,
    columns: usize,
    /// Of the first row, once there is one.
    marks: Option<Marks>,
    /// How many columns come before the cursor, if it is in this line.
    cursor: Option<usize>,
}

/// Lines of the new width, in their order.
pub struct Wrapping {
    columns: usize,
    open: Open,
    /// Lines that are ready.
    pub lines: VecDeque<Line>,
    /// Which of the ready lines has the cursor, and in which column.
    pub cursor: Option<(usize, usize)>,
}

/// A line that is being filled.
#[derive(Default)]
struct Piece {
    text: String,
    runs: Vec<Run>,
    columns: usize,
}

impl Piece {
    fn add(&mut self, character: char, columns: usize, run: &Run) {
        self.text.push(character);
        self.columns += columns;
        let (columns, bytes) = (columns as u32, character.len_utf8() as u32);
        match self.runs.last_mut() {
            Some(last) if last.style == run.style => {
                last.columns += columns;
                last.bytes += bytes;
            }
            _ => self.runs.push(Run {
                style: run.style,
                columns,
                bytes,
            }),
        }
    }
}

impl Wrapping {
    pub fn new(columns: usize) -> Self {
        Self {
            columns,
            open: Open::default(),
            lines: VecDeque::new(),
            cursor: None,
        }
    }

    /// How many columns of the line that goes on are here already.
    pub const fn open_columns(&self) -> usize {
        self.open.columns
    }

    /// Adds a line of the old width. The cursor may be in one of its columns, or to its right.
    pub fn add(&mut self, line: &Line, cursor: Option<usize>, is_last: bool) {
        let open = &mut self.open;
        open.marks.get_or_insert(line.marks);
        open.cursor = open.cursor.or(cursor.map(|column| open.columns + column));
        open.text.push_str(&line.text);
        open.runs.extend_from_slice(&line.runs);
        open.columns += line.columns();
        if !line.is_wrapped || is_last {
            let open = std::mem::take(&mut self.open);
            self.cut(open);
        }
    }

    fn cut(&mut self, open: Open) {
        let first = self.lines.len();
        let mut start = 0;
        if open.columns <= self.columns {
            // Most lines fit, and nothing in them has to be looked at.
            self.push(
                Piece {
                    text: open.text,
                    runs: open.runs,
                    columns: open.columns,
                },
                false,
            );
        } else {
            start = self.cut_long(&open);
        }
        self.lines[first].marks = open.marks.unwrap_or_default();
        // To the right of the text the cursor is in the last line.
        if let Some(place) = open.cursor.filter(|&place| place >= start) {
            self.cursor = Some((self.lines.len() - 1, place - start));
        }
    }

    /// Cuts a line that does not fit, and says at which of its columns the last part starts.
    fn cut_long(&mut self, open: &Open) -> usize {
        let (mut start, mut piece, mut rest) = (0, Piece::default(), &*open.text);
        for run in &open.runs {
            let (own, after) = rest.split_at(run.bytes as usize);
            rest = after;
            for character in own.chars() {
                let columns = width(character);
                // What does not fit of a picture is cut and not put into the next line.
                if character == COVERED && piece.columns == self.columns {
                    start += 1;
                    continue;
                }
                if piece.columns > 0 && piece.columns + columns > self.columns {
                    let end = start + piece.columns;
                    self.find_cursor(open.cursor, start..end);
                    self.push(std::mem::take(&mut piece), true);
                    start = end;
                }
                piece.add(character, columns, run);
            }
        }
        self.push(piece, false);
        start
    }

    fn find_cursor(&mut self, cursor: Option<usize>, columns: std::ops::Range<usize>) {
        if let Some(place) = cursor.filter(|place| columns.contains(place)) {
            self.cursor = Some((self.lines.len(), place - columns.start));
        }
    }

    fn push(&mut self, piece: Piece, is_wrapped: bool) {
        self.lines.push_back(Line {
            text: piece.text.into(),
            runs: piece.runs.into(),
            is_wrapped,
            marks: Marks::default(),
            stamp: 0,
        });
    }
}
