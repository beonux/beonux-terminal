// SPDX-License-Identifier: MIT OR Apache-2.0
//! What a new view starts.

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
