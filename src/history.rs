// SPDX-License-Identifier: MIT OR Apache-2.0
//! The lines that have left the screen at its top.
//!
//! Lines are kept in pages. One page is written to, and has room to spare. When it is full, the
//! room of the oldest page takes over what it holds, so a program that writes without end needs
//! hardly any new memory once the history is full.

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

/// Less than this many letters, runs or lines are never worth giving back.
const SMALL: usize = 1024;

/// A narrow window needs more lines for the same text. Nothing is lost up to this many times as many.
const NARROW: usize = 4;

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

    /// Takes over what a full page holds, and leaves that one empty with its room.
    fn take_over(&mut self, full: &mut Self) {
        hand_over(&mut full.runs, &mut self.runs);
        hand_over(&mut full.styles, &mut self.styles);
        hand_over(&mut full.entries, &mut self.entries);
        let mut old = std::mem::take(&mut full.text).into_bytes();
        let mut text = std::mem::take(&mut self.text).into_bytes();
        hand_over(&mut old, &mut text);
        // Nothing was cut, so both are text.
        full.text = String::from_utf8(old).unwrap_or_default();
        self.text = String::from_utf8(text).unwrap_or_default();
    }

    fn clear(&mut self) {
        self.text.clear();
        self.runs.clear();
        self.styles.clear();
        self.entries.clear();
    }
}

/// Moves all into the other list. The first one keeps its room, unless it has far more than it
/// needed: lines as wide as the largest window are rare, and their room would stay for good.
fn hand_over<T>(full: &mut Vec<T>, list: &mut Vec<T>) {
    let held = full.len();
    make_room(list, held);
    list.append(full);
    if full.capacity() > 4 * held.max(SMALL) {
        *full = Vec::with_capacity(2 * held);
    }
}

/// Empties a list and sees to it that `wanted` fit. A list that has the right size, or nearly so,
/// stays where it is: rooms of ever new sizes would leave holes between them that nothing fits into,
/// and a program that writes for hours would take twice the memory.
fn make_room<T>(list: &mut Vec<T>, wanted: usize) {
    list.clear();
    let most = wanted + wanted / 2;
    if !(wanted..=most).contains(&list.capacity()) {
        *list = Vec::new();
        list.reserve_exact(wanted + wanted / 8);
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

    /// Adds a row at the end. The oldest pages go when enough lines are left without them.
    pub(crate) fn push(&mut self, row: &Row, looks: &Looks) {
        let mut runs = std::mem::take(&mut self.runs);
        let page = self.page(self.most);
        row.write(looks, &mut page.text, &mut runs);
        runs.drain(..).for_each(|run| page.pack(&run));
        page.end_line(row.is_wrapped, row.marks, row.stamp);
        self.runs = runs;
    }

    /// Adds a line that was there before the window got another width.
    pub(crate) fn push_line(&mut self, line: &Line) {
        // The history may hold nearly two pages more than it has to.
        self.add(line, NARROW * (self.most + 2 * PAGE));
    }

    fn add(&mut self, line: &Line, most: usize) {
        let page = self.page(most);
        page.text.push_str(&line.text);
        line.runs.iter().for_each(|run| page.pack(run));
        page.end_line(line.is_wrapped, line.marks, line.stamp);
    }

    /// The page with room for the next line, in a history of this many.
    fn page(&mut self, most: usize) -> &mut Page {
        if self
            .pages
            .back()
            .is_none_or(|page| page.entries.len() == PAGE)
        {
            let mut page = self.free_page(most);
            if let Some(full) = self.pages.back_mut() {
                page.take_over(full);
                std::mem::swap(full, &mut page);
            }
            self.pages.push_back(page);
        }
        let last = self.pages.len() - 1;
        &mut self.pages[last]
    }

    fn free_page(&mut self, most: usize) -> Page {
        // The new page is empty, so what stays are the full pages after the first.
        let full = most.div_ceil(PAGE);
        if self.pages.len() <= full {
            return Page::default();
        }
        // Two at a time lead back from the many lines of a narrow window.
        let gone = (self.pages.len() - full).min(2);
        self.start += (gone * PAGE) as u64;
        let mut page = self.pages.drain(..gone).next().unwrap_or_default();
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

#[cfg(test)]
mod against_a_plain_list;

#[cfg(test)]
mod tests {
    use super::*;

    /// Adds a page of lines that are a little longer or shorter each time.
    fn add_page(history: &mut History, round: usize) {
        for place in 0..PAGE {
            let long = 60 + (round * 7 + place * 13) % 40;
            let runs = [Run {
                style: Style::default(),
                columns: long as u32,
                bytes: long as u32,
            }];
            history.add(
                &Line {
                    text: "x".repeat(long).into(),
                    runs: runs.into(),
                    ..Line::default()
                },
                history.most,
            );
        }
    }

    #[test]
    fn a_full_history_stays_in_the_same_memory() {
        let mut history = History::new(4 * PAGE);
        (0..10).for_each(|round| add_page(&mut history, round));
        let places = |history: &History| {
            let mut all: Vec<_> = history.pages.iter().map(|p| p.text.as_ptr()).collect();
            all.sort_unstable();
            all
        };
        let before = places(&history);
        for round in 10..100 {
            add_page(&mut history, round);
            assert_eq!(places(&history), before, "after page {round}");
        }
    }

    #[test]
    fn a_history_that_keeps_nothing_starts_each_page_empty() {
        let mut history = History::new(0);
        (0..3).for_each(|round| add_page(&mut history, round));
        assert_eq!(history.numbers(), 512..768);
        let last = Line {
            text: "last".into(),
            ..Line::default()
        };
        history.add(&last, 0);
        assert_eq!(history.numbers(), 768..769);
        assert_eq!(&*history.line(768).unwrap_or_default().text, "last");
    }

    #[test]
    fn the_room_of_one_wide_page_is_given_back() {
        let mut history = History::new(4 * PAGE);
        let wide = Line {
            text: "漢".repeat(1000).into(),
            ..Line::default()
        };
        (0..PAGE).for_each(|_| history.add(&wide, 4 * PAGE));
        (0..8).for_each(|round| add_page(&mut history, round));
        let most = history.pages.iter().map(|page| page.text.capacity()).max();
        assert!(most < Some(100_000), "{most:?}");
    }

    #[test]
    fn a_page_keeps_little_room_that_it_does_not_need() {
        let mut list: Vec<u8> = Vec::with_capacity(4000);
        make_room(&mut list, 1000);
        assert!((1000..=1500).contains(&list.capacity()));
        make_room(&mut list, 2000);
        assert!((2000..=3000).contains(&list.capacity()));
    }
}
