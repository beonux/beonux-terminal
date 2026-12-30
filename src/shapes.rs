// SPDX-License-Identifier: MIT OR Apache-2.0
//! Characters that are drawn and not written, so that they meet the next cell without a gap: the
//! lines of boxes, blocks, and the pointed ends that some prompts use. The sign of a terminal is here
//! too, as only fonts for programmers have it.

mod table;

use table::ARMS;

/// A rectangle in pixels: left, top, width and height.
pub type Rectangle = [f32; 4];

/// What to draw for a character.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    /// Filled rectangles, with this much of the colour of the text, from 0 to 1.
    Rectangles(Vec<Rectangle>, f32),
    /// A filled shape with these corners.
    Corners(Vec<[f32; 2]>),
    /// A line from the middle of one side to that of another, round the middle of the cell. Its
    /// start, the point it bends to, its end, and how thick it is.
    Bend([[f32; 2]; 3], f32),
    /// Lines of this thickness, each through these points.
    Strokes(Vec<Vec<[f32; 2]>>, f32),
}

/// A window with a prompt, as in the fonts of programmers. It is drawn over the blank after it too.
pub const SIGN: char = '\u{F489}';

/// The shape of a character in a cell of this width and height, if it is one that is drawn.
/// `pixel` is the thickness of a thin line.
#[must_use]
pub fn shape(character: char, size: [f32; 2], pixel: f32) -> Option<Shape> {
    match character as u32 {
        0x256D..=0x2570 => Some(bend(character, size, pixel)),
        code @ 0x2500..=0x257F => lines(ARMS[code as usize - 0x2500], size, pixel),
        code @ 0x2580..=0x259F => Some(block(code, size)),
        code @ (0xE0B0 | 0xE0B2) => Some(point(code == 0xE0B0, size)),
        0xF489 => Some(sign(size, pixel)),
        _ => None,
    }
}

/// The start of the middle line of this thickness, on whole pixels.
fn middle(length: f32, thickness: f32, pixel: f32) -> f32 {
    ((length - thickness) / 2.0 / pixel).floor() * pixel
}

fn bend(character: char, [width, height]: [f32; 2], pixel: f32) -> Shape {
    let centre = [
        middle(width, pixel, pixel) + pixel / 2.0,
        middle(height, pixel, pixel) + pixel / 2.0,
    ];
    let (x, y) = match character {
        '╭' => (width, height),
        '╮' => (0.0, height),
        '╯' => (0.0, 0.0),
        _ => (width, 0.0),
    };
    Shape::Bend([[x, centre[1]], centre, [centre[0], y]], pixel)
}

/// The sign in a cell of this size, about as high as a capital letter.
fn sign([width, height]: [f32; 2], pixel: f32) -> Shape {
    let thickness = (height / 16.0 / pixel).round().max(1.0) * pixel;
    let [top, bottom] = [height * 0.24, height * 0.76];
    // The root of the golden ratio leaves a little room before the next letter.
    let left = thickness;
    let right = (left + (bottom - top) * 1.272).min(width - thickness);
    let at = |x: f32, y: f32| [left + (right - left) * x, top + (bottom - top) * y];
    let frame = vec![
        at(0.0, 0.0),
        at(1.0, 0.0),
        at(1.0, 1.0),
        at(0.0, 1.0),
        at(0.0, 0.0),
    ];
    let prompt = vec![at(0.22, 0.26), at(0.44, 0.5), at(0.22, 0.74)];
    let line = vec![at(0.54, 0.74), at(0.8, 0.74)];
    Shape::Strokes(vec![frame, prompt, line], thickness)
}

fn point(is_right: bool, [width, height]: [f32; 2]) -> Shape {
    let (flat, tip) = if is_right { (0.0, width) } else { (width, 0.0) };
    Shape::Corners(vec![[flat, 0.0], [tip, height / 2.0], [flat, height]])
}

fn lines(arms: [u8; 4], size: [f32; 2], pixel: f32) -> Option<Shape> {
    if arms == [0; 4] {
        return None;
    }
    let [left, right, up, down] = arms;
    let flat = [(left, true), (right, false)]
        .into_iter()
        .flat_map(|(arm, is_first)| {
            Arm {
                arm,
                is_first,
                across: [up, down],
                length: size[0],
                breadth: size[1],
                pixel,
            }
            .lines()
        });
    let steep = [(up, true), (down, false)]
        .into_iter()
        .flat_map(|(arm, is_first)| {
            Arm {
                arm,
                is_first,
                across: [left, right],
                length: size[1],
                breadth: size[0],
                pixel,
            }
            .lines()
        });
    let turned = steep.map(|[x, y, width, height]| [y, x, height, width]);
    Some(Shape::Rectangles(flat.chain(turned).collect(), 1.0))
}

/// The line from one edge of the cell to its middle, as if it were flat.
#[derive(Clone, Copy)]
struct Arm {
    arm: u8,
    /// Whether it begins at the left, or ends at the right.
    is_first: bool,
    /// The lines that cross it, above and below.
    across: [u8; 2],
    length: f32,
    breadth: f32,
    pixel: f32,
}

impl Arm {
    fn lines(self) -> impl Iterator<Item = Rectangle> {
        strokes(self.arm).map(move |(offset, thickness)| {
            let thickness = thickness * self.pixel;
            let top = middle(self.breadth, thickness, self.pixel) + offset * self.pixel;
            let [start, end] = self.ends(offset);
            [start, top, end - start, thickness]
        })
    }

    /// Where the line at this offset begins and ends.
    fn ends(self, offset: f32) -> [f32; 2] {
        let thickness = if self.across.contains(&2) { 2.0 } else { 1.0 } * self.pixel;
        let near = middle(self.length, thickness, self.pixel);
        let reach = reach(self.arm, offset, self.across) * self.pixel;
        if self.is_first {
            [0.0, near + thickness - reach]
        } else {
            [near + reach, self.length]
        }
    }
}

/// The lines of an arm: how far each is from the middle, and how thick, in thin lines.
fn strokes(arm: u8) -> impl Iterator<Item = (f32, f32)> {
    let strokes: &[(f32, f32)] = match arm {
        0 => &[],
        3 => &[(-1.0, 1.0), (1.0, 1.0)],
        2 => &[(0.0, 2.0)],
        _ => &[(0.0, 1.0)],
    };
    strokes.iter().copied()
}

/// How far from the middle a line begins, so that double lines make clean corners: it stops at
/// the nearer line on its own side, and goes on to the farther one if it is the outer line.
fn reach(arm: u8, offset: f32, across: [u8; 2]) -> f32 {
    let own = usize::from(offset > 0.0);
    match (arm == 3, across[own] == 3, across[1 - own] == 3) {
        (true, true, _) => 1.0,
        (true, false, true) => -1.0,
        (false, true, true) => 1.0,
        (false, true, false) | (false, false, true) => -1.0,
        _ => 0.0,
    }
}

fn block(code: u32, [width, height]: [f32; 2]) -> Shape {
    let all = [0.0, 0.0, width, height];
    let (wide, tall) = (width / 8.0, height / 8.0);
    let one = |rectangle| Shape::Rectangles(vec![rectangle], 1.0);
    let part = code - 0x2580;
    let count = part as f32;
    match part {
        0 => one([0.0, 0.0, width, 4.0 * tall]),
        1..=8 => one([0.0, height - count * tall, width, count * tall]),
        9..=0xF => one([0.0, 0.0, (16.0 - count) * wide, height]),
        0x11..=0x13 => Shape::Rectangles(vec![all], (count - 16.0) / 4.0),
        0x16.. => Shape::Rectangles(quarters(part - 0x16, 4.0 * wide, 4.0 * tall), 1.0),
        _ => one(edge(part, [width, height])),
    }
}

/// U+2590, the right half, and the eighths at the top and the right.
fn edge(part: u32, [width, height]: [f32; 2]) -> Rectangle {
    match part {
        0x10 => [width / 2.0, 0.0, width / 2.0, height],
        0x14 => [0.0, 0.0, width, height / 8.0],
        _ => [width * 7.0 / 8.0, 0.0, width / 8.0, height],
    }
}

/// U+2596 to U+259F: which quarters of the cell are filled.
fn quarters(number: u32, width: f32, height: f32) -> Vec<Rectangle> {
    // Bits: top left, top right, bottom left, bottom right.
    const FILLED: [u8; 10] = [4, 8, 1, 13, 9, 7, 11, 2, 6, 14];
    let filled = FILLED[number as usize];
    let quarter = |at: u8| {
        [
            f32::from(at % 2) * width,
            f32::from(at / 2) * height,
            width,
            height,
        ]
    };
    (0..4)
        .filter(|at| filled & 1 << at != 0)
        .map(quarter)
        .collect()
}
