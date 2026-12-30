// SPDX-License-Identifier: MIT OR Apache-2.0
//! What the reader makes of bytes, also of wrong ones.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use beonux_terminal::reader::{Reader, Receiver, Sequence, LONGEST_COMMAND, MOST_NUMBERS};

/// Writes down each call. Text that follows text is joined, as the cuts mean nothing.
#[derive(Debug, Default, PartialEq)]
struct Notes(Vec<String>);

impl Receiver for Notes {
    fn print(&mut self, text: &str) {
        assert!(!text.is_empty());
        match self.0.last_mut() {
            Some(last) if last.starts_with("text ") => last.push_str(text),
            _ => self.0.push(format!("text {text}")),
        }
    }
    fn control(&mut self, byte: u8) {
        self.0.push(format!("control {byte}"));
    }
    fn escape(&mut self, between: Option<u8>, last: u8) {
        let between = between
            .map(char::from)
            .map(String::from)
            .unwrap_or_default();
        self.0.push(format!("escape {between}{}", char::from(last)));
    }
    fn sequence(&mut self, sequence: &Sequence) {
        let sign = |byte: Option<u8>| byte.map(char::from).map(String::from).unwrap_or_default();
        let groups: Vec<_> = sequence.groups().collect();
        self.0.push(format!(
            "sequence {}{groups:?}{}{}",
            sign(sequence.mark),
            sign(sequence.between),
            char::from(sequence.last)
        ));
    }
    fn command(&mut self, bytes: &[u8]) {
        self.0
            .push(format!("command {}", String::from_utf8_lossy(bytes)));
    }
}

/// Reads the bytes whole, cut in two at every place, and one by one: all must be the same.
fn notes(bytes: &[u8]) -> Vec<String> {
    let read = |parts: &[&[u8]]| {
        let (mut reader, mut notes) = (Reader::new(), Notes::default());
        parts.iter().for_each(|part| reader.read(part, &mut notes));
        notes.0
    };
    let whole = read(&[bytes]);
    let cuts = if bytes.len() < 200 { bytes.len() } else { 0 };
    for at in 0..cuts {
        assert_eq!(read(&[&bytes[..at], &bytes[at..]]), whole, "cut at {at}");
    }
    assert_eq!(read(&bytes.chunks(1).collect::<Vec<_>>()), whole);
    whole
}

#[test]
fn text_and_controls_arrive_in_order() {
    assert_eq!(
        notes(b"one\r\ntwo\x7f!"),
        ["text one", "control 13", "control 10", "text two!"]
    );
}

#[test]
fn a_control_is_found_at_every_place_of_a_long_text() {
    for at in 0..100 {
        let mut bytes = vec![b'a'; 100];
        bytes[at] = b'\n';
        let found = notes(&bytes);
        let place = found.iter().position(|note| note == "control 10");
        assert_eq!(place, Some(usize::from(at > 0)), "{at}");
    }
}

#[test]
fn text_of_every_language_survives_a_cut() {
    assert_eq!(notes("é日本👩‍🚀".as_bytes()), ["text é日本👩‍🚀"]);
}

#[test]
fn bytes_that_are_not_utf8_become_a_sign() {
    assert_eq!(notes(b"a\xFFb"), ["text a\u{FFFD}b"]);
    assert_eq!(notes(b"a\xE6\x97b"), ["text a\u{FFFD}b"]);
    assert_eq!(notes(b"\xE6\x97\n"), ["text \u{FFFD}", "control 10"]);
    assert_eq!(notes(b"\xE6\xE6\x97\xA5"), ["text \u{FFFD}日"]);
}

#[test]
fn a_character_without_its_end_is_not_between_parts() {
    let mut reader = Reader::new();
    assert!(reader.is_between_parts());
    reader.read(b"\xE6", &mut Notes::default());
    assert!(!reader.is_between_parts());
    reader.read(b"\x97\xA5\x1b", &mut Notes::default());
    assert!(!reader.is_between_parts());
}

#[test]
fn numbers_keep_their_groups() {
    assert_eq!(notes(b"\x1b[m"), ["sequence [[0]]m"]);
    assert_eq!(
        notes(b"\x1b[1;4:3;38:2::9:8:7m"),
        ["sequence [[1], [4, 3], [38, 2, 0, 9, 8, 7]]m"]
    );
    assert_eq!(notes(b"\x1b[?2026$p"), ["sequence ?[[2026]]$p"]);
    assert_eq!(notes(b"\x1b[99999999H"), ["sequence [[65535]]H"]);
}

#[test]
fn a_number_that_was_left_out_takes_the_other_value() {
    struct Move;
    impl Receiver for Move {
        fn print(&mut self, _: &str) {}
        fn control(&mut self, _: u8) {}
        fn escape(&mut self, _: Option<u8>, _: u8) {}
        fn command(&mut self, _: &[u8]) {}
        fn sequence(&mut self, sequence: &Sequence) {
            assert_eq!(
                [0, 1, 9].map(|place| sequence.number_or(place, 1)),
                [1, 5, 1]
            );
        }
    }
    Reader::new().read(b"x\n\x1b7\x1b]0;a\x07\x1b[;5H", &mut Move);
}

#[test]
fn a_sequence_that_breaks_a_rule_is_dropped_whole() {
    for wrong in ["\x1b[1?h", "\x1b[ 1q", "\x1b[ !q", "\x1b[ !1;2q"] {
        assert_eq!(
            notes(format!("{wrong}ok").as_bytes()),
            ["text ok"],
            "{wrong:?}"
        );
    }
    let most = format!("\x1b[{}m", ";".repeat(MOST_NUMBERS - 1));
    assert_eq!(notes(most.as_bytes()).len(), 1);
    let more = format!("\x1b[{}m", ";".repeat(MOST_NUMBERS));
    assert_eq!(notes(more.as_bytes()).len(), 0);
}

#[test]
fn a_control_inside_a_sequence_is_obeyed_at_once() {
    assert_eq!(notes(b"\x1b[1\n2m"), ["control 10", "sequence [[12]]m"]);
    assert_eq!(notes(b"\x1b[1\x18m"), ["text m"]);
    assert_eq!(notes(b"\x1b[1\x1b[2m"), ["sequence [[2]]m"]);
    assert_eq!(notes("\x1b[1é".as_bytes()), ["text \u{FFFD}"]);
}

#[test]
fn short_escapes_carry_the_byte_between() {
    assert_eq!(
        notes(b"\x1b7\x1b(B\x1b#8\x1b\\"),
        ["escape 7", "escape (B", "escape #8"]
    );
    assert_eq!(notes(b"\x1b((Bok"), ["text ok"]);
}

#[test]
fn a_command_ends_with_a_bell_or_an_escape() {
    assert_eq!(
        notes(b"\x1b]0;one\x07\x1b]0;t\nwo\x1b\\"),
        ["command 0;one", "command 0;two"]
    );
    assert_eq!(notes("\x1b]0;日本\x07".as_bytes()), ["command 0;日本"]);
}

#[test]
fn a_cancelled_command_does_nothing() {
    assert_eq!(notes(b"\x1b]52;c;aaaa\x18ok"), ["text ok"]);
}

#[test]
fn a_command_over_the_limit_is_dropped_whole() {
    for (length, end, expected) in [
        (LONGEST_COMMAND, "\x07", 2),
        (LONGEST_COMMAND + 1, "\x07", 1),
        (LONGEST_COMMAND + 1, "\n\x1b\\", 1),
        (LONGEST_COMMAND + 1, "\x18", 1),
    ] {
        let bytes = format!("\x1b]{}{end}ok", "a".repeat(length));
        assert_eq!(notes(bytes.as_bytes()).len(), expected, "{length} {end:?}");
    }
}

#[test]
fn strings_that_nobody_uses_print_nothing() {
    for kind in ['P', 'X', '^', '_'] {
        assert_eq!(
            notes(format!("\x1b{kind}a\x07b\nc\x1b\\ok").as_bytes()),
            ["text ok"]
        );
    }
}
