// SPDX-License-Identifier: MIT OR Apache-2.0
//! The colours of text, for the two themes of Beonux. Every one reaches 7 to 1 on its ground.

use beonux_look::colours::{Colours, DUSK, PORCELAIN};
use beonux_terminal::colours::{Exact, Theme};
use gtk::gdk::RGBA;
use gtk::gio;
use gtk::prelude::*;

const DARK: [&str; 16] = [
    "#16172A", "#FF8D80", "#5AD08F", "#F2B451", "#ACB2FF", "#E893B8", "#1FB5C4", "#B4B4CE",
    "#B4B4CE", "#FF9487", "#7EE0AA", "#F7C97E", "#B8BCFF", "#ED9CC0", "#57D2DF", "#F1F0F8",
];
const LIGHT: [&str; 16] = [
    "#FBF8F3", "#961F17", "#175933", "#724300", "#393D8F", "#8C2754", "#0A565F", "#4A403A",
    "#4A403A", "#92261E", "#185933", "#704406", "#393D8F", "#872B55", "#0C565F", "#2A2320",
];

/// All that the window draws with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// For the terminal.
    pub theme: Theme,
    /// Of a chosen block.
    pub card: RGBA,
    /// Of less important text.
    pub quiet: RGBA,
    /// Of the line between two blocks.
    pub rim: RGBA,
    /// Behind marked text.
    pub marked: RGBA,
    /// Marked text itself.
    pub marked_text: RGBA,
    /// What failed.
    pub failed: RGBA,
}

/// The colours of the dark or the light theme.
#[must_use]
pub fn palette(is_dark: bool) -> Palette {
    let (colours, numbered) = if is_dark {
        (DUSK, DARK)
    } else {
        (PORCELAIN, LIGHT)
    };
    let Colours {
        text,
        accent,
        card,
        raised,
        quiet,
        rim,
        ..
    } = colours;
    Palette {
        theme: Theme {
            text: exact(text),
            ground: exact(if is_dark { card } else { raised }),
            cursor: exact(accent),
            numbered: numbered.map(exact),
        },
        card: rgba(if is_dark { raised } else { card }),
        quiet: rgba(quiet),
        rim: rgba(rim),
        marked: rgba(if is_dark { "#4448C1" } else { "#393D8F" }),
        marked_text: rgba("#FFFFFF"),
        failed: rgba(numbered[1]),
    }
}

fn exact(colour: &str) -> Exact {
    beonux_terminal::colours::read(colour).unwrap_or_default()
}

fn rgba(colour: &str) -> RGBA {
    RGBA::parse(colour).unwrap_or(RGBA::BLACK)
}

/// A colour of the terminal, for GTK.
#[must_use]
pub fn drawn([red, green, blue]: Exact) -> RGBA {
    let part = |value: u8| f32::from(value) / 255.0;
    RGBA::new(part(red), part(green), part(blue), 1.0)
}

const SCHEME: &str = "color-scheme";

/// The setting of the desktop, if it has one.
#[must_use]
pub fn setting() -> Option<gio::Settings> {
    const ID: &str = "org.gnome.desktop.interface";
    let schema = gio::SettingsSchemaSource::default()?.lookup(ID, true)?;
    schema.has_key(SCHEME).then(|| gio::Settings::new(ID))
}

/// Whether the desktop is dark. One that does not say so is, as in every Beonux app.
#[must_use]
pub fn is_dark(settings: Option<&gio::Settings>) -> bool {
    settings.is_none_or(|settings| settings.string(SCHEME) == "prefer-dark")
}

/// Calls this whenever the desktop changes between dark and light.
pub fn follow(settings: &gio::Settings, change: impl Fn(bool) + 'static) {
    settings.connect_changed(Some(SCHEME), move |settings, _| {
        change(is_dark(Some(settings)))
    });
}
