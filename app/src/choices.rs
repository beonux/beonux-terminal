// SPDX-License-Identifier: MIT OR Apache-2.0
//! The file with settings on the disk: it is read at the start and whenever it changes, and never
//! written.

use std::path::{Path, PathBuf};

use beonux_terminal::settings::{self, Settings};
use gtk::prelude::*;
use gtk::{gio, glib};

/// Where the file is, whether it exists or not.
#[must_use]
pub fn place() -> PathBuf {
    glib::user_config_dir().join("beonux-terminal/settings")
}

/// What the file says. Without one, everything is as usual.
#[must_use]
pub fn read(place: &Path) -> Settings {
    let text = std::fs::read(place).unwrap_or_default();
    let (settings, faults) = settings::read(&String::from_utf8_lossy(&text));
    for line in faults {
        eprintln!(
            "beonux-terminal: line {line} of {} makes no sense",
            place.display()
        );
    }
    settings
}

/// Calls this with the new settings after each change of the file. It ends when the monitor that
/// comes back is dropped.
pub fn follow(place: PathBuf, change: impl Fn(Settings) + 'static) -> Option<gio::FileMonitor> {
    let file = gio::File::for_path(&place);
    let flags = gio::FileMonitorFlags::WATCH_MOVES;
    let monitor = file.monitor_file(flags, gio::Cancellable::NONE).ok()?;
    monitor.connect_changed(move |_, _, _, event| {
        // Between two pieces of one writing, half a file would be read.
        if event != gio::FileMonitorEvent::Changed {
            change(read(&place));
        }
    });
    Some(monitor)
}
