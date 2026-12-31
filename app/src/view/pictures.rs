// SPDX-License-Identifier: MIT OR Apache-2.0
//! Draws the pictures that programs have sent.

use std::ops::Range;

use beonux_terminal::layout::Placed;
use beonux_terminal::line::COVERED;
use beonux_terminal::pictures::{Bytes, Format, Picture};
use beonux_terminal::terminal::Shown;
use beonux_terminal::width::width;
use gtk::graphene::Rect;
use gtk::gsk::{self, RenderNode};
use gtk::prelude::*;
use gtk::{gdk, gio, glib};

use super::frame::Scene;
use super::paint::together;
use super::state::{State, SIDE};
use super::View;

/// A file with so many pixels is read in 2 or 3 milliseconds. A larger one is read beside the window.
const SMALL: u32 = 1 << 18;

/// A picture that is not ready for the graphics chip yet, and its number.
pub type Wanted = (u64, Picture);

/// Pictures behind the text, and those before it.
#[derive(Default)]
pub(super) struct Layers {
    pub behind: Vec<RenderNode>,
    pub before: Vec<RenderNode>,
}

/// Makes the picture ready to be drawn. Nothing if its bytes are damaged.
fn read(picture: &Picture) -> Option<gdk::Texture> {
    let bytes = if picture.is_packed {
        unpack(picture)?
    } else {
        glib::Bytes::from_owned(picture.bytes.clone())
    };
    let format = match picture.format {
        Format::Png => return gdk::Texture::from_bytes(&bytes).ok(),
        Format::Rgb => gdk::MemoryFormat::R8g8b8,
        Format::Rgba => gdk::MemoryFormat::R8g8b8a8,
    };
    let [width, height] = picture.size;
    let line = width as usize * picture.format.depth()?;
    let texture = gdk::MemoryTexture::new(width as i32, height as i32, format, &bytes, line);
    Some(texture.upcast())
}

/// Takes as many bytes out as the pixels need, whatever else is packed there.
fn unpack(picture: &Picture) -> Option<glib::Bytes> {
    let [width, height] = picture.size.map(|side| side as usize);
    let whole = width * height * picture.format.depth()?;
    let packed = glib::Bytes::from_owned::<Bytes>(picture.bytes.clone());
    let packed = gio::MemoryInputStream::from_bytes(&packed);
    let zlib = gio::ZlibDecompressor::new(gio::ZlibCompressorFormat::Zlib);
    let stream = gio::ConverterInputStream::new(&packed, &zlib);
    let mut bytes = vec![0; whole];
    let (length, fault) = stream.read_all(&mut bytes, gio::Cancellable::NONE).ok()?;
    (length == whole && fault.is_none()).then(|| glib::Bytes::from_owned(bytes))
}

/// Whether the window can read it without a pause that a person would see.
fn is_quick(picture: &Picture) -> bool {
    let is_raw = picture.format != Format::Png && !picture.is_packed;
    is_raw || picture.size[0] * picture.size[1] <= SMALL
}

impl State {
    /// Draws the pictures that touch the lines of the window.
    pub(super) fn pictures(&mut self, scene: &Scene<'_>) -> Layers {
        let mut layers = Layers::default();
        let (Some(last), Some(first)) = (self.placed.first(), self.placed.last()) else {
            return layers;
        };
        let shown = scene.terminal.pictures(first.number..=last.number);
        let is_seen = |serial: u64| shown.iter().any(|shown| shown.place.picture == serial);
        self.textures.retain(|&serial, _| is_seen(serial));
        for shown in &shown {
            let texture = self.texture(shown);
            let node = texture.and_then(|texture| self.picture_node(scene, shown, &texture));
            let is_behind = shown.place.depth < 0;
            let layer = if is_behind {
                &mut layers.behind
            } else {
                &mut layers.before
            };
            layer.extend(node);
        }
        layers
    }

    /// The picture for the graphics chip, if it is ready. A large file is asked for once.
    fn texture(&mut self, shown: &Shown<'_>) -> Option<gdk::Texture> {
        let serial = shown.place.picture;
        if let Some(known) = self.textures.get(&serial) {
            return known.clone();
        }
        let texture = if is_quick(shown.picture) {
            read(shown.picture)
        } else {
            self.wanted.push((serial, shown.picture.clone()));
            None
        };
        self.textures.insert(serial, texture.clone());
        texture
    }

    /// From the top of the window to this line, which may be above it.
    fn top_of_line(&self, line: u64) -> Option<f32> {
        let first = self.placed.last()?;
        let above = first.number.saturating_sub(line) as f64 * self.measures().line;
        let known = self.placed.iter().find(|placed| placed.number == line);
        Some(known.map_or(first.top - above, |placed| placed.top) as f32)
    }

    /// The area of these cells: the first column and how many, and the top of the first line.
    fn cells(&self, column: f32, top: f32, [columns, lines]: [f32; 2]) -> Option<Rect> {
        let fonts = self.fonts.as_ref()?;
        let left = SIDE as f32 + column * fonts.width;
        let (width, height) = (columns * fonts.width, lines * fonts.height);
        Some(Rect::new(left, top, width, height))
    }

    fn picture_node(
        &self,
        scene: &Scene<'_>,
        shown: &Shown<'_>,
        texture: &gdk::Texture,
    ) -> Option<RenderNode> {
        let place = &shown.place;
        let column = place.column as f32;
        let top = self.top_of_line(shown.line)?;
        let below = place.offset[1] * self.fonts.as_ref()?.height;
        let area = self.cells(column + place.offset[0], top + below, place.size)?;
        let node = part_of(texture, shown, &area);
        if let Some(count) = shown.cells {
            let cells = self.cells(column, top, [count as f32, 1.0])?;
            return Some(gsk::ClipNode::new(&node, &cells).upcast());
        }
        if !place.is_in_cells {
            return Some(node);
        }
        let parts = self.uncovered(scene, shown).into_iter();
        let parts = parts.map(|part| gsk::ClipNode::new(&node, &part).upcast());
        together(&parts.collect::<Vec<RenderNode>>())
    }

    /// Where nothing was written over the picture. Lines that are alike are one part.
    fn uncovered(&self, scene: &Scene<'_>, shown: &Shown<'_>) -> Vec<Rect> {
        let [columns, rows] = shown.place.cells();
        let columns = shown.place.column..shown.place.column + columns;
        let lines = shown.line..shown.line + rows as u64;
        let mut parts: Vec<Part> = Vec::new();
        // The list begins at the lower edge.
        let placed = self.placed.iter().rev();
        for placed in placed.filter(|placed| lines.contains(&placed.number)) {
            let line = scene.terminal.screen().line(placed.number);
            let line = line.unwrap_or_default();
            for span in spans(&line.text, &columns) {
                add(&mut parts, span, placed);
            }
        }
        let area = |part: &Part| {
            let [start, end] = part.span;
            let size = [(end - start) as f32, part.lines as f32];
            self.cells(start as f32, part.top, size)
        };
        parts.iter().filter_map(area).collect()
    }
}

/// The same columns of some lines that follow each other.
struct Part {
    span: [usize; 2],
    first: u64,
    lines: u64,
    top: f32,
}

impl Part {
    const fn new(span: [usize; 2], placed: &Placed) -> Self {
        Self {
            span,
            first: placed.number,
            lines: 1,
            top: placed.top as f32,
        }
    }

    fn goes_on(&self, span: [usize; 2], line: u64) -> bool {
        self.span == span && self.first + self.lines == line
    }
}

fn add(parts: &mut Vec<Part>, span: [usize; 2], placed: &Placed) {
    match parts.last_mut() {
        Some(last) if last.goes_on(span, placed.number) => last.lines += 1,
        _ => parts.push(Part::new(span, placed)),
    }
}

/// The columns, start and end, in which the picture still is.
fn spans(text: &str, columns: &Range<usize>) -> Vec<[usize; 2]> {
    let mut spans: Vec<[usize; 2]> = Vec::new();
    let mut column = 0;
    for character in text.chars() {
        if character == COVERED && columns.contains(&column) {
            match spans.last_mut() {
                Some([_, end]) if *end == column => *end += 1,
                _ => spans.push([column, column + 1]),
            }
        }
        column += width(character);
    }
    spans
}

/// The whole picture in this area, or a part of it that fills the area.
fn part_of(texture: &gdk::Texture, shown: &Shown<'_>, bounds: &Rect) -> RenderNode {
    let (left, top) = (bounds.x(), bounds.y());
    let (width, height) = (bounds.width(), bounds.height());
    let [x, y, part_width, part_height] = shown.place.part.map(|side| side as f32);
    let size = shown.picture.size;
    if shown.place.part == [0, 0, size[0], size[1]] {
        return gsk::TextureNode::new(texture, bounds).upcast();
    }
    let scale = [width / part_width, height / part_height];
    let whole = Rect::new(
        left - x * scale[0],
        top - y * scale[1],
        size[0] as f32 * scale[0],
        size[1] as f32 * scale[1],
    );
    let node = gsk::TextureNode::new(texture, &whole);
    gsk::ClipNode::new(&node, bounds).upcast()
}

impl View {
    /// Reads the large files of the last frame in another thread, and draws again with them.
    pub(super) fn read_wanted(&self) {
        let wanted = self.with(|state| std::mem::take(&mut state.wanted));
        for (serial, picture) in wanted.unwrap_or_default() {
            let weak = self.downgrade();
            glib::spawn_future_local(async move {
                let texture = gio::spawn_blocking(move || read(&picture)).await;
                weak.upgrade().inspect(|view| {
                    view.with(|state| state.textures.insert(serial, texture.ok().flatten()));
                    view.draw_soon();
                });
            });
        }
    }
}
