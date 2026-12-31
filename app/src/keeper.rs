// SPDX-License-Identifier: MIT OR Apache-2.0
//! The file that says which windows there are. It is there while windows are open, and goes with the
//! last one. So if it is still there at the start, the computer or the terminal has stopped, and
//! the windows come back.

use std::cell::{Cell, RefCell};
use std::fs::{DirBuilder, File, OpenOptions};
use std::io::{Read, Result, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use beonux_terminal::places::{read, write, Window};

/// The time between a change and the file. More changes until then cost nothing.
pub const SOON: Duration = Duration::from_secs(2);
/// The same when the text of the shells is written too.
pub const LATER: Duration = Duration::from_secs(34);
/// When the system stops, it may end the shells before the terminal. So long after a shell was
/// killed the file stays as it was.
const STOPPING: Duration = Duration::from_secs(10);
/// A larger file is not ours.
const LARGEST: u64 = 64 << 20;

/// What writes the file and reads it.
#[derive(Debug, Default)]
pub struct Keeper {
    /// Nothing is written without a place.
    place: RefCell<Option<PathBuf>>,
    /// The file is written in a moment.
    pub is_waiting: Cell<bool>,
    killed_at: Cell<Option<Instant>>,
    written: RefCell<String>,
}

impl Keeper {
    /// Takes the windows of a run that was cut off, and keeps those of this run at this place from
    /// now on. The old file is gone first: should its windows end this run too, the next one
    /// starts without them.
    pub fn begin(&self, place: PathBuf) -> Vec<Window> {
        let text = take(&place).unwrap_or_default();
        self.place.replace(Some(place));
        if text.is_empty() {
            return Vec::new();
        }
        read(&text).unwrap_or_else(|| {
            eprintln!("beonux-terminal: the windows of the last run cannot be read");
            Vec::new()
        })
    }

    /// Whether windows are kept at all.
    pub fn is_on(&self) -> bool {
        self.place.borrow().is_some()
    }

    /// A shell was killed. The system may be about to stop.
    pub fn wait_for_the_end(&self) {
        self.killed_at.set(Some(Instant::now()));
    }

    /// How long the file still has to stay as it is.
    pub fn rest(&self) -> Duration {
        let ago = self.killed_at.get().map(|killed| killed.elapsed());
        ago.map_or(Duration::ZERO, |ago| STOPPING.saturating_sub(ago))
    }

    /// Writes the file if it says something else now, or takes it away with the last window.
    pub fn keep(&self, windows: &[Window]) {
        let place = self.place.borrow();
        let Some(place) = place.as_ref().filter(|_| self.rest().is_zero()) else {
            return;
        };
        let text = if windows.is_empty() {
            String::new()
        } else {
            write(windows)
        };
        if *self.written.borrow() == text {
            return;
        }
        if let Err(error) = put(place, &text) {
            eprintln!("beonux-terminal: the windows are not kept: {error}");
        }
        self.written.replace(text);
    }
}

/// Reads the file and takes it away.
fn take(place: &Path) -> Result<String> {
    let mut text = String::new();
    let read = File::open(place)?.take(LARGEST).read_to_string(&mut text);
    std::fs::remove_file(place)?;
    read.map(|_| text)
}

/// Puts the whole file there at once, for this person only.
fn put(place: &Path, text: &str) -> Result<()> {
    if text.is_empty() {
        return std::fs::remove_file(place);
    }
    let folder = place.parent().unwrap_or(place);
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)?;
    let new = place.with_extension("new");
    // One of an earlier run could be there with other rights.
    let _ = std::fs::remove_file(&new);
    let mut options = OpenOptions::new();
    let mut file = options
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&new)?;
    file.write_all(text.as_bytes())?;
    file.sync_data()?;
    std::fs::rename(new, place)
}
