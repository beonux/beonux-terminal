// SPDX-License-Identifier: MIT OR Apache-2.0
//! Where a character is after its line got another width.

use super::wrapping::Wrapping;
use crate::line::Line;
use crate::selection::Place;

/// Places that stay at their characters while all lines are wrapped again, from the first one on.
pub struct Following<'p> {
    old: Vec<Place>,
    new: &'p mut [Place],
    /// Places in the line that is being collected: which one, and how many columns come before it.
    waiting: Vec<(usize, usize)>,
    /// The number that the first line of the wrapping gets.
    first: u64,
}

impl<'p> Following<'p> {
    /// The lines begin with this number, before and after.
    pub fn new(places: &'p mut [Place], first: u64) -> Self {
        Self {
            old: places.to_vec(),
            new: places,
            waiting: Vec::new(),
            first,
        }
    }

    /// Call it before the line with this old number is added.
    pub fn meet(&mut self, number: u64, wrapping: &Wrapping) {
        let all = self.old.iter().enumerate();
        let here = all.filter(|(_, place)| place.0 == number);
        let before = wrapping.open_columns();
        self.waiting
            .extend(here.map(|(which, place)| (which, before + place.1)));
    }

    /// Call it after a line was added. There were so many ready ones before it.
    pub fn find(&mut self, ready: usize, wrapping: &Wrapping) {
        if wrapping.lines.len() == ready {
            return;
        }
        for (which, column) in self.waiting.drain(..) {
            let (at, column) = place_in(wrapping.lines.range(ready..), column);
            self.new[which] = (self.first + (ready + at) as u64, column);
        }
    }

    /// So many lines have left the wrapping at its front.
    pub fn leave(&mut self, count: usize) {
        self.first += count as u64;
    }
}

/// In which of these lines a column of the whole is, and where. What is to the right of the text
/// belongs to the last one.
fn place_in<'l>(
    lines: impl ExactSizeIterator<Item = &'l Line>,
    mut column: usize,
) -> (usize, usize) {
    let last = lines.len() - 1;
    for (at, line) in lines.enumerate().take(last) {
        let columns = line.columns();
        if column < columns {
            return (at, column);
        }
        column -= columns;
    }
    (last, column)
}
