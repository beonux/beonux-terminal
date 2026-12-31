// SPDX-License-Identifier: MIT OR Apache-2.0
//! The colours that the theme and the programs choose.

use crate::style::{attribute, Colour, Kind, Style};

/// Red, green and blue.
pub type Exact = [u8; 3];

/// The colours of a theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Theme {
    /// Of usual text.
    pub text: Exact,
    /// Behind usual text.
    pub ground: Exact,
    /// Of the cursor.
    pub cursor: Exact,
    /// The first sixteen numbered colours.
    pub numbered: [Exact; 16],
}

/// A colour that a program may ask for or change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Name {
    Text,
    Ground,
    Cursor,
    Numbered(u8),
}

/// The colours in use: those of the theme, and over them what a program has changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Colours {
    theme: Theme,
    changed: Vec<(Name, Exact)>,
}

impl Colours {
    /// The colours of this theme.
    #[must_use]
    pub const fn new(theme: Theme) -> Self {
        Self {
            theme,
            changed: Vec::new(),
        }
    }

    /// Takes another theme. What a program has changed stays.
    pub fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
    }

    /// What this name looks like now.
    #[must_use]
    pub fn named(&self, name: Name) -> Exact {
        let changed = self.changed.iter().find(|(changed, _)| *changed == name);
        changed.map_or_else(|| self.of_theme(name), |&(_, colour)| colour)
    }

    fn of_theme(&self, name: Name) -> Exact {
        match name {
            Name::Text => self.theme.text,
            Name::Ground => self.theme.ground,
            Name::Cursor => self.theme.cursor,
            Name::Numbered(number @ 0..=15) => self.theme.numbered[usize::from(number)],
            Name::Numbered(number @ 16..=231) => cube(number - 16),
            Name::Numbered(number) => [8 + 10 * (number - 232); 3],
        }
    }

    /// The colour of text or ground, where `usual` says which of the two is meant.
    #[must_use]
    pub fn exact(&self, colour: Colour, usual: Name) -> Exact {
        match colour.kind() {
            Kind::Usual => self.named(usual),
            Kind::Numbered(number) => self.named(Name::Numbered(number)),
            Kind::Exact(red, green, blue) => [red, green, blue],
        }
    }

    /// The colours in which this style is seen: that of the letters, and that of the ground if it is
    /// not the usual one. A picture, such as a smiley, keeps its own colours.
    #[must_use]
    pub fn pair(&self, style: &Style, is_picture: bool) -> (Exact, Option<Exact>) {
        let mut text = self.letters_on(style, is_picture);
        let mut ground = self.exact(style.ground, Name::Ground);
        let is_inverse = style.has(attribute::INVERSE);
        if is_inverse {
            std::mem::swap(&mut text, &mut ground);
        }
        if style.has(attribute::FAINT) {
            text = readable(faint(text, ground), ground, text);
        }
        let is_seen = is_inverse || style.ground != Colour::USUAL;
        (text, is_seen.then_some(ground))
    }

    /// The colour of the letters, which can always be read on a colour of the theme. A program that
    /// names such a colour cannot know how dark it is. Where it has chosen both exactly, they stay.
    fn letters_on(&self, style: &Style, is_picture: bool) -> Exact {
        let text = self.exact(style.text, Name::Text);
        if is_picture || (style.text, style.ground) == (Colour::USUAL, Colour::USUAL) {
            return text;
        }
        let ground = self.exact(style.ground, Name::Ground);
        match style.ground.kind() {
            Kind::Usual | Kind::Numbered(0..=15) => readable(text, ground, self.best_on(ground)),
            _ if style.text == Colour::USUAL => self.best_on(ground),
            _ => text,
        }
    }

    /// The colour of usual text or that of the page, whichever can be read better here.
    fn best_on(&self, ground: Exact) -> Exact {
        let (text, page) = (self.named(Name::Text), self.named(Name::Ground));
        if contrast(page, ground) > contrast(text, ground) {
            page
        } else {
            text
        }
    }

    /// Changes a colour until [`Self::reset`].
    pub fn set(&mut self, name: Name, colour: Exact) {
        self.reset(name);
        self.changed.push((name, colour));
    }

    /// Goes back to the colour of the theme.
    pub fn reset(&mut self, name: Name) {
        self.changed.retain(|(changed, _)| *changed != name);
    }

    /// Goes back to the theme with every numbered colour.
    pub fn reset_numbered(&mut self) {
        self.changed
            .retain(|(name, _)| !matches!(name, Name::Numbered(_)));
    }
}

/// How well one colour can be read on another: from 1 to 21, as WCAG measures it.
#[must_use]
pub fn contrast(one: Exact, other: Exact) -> f64 {
    let light = |colour: Exact| {
        let parts = colour.map(|part| {
            let part = f64::from(part) / 255.0;
            if part <= 0.04045 {
                part / 12.92
            } else {
                ((part + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * parts[0] + 0.7152 * parts[1] + 0.0722 * parts[2] + 0.05
    };
    let (one, other) = (light(one), light(other));
    one.max(other) / one.min(other)
}

/// This colour, or the first on the way to `strongest` that can be read on `ground` at 7 to 1.
///
/// Programs choose colours for a dark page. White on a light one would not be seen.
#[must_use]
pub fn readable(colour: Exact, ground: Exact, strongest: Exact) -> Exact {
    const STEPS: u16 = 8;
    let mixed = |step: u16| {
        let part = |at: usize| {
            let (from, to) = (u16::from(colour[at]), u16::from(strongest[at]));
            ((from * (STEPS - step) + to * step) / STEPS) as u8
        };
        [part(0), part(1), part(2)]
    };
    let mut steps = (0..STEPS).map(mixed);
    steps
        .find(|&colour| contrast(colour, ground) >= 7.0)
        .unwrap_or(strongest)
}

/// Three fifths of the way from the ground to the letters. [`readable`] then takes it as far back as
/// it has to go.
fn faint(text: Exact, ground: Exact) -> Exact {
    let part = |at: usize| ((3 * u16::from(text[at]) + 2 * u16::from(ground[at])) / 5) as u8;
    [part(0), part(1), part(2)]
}

/// The colour cube of xterm: six steps for each of red, green and blue.
fn cube(number: u8) -> Exact {
    [number / 36, number / 6 % 6, number % 6].map(|step| if step == 0 { 0 } else { 55 + 40 * step })
}

/// Reads `#RRGGBB`, or `rgb:R/G/B` with one to four digits for each part.
#[must_use]
pub fn read(text: &str) -> Option<Exact> {
    match text.strip_prefix('#') {
        Some(digits) => read_digits(digits),
        None => read_parts(text.strip_prefix("rgb:")?),
    }
}

fn read_digits(digits: &str) -> Option<Exact> {
    let is_whole = digits.len() == 6 && digits.is_ascii();
    is_whole
        .then(|| [0, 2, 4].map(|at| part(&digits[at..at + 2])))?
        .into_whole()
}

fn read_parts(text: &str) -> Option<Exact> {
    let mut parts = text.split('/').map(part);
    let mut next = || parts.next().flatten();
    let colour = [next(), next(), next()].into_whole()?;
    parts.next().is_none().then_some(colour)
}

trait IntoWhole {
    fn into_whole(self) -> Option<Exact>;
}

impl IntoWhole for [Option<u8>; 3] {
    fn into_whole(self) -> Option<Exact> {
        Some([self[0]?, self[1]?, self[2]?])
    }
}

/// One part of a colour, brought to the range from 0 to 255.
fn part(digits: &str) -> Option<u8> {
    if !(1..=4).contains(&digits.len()) {
        return None;
    }
    let most = (1_u32 << (4 * digits.len())) - 1;
    let value = digits.chars().try_fold(0, |value, digit| {
        digit.to_digit(16).map(|digit| value * 16 + digit)
    });
    value.map(|value| ((value * 255 + most / 2) / most) as u8)
}

/// A colour as programs expect it in an answer.
#[must_use]
pub fn written([red, green, blue]: Exact) -> String {
    format!("rgb:{red:02x}{red:02x}/{green:02x}{green:02x}/{blue:02x}{blue:02x}")
}
