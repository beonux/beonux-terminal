// SPDX-License-Identifier: MIT OR Apache-2.0
//! Lines that are packed, looked at, and packed again.
#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![no_main]

#[path = "../../tests/support/attempts.rs"]
mod attempts;

libfuzzer_sys::fuzz_target!(|bytes: &[u8]| attempts::history(bytes));
