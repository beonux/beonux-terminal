// SPDX-License-Identifier: MIT OR Apache-2.0
//! A script that starts the terminal with `&` lets it ignore Control and C, and what runs in the
//! terminal would do the same.
#![cfg(target_os = "linux")]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use beonux_terminal_session::{Line, Size};
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::PathBuf;
use std::process::{Command, ExitStatus};
use std::time::{Duration, Instant};

/// The starter as such a script starts it.
fn starter_of_a_script(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("beonux-{name}-{}", std::process::id()));
    let starter = env!("CARGO_BIN_EXE_beonux-terminal-start");
    let text = format!("#!/bin/sh\ntrap '' INT QUIT\nexec '{starter}' \"$@\"\n");
    std::fs::write(&path, text).unwrap();
    std::fs::set_permissions(&path, PermissionsExt::from_mode(0o700)).unwrap();
    path
}

/// How a program ends after Control and C.
fn end_after_control_and_c(name: &str, command: &Command) -> ExitStatus {
    let starter = starter_of_a_script(name);
    let (mut line, mut child) = Line::start(&starter, command, Size::default()).unwrap();
    let mut heard = Vec::new();
    while !heard.ends_with(b"ready\r\n") {
        let mut byte = [0];
        line.read_exact(&mut byte).unwrap();
        heard.extend(byte);
    }
    line.write_all(b"\x03").unwrap();
    let end = Instant::now() + Duration::from_secs(20);
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        assert!(Instant::now() < end, "Control and C did nothing");
        std::thread::sleep(Duration::from_millis(5));
    };
    std::fs::remove_file(starter).unwrap();
    status
}

/// It ends by itself with 0 when Control and C does nothing.
fn short_program() -> Command {
    let mut command = Command::new("/bin/sh");
    command.args(["-c", "echo ready; exec /bin/sleep 3"]);
    command
}

#[test]
fn control_and_c_works_in_a_terminal_that_a_script_started() {
    let status = end_after_control_and_c("script", &short_program());
    assert_eq!(status.signal(), Some(2), "{status}");
}

#[test]
fn a_program_runs_also_where_nothing_puts_the_signals_back() {
    let status = end_after_control_and_c("without-env", short_program().env("PATH", "/nowhere"));
    assert!(status.success(), "{status}");
}

#[test]
fn the_starter_says_what_is_wrong_also_to_a_script() {
    for (name, path) in [("told", "/usr/bin:/bin"), ("told-without-env", "/nowhere")] {
        let starter = starter_of_a_script(name);
        let mut command = Command::new(&starter);
        // There is no terminal line, so the program cannot start.
        let told = command.arg("/bin/true").env("PATH", path).output().unwrap();
        std::fs::remove_file(starter).unwrap();
        assert_eq!(told.status.code(), Some(127));
        assert!(String::from_utf8_lossy(&told.stderr).contains("/bin/true: "));
    }
}

#[test]
fn a_damaged_program_is_told_also_where_nothing_puts_the_signals_back() {
    let damaged = std::env::temp_dir().join(format!("beonux-no-program-{}", std::process::id()));
    std::fs::write(&damaged, "").unwrap();
    let starter = starter_of_a_script("damaged");
    let mut command = Command::new(&damaged);
    command.env("PATH", "/nowhere");
    let (mut line, mut child) = Line::start(&starter, &command, Size::default()).unwrap();
    let mut told = String::new();
    line.read_to_string(&mut told).unwrap();
    assert!(told.starts_with("beonux-terminal-start: "), "{told}");
    assert_eq!(child.wait().unwrap().code(), Some(127));
    std::fs::remove_file(damaged).unwrap();
    std::fs::remove_file(starter).unwrap();
}
