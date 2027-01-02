// SPDX-License-Identifier: MIT OR Apache-2.0
//! Names for what a person sees: of a program and of a folder. All who look at the screen see them,
//! so nothing of a command but its program is in them.

use std::path::Path;

use beonux_terminal::terminal::is_shown;

/// A text without the signs that control something or turn the text after them around. The name of
/// a folder may have them, and could read as another one.
#[must_use]
pub fn clean(text: &str) -> String {
    text.chars().filter(|&one| is_shown(one)).collect()
}

/// The name of a folder.
#[must_use]
pub fn of_folder(folder: &Path) -> String {
    if folder == gtk::glib::home_dir() {
        return "~".to_owned();
    }
    let name = folder.file_name().unwrap_or(folder.as_os_str());
    clean(&name.to_string_lossy())
}

/// What divides the words of a command. A shell takes every other blank as a part of a word.
const BLANKS: [char; 3] = [' ', '\t', '\n'];

/// Whether this can be in the path of a program without doubt.
fn is_in_path(one: char) -> bool {
    one.is_alphanumeric() || matches!(one, '/' | '.' | '_' | '+' | '-')
}

/// The name of the program that a command starts. The words after it may hold a password, and so
/// may settings before it, such as `TOKEN=abc make`. In doubt there is no name.
#[must_use]
pub fn of_program(command: &str) -> String {
    let mut rest = command.trim_start_matches(BLANKS);
    while let Some(after) = after_setting(rest) {
        rest = after.trim_start_matches(BLANKS);
    }
    let word = rest.split(BLANKS).next().unwrap_or_default();
    if word.starts_with('-') || !word.chars().all(is_in_path) {
        return String::new();
    }
    word.rsplit('/').next().unwrap_or_default().to_owned()
}

/// What starts a list, another command or a text in a text, or ends a command.
const DOUBTS: [char; 10] = ['\\', '`', '(', '{', '[', ';', '&', '|', '<', '>'];

/// What follows a setting at the start of this text, if one is there. Nothing follows one whose end
/// is not plain.
fn after_setting(text: &str) -> Option<&str> {
    let (name, value) = text.split_once('=')?;
    let is_name = |one: char| one.is_ascii_alphanumeric() || one == '_';
    let name = name.strip_suffix('+').unwrap_or(name);
    if name.is_empty() || !name.chars().all(is_name) {
        return None;
    }
    Some(after_value(value).unwrap_or_default())
}

/// What follows the first word, in which quotes keep blanks. Nothing if the word holds
/// anything by which a shell could see its end elsewhere.
fn after_value(text: &str) -> Option<&str> {
    let mut quote = None;
    let end = text.find(|one: char| {
        if matches!(one, '\'' | '"') {
            quote = after_quote(quote, one);
        }
        quote.is_none() && BLANKS.contains(&one)
    })?;
    let (value, after) = text.split_at(end);
    (!value.contains(DOUBTS)).then_some(after)
}

/// Which quote is open after this one. Within one kind the other is a usual character.
fn after_quote(open: Option<char>, one: char) -> Option<char> {
    match open {
        None => Some(one),
        Some(open) => (open != one).then_some(open),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn of_a_command_only_the_program_is_named() {
        assert_eq!(of_program("/usr/bin/claude --key secret"), "claude");
        assert_eq!(of_program("  make test"), "make");
        assert_eq!(of_program(""), "");
    }

    #[test]
    fn a_setting_before_the_program_stays_unseen() {
        for command in [
            "TOKEN=secret make test",
            "A=1 TOKEN=secret /usr/bin/make",
            "TOKEN=\"x secret\" make",
            "TOKEN='x \" secret' make",
            "TOKEN= make",
            "PATH+=:/secret make",
            "TOKEN=my\u{a0}secret make",
        ] {
            assert_eq!(of_program(command), "make", "{command}");
        }
    }

    #[test]
    fn in_doubt_there_is_no_name() {
        for command in [
            "TOKEN=secret",
            "TOKEN=secret;make",
            "TOKEN=\"x secret",
            "TOKEN=x\\ secret make",
            "TOKEN=\"x \\\" secret\" make",
            "TOKEN=(x secret) make",
            "TOKEN=$(show secret) make",
            "TOKEN=\"$(show secret)\" make",
            "TOKEN=`show secret` make",
            "list[1]=secret make",
            "\"my secret\" make",
            "my\u{a0}secret",
            "TOKEN=${X:-my secret} make",
            "TOKEN=\"${X:-\"a secret b\"}\" make",
            "TOKEN=x;echo secret",
            "TOKEN=x #secret",
            "<<<secret sudo make",
            "sudo<secret",
            "echo|secret",
            "user:secret@host",
            "-secret",
        ] {
            assert_eq!(of_program(command), "", "{command}");
        }
    }

    #[test]
    fn no_name_turns_the_text_around() {
        let folder = Path::new("/home/ada/\u{202e}txt.exe");
        assert_eq!(of_folder(folder), "txt.exe");
        assert_eq!(of_program("./\u{202e}txt.exe now"), "");
    }
}
