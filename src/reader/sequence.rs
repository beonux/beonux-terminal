// SPDX-License-Identifier: MIT OR Apache-2.0
//! A control sequence, such as `CSI 1 ; 31 m`.

/// The most numbers in one sequence. A sequence with more is dropped.
pub const MOST_NUMBERS: usize = 32;

/// A control sequence: its numbers, and the bytes that say what to do with them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sequence {
    numbers: [u16; MOST_NUMBERS],
    /// How many numbers have ended. One more may be open.
    ended: usize,
    /// Bit n says that a colon joins number n to the one before it.
    joined: u32,
    has_started: bool,
    /// `?`, `>`, `<` or `=` before the numbers.
    pub mark: Option<u8>,
    /// The byte between the numbers and the last byte, such as the space in `CSI 2 SP q`.
    pub between: Option<u8>,
    /// The last byte, which names the order.
    pub last: u8,
}

impl Sequence {
    /// Adds a byte from 0x20 to 0x3F. False if the sequence breaks a rule or a limit.
    pub(super) fn add(&mut self, byte: u8) -> bool {
        let is_first = !std::mem::replace(&mut self.has_started, true);
        match byte {
            0x20..=0x2F => self.between.replace(byte).is_none(),
            _ if self.between.is_some() => false,
            b'0'..=b'9' => {
                let number = &mut self.numbers[self.ended];
                *number = number
                    .saturating_mul(10)
                    .saturating_add(u16::from(byte - b'0'));
                true
            }
            b';' | b':' => self.begin_number(byte == b':'),
            _ => {
                self.mark = Some(byte);
                is_first
            }
        }
    }

    fn begin_number(&mut self, is_joined: bool) -> bool {
        self.ended += 1;
        if self.ended == MOST_NUMBERS {
            return false;
        }
        self.joined |= u32::from(is_joined) << self.ended;
        true
    }

    pub(super) fn end(&mut self, last: u8) {
        self.last = last;
    }

    /// All numbers. One that was left out is 0, and there is always at least one.
    #[must_use]
    pub fn numbers(&self) -> &[u16] {
        &self.numbers[..=self.ended]
    }

    /// The number at this place, or `otherwise` if it is 0 or was left out.
    #[must_use]
    pub fn number_or(&self, place: usize, otherwise: u16) -> u16 {
        self.numbers()
            .get(place)
            .copied()
            .filter(|&number| number != 0)
            .unwrap_or(otherwise)
    }

    /// The numbers in groups: those that a colon joins stay together.
    pub fn groups(&self) -> impl Iterator<Item = &[u16]> {
        let mut from = 0;
        std::iter::from_fn(move || {
            let numbers = self.numbers();
            let start = from;
            numbers.get(start)?;
            from += 1;
            while from < numbers.len() && self.joined >> from & 1 == 1 {
                from += 1;
            }
            Some(&numbers[start..from])
        })
    }
}
