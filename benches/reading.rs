// SPDX-License-Identifier: MIT OR Apache-2.0
//! How many megabytes in a second the reader alone and the whole terminal take. The best of
//! several rounds counts, as other programs can only make a round slower.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use beonux_terminal::colours::Theme;
use beonux_terminal::reader::{Reader, Receiver, Sequence};
use beonux_terminal::terminal::Terminal;
use std::hint::black_box;
use std::time::{Duration, Instant};

const ROUNDS: usize = 7;
/// What one read from a program brings at most.
const PART: usize = 65_536;

struct Nothing;

impl Receiver for Nothing {
    fn print(&mut self, text: &str) {
        black_box(text);
    }
    fn control(&mut self, byte: u8) {
        black_box(byte);
    }
    fn escape(&mut self, _: Option<u8>, last: u8) {
        black_box(last);
    }
    fn sequence(&mut self, sequence: &Sequence) {
        black_box(sequence);
    }
    fn command(&mut self, bytes: &[u8]) {
        black_box(bytes);
    }
}

fn best(mut round: impl FnMut() -> Duration) -> f64 {
    (0..ROUNDS)
        .map(|_| round())
        .min()
        .unwrap_or_default()
        .as_secs_f64()
}

fn read(bytes: &[u8]) -> Duration {
    let (mut reader, start) = (Reader::new(), Instant::now());
    bytes
        .chunks(PART)
        .for_each(|part| reader.read(part, &mut Nothing));
    start.elapsed()
}

fn write(bytes: &[u8]) -> Duration {
    let theme = Theme {
        text: [0; 3],
        ground: [0; 3],
        cursor: [0; 3],
        numbered: [[0; 3]; 16],
    };
    let (mut terminal, start) = (Terminal::new(50, 160, 10_000, theme), Instant::now());
    bytes.chunks(PART).for_each(|part| terminal.write(part));
    black_box(terminal.screen().cursor());
    start.elapsed()
}

fn main() {
    let cells: String = (1..=50)
        .map(|row| format!("\x1b[{row};1H\x1b[38;5;{row}m{}", "x".repeat(160)))
        .collect();
    let pixels = "A".repeat(4096);
    let picture = format!("\x1b_Ga=T,i=1,q=2,f=24,s=64,v=16;{pixels}\x1b\\\x1b[H");
    let sixel = format!("\x1bPq{}\x1b\\\x1b[H", "#1!9~#2BCDEFGHIJ-".repeat(20));
    let samples = [
        (
            "plain text",
            "The quick brown fox jumps over the lazy dog, line after line.\r\n",
        ),
        (
            "many colours",
            "\x1b[1;32mok\x1b[0m \x1b[38;2;10;20;30mfile.rs\x1b[0m\r\n",
        ),
        ("many languages", "日本語のテキスト, Ελληνικά, français\r\n"),
        ("short lines", "y\r\n"),
        ("a full screen", &cells),
        ("pictures", &picture),
        ("sixel pictures", &sixel),
    ];
    // `cargo bench -- plain` measures only what has this word in its name.
    let wanted = std::env::args()
        .skip(1)
        .find(|word| !word.starts_with('-'))
        .unwrap_or_default();
    for (name, piece) in samples
        .into_iter()
        .filter(|(name, _)| name.contains(&wanted))
    {
        let bytes = piece.repeat((8 << 20) / piece.len()).into_bytes();
        let megabytes = bytes.len() as f64 / 1e6;
        let reader = megabytes / best(|| read(&bytes));
        let terminal = megabytes / best(|| write(&bytes));
        println!("{name}: reader {reader:.0} MB/s, terminal {terminal:.0} MB/s");
    }
}
