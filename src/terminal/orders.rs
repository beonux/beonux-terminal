// SPDX-License-Identifier: MIT OR Apache-2.0
//! Escape and control sequences.

use super::{Shape, State};
use crate::colours::{contrast, Name};
use crate::reader::Sequence;
use crate::screen::Part;
use crate::sixel::COLOURS;

/// The most titles that `CSI 22 t` keeps.
const MOST_TITLES: usize = 16;
/// The sides of a Sixel picture that programs are told. A larger one would go over the limit.
const MOST_WIDE: u32 = 4096;
/// What we say we are: a VT220 with colours and Sixel, that can write to the clipboard.
const DEVICE: &str = "\x1b[?62;4;22;52c";

impl State {
    pub(super) fn feed_line(&mut self) {
        let returns = self.modes.returns_on_feed;
        let screen = self.screen();
        screen.feed_line();
        if returns {
            screen.move_to_column(0);
        }
    }

    pub(super) fn obey_escape(&mut self, between: Option<u8>, last: u8) {
        match (between, last) {
            (None, last) => self.obey_simple_escape(last),
            (Some(b'#'), b'8') => self.screen().fill_with_test_letters(),
            (Some(b'('), set) => self.draws_lines[0] = set == b'0',
            (Some(b')'), set) => self.draws_lines[1] = set == b'0',
            _ => {}
        }
    }

    fn obey_simple_escape(&mut self, last: u8) {
        match last {
            b'7' | b'8' => self.keep_or_restore_cursor(last == b'7'),
            b'D' => self.screen().feed_line(),
            b'E' => {
                self.screen().feed_line();
                self.screen().move_to_column(0);
            }
            b'H' => self.screen().set_tab(true),
            b'M' => self.screen().feed_line_back(),
            b'c' => self.reset(),
            _ => {}
        }
    }

    pub(super) fn obey_sequence(&mut self, sequence: &Sequence) {
        match (sequence.mark, sequence.between) {
            // The most frequent one by far.
            (None, None) if sequence.last == b'm' => self.screen().style_mut().obey(sequence),
            (None, None) => self.obey_plain(sequence),
            (Some(b'?'), None) => self.obey_private(sequence),
            (Some(_), None) => self.obey_keyboard(sequence),
            (mark, Some(between)) => self.obey_rare(mark, between, sequence),
        }
    }

    /// Orders with a sign before their last letter.
    fn obey_rare(&mut self, mark: Option<u8>, between: u8, sequence: &Sequence) {
        match (mark, between, sequence.last) {
            (mark, b'$', b'p') => self.answer_mode(mark, sequence),
            (None, b' ', b'q') => self.set_cursor_look(sequence),
            (None, b'!', b'p') => self.reset_softly(),
            _ => {}
        }
    }

    /// Movements. What is not one goes on to the next group.
    fn obey_plain(&mut self, sequence: &Sequence) {
        let count = usize::from(sequence.number_or(0, 1));
        let screen = self.screen();
        match sequence.last {
            b'A' => screen.move_up(count),
            b'B' | b'e' => screen.move_down(count),
            b'C' | b'a' => screen.move_right(count),
            b'D' => screen.move_left(count),
            b'G' | b'`' => screen.move_to_column(count - 1),
            b'H' | b'f' => {
                screen.move_to(count - 1, usize::from(sequence.number_or(1, 1)) - 1);
            }
            b'd' => screen.move_to_row(count - 1),
            _ => self.obey_line_movement(sequence, count),
        }
    }

    fn obey_line_movement(&mut self, sequence: &Sequence, count: usize) {
        let screen = self.screen();
        match sequence.last {
            b'E' => {
                screen.move_down(count);
                screen.move_to_column(0);
            }
            b'F' => {
                screen.move_up(count);
                screen.move_to_column(0);
            }
            b'I' => screen.move_to_next_tab(count),
            b'Z' => screen.move_to_tab_before(count),
            _ => self.obey_edit(sequence, count),
        }
    }

    fn obey_edit(&mut self, sequence: &Sequence, count: usize) {
        let screen = self.screen();
        match sequence.last {
            b'@' => screen.insert_cells(count),
            b'P' => screen.delete_cells(count),
            b'X' => screen.erase_from_cursor(count),
            b'L' => screen.insert_rows(count),
            b'M' => screen.delete_rows(count),
            _ => self.obey_erasure(sequence, count),
        }
    }

    fn obey_erasure(&mut self, sequence: &Sequence, count: usize) {
        match sequence.last {
            b'S' => self.screen().scroll_up(count),
            b'T' => self.screen().scroll_down(count),
            b'J' => self.erase_in_screen(sequence.numbers()[0]),
            b'K' => self.erase_in_row(sequence.numbers()[0]),
            _ => self.obey_other(sequence, count),
        }
    }

    fn erase_in_row(&mut self, number: u16) {
        if let Some(part) = part(number) {
            self.screen().erase_in_row(part);
        }
    }

    fn obey_other(&mut self, sequence: &Sequence, count: usize) {
        let first = sequence.numbers()[0];
        match sequence.last {
            b'b' => self.repeat(count),
            b'c' => self.answer_device(first),
            b'g' => self.forget_tabs(first),
            b'h' | b'l' => self.set_modes(sequence),
            b'n' => self.answer_status(first),
            b'r' => {
                let end = sequence.number_or(1, u16::MAX);
                self.screen().set_region(count - 1, end.into());
            }
            _ => self.obey_window_or_cursor(sequence.last, first),
        }
    }

    fn obey_window_or_cursor(&mut self, last: u8, number: u16) {
        match last {
            b's' | b'u' => self.keep_or_restore_cursor(last == b's'),
            b't' => self.obey_window(number),
            _ => {}
        }
    }

    fn answer_device(&mut self, number: u16) {
        if number == 0 {
            self.answer(DEVICE);
        }
    }

    fn forget_tabs(&mut self, number: u16) {
        match number {
            0 => self.screen().set_tab(false),
            3 => self.screen().clear_tabs(),
            _ => {}
        }
    }

    fn obey_private(&mut self, sequence: &Sequence) {
        match sequence.last {
            b'h' | b'l' => {
                for &mode in sequence.numbers() {
                    self.set_private_mode(mode, sequence.last == b'h');
                }
            }
            b'u' => {
                let flags = self.modes.keyboard(self.alternate.is_some());
                self.answer(&format!("\x1b[?{flags}u"));
            }
            b'J' => self.erase_in_screen(sequence.numbers()[0]),
            b'S' => self.answer_limit(sequence.numbers()[0]),
            b'n' if sequence.numbers()[0] == 996 => self.answer_theme(),
            _ => {}
        }
    }

    fn obey_keyboard(&mut self, sequence: &Sequence) {
        let is_alternate = self.alternate.is_some();
        let first = sequence.numbers()[0];
        match (sequence.mark, sequence.last) {
            (Some(b'>'), b'u') => self.modes.push_keyboard(is_alternate, first),
            (Some(b'<'), b'u') => {
                let count = usize::from(sequence.number_or(0, 1));
                self.modes.pop_keyboard(is_alternate, count);
            }
            (Some(b'='), b'u') => {
                let way = sequence.number_or(1, 1);
                self.modes.change_keyboard(is_alternate, first, way);
            }
            (Some(b'>'), b'm') if first == 4 => {
                self.modes.other_keys = sequence.number_or(1, 0).min(2) as u8;
            }
            (Some(b'>'), b'c') => self.answer("\x1b[>1;1;0c"),
            (Some(b'>'), b'q') => {
                self.answer(concat!(
                    "\x1bP>|Beonux Terminal ",
                    env!("CARGO_PKG_VERSION"),
                    "\x1b\\"
                ));
            }
            _ => {}
        }
    }

    fn set_modes(&mut self, sequence: &Sequence) {
        let is_on = sequence.last == b'h';
        for mode in sequence.numbers() {
            match mode {
                4 => self.screen().inserts = is_on,
                20 => self.modes.returns_on_feed = is_on,
                _ => {}
            }
        }
    }

    fn answer_mode(&mut self, mark: Option<u8>, sequence: &Sequence) {
        let mode = sequence.numbers()[0];
        if mark == Some(b'?') {
            let state = self.private_mode(mode);
            self.answer(&format!("\x1b[?{mode};{state}$y"));
        } else if mark.is_none() {
            let state = match mode {
                4 => 2 - u8::from(self.screen().inserts),
                20 => 2 - u8::from(self.modes.returns_on_feed),
                _ => 0,
            };
            self.answer(&format!("\x1b[{mode};{state}$y"));
        }
    }

    /// Whether the page is dark, as contrast sees it.
    pub(super) fn is_dark(&self) -> bool {
        let ground = self.colours.named(Name::Ground);
        contrast(ground, [255; 3]) > contrast(ground, [0; 3])
    }

    /// 1 for a dark theme and 2 for a light one.
    pub(super) fn answer_theme(&mut self) {
        self.answer(if self.is_dark() {
            "\x1b[?997;1n"
        } else {
            "\x1b[?997;2n"
        });
    }

    fn answer_status(&mut self, question: u16) {
        match question {
            5 => self.answer("\x1b[0n"),
            6 => {
                let (row, column) = self.screen().place_in_region();
                self.answer(&format!("\x1b[{};{}R", row + 1, column + 1));
            }
            _ => {}
        }
    }

    fn erase_in_screen(&mut self, number: u16) {
        if number == 3 {
            self.screen().clear_history();
        } else if let Some(part) = part(number) {
            let cursor = self.screen().cursor();
            let is_at_start = (cursor.row, cursor.column) == (0, 0);
            if part == Part::All || part == Part::After && is_at_start {
                // Also one that begins above the screen.
                self.clear_pictures();
            }
            self.screen().erase_in_screen(part);
        }
    }

    /// How many colours and pixels a Sixel picture may have (XTSMGRAPHICS).
    fn answer_limit(&mut self, item: u16) {
        self.answer(&match item {
            1 => format!("\x1b[?1;0;{COLOURS}S"),
            2 => format!("\x1b[?2;0;{MOST_WIDE};{MOST_WIDE}S"),
            _ => format!("\x1b[?{item};1S"),
        });
    }

    fn repeat(&mut self, count: usize) {
        let character = self.last_character;
        let screen = self.screen();
        // More than fills the screen changes nothing that anybody can see.
        let (rows, columns) = screen.size();
        (0..count.min(rows * columns)).for_each(|_| screen.put(character));
    }

    fn set_cursor_look(&mut self, sequence: &Sequence) {
        let number = sequence.numbers()[0];
        self.shape = match number {
            0..=2 => Shape::Block,
            3 | 4 => Shape::Underline,
            5 | 6 => Shape::Bar,
            _ => return,
        };
        self.blinks = number == 0 || number % 2 == 1;
    }

    /// Titles, which a program keeps and puts back. The title itself is never told to a program:
    /// one program could put orders in it that another would then read as typed text.
    fn obey_window(&mut self, order: u16) {
        match order {
            14 | 16 => {
                let (rows, columns) = self.screen().size();
                let [width, height] = self.cell;
                self.answer(&match order {
                    14 => format!(
                        "\x1b[4;{};{}t",
                        height * rows as u32,
                        width * columns as u32
                    ),
                    _ => format!("\x1b[6;{height};{width}t"),
                });
            }
            18 => {
                let (rows, columns) = self.screen().size();
                self.answer(&format!("\x1b[8;{rows};{columns}t"));
            }
            22 if self.titles.len() < MOST_TITLES => self.titles.push(self.title.clone()),
            23 => {
                if let Some(title) = self.titles.pop() {
                    self.set_title(title);
                }
            }
            _ => {}
        }
    }

    /// Puts back what a program that crashed may have left (DECSTR).
    fn reset_softly(&mut self) {
        self.modes.shows_cursor = true;
        self.modes.has_application_arrows = false;
        self.draws_lines = [false; 2];
        self.set_in_use = 0;
        self.screen().reset_switches();
    }
}

fn part(number: u16) -> Option<Part> {
    match number {
        0 => Some(Part::After),
        1 => Some(Part::Before),
        2 => Some(Part::All),
        _ => None,
    }
}
