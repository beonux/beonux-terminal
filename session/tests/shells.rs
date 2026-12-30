// SPDX-License-Identifier: MIT OR Apache-2.0
//! Real shells in a real terminal, each with an empty home folder of its own.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use beonux_terminal::block::{Block, Stage};
use beonux_terminal::colours::Theme;
use beonux_terminal::terminal::Terminal;
use beonux_terminal_session::{shell, Line, Size};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

const STARTER: &str = env!("CARGO_BIN_EXE_beonux-terminal-start");
const SIZE: Size = Size {
    rows: 24,
    columns: 80,
    width: 0,
    height: 0,
};
/// Long enough for a busy computer. A test that works never waits for it.
const PATIENCE: Duration = Duration::from_secs(20);

struct Session {
    terminal: Terminal,
    line: Line,
    child: Child,
    output: Receiver<Vec<u8>>,
    home: PathBuf,
}

impl Session {
    fn start(name: &str, program: &str, files: &[(&str, &str)]) -> Self {
        Self::start_with(name, program, files, None)
    }

    /// `own` is the folder inside the home where zsh finds its files.
    fn start_with(name: &str, program: &str, files: &[(&str, &str)], own: Option<&str>) -> Self {
        let home = std::env::temp_dir().join(format!("beonux-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        for (file, text) in files {
            std::fs::create_dir_all(home.join(file).parent().unwrap()).unwrap();
            std::fs::write(home.join(file), text).unwrap();
        }
        let own = own.map(|folder| home.join(folder).into_os_string());
        let ours = Path::new(env!("CARGO_MANIFEST_DIR")).join("shell");
        let mut command = shell::command(Path::new(program), &ours, own.as_deref());
        shell::introduce(&mut command);
        for name in [
            "XDG_CONFIG_HOME",
            "XDG_DATA_HOME",
            "STARSHIP_CONFIG",
            "PROMPT_COMMAND",
        ] {
            command.env_remove(name);
        }
        command.env("HOME", &home).current_dir(&home);
        Self::connect(command, home)
    }

    fn connect(command: Command, home: PathBuf) -> Self {
        let (line, child) = Line::start(STARTER.as_ref(), &command, SIZE).unwrap();
        let mut reader = line.try_clone().unwrap();
        let (sender, output) = channel();
        std::thread::spawn(move || {
            let mut bytes = [0; 4096];
            while let Ok(length @ 1..) = reader.read(&mut bytes) {
                if sender.send(bytes[..length].to_vec()).is_err() {
                    break;
                }
            }
        });
        let theme = Theme {
            text: [0; 3],
            ground: [9; 3],
            cursor: [0; 3],
            numbered: [[0; 3]; 16],
        };
        let terminal = Terminal::new(SIZE.rows.into(), SIZE.columns.into(), 100, theme);
        Self {
            terminal,
            line,
            child,
            output,
            home,
        }
    }

    /// Reads until this is so, and answers what the program asks.
    fn wait(&mut self, what: &str, is_so: impl Fn(&Terminal) -> bool) {
        let end = Instant::now() + PATIENCE;
        while !is_so(&self.terminal) {
            let left = end.saturating_duration_since(Instant::now());
            let Ok(bytes) = self.output.recv_timeout(left) else {
                panic!("no {what}:\n{}", self.text());
            };
            self.terminal.write(&bytes);
            let answers = self.terminal.take_answers();
            self.line.write_all(&answers).unwrap();
        }
    }

    /// Takes a new size, and gives the shell the time to draw its prompt again.
    fn resize(&mut self, rows: u16, columns: u16) {
        self.set_size(rows, columns);
        self.listen(100);
    }

    fn set_size(&mut self, rows: u16, columns: u16) {
        self.terminal.resize(rows.into(), columns.into());
        let size = Size {
            rows,
            columns,
            ..SIZE
        };
        self.line.resize(size).unwrap();
    }

    /// Reads until nothing comes for this many milliseconds.
    fn listen(&mut self, quiet: u64) {
        while let Ok(bytes) = self.output.recv_timeout(Duration::from_millis(quiet)) {
            self.terminal.write(&bytes);
        }
    }

    fn text(&self) -> String {
        let screen = self.terminal.screen();
        let lines = screen.numbers().filter_map(|number| screen.line(number));
        lines.map(|line| format!("{}\n", line.text)).collect()
    }

    /// Types a command and waits until it has ended.
    fn run(&mut self, command: &str) -> Block {
        self.wait("prompt", |terminal| {
            terminal
                .blocks()
                .last()
                .is_some_and(|block| block.stage == Stage::Asking)
        });
        let number = self.terminal.blocks().last().unwrap().number;
        self.line
            .write_all(format!("{command}\r").as_bytes())
            .unwrap();
        let has_ended = move |terminal: &Terminal| {
            let block = terminal.blocks().numbered(number);
            block.is_some_and(|block| matches!(block.stage, Stage::Ended { .. }))
        };
        self.wait("end of the command", has_ended);
        self.terminal.blocks().numbered(number).unwrap().clone()
    }

    fn exit(block: &Block) -> Option<i32> {
        match block.stage {
            Stage::Ended { exit, .. } => exit,
            _ => None,
        }
    }

    /// What every shell must do.
    fn check(mut self) -> Self {
        let block = self.run("echo one two");
        assert_eq!(
            (block.command.as_str(), Self::exit(&block)),
            ("echo one two", Some(0))
        );
        assert!(self.text().contains("\none two\n"), "{}", self.text());
        let block = self.run("sh -c 'exit 3'");
        assert_eq!(
            (block.command.as_str(), Self::exit(&block)),
            ("sh -c 'exit 3'", Some(3))
        );
        std::fs::create_dir_all(self.home.join("a b%é")).unwrap();
        self.run("cd 'a b%é'");
        let folder = self.home.join("a b%é");
        self.wait("folder", |terminal| {
            terminal.folder().map(Path::new) == Some(&folder)
        });
        self
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.home);
    }
}

#[test]
fn zsh_marks_its_commands() {
    let mut session = Session::start(
        "zsh",
        "/usr/bin/zsh",
        &[(".zshrc", "PS1='zsh> '\nRPROMPT=right\n")],
    )
    .check();
    // The files of the person were read, and their folder is not ours.
    assert!(session.text().contains("zsh> "));
    session.run("echo \"[${ZDOTDIR-none}]\"");
    assert!(session.text().contains("\n[none]\n"), "{}", session.text());
}

#[test]
fn zsh_keeps_the_folder_that_the_person_has_chosen() {
    let files = [
        ("zsh/.zshenv", "early=yes\n"),
        ("zsh/.zshrc", "PS1=\"$early> \"\n"),
    ];
    let mut session = Session::start_with("zdotdir", "/usr/bin/zsh", &files, Some("zsh")).check();
    assert!(session.text().contains("yes> "), "{}", session.text());
    session.run("echo \"[${ZDOTDIR#$HOME/}]\"");
    assert!(session.text().contains("\n[zsh]\n"), "{}", session.text());
}

#[test]
fn bash_marks_its_commands() {
    let mut session = Session::start(
        "bash",
        "/usr/bin/bash",
        &[(".bashrc", "PS1='bash> '\nPROMPT_COMMAND='seen=yes'\n")],
    )
    .check();
    assert!(session.text().contains("bash> "));
    session.run("echo \"[$seen]\"");
    assert!(session.text().contains("\n[yes]\n"), "{}", session.text());
}

#[test]
fn fish_marks_its_commands_itself() {
    Session::start("fish", "/usr/bin/fish", &[]).check();
}

#[test]
fn a_program_learns_the_size_of_its_terminal() {
    let mut command = Command::new("/bin/sh");
    command.args(["-c", "stty size; read -r _; stty size"]);
    let home = std::env::temp_dir().join(format!("beonux-size-{}", std::process::id()));
    let mut session = Session::connect(command, home);
    session.wait("size", |terminal| {
        terminal.screen().line(0).unwrap().text.starts_with("24 80")
    });
    session
        .line
        .resize(Size {
            rows: 30,
            columns: 99,
            ..SIZE
        })
        .unwrap();
    session.line.write_all(b"\r").unwrap();
    session.wait("new size", |terminal| {
        terminal.screen().line(2).unwrap().text.starts_with("30 99")
    });
}

#[test]
fn the_line_ends_when_the_program_ends() {
    let (mut line, mut child) =
        Line::start(STARTER.as_ref(), &Command::new("/bin/true"), SIZE).unwrap();
    let mut rest = Vec::new();
    line.read_to_end(&mut rest).unwrap();
    line.flush().unwrap();
    assert!(child.wait().unwrap().success());
}

#[test]
fn a_program_that_is_not_there_is_an_error() {
    assert!(Line::start(STARTER.as_ref(), &Command::new("/nowhere/shell"), SIZE).is_err());
}

#[test]
fn control_and_c_stops_what_runs_in_front() {
    let mut command = Command::new("/bin/sh");
    command.args([
        "-c",
        "trap 'echo stopped; exit' INT; echo ready; while :; do sleep 0.01; done",
    ]);
    let home = std::env::temp_dir().join(format!("beonux-stop-{}", std::process::id()));
    let mut session = Session::connect(command, home);
    session.wait("start", |terminal| {
        terminal.screen().line(0).unwrap().text.starts_with("ready")
    });
    session.line.write_all(b"\x03").unwrap();
    session.wait("end", |terminal| {
        terminal.screen().line(1).unwrap().text.ends_with("stopped")
    });
}

#[test]
fn a_program_ends_when_its_window_closes() {
    let command = Command::new("/bin/cat");
    let (line, mut child) = Line::start(STARTER.as_ref(), &command, SIZE).unwrap();
    // The starter needs a moment to lead a group of its own.
    let end = Instant::now() + PATIENCE;
    while child.try_wait().unwrap().is_none() {
        assert!(Instant::now() < end, "it still runs");
        line.hang_up(&child);
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_starter_says_what_is_wrong() {
    let without_words = Command::new(STARTER).output().unwrap();
    assert_eq!(without_words.status.code(), Some(2));
    let without_line = Command::new(STARTER).arg("/bin/true").output().unwrap();
    assert_eq!(without_line.status.code(), Some(127));
    assert!(String::from_utf8_lossy(&without_line.stderr).contains("/bin/true: "));
}

#[test]
fn a_prompt_of_two_lines_keeps_the_text_above_in_every_size() {
    let files = [(".zshrc", "precmd() { print }\nPROMPT=$'~\\n> '\n")];
    let mut session = Session::start("sizes", "/usr/bin/zsh", &files);
    for number in 1..=9 {
        session.run(&format!("echo result-{number}"));
    }
    for (rows, columns) in [(12, 80), (24, 80), (12, 60), (30, 100), (8, 80), (24, 80)] {
        session.resize(rows, columns);
        session.run(&format!("echo at-{rows}-{columns}"));
    }
    let text = session.text();
    let wanted = (1..=9).map(|number| format!("> echo result-{number}\nresult-{number}\n"));
    for wanted in wanted {
        assert!(text.contains(&wanted), "no {wanted}:\n{text}");
    }
}

#[test]
fn a_program_is_looked_for_in_the_folders_of_the_path() {
    let is_there = |command: &Command| Line::start(STARTER.as_ref(), command, SIZE).is_ok();
    assert!(is_there(&Command::new("true")));
    assert!(!is_there(&Command::new("beonux-no-such-program")));
    assert!(is_there(
        Command::new("true").env("PATH", "/nowhere:/usr/bin")
    ));
    assert!(!is_there(Command::new("true").env("PATH", "/nowhere")));
    assert!(!is_there(Command::new("true").env_remove("PATH")));
}

#[test]
fn without_the_starter_there_is_an_error() {
    let started = Line::start("/no/starter".as_ref(), &Command::new("/bin/true"), SIZE);
    assert!(started.is_err());
}

#[test]
fn the_starter_says_that_a_program_does_not_run() {
    // A folder is no program, but only the attempt shows that this file is none either.
    let home = std::env::temp_dir().join(format!("beonux-damaged-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("damaged"), "").unwrap();
    let mut session = Session::connect(Command::new(home.join("damaged")), home);
    session.wait("words", |terminal| {
        terminal
            .screen()
            .line(0)
            .unwrap()
            .text
            .starts_with("beonux-terminal-start: ")
    });
    assert_eq!(session.child.wait().unwrap().code(), Some(127));
}

#[test]
fn the_shell_of_the_person_is_an_absolute_path() {
    assert_eq!(
        shell::usual(Some("/usr/bin/fish".into())),
        Path::new("/usr/bin/fish")
    );
    assert_eq!(shell::usual(Some("fish".into())), Path::new("/bin/sh"));
    assert_eq!(shell::usual(None), Path::new("/bin/sh"));
}

#[test]
fn a_prompt_that_begins_with_an_empty_line_keeps_the_text_above() {
    let files = [(".zshrc", "PROMPT=$'\\n~\\n> '\n")];
    for sizes in [
        [(12, 80), (24, 80)],
        [(8, 80), (13, 80)],
        [(9, 80), (24, 80)],
    ] {
        let mut session = Session::start("empty-line", "/usr/bin/zsh", &files);
        for (at, (rows, columns)) in sizes.into_iter().enumerate() {
            session.resize(rows, columns);
            session.run(&format!("nothing-{at}"));
        }
        session.resize(30, 80);
        session.run("echo end");
        let text = session.text();
        for at in 0..2 {
            assert!(
                text.contains(&format!("> nothing-{at}\nzsh: command")),
                "{sizes:?}:\n{text}"
            );
        }
    }
}

#[test]
fn a_window_that_grows_during_a_prompt_keeps_the_text_above() {
    let files = [(".zshrc", "precmd() { sleep 0.02 }\nPROMPT=$'\\n~\\n> '\n")];
    let mut session = Session::start("growing", "/usr/bin/zsh", &files);
    session.run("echo start");
    let mut lost = Vec::new();
    for at in 0..40_u16 {
        session.resize(10, 80);
        session
            .line
            .write_all(format!("nothing-{at}\r").as_bytes())
            .unwrap();
        session.listen(u64::from(at));
        for rows in 11..24 {
            session.set_size(rows, 80);
            session.listen(1);
        }
        session.listen(150);
        if !session
            .text()
            .contains(&format!("> nothing-{at}\nzsh: command"))
        {
            lost.push(at);
        }
    }
    assert!(lost.is_empty(), "{lost:?}:\n{}", session.text());
}
