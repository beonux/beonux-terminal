// SPDX-License-Identifier: MIT OR Apache-2.0
//! The moment that a program has for its answer to a key.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use beonux_terminal::colours::Theme;
use beonux_terminal_app::program::starter;
use beonux_terminal_app::session::Session;
use beonux_terminal_app::start::Start;
use beonux_terminal_session::Size;
use std::process::Command;
use std::time::{Duration, Instant};

/// Starts a small script and waits until it has said that it is ready.
fn started(script: &str) -> Session {
    let mut command = Command::new("sh");
    command.args(["-c", script]);
    let size = Size {
        rows: 24,
        columns: 80,
        width: 0,
        height: 0,
    };
    let theme = Theme {
        text: [255; 3],
        ground: [0; 3],
        cursor: [255; 3],
        numbered: [[0; 3]; 16],
    };
    let session = Session::start(
        &starter(),
        &Start::program(command),
        size,
        (100, theme),
        |_| {},
    );
    let session = session.expect("a session");
    let start = Instant::now();
    while !shows(&session, "ready") {
        assert!(start.elapsed() < Duration::from_secs(20), "never ready");
        std::thread::sleep(Duration::from_millis(1));
    }
    session
}

fn shows(session: &Session, text: &str) -> bool {
    let terminal = session.terminal();
    let screen = terminal.screen();
    let mut lines = screen.numbers().filter_map(|number| screen.line(number));
    lines.any(|line| line.text.contains(text))
}

#[test]
fn an_answer_that_comes_at_once_is_there_before_the_picture() {
    let session = started("stty raw -echo; echo ready; exec cat");
    // Another program may hold this one up, so not every key has to succeed.
    let is_in_time = ('a'..='z').any(|letter| {
        std::thread::sleep(Duration::from_millis(5));
        session.ask(vec![letter as u8]) && shows(&session, &letter.to_string())
    });
    assert!(is_in_time);
}

#[test]
fn a_silent_program_holds_nobody_up() {
    let session = started("stty -echo; echo ready; exec sleep 30");
    std::thread::sleep(Duration::from_millis(50));
    let quickest = (0..20)
        .map(|_| {
            let start = Instant::now();
            assert!(!session.ask(b"x".to_vec()));
            start.elapsed()
        })
        .min();
    let quickest = quickest.expect("twenty keys");
    assert!(quickest >= Duration::from_millis(3), "{quickest:?}");
    assert!(quickest < Duration::from_millis(30), "{quickest:?}");
}

/// How much memory this process has in use.
fn memory() -> usize {
    let pages = std::fs::read_to_string("/proc/self/statm").expect("the memory");
    let pages = pages.split(' ').nth(1).and_then(|pages| pages.parse().ok());
    pages.map_or(0, |pages: usize| pages * 4096)
}

#[test]
fn a_program_that_never_reads_its_answers_fills_no_memory() {
    let many = "q=$(printf '\\033[6n%.0s' $(seq 1000))";
    let script = format!("stty raw -echo; {many}; echo ready; while :; do printf %s \"$q\"; done");
    let _session = started(&script);
    std::thread::sleep(Duration::from_millis(500));
    let before = memory();
    std::thread::sleep(Duration::from_secs(2));
    let more = memory().saturating_sub(before);
    assert!(more < 16 << 20, "{more} bytes more");
}

#[test]
fn a_program_that_reads_gets_every_answer() {
    // 6 bytes for each, and so more in all than may wait at once.
    let many = "q=$(printf '\\033[6n%.0s' $(seq 1000))";
    let script = format!(
        "stty raw -echo; {many}; printf 'ready\\r\\n'; for i in $(seq 20); do \
         printf %s \"$q\"; head -c 6000 | wc -c >/dev/null; done; printf complete; exec sleep 30"
    );
    let session = started(&script);
    let start = Instant::now();
    while !shows(&session, "complete") {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "answers are lost"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}
