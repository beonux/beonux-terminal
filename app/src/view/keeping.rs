// SPDX-License-Identifier: MIT OR Apache-2.0
//! The name and the folder of a view, and what comes back of it after a restart.

use std::path::{Path, PathBuf};
use std::time::Instant;

use beonux_terminal::block::Stage;
use beonux_terminal::places::Shell;
use beonux_terminal::terminal::Terminal;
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

/// What a program has said as its title. Many systems let bash say `person@computer:folder` at each
/// question. That would name all sessions alike, and the folder says it better.
fn told(terminal: &Terminal) -> Option<String> {
    let title = terminal.title();
    let person = std::env::var("USER").unwrap_or_default();
    let is_of_shell = is_place(title, &person);
    (!title.is_empty() && !is_of_shell).then(|| title.to_owned())
}

/// Whether this title only says who sits at which computer, and where.
fn is_place(title: &str, person: &str) -> bool {
    let rest = title.strip_prefix(person).filter(|_| !person.is_empty());
    let rest = rest.and_then(|rest| rest.strip_prefix('@'));
    rest.is_some_and(|rest| rest.contains(':') && !rest.contains(' '))
}

/// The name of the program that this command starts. The words after it may hold a password.
pub(super) fn first_word(command: &str) -> String {
    let word = command.split_whitespace().next().unwrap_or_default();
    let name = word.rsplit('/').next().unwrap_or_default();
    name.to_owned()
}

impl View {
    /// Whether a command runs, or a program that is no shell.
    #[must_use]
    pub fn has_program(&self) -> bool {
        self.is_busy() || !self.imp().is_shell.get()
    }

    /// The name of the program that runs: that of the last command, or the one it was started with.
    #[must_use]
    pub fn runs(&self) -> String {
        let running = self.with_terminal(|terminal| {
            let last = terminal.blocks().last()?;
            matches!(last.stage, Stage::Running(_)).then(|| first_word(&last.command))
        });
        let running = running.flatten().filter(|name| !name.is_empty());
        running.unwrap_or_else(|| self.imp().starts.borrow().clone())
    }

    /// What the program has said itself, or nothing.
    #[must_use]
    pub fn told_title(&self) -> Option<String> {
        self.with_terminal(told).flatten()
    }

    /// The name for its tab: what the program says, or the folder, or nothing.
    #[must_use]
    pub fn title(&self) -> Option<String> {
        let folder = |terminal: &Terminal| terminal.folder().map(|folder| name(Path::new(folder)));
        let title = self.with_terminal(|terminal| told(terminal).or_else(|| folder(terminal)));
        // A tab that comes back has no shell before somebody looks at it.
        let waiting = || self.first_folder().map(|folder| name(&folder));
        title.unwrap_or_else(waiting)
    }

    /// The folder of the shell, if it is one of this computer.
    #[must_use]
    pub fn folder(&self) -> Option<PathBuf> {
        self.told_folder().filter(|folder| folder.is_dir())
    }

    /// The same without a look at the disk, which could take long in the folder of another computer.
    #[must_use]
    pub fn told_folder(&self) -> Option<PathBuf> {
        let folder = self.with_terminal(|terminal| Some(terminal.folder()?.into()));
        folder.flatten().or_else(|| self.first_folder())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_title_of_a_shell_that_only_says_where_it_is_names_nothing() {
        assert!(is_place("ann@desk:~/recipes", "ann"));
        assert!(!is_place("ann@desk:~ - Vim", "ann"));
        assert!(!is_place("ann@desk", "ann"));
        assert!(!is_place("bob@desk:~", "ann"));
        assert!(!is_place("@desk:~", ""), "nobody knows who sits here");
        assert!(!is_place("Review the menu", "ann"));
    }

    #[test]
    fn of_a_command_only_the_program_is_named() {
        assert_eq!(first_word("/usr/bin/claude --key secret"), "claude");
        assert_eq!(first_word("  make test"), "make");
        assert_eq!(first_word(""), "");
    }
}
