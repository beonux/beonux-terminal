// SPDX-License-Identifier: MIT OR Apache-2.0
//! Calls as C makes them, in any order and with any room.
#![allow(unsafe_code, clippy::undocumented_unsafe_blocks)]
#![warn(missing_docs)]
#![no_main]

use beonux_terminal_border::*;

const THEME: Theme = Theme {
    text: [1; 3],
    ground: [250; 3],
    cursor: [3; 3],
    numbered: [[4; 3]; 16],
};

/// A call that hands bytes over: the session, a number, some text, and the room.
type Ask = fn(*mut Session, u8, &[u8], *mut u8, usize) -> usize;
const ASKS: [Ask; 6] = [
    |own, line, _, to, room| unsafe { beonux_terminal_text(own, line.into(), to, room) },
    |own, _, _, to, room| unsafe { beonux_terminal_take_answers(own, to, room) },
    |own, _, _, to, room| unsafe { beonux_terminal_title(own, to, room) },
    |own, link, _, to, room| unsafe { beonux_terminal_link(own, link.into(), to, room) },
    |own, key, _, to, room| unsafe {
        beonux_terminal_key(own, 0x10_FFF0 + u32::from(key), key / 16, to, room)
    },
    |own, _, text, to, room| unsafe {
        beonux_terminal_paste(own, text.as_ptr(), text.len(), to, room)
    },
];

/// Asks with exactly this room. A write beyond it is found by the address sanitizer.
fn ask<Item: Clone + Default>(room: usize, call: impl Fn(*mut Item, usize) -> usize) {
    let mut place = vec![Item::default(); room];
    call(place.as_mut_ptr(), room);
}

/// Obeys two bytes, which choose a call and its number, and the text after them.
fn obey(own: *mut Session, kind: u8, number: u8, text: &[u8]) {
    let room = usize::from(number);
    if let Some(call) = ASKS.get(usize::from(kind % 9)) {
        return ask(room, |to, room| call(own, number, text, to, room));
    }
    match kind % 9 {
        6 => ask(room, |to, room| unsafe {
            beonux_terminal_runs(own, number.into(), to, room)
        }),
        7 => unsafe { beonux_terminal_resize(own, (number % 16).into(), (number / 4).into()) },
        _ => unsafe { beonux_terminal_write(own, text.as_ptr(), text.len()) },
    }
}

libfuzzer_sys::fuzz_target!(|bytes: &[u8]| {
    let session = unsafe { beonux_terminal_new(5, 20, 50, &THEME) };
    let mut rest = bytes;
    while let [kind, number, more @ ..] = rest {
        let (text, later) = more.split_at(usize::from(*number).min(more.len()));
        obey(session, *kind, *number, text);
        rest = later;
    }
    let lines = unsafe { beonux_terminal_lines(session) };
    let cursor = unsafe { beonux_terminal_cursor(session) };
    assert!(lines.first <= lines.top && (lines.top..lines.end).contains(&cursor.line));
    unsafe { beonux_terminal_free(session) };
});
