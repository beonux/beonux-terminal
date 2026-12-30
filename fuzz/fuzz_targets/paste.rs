// SPDX-License-Identifier: MIT OR Apache-2.0
//! Text from the clipboard.
#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![no_main]

#[path = "../../tests/support/attempts.rs"]
mod attempts;

libfuzzer_sys::fuzz_target!(|bytes: &[u8]| attempts::paste(bytes));
