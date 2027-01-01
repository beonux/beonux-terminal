// SPDX-License-Identifier: MIT OR Apache-2.0
//! The words of the command line.

use crate::completions::completions;
use std::ffi::OsString;
use std::path::PathBuf;

/// The name of the program for the desktop.
pub const APP: &str = "org.beonux.Terminal";

/// What `--help` prints.
pub const HELP: &str = "\
Usage: beonux-terminal [OPTIONS] [-e PROGRAM [WORDS...]]

  -e PROGRAM [WORDS...]    run this program in the place of the shell
  --hold                   keep the window after the program has ended, until a key is pressed
  --directory FOLDER       start in this folder
  --class NAME             the name of the window for the desktop
  --completions SHELL      print what bash, fish or zsh offers on Tab
  --prepare-graphics       get the graphics chip ready for the first window, and end
  -V, --version            say the version
  -h, --help               say this
";

/// What a window is asked to do.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// The program and its words. Empty for the shell.
    pub program: Vec<OsString>,
    /// The folder to start in.
    pub folder: Option<PathBuf>,
    /// The name of the window for the desktop, if it is another one.
    pub class: Option<String>,
    /// Whether the window stays after the program has ended, until a key is pressed.
    pub is_held: bool,
    /// Whether to get the graphics chip ready in the place of a window.
    pub is_preparing: bool,
    /// A text to print in the place of a window.
    pub says: Option<String>,
}

/// Reads the words after the name of the program. The error is a word that nobody knows, or an
/// option that needs another word.
pub fn read(words: impl IntoIterator<Item = OsString>) -> Result<Options, String> {
    let mut options = Options::default();
    let mut words = words.into_iter();
    while let Some(word) = words.next() {
        if word == "-e" || word == "--" {
            options.program = words.collect();
            let is_empty = options.program.is_empty();
            return if is_empty {
                Err("-e".to_owned())
            } else {
                Ok(options)
            };
        }
        read_word(&mut options, &word.to_string_lossy(), &mut words)?;
    }
    Ok(options)
}

/// Reads one option, which has its value after `=` or in the next word.
fn read_word(
    options: &mut Options,
    word: &str,
    words: &mut impl Iterator<Item = OsString>,
) -> Result<(), String> {
    let (name, value) = match word.split_once('=') {
        Some((name, value)) => (name, Some(value.into())),
        None => (word, None),
    };
    if let Some(text) = answer(name) {
        options.says = Some(text);
        return Ok(());
    }
    if take_switch(options, name) {
        return Ok(());
    }
    match name {
        "--directory" | "--working-directory" | "--class" | "--app-id" | "--completions" => {
            let value = value.or_else(|| words.next()).ok_or(name)?;
            take_value(options, name, value)?;
        }
        _ => return Err(word.to_owned()),
    }
    Ok(())
}

/// An option without a value. Says whether it is one.
fn take_switch(options: &mut Options, name: &str) -> bool {
    match name {
        "--hold" => options.is_held = true,
        "--prepare-graphics" => options.is_preparing = true,
        _ => return false,
    }
    true
}

/// The text that an option asks for in the place of a window.
fn answer(name: &str) -> Option<String> {
    match name {
        "--help" | "-h" => Some(HELP.to_owned()),
        "--version" | "-V" => Some(format!("beonux-terminal {}\n", env!("CARGO_PKG_VERSION"))),
        _ => None,
    }
}

fn take_value(options: &mut Options, name: &str, value: OsString) -> Result<(), String> {
    if name.ends_with("directory") {
        options.folder = Some(value.into());
        return Ok(());
    }
    let value = value.to_string_lossy().into_owned();
    if name == "--completions" {
        options.says = Some(completions(&value).ok_or(value)?);
    } else {
        options.class = Some(value);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(words: &[&str]) -> Result<Options, String> {
        read(words.iter().map(OsString::from))
    }

    #[test]
    fn the_short_and_the_long_option_say_the_same() {
        for (short, long) in [("-h", "--help"), ("-V", "--version")] {
            assert!(said(&[short]).unwrap().says.is_some());
            assert_eq!(said(&[short]), said(&[long]));
        }
    }

    #[test]
    fn graphics_are_prepared_only_when_asked() {
        assert!(said(&["--prepare-graphics"]).unwrap().is_preparing);
        assert!(!said(&["--hold"]).unwrap().is_preparing);
    }

    #[test]
    fn completions_are_printed_for_a_known_shell_only() {
        let fish = said(&["--completions", "fish"]).unwrap().says.unwrap();
        assert!(fish.starts_with("complete -c beonux-terminal"));
        assert_eq!(said(&["--completions=cmd"]), Err("cmd".to_owned()));
        assert_eq!(said(&["--completions"]), Err("--completions".to_owned()));
    }
}
