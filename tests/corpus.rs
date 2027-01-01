// SPDX-License-Identifier: MIT OR Apache-2.0
//! The kept bytes of the fuzz targets, tried on every run.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

#[path = "support/attempts.rs"]
mod attempts;

fn replay(name: &str, attempt: fn(&[u8])) {
    let folder = format!("{}/fuzz/corpus/{name}", env!("CARGO_MANIFEST_DIR"));
    let files = std::fs::read_dir(folder).unwrap();
    let tried = files.map(|file| attempt(&std::fs::read(file.unwrap().path()).unwrap()));
    assert!(tried.count() > 0, "no files for {name}");
}

#[test]
fn any_stream_gives_one_picture() {
    replay("stream", attempts::stream);
}

#[test]
fn any_window_shows_lines_in_order() {
    replay("window", attempts::window);
}

#[test]
fn any_line_stays_as_it_was() {
    replay("history", attempts::history);
}

#[test]
fn any_paste_keeps_its_frame() {
    replay("paste", attempts::paste);
}

#[test]
fn any_file_with_settings_gives_ones_that_work() {
    replay("settings", attempts::settings);
}

#[test]
fn any_file_with_places_gives_ones_that_work() {
    replay("places", attempts::places);
}
