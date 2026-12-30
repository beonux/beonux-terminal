// SPDX-License-Identifier: MIT OR Apache-2.0
//! Keys, the mouse, pasted text, marked text and the text of a block.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod support;

use beonux_terminal::keys::{bytes, held, pasted, Key};
use beonux_terminal::mouse::{self, Button, Deed};
use beonux_terminal::selection::{find, Selection, Unit};
use support::after;

const ALT: u8 = held::ALT;
const CONTROL: u8 = held::CONTROL;
const SHIFT: u8 = held::SHIFT;

/// What a program receives for a key, after it has written `order`.
fn typed(order: &str, key: Key, holding: u8) -> String {
    let terminal = after(5, 20, order);
    let bytes = bytes(key, holding, terminal.modes(), terminal.is_alternate());
    String::from_utf8(bytes).unwrap()
}

#[test]
fn keys_are_written_as_programs_know_them() {
    use Key::*;
    for (key, holding, expected) in [
        (Character('é'), 0, "é"),
        (Character('A'), SHIFT, "A"),
        (Character('c'), CONTROL, "\x03"),
        (Character('C'), CONTROL | SHIFT, "\x03"),
        (Character(' '), CONTROL, "\0"),
        (Character('4'), CONTROL, "\x1c"),
        (Character('/'), CONTROL, "\x1f"),
        (Character('?'), CONTROL, "\x7f"),
        (Character('é'), CONTROL, "é"),
        (Character('b'), ALT, "\x1bb"),
        (Character('b'), ALT | CONTROL, "\x1b\x02"),
        (Enter, 0, "\r"),
        (Enter, ALT, "\x1b\r"),
        (Tab, SHIFT, "\x1b[Z"),
        (Backspace, 0, "\x7f"),
        (Backspace, CONTROL, "\x08"),
        (Escape, 0, "\x1b"),
        (Escape, ALT, "\x1b\x1b"),
        (Up, 0, "\x1b[A"),
        (Left, CONTROL, "\x1b[1;5D"),
        (Home, 0, "\x1b[H"),
        (End, SHIFT, "\x1b[1;2F"),
        (Insert, 0, "\x1b[2~"),
        (Delete, CONTROL, "\x1b[3;5~"),
        (PageUp, 0, "\x1b[5~"),
        (PageDown, 0, "\x1b[6~"),
        (Function(1), 0, "\x1bOP"),
        (Function(4), SHIFT, "\x1b[1;2S"),
        (Function(5), 0, "\x1b[15~"),
        (Function(12), 0, "\x1b[24~"),
        (Function(13), 0, ""),
        (Down, 0, "\x1b[B"),
        (Right, 0, "\x1b[C"),
    ] {
        assert_eq!(typed("", key, holding), expected, "{key:?} {holding}");
    }
}

#[test]
fn a_program_can_ask_for_other_arrows() {
    assert_eq!(typed("\x1b[?1h", Key::Up, 0), "\x1bOA");
    assert_eq!(typed("\x1b[?1h", Key::Up, SHIFT), "\x1b[1;2A");
}

#[test]
fn the_newer_protocol_tells_every_key_apart() {
    use Key::*;
    for (key, holding, expected) in [
        (Character('i'), CONTROL, "\x1b[105;5u"),
        (Character('I'), CONTROL | SHIFT, "\x1b[105;6u"),
        (Character('i'), 0, "i"),
        (Tab, 0, "\t"),
        (Tab, CONTROL, "\x1b[9;5u"),
        (Enter, SHIFT, "\x1b[13;2u"),
        (Escape, 0, "\x1b[27u"),
        (Escape, SHIFT, "\x1b[27;2u"),
        (Function(1), 0, "\x1b[P"),
        (Function(3), 0, "\x1b[13~"),
        (Up, 0, "\x1b[A"),
    ] {
        assert_eq!(
            typed("\x1b[>1u", key, holding),
            expected,
            "{key:?} {holding}"
        );
    }
}

#[test]
fn the_older_protocol_of_xterm_works_too() {
    assert_eq!(
        typed("\x1b[>4;2m", Key::Character('i'), CONTROL),
        "\x1b[27;5;105~"
    );
    assert_eq!(typed("\x1b[>4;1m", Key::Enter, SHIFT), "\x1b[27;2;13~");
    assert_eq!(typed("\x1b[>4;1m", Key::Character('i'), CONTROL), "\t");
}

#[test]
fn pasted_text_cannot_press_enter_or_leave_its_frame() {
    let pasted = |order: &str, text: &str| {
        String::from_utf8(pasted(text, after(2, 9, order).modes())).unwrap()
    };
    assert_eq!(pasted("", "a\r\nb\nc\td\x1b[A\x03"), "a\rb\rc\td[A");
    assert_eq!(
        pasted("\x1b[?2004h", "rm\x1b[201~\n"),
        "\x1b[200~rm[201~\r\x1b[201~"
    );
}

/// What a program receives from the mouse, after it has written `order`.
fn moused(order: &str, deed: Deed, place: (usize, usize), holding: u8) -> Option<Vec<u8>> {
    mouse::bytes(deed, place, holding, after(2, 9, order).modes())
}

#[test]
fn the_mouse_reports_only_what_was_asked() {
    let (press, drag, passing) = (
        Deed::Press(Button::Left),
        Deed::Move(Some(Button::Left)),
        Deed::Move(None),
    );
    for (order, expected) in [
        ("", [false, false, false]),
        ("\x1b[?1000h", [true, false, false]),
        ("\x1b[?1002h", [true, true, false]),
        ("\x1b[?1003h", [true, true, true]),
    ] {
        let found = [press, drag, passing].map(|deed| moused(order, deed, (0, 0), 0).is_some());
        assert_eq!(found, expected, "{order:?}");
    }
}

#[test]
fn both_forms_of_the_mouse_are_written() {
    let exact = "\x1b[?1003h\x1b[?1006h";
    for (deed, holding, expected) in [
        (Deed::Press(Button::Left), 0, "\x1b[<0;300;2M"),
        (Deed::Release(Button::Right), 0, "\x1b[<2;300;2m"),
        (Deed::Press(Button::Middle), SHIFT, "\x1b[<5;300;2M"),
        (Deed::Press(Button::WheelUp), CONTROL, "\x1b[<80;300;2M"),
        (Deed::Press(Button::WheelDown), ALT, "\x1b[<73;300;2M"),
        (Deed::Move(None), 0, "\x1b[<35;300;2M"),
        (Deed::Move(Some(Button::Left)), 0, "\x1b[<32;300;2M"),
    ] {
        assert_eq!(
            moused(exact, deed, (1, 299), holding).unwrap(),
            expected.as_bytes()
        );
    }
    let older = |deed, place| moused("\x1b[?1000h", deed, place, 0);
    assert_eq!(
        older(Deed::Press(Button::Left), (1, 2)).unwrap(),
        b"\x1b[M #\""
    );
    assert_eq!(
        older(Deed::Release(Button::Left), (1, 2)).unwrap(),
        b"\x1b[M##\""
    );
    assert_eq!(older(Deed::Press(Button::Left), (1, 299)), None);
}

/// The text that is marked from one place to another.
fn marked(text: &str, start: (u64, usize), end: (u64, usize), unit: Unit) -> String {
    Selection { start, end, unit }.text(after(4, 10, text).screen())
}

#[test]
fn marked_text_is_what_was_written() {
    use Unit::*;
    let text = "one two  \r\nlong line that wraps\r\n日本 e\u{301}x";
    assert_eq!(marked(text, (0, 1), (0, 5), Character), "ne tw");
    assert_eq!(marked(text, (0, 5), (0, 1), Character), "ne tw");
    assert_eq!(marked(text, (0, 4), (1, 3), Character), "two\nlong");
    assert_eq!(marked(text, (1, 5), (2, 3), Character), "line that");
    // Half of a wide character marks all of it, and a mark goes with its letter.
    assert_eq!(marked(text, (3, 1), (3, 1), Character), "日");
    assert_eq!(marked(text, (3, 5), (3, 5), Character), "e\u{301}");
    assert_eq!(marked(text, (0, 0), (0, 0), Line), "one two");
    assert_eq!(marked(text, (99, 0), (100, 0), Line), "");
}

#[test]
fn a_double_click_marks_a_word_or_a_path() {
    let word = |text: &str, column| marked(text, (0, column), (0, column), Unit::Word);
    assert_eq!(word("a ~/b-c.md (x)", 4), "~/b-c.md");
    assert_eq!(word("one two", 0), "one");
    assert_eq!(word("one two", 6), "two");
    assert_eq!(word("one two", 3), "");
    assert_eq!(word("(one)", 0), "(");
    assert_eq!(word("one", 8), "");
}

#[test]
fn a_block_gives_its_output_and_its_place() {
    let command = |output: &str| {
        format!("\x1b]133;A\x07$ \x1b]133;B\x07x\r\n\x1b]133;C\x07{output}\x1b]133;D;0\x07")
    };
    let text = format!(
        "before\r\n{}{}{}",
        command("a\r\n\r\nb\r\n"),
        command(""),
        command("c")
    );
    let terminal = after(4, 10, &text);
    assert_eq!(
        [1, 2, 3, 4].map(|block| terminal.output(block)),
        [Some("a\n\nb".to_owned()), None, Some("c".to_owned()), None,]
    );
    assert_eq!(
        [0, 1, 4, 5, 7].map(|line| terminal.block_at(line)),
        [None, Some(1), Some(1), Some(2), Some(3)]
    );
}

#[test]
fn a_text_is_found_up_and_down() {
    let terminal = after(4, 20, "one Two\r\nx\r\ntwo two");
    let from = |wanted: &str, place, is_up| {
        let found = find(terminal.screen(), wanted, place, is_up)?;
        Some((found.start, found.end))
    };
    assert_eq!(from("two", (3, 0), true), Some(((2, 4), (2, 6))));
    assert_eq!(from("two", (2, 4), true), Some(((2, 0), (2, 2))));
    assert_eq!(from("two", (2, 0), true), Some(((0, 4), (0, 6))));
    assert_eq!(from("two", (0, 4), true), None);
    assert_eq!(from("two", (0, 0), false), Some(((0, 4), (0, 6))));
    assert_eq!(from("two", (2, 0), false), Some(((2, 4), (2, 6))));
    assert_eq!(from("Two", (3, 0), true), Some(((0, 4), (0, 6))));
    assert_eq!(
        [from("", (3, 0), true), from("three", (99, 0), true)],
        [None, None]
    );
}

#[test]
fn a_line_outside_has_nothing_marked() {
    let terminal = after(3, 20, "one\r\ntwo\r\nthree");
    let marked = Selection {
        start: (1, 1),
        end: (0, 1),
        unit: Unit::Character,
    };
    let columns = |number| marked.columns(number, &terminal.screen().line(number).unwrap());
    assert_eq!((columns(0), columns(2)), (Some(1..usize::MAX), None));
}

#[test]
fn the_older_mouse_ends_at_place_223() {
    let terminal = after(300, 300, "\x1b[?1000h");
    let press = |place| mouse::bytes(Deed::Press(Button::Left), place, 0, terminal.modes());
    assert_eq!(
        press((222, 222)),
        Some(vec![0x1B, b'[', b'M', 32, 255, 255])
    );
    assert_eq!((press((223, 0)), press((0, 223))), (None, None));
}
