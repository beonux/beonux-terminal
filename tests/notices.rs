// SPDX-License-Identifier: MIT OR Apache-2.0
//! What a program tells a person who looks elsewhere.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod support;

use beonux_terminal::terminal::{Event, Note, Progress, Status};
use support::{after, answer};

/// The titles and texts of the notices that this leads to.
fn notes(text: &str) -> Vec<(String, String)> {
    let events = after(5, 20, text).take_events().into_iter();
    let notes = events.filter_map(|event| match event {
        Event::Note(Note { title, text }) => Some((title, text)),
        _ => None,
    });
    notes.collect()
}

fn note(title: &str, text: &str) -> Vec<(String, String)> {
    vec![(title.to_owned(), text.to_owned())]
}

#[test]
fn each_kind_of_notice_is_understood() {
    for (written, title, text) in [
        ("\x1b]9;The build is done\x07", "", "The build is done"),
        ("\x1b]9;Done; all 12 passed\x07", "", "Done; all 12 passed"),
        (
            "\x1b]777;notify;Claude;It waits; for you\x07",
            "Claude",
            "It waits; for you",
        ),
        ("\x1b]777;notify;Claude\x1b\\", "Claude", ""),
        ("\x1b]99;;Hello\x1b\\", "Hello", ""),
        ("\x1b]99;e=1;SGVsbG8=\x1b\\", "Hello", ""),
        (
            "\x1b]99;i=1:d=0;Hel\x1b\\\x1b]99;i=1:d=0;lo\x1b\\\x1b]99;i=1:p=body;World\x1b\\",
            "Hello",
            "World",
        ),
    ] {
        assert_eq!(notes(written), note(title, text), "{written:?}");
    }
}

#[test]
fn a_notice_has_a_limit_and_no_signs_that_control() {
    let long = "é".repeat(5000);
    let told = notes(&format!("\x1b]777;notify;{long};{long}\x07"));
    assert_eq!(told, note(&"é".repeat(128), &"é".repeat(1024)));
    assert_eq!(
        notes("\x1b]9;one\ntwo\u{85}\u{9b}three\x07"),
        note("", "onetwothree")
    );
    // Nothing turns the text around, so no name reads as another one.
    assert_eq!(notes("\x1b]9;a\u{202e}b\u{2067}c\x07"), note("", "abc"));
    // In base64 the end of a line comes through, and becomes a blank.
    assert_eq!(notes("\x1b]99;e=1;b25lCnR3bw==\x1b\\"), note("one two", ""));
    let pieces = "\x1b]99;i=1:d=0:p=body;12345678\x1b\\".repeat(500);
    let told = notes(&format!("{pieces}\x1b]99;i=1;\x1b\\"));
    assert_eq!(told[0].1.len(), 1024);
}

#[test]
fn what_is_no_notice_tells_nothing() {
    for written in [
        "\x1b]9;\x07",
        "\x1b]9;9;/home\x07",
        "\x1b]777;precmd\x07",
        "\x1b]99;i=1:d=0;half\x1b\\",
        "\x1b]99;p=icon;data\x1b\\",
        "\x1b]99;e=1;no base64!\x1b\\",
        // The first one never ended, so nothing of it is in the second one.
        "\x1b]99;i=1:d=0;half\x1b\\\x1b]99;i=2;\x1b\\",
    ] {
        assert_eq!(notes(written), [], "{written:?}");
    }
}

#[test]
fn a_program_may_ask_which_parts_of_a_notice_are_known() {
    assert_eq!(
        answer("\x1b]99;i=a1:p=?;\x1b\\"),
        "\x1b]99;i=a1:p=?;p=title,body\x1b\\"
    );
    // The name comes back to the program, so it cannot hold anything else.
    assert_eq!(answer("\x1b]99;i=rm -rf:p=?;\x1b\\"), "");
}

#[test]
fn progress_is_what_the_program_said_last() {
    for (order, progress) in [
        ("1;25", Some(Progress::Working(25))),
        ("1;250", Some(Progress::Working(100))),
        ("1;999", Some(Progress::Working(100))),
        ("1", Some(Progress::Working(0))),
        ("2;50", Some(Progress::Failed(50))),
        ("3;", Some(Progress::Unknown)),
        ("3", Some(Progress::Unknown)),
        ("4;75;", Some(Progress::Waiting(75))),
        ("0", None),
        ("8;1", None),
    ] {
        let mut terminal = after(5, 20, &format!("\x1b]9;4;{order}\x07"));
        assert_eq!(terminal.progress(), progress, "{order}");
        let events = progress.map(|_| Event::Progress);
        assert_eq!(terminal.take_events(), Vec::from_iter(events), "{order}");
    }
}

#[test]
fn progress_goes_away_with_its_program() {
    for end in ["\x1b]9;4;0\x07", "\x1b]133;A\x07", "\x1bc"] {
        let terminal = after(5, 20, &format!("\x1b]9;4;1;50\x07{end}"));
        assert_eq!(terminal.progress(), None, "{end:?}");
    }
}

#[test]
fn a_state_is_what_the_program_said_last() {
    for (order, status) in [
        ("state=working", Some(Status::Working)),
        ("state=working:app=claude", Some(Status::Working)),
        ("app=codex:state=blocked", Some(Status::Blocked)),
        ("state=blocked:kind=permission:app=x", Some(Status::Blocked)),
        ("state=done", Some(Status::Done)),
        ("state=idle", Some(Status::Idle)),
        ("state=error", Some(Status::Failed)),
        ("state=clear", None),
        ("state=asleep", None),
        ("state", None),
        ("", None),
    ] {
        let mut terminal = after(5, 20, &format!("\x1b]7501;{order}\x1b\\"));
        assert_eq!(terminal.status(), status, "{order}");
        let events = status.map(|_| Event::Status);
        assert_eq!(terminal.take_events(), Vec::from_iter(events), "{order}");
    }
}

#[test]
fn a_state_nobody_knows_changes_nothing() {
    let terminal = after(5, 20, "\x1b]7501;state=done\x07\x1b]7501;state=asleep\x07");
    assert_eq!(terminal.status(), Some(Status::Done));
}

#[test]
fn a_state_goes_away_with_its_program() {
    for end in ["\x1b]7501;state=clear\x07", "\x1b]133;A\x07", "\x1bc"] {
        let terminal = after(5, 20, &format!("\x1b]7501;state=working\x07{end}"));
        assert_eq!(terminal.status(), None, "{end:?}");
    }
}

#[test]
fn the_end_of_a_command_is_told_once() {
    let run = "\x1b]133;A\x07$ \x1b]133;B\x07make\x1b]133;C\x07";
    let mut terminal = after(5, 20, &format!("{run}\x1b]133;D;0\x07\x1b]133;D;0\x07"));
    let events = terminal.take_events();
    let ends = events
        .iter()
        .filter(|event| matches!(event, Event::Ended(1)));
    assert_eq!(ends.count(), 1);
}
