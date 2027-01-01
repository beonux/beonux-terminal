// SPDX-License-Identifier: MIT OR Apache-2.0
//! Lines that are kept together, as lists to read from and as bytes to pack.

use crate::line::{Line, Marks, Run};
use crate::packing::{put_number, Source};
use crate::style::Style;

/// Where a line lies in its page, and what else is known of it.
#[derive(Clone, Copy, Debug)]
struct Entry {
    text_end: u32,
    runs_end: u32,
    stamp: u64,
    is_wrapped: bool,
}

/// A run in a third of its room. The style is a place in the list of the page.
#[derive(Clone, Copy, Debug)]
struct Packed {
    style: u32,
    columns: u16,
    bytes: u16,
}

/// How many of the latest styles are searched.
const LATEST: usize = 8;

/// A page with room for more keeps room for this many letters, runs or lines. More than four times
/// that is given back.
const USUAL: usize = 8192;

/// Lines in the order in which they came.
#[derive(Debug, Default)]
pub(super) struct Page {
    /// UTF-8. It is checked when somebody reads a line.
    text: Vec<u8>,
    runs: Vec<Packed>,
    /// Styles in the order in which they came. One may be there twice, as only the latest are
    /// searched.
    styles: Vec<Style>,
    entries: Vec<Entry>,
    /// The few lines that something begins at, by their place.
    pub marks: Vec<(u16, Marks)>,
}

/// What begins at the line in this place.
pub(super) fn marks_at(marks: &[(u16, Marks)], place: usize) -> Marks {
    let found = marks.binary_search_by_key(&place, |(at, _)| usize::from(*at));
    found.map_or_else(|_| Marks::default(), |at| marks[at].1)
}

/// A difference in both directions as a number that is small if the difference is.
const fn folded(from: u64, to: u64) -> u64 {
    let difference = to.wrapping_sub(from) as i64;
    (difference << 1 ^ difference >> 63) as u64
}

const fn unfolded(from: u64, folded: u64) -> u64 {
    from.wrapping_add(folded >> 1 ^ (folded & 1).wrapping_neg())
}

fn give_back<T>(list: &mut Vec<T>) {
    list.clear();
    if list.capacity() > 4 * USUAL {
        *list = Vec::new();
    }
}

impl Page {
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Where the text of the next line goes.
    pub const fn text_mut(&mut self) -> &mut Vec<u8> {
        &mut self.text
    }

    /// Ends a line whose text and runs have been added.
    pub fn end_line(&mut self, is_wrapped: bool, marks: Marks, stamp: u64) {
        if marks != Marks::default() {
            self.marks.push((self.entries.len() as u16, marks));
        }
        self.entries.push(Entry {
            text_end: self.text.len() as u32,
            runs_end: self.runs.len() as u32,
            stamp,
            is_wrapped,
        });
    }

    pub fn line(&self, place: usize) -> Option<Line> {
        let entry = self.entries.get(place)?;
        let before = place.checked_sub(1).map(|before| self.entries[before]);
        let (text, runs) = before.map_or((0, 0), |before| (before.text_end, before.runs_end));
        let runs = self.runs.get(runs as usize..entry.runs_end as usize)?;
        let text = self.text.get(text as usize..entry.text_end as usize)?;
        Some(Line {
            text: std::str::from_utf8(text).ok()?.into(),
            runs: runs.iter().filter_map(|run| self.unpacked(run)).collect(),
            is_wrapped: entry.is_wrapped,
            marks: marks_at(&self.marks, place),
            stamp: entry.stamp,
        })
    }

    pub fn stamp(&self, place: usize) -> Option<u64> {
        self.entries.get(place).map(|entry| entry.stamp)
    }

    fn unpacked(&self, run: &Packed) -> Option<Run> {
        Some(Run {
            style: *self.styles.get(run.style as usize)?,
            columns: run.columns.into(),
            bytes: run.bytes.into(),
        })
    }

    pub fn pack(&mut self, run: &Run) {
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

    /// Empties it, and keeps the room that a usual page needs.
    pub fn clear(&mut self) {
        give_back(&mut self.text);
        give_back(&mut self.runs);
        give_back(&mut self.styles);
        give_back(&mut self.entries);
        self.marks.clear();
    }

    /// Adds all but the marks to these bytes. Numbers of one kind stand together, as they resemble
    /// each other.
    pub fn write(&self, bytes: &mut Vec<u8>) {
        for count in [self.entries.len(), self.runs.len(), self.styles.len()] {
            put_number(count as u64, bytes);
        }
        self.write_lines(bytes);
        self.write_runs(bytes);
        bytes.extend_from_slice(&self.text);
    }

    fn write_lines(&self, bytes: &mut Vec<u8>) {
        let (mut text, mut runs) = (0, 0);
        for entry in &self.entries {
            put_number((entry.text_end - text).into(), bytes);
            let count = u64::from(entry.runs_end - runs);
            put_number(count << 1 | u64::from(entry.is_wrapped), bytes);
            (text, runs) = (entry.text_end, entry.runs_end);
        }
        let mut before = 0;
        for stamp in self.entries.iter().map(|entry| entry.stamp) {
            put_number(folded(before, stamp), bytes);
            before = stamp;
        }
    }

    fn write_runs(&self, bytes: &mut Vec<u8>) {
        let styles = self.runs.iter().map(|run| u64::from(run.style));
        styles.for_each(|style| put_number(style, bytes));
        let columns = self.runs.iter().map(|run| u64::from(run.columns));
        columns.for_each(|columns| put_number(columns, bytes));
        for run in &self.runs {
            put_number(folded(run.columns.into(), run.bytes.into()), bytes);
        }
        let parts = self.styles.iter().flat_map(|style| style.parts());
        parts.for_each(|part| put_number(part.into(), bytes));
    }

    /// Takes the place of what it held. Nothing if the bytes are not those of a page.
    pub fn read(&mut self, bytes: &[u8]) -> Option<()> {
        self.clear();
        let mut source = Source(bytes);
        let lines = source.number()?;
        let runs = source.number()?;
        let styles = source.number()?;
        self.read_lines(lines, &mut source)?;
        self.read_runs(runs, &mut source)?;
        self.read_styles(styles, &mut source)?;
        self.text.extend_from_slice(source.0);
        Some(())
    }

    fn read_styles(&mut self, count: u64, source: &mut Source) -> Option<()> {
        for _ in 0..count {
            let mut parts = [0; 4];
            for part in &mut parts {
                *part = source.number()? as u32;
            }
            self.styles.push(Style::from_parts(parts));
        }
        Some(())
    }

    fn read_lines(&mut self, count: u64, source: &mut Source) -> Option<()> {
        let (mut text_end, mut runs_end, mut stamp) = (0, 0, 0);
        for _ in 0..count {
            text_end += source.number()? as u32;
            let runs = source.number()?;
            runs_end += (runs >> 1) as u32;
            self.entries.push(Entry {
                text_end,
                runs_end,
                stamp: 0,
                is_wrapped: runs & 1 == 1,
            });
        }
        for entry in &mut self.entries {
            stamp = unfolded(stamp, source.number()?);
            entry.stamp = stamp;
        }
        Some(())
    }

    fn read_runs(&mut self, count: u64, source: &mut Source) -> Option<()> {
        for _ in 0..count {
            self.runs.push(Packed {
                style: source.number()? as u32,
                columns: 0,
                bytes: 0,
            });
        }
        for run in &mut self.runs {
            run.columns = source.number()? as u16;
        }
        for run in &mut self.runs {
            run.bytes = unfolded(run.columns.into(), source.number()?) as u16;
        }
        Some(())
    }
}
