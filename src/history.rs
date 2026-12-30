// SPDX-License-Identifier: MIT OR Apache-2.0
//! The lines that have left the screen at its top.
//!
//! Lines are kept in pages. When the oldest page is dropped, its room is used for the next one,
//! so a program that writes without end makes no new allocations once the history is full.

use crate::line::{Line, Marks, Row, Run};
use crate::looks::Looks;
use crate::style::Style;
use std::collections::VecDeque;
use std::ops::Range;

/// Lines in a page.
const PAGE: usize = 256;

/// Where a line lies in its page, and what else is known of it.
#[derive(Clone, Copy, Debug)]
struct Entry {
    text_end: u32,
    runs_end: u32,
    stamp: u64,
    marks: Marks,
    is_wrapped: bool,
}

/// A run in a third of its room. The style is a place in the list of the page.
#[derive(Clone, Copy, Debug)]
struct Packed {
    style: u32,
    columns: u16,
    bytes: u16,
}

#[derive(Debug, Default)]
struct Page {
    text: String,
    runs: Vec<Packed>,
    /// Styles in the order in which they came. One may be there twice, as only the latest are
    /// searched.
    styles: Vec<Style>,
    entries: Vec<Entry>,
}

/// How many of the latest styles are searched.
const LATEST: usize = 8;

impl Page {
    /// Ends a line whose text and runs have been added.
    fn end_line(&mut self, is_wrapped: bool, marks: Marks, stamp: u64) {
        let (text_end, runs_end) = (self.text.len() as u32, self.runs.len() as u32);
        self.entries.push(Entry {
            text_end,
            runs_end,
            stamp,
            marks,
            is_wrapped,
        });
    }

    fn line(&self, place: usize) -> Line {
        let entry = self.entries[place];
        let before = place.checked_sub(1).map(|before| self.entries[before]);
        let (text, runs) = before.map_or((0, 0), |before| (before.text_end, before.runs_end));
        let runs = &self.runs[runs as usize..entry.runs_end as usize];
        Line {
            text: self.text[text as usize..entry.text_end as usize].into(),
            runs: runs.iter().map(|run| self.unpacked(run)).collect(),
            is_wrapped: entry.is_wrapped,
            marks: entry.marks,
            stamp: entry.stamp,
        }
    }

    fn unpacked(&self, run: &Packed) -> Run {
        Run {
            style: self.styles[run.style as usize],
            columns: run.columns.into(),
            bytes: run.bytes.into(),
        }
    }

    fn pack(&mut self, run: &Run) {
        let latest = self.styles.iter().rev().take(LATEST);
        let known = latest.enumerate().find(|(_, style)| **style == run.style);
        let back = known.map_or(0, |(back, _)| back);
        if known.is_none() {
            self.styles.push(run.style);
        }
        self.runs.push(Packed {
            style: (self.styles.len() - 1 - back) as u32,
            // A row has 1000 columns at most, and a cell a few bytes.
            columns: run.columns as u16,
            bytes: run.bytes as u16,
        });
    }

    /// Gives back the room that a full page did not need.
    fn fit(&mut self) {
        self.text.shrink_to_fit();
        self.runs.shrink_to_fit();
        self.styles.shrink_to_fit();
    }

    fn clear(&mut self) {
        self.text.clear();
        self.runs.clear();
        self.styles.clear();
        self.entries.clear();
    }
}

/// The last lines. Each has a number that never changes while the width stays.
#[derive(Debug, Default)]
pub struct History {
    /// Only the last page has room left.
    pages: VecDeque<Page>,
    /// The number of the first line of the first page.
    start: u64,
    most: usize,
    /// Empty between two rows, and kept for its room.
    runs: Vec<Run>,
}

impl History {
    /// An empty history that keeps at least this many lines, and less than two pages more.
    #[must_use]
    pub fn new(most: usize) -> Self {
        Self {
            pages: VecDeque::new(),
            start: 0,
            most,
            runs: Vec::new(),
        }
    }

    /// Adds a row at the end, and drops the oldest page when enough lines are left without it.
    pub(crate) fn push(&mut self, row: &Row, looks: &Looks) {
        let mut runs = std::mem::take(&mut self.runs);
        let page = self.page();
        row.write(looks, &mut page.text, &mut runs);
        runs.drain(..).for_each(|run| page.pack(&run));
        page.end_line(row.is_wrapped, row.marks, row.stamp);
        self.runs = runs;
    }

    /// The same for a line.
    pub(crate) fn push_line(&mut self, line: &Line) {
        let page = self.page();
        page.text.push_str(&line.text);
        line.runs.iter().for_each(|run| page.pack(run));
        page.end_line(line.is_wrapped, line.marks, line.stamp);
    }

    /// The page with room for the next line.
    fn page(&mut self) -> &mut Page {
        if self
            .pages
            .back()
            .is_none_or(|page| page.entries.len() == PAGE)
        {
            if let Some(full) = self.pages.back_mut() {
                full.fit();
            }
            let page = self.free_page();
            self.pages.push_back(page);
        }
        let last = self.pages.len() - 1;
        &mut self.pages[last]
    }

    fn free_page(&mut self) -> Page {
        // The new page is empty, so what stays are the full pages after the first.
        if self.pages.len() <= self.most.div_ceil(PAGE) {
            return Page::default();
        }
        self.start += PAGE as u64;
        let mut page = self.pages.pop_front().unwrap_or_default();
        page.clear();
        page
    }

    /// The numbers of all lines.
    #[must_use]
    pub fn numbers(&self) -> Range<u64> {
        let last = self.pages.back().map_or(0, |page| page.entries.len());
        let full = self.pages.len().saturating_sub(1) * PAGE;
        self.start..self.start + (full + last) as u64
    }

    /// The line with this number, if it is still there.
    #[must_use]
    pub fn line(&self, number: u64) -> Option<Line> {
        self.place(number).map(|(page, place)| page.line(place))
    }

    /// The stamp of the line with this number.
    #[must_use]
    pub fn stamp(&self, number: u64) -> Option<u64> {
        self.place(number)
            .map(|(page, place)| page.entries[place].stamp)
    }

    /// What begins at the line with this number.
    #[must_use]
    pub fn marks(&self, number: u64) -> Option<Marks> {
        self.place(number)
            .map(|(page, place)| page.entries[place].marks)
    }

    fn place(&self, number: u64) -> Option<(&Page, usize)> {
        self.numbers().contains(&number).then(|| {
            let place = (number - self.start) as usize;
            (&self.pages[place / PAGE], place % PAGE)
        })
    }

    /// Takes all lines out. The next one gets the number of the first of them.
    pub fn take(&mut self) -> Self {
        let next = Self {
            pages: VecDeque::new(),
            start: self.start,
            most: self.most,
            runs: Vec::new(),
        };
        std::mem::replace(self, next)
    }

    /// Forgets all lines. Their numbers are not used again.
    pub fn clear(&mut self) {
        self.start = self.numbers().end;
        self.pages = VecDeque::new();
    }
}
