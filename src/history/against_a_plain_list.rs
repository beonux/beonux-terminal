// SPDX-License-Identifier: MIT OR Apache-2.0
//! The history against a plain list, with rows of every kind.

use super::{History, PAGE};
use crate::line::{Cell, Line, Marks, Row};
use crate::looks::Looks;
use crate::style::{Colour, Style};
use std::collections::VecDeque;

/// Numbers that look like chance, and are the same each time.
struct Chance(u64);

impl Chance {
    fn below(&mut self, most: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % most
    }

    fn is_one_in(&mut self, many: usize) -> bool {
        self.below(many) == 0
    }

    /// Kind 0 is nearly empty, 1 is as full as a row can be, 2 is anything.
    fn row(&mut self, looks: &mut Looks, kind: usize, stamp: u64) -> Row {
        let columns = [[1, 2, 80, 1000][self.below(4)], 1000][usize::from(kind == 1)];
        let used = [self.below(2), 1000, self.below(columns + 1)][kind].min(columns);
        let mut row = Row::new(columns);
        self.fill(row.cells_to(used), looks, kind);
        row.is_wrapped = self.is_one_in(2);
        row.is_short = self.is_one_in(4);
        row.marks = Marks {
            block: self.below(1 << 30) as u32,
            is_output: self.is_one_in(2),
            anchor: self.below(1 << 30) as u32,
        };
        row.stamp = stamp;
        row
    }

    fn fill(&mut self, cells: &mut [Cell], looks: &mut Looks, kind: usize) {
        let marks = ['\u{1F3FB}', '\u{E0101}', '\u{1D165}'];
        let marks = looks.of_marks(marks).unwrap_or(0);
        let styles: [u16; 30] = std::array::from_fn(|_| {
            let text = Colour::exact(self.below(256) as u8, 1, 2);
            let style = Style {
                text,
                ..Style::default()
            };
            looks.of_style(style).unwrap_or(0)
        });
        let many = self.below(3);
        for (place, cell) in cells.iter_mut().enumerate() {
            let has_marks = kind == 1 || self.is_one_in(5);
            *cell = Cell {
                character: ['x', 'é', '漢', '\u{10EEEE}', '\0', ' '][self.below(6)],
                style: [0, styles[place / 9 % 30], styles[self.below(30)]][many],
                marks: marks * u16::from(has_marks),
            };
        }
    }
}

/// The same lines twice: in the history, and in a list with their numbers.
struct Pair {
    history: History,
    list: VecDeque<(u64, Line)>,
    next: u64,
    most: usize,
}

impl Pair {
    fn add(&mut self, line: Line) {
        self.list.push_back((self.next, line));
        self.next += 1;
    }

    /// As after a change of the width: all out, and in again.
    fn refill(&mut self) {
        let old = self.history.take();
        let all: Vec<Line> = old.numbers().filter_map(|at| old.line(at)).collect();
        let kept = self.list.iter().skip(self.list.len() - all.len());
        assert!(kept.map(|(_, line)| line).eq(&all));
        self.next = old.numbers().start;
        self.list.clear();
        for line in all {
            self.history.push_line(&line);
            self.add(line);
        }
    }

    fn clear(&mut self) {
        self.history.clear();
        self.list.clear();
        assert_eq!(self.history.numbers(), self.next..self.next);
    }

    /// Compares one line in `step`, and the last two.
    fn compare(&mut self, step: usize) {
        let numbers = self.history.numbers();
        let kept = (numbers.end - numbers.start) as usize;
        assert_eq!(numbers.end, self.next);
        assert!((self.most.min(self.list.len())..self.most + 2 * PAGE).contains(&kept));
        self.list.drain(..self.list.len() - kept);
        let last = self.list.iter().rev().take(2);
        for (number, line) in self.list.iter().step_by(step).chain(last) {
            assert_eq!(self.history.line(*number).as_ref(), Some(line));
            assert_eq!(self.history.stamp(*number), Some(line.stamp));
            assert_eq!(self.history.marks(*number), Some(line.marks));
        }
        assert!(self.history.line(numbers.end).is_none());
        assert!(self.history.line(numbers.start.wrapping_sub(1)).is_none());
    }
}

/// Each step to another page unpacks it, so only the last lines are looked at most of the time.
fn step(count: u64) -> usize {
    match count {
        _ if count % 485 == 0 => 1,
        _ if count % 31 == 0 => 97,
        _ => usize::MAX,
    }
}

fn try_with(most: usize, chance: &mut Chance) {
    let mut looks = Looks::default();
    let mut pair = Pair {
        history: History::new(most),
        list: VecDeque::new(),
        next: 0,
        most,
    };
    let first = chance.below(6) as u64;
    for count in 0..6000u64 {
        // Pages of one kind follow each other, and few rows are full.
        let kind = [0, 2, 1, 0, 1, 2][((count / PAGE as u64 + first) % 6) as usize];
        let kind = if kind == 1 && count % 8 != 0 { 2 } else { kind };
        let row = chance.row(&mut looks, kind, count);
        let line = row.line(&looks);
        pair.history.push(&row, &looks);
        pair.add(line);
        if chance.is_one_in(1500) {
            pair.refill();
        }
        if chance.is_one_in(4000) {
            pair.clear();
        }
        pair.compare(step(count));
    }
}

#[test]
fn the_history_says_the_same_as_a_plain_list() {
    let mut chance = Chance(0x9E37_79B9_7F4A_7C15);
    for most in [0, 1, 255, 256, 257, 512, 513, 1000] {
        try_with(most, &mut chance);
    }
}
