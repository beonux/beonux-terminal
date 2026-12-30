// SPDX-License-Identifier: MIT OR Apache-2.0
//! What a program receives when the mouse moves, clicks or scrolls.

use crate::keys::held;
use crate::terminal::{Modes, Mouse};

/// A button. The wheel counts as two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Button {
    Left,
    Middle,
    Right,
    WheelUp,
    WheelDown,
}

/// What happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    /// A button went down, or the wheel turned.
    Press(Button),
    /// A button went up.
    Release(Button),
    /// The mouse moved, with this button held.
    Move(Option<Button>),
}

/// The bytes for something the mouse did at this row and column, or nothing if the program has
/// not asked for it.
#[must_use]
pub fn bytes(
    deed: Deed,
    (row, column): (usize, usize),
    holding: u8,
    modes: &Modes,
) -> Option<Vec<u8>> {
    let is_wanted = match deed {
        Deed::Move(None) => modes.mouse == Mouse::Everything,
        Deed::Move(Some(_)) => matches!(modes.mouse, Mouse::Drags | Mouse::Everything),
        _ => modes.mouse != Mouse::Nothing,
    };
    if !is_wanted {
        return None;
    }
    let keys = (holding & held::SHIFT) << 2 | (holding & (held::ALT | held::CONTROL)) << 2;
    let code = code(deed) | keys;
    let (row, column) = (row + 1, column + 1);
    if modes.has_exact_mouse {
        let end = if matches!(deed, Deed::Release(_)) {
            'm'
        } else {
            'M'
        };
        return Some(format!("\x1b[<{code};{column};{row}{end}").into_bytes());
    }
    // The older form does not say which button went up, and ends at place 223.
    let code = if matches!(deed, Deed::Release(_)) {
        3 | keys
    } else {
        code
    };
    let place = |number: usize| u8::try_from(number + 32).ok();
    Some(vec![
        0x1B,
        b'[',
        b'M',
        code + 32,
        place(column)?,
        place(row)?,
    ])
}

fn code(deed: Deed) -> u8 {
    let number = |button| match button {
        Button::Left => 0,
        Button::Middle => 1,
        Button::Right => 2,
        Button::WheelUp => 64,
        Button::WheelDown => 65,
    };
    match deed {
        Deed::Press(button) | Deed::Release(button) => number(button),
        Deed::Move(button) => 32 + button.map_or(3, number),
    }
}
