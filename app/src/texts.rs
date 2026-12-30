// SPDX-License-Identifier: MIT OR Apache-2.0
//! What a person reads, in English and French.

use std::cell::OnceCell;

use beonux_texts::Language;

/// The French texts, one in each line.
pub const FRENCH: &str = include_str!("french.txt");

thread_local! {
    static CHOSEN: OnceCell<Language> = const { OnceCell::new() };
}

/// A text of the program in the language of the person.
#[must_use]
pub fn say(text: &str) -> String {
    CHOSEN.with(|chosen| chosen.get_or_init(|| Language::chosen(FRENCH)).say(text))
}
