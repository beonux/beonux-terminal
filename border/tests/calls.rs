// SPDX-License-Identifier: MIT OR Apache-2.0
//! Every call from C, also those with nothing in the place of a pointer.
#![warn(missing_docs)]
#![allow(clippy::undocumented_unsafe_blocks)]

use beonux_terminal_border::*;
use std::mem::{offset_of, size_of};
use std::ptr::{null, null_mut};

const DARK: Theme = Theme {
    text: [240; 3],
    ground: [10; 3],
    cursor: [200; 3],
    numbered: [[180; 3]; 16],
};
const LIGHT: Theme = Theme {
    text: [10; 3],
    ground: [240; 3],
    ..DARK
};

/// A session that ends with the test.
struct Own(*mut Session);

impl Drop for Own {
    fn drop(&mut self) {
        unsafe { beonux_terminal_free(self.0) };
    }
}

fn after(text: &str) -> Own {
    let own = Own(unsafe { beonux_terminal_new(5, 20, 100, &DARK) });
    write(&own, text);
    own
}

fn write(own: &Own, text: &str) {
    unsafe { beonux_terminal_write(own.0, text.as_ptr(), text.len()) };
}

/// Asks for the length, and then for all of it.
fn all<Item: Clone + Default>(ask: impl Fn(*mut Item, usize) -> usize) -> Vec<Item> {
    let length = ask(null_mut(), 0);
    let mut items = vec![Item::default(); length];
    assert_eq!(ask(items.as_mut_ptr(), length), length);
    items
}

fn text(ask: impl Fn(*mut u8, usize) -> usize) -> String {
    String::from_utf8(all(ask)).unwrap()
}

fn key(own: &Own, key: u32, held: u8) -> String {
    text(|to, room| unsafe { beonux_terminal_key(own.0, key, held, to, room) })
}

#[test]
fn the_layout_is_the_one_that_the_header_says() {
    assert_eq!(size_of::<Theme>(), 57);
    assert_eq!(size_of::<Lines>(), 24);
    assert_eq!(size_of::<Cursor>(), 16);
    assert_eq!(size_of::<Run>(), 24);
    assert_eq!(offset_of!(Cursor, shape), 12);
    assert_eq!(offset_of!(Run, link), 8);
    assert_eq!(offset_of!(Run, text), 12);
    assert_eq!(offset_of!(Run, has_ground), 21);
}

#[test]
fn a_line_is_handed_over_with_its_looks() {
    let own = after("\x1b[1mbread\x1b[m \x1b[4:3;58;2;9;8;7;44mis\x1b[m \x1b]8;;https://beonux.org\x07baked\x1b]8;;\x07");
    let line = text(|to, room| unsafe { beonux_terminal_text(own.0, 0, to, room) });
    assert_eq!(line, "bread is baked");
    let runs = all(|to, room| unsafe { beonux_terminal_runs(own.0, 0, to, room) });
    let parts: Vec<_> = runs.iter().map(|run| (run.bytes, run.columns)).collect();
    assert_eq!(parts, [(5, 5), (1, 1), (2, 2), (1, 1), (5, 5)]);
    assert_eq!((runs[0].attributes, runs[0].has_ground), (1, false));
    assert_eq!((runs[0].text, runs[0].ground), (DARK.text, DARK.ground));
    assert_eq!(runs[0].line, DARK.text);
    assert_eq!((runs[2].underline, runs[2].line), (3, [9, 8, 7]));
    assert_eq!((runs[2].ground, runs[2].has_ground), ([180; 3], true));
    let link = |to, room| unsafe { beonux_terminal_link(own.0, runs[4].link, to, room) };
    assert_eq!(text(link), "https://beonux.org");
}

#[test]
fn structured_blocks_cross_the_border() {
    let own = after(
        "\x1b]7;file://host/tmp/work\x07\x1b]133;A\x07$ \x1b]133;B\x07echo hi\x1b]133;C\x07hi\r\n\x1b]133;D;0\x07\x1b]133;A\x07",
    );
    assert_eq!(unsafe { beonux_terminal_block_count(own.0) }, 2);
    let first = unsafe { beonux_terminal_block_at(own.0, 0) };
    assert_eq!(
        (first.number, first.stage, first.has_exit, first.exit),
        (1, 2, true, 0)
    );
    let second = unsafe { beonux_terminal_block_at(own.0, 1) };
    assert_eq!(
        (second.number, second.stage, second.has_exit),
        (2, 0, false)
    );
    assert_eq!(
        unsafe { beonux_terminal_block_at(own.0, 99) },
        Block::default()
    );
    assert_eq!(unsafe { beonux_terminal_block_count(null_mut()) }, 0);
    let folder = |to, room| unsafe { beonux_terminal_block_folder(own.0, 0, to, room) };
    assert_eq!(text(folder), "/tmp/work");
    let command = |to, room| unsafe { beonux_terminal_block_command(own.0, 0, to, room) };
    assert_eq!(text(command), "echo hi");
    write(&own, "$ \x1b]133;B\x07ls\x1b]133;C\x07");
    let running = unsafe { beonux_terminal_block_at(own.0, 1) };
    assert_eq!(running.stage, 1);
}

#[test]
fn lines_and_cursor_say_where_they_are() {
    let own = after("1\r\n2\r\n3\r\n4\r\n5\r\n6");
    let lines = unsafe { beonux_terminal_lines(own.0) };
    assert_eq!((lines.first, lines.top, lines.end), (0, 1, 6));
    let cursor = || unsafe { beonux_terminal_cursor(own.0) };
    assert_eq!((cursor().line, cursor().column), (5, 1));
    assert!(cursor().is_shown);
    for (order, shape, blinks) in [("2", 0, false), ("3", 1, true), ("6", 2, false)] {
        write(&own, &format!("\x1b[{order} q"));
        assert_eq!((cursor().shape, cursor().blinks), (shape, blinks));
    }
    unsafe { beonux_terminal_resize(own.0, 3, 10) };
    assert_eq!(unsafe { beonux_terminal_lines(own.0) }.end, 6);
    assert_eq!(unsafe { beonux_terminal_lines(own.0) }.top, 3);
}

#[test]
fn answers_wait_until_there_is_room_for_all() {
    let own = after("\x1b[6n");
    let mut small = [0; 3];
    let ask = |to: *mut u8, room| unsafe { beonux_terminal_take_answers(own.0, to, room) };
    assert_eq!(ask(small.as_mut_ptr(), small.len()), 6);
    assert_eq!(small, [0; 3]);
    assert_eq!(text(ask), "\x1b[1;1R");
    assert_eq!(ask(null_mut(), 0), 0);
    write(&own, "\x1b[?2031h");
    unsafe { beonux_terminal_set_theme(own.0, &LIGHT) };
    assert_eq!(text(ask), "\x1b[?997;2n");
}

#[test]
fn events_are_told_once() {
    let own = after("\x07\x1b]2;soup\x07\x1b]133;A\x07\x1b]52;c;aGk=\x07");
    let events = || unsafe { beonux_terminal_take_events(own.0) };
    assert_eq!(events(), BELL | TITLE | BLOCK);
    assert_eq!(events(), 0);
    let title = |to, room| unsafe { beonux_terminal_title(own.0, to, room) };
    assert_eq!(text(title), "soup");
}

#[test]
fn keys_and_pasted_text_become_what_a_program_reads() {
    let own = after("");
    assert_eq!(key(&own, 'a'.into(), 0), "a");
    assert_eq!(key(&own, 'c'.into(), 4), "\x03");
    assert_eq!(key(&own, 0x11_0000, 0), "\r");
    assert_eq!(key(&own, 0x11_000D, 0), "\x1b[6~");
    assert_eq!(key(&own, 0x11_000E, 0), "\x1bOP");
    assert_eq!(key(&own, 0x11_0019, 0), "\x1b[24~");
    // Half of a pair in UTF-16, F13, and more keys than there are.
    for unknown in [0xD800, 0x11_001A, u32::MAX] {
        assert_eq!(key(&own, unknown, 0), "");
    }
    write(&own, "\x1b[?2004h");
    let words = b"one\xff";
    let paste =
        |to, room| unsafe { beonux_terminal_paste(own.0, words.as_ptr(), words.len(), to, room) };
    assert_eq!(text(paste), "\x1b[200~one\u{fffd}\x1b[201~");
}

#[test]
fn nothing_in_the_place_of_a_pointer_does_no_harm() {
    let (none, bytes) = (null_mut(), null_mut());
    unsafe {
        assert!(beonux_terminal_new(5, 20, 100, null()).is_null());
        beonux_terminal_free(none);
        beonux_terminal_write(none, null(), 5);
        beonux_terminal_resize(none, 1, 1);
        beonux_terminal_set_theme(none, null());
        assert_eq!(beonux_terminal_take_answers(none, bytes, 5), 0);
        assert_eq!(beonux_terminal_take_events(none), 0);
        assert_eq!(beonux_terminal_title(none, bytes, 5), 0);
        assert_eq!(beonux_terminal_lines(none), Lines::default());
        assert_eq!(beonux_terminal_cursor(none), Cursor::default());
        assert_eq!(beonux_terminal_text(none, 0, bytes, 5), NO_LINE);
        assert_eq!(beonux_terminal_runs(none, 0, null_mut(), 5), NO_LINE);
        assert_eq!(beonux_terminal_link(none, 1, bytes, 5), 0);
        assert_eq!(beonux_terminal_key(none, 65, 0, bytes, 5), 0);
        assert_eq!(beonux_terminal_paste(none, null(), 5, bytes, 5), 0);
    }
    let own = after("");
    assert_eq!(
        unsafe { beonux_terminal_runs(own.0, 99, null_mut(), 0) },
        NO_LINE
    );
    unsafe { beonux_terminal_write(own.0, null(), 5) };
    assert_eq!(unsafe { beonux_terminal_cursor(own.0) }.column, 0);
}
