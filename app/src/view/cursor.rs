// SPDX-License-Identifier: MIT OR Apache-2.0
//! The cursor, and what an input method has not finished.

use beonux_terminal::colours::Name;
use beonux_terminal::line::{Line, Marks, Run};
use beonux_terminal::style::{Style, Underline};
use beonux_terminal::terminal::Shape;
use beonux_terminal::width::width;
use gtk::graphene::Rect;
use gtk::gsk::{self, RenderNode};
use gtk::prelude::*;

use super::frame::{at, Scene};
use super::glyphs::Fonts;
use super::paint::{fill, line, together};
use super::state::{State, SIDE};
use crate::theme::drawn;

impl State {
    pub(super) fn cursor(&mut self, scene: &Scene<'_>, nodes: &mut Vec<RenderNode>) {
        let place = scene.terminal.screen().cursor();
        let number = scene.terminal.screen().top() + place.row as u64;
        let line = self.placed.iter().find(|placed| placed.number == number);
        let (Some(placed), Some(fonts)) = (line, &self.fonts) else {
            return;
        };
        let (left, top) = (
            SIDE as f32 + place.column as f32 * fonts.width,
            placed.top as f32,
        );
        let [x, y, width, height] = [left, top, fonts.width, fonts.height].map(|part| part as i32);
        self.cursor = Some(gtk::gdk::Rectangle::new(x, y, width, height));
        if !self.unfinished.is_empty() {
            nodes.extend(self.unfinished_text(fonts, scene, left, top));
        } else if scene.terminal.modes().shows_cursor {
            // As high as the letters, not as the line.
            let part = |of: f32| (fonts.height * of / 21.0).round();
            let area = [left, top + part(2.0), fonts.width, part(17.0)];
            nodes.extend(self.shaped_cursor(scene, number, area));
        }
    }

    fn shaped_cursor(&self, scene: &Scene<'_>, number: u64, area: [f32; 4]) -> Option<RenderNode> {
        let colours = scene.terminal.colours();
        let colour = drawn(colours.named(Name::Cursor));
        let [left, top, width, height] = area;
        if !scene.has_focus {
            let edge = Rect::new(left, top, width, height);
            let edge = gsk::RoundedRect::from_rect(edge, 0.0);
            let pixel = self.fonts.as_ref()?.pixel.max(1.0);
            return Some(gsk::BorderNode::new(&edge, &[pixel; 4], &[colour; 4]).upcast());
        }
        match scene.terminal.cursor_look().0 {
            Shape::Block => {
                let placed = self
                    .placed
                    .iter()
                    .find(|placed| placed.number == number)?
                    .top as f32;
                let text = scene.terminal.screen().line(number)?;
                let area = [left - SIDE as f32, top - placed, width, height];
                let node = self.over(
                    &text,
                    scene,
                    area,
                    &colour,
                    drawn(colours.named(Name::Ground)),
                )?;
                Some(at(node, SIDE as f32, placed))
            }
            Shape::Underline => Some(fill(&colour, [left, top + height - 2.0, width, 2.0])),
            Shape::Bar => Some(fill(&colour, [left, top, 2.0, height])),
        }
    }

    /// What an input method has not finished, such as an accent that waits for its letter.
    fn unfinished_text(
        &self,
        fonts: &Fonts,
        scene: &Scene<'_>,
        left: f32,
        top: f32,
    ) -> Option<RenderNode> {
        let colours = scene.terminal.colours();
        let style = Style {
            underline: Underline::Single,
            ..Default::default()
        };
        let columns: usize = self.unfinished.chars().map(width).sum();
        let text = Line {
            text: self.unfinished.as_str().into(),
            runs: Box::new([Run {
                style,
                columns: columns as u32,
                bytes: self.unfinished.len() as u32,
            }]),
            is_wrapped: false,
            marks: Marks::default(),
            stamp: 0,
        };
        let ground = drawn(colours.named(Name::Ground));
        let area = [left, top, columns as f32 * fonts.width, fonts.height];
        let letters = line(&text, fonts, colours, None).text?;
        together(&[fill(&ground, area), at(letters, left, top)])
    }
}
