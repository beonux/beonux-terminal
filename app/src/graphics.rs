// SPDX-License-Identifier: MIT OR Apache-2.0
//! Prepares the programs for the graphics chip, before the first window needs them.
//!
//! GTK and the driver build them once and store them. What the building needs stays in the heap
//! of the process that does it: 40 MB until its last window closes. So a process of its own draws
//! each kind of thing once, into a window that never appears, and ends.

use gtk::prelude::*;
use gtk::{cairo, gdk, graphene, gsk, pango};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// A desktop that does not answer may not keep it longer than this.
const LIMIT: Duration = Duration::from_secs(13);

/// Something to see through, as a part of what we draw is.
const COLOUR: gdk::RGBA = gdk::RGBA::new(0.5, 0.5, 0.5, 0.5);

/// Draws each kind of thing once. Without it everything works, so nothing here is a failure: a
/// line says what could not be done.
pub fn prepare() {
    let has_answer = Arc::new(AtomicBool::new(false));
    let is_drawing = Arc::clone(&has_answer);
    std::thread::spawn(move || {
        std::thread::sleep(LIMIT);
        // A slow computer may take its time for the drawing.
        if is_drawing.load(Ordering::Relaxed) {
            return;
        }
        eprintln!("beonux-terminal: the graphics are not prepared: the desktop does not answer");
        std::process::exit(0);
    });
    if let Err(error) = gtk::init() {
        eprintln!("beonux-terminal: the graphics are not prepared: {error}");
        return;
    }
    let window = gtk::Window::new();
    // Only a shown window appears. This one has all that drawing needs, and the same kind of
    // picture as the screen, for which other programs are built than for a picture in memory.
    WidgetExt::realize(&window);
    has_answer.store(true, Ordering::Relaxed);
    let whole = cairo::Region::create_rectangle(&cairo::RectangleInt::new(0, 0, 1, 1));
    if let (Some(renderer), Some(node)) = (window.renderer(), everything(&window)) {
        renderer.render(node, Some(&whole));
    }
    window.destroy();
}

/// Each kind of thing that our windows show, on the one point that the window has: alone, cut
/// straight, and within round corners.
fn everything(window: &gtk::Window) -> Option<gsk::RenderNode> {
    let snapshot = gtk::Snapshot::new();
    let point = graphene::Rect::new(0.0, 0.0, 1.0, 1.0);
    let letters = window.create_pango_layout(Some("Terminal"));
    let mut font = pango::FontDescription::from_string("Beonux Sans");
    font.set_absolute_size(13.0 * f64::from(pango::SCALE));
    letters.set_font_description(Some(&font));
    // What lies below all has nothing to shine through, and is a program of its own.
    draw_ground(&snapshot, &point, gdk::RGBA::WHITE);
    draw_each(&snapshot, &point, &letters);
    snapshot.push_clip(&graphene::Rect::new(0.2, 0.2, 0.6, 0.6));
    draw_each(&snapshot, &point, &letters);
    snapshot.pop();
    snapshot.push_rounded_clip(&gsk::RoundedRect::from_rect(point, 0.4));
    draw_rings(&snapshot, &point);
    draw_each(&snapshot, &point, &letters);
    snapshot.pop();
    snapshot.to_node()
}

fn draw_each(snapshot: &gtk::Snapshot, point: &graphene::Rect, letters: &pango::Layout) {
    let round = gsk::RoundedRect::from_rect(graphene::Rect::new(0.1, 0.1, 0.8, 0.8), 0.3);
    snapshot.append_color(&COLOUR, point);
    snapshot.push_rounded_clip(&round);
    snapshot.append_color(&COLOUR, point);
    snapshot.pop();
    snapshot.append_border(&round, &[0.1; 4], &[COLOUR; 4]);
    snapshot.append_outset_shadow(&round, &COLOUR, 0.0, 0.1, 0.1, 3.0);
    draw_ground(snapshot, point, COLOUR);
    let grey = gtk::glib::Bytes::from_static(&[128; 4]);
    let format = gdk::MemoryFormat::R8g8b8a8Premultiplied;
    let picture = gdk::MemoryTexture::new(1, 1, format, &grey, 4);
    snapshot.append_texture(&picture, point);
    snapshot.save();
    // The middle of a letter lies on the point.
    snapshot.translate(&graphene::Point::new(-4.0, -8.0));
    snapshot.append_layout(letters, &COLOUR);
    snapshot.restore();
}

/// The rings of the signs in the list. They always lie within something round.
fn draw_rings(snapshot: &gtk::Snapshot, point: &graphene::Rect) {
    let middle = graphene::Point::new(0.5, 0.5);
    let stops = stops(COLOUR);
    snapshot.append_radial_gradient(point, &middle, 0.5, 0.5, 0.0, 1.0, &stops);
    snapshot.append_conic_gradient(point, &middle, 0.0, &stops);
}

/// The ground behind the cards, from black to this colour.
fn draw_ground(snapshot: &gtk::Snapshot, point: &graphene::Rect, colour: gdk::RGBA) {
    let (top, bottom) = (
        graphene::Point::new(0.0, 0.0),
        graphene::Point::new(0.0, 1.0),
    );
    snapshot.append_linear_gradient(point, &top, &bottom, &stops(colour));
}

fn stops(colour: gdk::RGBA) -> [gsk::ColorStop; 2] {
    [
        gsk::ColorStop::new(0.0, gdk::RGBA::BLACK),
        gsk::ColorStop::new(1.0, colour),
    ]
}
