// SPDX-License-Identifier: MIT OR Apache-2.0
//! Orders for pictures: those of the Kitty terminal (`ESC _ G`), and Sixel (`ESC P q`).
//!
//! A picture comes with its bytes. The name of a file is refused, because no output of a program
//! may make this one read a file.

mod away;
mod order;

pub use order::Coming;

use super::{State, Terminal};
use crate::pictures::{Format, Name, Picture, Placement};
use crate::placeholders::{strips, Strip};
use crate::screen::Screen;
use crate::sixel;
use order::{Fault, Order};
use std::collections::HashSet;
use std::ops::RangeInclusive;

/// A picture where it is on the screen.
#[derive(Clone, Debug)]
pub struct Shown<'t> {
    /// The line in which it begins, which may be above those that were asked for.
    pub line: u64,
    /// Its place.
    pub place: Placement,
    /// How many cells of this line show it, from its column on. Nothing if it has its whole room.
    pub cells: Option<usize>,
    /// The picture itself.
    pub picture: &'t Picture,
}

impl Terminal {
    /// Takes the size of a cell in pixels of the screen, which decides how large pictures are.
    pub fn set_cell(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            self.state.cell = [width, height];
        }
    }

    /// The pictures that touch these lines, from the lowest to the highest.
    #[must_use]
    pub fn pictures(&self, lines: RangeInclusive<u64>) -> Vec<Shown<'_>> {
        let mut shown = self.state.pictures_in(lines.clone());
        shown.extend(self.state.pictures_in_text(lines));
        shown.sort_by_key(|shown| shown.place.depth);
        shown
    }
}

impl State {
    fn pictures_in(&self, lines: RangeInclusive<u64>) -> Vec<Shown<'_>> {
        let places = self.pictures.placements();
        if places.is_empty() {
            return Vec::new();
        }
        let (first, last) = lines.into_inner();
        let anchors = self.anchors(first, last);
        let shown = places.iter().filter_map(|place| {
            let (line, _) = *anchors.iter().find(|(_, anchor)| *anchor == place.anchor)?;
            let is_seen = |_: &&Picture| line + place.cells()[1] as u64 > first;
            let picture = self.pictures.picture(place.picture).filter(is_seen);
            picture.map(|picture| Shown {
                line,
                place: place.clone(),
                cells: None,
                picture,
            })
        });
        shown.collect()
    }

    /// The rows with a picture that can reach these lines, and their numbers for it.
    fn anchors(&self, first: u64, last: u64) -> Vec<(u64, u32)> {
        let screen = self.alternate.as_ref().unwrap_or(&self.main);
        let heights = self.pictures.placements().iter();
        let tallest = heights.map(|place| place.cells()[1]).max();
        let start = first.saturating_sub(tallest.unwrap_or(0) as u64);
        let anchors = (start.max(screen.numbers().start)..=last).filter_map(|line| {
            let anchor = screen.marks(line)?.anchor;
            (anchor > 0).then_some((line, anchor))
        });
        anchors.collect()
    }

    /// The parts of pictures for which characters stand in these lines.
    fn pictures_in_text(&self, lines: RangeInclusive<u64>) -> Vec<Shown<'_>> {
        if !self.pictures.has_text() {
            return Vec::new();
        }
        let screen = self.alternate.as_ref().unwrap_or(&self.main);
        let parts = lines.filter_map(|number| Some((number, screen.line(number)?)));
        let shown = parts.flat_map(|(number, line)| {
            let strips = strips(&line).into_iter();
            strips.filter_map(move |strip| self.shown_strip(number, &strip))
        });
        shown.collect()
    }

    fn shown_strip(&self, line: u64, strip: &Strip) -> Option<Shown<'_>> {
        let place = self.pictures.place_in_text(strip.id, strip.number)?;
        let picture = self.pictures.picture(place.picture);
        picture.map(|picture| Shown {
            line,
            place: place.strip(strip, self.cell.map(|side| side as f32)),
            cells: Some(strip.count),
            picture,
        })
    }

    /// An order of the Kitty terminal.
    pub(super) fn obey_application(&mut self, bytes: &[u8]) {
        let Some(bytes) = bytes.strip_prefix(b"G") else {
            return;
        };
        let end = bytes.iter().position(|&byte| byte == b';');
        let (order, text) = bytes.split_at(end.unwrap_or(bytes.len()));
        let text = text.strip_prefix(b";").unwrap_or_default();
        let Some(order) = Order::read(order) else {
            return;
        };
        let has_more = order.get(b'm') == 1;
        if order.letter(b'a', b't') == b'd' {
            self.coming = None;
            return self.delete_pictures(&order);
        }
        let mut coming = self.coming.take().unwrap_or_else(|| Coming::new(order));
        coming.add(text);
        if has_more {
            self.coming = Some(coming);
        } else {
            self.finish_picture(coming);
        }
    }

    /// Does what the order says, now that all bytes are there, and answers.
    fn finish_picture(&mut self, coming: Coming) {
        let order = coming.order.clone();
        let mut name = order.name();
        let action = order.letter(b'a', b't');
        let done = match action {
            b'q' => coming.picture().map(|_| ()),
            b'p' => self.place_known(&order),
            b't' | b'T' => {
                if name.id == 0 && name.number > 0 {
                    name.id = self.pictures.free_id();
                }
                self.take_picture(name, coming, action == b'T')
            }
            _ => Err("EINVAL:pictures do not move here"),
        };
        self.answer_picture(&order, name, done);
    }

    fn take_picture(&mut self, name: Name, coming: Coming, is_shown: bool) -> Result<(), Fault> {
        let order = coming.order.clone();
        let serial = self.add_picture(name, coming.picture()?);
        if is_shown {
            self.place_picture(serial, &order)?;
        }
        Ok(())
    }

    /// Answers a program that has given a name. It may want to hear of faults only, or nothing.
    fn answer_picture(&mut self, order: &Order, name: Name, done: Result<(), Fault>) {
        let quiet = order.get(b'q');
        if name == Name::default() || quiet > 1 || quiet == 1 && done.is_ok() {
            return;
        }
        let part = |key: char, value: u32| match value {
            0 => String::new(),
            value => format!(",{key}={value}"),
        };
        let words = done.map_or_else(|fault| fault, |()| "OK");
        let names = [
            part('i', name.id),
            part('I', name.number),
            part('p', order.get(b'p')),
        ];
        let names = names.concat();
        self.answer(&format!("\x1b_G{};{words}\x1b\\", &names[1..]));
    }

    fn add_picture(&mut self, name: Name, picture: Picture) -> u64 {
        if self.pictures.is_due() {
            self.prune_pictures();
        }
        self.pictures.add(name, picture)
    }

    /// Forgets pictures whose rows are gone.
    pub(super) fn prune_pictures(&mut self) {
        if self.pictures.is_empty() {
            return;
        }
        let anchors = |screen: &Screen| {
            let marks = screen.numbers().filter_map(|line| screen.marks(line));
            let anchors = marks.map(|marks| marks.anchor).filter(|&anchor| anchor > 0);
            anchors.collect::<HashSet<u32>>()
        };
        let mut living = anchors(&self.main);
        living.extend(self.alternate.iter().flat_map(anchors));
        self.pictures.prune(&living);
    }

    fn place_known(&mut self, order: &Order) -> Result<(), Fault> {
        let known = self.pictures.find(order.name());
        let (serial, _) = known.ok_or("ENOENT:there is no such picture")?;
        self.place_picture(serial, order)
    }

    /// Shows a picture at the cursor.
    fn place_picture(&mut self, serial: u64, order: &Order) -> Result<(), Fault> {
        let picture = self.pictures.picture(serial);
        let whole = picture.map(|picture| picture.size).unwrap_or_default();
        let part = order.part(whole).ok_or("EINVAL:this part is empty")?;
        let cell = self.cell.map(|side| side as f32);
        let own = [part[2] as f32 / cell[0], part[3] as f32 / cell[1]];
        let within = |side: usize, key| order.get(key).min(self.cell[side] - 1) as f32;
        let place = Placement {
            number: order.get(b'p'),
            offset: [within(0, b'X') / cell[0], within(1, b'Y') / cell[1]],
            size: order.size(own),
            depth: order.get(b'z') as i32,
            is_in_text: order.get(b'U') == 1,
            ..Placement::new(serial, part)
        };
        if place.is_in_text {
            self.pictures.show(place);
        } else {
            self.place_and_move(place, order.get(b'C') != 1);
        }
        Ok(())
    }

    /// Shows a picture at the cursor, which then goes behind it if `moves`.
    fn place_and_move(&mut self, place: Placement, moves: bool) {
        let [columns, rows] = place.cells();
        self.show_at_cursor(place);
        if moves {
            (1..rows).for_each(|_| self.screen().feed_line());
            self.move_after(columns);
        }
    }

    /// Moves the cursor past a picture, to the next line if it reaches the end of this one.
    fn move_after(&mut self, columns: usize) {
        let screen = self.screen();
        let end = screen.cursor().column + columns;
        if end < screen.size().1 {
            screen.move_to_column(end);
        } else {
            screen.feed_line();
            screen.move_to_column(0);
        }
    }

    fn show_at_cursor(&mut self, place: Placement) {
        let screen = self.alternate.as_mut().unwrap_or(&mut self.main);
        let column = screen.cursor().column;
        let row = screen.current_row();
        if row.marks.anchor == 0 {
            row.marks.anchor = self.pictures.new_anchor();
        }
        let anchor = row.marks.anchor;
        self.pictures.show(Placement {
            anchor,
            column,
            ..place
        });
    }

    /// A device control string, of which only Sixel means something: `ESC P 0;1;0 q`, then the dots.
    pub(super) fn obey_device(&mut self, bytes: &[u8]) {
        let is_number = |byte: &u8| byte.is_ascii_digit() || *byte == b';';
        let start = bytes.iter().position(|byte| !is_number(byte));
        let data = start.and_then(|start| bytes[start..].strip_prefix(b"q"));
        let Some((size, dots)) = data.and_then(sixel::decoded) else {
            return;
        };
        let picture = Picture {
            size,
            format: Format::Rgba,
            is_packed: false,
            bytes: dots.into(),
        };
        let serial = self.add_picture(Name::default(), picture);
        let cell = self.cell.map(|side| side as f32);
        let place = Placement {
            size: [size[0] as f32 / cell[0], size[1] as f32 / cell[1]],
            depth: -1,
            is_in_cells: true,
            ..Placement::new(serial, [0, 0, size[0], size[1]])
        };
        let [columns, rows] = place.cells();
        self.show_at_cursor(place);
        // The cursor ends in the last row, below the start of the picture.
        self.screen().cover(columns);
        for _ in 1..rows {
            self.screen().feed_line();
            self.screen().cover(columns);
        }
    }
}
