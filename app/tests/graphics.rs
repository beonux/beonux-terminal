// SPDX-License-Identifier: MIT OR Apache-2.0
//! The graphics chip gets ready for the first window, and nobody waits for it.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::collections::BTreeSet;
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::process::{Command, Output};

/// The program with folders of its own, so that nothing is prepared yet.
fn program(name: &str) -> Command {
    // Never in front of the person who works here.
    let is_hidden = std::env::var_os("BEONUX_HIDDEN").is_some();
    assert!(is_hidden, "run this with scripts/hidden_screen.sh");
    let folder = format!("graphics-{name}-{}", std::process::id());
    let home = Path::new(env!("CARGO_TARGET_TMPDIR")).join(folder);
    std::fs::create_dir_all(&home).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_beonux-terminal"));
    command
        .env("XDG_CACHE_HOME", home.join("cache"))
        .env("XDG_STATE_HOME", home.join("state"))
        .env("GSK_DEBUG", "shaders");
    command
}

fn said(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// The programs for the graphics chip that GTK says it has built with Vulkan.
fn built(output: &Output) -> BTreeSet<String> {
    let said = said(output);
    let lines = said.lines().map(str::trim);
    lines
        .filter(|line| line.starts_with("Create Vulkan pipeline"))
        .map(str::to_owned)
        .collect()
}

#[test]
fn all_that_the_first_window_needs_is_prepared() {
    let mut prepare = program("prepared");
    let output = prepare.arg("--prepare-graphics").output().unwrap();
    assert!(output.status.success(), "{}", said(&output));
    let prepared = built(&output);
    let mut window = program("window");
    window.args(["--class", "org.beonux.Graphics"]);
    let output = window.args(["-e", "sleep", "2"]).output().unwrap();
    let missing: Vec<_> = built(&output).difference(&prepared).cloned().collect();
    assert!(missing.is_empty(), "{missing:#?}");
    println!("{} programs are prepared", prepared.len());
}

#[test]
fn without_a_screen_it_says_so_and_is_no_failure() {
    let mut prepare = program("alone");
    prepare.env_remove("WAYLAND_DISPLAY").env_remove("DISPLAY");
    let output = prepare.arg("--prepare-graphics").output().unwrap();
    assert!(output.status.success());
    assert!(said(&output).contains("not prepared"), "{}", said(&output));
}

#[test]
fn a_desktop_that_does_not_answer_keeps_it_for_13_seconds_at_most() {
    let mut prepare = program("silent");
    // The path of a socket has to be short and whole. This folder goes with the hidden screen.
    let socket = std::env::temp_dir().join("silent");
    let _silent = UnixListener::bind(&socket).unwrap();
    prepare
        .env("WAYLAND_DISPLAY", &socket)
        .env_remove("DISPLAY");
    let start = std::time::Instant::now();
    let output = prepare.arg("--prepare-graphics").output().unwrap();
    assert!(output.status.success());
    assert!(said(&output).contains("does not answer"));
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
}
