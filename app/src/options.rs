// SPDX-License-Identifier: MIT OR Apache-2.0
//! The words of the command line.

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
  --version                say the version
  --help                   say this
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
    match name {
        "--version" => {
            options.says = Some(format!("beonux-terminal {}\n", env!("CARGO_PKG_VERSION")));
        }
        "--hold" => options.is_held = true,
        "--help" | "-h" => options.says = Some(HELP.to_owned()),
        "--directory" | "--working-directory" | "--class" | "--app-id" => {
            let value = value.or_else(|| words.next()).ok_or(name)?;
            take_value(options, name, value);
        }
        _ => return Err(word.to_owned()),
    }
    Ok(())
}

fn take_value(options: &mut Options, name: &str, value: OsString) {
    if name.ends_with("directory") {
        options.folder = Some(value.into());
    } else {
        options.class = Some(value.to_string_lossy().into_owned());
    }
}
