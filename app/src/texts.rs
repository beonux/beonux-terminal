// SPDX-License-Identifier: GPL-3.0-or-later
//! What a person reads, in English and French.

use std::cell::OnceCell;

use beonux_texts::Language;

/// The French texts, one in each line.
pub const FRENCH: &str = include_str!("french.txt");

thread_local! {
    static CHOSEN: OnceCell<Language> = const { OnceCell::new() };
}

fn with<T>(read: impl FnOnce(&Language) -> T) -> T {
    CHOSEN.with(|chosen| read(chosen.get_or_init(|| Language::chosen(FRENCH))))
}

/// A text of the program in the language of the person.
#[must_use]
pub fn say(text: &str) -> String {
    with(|language| language.say(text))
}

/// Whether the person reads French.
#[must_use]
pub fn is_french() -> bool {
    with(Language::is_other)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_has_a_comma_in_french() {
        let french = Language::new("fr_FR.UTF-8", FRENCH);
        assert_eq!(french.say("14.0 s"), "14,0\u{a0}s");
        assert_eq!(french.say("0.06 s"), "0,06\u{a0}s");
        let ended = format!("Done after {}", french.say("14.0 s"));
        assert_eq!(french.say(&ended), "Terminé après 14,0\u{a0}s");
        assert_eq!(Language::new("en", FRENCH).say("14.0 s"), "14.0 s");
    }
}
