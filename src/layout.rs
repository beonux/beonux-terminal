// SPDX-License-Identifier: MIT OR Apache-2.0
//! Where each line is on the window: blocks have room around them, and the text ends at the
//! bottom, or stays where a person has scrolled to while more is written below.

use crate::screen::Screen;

/// The sizes in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measures {
    /// The height of a line.
    pub line: f64,
    /// Between the thin line of a block and its text, and between its text and the next one.
    pub around_block: f64,
    /// Between a command and its output.
    pub above_output: f64,
    /// Below the last line.
    pub below_last: f64,
}

/// A line and the top of its text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// The number of the line.
    pub number: u64,
    /// From the top of the window to the top of its text.
    pub top: f64,
    /// Whether a block begins here.
    pub begins_block: bool,
}

/// What a person has scrolled to: a line, and how much of it is below the lower edge. Nothing
/// means the end, which then also shows what is written later.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Position(Option<(u64, f64)>);

impl Position {
    /// Whether this is the end.
    #[must_use]
    pub const fn is_end(self) -> bool {
        self.0.is_none()
    }

    /// The position that has this line at the lower edge.
    #[must_use]
    pub const fn at(line: u64) -> Self {
        Self(Some((line, 0.0)))
    }
}

impl Measures {
    /// How many rows a program may use in a window of this height, together with the room of its
    /// block.
    #[must_use]
    pub fn rows(&self, height: f64) -> usize {
        let room = self.around_block + self.below_last + 1.0;
        ((height - room) / self.line).max(1.0) as usize
    }

    fn above(&self, screen: &Screen, number: u64) -> f64 {
        let marks = screen.marks(number).unwrap_or_default();
        let block = if marks.block > 0 {
            2.0 * self.around_block + 1.0
        } else {
            0.0
        };
        block
            + if marks.is_output {
                self.above_output
            } else {
                0.0
            }
    }

    /// The lines that can be seen, from the last one up.
    #[must_use]
    pub fn place(&self, screen: &Screen, position: Position, height: f64) -> Vec<Placed> {
        let numbers = screen.numbers();
        let end = screen.end();
        let (last, below) = position.0.unwrap_or((end - 1, 0.0));
        let last = last.clamp(numbers.start, end - 1);
        // Below a line that is scrolled to, the rest of its neighbour may still be seen.
        let mut bottom = height - self.below_last + below;
        let mut lines = Vec::with_capacity((height / self.line) as usize + 2);
        for number in (numbers.start..=last).rev() {
            let top = bottom - self.line;
            let begins_block = screen.marks(number).is_some_and(|marks| marks.block > 0);
            lines.push(Placed {
                number,
                top,
                begins_block,
            });
            bottom = top - self.above(screen, number);
            if bottom < 0.0 {
                break;
            }
        }
        lines
    }

    /// The position that has the text of a line so many pixels below the upper edge. The end, if
    /// there is not enough text below it.
    #[must_use]
    pub fn from_top(&self, screen: &Screen, (line, top): (u64, f64), height: f64) -> Position {
        let edge = height - self.below_last;
        let mut bottom = top + self.line;
        for number in line.max(screen.numbers().start)..screen.end() {
            if bottom >= edge {
                return Position(Some((number, bottom - edge)));
            }
            bottom += self.above(screen, number + 1) + self.line;
        }
        Position::default()
    }

    /// The position after scrolling up by this many pixels, or down if it is less than 0.
    #[must_use]
    pub fn scroll(&self, screen: &Screen, from: Position, by: f64, height: f64) -> Position {
        let (line, below) = from.0.unwrap_or((screen.end() - 1, 0.0));
        let line = line.clamp(screen.numbers().start, screen.end() - 1);
        let moved = self.settled(screen, line, below + by);
        let gap = self.gap_at_top(screen, moved, height);
        match moved.0 {
            // Never past the oldest line.
            Some((line, below)) if gap > 0.0 => self.settled(screen, line, below - gap),
            _ => moved,
        }
    }

    /// The line at the lower edge when this many pixels of `line` and of those above are below it.
    fn settled(&self, screen: &Screen, line: u64, below: f64) -> Position {
        if below < 0.0 {
            self.settled_down(screen, line, below)
        } else {
            self.settled_up(screen, line, below)
        }
    }

    fn settled_down(&self, screen: &Screen, line: u64, below: f64) -> Position {
        let mut below = below;
        for line in line + 1..screen.end() {
            below += self.extent(screen, line);
            if below >= 0.0 {
                return Position(Some((line, below)));
            }
        }
        Position(None)
    }

    fn settled_up(&self, screen: &Screen, line: u64, below: f64) -> Position {
        let mut below = below;
        for line in (screen.numbers().start + 1..=line).rev() {
            let extent = self.extent(screen, line);
            if below < extent {
                return Position(Some((line, below)));
            }
            below -= extent;
        }
        Position(Some((screen.numbers().start, below)))
    }

    /// The height of a line with the room above it.
    fn extent(&self, screen: &Screen, line: u64) -> f64 {
        self.line + self.above(screen, line)
    }

    /// How much of the window is empty above the oldest line.
    fn gap_at_top(&self, screen: &Screen, position: Position, height: f64) -> f64 {
        let oldest = screen.numbers().start;
        let lines = self.place(screen, position, height);
        let first = lines.last().filter(|first| first.number == oldest);
        first.map_or(0.0, |first| {
            first.top - self.above(screen, oldest).min(self.around_block + 1.0)
        })
    }
}
