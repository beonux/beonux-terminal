// SPDX-License-Identifier: MIT OR Apache-2.0
//! Reads what a program writes, and tells text, controls and escape sequences apart.
//!
//! The bytes come from programs that nobody has checked, so everything kept here has a limit:
//! [`MOST_NUMBERS`] numbers in a sequence, and [`LONGEST_COMMAND`] or [`LONGEST_DEVICE`] bytes in a
//! string. What goes
//! over a limit is dropped whole, never cut, because half an order can mean something else.

mod sequence;

pub use sequence::{Sequence, MOST_NUMBERS};

/// The most bytes in one operating system command (OSC), such as a title or a clipboard text.
pub const LONGEST_COMMAND: usize = 1 << 20;
/// The most bytes in one device control string (DCS), which can hold a whole picture.
pub const LONGEST_DEVICE: usize = 1 << 24;

/// What a command may keep allocated after it ends.
const KEPT_ROOM: usize = 4096;

const BELL: u8 = 0x07;
const CANCEL: u8 = 0x18;
const SUBSTITUTE: u8 = 0x1A;
const ESCAPE: u8 = 0x1B;
const DELETE: u8 = 0x7F;

/// Receives what the [`Reader`] finds, in the order of the bytes.
pub trait Receiver {
    /// Text without controls. Bytes that are not UTF-8 arrive as U+FFFD.
    fn print(&mut self, text: &str);
    /// A control below 0x20, such as a line feed.
    fn control(&mut self, byte: u8);
    /// A short escape sequence: `ESC 7`, or `ESC ( B` with `(` between.
    fn escape(&mut self, between: Option<u8>, last: u8);
    /// A control sequence (CSI).
    fn sequence(&mut self, sequence: &Sequence);
    /// An operating system command (OSC), without its frame.
    fn command(&mut self, bytes: &[u8]);
    /// A device control string (DCS), without its frame.
    fn device(&mut self, _: &[u8]) {}
    /// An application program command (APC), without its frame.
    fn application(&mut self, _: &[u8]) {}
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum State {
    #[default]
    Text,
    Escape,
    Sequence,
    /// A sequence that broke a rule: read to its end, then forgotten.
    BrokenSequence,
    Command,
    /// A command that is too long: read to its end, then forgotten.
    LongCommand,
    /// Privacy strings and starts of strings, which are read and not used.
    Unused,
}

/// Turns bytes into calls to a [`Receiver`]. The bytes may be cut anywhere between two calls.
#[derive(Debug, Default)]
pub struct Reader {
    state: State,
    /// The start of a character whose other bytes have not come yet.
    partial: [u8; 4],
    partial_length: usize,
    /// The byte between `ESC` and the last one. The second is set when there are too many.
    between: Option<u8>,
    is_broken: bool,
    sequence: Sequence,
    command: Vec<u8>,
    /// The byte that has begun it: `]` for OSC, `P` for DCS and `_` for APC.
    kind: u8,
}

impl Reader {
    /// A reader at the start of a session.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether every sequence, command and character that began has also ended.
    #[must_use]
    pub fn is_between_parts(&self) -> bool {
        self.state == State::Text && self.partial_length == 0
    }

    /// Reads these bytes to their end.
    pub fn read(&mut self, mut bytes: &[u8], receiver: &mut impl Receiver) {
        while let Some(&first) = bytes.first() {
            let used = match self.state {
                State::Text => self.read_text(bytes, receiver),
                State::Sequence => self.read_sequence(bytes, receiver),
                State::Command => self.read_command(bytes, receiver),
                State::LongCommand | State::Unused => self.skip_string(bytes),
                _ => {
                    self.read_order(first, receiver);
                    1
                }
            };
            bytes = &bytes[used..];
        }
    }

    fn read_text(&mut self, bytes: &[u8], receiver: &mut impl Receiver) -> usize {
        if is_control(bytes[0]) {
            self.end_partial(receiver);
            self.obey_control(bytes[0], receiver);
            return 1;
        }
        let length = text_length(bytes);
        let rest = self.after_partial(&bytes[..length], receiver);
        self.print_text(rest, receiver);
        length
    }

    /// Completes a character that the last bytes have begun, and says what comes after it.
    fn after_partial<'b>(&mut self, bytes: &'b [u8], receiver: &mut impl Receiver) -> &'b [u8] {
        let mut text = bytes;
        while self.partial_length > 0 && !text.is_empty() {
            text = self.continue_partial(text, receiver);
        }
        text
    }

    /// Adds one byte to the character that was cut, if it belongs there.
    fn continue_partial<'b>(&mut self, text: &'b [u8], receiver: &mut impl Receiver) -> &'b [u8] {
        self.partial[self.partial_length] = text[0];
        let length = self.partial_length + 1;
        match std::str::from_utf8(&self.partial[..length]) {
            Ok(character) => {
                receiver.print(character);
                self.partial_length = 0;
                &text[1..]
            }
            Err(error) if error.error_len().is_none() => {
                self.partial_length = length;
                &text[1..]
            }
            Err(_) => {
                self.end_partial(receiver);
                text
            }
        }
    }

    fn end_partial(&mut self, receiver: &mut impl Receiver) {
        if self.partial_length > 0 {
            self.partial_length = 0;
            receiver.print("\u{FFFD}");
        }
    }

    fn print_text(&mut self, text: &[u8], receiver: &mut impl Receiver) {
        match std::str::from_utf8(text) {
            Ok("") => {}
            Ok(text) => receiver.print(text),
            Err(_) => self.print_damaged(text, receiver),
        }
    }

    /// Text with bytes that are wrong, or with a character that is cut at its end.
    fn print_damaged(&mut self, text: &[u8], receiver: &mut impl Receiver) {
        let mut chunks = text.utf8_chunks().peekable();
        while let Some(chunk) = chunks.next() {
            if !chunk.valid().is_empty() {
                receiver.print(chunk.valid());
            }
            let wrong = chunk.invalid();
            if chunks.peek().is_none() && is_cut_character(wrong) {
                self.partial[..wrong.len()].copy_from_slice(wrong);
                self.partial_length = wrong.len();
            } else if !wrong.is_empty() {
                receiver.print("\u{FFFD}");
            }
        }
    }

    fn obey_control(&mut self, byte: u8, receiver: &mut impl Receiver) {
        match byte {
            ESCAPE => {
                self.state = State::Escape;
                self.between = None;
                self.is_broken = false;
            }
            DELETE => {}
            CANCEL | SUBSTITUTE => self.state = State::Text,
            _ => receiver.control(byte),
        }
    }

    /// One byte of an escape or control sequence. Controls inside one are obeyed at once.
    fn read_order(&mut self, byte: u8, receiver: &mut impl Receiver) {
        match (self.state, byte) {
            (_, 0..=0x1F | DELETE) => self.obey_control(byte, receiver),
            // Text of another language can never end an order.
            (_, 0x80..) => self.state = State::Text,
            (State::Escape, _) => self.read_escape(byte, receiver),
            (State::Sequence, _) => {
                self.state = State::Text;
                self.sequence.end(byte);
                receiver.sequence(&self.sequence);
            }
            (_, 0x40..) => self.state = State::Text,
            _ => {}
        }
    }

    /// The numbers and signs of a control sequence, and the byte after them.
    fn read_sequence(&mut self, bytes: &[u8], receiver: &mut impl Receiver) -> usize {
        let is_inside = |byte: &u8| matches!(byte, 0x20..=0x3F);
        let inside = bytes.iter().position(|byte| !is_inside(byte));
        let length = inside.unwrap_or(bytes.len());
        if !self.sequence.add(&bytes[..length]) {
            self.state = State::BrokenSequence;
            return length;
        }
        if let Some(&byte) = bytes.get(length) {
            self.read_order(byte, receiver);
            return length + 1;
        }
        length
    }

    fn read_escape(&mut self, byte: u8, receiver: &mut impl Receiver) {
        if byte < 0x30 {
            self.is_broken |= self.between.replace(byte).is_some();
            return;
        }
        self.state = State::Text;
        match (self.between, byte) {
            (None, b'[') => {
                self.sequence = Sequence::default();
                self.state = State::Sequence;
            }
            (None, b']' | b'P' | b'_') => {
                self.kind = byte;
                self.command.clear();
                self.state = State::Command;
            }
            (None, b'X' | b'^') => self.state = State::Unused,
            _ if self.is_broken => {}
            // The end of a string, which its ESC has already ended.
            (None, b'\\') => {}
            (between, last) => receiver.escape(between, last),
        }
    }

    fn read_command(&mut self, bytes: &[u8], receiver: &mut impl Receiver) -> usize {
        let length = text_length(bytes);
        if length == 0 {
            match bytes[0] {
                BELL if self.kind != b']' => {}
                BELL | ESCAPE => self.end_command(bytes[0], receiver),
                CANCEL | SUBSTITUTE => self.state = State::Text,
                _ => {}
            }
            return 1;
        }
        let longest = if self.kind == b'P' {
            LONGEST_DEVICE
        } else {
            LONGEST_COMMAND
        };
        if self.command.len() + length > longest {
            self.command = Vec::new();
            self.state = State::LongCommand;
        } else {
            self.command.extend_from_slice(&bytes[..length]);
        }
        length
    }

    fn end_command(&mut self, byte: u8, receiver: &mut impl Receiver) {
        self.state = State::Text;
        match self.kind {
            b'P' => receiver.device(&self.command),
            b'_' => receiver.application(&self.command),
            _ => receiver.command(&self.command),
        }
        self.command.clear();
        self.command.shrink_to(KEPT_ROOM);
        if byte == ESCAPE {
            self.obey_control(ESCAPE, receiver);
        }
    }

    fn skip_string(&mut self, bytes: &[u8]) -> usize {
        let length = text_length(bytes);
        if length > 0 {
            return length;
        }
        match bytes[0] {
            ESCAPE => {
                self.state = State::Escape;
                self.between = None;
                self.is_broken = false;
            }
            CANCEL | SUBSTITUTE => self.state = State::Text,
            BELL if self.state == State::LongCommand && self.kind == b']' => {
                self.state = State::Text
            }
            _ => {}
        }
        1
    }
}

/// Whether these bytes begin a character and only miss its end.
fn is_cut_character(bytes: &[u8]) -> bool {
    std::str::from_utf8(bytes).is_err_and(|error| error.error_len().is_none())
}

const fn is_control(byte: u8) -> bool {
    byte < 0x20 || byte == DELETE
}

/// How many bytes come before the first control.
///
/// It looks at eight bytes at once, and at 32 in a long text, without a branch for each byte.
fn text_length(bytes: &[u8]) -> usize {
    let mut length = 0;
    while let Some(eight) = bytes[length..].first_chunk() {
        let controls = controls_in(u64::from_le_bytes(*eight));
        if controls != 0 {
            return length + controls.trailing_zeros() as usize / 8;
        }
        length += 8 + 32 * clean_blocks(&bytes[length + 8..]);
    }
    let rest = &bytes[length..];
    length
        + rest
            .iter()
            .position(|&byte| is_control(byte))
            .unwrap_or(rest.len())
}

/// How many blocks of 32 bytes come before the first with a control. The compiler turns the loop
/// over a block into a few wide instructions.
fn clean_blocks(bytes: &[u8]) -> usize {
    let has_control = |block: &[u8]| {
        block
            .iter()
            .fold(false, |found, &byte| found | is_control(byte))
    };
    bytes
        .chunks_exact(32)
        .take_while(|block| !has_control(block))
        .count()
}

/// Sets the highest bit of the first byte that is a control, and of none before it. The bits after
/// it may be wrong, as the subtraction borrows from there.
const fn controls_in(eight: u64) -> u64 {
    const ONES: u64 = u64::from_le_bytes([1; 8]);
    const HIGHS: u64 = ONES << 7;
    let is_low = eight.wrapping_sub(ONES * 0x20) & !eight;
    let other = eight ^ (ONES * DELETE as u64);
    let is_delete = other.wrapping_sub(ONES) & !other;
    (is_low | is_delete) & HIGHS
}
