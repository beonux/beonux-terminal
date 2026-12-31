// SPDX-License-Identifier: MIT OR Apache-2.0
//! Reads Sixel, in which programs draw pictures since the VT240: columns of six dots, one colour
//! after the other.

use crate::pictures::{is_reasonable, MOST_SIDE};

/// How many colours a picture has at once.
pub const COLOURS: usize = 1024;
/// The most dots that are painted, some of them again and again. This many take less than a tenth
/// of a second.
const MOST_WORK: u64 = 1 << 26;

/// The first colours, if a program does not say its own, in percent.
const FIRST: [[u32; 3]; 16] = [
    [0, 0, 0],
    [20, 20, 80],
    [80, 13, 13],
    [20, 80, 20],
    [80, 20, 80],
    [20, 80, 80],
    [80, 80, 20],
    [53, 53, 53],
    [26, 26, 26],
    [33, 33, 60],
    [60, 26, 26],
    [33, 60, 33],
    [60, 33, 60],
    [33, 60, 60],
    [60, 60, 33],
    [80, 80, 80],
];

/// The same six dots, next to each other.
struct Stroke {
    column: u32,
    /// The row of the first of the six.
    row: u32,
    count: u32,
    dots: u8,
    colour: [u8; 3],
}

impl Stroke {
    /// The rows that are painted.
    fn rows(&self) -> impl Iterator<Item = u32> + '_ {
        let is_painted = |dot: &u32| self.dots >> dot & 1 == 1;
        (0..6).filter(is_painted).map(|dot| self.row + dot)
    }
}

/// The strokes of a picture, in their order.
struct Strokes<'d> {
    rest: &'d [u8],
    column: u32,
    row: u32,
    repeat: u32,
    colours: Vec<[u8; 3]>,
    colour: [u8; 3],
    /// The size that the program has told, if it has.
    told: [u32; 2],
}

impl<'d> Strokes<'d> {
    fn new(data: &'d [u8]) -> Self {
        let mut colours: Vec<_> = FIRST.iter().map(|&colour| from_percent(colour)).collect();
        colours.resize(COLOURS, [0; 3]);
        Self {
            rest: data,
            column: 0,
            row: 0,
            repeat: 1,
            colour: colours[0],
            colours,
            told: [0; 2],
        }
    }

    /// Up to five numbers with semicolons between them. Those that are missing are 0.
    fn numbers(&mut self) -> [u32; 5] {
        let mut numbers = [0_u32; 5];
        let mut place = 0;
        while let Some((&byte, rest)) = self.rest.split_first() {
            match byte {
                b'0'..=b'9' => {
                    let digit = u32::from(byte - b'0');
                    if let Some(number) = numbers.get_mut(place) {
                        *number = number.saturating_mul(10).saturating_add(digit);
                    }
                }
                b';' => place += 1,
                _ => break,
            }
            self.rest = rest;
        }
        numbers
    }

    /// `#1` chooses a colour, `#1;2;100;0;0` also says how it looks.
    fn choose(&mut self) {
        let [number, kind, parts @ ..] = self.numbers();
        let Some(colour) = self.colours.get_mut(number as usize) else {
            return;
        };
        match kind {
            1 => *colour = from_hue(parts),
            2 => *colour = from_percent(parts),
            _ => {}
        }
        self.colour = *colour;
    }

    fn stroke(&mut self, dots: u8) -> Stroke {
        let column = self.column;
        let repeat = std::mem::replace(&mut self.repeat, 1);
        self.column = column.saturating_add(repeat).min(MOST_SIDE);
        Stroke {
            column,
            row: self.row,
            count: self.column - column,
            dots,
            colour: self.colour,
        }
    }

    fn obey(&mut self, byte: u8) {
        match byte {
            b'!' => self.repeat = self.numbers()[0].max(1),
            b'"' => {
                let [_, _, width, height, _] = self.numbers();
                self.told = [width.min(MOST_SIDE), height.min(MOST_SIDE)];
            }
            b'#' => self.choose(),
            b'$' => self.column = 0,
            b'-' => (self.column, self.row) = (0, self.row + 6),
            _ => {}
        }
    }
}

impl Iterator for Strokes<'_> {
    type Item = Stroke;

    fn next(&mut self) -> Option<Stroke> {
        while self.row + 6 <= MOST_SIDE {
            let (&byte, rest) = self.rest.split_first()?;
            self.rest = rest;
            if let dots @ 0..=63 = byte.wrapping_sub(b'?') {
                return Some(self.stroke(dots));
            }
            self.obey(byte);
        }
        None
    }
}

fn from_percent(parts: [u32; 3]) -> [u8; 3] {
    parts.map(|part| (part.min(100) * 255 / 100) as u8)
}

/// Hue, lightness and saturation. The hue begins at blue.
fn from_hue([hue, lightness, saturation]: [u32; 3]) -> [u8; 3] {
    let part = |value: u32| value.min(100) as f32 / 100.0;
    let (lightness, saturation) = (part(lightness), part(saturation));
    let strength = saturation * lightness.min(1.0 - lightness);
    [0.0, 8.0, 4.0].map(|turn| {
        let place = (turn + (hue % 360 + 240) as f32 / 30.0) % 12.0;
        let value = lightness - strength * (place - 3.0).min(9.0 - place).clamp(-1.0, 1.0);
        (value * 255.0).round() as u8
    })
}

/// The size of the picture. Nothing if it is empty, or too much work.
fn measured(data: &[u8]) -> Option<[u32; 2]> {
    let mut strokes = Strokes::new(data);
    let (mut size, mut work) = ([0, 0], 0);
    for stroke in strokes.by_ref() {
        let rows = stroke.rows().last();
        if let Some(last) = rows {
            size = [
                size[0].max(stroke.column + stroke.count),
                size[1].max(last + 1),
            ];
            work += u64::from(stroke.count) * 6;
        }
    }
    let size = [size[0].max(strokes.told[0]), size[1].max(strokes.told[1])];
    (work <= MOST_WORK && is_reasonable(size)).then_some(size)
}

/// Width, height, and four bytes for each dot: red, green, blue, and whether it is painted.
pub fn decoded(data: &[u8]) -> Option<([u32; 2], Vec<u8>)> {
    let size = measured(data)?;
    let width = size[0] as usize;
    let mut dots = vec![0; width * size[1] as usize * 4];
    for stroke in Strokes::new(data) {
        let [red, green, blue] = stroke.colour;
        for row in stroke.rows() {
            let start = (row as usize * width + stroke.column as usize) * 4;
            let painted = &mut dots[start..start + stroke.count as usize * 4];
            for dot in painted.chunks_exact_mut(4) {
                dot.copy_from_slice(&[red, green, blue, 255]);
            }
        }
    }
    Some((size, dots))
}
