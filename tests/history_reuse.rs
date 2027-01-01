// SPDX-License-Identifier: MIT OR Apache-2.0
//! Old lines stay as they were written while their pages move and their room is used again.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod support;

use beonux_terminal::style::Colour;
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
