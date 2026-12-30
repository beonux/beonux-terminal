// SPDX-License-Identifier: MIT OR Apache-2.0
//! The rows of a screen, which scroll without being moved.

use crate::line::Row;
use std::ops::{Index, IndexMut, Range};

/// The rows lie still, and only the list of their places changes when the screen scrolls.
#[derive(Debug)]
pub(crate) struct Rows {
    rows: Vec<Row>,
    /// The places of the rows in `rows`, from the top of the screen. The list goes round: it
    /// begins at `first`, so that the whole screen scrolls by one addition.
    places: Vec<u16>,
    first: usize,
}

impl Rows {
    /// Empty rows. There are never more than [`super::LARGEST`].
    pub fn new(rows: usize, columns: usize) -> Self {
        let mut made = Self {
            rows: Vec::new(),
            places: Vec::new(),
            first: 0,
        };
        made.resize(rows, columns);
        made
    }

    pub fn len(&self) -> usize {
        self.places.len()
    }

    /// The rows from the top to the bottom.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &Row> + ExactSizeIterator {
        (0..self.len()).map(|row| &self[row])
    }

    /// The rows in any order, for a change that treats them all alike.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Row> {
        self.rows.iter_mut()
    }

    pub fn get(&self, row: usize) -> Option<&Row> {
        (row < self.len()).then(|| &self[row])
    }

    /// Moves the rows of this range up, and those at its top to its end.
    pub fn rotate_up(&mut self, range: Range<usize>, count: usize) {
        if range.len() == self.len() {
            self.first = self.wrapped(self.first + count);
        } else {
            self.begin_at_zero();
            self.places[range].rotate_left(count);
        }
    }

    /// Moves the rows of this range down, and those at its end to its top.
    pub fn rotate_down(&mut self, range: Range<usize>, count: usize) {
        let up = range.len() - count;
        self.rotate_up(range, up);
    }

    /// Drops the rows below this many, or adds empty ones.
    pub fn resize(&mut self, rows: usize, columns: usize) {
        self.begin_at_zero();
        self.places.truncate(rows);
        while self.places.len() < rows {
            self.places.push(self.rows.len() as u16);
            self.rows.push(Row::new(columns));
        }
        self.drop_unused();
    }

    /// Puts the rows into the order of their places, without those that have no place.
    fn drop_unused(&mut self) {
        let old = std::mem::take(&mut self.rows);
        let mut old: Vec<Option<Row>> = old.into_iter().map(Some).collect();
        let kept = self
            .places
            .iter()
            .filter_map(|&place| old[usize::from(place)].take());
        self.rows = kept.collect();
        self.places = (0..=u16::MAX).take(self.rows.len()).collect();
    }

    fn begin_at_zero(&mut self) {
        self.places.rotate_left(self.first);
        self.first = 0;
    }

    /// A place in the list, which goes round once at most.
    fn wrapped(&self, place: usize) -> usize {
        if place >= self.places.len() {
            place - self.places.len()
        } else {
            place
        }
    }
}

impl Index<usize> for Rows {
    type Output = Row;

    fn index(&self, row: usize) -> &Row {
        debug_assert!(row < self.len());
        &self.rows[usize::from(self.places[self.wrapped(self.first + row)])]
    }
}

impl IndexMut<usize> for Rows {
    fn index_mut(&mut self, row: usize) -> &mut Row {
        debug_assert!(row < self.len());
        let place = self.places[self.wrapped(self.first + row)];
        &mut self.rows[usize::from(place)]
    }
}
