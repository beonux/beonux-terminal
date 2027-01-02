// SPDX-License-Identifier: MIT OR Apache-2.0
//! What is drawn around the lines of a block: its upper edge, its note, and a red side if it failed.

use std::time::Duration;

use beonux_terminal::block::{Block, Stage};
use beonux_terminal::layout::Placed;
use beonux_terminal::terminal::Terminal;
use gtk::gsk::RenderNode;
use gtk::pango;
use gtk::prelude::*;

use super::frame::{at, Scene};
use super::glyphs::Fonts;
use super::paint::fill;
use super::state::{State, SIDE};
use super::View;
use crate::texts::say;

/// What a shell says of a command that the person stopped with Control and C. That is no failure.
pub const STOPPED: i32 = 130;

/// A command that is faster has no note.
const NOTED: Duration = Duration::from_millis(10);

impl State {
    /// Draws every block that can be seen, from the last one up. Says where the chosen one begins.
    pub(super) fn blocks(&self, scene: &Scene<'_>, nodes: &mut Vec<RenderNode>) -> Option<f64> {
        let starts = self.placed.iter().filter(|placed| placed.begins_block);
        let bottom = starts.fold(scene.height, |bottom, placed| {
            self.whole_block(scene, placed, bottom, nodes)
        });
        self.block_at_top(scene, bottom, nodes);
        self.top_of(scene.terminal.start(self.chosen?)?)
    }

    fn top_of(&self, line: u64) -> Option<f64> {
        let placed = self.placed.iter().find(|placed| placed.number == line)?;
        Some(placed.top)
    }

    /// Draws the block whose first line is above the window.
    fn block_at_top(&self, scene: &Scene<'_>, bottom: f32, nodes: &mut Vec<RenderNode>) {
        if let Some(first) = self.placed.last().filter(|first| !first.begins_block) {
            self.block(scene, first.number, [0.0, bottom], nodes);
        }
    }

    /// Draws a block whose first line can be seen, and says where the one above it ends.
    fn whole_block(
        &self,
        scene: &Scene<'_>,
        placed: &Placed,
        bottom: f32,
        nodes: &mut Vec<RenderNode>,
    ) -> f32 {
        let top = placed.top as f32 - self.measures().around_block as f32;
        self.block(scene, placed.number, [top, bottom], nodes);
        nodes.push(fill(&self.palette.rim, [0.0, top - 1.0, scene.width, 1.0]));
        nodes.extend(self.note(scene, placed));
        top - 1.0
    }

    /// The ground of a chosen block, and the red side of one that failed.
    fn block(
        &self,
        scene: &Scene<'_>,
        line: u64,
        [top, bottom]: [f32; 2],
        nodes: &mut Vec<RenderNode>,
    ) {
        let Some(block) = scene.block_of(line) else {
            return;
        };
        if self.chosen == Some(block.number) {
            nodes.push(fill(
                &self.palette.card,
                [0.0, top, scene.width, bottom - top],
            ));
        }
        if has_failed(block) {
            nodes.push(fill(&self.palette.failed, [0.0, top, 3.0, bottom - top]));
        }
    }

    /// How long a command took and whether it failed, at the right of its first line. A long
    /// command needs the room itself.
    fn note(&self, scene: &Scene<'_>, placed: &Placed) -> Option<RenderNode> {
        let block = scene.block_of(placed.number)?;
        let Stage::Ended { exit, time } = block.stage else {
            return None;
        };
        let fonts = self.fonts.as_ref()?;
        let text = words(exit, time)?;
        let layout = small_text(fonts, &text);
        let (width, height) = layout.pixel_size();
        // The button of a chosen block stands at the right.
        let room = if self.chosen == Some(block.number) {
            34.0
        } else {
            0.0
        };
        let left = scene.width - SIDE as f32 - width as f32 - room;
        let line = scene.terminal.screen().line(placed.number)?;
        let used: u32 = line.runs.iter().map(|run| run.columns).sum();
        if SIDE as f32 + used as f32 * fonts.width + 13.0 > left {
            return None;
        }
        let colour = if has_failed(block) {
            &self.palette.failed
        } else {
            &self.palette.quiet
        };
        let snapshot = gtk::Snapshot::new();
        snapshot.append_layout(&layout, colour);
        let top = placed.top as f32 + (fonts.height - height as f32) / 2.0;
        Some(at(snapshot.to_node()?, left.round(), top.round()))
    }
}

impl View {
    /// What the note of a block says, and whether its command failed. Nothing for a command that
    /// has not ended, or was fast and went well.
    #[must_use]
    pub fn note(&self, block: u32) -> Option<(String, bool)> {
        let note = |terminal: &Terminal| {
            let block = terminal.blocks().numbered(block)?;
            let Stage::Ended { exit, time } = block.stage else {
                return None;
            };
            Some((words(exit, time)?, has_failed(block)))
        };
        self.with_terminal(note).flatten()
    }
}

impl Scene<'_> {
    fn block_of(&self, line: u64) -> Option<&Block> {
        self.terminal
            .blocks()
            .numbered(self.terminal.block_at(line)?)
    }
}

/// What the note says, or nothing for a command that was fast and went well.
pub fn words(exit: Option<i32>, time: Duration) -> Option<String> {
    let is_noted = time >= NOTED;
    match exit.filter(|&exit| exit != 0) {
        Some(STOPPED) if is_noted => Some(say(&format!("Stopped after {}", lasted(time)))),
        Some(STOPPED) => Some(say("Stopped")),
        Some(exit) if is_noted => {
            Some(say(&format!("Failed after {} (code {exit})", lasted(time))))
        }
        Some(exit) => Some(say(&format!("Failed (code {exit})"))),
        None => is_noted.then(|| lasted(time)),
    }
}

fn small_text(fonts: &Fonts, text: &str) -> pango::Layout {
    let layout = pango::Layout::new(fonts.context());
    layout.set_text(text);
    let mut font =
        pango::FontDescription::from_string("Beonux Sans Caption, Beonux Sans, sans-serif");
    font.set_absolute_size(11.0 * fonts.growth * f64::from(pango::SCALE));
    layout.set_font_description(Some(&font));
    let even = pango::AttrList::new();
    even.insert(pango::AttrFontFeatures::new("tnum"));
    layout.set_attributes(Some(&even));
    layout
}

/// Whether the command ended with a fault, and no person stopped it.
pub fn has_failed(block: &Block) -> bool {
    matches!(block.stage, Stage::Ended { exit: Some(exit), .. } if exit != 0 && exit != STOPPED)
}

/// How long a command ran, as the person writes numbers.
pub fn lasted(time: Duration) -> String {
    let seconds = time.as_secs();
    match seconds {
        0..10 => say(&format!("{:.2} s", time.as_secs_f64())),
        10..60 => say(&format!("{:.1} s", time.as_secs_f64())),
        60..3600 => format!("{} min {} s", seconds / 60, seconds % 60),
        _ => format!("{} h {} min", seconds / 3600, seconds % 3600 / 60),
    }
}
