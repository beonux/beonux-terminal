// SPDX-License-Identifier: MIT OR Apache-2.0
//! A shell in a terminal that nobody sees.
#![allow(dead_code)]

use beonux_terminal::block::{Block, Stage};
use beonux_terminal::colours::Theme;
use beonux_terminal::terminal::Terminal;
use beonux_terminal_session::{shell, Line, Size};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

pub const STARTER: &str = env!("CARGO_BIN_EXE_beonux-terminal-start");
pub const SIZE: Size = Size {
    rows: 24,
    columns: 80,
    width: 0,
    height: 0,
};
/// Long enough for a busy computer. A test that works never waits for it.
pub const PATIENCE: Duration = Duration::from_secs(20);

/// Where the homes are: in memory if there is such a place. Shells wait until their history is on
/// the disk, and a disk that is busy takes many seconds.
fn homes() -> PathBuf {
    let memory = PathBuf::from("/dev/shm");
    if memory.is_dir() {
        memory
    } else {
        std::env::temp_dir()
    }
}

/// A program in a terminal, without a window.
pub struct Session {
    pub terminal: Terminal,
    pub line: Line,
    pub child: Child,
    pub output: Receiver<Vec<u8>>,
    pub home: PathBuf,
}

impl Session {
    pub fn start(name: &str, program: &str, files: &[(&str, &str)]) -> Self {
        Self::start_with(name, program, files, None)
    }

    /// `own` is the folder inside the home where zsh finds its files.
    pub fn start_with(
        name: &str,
        program: &str,
        files: &[(&str, &str)],
        own: Option<&str>,
    ) -> Self {
        let home = homes().join(format!("beonux-{name}-{}", std::process::id()));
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
        // On Ubuntu zsh may ask a question about folders before its first prompt.
        command.env("skip_global_compinit", "1");
        // Where a package is built no language is set, and then a shell takes é for two signs.
        command.env("LC_ALL", "C.UTF-8");
        command.env("HOME", &home).current_dir(&home);
        Self::connect(command, home)
    }

    /// The same with a copy of a home folder that has all files of a person.
    pub fn start_in(name: &str, program: &str, model: &Path) -> Self {
        let home = homes().join(format!("beonux-{name}-{}", std::process::id()));
        let copied = Command::new("cp").arg("-r").args([model, &home]).status();
        assert!(copied.unwrap().success());
        let ours = Path::new(env!("CARGO_MANIFEST_DIR")).join("shell");
        let mut command = shell::command(Path::new(program), &ours, None);
        shell::introduce(&mut command);
        for (name, folder) in [
            ("CONFIG", ".config"),
            ("DATA", "data"),
            ("STATE", "state"),
            ("CACHE", "cache"),
        ] {
            command.env(format!("XDG_{name}_HOME"), home.join(folder));
        }
        command.env("HOME", &home).current_dir(&home);
        Self::connect(command, home)
    }

    pub fn connect(command: Command, home: PathBuf) -> Self {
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
    pub fn wait(&mut self, what: &str, is_so: impl Fn(&Terminal) -> bool) {
        let end = Instant::now() + PATIENCE;
        while !is_so(&self.terminal) {
            let left = end.saturating_duration_since(Instant::now());
            let Ok(bytes) = self.output.recv_timeout(left) else {
                panic!("no {what}:\n{}", self.text());
            };
            self.hear(&bytes);
        }
    }

    /// Takes a new size, and gives the shell the time to draw its prompt again.
    pub fn resize(&mut self, rows: u16, columns: u16) {
        self.set_size(rows, columns);
        self.listen(100);
    }

    pub fn set_size(&mut self, rows: u16, columns: u16) {
        self.terminal.resize(rows.into(), columns.into());
        let size = Size {
            rows,
            columns,
            ..SIZE
        };
        self.line.resize(size).unwrap();
    }

    /// Reads until nothing comes for this many milliseconds.
    pub fn listen(&mut self, quiet: u64) {
        // Some programs draw a clock and are never quiet.
        let end = Instant::now() + Duration::from_millis(quiet * 5);
        while let Ok(bytes) = self.output.recv_timeout(Duration::from_millis(quiet)) {
            self.hear(&bytes);
            if Instant::now() > end {
                break;
            }
        }
    }

    /// Takes what the program has written, and answers what it asks.
    fn hear(&mut self, bytes: &[u8]) {
        self.terminal.write(bytes);
        // It fails when the program has ended, and then nobody waits for an answer.
        let _ = self.line.write_all(&self.terminal.take_answers());
    }

    pub fn text(&self) -> String {
        let screen = self.terminal.screen();
        let lines = screen.numbers().filter_map(|number| screen.line(number));
        lines.map(|line| format!("{}\n", line.text)).collect()
    }

    /// Types a command and waits until it has ended.
    pub fn run(&mut self, command: &str) -> Block {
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

    pub fn exit(block: &Block) -> Option<i32> {
        match block.stage {
            Stage::Ended { exit, .. } => exit,
            _ => None,
        }
    }

    /// What every shell must do.
    pub fn check(mut self) -> Self {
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
