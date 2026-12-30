// SPDX-License-Identifier: MIT OR Apache-2.0
//! A computer that has no room for another open file.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use beonux_terminal_session::{Line, Size};
use rustix::process::{getrlimit, setrlimit, Resource, Rlimit};
use std::path::Path;
use std::process::Command;

/// Alone in this file, because the limit holds for the whole program.
#[test]
fn a_line_without_room_for_its_files_is_an_error() {
    let starter = Path::new(env!("CARGO_BIN_EXE_beonux-terminal-start"));
    let command = Command::new("/bin/true");
    let before = getrlimit(Resource::Nofile);
    let used = std::fs::read_dir("/proc/self/fd").unwrap().count() as u64;
    // One more file is possible each time, so that each step fails once. It begins below the files
    // that are open, as some of them may have high numbers.
    let start = |most: u64| {
        let limit = Rlimit {
            current: Some(most),
            ..before
        };
        setrlimit(Resource::Nofile, limit).unwrap();
        Line::start(starter, &command, Size::default()).map(|(_, mut child)| child.wait())
    };
    let results: Vec<bool> = (3..used + 16).map(|most| start(most).is_ok()).collect();
    setrlimit(Resource::Nofile, before).unwrap();
    assert!(!results[0] && results.ends_with(&[true]), "{results:?}");
    assert!(results.is_sorted(), "{results:?}");
}
