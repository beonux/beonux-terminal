// SPDX-License-Identifier: MIT OR Apache-2.0
//! Text that a person has marked, and text that is looked for.

use crate::line::Line;
use crate::screen::Screen;
use crate::width::width;
use std::ops::{Range, RangeInclusive};

/// The number of a line, and a column in it.
pub type Place = (u64, usize);

/// How much one click marks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Unit {
    Character,
    Word,
    Line,
}

/// Marked text. Its end moves with the mouse, and may be before its start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    /// Where the mouse went down.
    pub start: Place,
    /// Where the mouse is now.
    pub end: Place,
    /// How much is marked at each end.
    pub unit: Unit,
}

impl Selection {
    /// The columns of this line that are marked, or nothing.
    #[must_use]
    pub fn columns(&self, number: u64, line: &Line) -> Option<Range<usize>> {
        let (first, last) = (self.start.min(self.end), self.start.max(self.end));
        if !(first.0..=last.0).contains(&number) {
            return None;
        }
        let from = if number == first.0 {
            self.edge(line, first.1).start
        } else {
            0
        };
        let to = if number == last.0 {
            self.edge(line, last.1).end
        } else {
            usize::MAX
        };
        (from < to).then_some(from..to)
    }

    fn edge(&self, line: &Line, column: usize) -> Range<usize> {
        match self.unit {
            Unit::Character => character_at(line, column),
            Unit::Word => word_at(line, column),
            Unit::Line => 0..usize::MAX,
        }
    }

    /// The marked text. Rows that were wrapped are joined, and blanks at the end of a line are
    /// left out.
    #[must_use]
    pub fn text(&self, screen: &Screen) -> String {
        let lines = self.start.0.min(self.end.0)..=self.start.0.max(self.end.0);
        text_of(screen, lines, |number, line| {
            self.columns(number, line).unwrap_or_default()
        })
    }
}

/// Looks for a text from this place on, up or down, and marks it. Lowercase letters also find
/// uppercase ones.
#[must_use]
pub fn find(screen: &Screen, wanted: &str, from: Place, is_up: bool) -> Option<Selection> {
    let numbers = screen.numbers();
    let wanted = Wanted {
        text: wanted.chars().collect(),
        is_exact: wanted.chars().any(char::is_uppercase),
    };
    if wanted.text.is_empty() {
        None
    } else if is_up {
        let mut lines = (numbers.start..=from.0.min(numbers.end - 1)).rev();
        lines.find_map(|number| wanted.last_before(screen, number, from))
    } else {
        let mut lines = from.0.max(numbers.start)..numbers.end;
        lines.find_map(|number| wanted.first_after(screen, number, from))
    }
}

struct Wanted {
    text: Vec<char>,
    /// Whether uppercase and lowercase letters differ.
    is_exact: bool,
}

impl Wanted {
    fn last_before(&self, screen: &Screen, number: u64, from: Place) -> Option<Selection> {
        let places = self.places(screen, number);
        places.into_iter().rfind(|place| place.start < from)
    }

    fn first_after(&self, screen: &Screen, number: u64, from: Place) -> Option<Selection> {
        let places = self.places(screen, number);
        places.into_iter().find(|place| place.start > from)
    }

    /// Every place in this line that has the text.
    fn places(&self, screen: &Screen, number: u64) -> Vec<Selection> {
        let line = screen.line(number).unwrap_or_default();
        let all: Vec<(usize, char)> = line.characters().collect();
        let is_same = |part: &&[(usize, char)]| {
            part.iter()
                .zip(&self.text)
                .all(|(&(_, one), &other)| self.is_same(one, other))
        };
        let place = |part: &[(usize, char)]| Selection {
            start: (number, part[0].0),
            end: (number, part[part.len() - 1].0),
            unit: Unit::Character,
        };
        all.windows(self.text.len())
            .filter(is_same)
            .map(place)
            .collect()
    }

    fn is_same(&self, one: char, other: char) -> bool {
        one == other || !self.is_exact && one.to_lowercase().eq(other.to_lowercase())
    }
}

/// The text of these lines, or of the columns that `wanted` names in each.
pub fn text_of(
    screen: &Screen,
    lines: RangeInclusive<u64>,
    wanted: impl Fn(u64, &Line) -> Range<usize>,
) -> String {
    let (first, last) = lines.into_inner();
    let mut text = String::new();
    for number in first.max(screen.numbers().start)..=last {
        let Some(line) = screen.line(number) else {
            break;
        };
        line.push_text(wanted(number, &line), &mut text);
        if !line.is_wrapped {
            text.truncate(text.trim_end_matches(' ').len());
            text.push_str(if number == last { "" } else { "\n" });
        }
    }
    text
}

/// A wide character is marked whole.
fn character_at(line: &Line, column: usize) -> Range<usize> {
    let mut all = line
        .characters()
        .map(|(start, one)| start..start + width(one));
    all.find(|columns| columns.contains(&column))
        .unwrap_or(column..column + 1)
}

/// The characters around this column that belong together: a word, a path or an address.
fn word_at(line: &Line, column: usize) -> Range<usize> {
    let is_part = |one: char| one.is_alphanumeric() || "_-./~:@%+#?&=".contains(one);
    let mut word = 0..0;
    for (start, one) in line.characters().filter(|&(_, one)| width(one) > 0) {
        if is_part(one) {
            word.end = start + width(one);
        } else if word.contains(&column) {
            break;
        } else {
            word = start + 1..start + 1;
        }
    }
    if word.contains(&column) {
        word
    } else {
        character_at(line, column)
    }
}
