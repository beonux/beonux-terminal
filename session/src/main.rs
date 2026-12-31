// SPDX-License-Identifier: MIT OR Apache-2.0
//! Takes the terminal line that it finds as its input, and becomes the program that its words
//! name.
//!
//! A program has to lead a session of its own before a terminal can be its own, so that Control
//! and C reaches what runs there. Only the process itself can ask for that, so this one does it and
//! then makes room.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::io::{stdin, Error};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};

use beonux_terminal_session::files::{restore_limit, VARIABLE};

fn main() -> ExitCode {
    let mut words = std::env::args_os().skip(1);
    let Some(program) = words.next() else {
        eprintln!("beonux-terminal-start: which program?");
        return ExitCode::from(2);
    };
    let mut command = Command::new(&program);
    if ignores_a_signal() && can_put_signals_back() {
        command = with_usual_signals();
        command.arg(&program);
    }
    restore_limit(&std::env::var(VARIABLE).unwrap_or_default());
    command.env_remove(VARIABLE);
    let error = become_program(command.args(words));
    eprintln!(
        "beonux-terminal-start: {}: {error}",
        Path::new(&program).display()
    );
    ExitCode::from(127)
}

/// Returns only if it fails.
fn become_program(command: &mut Command) -> Error {
    let taken = rustix::process::setsid().and_then(|_| rustix::process::ioctl_tiocsctty(stdin()));
    match taken {
        Ok(()) => command.exec(),
        Err(error) => error.into(),
    }
}

/// Whether this process was started so that it ignores a signal. A script does that to what it
/// starts with `&`, every program would inherit it, and Control and C would stop none of them.
fn ignores_a_signal() -> bool {
    // Rust itself ignores this one, and puts it back for the programs that it starts.
    const BROKEN_PIPE: u64 = 1 << 12;
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let ignored = status
        .lines()
        .find_map(|line| line.strip_prefix("SigIgn:"))
        .and_then(|signals| u64::from_str_radix(signals.trim(), 16).ok());
    ignored.is_some_and(|signals| signals & !BROKEN_PIPE != 0)
}

/// Not every system has an `env` that knows how.
fn can_put_signals_back() -> bool {
    let tried = with_usual_signals()
        .arg("true")
        .stderr(Stdio::null())
        .status();
    tried.is_ok_and(|status| status.success())
}

/// Starts the program that its words name, with every signal as it usually is.
fn with_usual_signals() -> Command {
    let mut command = Command::new("env");
    command.arg("--default-signal");
    command
}
