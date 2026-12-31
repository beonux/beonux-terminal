// SPDX-License-Identifier: MIT OR Apache-2.0
//! The limit for open files, which this whole process shares, so there is one test.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use beonux_terminal_session::files::{
    check_room, check_window, raise_limit, restore_limit, FOR_PROGRAM, VARIABLE,
};
use beonux_terminal_session::{Line, Size};
use rustix::process::{getrlimit, setrlimit, Resource, Rlimit};
use std::fs::File;
use std::io::Read;
use std::process::Command;

fn set(current: u64) {
    let maximum = getrlimit(Resource::Nofile).maximum;
    let limit = Rlimit {
        current: Some(current),
        maximum,
    };
    setrlimit(Resource::Nofile, limit).unwrap();
}

fn said(script: &str) -> String {
    let mut command = Command::new("sh");
    command.args(["-c", script]);
    let starter = env!("CARGO_BIN_EXE_beonux-terminal-start");
    let (mut line, mut child) = Line::start(starter.as_ref(), &command, Size::default()).unwrap();
    let mut text = String::new();
    line.read_to_string(&mut text).unwrap();
    child.wait().unwrap();
    text.trim().to_owned()
}

#[test]
fn windows_have_room_and_programs_keep_the_limit_they_know() {
    set(256);
    assert_eq!(said("ulimit -Sn"), "256");
    raise_limit();
    raise_limit();
    let raised = getrlimit(Resource::Nofile).current;
    assert!(raised.is_none_or(|limit| limit > 256), "{raised:?}");
    assert_eq!(said("ulimit -Sn"), "256");
    assert_eq!(said(&format!("echo \"<${VARIABLE}>\"")), "<>");
    // What makes no sense changes nothing.
    for (told, limit) in [("200", 200), ("many", 200), ("256", 256)] {
        restore_limit(told);
        assert_eq!(getrlimit(Resource::Nofile).current, Some(limit));
    }
    // Nearly no room left: an error, and not the end of the process.
    assert!(check_window(9).is_ok());
    assert!(check_window(10).is_err());
    let mut taken: Vec<File> = std::iter::from_fn(|| File::open("/dev/null").ok()).collect();
    taken.truncate(taken.len() - 20);
    assert!(check_window(0).is_err());
    let error = check_room(FOR_PROGRAM).unwrap_err();
    assert_eq!(error.raw_os_error(), Some(24), "{error}");
}
