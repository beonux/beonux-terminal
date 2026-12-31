// SPDX-License-Identifier: MIT OR Apache-2.0
//! A small terminal for the tests.
#![allow(dead_code)]

use beonux_terminal::colours::Theme;
use beonux_terminal::terminal::{Shown, Terminal};

/// Colours that are easy to tell apart.
pub const THEME: Theme = Theme {
    text: [1; 3],
    ground: [2; 3],
    cursor: [3; 3],
    numbered: [[4; 3]; 16],
};

/// A terminal of this size, after a program has written this.
pub fn after(rows: usize, columns: usize, text: &str) -> Terminal {
    let mut terminal = Terminal::new(rows, columns, 100, THEME);
    terminal.write(text.as_bytes());
    terminal
}

/// The rows of the screen, without the blanks at their ends.
pub fn rows(terminal: &Terminal) -> Vec<String> {
    let screen = terminal.screen();
    let lines = screen.top()..screen.numbers().end;
    lines
        .map(|number| screen.line(number).unwrap().text.trim_end().to_owned())
        .collect()
}

/// The lines above the screen.
pub fn above(terminal: &Terminal) -> Vec<String> {
    let screen = terminal.screen();
    let lines = screen.numbers().start..screen.top();
    lines
        .map(|number| screen.line(number).unwrap().text.to_string())
        .collect()
}

/// Row and column of the cursor.
pub fn place(terminal: &Terminal) -> (usize, usize) {
    let cursor = terminal.screen().cursor();
    (cursor.row, cursor.column)
}

/// What the terminal answers when a program writes this.
pub fn answer(text: &str) -> String {
    String::from_utf8(after(5, 20, text).take_answers()).unwrap()
}

/// Two red pixels next to each other.
pub const RED: &str = "/wAA/wAA";

/// An order of the Kitty terminal.
pub fn order(keys: &str, text: &str) -> String {
    format!("\x1b_G{keys};{text}\x1b\\")
}

/// All pictures, from the lowest to the highest.
pub fn all(terminal: &Terminal) -> Vec<Shown<'_>> {
    let numbers = terminal.screen().numbers();
    terminal.pictures(numbers.start..=numbers.end - 1)
}
