// SPDX-License-Identifier: MIT OR Apache-2.0
//! What the caller draws, in the layout of C.

use beonux_terminal::colours::{Colours, Exact, Name};
use beonux_terminal::line;
use beonux_terminal::style::Colour;
use beonux_terminal::terminal::{Shape, Terminal};

/// The colours of a theme: red, green and blue for each.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    /// Of usual text.
    pub text: Exact,
    /// Behind usual text.
    pub ground: Exact,
    /// Of the cursor.
    pub cursor: Exact,
    /// The first sixteen numbered colours.
    pub numbered: [Exact; 16],
}

impl From<&Theme> for beonux_terminal::colours::Theme {
    fn from(theme: &Theme) -> Self {
        Self {
            text: theme.text,
            ground: theme.ground,
            cursor: theme.cursor,
            numbered: theme.numbered,
        }
    }
}

/// Which lines there are. A line keeps its number until it leaves the history.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lines {
    /// The oldest one that is kept.
    pub first: u64,
    /// The first one of the screen.
    pub top: u64,
    /// The one after the last.
    pub end: u64,
}

impl Lines {
    pub(crate) fn of(terminal: &Terminal) -> Self {
        let screen = terminal.screen();
        let numbers = screen.numbers();
        Self {
            first: numbers.start,
            top: screen.top(),
            end: numbers.end,
        }
    }
}

/// Where the cursor is and how it looks.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cursor {
    /// The number of its line.
    pub line: u64,
    /// From 0.
    pub column: u32,
    /// 0 for a block, 1 for a line below, 2 for a bar.
    pub shape: u8,
    /// Whether it is shown.
    pub is_shown: bool,
    /// Whether it blinks.
    pub blinks: bool,
}

impl Cursor {
    pub(crate) fn of(terminal: &Terminal) -> Self {
        let screen = terminal.screen();
        let cursor = screen.cursor();
        let (shape, blinks) = terminal.cursor_look();
        Self {
            line: screen.top() + cursor.row as u64,
            column: cursor.column as u32,
            shape: match shape {
                Shape::Block => 0,
                Shape::Underline => 1,
                Shape::Bar => 2,
            },
            is_shown: terminal.modes().shows_cursor,
            blinks,
        }
    }
}

/// Letters next to each other that look the same.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Run {
    /// How many bytes of the text are theirs.
    pub bytes: u32,
    /// How many columns they take.
    pub columns: u32,
    /// The number of their link, or 0.
    pub link: u16,
    /// The bits of `beonux_terminal::style::attribute`.
    pub attributes: u8,
    /// 0 for none, then one line, two, a wave, dots and dashes.
    pub underline: u8,
    /// Of the letters, which can be read on their ground.
    pub text: Exact,
    /// Behind the letters.
    pub ground: Exact,
    /// Of the underline.
    pub line: Exact,
    /// Whether the ground is another one than that of the page.
    pub has_ground: bool,
}

impl Run {
    pub(crate) fn all(terminal: &Terminal, line: u64) -> Option<Vec<Self>> {
        let line = terminal.screen().line(line)?;
        let seen = |run: &line::Run| Self::of(run, terminal.colours());
        Some(line.runs.iter().map(seen).collect())
    }

    fn of(run: &line::Run, colours: &Colours) -> Self {
        let style = &run.style;
        let (text, ground) = colours.pair(style, false);
        let line = match style.line {
            Colour::USUAL => text,
            own => colours.exact(own, Name::Text),
        };
        Self {
            bytes: run.bytes,
            columns: run.columns,
            link: style.link,
            attributes: style.attributes,
            underline: style.underline as u8,
            text,
            ground: ground.unwrap_or_else(|| colours.named(Name::Ground)),
            line,
            has_ground: ground.is_some(),
        }
    }
}

/// A structured command block marked by the shell (OSC 133).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Block {
    /// Block sequence number, or 0 when absent.
    pub number: u32,
    /// 0 asking, 1 running, 2 ended.
    pub stage: u8,
    /// Whether an exit status was reported.
    pub has_exit: bool,
    /// Exit code reported by the shell, or 0 when absent.
    pub exit: i32,
    /// Elapsed duration in milliseconds once ended.
    pub duration_ms: u64,
}

impl Block {
    pub(crate) fn of(block: &beonux_terminal::block::Block) -> Self {
        use beonux_terminal::block::Stage;
        let (stage, has_exit, exit, duration_ms) = match block.stage {
            Stage::Asking => (0, false, 0, 0),
            Stage::Running(_) => (1, false, 0, 0),
            Stage::Ended { exit, time } => (
                2,
                exit.is_some(),
                exit.unwrap_or(0),
                time.as_millis() as u64,
            ),
        };
        Self {
            number: block.number,
            stage,
            has_exit,
            exit,
            duration_ms,
        }
    }
}
