// SPDX-License-Identifier: MIT OR Apache-2.0
//! Characters that stand for parts of a picture. A program such as tmux moves them like any other
//! text, so a picture works in it too, though it knows nothing of pictures.
//!
//! The character is U+10EEEE. The colour of its text names the picture, that of its underline the
//! place. Up to three marks name the row, the column, and the highest byte of the picture's id.

use crate::line::{Line, COVERED};
use crate::style::{Colour, Kind, Style};
use crate::width::width;

/// The marks that stand for 0, 1, 2 and so on: the first of some that follow each other, and how
/// many they are. The Kitty terminal has chosen these 297.
#[rustfmt::skip]
const DIGITS: [(u32, u32); 86] = [
    (0x0305, 1), (0x030D, 2), (0x0310, 1), (0x0312, 1), (0x033D, 3), (0x0346, 1), (0x034A, 3),
    (0x0350, 3), (0x0357, 1), (0x035B, 1), (0x0363, 13), (0x0483, 5), (0x0592, 4), (0x0597,
    3), (0x059C, 6), (0x05A8, 2), (0x05AB, 2), (0x05AF, 1), (0x05C4, 1), (0x0610, 8), (0x0657,
    5), (0x065D, 2), (0x06D6, 7), (0x06DF, 4), (0x06E4, 1), (0x06E7, 2), (0x06EB, 2), (0x0730,
    1), (0x0732, 2), (0x0735, 2), (0x073A, 1), (0x073D, 1), (0x073F, 3), (0x0743, 1), (0x0745,
    1), (0x0747, 1), (0x0749, 2), (0x07EB, 7), (0x07F3, 1), (0x0816, 4), (0x081B, 9), (0x0825,
    3), (0x0829, 5), (0x0951, 1), (0x0953, 2), (0x0F82, 2), (0x0F86, 2), (0x135D, 3), (0x17DD,
    1), (0x193A, 1), (0x1A17, 1), (0x1A75, 8), (0x1B6B, 1), (0x1B6D, 7), (0x1CD0, 3), (0x1CDA,
    2), (0x1CE0, 1), (0x1DC0, 2), (0x1DC3, 7), (0x1DCB, 2), (0x1DD1, 22), (0x1DFE, 1),
    (0x20D0, 2), (0x20D4, 4), (0x20DB, 2), (0x20E1, 1), (0x20E7, 1), (0x20E9, 1), (0x20F0, 1),
    (0x2CEF, 3), (0x2DE0, 32), (0xA66F, 1), (0xA67C, 2), (0xA6F0, 2), (0xA8E0, 18), (0xAAB0,
    1), (0xAAB2, 2), (0xAAB7, 2), (0xAABE, 2), (0xAAC1, 1), (0xFE20, 7), (0x10A0F, 1),
    (0x10A38, 1), (0x1D185, 5), (0x1D1AA, 4), (0x1D242, 3),
];

/// The number that a mark stands for.
fn digit(mark: char) -> Option<u32> {
    let mut before = 0;
    for (first, count) in DIGITS {
        let place = u32::from(mark).checked_sub(first)?;
        if place < count {
            return Some(before + place);
        }
        before += count;
    }
    None
}

/// Cells next to each other that show cells of a picture next to each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Strip {
    /// The first column of the line.
    pub start: usize,
    /// How many there are.
    pub count: usize,
    /// The id of the picture.
    pub id: u32,
    /// The number of the place, or 0.
    pub number: u32,
    /// The row and the first column of the picture, in cells.
    pub from: [u32; 2],
}

impl Strip {
    /// What the next cell is if its marks do not say it.
    const fn after(&self) -> ([u32; 2], u32) {
        let [row, column] = self.from;
        ([row, column + self.count as u32], self.id >> 24)
    }

    fn goes_on_with(&self, next: &Self) -> bool {
        let is_beside = self.start + self.count == next.start;
        let is_same = (self.id, self.number) == (next.id, next.number);
        is_beside && is_same && next.from == self.after().0
    }

    /// Reads one cell. What its marks leave out comes from the cell before it.
    fn read(start: usize, style: &Style, marks: &[char], before: Option<&Self>) -> Self {
        let (low, number) = (value(style.text), value(style.line));
        let is_same = |old: &&Self| {
            let is_named = (old.id & 0xFF_FFFF, old.number) == (low, number);
            is_named && old.start + old.count == start
        };
        let (next, old) = before.filter(is_same).map(Self::after).unzip();
        let mut digits = marks.iter().map(|&mark| digit(mark));
        let [row, column, high] = [(); 3].map(|()| digits.next().flatten());
        let from = told(row, column, next);
        let old = old.filter(|_| next == Some(from));
        Self {
            start,
            count: 1,
            id: high.or(old).unwrap_or(0) << 24 | low,
            number,
            from,
        }
    }
}

/// The cell that these marks name. `next` comes after the cell before, if that is of the same place.
fn told(row: Option<u32>, column: Option<u32>, next: Option<[u32; 2]>) -> [u32; 2] {
    match (row, column, next) {
        (None, _, Some(next)) => next,
        (Some(row), None, Some(next)) if row == next[0] => next,
        _ => [row.unwrap_or(0), column.unwrap_or(0)],
    }
}

/// The number that a colour stands for: one of the 256, or red, green and blue as one.
fn value(colour: Colour) -> u32 {
    match colour.kind() {
        Kind::Usual => 0,
        Kind::Numbered(number) => number.into(),
        Kind::Exact(red, green, blue) => u32::from_be_bytes([0, red, green, blue]),
    }
}

/// All parts of pictures that the text of this line stands for.
pub fn strips(line: &Line) -> Vec<Strip> {
    let mut strips = Vec::new();
    if !line.text.contains(COVERED) {
        return strips;
    }
    let (mut start, mut rest) = (0, &*line.text);
    for run in &line.runs {
        let (own, after) = rest.split_at(run.bytes as usize);
        for (place, _) in own.match_indices(COVERED) {
            let column = start + columns(&own[..place]);
            let marks = marks_after(&own[place..]);
            let next = Strip::read(column, &run.style, &marks, strips.last());
            add(&mut strips, next);
        }
        start += run.columns as usize;
        rest = after;
    }
    strips
}

fn add(strips: &mut Vec<Strip>, next: Strip) {
    match strips.last_mut() {
        Some(last) if last.goes_on_with(&next) => last.count += 1,
        _ => strips.push(next),
    }
}

/// The marks of the first character.
fn marks_after(text: &str) -> Vec<char> {
    let rest = text.chars().skip(1);
    rest.take_while(|&one| width(one) == 0).collect()
}

fn columns(text: &str) -> usize {
    text.chars().map(width).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_digit_is_a_mark() {
        let marks = DIGITS
            .iter()
            .flat_map(|&(first, count)| first..first + count);
        let marks: Vec<char> = marks.filter_map(char::from_u32).collect();
        assert_eq!(marks.len(), 297);
        for (number, &mark) in (0..).zip(&marks) {
            assert_eq!((digit(mark), width(mark)), (Some(number), 0), "{mark:?}");
        }
        for other in ['a', '\u{301}', '\u{1D245}'] {
            assert_eq!(digit(other), None);
        }
    }
}
