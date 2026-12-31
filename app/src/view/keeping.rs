// SPDX-License-Identifier: MIT OR Apache-2.0
//! The name and the folder of a view, and what comes back of it after a restart.

use std::path::{Path, PathBuf};
use std::time::Instant;

use beonux_terminal::places::Shell;
use gtk::subclass::prelude::*;

use super::View;
use crate::keeper::LATER;

/// How many lines of a shell are kept, if a person wants the text to come back.
const LINES: usize = 1000;
/// The signals by which the system ends programs when it stops: HUP, KILL and TERM.
const ENDING: [i32; 3] = [1, 9, 15];

/// The name of a folder for a tab.
fn name(folder: &Path) -> String {
    if Some(folder.as_os_str()) == std::env::var_os("HOME").as_deref() {
        return "~".to_owned();
    }
    let name = folder.file_name().unwrap_or(folder.as_os_str());
    name.to_string_lossy().into_owned()
}

impl View {
    /// The name for its tab: what the program says, or the folder, or nothing.
    #[must_use]
    pub fn title(&self) -> Option<String> {
        let title = self.with_terminal(|terminal| {
            let title = terminal.title();
            if !title.is_empty() {
                return Some(title.to_owned());
            }
            terminal.folder().map(|folder| name(Path::new(folder)))
        });
        // A tab that comes back has no shell before somebody looks at it.
        let waiting = || self.first_folder().map(|folder| name(&folder));
        title.unwrap_or_else(waiting)
    }

    /// The folder of the shell, if it is one of this computer.
    #[must_use]
    pub fn folder(&self) -> Option<PathBuf> {
        let folder = self.with_terminal(|terminal| Some(terminal.folder()?.into()));
        let folder = folder.flatten().or_else(|| self.first_folder());
        folder.filter(|folder| folder.is_dir())
    }

    /// Whether the program has started.
    #[must_use]
    pub fn is_ready(&self) -> bool {
        self.with(|state| state.session.is_some()) == Some(true)
    }

    /// The folder that a shell starts in. Some shells never tell where they are.
    fn first_folder(&self) -> Option<PathBuf> {
        self.imp().first_folder.borrow().clone()
    }

    /// What comes back of it, if it is a shell.
    pub fn kept(&self, has_text: bool) -> Option<Shell> {
        if !self.imp().is_shell.get() {
            return None;
        }
        let folder = self.folder().unwrap_or_else(gtk::glib::home_dir);
        let text = if has_text {
            self.kept_text()
        } else {
            String::new()
        };
        Some(Shell { folder, text })
    }

    /// The text, which is made anew after a while only.
    fn kept_text(&self) -> String {
        let waiting = self.with(|state| state.start.as_ref().map(|start| start.text.clone()));
        if let Some(text) = waiting.flatten() {
            return text;
        }
        let mut kept = self.imp().kept_text.borrow_mut();
        if kept.0.is_none_or(|made: Instant| made.elapsed() >= LATER) {
            let text = self.with_terminal(|terminal| terminal.kept(LINES));
            *kept = (Some(Instant::now()), text.unwrap_or_default());
        }
        kept.1.clone()
    }

    /// Keeps how the program has ended.
    pub(super) fn note_end(&self, status: i32) {
        let is_killed = ENDING.contains(&(status & 0x7f));
        self.imp().is_killed.set(is_killed);
    }

    /// Whether the system may have ended the program, and not a person.
    pub fn was_killed(&self) -> bool {
        self.imp().is_killed.get()
    }
}
