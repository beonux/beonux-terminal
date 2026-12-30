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
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let mut words = std::env::args_os().skip(1);
    let Some(program) = words.next() else {
        eprintln!("beonux-terminal-start: which program?");
        return ExitCode::from(2);
    };
    let error = become_program(Command::new(&program).args(words));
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
