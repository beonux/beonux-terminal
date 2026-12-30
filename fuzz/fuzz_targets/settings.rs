// SPDX-License-Identifier: MIT OR Apache-2.0
//! The file with settings.
#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![no_main]

#[path = "../../tests/support/attempts.rs"]
mod attempts;

libfuzzer_sys::fuzz_target!(|bytes: &[u8]| attempts::settings(bytes));
