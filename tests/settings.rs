// SPDX-License-Identifier: MIT OR Apache-2.0
//! The file with settings.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use beonux_terminal::settings::{read, Look, Settings};

#[test]
fn an_empty_file_changes_nothing() {
    assert_eq!(read(""), (Settings::default(), vec![]));
    assert_eq!(read("\n# a note\n   \n").1, Vec::<usize>::new());
}

#[test]
fn each_setting_is_taken_over() {
    let text =
        "letters = 16.5 # larger\nfont=Fira Code\r\n lines = 500\ntheme = dark\nnotices = no\nkeep-text = yes";
    let expected = Settings {
        letters: 16.5,
        font: "Fira Code".to_owned(),
        lines: 500,
        look: Look::Dark,
        has_notices: false,
        keeps_text: true,
    };
    assert_eq!(read(text), (expected, vec![]));
}

#[test]
fn a_theme_is_light_dark_or_that_of_the_system() {
    let look = |name: &str| read(&format!("theme = {name}")).0.look;
    assert_eq!(look("light"), Look::Light);
    assert_eq!(look("system"), Look::System);
}

#[test]
fn a_wrong_line_is_named_and_the_others_count() {
    let wrong = [
        "letters = big",
        "letters = NaN",
        "letters = 7",
        "letters = 56",
        "font =",
        "font = a\u{7}b",
        "lines = -1",
        "lines = 100001",
        "theme = pink",
        "notices = maybe",
        "colour = red",
        "hello",
    ];
    let text = format!("lines = 7\n{}\ntheme = light", wrong.join("\n"));
    let (settings, faults) = read(&text);
    assert_eq!(faults, (2..=13).collect::<Vec<_>>());
    let expected = Settings {
        lines: 7,
        look: Look::Light,
        ..Settings::default()
    };
    assert_eq!(settings, expected);
}

#[test]
fn the_last_word_about_notices_counts() {
    assert!(!read("notices = yes\nnotices = no").0.has_notices);
    assert!(read("notices = no\nnotices = yes").0.has_notices);
}
