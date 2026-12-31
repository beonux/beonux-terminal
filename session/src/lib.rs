// SPDX-License-Identifier: MIT OR Apache-2.0
//! Starts a program in a terminal of its own (a pseudoterminal), on Linux and macOS.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod clock;
pub mod files;
mod line;
pub mod shell;

pub use line::{Line, Size};
