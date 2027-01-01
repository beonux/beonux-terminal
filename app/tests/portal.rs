// SPDX-License-Identifier: MIT OR Apache-2.0
//! A desktop whose portal takes every question and answers none.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::thread::sleep;
use std::time::{Duration, Instant};

use beonux_terminal_app::portal::is_silent;
use gtk::gio;
use gtk::prelude::*;

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const SETTINGS: &str = "<node><interface name='org.freedesktop.portal.Settings'>\
    <method name='ReadAll'><arg type='as' direction='in'/><arg type='a{sa{sv}}' direction='out'/></method>\
    <property name='version' type='u' access='read'/></interface></node>";

/// Takes the name of the portal. Nothing here ever looks at the questions, so they wait.
fn stand_still(bus: &gio::DBusConnection) {
    let node = gio::DBusNodeInfo::for_xml(SETTINGS).unwrap();
    let settings = node.lookup_interface("org.freedesktop.portal.Settings");
    let settings = settings.unwrap();
    let place = "/org/freedesktop/portal/desktop";
    let object = bus.register_object(place, &settings);
    let object = object.method_call(|_, _, _, _, _, _, _| ());
    let object = object.property(|_, _, _, _, _| 2.to_variant());
    object.build().unwrap();
    let flags = gio::BusNameOwnerFlags::REPLACE;
    gio::bus_own_name_on_connection(bus, PORTAL, flags, |_, _| (), |_, _| ());
}

/// What the desktop gives the program, as its file says.
fn memory_settings() -> Vec<(&'static str, &'static str)> {
    let file = include_str!("../data/org.beonux.Terminal.desktop");
    let line = file.lines().find(|line| line.starts_with("Exec=env "));
    let words = line.unwrap().split(' ').skip(1);
    let settings: Vec<_> = words.filter_map(|word| word.split_once('=')).collect();
    assert_eq!(settings.len(), 2, "{settings:?}");
    settings
}

/// Opens a window. What its program finds about the portals goes to this file.
fn open(name: &str) -> (Child, PathBuf) {
    let said = std::env::temp_dir().join(name);
    let words = "echo \"[$GDK_DEBUG][$BEONUX_GDK_DEBUG][$GLIBC_TUNABLES][$BEONUX_MEMORY]\" > \"$0\"; exec sleep 60";
    let mut window = Command::new(env!("CARGO_BIN_EXE_beonux-terminal"));
    let window = window
        .envs(memory_settings())
        .args(["-e", "sh", "-c", words])
        .arg(&said)
        .spawn()
        .unwrap();
    (window, said)
}

/// Waits until the program in the window has spoken, but not for ever.
fn said(file: &Path) -> String {
    let begun = Instant::now();
    loop {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        if !text.is_empty() || begun.elapsed() > Duration::from_secs(10) {
            return text;
        }
        sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_window_comes_when_the_desktop_does_not_answer() {
    // Never in front of the person who works here.
    let is_hidden = std::env::var_os("BEONUX_HIDDEN").is_some();
    assert!(is_hidden, "run this with scripts/hidden_screen.sh");
    let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).unwrap();
    let short = Duration::from_millis(200);
    assert!(
        !is_silent(&bus, "org.beonux.Nobody", short),
        "no portal is no silence"
    );
    stand_still(&bus);
    let end = Instant::now() + Duration::from_secs(5);
    while !is_silent(&bus, PORTAL, short) {
        assert!(Instant::now() < end, "the name is not ours");
    }

    let (mut old, first) = open("first");
    // Its programs do not hear of it.
    assert_eq!(said(&first), "[][][][]\n");
    // The next one finds a program that is open, and that one ends before it has answered.
    let halt = Command::new("kill")
        .args(["-STOP", &old.id().to_string()])
        .status();
    assert!(halt.unwrap().success());
    let (mut new, second) = open("second");
    sleep(Duration::from_millis(500));
    old.kill().unwrap();
    old.wait().unwrap();
    let second = said(&second);
    let _ = new.kill();
    let _ = new.wait();
    assert_eq!(
        second, "[][][][]\n",
        "no window after the one before had ended"
    );
}
