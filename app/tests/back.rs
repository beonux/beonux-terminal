// SPDX-License-Identifier: MIT OR Apache-2.0
//! The whole program, ended in the middle and started again.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use gtk::gio;
use gtk::glib::Variant;
use gtk::prelude::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

/// A home folder and a name of its own.
struct Trial {
    home: PathBuf,
    name: String,
}

impl Trial {
    fn new(name: &str) -> Self {
        // Never in front of the person who works here.
        let is_hidden = std::env::var_os("BEONUX_HIDDEN").is_some();
        assert!(is_hidden, "run this with scripts/hidden_screen.sh");
        let folder = format!("back-{name}-{}", std::process::id());
        let home = Path::new(env!("CARGO_TARGET_TMPDIR")).join(folder);
        std::fs::create_dir_all(home.join("work")).unwrap();
        let home = home.canonicalize().unwrap();
        let name = format!("org.beonux.{name}");
        Self { home, name }
    }

    fn start(&self, words: &[&str]) -> Child {
        let mut command = Command::new(env!("CARGO_BIN_EXE_beonux-terminal"));
        command.args(["--class", &self.name]).args(words);
        command
            .env("HOME", &self.home)
            .env("SHELL", "/usr/bin/bash");
        command.env("XDG_STATE_HOME", &self.home);
        command.current_dir(&self.home).spawn().unwrap()
    }

    fn file(&self) -> PathBuf {
        let name = format!("beonux-terminal/{}.windows", self.name);
        self.home.join(name)
    }

    /// How many lines of the file begin with this word.
    fn count(&self, word: &str) -> usize {
        let text = std::fs::read_to_string(self.file()).unwrap_or_default();
        text.lines().filter(|line| line.starts_with(word)).count()
    }

    /// Does one of the acts of the first window, as the desktop does.
    fn act(&self, name: &str) {
        let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).unwrap();
        let place = format!("/{}/window/1", self.name.replace('.', "/"));
        let nothing: Vec<Variant> = Vec::new();
        let data = HashMap::<String, Variant>::new();
        let words = (name, nothing, data).to_variant();
        bus.call_sync(
            Some(&self.name),
            &place,
            "org.gtk.Actions",
            "Activate",
            Some(&words),
            None,
            gio::DBusCallFlags::NONE,
            5000,
            gio::Cancellable::NONE,
        )
        .unwrap();
    }
}

fn wait(what: &str, mut is_so: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !is_so() {
        assert!(Instant::now() < end, "no {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The folders of all shells of this process.
fn folders(terminal: &Child) -> Vec<PathBuf> {
    let children = format!("/proc/{0}/task/{0}/children", terminal.id());
    let children = std::fs::read_to_string(children).unwrap_or_default();
    let children = children.split_whitespace();
    let folder = |child: &str| std::fs::read_link(format!("/proc/{child}/cwd")).ok();
    children.filter_map(folder).collect()
}

fn kill(mut terminal: Child) {
    terminal.kill().unwrap();
    terminal.wait().unwrap();
}

#[test]
fn windows_come_back_after_a_crash() {
    let trial = Trial::new("Crash");
    let work = trial.home.join("work");
    let first = trial.start(&["--directory", work.to_str().unwrap()]);
    wait("a shell", || folders(&first) == [work.clone()]);
    wait("a file", || trial.count("window") == 1);
    trial.act("shell-beside");
    let has_both = || trial.count("shell") == 2 && trial.count("beside 5") == 1;
    wait("two shells", || folders(&first).len() == 2);
    wait("both in the file", has_both);
    kill(first);
    let second = trial.start(&[]);
    wait("both again", || {
        folders(&second) == [work.clone(), work.clone()]
    });
    wait("a new file", has_both);
    kill(second);
}

#[test]
fn a_window_that_was_closed_does_not_come_back() {
    let trial = Trial::new("Closed");
    let work = trial.home.join("work");
    let mut first = trial.start(&["--directory", work.to_str().unwrap()]);
    wait("a file", || trial.count("shell") == 1);
    trial.act("close-tab");
    wait("the end", || first.try_wait().unwrap().is_some());
    assert!(!trial.file().exists());
    let second = trial.start(&[]);
    wait("a usual start", || folders(&second) == [trial.home.clone()]);
    kill(second);
}
