// SPDX-License-Identifier: MIT OR Apache-2.0
//! The text of a terminal that comes back in another one.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod support;

use beonux_terminal::terminal::Terminal;

fn terminal(columns: usize) -> Terminal {
    Terminal::new(5, columns, 1000, support::THEME)
}

/// The text of each line, and its looks.
fn lines(terminal: &Terminal) -> Vec<(String, String)> {
    let screen = terminal.screen();
    let lines = screen.numbers().filter_map(|number| screen.line(number));
    let looks = |line: &beonux_terminal::line::Line| format!("{:?}", line.runs);
    lines
        .map(|line| (line.text.to_string(), looks(&line)))
        .filter(|(text, _)| !text.is_empty())
        .collect()
}

#[test]
fn a_text_comes_back_as_it_looked() {
    let mut old = terminal(20);
    let looks = [
        "0",
        "1",
        "2",
        "3",
        "5",
        "7",
        "8",
        "9",
        "4",
        "4:2",
        "4:3",
        "4:4",
        "4:5",
        "31",
        "97",
        "44",
        "38;5;200",
        "48;2;1;2;3",
        "4;58;2;9;8;7",
        "1;3;4;32;45",
    ];
    for look in looks {
        old.write(format!("\x1b[{look}mlook {look}\x1b[m é世\r\n").as_bytes());
    }
    let text = old.kept(1000);
    let mut new = terminal(20);
    new.show_kept(&text);
    assert_eq!(lines(&new), lines(&old));
}

#[test]
fn a_long_line_is_one_line_again() {
    let mut old = terminal(10);
    old.write(b"one two three four five six\r\n");
    let mut new = terminal(40);
    new.show_kept(&old.kept(1000));
    assert_eq!(lines(&new)[0].0, "one two three four five six");
}

#[test]
fn only_the_last_lines_before_the_prompt_are_kept() {
    let mut old = terminal(20);
    for number in 0..50 {
        old.write(format!("line {number}\r\n").as_bytes());
    }
    old.write(b"\x1b]133;A\x1b\\$ \x1b]133;B\x1b\\not yet run");
    let text = old.kept(3);
    assert!(text.contains("line 47") && text.contains("line 49"));
    assert!(
        !text.contains("line 46") && !text.contains("not yet"),
        "{text:?}"
    );
}

#[test]
fn a_kept_text_asks_and_rings_nothing() {
    let mut new = terminal(20);
    new.show_kept("\x07\x1b[c\x1b]9;hello\x07");
    assert!(new.take_answers().is_empty() && new.take_events().is_empty());
}
