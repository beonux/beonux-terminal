// SPDX-License-Identifier: MIT OR Apache-2.0
//! The window on a working day: agents and servers in two projects.

use std::fs::{create_dir_all, write};

use gtk::prelude::*;

use crate::acts::act;
use crate::looks::{dark, PROMPT};
use crate::stage::Stage;

const REVIEW: &str = "● \x1b[1mRan\x1b[m \x1b[34mgit\x1b[m diff -- demo/snake.mjs && \x1b[34mgit\x1b[m status \x1b[33m--short\x1b[m\n  ⎿  diff --git a/demo/snake.mjs b/demo/snake.mjs\n     +16 lines (ctrl+o to expand)\n\n● \x1b[1m## Review summary\x1b[m\n\n  The change adds \x1b[35m--size 32x18\x1b[m to pick the board,\n  turning \x1b[35mWIDTH\x1b[m and \x1b[35mHEIGHT\x1b[m from consts into lets.\n\n  - A \x1b[35m1x1\x1b[m board passes the check and hangs\n    the game: \x1b[35mplaceFood()\x1b[m finds no free cell.\n  - The header never mentions \x1b[35m--size\x1b[m.\n\n  \x1b[1mVerdict:\x1b[m close, but it needs a bounds check.\n";
const SERVER: &str = "\x1b[32mVITE v8.0.0\x1b[m  ready in \x1b[1m212 ms\x1b[m\n\n  \x1b[32m➜\x1b[m  \x1b[1mLocal:\x1b[m   \x1b[34mhttp://localhost:5173/\x1b[m\n  ➜  Network: use --host to expose\n";

/// Folder, title and what the program says, of the sessions after the first.
const SESSIONS: [[&str; 3]; 4] = [
    [
        "snake",
        "Add high scores",
        "\x1b]7501;state=blocked:kind=permission:app=claude\x07",
    ],
    ["website", "Fix flaky e2e test", "\x1b]9;4;3\x07"],
    [
        "website",
        "Docs dev server",
        "\x1b]7501;state=done:app=claude\x07",
    ],
    ["website", "Write CLI docs", "\x1b]9;4;1;62\x07"],
];

pub fn shows_a_working_day() {
    let is_dark = std::env::var_os("LIGHT").is_none();
    dark(is_dark);
    let stage = Stage::new("day", PROMPT);
    for project in ["snake", "website"] {
        create_dir_all(stage.home.join(project).join(".git")).unwrap();
    }
    tell(&stage, ["snake", "Review --size flag", REVIEW]);
    act(&stage, "shell-below");
    stage.wait("its shell", Stage::has_prompt);
    tell(&stage, ["snake", "npm run dev", SERVER]);
    for session in SESSIONS {
        act(&stage, "new-tab");
        stage.wait("its shell", Stage::has_prompt);
        tell(&stage, session);
    }
    stage.window.choose(0);
    act(&stage, "go-up");
    stage.settle();
    assert_eq!(stage.view().title().as_deref(), Some("Review --size flag"));
    look_at(&stage, if is_dark { "dark" } else { "light" });
}

/// Lets a stand-in for a program say this under this title.
fn tell(stage: &Stage, [folder, title, body]: [&str; 3]) {
    let program = match title {
        "npm run dev" | "Docs dev server" => "node",
        "Fix flaky e2e test" => "codex",
        _ => "claude",
    };
    let (home, bin) = (stage.home.display(), stage.home.join("bin"));
    let text = stage.home.join(title.replace([' ', '-'], "_"));
    let says = format!("\x1b[H\x1b[2J\x1b]0;{title}\x07\x1b[?25l{body}");
    write(&text, says).unwrap();
    create_dir_all(&bin).unwrap();
    write(
        bin.join(program),
        "#!/bin/sh\ncat \"$TEXT\"; exec sleep 600\n",
    )
    .unwrap();
    let text = text.display();
    let line = format!("chmod +x {home}/bin/*; export PATH={home}/bin:$PATH TEXT={text}; cd {home}/{folder}; clear\r{program}\r");
    stage.view().write(line.into_bytes());
    stage.wait(title, |stage| {
        stage.view().title().as_deref() == Some(title)
    });
    stage.settle();
}

/// The wide window, a narrow one, and the list over it.
fn look_at(stage: &Stage, look: &str) {
    stage.shoot(&format!("day-{look}"));
    stage.wait("a narrow window", |stage| {
        stage.window.window.set_default_size(480, 480);
        stage.window.window.width() == 480
    });
    stage.shoot(&format!("narrow-{look}"));
    act(stage, "list");
    stage.shoot(&format!("over-{look}"));
    stage.window.choose(2);
    assert!(
        stage.list().is_none(),
        "the list goes when a session is chosen"
    );
}
