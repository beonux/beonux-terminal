// SPDX-License-Identifier: MIT OR Apache-2.0
//! Which program to start, and how it is made to mark its prompts.
//!
//! fish marks them itself since 4.0, and so does Nushell. zsh and bash read a
//! small file of ours first, which then reads the files of the person as always. Any other program starts as it is, without blocks.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The shell of the person, where `named` is what `SHELL` says.
#[must_use]
pub fn usual(named: Option<OsString>) -> PathBuf {
    named
        .map(PathBuf::from)
        .filter(|shell| shell.is_absolute())
        .unwrap_or_else(|| "/bin/sh".into())
}

/// The order that starts this shell. `files` is the folder with our files for the shells, and
/// `own` the folder in which zsh looks for those of the person, if `ZDOTDIR` names one.
#[must_use]
pub fn command(shell: &Path, files: &Path, own: Option<&OsStr>) -> Command {
    let mut command = Command::new(shell);
    match shell.file_name().and_then(OsStr::to_str) {
        Some("zsh") if files.join("zsh/.zshenv").is_file() => {
            match own {
                Some(folder) => command.env("BEONUX_ZDOTDIR", folder),
                None => command.env_remove("BEONUX_ZDOTDIR"),
            };
            command.env("ZDOTDIR", files.join("zsh"));
        }
        Some("bash" | "rbash") if files.join("bashrc").is_file() => {
            command.arg("--rcfile").arg(files.join("bashrc"));
        }
        _ => {}
    }
    command
}

/// Tells a program which terminal it is in.
///
/// The name is one that every computer knows, so programs also work over SSH, where nobody has
/// heard of ours.
pub fn introduce(command: &mut Command) {
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    command.env("TERM_PROGRAM", "beonux-terminal");
    command.env("TERM_PROGRAM_VERSION", env!("CARGO_PKG_VERSION"));
}
