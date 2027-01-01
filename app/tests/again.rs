// SPDX-License-Identifier: MIT OR Apache-2.0
//! A second start at the moment when the first program ends and still holds its name.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::process::{Child, Command};
use std::thread::sleep;
use std::time::{Duration, Instant};

use gtk::gio;

const APP: &str = "org.beonux.Terminal";
const WINDOW: &str = "/org/beonux/Terminal/window/1";

/// Whether a program with this name answers on the bus, and has a window.
fn has_window(bus: &gio::DBusConnection) -> bool {
    let answer = bus.call_sync(
        Some(APP),
        WINDOW,
        "org.gtk.Actions",
        "List",
        None,
        None,
        gio::DBusCallFlags::NO_AUTO_START,
        500,
        gio::Cancellable::NONE,
    );
    answer.is_ok()
}

fn wait_for_window(bus: &gio::DBusConnection) -> bool {
    let begun = Instant::now();
    while !has_window(bus) {
        if begun.elapsed() > Duration::from_secs(20) {
            return false;
        }
        sleep(Duration::from_millis(50));
    }
    true
}

fn start() -> Child {
    let mut program = Command::new(env!("CARGO_BIN_EXE_beonux-terminal"));
    program.args(["-e", "sleep", "60"]).spawn().unwrap()
}

#[test]
fn a_window_comes_while_the_old_program_ends() {
    // Never in front of the person who works here.
    let is_hidden = std::env::var_os("BEONUX_HIDDEN").is_some();
    assert!(is_hidden, "run this with scripts/hidden_screen.sh");
    let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).unwrap();
    let mut old = start();
    assert!(wait_for_window(&bus), "no first window");
    // It holds its name and answers nobody, as at its end. That lasts a few thousandths of a second,
    // and here until the second one has asked.
    let id = old.id().to_string();
    let halt = Command::new("kill").args(["-STOP", &id]).status();
    assert!(halt.unwrap().success());
    let mut new = start();
    sleep(Duration::from_millis(500));
    old.kill().unwrap();
    old.wait().unwrap();
    let is_there = wait_for_window(&bus);
    let _ = new.kill();
    let _ = new.wait();
    assert!(is_there, "no second window");
}
