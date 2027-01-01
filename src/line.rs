// SPDX-License-Identifier: MIT OR Apache-2.0
//! Rows of cells, which programs change, and lines, which are small and stay as they are.

use crate::looks::Looks;
use crate::style::Style;
use crate::width::width;
use std::ops::Range;

const NOTHING: char = '\0';
/// Stands in a cell with a picture, until something is written there. Nobody can see it.
pub const COVERED: char = '\u{10EEEE}';
/// The bytes of a character and three marks at most.
const LONGEST: usize = 16;
/// How many cells are copied at once.
pub(crate) const GROUP: usize = 64;

/// One place on the screen, in eight bytes. Its style and its marks are numbers of [`Looks`].
#[derive(Clone, Copy, Debug, Eq)]
pub(crate) struct Cell {
    /// The character. NUL is the second half of a wide one.
    pub character: char,
    pub style: u16,
    pub marks: u16,
}

impl PartialEq for Cell {
    /// Compares all eight bytes at once.
    fn eq(&self, other: &Self) -> bool {
        self.bits() == other.bits()
    }
}

impl Cell {
    /// An empty cell of the usual style.
    pub const PLAIN: Self = Self::new(' ', 0);

    pub const fn new(character: char, style: u16) -> Self {
        Self {
            character,
            style,
            marks: 0,
        }
    }

    const fn bits(self) -> u64 {
        self.character as u64 | (self.style as u64) << 32 | (self.marks as u64) << 48
    }

    /// Whether it is the second half of a wide character.
    pub const fn is_second_half(&self) -> bool {
        self.character as u32 == 0
    }

    /// Whether it is one ASCII character without marks, as nearly all are.
    const fn is_simple(&self) -> bool {
        (self.marks == 0) & !self.is_second_half() & self.character.is_ascii()
    }

    /// Puts the character and its marks there as UTF-8. Says how many bytes they take.
    fn encode(self, looks: &Looks, bytes: &mut [u8]) -> usize {
        let mut length = 0;
        let mut add = |character: char| {
            if character != NOTHING {
                length += character.encode_utf8(&mut bytes[length..]).len();
            }
        };
        add(self.character);
        if self.marks != 0 {
            looks.marks(self.marks).into_iter().for_each(add);
        }
        length
    }
}

/// What a line begins, as the shell has told it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Marks {
    /// The number of the block that begins here, or 0.
    pub block: u32,
    /// Whether the output of a command begins here.
    pub is_output: bool,
    /// The number by which pictures know the line they begin in, or 0.
    pub anchor: u32,
}

/// A row of the screen.
#[derive(Clone, Debug)]
pub(crate) struct Row {
    cells: Vec<Cell>,
    /// Whether the text goes on in the next row, because this one was full.
    pub is_wrapped: bool,
    /// Whether a wide character did not fit into the last column and began the next row. That
    /// column is then no part of the text.
    pub is_short: bool,
    /// What begins here.
    pub marks: Marks,
    /// Two rows with the same stamp look the same. 0 after a change.
    pub stamp: u64,
    /// From this column on, every cell is plain.
    used: usize,
}

impl Row {
    /// An empty row.
    pub fn new(columns: usize) -> Self {
        let cells = vec![Cell::PLAIN; columns];
        Self {
            cells,
            is_wrapped: false,
            is_short: false,
            marks: Marks::default(),
            stamp: 0,
            used: 0,
        }
    }

    /// Whether nothing is in it.
    pub fn is_empty(&self) -> bool {
        self.content().is_empty()
    }

    /// All cells, one for each column.
    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    /// Cuts the row or adds blanks, until it has this many columns.
    pub fn resize(&mut self, columns: usize) {
        self.cells.resize(columns, Cell::PLAIN);
        self.used = self.used.min(columns);
        self.stamp = 0;
    }

    /// The cells before this column, to change them. Every other cell stays as it is.
    pub fn cells_to(&mut self, end: usize) -> &mut [Cell] {
        self.stamp = 0;
        self.used = self.used.max(end);
        &mut self.cells[..end]
    }

    /// All cells, to give their looks other numbers. Nobody can see that change.
    pub fn cells_as_they_look(&mut self) -> &mut [Cell] {
        &mut self.cells
    }

    /// Empties the row with a blank of this style, and only touches what was used.
    pub fn clear(&mut self, style: u16) {
        let blank = Cell::new(' ', style);
        let end = if style == 0 {
            self.used
        } else {
            self.cells.len()
        };
        self.cells[..end].fill(blank);
        self.used = if style == 0 { 0 } else { end };
        (self.is_wrapped, self.is_short) = (false, false);
        (self.stamp, self.marks) = (0, Marks::default());
    }

    /// The cells without the empty end. A wrapped row has none.
    pub fn content(&self) -> &[Cell] {
        if self.is_wrapped {
            // Something may have been written into that room later.
            let is_short = self.is_short && self.cells.last() == Some(&Cell::PLAIN);
            return &self.cells[..self.cells.len() - usize::from(is_short)];
        }
        let used = &self.cells[..self.used];
        let last = used.iter().rposition(|&cell| cell != Cell::PLAIN);
        &used[..last.map_or(0, |last| last + 1)]
    }

    /// Adds the characters and the looks to those of other rows. The characters are UTF-8, which
    /// only a reader has to check: most rows are never looked at again.
    pub fn write(&self, looks: &Looks, text: &mut Vec<u8>, runs: &mut Vec<Run>) {
        for cells in self.content().chunk_by(|one, next| one.style == next.style) {
            let before = text.len();
            cells
                .chunks(GROUP)
                .for_each(|group| write_group(group, looks, text));
            let bytes = (text.len() - before) as u32;
            let style = looks.style(cells[0].style);
            runs.push(Run {
                style,
                columns: cells.len() as u32,
                bytes,
            });
        }
    }

    /// The same content in little room, without the empty end.
    pub fn line(&self, looks: &Looks) -> Line {
        let (mut text, mut runs) = (Vec::new(), Vec::new());
        self.write(looks, &mut text, &mut runs);
        Line {
            text: String::from_utf8(text).unwrap_or_default().into(),
            runs: runs.into(),
            is_wrapped: self.is_wrapped,
            marks: self.marks,
            stamp: self.stamp,
        }
    }
}

/// Adds the characters of at most [`GROUP`] cells. Nearly always they are all ASCII, and then they
/// are copied together.
fn write_group(cells: &[Cell], looks: &Looks, text: &mut Vec<u8>) {
    let mut bytes = [0; GROUP];
    let mut is_simple = true;
    for (byte, cell) in bytes.iter_mut().zip(cells) {
        is_simple &= cell.is_simple();
        *byte = cell.character as u8;
    }
    if is_simple {
        text.extend_from_slice(&bytes[..cells.len()]);
    } else {
        let (mut bytes, mut length) = ([0; GROUP * LONGEST], 0);
        for cell in cells {
            length += cell.encode(looks, &mut bytes[length..]);
        }
        text.extend_from_slice(&bytes[..length]);
    }
}

/// Cells next to each other with the same look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    /// Their look.
    pub style: Style,
    /// How many columns they take.
    pub columns: u32,
    /// How many bytes of the text are theirs.
    pub bytes: u32,
}

/// A row that no program changes any more.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Line {
    /// The characters.
    pub text: Box<str>,
    /// The looks, from left to right.
    pub runs: Box<[Run]>,
    /// As in the row it came from.
    pub is_wrapped: bool,
    /// As in the row it came from.
    pub marks: Marks,
    /// As in the row it came from.
    pub stamp: u64,
}

impl Line {
    /// How many columns its characters take.
    pub(crate) fn columns(&self) -> usize {
        self.runs.iter().map(|run| run.columns as usize).sum()
    }

    /// Its characters, each with the column it begins in. A mark has that of its character. A
    /// picture is a blank.
    pub fn characters(&self) -> impl Iterator<Item = (usize, char)> + '_ {
        let (mut last, mut next) = (0, 0);
        self.text.chars().map(move |character| {
            let columns = width(character);
            if columns > 0 {
                last = next;
                next += columns;
            }
            (last, if character == COVERED { ' ' } else { character })
        })
    }

    /// Adds the text in these columns to a string.
    pub fn push_text(&self, columns: Range<usize>, text: &mut String) {
        let wanted = self
            .characters()
            .filter(|(column, _)| columns.contains(column));
        text.extend(wanted.map(|(_, character)| character));
    }
}
