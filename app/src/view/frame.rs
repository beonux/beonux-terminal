// SPDX-License-Identifier: MIT OR Apache-2.0
//! Makes the picture of a view.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use beonux_terminal::colours::Name;
use beonux_terminal::layout::{Placed, Position};
use beonux_terminal::terminal::Terminal;
use gtk::gdk::RGBA;
use gtk::graphene::{Point, Rect};
use gtk::gsk::{self, RenderNode};
use gtk::prelude::*;

use super::glyphs::Fonts;
use super::paint::{fill, line, together, Drawn};
use super::state::{State, SIDE};
use crate::theme::drawn;

/// How long a program may leave a picture unfinished.
const PATIENCE: Duration = Duration::from_millis(150);

/// The size of the picture and the terminal it shows.
pub(super) struct Scene<'a> {
    pub terminal: &'a Terminal,
    pub width: f32,
    pub height: f32,
    pub has_focus: bool,
}

impl Scene<'_> {
    /// A line and its stamp: as it was drawn for the last picture, or anew if it has changed.
    fn drawn_line(
        &self,
        number: u64,
        old: Option<(u64, Drawn)>,
        fonts: &Fonts,
    ) -> Option<(u64, Drawn)> {
        let screen = self.terminal.screen();
        let stamp = screen.stamp(number)?;
        old.filter(|&(old, _)| old == stamp).or_else(|| {
            let text = screen.line(number)?;
            Some((stamp, line(&text, fonts, self.terminal.colours(), None)))
        })
    }
}

/// Moves a node.
pub(super) fn at(node: impl AsRef<RenderNode>, x: f32, y: f32) -> RenderNode {
    let place = gsk::Transform::new().translate(&Point::new(x, y));
    gsk::TransformNode::new(node.as_ref(), Some(&place)).upcast()
}

fn cut(node: &RenderNode, [left, top, width, height]: [f32; 4]) -> RenderNode {
    gsk::ClipNode::new(node, &Rect::new(left, top, width, height)).upcast()
}

impl State {
    /// Makes the picture anew, and says where the chosen block begins. Nothing if the program
    /// has not finished its own picture.
    pub fn frame(&mut self, width: f64, height: f64, has_focus: bool) -> Option<Option<f64>> {
        let Some(session) = self.session.take() else {
            return Some(None);
        };
        let mut terminal = session.look();
        let is_ready = self.is_ready(&terminal);
        let mut chosen = None;
        if is_ready {
            terminal.screen_mut().stamp_changes();
            self.renew(&terminal);
            let scene = Scene {
                terminal: &terminal,
                width: width as f32,
                height: height as f32,
                has_focus,
            };
            self.placed = self.place(&terminal, height);
            chosen = self.draw(&scene);
        }
        drop(terminal);
        self.session = Some(session);
        is_ready.then_some(chosen)
    }

    fn is_ready(&mut self, terminal: &Terminal) -> bool {
        if !terminal.modes().is_drawing {
            self.drawing_since = None;
            return true;
        }
        self.drawing_since
            .get_or_insert_with(Instant::now)
            .elapsed()
            > PATIENCE
    }

    /// Forgets lines that look different in other colours or on another screen.
    fn renew(&mut self, terminal: &Terminal) {
        let is_alternate = terminal.is_alternate();
        if self.colours.as_ref() != Some(terminal.colours()) || self.was_alternate != is_alternate {
            self.forget();
            self.colours = Some(terminal.colours().clone());
        }
        if self.was_alternate != is_alternate {
            self.selection = None;
            self.was_alternate = is_alternate;
        }
    }

    fn place(&self, terminal: &Terminal, height: f64) -> Vec<Placed> {
        let measures = self.measures();
        if !terminal.is_alternate() {
            let mut lines = measures.place(terminal.screen(), self.position, height);
            // Under the title of a card half of a line would look like a fault. Only who rolls through
            // the lines sees parts of them.
            let is_at_the_end = self.position == Position::default();
            lines.retain(|line| !is_at_the_end || line.top >= 0.0);
            return lines;
        }
        let numbers = terminal.screen().numbers();
        let above = (height - measures.line * f64::from(self.size.rows)) / 2.0;
        let place = |(row, number)| Placed {
            number,
            top: above + measures.line * row as f64,
            begins_block: false,
        };
        let mut lines: Vec<Placed> = numbers.enumerate().map(place).collect();
        lines.reverse();
        lines
    }

    fn draw(&mut self, scene: &Scene<'_>) -> Option<f64> {
        let mut nodes = Vec::new();
        let all = [0.0, 0.0, scene.width, scene.height];
        if self.palette.theme.ground != scene.terminal.colours().named(Name::Ground) {
            let ground = scene.terminal.colours().named(Name::Ground);
            nodes.push(fill(&drawn(ground), all));
        }
        let mut chosen = None;
        if !scene.terminal.is_alternate() {
            chosen = self.blocks(scene, &mut nodes);
        }
        let pictures = self.pictures(scene);
        self.lines(scene, pictures.behind, &mut nodes);
        nodes.extend(pictures.before);
        self.cursor(scene, &mut nodes);
        self.picture = together(&nodes).map(|node| cut(&node, all));
        chosen
    }

    /// Draws the grounds of all lines, then what lies behind the text, then the text.
    fn lines(&mut self, scene: &Scene<'_>, behind: Vec<RenderNode>, nodes: &mut Vec<RenderNode>) {
        let Some(fonts) = &self.fonts else { return };
        let mut kept = HashMap::with_capacity(self.placed.len());
        let mut texts = Vec::with_capacity(self.placed.len());
        for placed in &self.placed {
            let old = self.lines.remove(&placed.number);
            let Some((stamp, made)) = scene.drawn_line(placed.number, old, fonts) else {
                continue;
            };
            let top = placed.top as f32;
            nodes.extend(made.grounds.iter().map(|node| at(node, SIDE as f32, top)));
            texts.extend(made.text.iter().map(|node| at(node, SIDE as f32, top)));
            kept.insert(placed.number, (stamp, made));
        }
        nodes.extend(behind);
        nodes.append(&mut texts);
        for placed in self.placed.iter().filter(|_| self.selection.is_some()) {
            nodes.extend(self.marked(scene, placed, fonts));
        }
        self.lines = kept;
    }

    /// Marked text, drawn over the usual one.
    fn marked(&self, scene: &Scene<'_>, placed: &Placed, fonts: &Fonts) -> Option<RenderNode> {
        let text = scene.terminal.screen().line(placed.number)?;
        let columns = self.selection?.columns(placed.number, &text)?;
        let used: u32 = text.runs.iter().map(|run| run.columns).sum();
        // The end of a line that goes on is marked with one blank.
        let end = columns
            .end
            .min(used as usize + usize::from(columns.end == usize::MAX));
        let count = end.checked_sub(columns.start).filter(|&count| count > 0)?;
        let area = [
            columns.start as f32 * fonts.width,
            0.0,
            count as f32 * fonts.width,
            fonts.height,
        ];
        let node = self.over(
            &text,
            scene,
            area,
            &self.palette.marked,
            self.palette.marked_text,
        )?;
        Some(at(node, SIDE as f32, placed.top as f32))
    }

    /// A part of a line on another ground, in one colour.
    pub(super) fn over(
        &self,
        text: &beonux_terminal::line::Line,
        scene: &Scene<'_>,
        area: [f32; 4],
        ground: &RGBA,
        letters: RGBA,
    ) -> Option<RenderNode> {
        let fonts = self.fonts.as_ref()?;
        let Drawn { text, .. } = line(text, fonts, scene.terminal.colours(), Some(letters));
        let text = text.map(|text| cut(&text, area));
        let nodes: Vec<RenderNode> = std::iter::once(fill(ground, area)).chain(text).collect();
        together(&nodes)
    }
}
