// SPDX-License-Identifier: MIT OR Apache-2.0
//! What a program receives when a key is pressed.

use crate::terminal::Modes;

/// Keys that are held together with another one.
pub mod held {
    /// Shift.
    pub const SHIFT: u8 = 1;
    /// Alt, or Option on a Mac.
    pub const ALT: u8 = 2;
    /// Control.
    pub const CONTROL: u8 = 4;
    /// Super, or Command on a Mac.
    pub const SUPER: u8 = 8;
}

/// A key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Key {
    /// A key with text, as it is with Shift but without the others.
    Character(char),
    Enter,
    Tab,
    Backspace,
    Escape,
    Up,
    Down,
    Right,
    Left,
    Home,
    End,
    Insert,
    Delete,
    PageUp,
    PageDown,
    /// F1 to F12.
    Function(u8),
}

/// How a key without text is written.
enum Form {
    /// `CSI letter`, or `ESC O letter` while a program asks for it.
    Letter(char),
    /// `CSI number ~`.
    Number(u8),
}

/// The bytes for a key, with the keys that are held (see [`held`]).
#[must_use]
pub fn bytes(key: Key, holding: u8, modes: &Modes, is_alternate: bool) -> Vec<u8> {
    let is_exact = modes.keyboard(is_alternate) & 1 != 0;
    match key {
        Key::Character(character) => written(character, holding, is_exact, modes),
        Key::Enter => editing(b'\r', holding, is_exact, modes),
        Key::Tab => editing(b'\t', holding, is_exact, modes),
        Key::Backspace => editing(0x7F, holding, is_exact, modes),
        Key::Escape if is_exact => exact(27, holding),
        Key::Escape => with_alt(vec![0x1B], holding),
        _ => without_text(key, holding, modes.has_application_arrows, is_exact),
    }
}

fn written(character: char, holding: u8, is_exact: bool, modes: &Modes) -> Vec<u8> {
    if holding & !held::SHIFT == 0 {
        character.to_string().into_bytes()
    } else if is_exact {
        exact(character.to_ascii_lowercase() as u32, holding)
    } else if modes.other_keys == 2 {
        older_exact(character as u32, holding)
    } else {
        with_alt(controlled(character, holding), holding)
    }
}

/// `CSI code ; keys u`, of the Kitty keyboard protocol.
fn exact(code: u32, holding: u8) -> Vec<u8> {
    if holding == 0 {
        format!("\x1b[{code}u").into_bytes()
    } else {
        format!("\x1b[{code};{}u", holding + 1).into_bytes()
    }
}

/// `CSI 27 ; keys ; code ~`, of xterm.
fn older_exact(code: u32, holding: u8) -> Vec<u8> {
    format!("\x1b[27;{};{code}~", holding + 1).into_bytes()
}

fn with_alt(mut bytes: Vec<u8>, holding: u8) -> Vec<u8> {
    if holding & held::ALT != 0 {
        bytes.insert(0, 0x1B);
    }
    bytes
}

/// A character with Control, as typewriters sent it: the low five bits of its letter.
fn controlled(character: char, holding: u8) -> Vec<u8> {
    if holding & held::CONTROL == 0 {
        return character.to_string().into_bytes();
    }
    let byte = match character {
        'a'..='z' | 'A'..='Z' | '@' | '[' | '\\' | ']' | '^' | '_' => character as u8 & 0x1F,
        ' ' | '2' => 0,
        '3'..='7' => character as u8 - b'3' + 0x1B,
        '/' | '-' => 0x1F,
        '8' | '?' => 0x7F,
        _ => return character.to_string().into_bytes(),
    };
    vec![byte]
}

/// Enter, Tab and Backspace. Without other keys they stay as they are in every protocol, so that a
/// person can still type `reset` after a program that crashed.
fn editing(byte: u8, holding: u8, is_exact: bool, modes: &Modes) -> Vec<u8> {
    match (byte, holding) {
        (_, 0) => vec![byte],
        _ if is_exact => exact(byte.into(), holding),
        (b'\t', held::SHIFT) => b"\x1b[Z".to_vec(),
        _ if modes.other_keys > 0 => older_exact(byte.into(), holding),
        (0x7F, _) if holding & held::CONTROL != 0 => with_alt(vec![0x08], holding),
        _ => with_alt(vec![byte], holding),
    }
}

fn without_text(key: Key, holding: u8, is_application: bool, is_exact: bool) -> Vec<u8> {
    let is_short = match key {
        Key::Function(_) => !is_exact,
        _ => is_application,
    };
    let text = match (form(key, is_exact), holding) {
        (None, _) => String::new(),
        (Some(Form::Letter(letter)), 0) if is_short => format!("\x1bO{letter}"),
        (Some(Form::Letter(letter)), 0) => format!("\x1b[{letter}"),
        (Some(Form::Letter(letter)), _) => format!("\x1b[1;{}{letter}", holding + 1),
        (Some(Form::Number(number)), 0) => format!("\x1b[{number}~"),
        (Some(Form::Number(number)), _) => format!("\x1b[{number};{}~", holding + 1),
    };
    text.into_bytes()
}

fn form(key: Key, is_exact: bool) -> Option<Form> {
    const LETTERS: [(Key, char); 6] = [
        (Key::Up, 'A'),
        (Key::Down, 'B'),
        (Key::Right, 'C'),
        (Key::Left, 'D'),
        (Key::Home, 'H'),
        (Key::End, 'F'),
    ];
    const NUMBERS: [(Key, u8); 4] = [
        (Key::Insert, 2),
        (Key::Delete, 3),
        (Key::PageUp, 5),
        (Key::PageDown, 6),
    ];
    if let Key::Function(number) = key {
        return function(number, is_exact);
    }
    let letter = LETTERS
        .iter()
        .find(|(own, _)| *own == key)
        .map(|&(_, letter)| Form::Letter(letter));
    let number = || {
        NUMBERS
            .iter()
            .find(|(own, _)| *own == key)
            .map(|&(_, number)| Form::Number(number))
    };
    letter.or_else(number)
}

fn function(number: u8, is_exact: bool) -> Option<Form> {
    const NUMBERS: [u8; 8] = [15, 17, 18, 19, 20, 21, 23, 24];
    match number {
        // As a letter it would look like the answer to a question for the cursor.
        3 if is_exact => Some(Form::Number(13)),
        1..=4 => Some(Form::Letter(char::from(b'P' + number - 1))),
        5..=12 => Some(Form::Number(NUMBERS[usize::from(number) - 5])),
        _ => None,
    }
}

/// Text from the clipboard, as a program receives it.
///
/// Controls are taken out, so that a text from a website cannot press Enter behind the back of the
/// person, or end the frame that tells a program that the text was pasted.
#[must_use]
pub fn pasted(text: &str, modes: &Modes) -> Vec<u8> {
    let text = text.replace("\r\n", "\n").replace('\n', "\r");
    let clean: String = text
        .chars()
        .filter(|one| !one.is_control() || matches!(one, '\r' | '\t'))
        .collect();
    if modes.frames_paste {
        format!("\x1b[200~{clean}\x1b[201~").into_bytes()
    } else {
        clean.into_bytes()
    }
}
