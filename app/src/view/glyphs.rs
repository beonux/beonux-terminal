// SPDX-License-Identifier: MIT OR Apache-2.0
//! Letters in cells of one size.

use std::cell::RefCell;
use std::collections::HashMap;

use beonux_terminal::settings::Settings;
use beonux_terminal::style::{attribute, Style};
use gtk::glib;
use gtk::pango::{self, Font, GlyphString, Item, SCALE};
use gtk::prelude::*;

/// Letters that belong together, with their font.
pub type Piece = (Font, GlyphString);

/// How a face is asked for, and what it is.
type Face = (pango::AttrList, Option<Item>);
/// The letters and marks of one cell, in one of the faces.
type Letter = (usize, Box<str>);

/// More letters than a person reads in a day. A program that writes them all begins anew.
const MOST: usize = 4096;

/// The fonts of a window, at one size.
#[derive(Debug)]
pub struct Fonts {
    context: pango::Context,
    /// Usual, bold, slanted, and both.
    faces: [Face; 4],
    /// Letters outside ASCII, which may come from other fonts.
    others: RefCell<HashMap<Letter, Vec<Piece>>>,
    /// The width of a cell, in whole pixels of the screen.
    pub width: f32,
    /// The height of a line.
    pub height: f32,
    /// From the top of a line to the foot of its letters.
    pub baseline: f32,
    /// One pixel of the screen.
    pub pixel: f32,
    /// How much larger a person wants all text.
    pub growth: f64,
}

/// How much larger than usual a person wants the text of the desktop.
fn growth() -> f64 {
    // So many points to an inch have the usual letters, and the setting counts in parts of 1024.
    const USUAL: f64 = 96.0 * 1024.0;
    let points = gtk::Settings::default().map(|settings| settings.gtk_xft_dpi());
    // Without a desktop that says it, the setting is -1.
    let points = points.filter(|points| *points > 0);
    points.map_or(1.0, |points| f64::from(points) / USUAL)
}

/// The width of a digit. Pango has it among the measures of a font too, but it can be 0 there once
/// the text size of the desktop has changed.
fn digit_width(item: &Item) -> f64 {
    let mut glyphs = GlyphString::new();
    pango::shape("0", item.analysis(), &mut glyphs);
    f64::from(glyphs.width()) / f64::from(SCALE)
}

impl Fonts {
    /// The fonts at this size, on a screen with this many pixels for each one of ours.
    #[must_use]
    pub fn new(context: &pango::Context, settings: &Settings, scale: f64) -> Self {
        let growth = growth();
        let size = settings.letters * growth;
        let make = |bits: usize| attributes(&settings.font, size, bits & 1 != 0, bits & 2 != 0);
        let faces = [0, 1, 2, 3].map(|bits| {
            let attributes = make(bits);
            let item = items(context, "a", &attributes).into_iter().next();
            (attributes, item)
        });
        let round = |length: f64| (length * scale).round() / scale;
        let units = f64::from(SCALE);
        let metrics = faces[0]
            .1
            .as_ref()
            .map(|item| item.analysis().font().metrics(None));
        let (above, below) = metrics.map_or((size, size * 0.2), |metrics| {
            (
                f64::from(metrics.ascent()) / units,
                f64::from(metrics.descent()) / units,
            )
        });
        let width = faces[0].1.as_ref().map(digit_width);
        let width = width.filter(|width| *width > 0.0).unwrap_or(size * 0.6);
        // The golden step after the size: 13 and 21.
        let height = round(size * 21.0 / 13.0);
        Self {
            context: context.clone(),
            faces,
            others: RefCell::default(),
            width: round(width).max(1.0) as f32,
            height: height as f32,
            baseline: round((height - above - below) / 2.0 + above) as f32,
            pixel: (1.0 / scale) as f32,
            growth,
        }
    }

    /// For other text.
    #[must_use]
    pub const fn context(&self) -> &pango::Context {
        &self.context
    }

    fn face(style: &Style) -> usize {
        usize::from(style.has(attribute::BOLD)) | usize::from(style.has(attribute::ITALIC)) << 1
    }

    /// ASCII letters, one in each cell.
    #[must_use]
    pub fn plain(&self, text: &str, style: &Style) -> Option<Piece> {
        let item = self.faces[Self::face(style)].1.as_ref()?;
        let analysis = item.analysis();
        let mut glyphs = GlyphString::new();
        pango::shape(text, analysis, &mut glyphs);
        let cell = (self.width * SCALE as f32) as i32;
        for glyph in glyphs.glyph_info_mut() {
            glyph.geometry_mut().set_width(cell);
        }
        // A font that joins two letters would push the rest out of their cells.
        (glyphs.glyph_info().len() == text.len()).then(|| (analysis.font(), glyphs))
    }

    /// One letter with its marks, from any font that has it.
    #[must_use]
    pub fn other(&self, letter: &str, style: &Style) -> Vec<Piece> {
        let face = Self::face(style);
        let mut others = self.others.borrow_mut();
        if others.len() >= MOST {
            others.clear();
        }
        let shape = || {
            let shape = |item: &Item| {
                let mut glyphs = GlyphString::new();
                let start = item.offset() as usize;
                let part = &letter[start..start + item.length() as usize];
                pango::shape(part, item.analysis(), &mut glyphs);
                (item.analysis().font(), glyphs)
            };
            items(&self.context, letter, &self.faces[face].0)
                .iter()
                .map(shape)
                .collect()
        };
        others
            .entry((face, letter.into()))
            .or_insert_with(shape)
            .clone()
    }
}

/// Letters of these sizes in pixels are crisper with hinting, and GTK shows them whole.
const HINTED: std::ops::RangeInclusive<f64> = 9.0..=16.0;

/// Sees to it that letters are shown whole that have this size in pixels at the usual text size.
/// Hinting can make a letter taller than GTK believes, which then cuts off its upper row: so at 26,
/// which is 13 on a screen of double density. The setting is that of the whole program.
pub fn keep_whole(pixels: f64) {
    const MODE: &str = "gtk-font-rendering";
    let Some(settings) = gtk::Settings::default() else {
        return;
    };
    let wanted = i32::from(HINTED.contains(&(pixels * growth())));
    if settings.property::<i32>("gtk-xft-hinting") == wanted {
        return;
    }
    settings.set_property("gtk-xft-hinting", wanted);
    settings.set_property("gtk-xft-hintstyle", "hintslight");
    // From GTK 4.16 on the setting only counts if this one says so.
    let class = settings
        .find_property(MODE)
        .and_then(|mode| glib::EnumClass::with_type(mode.value_type()));
    if let Some(manual) = class.and_then(|class| class.to_value_by_nick("manual")) {
        settings.set_property_from_value(MODE, &manual);
    }
}

fn items(context: &pango::Context, text: &str, attributes: &pango::AttrList) -> Vec<Item> {
    pango::itemize(context, text, 0, text.len() as i32, attributes, None)
}

fn attributes(name: &str, size: f64, is_bold: bool, is_slanted: bool) -> pango::AttrList {
    let mut font = pango::FontDescription::from_string(&format!("{name}, monospace"));
    font.set_absolute_size(size * f64::from(SCALE));
    if is_bold {
        font.set_weight(pango::Weight::Bold);
    }
    if is_slanted {
        font.set_style(pango::Style::Italic);
    }
    let attributes = pango::AttrList::new();
    attributes.insert(pango::AttrFontDesc::new(&font));
    // Letters that are joined would leave their cells.
    attributes.insert(pango::AttrFontFeatures::new(
        "liga=0, clig=0, calt=0, dlig=0",
    ));
    attributes
}
