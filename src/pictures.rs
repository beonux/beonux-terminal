// SPDX-License-Identifier: MIT OR Apache-2.0
//! Pictures that programs have sent, and where they are shown.
//!
//! A row of the screen has a number if a picture begins in it. So the picture goes wherever its row
//! goes, also into the history, and is gone with it.

use crate::placeholders::Strip;
use std::collections::HashSet;
use std::sync::Arc;

/// The most bytes of all pictures of one terminal. The oldest go first.
pub const MOST_BYTES: usize = 64 << 20;
/// The longest side of a picture in its own pixels.
pub const MOST_SIDE: u32 = 10_000;
/// The most pixels of one picture: twice as many as a 4K screen has.
const MOST_PIXELS: u64 = 1 << 24;
/// The most pictures, and the most places where they are shown.
const MOST: usize = 1024;
/// After so many new bytes, pictures without a row are looked for.
const MOST_DEBT: usize = 1 << 20;
/// What a small picture counts there, so that many of them are not looked at again and again.
const LEAST_DEBT: usize = 10_000;

/// Whether a picture of this size has something to show, and not too much.
pub fn is_reasonable([width, height]: [u32; 2]) -> bool {
    let is_side = |side| (1..=MOST_SIDE).contains(&side);
    is_side(width) && is_side(height) && u64::from(width) * u64::from(height) <= MOST_PIXELS
}

/// How the pixels are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// Three bytes for each pixel: red, green and blue.
    Rgb,
    /// The same with a fourth, from 0 for nothing to 255 for all.
    Rgba,
    /// A PNG file.
    Png,
}

impl Format {
    /// How many bytes a pixel has, unless it is a file.
    #[must_use]
    pub const fn depth(self) -> Option<usize> {
        match self {
            Self::Rgb => Some(3),
            Self::Rgba => Some(4),
            Self::Png => None,
        }
    }
}

/// Bytes that several threads can read without a copy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bytes(Arc<Vec<u8>>);

impl From<Vec<u8>> for Bytes {
    fn from(bytes: Vec<u8>) -> Self {
        Self(Arc::new(bytes))
    }
}

impl AsRef<[u8]> for Bytes {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

/// A picture as it came.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    /// Width and height in pixels.
    pub size: [u32; 2],
    /// How the pixels are written.
    pub format: Format,
    /// Whether the bytes are packed with zlib.
    pub is_packed: bool,
    /// The pixels or the file.
    pub bytes: Bytes,
}

/// Where a picture is shown. Lengths are in cells, so that it grows with the letters.
#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    /// Which picture. No other one ever has this number.
    pub picture: u64,
    /// The number that the program has given to this place, or 0.
    pub(crate) number: u32,
    /// The number of the row in which it begins.
    pub(crate) anchor: u32,
    /// The column in which it begins.
    pub column: usize,
    /// How far it begins to the right and below the start of its cell.
    pub offset: [f32; 2],
    /// Width and height.
    pub size: [f32; 2],
    /// The part that is shown, in pixels: left, top, width and height.
    pub part: [u32; 4],
    /// Below 0 it lies behind the text.
    pub depth: i32,
    /// Whether it is only there in cells where nothing was written since.
    pub is_in_cells: bool,
    /// Whether characters say where its parts are shown.
    pub is_in_text: bool,
}

impl Placement {
    /// A place for this part of a picture, which still needs a size and a line.
    pub(crate) const fn new(picture: u64, part: [u32; 4]) -> Self {
        Self {
            picture,
            number: 0,
            anchor: 0,
            column: 0,
            offset: [0.0; 2],
            size: [1.0; 2],
            part,
            depth: 0,
            is_in_cells: false,
            is_in_text: false,
        }
    }

    /// How many columns and rows it touches.
    #[must_use]
    pub fn cells(&self) -> [usize; 2] {
        let [x, y] = self.offset;
        let [width, height] = self.size;
        // A length that was divided may be a trace too long.
        [x + width, y + height].map(|end| (end - 0.001).ceil().max(1.0) as usize)
    }

    /// A strip of cells of this place, which begins in this column of a line. The picture keeps its
    /// proportions and stands in the middle of its cells.
    pub(crate) fn strip(&self, strip: &Strip, cell: [f32; 2]) -> Self {
        let [_, _, width, height] = self.part.map(|side| side as f32);
        let own = [width / cell[0], height / cell[1]];
        let scale = (self.size[0] / own[0]).min(self.size[1] / own[1]);
        let size = own.map(|side| side * scale);
        let [row, column] = strip.from.map(|place| place as f32);
        Self {
            column: strip.start,
            offset: [
                (self.size[0] - size[0]) / 2.0 - column,
                (self.size[1] - size[1]) / 2.0 - row,
            ],
            size,
            ..self.clone()
        }
    }

    /// Whether nothing of an older one can be seen below this one.
    fn covers(&self, old: &Self) -> bool {
        let is_same = self.is_in_cells && old.is_in_cells;
        let is_at = (self.anchor, self.column) == (old.anchor, old.column);
        is_same && is_at && self.size[0] >= old.size[0] && self.size[1] >= old.size[1]
    }
}

/// How a program calls a picture. 0 stands for no name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Name {
    /// The number that the program has chosen, or we.
    pub id: u32,
    /// A number that several pictures can have.
    pub number: u32,
}

#[derive(Debug)]
struct Kept {
    serial: u64,
    name: Name,
    picture: Picture,
}

/// All pictures of one terminal, from the oldest to the newest.
#[derive(Debug, Default)]
pub struct Pictures {
    kept: Vec<Kept>,
    placements: Vec<Placement>,
    last_serial: u64,
    last_anchor: u32,
    bytes: usize,
    debt: usize,
}

impl Pictures {
    /// Whether there are none, as nearly always.
    pub fn is_empty(&self) -> bool {
        self.kept.is_empty()
    }

    /// All places, from the oldest to the newest.
    pub fn placements(&self) -> &[Placement] {
        &self.placements
    }

    /// Whether characters say where parts of pictures are.
    pub fn has_text(&self) -> bool {
        self.placements.iter().any(|place| place.is_in_text)
    }

    /// The place that characters mean by this id and this number. 0 means any.
    pub fn place_in_text(&self, id: u32, number: u32) -> Option<&Placement> {
        let (serial, _) = self.find(Name { id, number: 0 })?;
        self.placements.iter().find(|place| {
            let is_named = number == 0 || number == place.number;
            place.is_in_text && place.picture == serial && is_named
        })
    }

    /// The picture of a placement.
    pub fn picture(&self, serial: u64) -> Option<&Picture> {
        let kept = self.kept.iter().find(|kept| kept.serial == serial);
        kept.map(|kept| &kept.picture)
    }

    /// The newest picture with this name.
    pub fn find(&self, name: Name) -> Option<(u64, Name)> {
        let is_it = |kept: &&Kept| match name.id {
            0 => name.number > 0 && kept.name.number == name.number,
            id => kept.name.id == id,
        };
        let kept = self.kept.iter().rev().find(is_it);
        kept.map(|kept| (kept.serial, kept.name))
    }

    /// An id that no picture has.
    pub fn free_id(&self) -> u32 {
        let largest = self.kept.iter().map(|kept| kept.name.id).max();
        largest.unwrap_or_default().checked_add(1).unwrap_or(1)
    }

    /// Keeps a picture. An older one of the same id goes, and the oldest go if there is no room.
    pub fn add(&mut self, name: Name, picture: Picture) -> u64 {
        if let Some((old, _)) = self.find(name).filter(|_| name.id > 0) {
            self.remove(old);
        }
        let length = picture.bytes.as_ref().len();
        self.last_serial += 1;
        self.bytes += length;
        self.debt += length.max(LEAST_DEBT);
        self.kept.push(Kept {
            serial: self.last_serial,
            name,
            picture,
        });
        while self.kept.len() > MOST || self.bytes > MOST_BYTES && self.kept.len() > 1 {
            self.remove(self.kept[0].serial);
        }
        self.last_serial
    }

    /// Forgets a picture and its places.
    pub fn remove(&mut self, serial: u64) {
        self.placements.retain(|place| place.picture != serial);
        let kept = self.kept.iter().position(|kept| kept.serial == serial);
        if let Some(kept) = kept.map(|place| self.kept.remove(place)) {
            self.bytes -= kept.picture.bytes.as_ref().len();
        }
    }

    /// A number for a row that has none.
    pub fn new_anchor(&mut self) -> u32 {
        // After four billion of them the first is long gone.
        self.last_anchor = self.last_anchor.checked_add(1).unwrap_or(1);
        self.last_anchor
    }

    /// Shows a picture. An older place with the same number goes, and one that nobody sees.
    pub fn show(&mut self, place: Placement) {
        self.placements.retain(|old| {
            let is_same = old.picture == place.picture && old.number == place.number;
            let has_name = place.number > 0 || place.is_in_text && old.is_in_text;
            !(is_same && has_name || place.covers(old))
        });
        self.placements.push(place);
        if self.placements.len() > MOST {
            self.placements.remove(0);
        }
        self.debt += LEAST_DEBT;
    }

    /// Takes places away. The pictures go too if `frees`, unless they are shown elsewhere.
    pub fn hide(&mut self, frees: bool, is_it: impl Fn(&Placement) -> bool) {
        let (gone, stay) = std::mem::take(&mut self.placements)
            .into_iter()
            .partition(is_it);
        self.placements = stay;
        let gone: Vec<Placement> = gone;
        for place in gone.iter().filter(|_| frees) {
            self.remove_unused(place.picture);
        }
    }

    /// Forgets a picture that is shown nowhere.
    pub fn remove_unused(&mut self, serial: u64) {
        if !self.placements.iter().any(|place| place.picture == serial) {
            self.remove(serial);
        }
    }

    /// Whether so much is new that it is worth to look for rows that are gone.
    pub const fn is_due(&self) -> bool {
        self.debt > MOST_DEBT
    }

    /// Forgets places whose row is gone, and pictures that nobody can show again.
    pub fn prune(&mut self, anchors: &HashSet<u32>) {
        self.debt = 0;
        self.placements
            .retain(|place| place.is_in_text || anchors.contains(&place.anchor));
        let is_unused = |kept: &&Kept| {
            let mut places = self.placements.iter();
            kept.name == Name::default() && !places.any(|place| place.picture == kept.serial)
        };
        let unused = self.kept.iter().filter(is_unused).map(|kept| kept.serial);
        let unused: Vec<u64> = unused.collect();
        unused.into_iter().for_each(|serial| self.remove(serial));
    }

    /// Forgets everything. The numbers go on, as rows of the history still have old ones.
    pub fn clear(&mut self) {
        *self = Self {
            last_serial: self.last_serial,
            last_anchor: self.last_anchor,
            ..Self::default()
        };
    }
}
