// SPDX-License-Identifier: MIT OR Apache-2.0
//! Windows that come back: how they are written to a file and read again.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use beonux_terminal::places::{read, write, Divided, Place, Shell, Tab, Window};
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

fn windows() -> Vec<Window> {
    let odd = Path::new(OsStr::from_bytes(b"/tmp/50% of\n\xFF it"));
    let below = Place::Divided(Box::new(Divided {
        is_beside: false,
        part: 618,
        first: Place::Shell(Shell {
            folder: "/home/ada".into(),
            text: "\x1b[31mred\x1b[m and é\r\n".to_owned(),
        }),
        second: Place::shell(odd),
    }));
    let beside = Place::Divided(Box::new(Divided {
        is_beside: true,
        part: 500,
        first: Place::shell(Path::new("/")),
        second: below,
    }));
    let one = |place, used| Window {
        size: (987, 610),
        seen: 0,
        tabs: vec![Tab {
            place,
            used,
            name: String::new(),
        }],
    };
    let mut named = one(Place::shell(Path::new("/tmp")), 0);
    named.tabs[0].name = "50% of é".to_owned();
    vec![one(beside, 2), named]
}

#[test]
fn what_was_written_is_read_again() {
    let text = write(&windows());
    assert_eq!(read(&text), Some(windows()));
    assert_eq!(text.lines().count(), 1 + 2 + 5 + 2 + 1, "{text}");
    assert!(
        text.contains("\nshell /tmp/50%25%20of%0A%FF%20it\n"),
        "{text}"
    );
    assert!(text.contains("\ntab 0 50%25%20of%20%C3%A9\n"), "{text}");
    assert_eq!(read(&write(&[])), Some(vec![]));
}

#[test]
fn a_file_that_makes_no_sense_brings_nothing_back() {
    let good = "beonux-terminal 1\nwindow 987 610 0\ntab 0\nshell /\n";
    assert!(read(good).is_some());
    for (from, to) in [
        ("terminal 1", "terminal 2"),
        ("987", "0"),
        ("987", "wide"),
        ("610", "16385"),
        ("610 0", "610"),
        ("610 0", "610 -1"),
        ("window", "door"),
        ("window 987 610 0\n", ""),
        ("tab 0", "tab x"),
        ("tab 0", "tab 0 %FF"),
        ("tab 0", "tab 0 %G"),
        ("tab 0\nshell /\n", ""),
        ("shell /\n", ""),
        ("shell /", "shell"),
        ("shell /", "stone /"),
        ("shell /", "shell %2"),
        ("shell /", "shell %GG"),
        ("shell /", "shell %é"),
        ("shell /", "shell / %FF"),
        ("shell /", "shell / %F"),
        ("shell /", "shell /%"),
        ("shell /", "beside 500"),
        ("shell /", "beside 500\nshell /"),
        ("shell /", "beside 1001\nshell /\nshell /"),
        ("shell /", "shell /\nshell /"),
    ] {
        assert!(good.contains(from));
        assert_eq!(read(&good.replace(from, to)), None, "{from} -> {to}");
    }
    assert_eq!(read(""), None);
}

#[test]
fn no_file_can_ask_for_too_much() {
    let head = "beonux-terminal 1\nwindow 987 610 0\n";
    let tabs = |count| format!("{head}{}", "tab 0\nshell /\n".repeat(count));
    assert!(read(&tabs(256)).is_some());
    assert_eq!(read(&tabs(257)), None);
    let deep = |depth| {
        let inner = "below 500\nshell /\n".repeat(depth);
        format!("{head}tab 0\n{inner}shell /\n")
    };
    assert!(read(&deep(16)).is_some());
    assert_eq!(read(&deep(17)), None);
}
