// SPDX-License-Identifier: MIT OR Apache-2.0
//! The file that remembers the windows.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use beonux_terminal::places::{Place, Tab, Window};
use beonux_terminal_app::keeper::Keeper;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// A place of its own for each test.
fn place(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("keeper");
    let place = folder.join(name).join("deep").join("windows");
    let _ = std::fs::remove_file(&place);
    place
}

fn windows() -> Vec<Window> {
    let place = Place::shell(Path::new("/tmp"));
    let tabs = vec![Tab {
        place,
        used: 0,
        name: String::new(),
    }];
    vec![Window {
        size: (987, 610),
        seen: 0,
        tabs,
    }]
}

#[test]
fn windows_come_back_once_after_a_run_that_was_cut_off() {
    let place = place("cut");
    let first = Keeper::default();
    assert!(!first.is_on());
    assert_eq!(first.begin(place.clone()), vec![]);
    first.keep(&windows());
    let next = Keeper::default();
    assert_eq!(next.begin(place.clone()), windows());
    // Should they end this run too, the next one starts without them.
    assert!(!place.exists());
    assert_eq!(Keeper::default().begin(place), vec![]);
}

#[test]
fn nothing_is_left_after_the_last_window() {
    let place = place("last");
    let keeper = Keeper::default();
    keeper.begin(place.clone());
    keeper.keep(&windows());
    assert!(place.exists());
    keeper.keep(&[]);
    assert!(!place.exists());
}

#[test]
fn nobody_else_can_read_the_file() {
    let place = place("private");
    let keeper = Keeper::default();
    keeper.begin(place.clone());
    keeper.keep(&windows());
    let rights = |path: &Path| path.metadata().unwrap().permissions().mode() & 0o777;
    assert_eq!(rights(&place), 0o600);
    assert_eq!(rights(place.parent().unwrap()), 0o700);
}

#[test]
fn a_shell_that_was_killed_changes_nothing_for_a_while() {
    let place = place("killed");
    let keeper = Keeper::default();
    keeper.begin(place.clone());
    keeper.keep(&windows());
    keeper.wait_for_the_end();
    keeper.keep(&[]);
    assert!(place.exists() && !keeper.rest().is_zero());
}

#[test]
fn a_file_that_makes_no_sense_opens_nothing() {
    let place = place("nonsense");
    std::fs::create_dir_all(place.parent().unwrap()).unwrap();
    std::fs::write(&place, "what is this\n").unwrap();
    assert_eq!(Keeper::default().begin(place.clone()), vec![]);
    assert!(!place.exists());
}
