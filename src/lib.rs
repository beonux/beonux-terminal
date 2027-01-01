// SPDX-License-Identifier: MIT OR Apache-2.0
//! The engine of the Beonux terminal. It has no window and uses no other crate.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod base64;
pub mod block;
pub mod colours;
pub mod history;
pub mod keys;
pub mod layout;
pub mod line;
mod looks;
pub mod mouse;
mod packing;
pub mod pictures;
mod placeholders;
pub mod places;
pub mod reader;
pub mod screen;
pub mod selection;
pub mod settings;
pub mod shapes;
mod sixel;
pub mod style;
pub mod terminal;
pub mod width;

/// The examples in README.md are tests too.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct Readme;
