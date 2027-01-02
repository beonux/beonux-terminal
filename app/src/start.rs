// SPDX-License-Identifier: GPL-3.0-or-later
//! What a new view starts.

use std::io::{Error, ErrorKind};
use std::path::PathBuf;
use std::process::Command;

/// A program, or a shell of the person.
#[derive(Debug)]
pub struct Start {
    /// What runs.
    pub command: Command,
    /// Shells come back after a restart. Nobody knows what another program would do a second time.
    pub is_shell: bool,
    /// What stood there before a restart, if it was kept.
    pub text: String,
}

impl Start {
    /// A shell.
    #[must_use]
    pub const fn shell(command: Command) -> Self {
        Self {
            command,
            is_shell: true,
            text: String::new(),
        }
    }

    /// The folder that it starts in.
    #[must_use]
    pub fn folder(&self) -> Option<PathBuf> {
        self.command.get_current_dir().map(Into::into)
    }

    /// Any other program.
    #[must_use]
    pub const fn program(command: Command) -> Self {
        Self {
            command,
            is_shell: false,
            text: String::new(),
        }
    }
}

/// The system has no more files for this program, or for any.
const NO_FILES: [i32; 2] = [24, 23];

/// Why a program could not start, in the words of a person. `texts` has them in other languages.
#[must_use]
pub fn reason(error: &Error) -> String {
    let is_full = error
        .raw_os_error()
        .is_some_and(|code| NO_FILES.contains(&code));
    match error.kind() {
        ErrorKind::NotFound => "It is not on this computer.".to_owned(),
        ErrorKind::PermissionDenied => "Its file may not run as a program.".to_owned(),
        _ if is_full => "Too many files are open. Close a tab or a window first.".to_owned(),
        _ => error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_start_has_a_reason_that_a_person_understands() {
        let said = |error: Error| reason(&error);
        assert_eq!(
            said(ErrorKind::NotFound.into()),
            "It is not on this computer."
        );
        assert_eq!(
            said(ErrorKind::PermissionDenied.into()),
            "Its file may not run as a program."
        );
        for code in NO_FILES {
            assert!(said(Error::from_raw_os_error(code)).starts_with("Too many files are open."));
        }
        assert_eq!(said(Error::other("the line broke")), "the line broke");
    }
}
