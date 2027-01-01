// SPDX-License-Identifier: MIT OR Apache-2.0
//! What must hold for any bytes. The fuzz targets try it with bytes made by chance, and the usual
//! tests with those that are kept in `fuzz/corpus`.
#![allow(dead_code)]

use beonux_terminal::colours::Theme;
use beonux_terminal::keys::pasted;
use beonux_terminal::layout::{Measures, Position};
use beonux_terminal::line::Line;
use beonux_terminal::places;
use beonux_terminal::selection::{find, Place, Selection, Unit};
use beonux_terminal::settings::{read, LETTERS, MOST_LINES};
use beonux_terminal::terminal::Terminal;
use beonux_terminal::width::width;

const THEME: Theme = Theme {
    text: [1; 3],
    ground: [2; 3],
    cursor: [3; 3],
    numbered: [[4; 3]; 16],
};
const MEASURES: Measures = Measures {
    line: 21.0,
    around_block: 10.0,
    above_output: 5.0,
    below_last: 16.0,
};

fn terminal(rows: u8, columns: u8) -> Terminal {
    Terminal::new(usize::from(rows % 32), usize::from(columns % 64), 50, THEME)
}

/// All text, and the place of the cursor.
fn picture(terminal: &Terminal) -> (Vec<String>, usize, usize) {
    let screen = terminal.screen();
    let lines = screen.numbers().filter_map(|number| screen.line(number));
    let cursor = screen.cursor();
    (
        lines.map(|line| line.text.to_string()).collect(),
        cursor.row,
        cursor.column,
    )
}

/// The cursor is on the screen, and no line is wider than it or has runs that do not fit its text.
fn check(terminal: &Terminal) {
    let screen = terminal.screen();
    let (rows, columns) = screen.size();
    assert!(screen.cursor().row < rows && screen.cursor().column < columns);
    for number in screen.numbers() {
        let line = screen.line(number).expect("a line for every number");
        let bytes: usize = line.runs.iter().map(|run| run.bytes as usize).sum();
        let wide: usize = line.runs.iter().map(|run| run.columns as usize).sum();
        assert_eq!(bytes, line.text.len());
        assert_eq!(wide, line.text.chars().map(width).sum::<usize>());
        // A wide character stays in the history of a window of one column, and returns with a
        // larger one.
        assert!(wide <= columns.max(2));
    }
    let lines = screen.numbers();
    for shown in terminal.pictures(lines.start..=lines.end - 1) {
        let [left, top, wide, high] = shown.place.part;
        let [width, height] = shown.picture.size;
        assert!(wide > 0 && high > 0 && left + wide <= width && top + high <= height);
        let lengths = shown.place.size.into_iter().chain(shown.place.offset);
        assert!(shown.place.size[0] > 0.0 && lengths.into_iter().all(f32::is_finite));
        assert!(lines.contains(&shown.line));
    }
}

/// The same bytes give the same picture, wherever a read has cut them in two.
pub fn stream(bytes: &[u8]) {
    let [rows, columns, cut, text @ ..] = bytes else {
        return;
    };
    let mut whole = terminal(*rows, *columns);
    whole.write(text);
    check(&whole);
    let (first, second) = text.split_at(usize::from(*cut).min(text.len()));
    let mut parts = terminal(*rows, *columns);
    parts.write(first);
    parts.write(second);
    assert_eq!(picture(&whole), picture(&parts));
    assert_eq!(whole.take_answers(), parts.take_answers());
    assert_eq!(whole.title(), parts.title());
}

/// Ends what a text has begun, and leaves the screen that has no history.
const ENDED: &[u8] = b"\x18\x1b[?1049l\x1b[r\x1b[999B\n";

/// Adds the lines that have left the screen since the last time.
fn note_old_lines(terminal: &Terminal, lines: &mut Vec<(u64, Line)>) {
    let screen = terminal.screen();
    let end = screen.numbers().end - screen.size().0 as u64;
    let next = lines.last().map_or(0, |(last, _)| last + 1);
    let new = screen.numbers().start.max(next)..end;
    lines.extend(new.filter_map(|number| Some((number, screen.line(number)?))));
}

/// A line of the history stays as it was, however many pages are packed after it.
pub fn history(bytes: &[u8]) {
    let [columns, text @ ..] = bytes else {
        return;
    };
    let (mut terminal, mut lines) = (terminal(3, *columns), Vec::new());
    for _ in 0..4 {
        terminal.write(text);
        terminal.write(ENDED);
        note_old_lines(&terminal, &mut lines);
        (0..200).for_each(|_| terminal.write(ENDED));
        let screen = terminal.screen();
        lines.retain(|(number, _)| screen.numbers().contains(number));
        for (number, line) in &lines {
            assert_eq!(screen.line(*number).as_ref(), Some(line));
            assert_eq!(screen.marks(*number), Some(line.marks));
        }
    }
}

/// A window of any size at any place shows lines in their order, and none twice.
pub fn window(bytes: &[u8]) {
    let mut terminal = terminal(8, 20);
    let mut position = Position::default();
    for part in bytes.split(|&byte| byte == 0xFF) {
        let [order, one, two, text @ ..] = part else {
            continue;
        };
        match order % 5 {
            0 => follow(
                &mut terminal,
                usize::from(*one % 32),
                usize::from(*two % 64),
            ),
            1 => position = scrolled(&terminal, position, f64::from(*one) * 9.0 - 999.0, *two),
            2 => mark(&terminal, u64::from(*one), usize::from(*two)),
            3 => search(&terminal, &String::from_utf8_lossy(text), one % 2 == 0),
            _ => {}
        }
        terminal.write(text);
        terminal.screen_mut().stamp_changes();
        check(&terminal);
    }
}

fn scrolled(terminal: &Terminal, from: Position, by: f64, height: u8) -> Position {
    let height = f64::from(height) * 4.0;
    let position = MEASURES.scroll(terminal.screen(), from, by, height);
    let placed = MEASURES.place(terminal.screen(), position, height);
    for pair in placed.windows(2) {
        assert!(pair[0].number == pair[1].number + 1 && pair[0].top > pair[1].top);
    }
    position
}

/// What stands at a place, if anything does.
fn character_at(terminal: &Terminal, (number, column): Place) -> Option<char> {
    let line = terminal.screen().line(number)?;
    let mut characters = line.characters();
    characters
        .find(|(at, character)| *at == column && width(*character) > 0)
        .map(|(_, character)| character)
}

/// A new size. Every place keeps its character, other than blanks at the end of a line, unless its line is gone.
fn follow(terminal: &mut Terminal, rows: usize, columns: usize) {
    // Places belong to the usual screen, and a full-screen program has another one.
    if terminal.is_alternate() {
        return terminal.resize(rows, columns);
    }
    let numbers = terminal.screen().numbers();
    let all = numbers.flat_map(|number| (0..64).step_by(5).map(move |at| (number, at)));
    let mut places: Vec<Place> = all
        .filter(|place| character_at(terminal, *place).is_some_and(|one| one != ' '))
        .collect();
    let before: Vec<_> = places
        .iter()
        .map(|place| character_at(terminal, *place))
        .collect();
    terminal.resize_following(rows, columns, &mut places);
    let kept = terminal.screen().numbers();
    // Text below the cursor is lost where it no longer fits, and a line above leaves a full history.
    // A wide character has no room in a single column.
    for (place, before) in places.iter().zip(before) {
        let is_gone = !kept.contains(&place.0) || columns < 2;
        assert!(
            is_gone || character_at(terminal, *place) == before,
            "{place:?} {before:?}"
        );
    }
}

fn mark(terminal: &Terminal, line: u64, column: usize) {
    let screen = terminal.screen();
    let start = (screen.numbers().start + line, column);
    for unit in [Unit::Character, Unit::Word, Unit::Line] {
        let end = (screen.numbers().start, column / 2);
        let marked = Selection { start, end, unit };
        assert!(!marked.text(screen).contains('\0'));
    }
}

/// What is found has the text that was looked for.
fn search(terminal: &Terminal, wanted: &str, is_up: bool) {
    let screen = terminal.screen();
    let from = (if is_up { screen.numbers().end } else { 0 }, 0);
    if let Some(found) = find(screen, wanted, from, is_up) {
        let text = found.text(screen).to_lowercase();
        assert!(
            text.contains(wanted.trim_end().to_lowercase().trim_end()),
            "{text:?}"
        );
    }
}

/// A pasted text has no controls, so it neither presses Enter unseen nor ends its frame.
pub fn paste(bytes: &[u8]) {
    let text = String::from_utf8_lossy(bytes);
    for (order, start, end) in [("", "", ""), ("\x1b[?2004h", "\x1b[200~", "\x1b[201~")] {
        let mut terminal = terminal(2, 20);
        terminal.write(order.as_bytes());
        let written = String::from_utf8(pasted(&text, terminal.modes())).expect("text");
        let inner = written
            .strip_prefix(start)
            .and_then(|rest| rest.strip_suffix(end));
        let inner = inner.expect("a frame");
        assert!(!inner.contains(|one: char| one.is_control() && !matches!(one, '\r' | '\t')));
        // Everything else arrives.
        let kept = |text: &str| text.chars().filter(|one| !one.is_control()).count();
        assert_eq!(kept(inner), kept(&text));
    }
}

/// Whatever is in the file, the settings can be used, and each fault names a line.
pub fn settings(bytes: &[u8]) {
    let text = String::from_utf8_lossy(bytes);
    let (settings, faults) = read(&text);
    assert!((LETTERS.0..=LETTERS.1).contains(&settings.letters));
    assert!(settings.lines <= MOST_LINES && !settings.font.is_empty());
    assert!(faults.is_sorted() && faults.iter().all(|&line| line <= text.lines().count()));
}

/// A file with windows is read whole or not at all, and says the same when it is written again.
pub fn places(bytes: &[u8]) {
    if let Some(windows) = places::read(&String::from_utf8_lossy(bytes)) {
        assert_eq!(places::read(&places::write(&windows)), Some(windows));
    }
}
