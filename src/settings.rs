// SPDX-License-Identifier: MIT OR Apache-2.0
//! The file with settings: one `name = value` in each line, and notes after `#`.
//!
//! A line that makes no sense changes nothing else, so a mistake never costs a person their
//! terminal.

/// The least and the largest size of letters.
pub const LETTERS: (f64, f64) = (8.0, 55.0);
/// The most lines above the screen that one tab keeps.
pub const MOST_LINES: usize = 100_000;

/// The colours that a person wants.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Look {
    /// As the desktop.
    #[default]
    System,
    Light,
    Dark,
}

/// What a person can choose.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// The size of letters in pixels.
    pub letters: f64,
    /// The name of a font in which all letters are equally wide.
    pub font: String,
    /// How many lines above the screen a new tab keeps.
    pub lines: usize,
    /// Light or dark.
    pub look: Look,
    /// Whether programs may show notices on the desktop.
    pub has_notices: bool,
    /// Whether the text of the shells is written to the disk, to come back after a restart.
    pub keeps_text: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            letters: 13.0,
            font: "Beonux Sans Mono".to_owned(),
            lines: 10_000,
            look: Look::System,
            has_notices: true,
            keeps_text: false,
        }
    }
}

impl Settings {
    /// Takes one value over. Nothing if it makes no sense.
    fn take(&mut self, name: &str, value: &str) -> Option<()> {
        match name {
            "letters" => put(&mut self.letters, letters(value)),
            "font" => put(&mut self.font, font(value)),
            "lines" => put(&mut self.lines, lines(value)),
            "theme" => put(&mut self.look, look(value)),
            "notices" => put(&mut self.has_notices, is_yes(value)),
            "keep-text" => put(&mut self.keeps_text, is_yes(value)),
            _ => None,
        }
    }
}

fn put<T>(place: &mut T, value: Option<T>) -> Option<()> {
    *place = value?;
    Some(())
}

fn letters(value: &str) -> Option<f64> {
    let size = value.parse().ok()?;
    (LETTERS.0..=LETTERS.1).contains(&size).then_some(size)
}

fn lines(value: &str) -> Option<usize> {
    let lines = value.parse().ok()?;
    (lines <= MOST_LINES).then_some(lines)
}

fn font(value: &str) -> Option<String> {
    let is_name = !value.is_empty() && !value.chars().any(char::is_control);
    is_name.then(|| value.to_owned())
}

fn is_yes(value: &str) -> Option<bool> {
    match value {
        "yes" => Some(true),
        "no" => Some(false),
        _ => None,
    }
}

fn look(value: &str) -> Option<Look> {
    match value {
        "system" => Some(Look::System),
        "light" => Some(Look::Light),
        "dark" => Some(Look::Dark),
        _ => None,
    }
}

/// Reads the text of the file. Lines that make no sense are named by their number, from 1, and
/// what they would have changed stays as usual.
#[must_use]
pub fn read(text: &str) -> (Settings, Vec<usize>) {
    let mut settings = Settings::default();
    let mut faults = Vec::new();
    for (at, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or_default().trim();
        let (name, value) = line.split_once('=').unwrap_or((line, ""));
        if !line.is_empty() && settings.take(name.trim(), value.trim()).is_none() {
            faults.push(at + 1);
        }
    }
    (settings, faults)
}
