// SPDX-License-Identifier: MIT OR Apache-2.0
//! Real shells in a real terminal, each with an empty home folder of its own.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod support;

use beonux_terminal_session::{shell, Line, Size};
use std::fs::Permissions;
use std::io::{ErrorKind, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use support::{Session, PATIENCE, SIZE, STARTER};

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

/// As starship 1.27 does it: started late, it runs the older commands itself, and by then the code
/// that it has restored is lost again.
const LATE_STARSHIP: &str = r#"PS1='late> '
restore() { return "$1"; }
starship_precmd() {
  STARSHIP_CMD_STATUS=$?
  restore "$STARSHIP_CMD_STATUS"
  if [[ -n "$older" ]]; then eval "$older"; fi
}
take_over() {
  if [[ -z "${older-}" ]]; then older="$PROMPT_COMMAND" PROMPT_COMMAND=starship_precmd; fi
}
PROMPT_COMMAND=take_over
"#;

#[test]
fn bash_tells_the_code_also_when_starship_starts_late() {
    let mut session = Session::start("late", "/usr/bin/bash", &[(".bashrc", LATE_STARSHIP)]);
    session.run("true");
    for code in [3, 0, 4] {
        let block = session.run(&format!("sh -c 'exit {code}'"));
        assert_eq!(Session::exit(&block), Some(code));
    }
}

#[test]
fn a_restricted_bash_marks_its_commands_and_stays_restricted() {
    let files = [(".bashrc", "PS1='own> '\n")];
    // Fedora has no rbash. Bash is one as soon as it is called by this name.
    let folder = std::env::temp_dir().join(format!("beonux-rbash-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let program = folder.join("rbash");
    std::os::unix::fs::symlink("/usr/bin/bash", &program).unwrap();
    let mut session = Session::start("rbash", program.to_str().unwrap(), &files);
    let block = session.run("echo one two");
    assert_eq!(block.command, "echo one two");
    assert_eq!(Session::exit(&block), Some(0));
    let block = session.run("cd /");
    assert_eq!(Session::exit(&block), Some(1), "{}", session.text());
    assert!(session.text().contains("own> "));
    std::fs::remove_dir_all(folder).unwrap();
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
    let start = |program: &str| {
        let started = Line::start(STARTER.as_ref(), &Command::new(program), SIZE);
        started.map(drop).unwrap_err().kind()
    };
    assert_eq!(start("/nowhere/shell"), ErrorKind::NotFound);
    assert_eq!(start("no-program-has-this-name"), ErrorKind::NotFound);
    assert_eq!(start("/"), ErrorKind::NotFound, "a folder is no program");
    assert_eq!(start("/etc/passwd"), ErrorKind::PermissionDenied);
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
    // This file may run, but only the attempt shows that what it needs is not there.
    let home = std::env::temp_dir().join(format!("beonux-damaged-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    let file = home.join("damaged");
    std::fs::write(&file, "#!/nowhere/program\n").unwrap();
    std::fs::set_permissions(&file, Permissions::from_mode(0o700)).unwrap();
    let mut session = Session::connect(Command::new(file), home);
    // `env` says it in the place of the starter when these tests run in the background.
    let says_it =
        |text: &str| text.starts_with("beonux-terminal-start: ") || text.starts_with("env: ");
    session.wait("words", |terminal| {
        says_it(&terminal.screen().line(0).unwrap().text)
    });
    let code = session.child.wait().unwrap().code();
    assert!(matches!(code, Some(126 | 127)), "{code:?}");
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
        // A busy computer may need longer. What is lost never comes.
        let answer = format!("> nothing-{at}\nzsh: command");
        let mut more = 0..200;
        while !session.text().contains(&answer) && more.next().is_some() {
            session.listen(50);
        }
        if !session.text().contains(&answer) {
            lost.push(at);
        }
    }
    assert!(lost.is_empty(), "{lost:?}:\n{}", session.text());
}
