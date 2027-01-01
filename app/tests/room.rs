// SPDX-License-Identifier: MIT OR Apache-2.0
//! A computer that has no room for another window.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::process::{Child, Command};
use std::sync::{Mutex, PoisonError};
use std::thread::sleep;
use std::time::Duration;

/// Both tests use the one name of the app, so they take turns.
static TURN: Mutex<()> = Mutex::new(());

/// The program, which may have so few files open that ten windows need more.
fn start() -> Child {
    // Never in front of the person who works here.
    let is_hidden = std::env::var_os("BEONUX_HIDDEN").is_some();
    assert!(is_hidden, "run this with scripts/hidden_screen.sh");
    let program = env!("CARGO_BIN_EXE_beonux-terminal");
    let mut command = Command::new("sh");
    command.args(["-c", "ulimit -n 200; exec \"$0\" -e sleep 60", program]);
    command.spawn().unwrap()
}

/// Opens one more tab in the first window, as the menu does. Whether the program answered.
fn open_tab() -> bool {
    let mut call = Command::new("gdbus");
    call.args(["call", "--session", "--timeout", "5", "--dest"]);
    call.args(["org.beonux.Terminal", "--object-path"]);
    call.args(["/org/beonux/Terminal/window/1", "--method"]);
    call.args(["org.gtk.Actions.Activate", "new-tab", "[]", "{}"]);
    call.output().unwrap().status.success()
}

#[test]
fn tabs_too_many_are_refused_and_the_others_live_on() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let mut first = start();
    sleep(Duration::from_secs(2));
    for _ in 0..50 {
        if !open_tab() {
            break;
        }
        sleep(Duration::from_millis(100));
    }
    sleep(Duration::from_secs(1));
    let end = first.try_wait().unwrap();
    let _ = first.kill();
    let _ = first.wait();
    assert_eq!(end, None, "the window is gone, and every shell with it");
}

#[test]
fn a_window_too_many_is_refused_and_the_others_live_on() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let mut first = start();
    // The first one opens the windows of all others.
    sleep(Duration::from_secs(2));
    // Each of the others ends as soon as its window is open, or refused.
    let others: Vec<Child> = (0..12).map(|_| start()).collect();
    let ends = others.into_iter().map(|mut other| other.wait().unwrap());
    let opened = ends.filter(|end| end.success()).count();
    sleep(Duration::from_secs(1));
    let end = first.try_wait().unwrap();
    let _ = first.kill();
    let _ = first.wait();
    assert_eq!(end, None, "the windows are gone");
    assert!((1..12).contains(&opened), "{opened} more windows");
}
