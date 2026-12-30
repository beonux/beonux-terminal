// SPDX-License-Identifier: MIT OR Apache-2.0
//! Keys as GTK names them, and as the terminal does.

use beonux_terminal::keys::{held, Key};
use gtk::gdk::{self, ModifierType};

/// The keys that are held.
#[must_use]
pub fn holding(state: ModifierType) -> u8 {
    [
        (ModifierType::SHIFT_MASK, held::SHIFT),
        (ModifierType::ALT_MASK, held::ALT),
        (ModifierType::CONTROL_MASK, held::CONTROL),
        (ModifierType::SUPER_MASK, held::SUPER),
    ]
    .into_iter()
    .filter(|(mask, _)| state.contains(*mask))
    .fold(0, |sum, (_, bit)| sum | bit)
}

/// A key that does something. Keys that write text are left to the input method.
#[must_use]
pub fn special(key: gdk::Key) -> Option<Key> {
    use gdk::Key as K;
    const KEYS: [(&[K], Key); 14] = [
        (&[K::Return, K::KP_Enter, K::ISO_Enter], Key::Enter),
        (&[K::Tab, K::ISO_Left_Tab, K::KP_Tab], Key::Tab),
        (&[K::BackSpace], Key::Backspace),
        (&[K::Escape], Key::Escape),
        (&[K::Up, K::KP_Up], Key::Up),
        (&[K::Down, K::KP_Down], Key::Down),
        (&[K::Right, K::KP_Right], Key::Right),
        (&[K::Left, K::KP_Left], Key::Left),
        (&[K::Home, K::KP_Home], Key::Home),
        (&[K::End, K::KP_End], Key::End),
        (&[K::Insert, K::KP_Insert], Key::Insert),
        (&[K::Delete, K::KP_Delete], Key::Delete),
        (&[K::Page_Up, K::KP_Page_Up], Key::PageUp),
        (&[K::Page_Down, K::KP_Page_Down], Key::PageDown),
    ];
    let known = KEYS.iter().find(|(names, _)| names.contains(&key));
    known.map(|&(_, key)| key).or_else(|| function(key))
}

fn function(key: gdk::Key) -> Option<Key> {
    use gdk::Key as K;
    let keys = [
        K::F1,
        K::F2,
        K::F3,
        K::F4,
        K::F5,
        K::F6,
        K::F7,
        K::F8,
        K::F9,
        K::F10,
        K::F11,
        K::F12,
    ];
    let at = keys.iter().position(|&one| one == key)?;
    Some(Key::Function(u8::try_from(at + 1).ok()?))
}

/// A key for the terminal, or nothing if the input method should have it first.
#[must_use]
pub fn key(key: gdk::Key, state: ModifierType) -> Option<Key> {
    let is_order = state.intersects(ModifierType::CONTROL_MASK | ModifierType::ALT_MASK);
    special(key).or_else(|| key.to_unicode().filter(|_| is_order).map(Key::Character))
}
