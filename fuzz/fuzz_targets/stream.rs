// SPDX-License-Identifier: MIT OR Apache-2.0
//! What a program writes, whole and in two parts.
#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![no_main]

#[path = "../../tests/support/attempts.rs"]
mod attempts;

libfuzzer_sys::fuzz_target!(|bytes: &[u8]| attempts::stream(bytes));
