// SPDX-License-Identifier: MIT OR Apache-2.0
//! Numbers for the styles and marks on a screen, so that a cell stays small.

use crate::style::Style;
use std::collections::HashMap;
use std::hash::Hash;

/// The most marks, such as accents, that one cell keeps. More are dropped. A part of a picture has
/// three.
pub const MOST_MARKS: usize = 3;
/// How many values a table holds before the unused ones are looked for.
const FIRST_LIMIT: usize = 1024;

/// How many styles are found again without the table.
const RECENT: usize = 64;

/// The marks of a cell. NUL is an empty place.
pub type Marks = [char; MOST_MARKS];

/// Values that each have a number. The number 0 is the usual value.
#[derive(Debug)]
struct Table<T> {
    values: Vec<T>,
    numbers: HashMap<T, u16>,
    limit: usize,
}

impl<T: Copy + Default + Eq + Hash> Table<T> {
    /// Every number has to fit into a cell.
    fn new(limit: usize) -> Self {
        let usual = T::default();
        Self {
            values: vec![usual],
            numbers: HashMap::from([(usual, 0)]),
            limit: limit.min(usize::from(u16::MAX) + 1),
        }
    }

    /// The number of this value, or nothing if the table is full.
    fn number(&mut self, value: T) -> Option<u16> {
        let known = self.numbers.get(&value).copied();
        known.or_else(|| self.add(value))
    }

    fn add(&mut self, value: T) -> Option<u16> {
        let place = self.values.len();
        (place < self.limit).then(|| {
            self.values.push(value);
            self.numbers.insert(value, place as u16);
            place as u16
        })
    }

    fn value(&self, number: u16) -> T {
        self.values[usize::from(number)]
    }

    /// An empty table that has room for twice as many values as are in use.
    fn next(used: usize) -> Self {
        Self::new((used * 2).max(FIRST_LIMIT))
    }
}

/// The styles and marks of one screen.
#[derive(Debug)]
pub struct Looks {
    styles: Table<Style>,
    /// Styles that were asked for lately. A program uses few of them again and again.
    recent: [(Style, u16); RECENT],
    marks: Table<Marks>,
}

impl Default for Looks {
    fn default() -> Self {
        Self::with(Table::new(FIRST_LIMIT), Table::new(FIRST_LIMIT))
    }
}

impl Looks {
    fn with(styles: Table<Style>, marks: Table<Marks>) -> Self {
        Self {
            styles,
            recent: [(Style::default(), 0); RECENT],
            marks,
        }
    }

    /// The number of a style, or nothing if there are too many.
    pub fn of_style(&mut self, style: Style) -> Option<u16> {
        let place = style.spread() % RECENT;
        let (recent, number) = self.recent[place];
        if recent == style {
            return Some(number);
        }
        let number = self.styles.number(style)?;
        self.recent[place] = (style, number);
        Some(number)
    }

    /// The number of these marks, or nothing if there are too many.
    pub fn of_marks(&mut self, marks: Marks) -> Option<u16> {
        self.marks.number(marks)
    }

    /// The style with this number.
    #[must_use]
    pub fn style(&self, number: u16) -> Style {
        self.styles.value(number)
    }

    /// The marks with this number.
    #[must_use]
    pub fn marks(&self, number: u16) -> Marks {
        self.marks.value(number)
    }

    /// Starts again with empty tables, which grow with what is in use: this many styles and marks.
    /// Returns the old ones, by which the numbers in the cells are changed to new ones.
    pub fn renew(&mut self, styles: usize, marks: usize) -> Self {
        let next = Self::with(Table::next(styles), Table::next(marks));
        std::mem::replace(self, next)
    }
}
