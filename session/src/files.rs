// SPDX-License-Identifier: MIT OR Apache-2.0
//! How many files this process may have open at once.
//!
//! A window needs about seventeen. Without any left GTK ends the process, and every shell in it
//! would go too. So the limit is raised at the start, the programs in the windows get the one they
//! are used to, and no window opens without room for it.

use std::fs::File;
use std::io::Result;
use std::sync::OnceLock;

use rustix::io::Errno;
use rustix::process::{getrlimit, setrlimit, Resource, Rlimit};

/// Enough for more than two hundred windows.
const WANTED: u64 = 4096;
/// What has to be free for one more program. It keeps four. The rest is for the window that tells the
/// person when there is no room for the next one: for a moment the graphics chip needs about forty.
pub const FOR_PROGRAM: usize = 59;
/// What has to be free for one more window, which then has room for its program too.
const FOR_WINDOW: usize = FOR_PROGRAM + OF_WINDOW;
/// What the terminal has open without any window.
const FOR_ITSELF: usize = 40;
/// What one window has open when all of it is there, a moment after its start.
const OF_WINDOW: usize = 17;
/// Tells the starter the limit that a program is used to.
pub const VARIABLE: &str = "BEONUX_TERMINAL_FILES";

static USUAL: OnceLock<u64> = OnceLock::new();

/// Raises the limit as far as the system allows and we need. Call it before the first window.
pub fn raise_limit() {
    let now = getrlimit(Resource::Nofile);
    let most = now.maximum.unwrap_or(WANTED).min(WANTED);
    // No limit at all is written as nothing.
    if let Some(usual) = now.current.filter(|&usual| usual < most) {
        let raised = Rlimit {
            current: Some(most),
            maximum: now.maximum,
        };
        let _ = setrlimit(Resource::Nofile, raised).map(|()| USUAL.set(usual));
    }
}

/// The limit before it was raised, if it was.
pub(crate) fn usual_limit() -> Option<u64> {
    USUAL.get().copied()
}

/// Gives this process the limit that [`VARIABLE`] had. The starter does it for a program.
pub fn restore_limit(usual: &str) {
    if let Ok(usual) = usual.parse() {
        let maximum = getrlimit(Resource::Nofile).maximum;
        let limit = Rlimit {
            current: Some(usual),
            maximum,
        };
        // A program with more files than it expects still works.
        let _ = setrlimit(Resource::Nofile, limit);
    }
}

/// An error if there is no room for a window beside so many others, of which some may still have
/// to open their files.
pub fn check_window(others: usize) -> Result<()> {
    let needed = FOR_ITSELF + OF_WINDOW * others + FOR_WINDOW;
    let limit = getrlimit(Resource::Nofile).current;
    if limit.is_some_and(|limit| limit < needed as u64) {
        return Err(Errno::MFILE.into());
    }
    check_room(FOR_WINDOW)
}

/// An error if this process cannot open so many files more.
pub fn check_room(needed: usize) -> Result<()> {
    let spare: Result<Vec<File>> = (0..needed).map(|_| File::open("/dev/null")).collect();
    spare.map(drop)
}
