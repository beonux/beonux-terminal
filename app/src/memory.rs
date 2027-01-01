// SPDX-License-Identifier: MIT OR Apache-2.0
//! Settings for the part of the C library that hands out memory.
//!
//! The usual ones are for programs with many threads that ask for memory all the time. Each thread
//! of ours that reads what a program writes got a store of its own, with room that nobody used.
//! The library only hears other settings before a program begins, so `org.beonux.Terminal.desktop`
//! gives them: one store for all threads, none beside it for each of them, and what is free at its
//! end or larger than 32 KB goes back to the system. Without them all works as well, in a little more memory.

use std::env;
use std::process::Command;

/// Where the C library looks. Others than that of GNU do not know it, and nothing changes there.
const TUNABLES: &str = "GLIBC_TUNABLES";
/// Says that the settings are for us alone.
const OURS: &str = "BEONUX_MEMORY";

/// Programs that we start get memory as they would without us.
pub fn give_back(command: &mut Command) {
    if env::var_os(OURS).is_some() {
        command.env_remove(OURS).env_remove(TUNABLES);
    }
}
