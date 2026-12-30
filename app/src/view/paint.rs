// SPDX-License-Identifier: MIT OR Apache-2.0
//! One line of text as GTK draws it.

use beonux_terminal::colours::{contrast, readable, Colours, Exact, Name};
use beonux_terminal::line::{Line, Run};
use beonux_terminal::shapes::{shape, Shape};
use beonux_terminal::style::{attribute, Colour, Kind, Style, Underline};
use beonux_terminal::width::width;
use gtk::gdk::RGBA;
use gtk::graphene::{Point, Rect};
use gtk::gsk::{self, RenderNode};
use gtk::prelude::*;

use super::glyphs::{Fonts, Piece};
use crate::theme::drawn;

/// What a line looks like, from its left and top. It is kept until the line changes.
#[derive(Clone, Debug)]
pub struct Drawn {
    /// What is behind the letters.
    pub grounds: Option<RenderNode>,
    /// The letters, and lines through and below them.
    pub text: Option<RenderNode>,
}

/// Puts nodes together, if there are any.
#[must_use]
pub fn together(nodes: &[RenderNode]) -> Option<RenderNode> {
    match nodes {
        [] => None,
        [one] => Some(one.clone()),
        _ => Some(gsk::ContainerNode::new(nodes).upcast()),
    }
}

/// A rectangle of one colour.
#[must_use]
pub fn fill(colour: &RGBA, [left, top, width, height]: [f32; 4]) -> RenderNode {
    gsk::ColorNode::new(colour, &Rect::new(left, top, width, height)).upcast()
}

struct Painter<'a> {
    fonts: &'a Fonts,
    colours: &'a Colours,
    /// The colour of all letters, where they lie on another ground.
    only: Option<RGBA>,
    grounds: Vec<RenderNode>,
    text: Vec<RenderNode>,
}

/// Draws a line. `only` is one colour for all letters.
#[must_use]
pub fn line(line: &Line, fonts: &Fonts, colours: &Colours, only: Option<RGBA>) -> Drawn {
    let mut painter = Painter {
        fonts,
        colours,
        only,
        grounds: Vec::new(),
        text: Vec::new(),
    };
    let (mut column, mut byte) = (0, 0);
    for run in &line.runs {
        let end = byte + run.bytes as usize;
        painter.run(run, &line.text[byte..end], column);
        column += run.columns as usize;
        byte = end;
    }
    Drawn {
        grounds: together(&painter.grounds),
        text: together(&painter.text),
    }
}

impl Painter<'_> {
    fn run(&mut self, run: &Run, text: &str, column: usize) {
        let style = &run.style;
        let (letters, ground) = self.pair(style, is_picture(text));
        let left = column as f32 * self.fonts.width;
        let width = run.columns as f32 * self.fonts.width;
        if let Some(ground) = ground {
            self.grounds
                .push(fill(&ground, [left, 0.0, width, self.fonts.height]));
        }
        if style.has(attribute::HIDDEN) {
            return;
        }
        let colour = self.only.unwrap_or(letters);
        self.letters(text, style, column, &colour);
        self.lines(style, left, width, &colour);
    }

    /// The colour of the letters, and that of the ground if it is not the usual one.
    fn pair(&self, style: &Style, is_picture: bool) -> (RGBA, Option<RGBA>) {
        let text = drawn(self.letters_on(style, is_picture));
        let ground = drawn(self.colours.exact(style.ground, Name::Ground));
        let is_inverse = style.has(attribute::INVERSE);
        let (text, ground) = if is_inverse {
            (ground, text)
        } else {
            (text, ground)
        };
        let is_seen = is_inverse || style.ground != Colour::USUAL;
        let text = if style.has(attribute::FAINT) {
            mixed(&text, &ground)
        } else {
            text
        };
        (text, is_seen.then_some(ground))
    }

    /// The colour of the letters, which can always be read on a colour of the theme. A program that
    /// names such a colour cannot know how dark it is. Where it has chosen both exactly, they stay.
    fn letters_on(&self, style: &Style, is_picture: bool) -> Exact {
        let text = self.colours.exact(style.text, Name::Text);
        if is_picture || (style.text, style.ground) == (Colour::USUAL, Colour::USUAL) {
            return text;
        }
        let ground = self.colours.exact(style.ground, Name::Ground);
        match style.ground.kind() {
            Kind::Usual | Kind::Numbered(0..=15) => readable(text, ground, self.best_on(ground)),
            _ if style.text == Colour::USUAL => self.best_on(ground),
            _ => text,
        }
    }

    /// The colour of usual text or that of the page, whichever can be read better here.
    fn best_on(&self, ground: Exact) -> Exact {
        let (text, page) = (
            self.colours.named(Name::Text),
            self.colours.named(Name::Ground),
        );
        if contrast(page, ground) > contrast(text, ground) {
            page
        } else {
            text
        }
    }

    fn letters(&mut self, text: &str, style: &Style, mut column: usize, colour: &RGBA) {
        let mut rest = text;
        while !rest.is_empty() {
            let plain = plain_part(rest);
            if plain > 0 {
                self.plain(&rest[..plain], style, column, colour);
                column += plain;
                rest = &rest[plain..];
                continue;
            }
            let end = letter(rest);
            let character = rest.chars().next().unwrap_or(' ');
            self.other(&rest[..end], character, style, column, colour);
            column += width(character);
            rest = &rest[end..];
        }
    }

    fn plain(&mut self, text: &str, style: &Style, column: usize, colour: &RGBA) {
        // Blanks at the start and the end need no letters.
        let start = text.len() - text.trim_start_matches(' ').len();
        let text = text.trim_matches(' ');
        if text.is_empty() {
            return;
        }
        if let Some(piece) = self.fonts.plain(text, style) {
            self.piece(&piece, column + start, 0.0, colour);
            return;
        }
        for (at, letter) in text.char_indices() {
            for piece in self.fonts.other(letter.encode_utf8(&mut [0; 4]), style) {
                self.piece(&piece, column + start + at, 0.0, colour);
            }
        }
    }

    fn other(
        &mut self,
        letter: &str,
        character: char,
        style: &Style,
        column: usize,
        colour: &RGBA,
    ) {
        let size = [self.fonts.width, self.fonts.height];
        if let Some(shape) = shape(character, size, self.fonts.pixel) {
            self.shape(shape, column, colour);
            return;
        }
        let mut right = 0.0;
        for piece in self.fonts.other(letter, style) {
            self.piece(&piece, column, right, colour);
            right += piece.1.width() as f32 / gtk::pango::SCALE as f32;
        }
    }

    fn piece(&mut self, (font, glyphs): &Piece, column: usize, right: f32, colour: &RGBA) {
        let point = Point::new(
            column as f32 * self.fonts.width + right,
            self.fonts.baseline,
        );
        self.text
            .extend(gsk::TextNode::new(font, glyphs, colour, &point).map(|node| node.upcast()));
    }

    fn shape(&mut self, shape: Shape, column: usize, colour: &RGBA) {
        let left = column as f32 * self.fonts.width;
        match shape {
            Shape::Rectangles(rectangles, strength) => {
                let mut colour = *colour;
                colour.set_alpha(colour.alpha() * strength);
                let nodes = rectangles
                    .into_iter()
                    .map(|[x, y, width, height]| fill(&colour, [left + x, y, width, height]));
                self.text.extend(nodes);
            }
            Shape::Corners(corners) => {
                let path = gsk::PathBuilder::new();
                corners.first().inspect(|[x, y]| path.move_to(left + x, *y));
                corners
                    .iter()
                    .skip(1)
                    .for_each(|[x, y]| path.line_to(left + x, *y));
                path.close();
                let ground = self.cell(left, colour);
                let node = gsk::FillNode::new(&ground, &path.to_path(), gsk::FillRule::Winding);
                self.text.push(node.upcast());
            }
            Shape::Bend(points, thickness) => {
                let path = self.bend(left, points);
                let ground = self.cell(left, colour);
                let stroke = gsk::Stroke::new(thickness);
                self.text
                    .push(gsk::StrokeNode::new(&ground, &path, &stroke).upcast());
            }
        }
    }

    /// A whole cell of one colour, from which a shape is cut.
    fn cell(&self, left: f32, colour: &RGBA) -> RenderNode {
        fill(colour, [left, 0.0, self.fonts.width, self.fonts.height])
    }

    fn bend(&self, left: f32, [start, middle, end]: [[f32; 2]; 3]) -> gsk::Path {
        let path = gsk::PathBuilder::new();
        let radius = self.fonts.width / 2.0;
        let near = |from: f32, to: f32| from + (to - from).clamp(-radius, radius);
        path.move_to(left + start[0], start[1]);
        path.line_to(left + near(middle[0], start[0]), middle[1]);
        let turn = near(middle[1], end[1]);
        path.quad_to(left + middle[0], middle[1], left + middle[0], turn);
        path.line_to(left + end[0], end[1]);
        path.to_path()
    }

    /// The lines below and through the letters.
    fn lines(&mut self, style: &Style, left: f32, width: f32, colour: &RGBA) {
        let pixel = self.fonts.pixel.max(1.0);
        if style.has(attribute::STRUCK) {
            let middle = (self.fonts.baseline * 0.7).round();
            self.text.push(fill(colour, [left, middle, width, pixel]));
        }
        let own = match style.line {
            Colour::USUAL => *colour,
            line => drawn(self.colours.exact(line, Name::Text)),
        };
        let own = self.only.unwrap_or(own);
        let top = self.fonts.baseline + 2.0;
        let parts = underline(style.underline, width);
        self.text.extend(
            parts
                .into_iter()
                .map(|[x, y, width]| fill(&own, [left + x, top + y, width, pixel])),
        );
    }
}

/// Whether this is drawn with whole blocks, or with the signs of prompts that touch the next ground.
/// Their exact colour matters, and nobody has to read them.
fn is_picture(text: &str) -> bool {
    let is_part = |sign| matches!(sign, '\u{2580}'..='\u{259F}' | '\u{E0B0}'..='\u{E0BF}' | ' ');
    text.chars().all(is_part)
}

/// The parts of a line below letters of this width: left, top and width of each.
fn underline(kind: Underline, width: f32) -> Vec<[f32; 3]> {
    let every = |step: f32, long: f32| {
        (0..(width / step) as usize)
            .map(move |at| [at as f32 * step, 0.0, long])
            .collect()
    };
    match kind {
        Underline::None => Vec::new(),
        Underline::Single => vec![[0.0, 0.0, width]],
        Underline::Double => vec![[0.0, 0.0, width], [0.0, 2.0, width]],
        Underline::Dotted => every(3.0, 1.0),
        Underline::Dashed => every(5.0, 3.0),
        Underline::Curly => {
            let parts: Vec<[f32; 3]> = every(2.0, 2.0);
            let heights = [0.0, 1.0, 2.0, 1.0].into_iter().cycle();
            parts
                .into_iter()
                .zip(heights)
                .map(|([x, _, long], y)| [x, y, long])
                .collect()
        }
    }
}

/// Three fifths of the way from the ground to the letters.
fn mixed(text: &RGBA, ground: &RGBA) -> RGBA {
    let mix = |text: f32, ground: f32| ground + (text - ground) * 0.6;
    RGBA::new(
        mix(text.red(), ground.red()),
        mix(text.green(), ground.green()),
        mix(text.blue(), ground.blue()),
        1.0,
    )
}

/// How many letters are plain ASCII, without a mark on the last one.
fn plain_part(text: &str) -> usize {
    let plain = text.bytes().take_while(u8::is_ascii).count();
    let has_mark = text[plain..]
        .chars()
        .next()
        .is_some_and(|next| width(next) == 0);
    plain - usize::from(has_mark && plain > 0)
}

/// The length of the first letter with its marks.
fn letter(text: &str) -> usize {
    let next = text
        .char_indices()
        .skip(1)
        .find(|&(_, character)| width(character) > 0);
    next.map_or(text.len(), |(at, _)| at)
}
