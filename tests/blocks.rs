// SPDX-License-Identifier: MIT OR Apache-2.0
//! Blocks: commands with their output, as the shell marks them.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod support;

use beonux_terminal::block::Stage;
use beonux_terminal::terminal::Mouse;
use support::{after, rows};

#[test]
fn the_folder_comes_from_the_shell() {
    let folder = |address: &str| {
        after(2, 5, &format!("\x1b]7;{address}\x07"))
            .folder()
            .map(String::from)
    };
    assert_eq!(
        folder("file://pc/home/a%20b/%C3%A9").as_deref(),
        Some("/home/a b/é")
    );
    for wrong in [
        "/home",
        "file://pc",
        "file://pc/%4",
        "file://pc/%+1",
        "file://pc/%0A",
        "file://pc/%FF",
    ] {
        assert_eq!(folder(wrong), None, "{wrong}");
    }
}

/// What a shell writes around one command.
fn command(typed: &str, output: &str, exit: u8) -> String {
    format!("\x1b]133;A\x07$ \x1b]133;B\x07{typed}\r\n\x1b]133;C\x07{output}\x1b]133;D;{exit}\x07")
}

#[test]
fn a_command_and_its_output_are_one_block() {
    assert!(after(2, 5, "").blocks().is_empty());
    let text = command("ls", "a\r\nb\r\n", 0) + &command("false", "", 1);
    let terminal = after(9, 20, &text);
    assert!(!terminal.blocks().is_empty());
    assert_eq!(terminal.blocks().len(), 2);
    assert_eq!(terminal.blocks().at(0).unwrap().command, "ls");
    let marks = |number| terminal.screen().line(number).unwrap().marks;
    assert_eq!([marks(0).block, marks(1).block, marks(3).block], [1, 0, 2]);
    assert_eq!(
        [marks(0).is_output, marks(1).is_output, marks(4).is_output],
        [false, true, true]
    );
    let ended = |number| match terminal.blocks().numbered(number).unwrap().stage {
        Stage::Ended { exit, .. } => exit,
        _ => panic!("it runs"),
    };
    assert_eq!([ended(1), ended(2)], [Some(0), Some(1)]);
    assert_eq!(terminal.blocks().numbered(1).unwrap().command, "ls");
}

#[test]
fn a_typed_command_is_known_even_when_it_wraps() {
    let terminal = after(9, 8, &command("echo one two three", "", 0));
    assert_eq!(
        terminal.blocks().last().unwrap().command,
        "echo one two three"
    );
}

#[test]
fn a_prompt_without_a_command_makes_no_block() {
    let prompt = "\x1b]133;A\x07$ \x1b]133;B\x07\r\n";
    let terminal = after(9, 20, &prompt.repeat(3));
    assert_eq!(terminal.blocks().numbered(1), None);
    assert_eq!(terminal.blocks().last().unwrap().stage, Stage::Asking);
}

#[test]
fn a_command_that_never_told_its_end_does_not_run_for_ever() {
    let terminal = after(9, 20, "\x1b]133;A\x07\x1b]133;C\x07\x1b]133;A\x07");
    assert!(matches!(
        terminal.blocks().numbered(1).unwrap().stage,
        Stage::Ended { exit: None, .. }
    ));
}

#[test]
fn a_program_in_the_whole_window_makes_no_blocks() {
    assert!(after(9, 20, "\x1b[?1049h\x1b]133;A\x07")
        .blocks()
        .last()
        .is_none());
}

#[test]
fn the_blocks_of_a_long_session_have_a_limit() {
    let terminal = after(
        2,
        9,
        &"\x1b]133;A\x07\x1b]133;C\x07\x1b]133;D;0\x07".repeat(10_001),
    );
    assert_eq!(terminal.blocks().numbered(1), None);
    assert!(terminal.blocks().numbered(2).is_some());
}

#[test]
fn a_block_keeps_its_place_at_a_new_width() {
    let mut terminal = after(
        9,
        20,
        &(command("ls", "a long line of text\r\n", 0) + &command("ls", "", 0)),
    );
    terminal.resize(9, 5);
    let blocks: Vec<_> = terminal
        .screen()
        .numbers()
        .map(|n| terminal.screen().line(n).unwrap().marks.block)
        .filter(|&block| block > 0)
        .collect();
    assert_eq!(blocks, [1, 2]);
}

#[test]
fn a_command_that_the_shell_tells_goes_before_the_screen() {
    let told = "\x1b]133;A\x07$ \x1b]133;B\x07ls    right side\r\n\x1b]133;C;cmdline_url=ls%20-a%3B%C3%A9\x07";
    assert_eq!(
        after(9, 40, told).blocks().last().unwrap().command,
        "ls -a;é"
    );
}

#[test]
fn marks_without_a_prompt_make_no_block() {
    let terminal = after(4, 20, "\x1b]133;C\x07one\x1b]133;D;0\x07");
    assert!(terminal.blocks().last().is_none());
    // The second end and the second start of the same command say nothing new.
    let text = "\x1b]133;A\x07$ \x1b]133;B\x07ls\x1b]133;C\x07\x1b]133;C;cmdline_url=other\x07\
                \x1b]133;D;1\x07\x1b]133;D;2\x07";
    let terminal = after(4, 20, text);
    let last = terminal.blocks().last().unwrap();
    assert_eq!(last.command, "ls");
    assert!(matches!(last.stage, Stage::Ended { exit: Some(1), .. }));
}

#[test]
fn a_program_that_was_killed_leaves_no_mouse_at_the_prompt() {
    let killed =
        "\x1b]133;A\x07before\x1b]133;B\x07\x1b]133;C\x07\x1b[?1049h\x1b[?25l\x1b[?1003;1006;1004h";
    let mut terminal = after(4, 20, killed);
    assert_eq!(terminal.modes().mouse, Mouse::Everything);
    terminal.write(b"\x1b]133;D;137\x07\x1b[?2004h\x1b]133;A\x07$ ");
    assert!(!terminal.is_alternate());
    assert_eq!(rows(&terminal)[0], "before$");
    let modes = terminal.modes();
    assert_eq!(modes.mouse, Mouse::Nothing);
    assert!(modes.shows_cursor && !modes.reports_focus);
    // The shell has asked for this one itself, just before its prompt.
    assert!(modes.frames_paste);
}

#[test]
fn a_prompt_that_is_drawn_anew_higher_up_leaves_no_mark_behind() {
    let drawn = "\r\n\r\n\x1b]133;A\x07~\r\n> \x1b]133;B\x07";
    let mut terminal = after(9, 20, drawn);
    // As fish does after a change of the window, here one row higher than the first time.
    terminal.write(b"\r\x1b[2A\x1b]133;A\x07~\r\n> \x1b]133;B\x07echo a\x1b[J");
    terminal.write(b"\r\n\x1b]133;C\x07a\r\n\x1b]133;D;0\x07");
    let screen = terminal.screen();
    let marks = screen.numbers().filter_map(|number| screen.marks(number));
    assert_eq!(marks.filter(|marks| marks.block > 0).count(), 1);
    let last = terminal.blocks().last().unwrap().number;
    assert_eq!(terminal.output(last).as_deref(), Some("a"));
}

#[test]
fn the_second_line_of_a_command_begins_no_block() {
    // As Nushell writes it: `k=i` for the first line, and `k=s` for those that go on.
    let mut terminal = after(
        9,
        20,
        "\x1b]133;A;k=i\x07> \x1b]133;B\x07echo a\r\n\x1b]133;A;k=s\x07\x1b]133;B\x07echo b\r\n",
    );
    terminal.write(b"\x1b]133;C\x07b\r\n\x1b]133;D;0\x07");
    let block = terminal.blocks().last().unwrap();
    assert_eq!(
        (block.number, block.command.as_str()),
        (1, "echo a\necho b")
    );
    assert_eq!(terminal.start(1), Some(0));
    assert_eq!(terminal.output(1).as_deref(), Some("b"));
}
