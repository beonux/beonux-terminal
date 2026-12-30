// SPDX-License-Identifier: MIT OR Apache-2.0
//! How a character looks: its colours and attributes, and the sequence that sets them (SGR).

use crate::reader::Sequence;

/// A colour as a program names it. The theme decides what the first two look like.
///
/// It is one number, so that two looks are compared at once: nothing for the usual colour, or a
/// kind in the highest byte and the parts below it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Colour(u32);

impl Colour {
    /// The usual colour of text or ground.
    pub const USUAL: Self = Self(0);
    const NUMBERED: u8 = 1;
    const EXACT: u8 = 2;

    /// One of the 256 numbered colours.
    #[must_use]
    pub const fn numbered(number: u8) -> Self {
        Self(u32::from_be_bytes([Self::NUMBERED, 0, 0, number]))
    }

    /// Red, green and blue.
    #[must_use]
    pub const fn exact(red: u8, green: u8, blue: u8) -> Self {
        Self(u32::from_be_bytes([Self::EXACT, red, green, blue]))
    }

    /// What kind of colour it is.
    #[must_use]
    pub const fn kind(self) -> Kind {
        match self.0.to_be_bytes() {
            [Self::NUMBERED, _, _, number] => Kind::Numbered(number),
            [Self::EXACT, red, green, blue] => Kind::Exact(red, green, blue),
            _ => Kind::Usual,
        }
    }
}

/// What a [`Colour`] says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The usual colour of text or ground.
    Usual,
    /// One of the 256 numbered colours.
    Numbered(u8),
    /// Red, green and blue.
    Exact(u8, u8, u8),
}

/// The line below a character.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[allow(missing_docs)]
pub enum Underline {
    #[default]
    None,
    Single,
    Double,
    Curly,
    Dotted,
    Dashed,
}

/// Bits of [`Style::attributes`].
pub mod attribute {
    /// Heavier letters.
    pub const BOLD: u8 = 1;
    /// Less visible letters.
    pub const FAINT: u8 = 1 << 1;
    /// Slanted letters.
    pub const ITALIC: u8 = 1 << 2;
    /// Letters that ask for attention.
    pub const BLINK: u8 = 1 << 3;
    /// Text and ground change places.
    pub const INVERSE: u8 = 1 << 4;
    /// Letters that are there and not shown.
    pub const HIDDEN: u8 = 1 << 5;
    /// A line through the letters.
    pub const STRUCK: u8 = 1 << 6;
}

/// Everything about the look of a character.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Style {
    /// Of the letters.
    pub text: Colour,
    /// Behind the letters.
    pub ground: Colour,
    /// Of the underline. `Usual` is the colour of the letters.
    pub line: Colour,
    /// Bits from [`attribute`].
    pub attributes: u8,
    /// The line below.
    pub underline: Underline,
    /// The number of a link, or 0.
    pub link: u16,
}

impl Style {
    /// Whether all these bits are set.
    #[must_use]
    pub const fn has(self, bits: u8) -> bool {
        self.attributes & bits == bits
    }

    /// The style of an erased cell: only the ground stays.
    #[must_use]
    pub fn erased(self) -> Self {
        Self {
            ground: self.ground,
            ..Self::default()
        }
    }

    /// A number that differs for most styles. Two that share it only cost time.
    pub(crate) const fn spread(self) -> usize {
        let parts = self.text.0 ^ self.ground.0.rotate_left(7) ^ (self.attributes as u32) << 13;
        (parts.wrapping_mul(0x9E37_79B1) >> 16) as usize
    }

    /// Obeys `CSI ... m`.
    pub fn obey(&mut self, sequence: &Sequence) {
        let mut groups = sequence.groups();
        while let Some(group) = groups.next() {
            match group {
                [38 | 48 | 58] => {
                    // The older form without colons: the colour is in the numbers that follow.
                    let colour = separate_colour(&mut groups);
                    self.set_colour(group[0], colour);
                }
                [kind @ (38 | 48 | 58), rest @ ..] => self.set_colour(*kind, joined_colour(rest)),
                [4, kind, ..] => self.underline = underline(*kind),
                _ => self.obey_number(group[0]),
            }
        }
    }

    fn set_colour(&mut self, kind: u16, colour: Option<Colour>) {
        let Some(colour) = colour else { return };
        match kind {
            38 => self.text = colour,
            48 => self.ground = colour,
            _ => self.line = colour,
        }
    }

    fn obey_number(&mut self, number: u16) {
        match number {
            0 => {
                *self = Self {
                    link: self.link,
                    ..Self::default()
                }
            }
            4 => self.underline = Underline::Single,
            21 => self.underline = Underline::Double,
            24 => self.underline = Underline::None,
            1..=9 => self.attributes |= bits(number),
            // One number ends both bold and faint.
            22 => self.attributes &= !(attribute::BOLD | attribute::FAINT),
            23..=29 => self.attributes &= !bits(number - 20),
            _ => self.obey_colour(number),
        }
    }

    fn obey_colour(&mut self, number: u16) {
        // The match arms keep each number below 256.
        let numbered = |first: u16| Colour::numbered((number - first) as u8);
        match number {
            30..=37 => self.text = numbered(30),
            39 => self.text = Colour::USUAL,
            40..=47 => self.ground = numbered(40),
            49 => self.ground = Colour::USUAL,
            59 => self.line = Colour::USUAL,
            90..=97 => self.text = numbered(82),
            100..=107 => self.ground = numbered(92),
            _ => {}
        }
    }
}

/// The attributes that numbers 1 to 9 set, and that the same number plus 20 takes away.
fn bits(number: u16) -> u8 {
    match number {
        1 => attribute::BOLD,
        2 => attribute::FAINT,
        3 => attribute::ITALIC,
        5 | 6 => attribute::BLINK,
        7 => attribute::INVERSE,
        8 => attribute::HIDDEN,
        _ => attribute::STRUCK,
    }
}

fn underline(kind: u16) -> Underline {
    match kind {
        0 => Underline::None,
        2 => Underline::Double,
        3 => Underline::Curly,
        4 => Underline::Dotted,
        5 => Underline::Dashed,
        _ => Underline::Single,
    }
}

fn exact(parts: [u16; 3]) -> Option<Colour> {
    let [red, green, blue] = parts.map(|part| u8::try_from(part).ok());
    Some(Colour::exact(red?, green?, blue?))
}

/// `5;n` or `2;red;green;blue`.
fn separate_colour<'s>(groups: &mut impl Iterator<Item = &'s [u16]>) -> Option<Colour> {
    let mut numbers = groups.map(|group| group[0]);
    match numbers.next()? {
        5 => numbered(numbers.next()?),
        2 => {
            let red = numbers.next()?;
            exact([red, numbers.next()?, numbers.next()?])
        }
        _ => None,
    }
}

fn numbered(number: u16) -> Option<Colour> {
    u8::try_from(number).ok().map(Colour::numbered)
}

/// `5:n`, `2:red:green:blue`, or the same with the number of a colour space before red.
fn joined_colour(numbers: &[u16]) -> Option<Colour> {
    match *numbers {
        [5, number, ..] => u8::try_from(number).ok().map(Colour::numbered),
        [2, red, green, blue] | [2, _, red, green, blue, ..] => exact([red, green, blue]),
        _ => None,
    }
}
