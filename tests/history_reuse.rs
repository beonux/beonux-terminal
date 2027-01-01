// SPDX-License-Identifier: MIT OR Apache-2.0
//! Old lines stay as they were written while their pages move and their room is used again.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod support;

use beonux_terminal::style::{Colour, Style};
use beonux_terminal::terminal::Terminal;
use support::THEME;

const ADDRESSES: usize = 50;

/// How many letters a line has: pages with long, short and empty lines follow each other.
fn length(number: usize) -> usize {
    [3, 180, 20, 0, 90, 300, 1][(number / 256) % 7] * (1 + number % 3) / 3
}

fn colour(number: usize) -> Colour {
    Colour::exact((number % 251) as u8, (number % 13) as u8, 9)
}

fn written(number: usize) -> String {
    let (red, green) = (number % 251, number % 13);
    let text = "漢é".repeat(length(number) / 2);
    let address = number % ADDRESSES;
    format!(
        "{number}\x1b[38;2;{red};{green};9m\x1b]8;;https://a.example/{address}\x07{text}\x1b]8;;\x07\x1b[0m\r\n"
    )
}

/// Every line that is left is the one that was written, with its colour and its link.
fn holds(terminal: &Terminal) -> usize {
    let screen = terminal.screen();
    let lines = screen.numbers().start..screen.numbers().end - 1;
    for number in lines.clone() {
        let (line, n) = (screen.line(number).unwrap(), number as usize);
        let letters = "漢é".repeat(length(n) / 2);
        assert_eq!(*line.text, *format!("{n}{letters}"));
        if letters.is_empty() {
            continue;
        }
        let style = line.runs.last().unwrap().style;
        assert_eq!(style.text, colour(n), "line {n}");
        let address = format!("https://a.example/{}", n % ADDRESSES);
        assert_eq!(terminal.link(style.link), Some(&*address), "line {n}");
    }
    lines.count()
}

#[test]
fn old_lines_stay_as_written_while_their_room_is_used_again() {
    let mut terminal = Terminal::new(1, 1000, 1000, THEME);
    for page in 0..60 {
        for number in page * 256..(page + 1) * 256 {
            terminal.write(written(number).as_bytes());
        }
        let kept = holds(&terminal);
        assert!(
            kept == (page + 1) * 256 || (1000..1512).contains(&kept),
            "{kept}"
        );
    }
    // Emptied, and filled again.
    terminal.write(b"\x1b[3J");
    for number in 60 * 256..90 * 256 {
        terminal.write(written(number).as_bytes());
    }
    assert!(holds(&terminal) >= 1000);
}

/// What the history and the screen say, without the breaks of the width.
fn all_text(terminal: &Terminal) -> String {
    let screen = terminal.screen();
    let lines = screen.numbers().filter_map(|number| screen.line(number));
    lines.map(|line| line.text.to_string()).collect()
}

/// A window goes to a quarter of the screen and back, with a full history of long lines.
#[test]
fn a_moment_in_a_narrow_window_loses_no_line() {
    let mut terminal = Terminal::new(24, 80, 1024, THEME);
    (0..4000).for_each(|number| terminal.write(format!("{number:-<79}\r\n").as_bytes()));
    let (before, held) = (all_text(&terminal), terminal.screen().numbers().count());
    terminal.resize(24, 40);
    assert_eq!(all_text(&terminal), before);
    terminal.resize(24, 20);
    terminal.resize(24, 80);
    assert_eq!(all_text(&terminal), before);
    // New lines bring a history that is too long back to its size.
    terminal.resize(24, 40);
    (0..4000).for_each(|number| terminal.write(format!("{number}\r\n").as_bytes()));
    assert!(terminal.screen().numbers().count() <= held + 256);
    // One that is narrower still has an end too: a column would need eighty times the lines.
    (0..4000).for_each(|number| terminal.write(format!("{number:-<39}\r\n").as_bytes()));
    terminal.resize(24, 1);
    assert!(terminal.screen().numbers().count() < 4 * 1536 + 512 + 24);
}

/// Every character with its look, without the breaks of the width.
fn all_looks(terminal: &Terminal) -> Vec<(char, Style)> {
    let screen = terminal.screen();
    let lines = screen.numbers().filter_map(|number| screen.line(number));
    let mut looks = Vec::new();
    for line in lines {
        let mut from = 0;
        for run in &line.runs {
            let end = from + run.bytes as usize;
            looks.extend(line.text[from..end].chars().map(|one| (one, run.style)));
            from = end;
        }
    }
    looks
}

/// Packed lines go through two other widths, with all that a line can have.
#[test]
fn colours_links_and_emoji_come_back_from_every_width() {
    let mut terminal = Terminal::new(24, 80, 1024, THEME);
    for number in 0..1000 {
        let (colour, address) = (number % 256, number % ADDRESSES);
        let line = format!(
            "{number} \x1b[38;5;{colour};4:3m漢字かな 👩‍🚀 🇫🇷 👍🏽 e\u{301}\x1b[m \x1b]8;;https://a.example/{address}\x07{}\x1b]8;;\x07.\r\n",
            "link-".repeat(number % 40)
        );
        terminal.write(line.as_bytes());
    }
    let before = all_looks(&terminal);
    assert!(before.iter().any(|(_, style)| style.link > 0));
    assert!(before.iter().any(|(one, _)| *one == '\u{1F680}'));
    for columns in [33, 120, 80] {
        terminal.resize(24, columns);
        assert!(all_looks(&terminal) == before, "{columns} columns");
    }
}
