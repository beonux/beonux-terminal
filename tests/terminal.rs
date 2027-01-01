// SPDX-License-Identifier: MIT OR Apache-2.0
//! Modes, answers, commands and events.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod support;

use beonux_terminal::colours::Theme;
use beonux_terminal::style::Style;
use beonux_terminal::terminal::{Event, Mouse, Shape};
use support::{after, answer, rows};

#[test]
fn questions_get_their_answers() {
    for (question, expected) in [
        ("\x1b[c", "\x1b[?62;4;22;52c"),
        ("\x1b[>c", "\x1b[>1;1;0c"),
        ("\x1b[>q", "\x1bP>|Beonux Terminal 0.0.1\x1b\\"),
        ("\x1b[5n", "\x1b[0n"),
        ("\x1b[3;4H\x1b[6n", "\x1b[3;4R"),
        ("\x1b[2;4r\x1b[?6h\x1b[2;1H\x1b[6n", "\x1b[2;1R"),
        ("\x1b[18t", "\x1b[8;5;20t"),
        ("\x1b]11;?\x07", "\x1b]11;rgb:0202/0202/0202\x1b\\"),
        (
            "\x1b]10;#ff8000\x07\x1b]10;?\x07",
            "\x1b]10;rgb:ffff/8080/0000\x1b\\",
        ),
        (
            "\x1b]4;1;?;17;?\x07",
            "\x1b]4;1;rgb:0404/0404/0404\x1b\\\x1b]4;17;rgb:0000/0000/5f5f\x1b\\",
        ),
        ("\x1b[?9999$p", "\x1b[?9999;0$y"),
        (
            "\x1b[4$p\x1b[20h\x1b[20$p\x1b[7$p",
            "\x1b[4;2$y\x1b[20;1$y\x1b[7;0$y",
        ),
    ] {
        assert_eq!(answer(question), expected, "{question:?}");
    }
}

#[test]
fn a_title_and_the_clipboard_are_never_told_to_a_program() {
    assert_eq!(answer("\x1b]2;rm -rf ~\x07\x1b[21t\x1b]52;c;?\x07"), "");
}

#[test]
fn every_known_mode_says_whether_it_is_on() {
    for mode in [
        1, 6, 7, 12, 25, 1000, 1002, 1003, 1004, 1006, 47, 1047, 1049, 2004, 2026,
    ] {
        let asked = format!("\x1b[?{mode}h\x1b[?{mode}$p\x1b[?{mode}l\x1b[?{mode}$p");
        let expected = format!("\x1b[?{mode};1$y\x1b[?{mode};2$y");
        assert_eq!(answer(&asked), expected);
    }
}

#[test]
fn answers_that_nobody_reads_have_a_limit() {
    assert!(answer(&"\x1b[c".repeat(100_000)).len() <= 1 << 16);
}

#[test]
fn the_last_mouse_mode_counts() {
    let mouse = |text: &str| after(2, 5, text).modes().mouse;
    assert_eq!(mouse("\x1b[?1000h\x1b[?1002h"), Mouse::Drags);
    assert_eq!(mouse("\x1b[?1003h\x1b[?1003l\x1b[?9999h"), Mouse::Nothing);
}

#[test]
fn each_screen_has_its_own_keyboard() {
    let mut terminal = after(2, 5, "\x1b[>1u\x1b[?u\x1b[?1049h\x1b[?u\x1b[=1u\x1b[?u\x1b[=1;3u\x1b[?u\x1b[=1;2u\x1b[?u\x1b[?1049l\x1b[<u\x1b[?u");
    let answers = String::from_utf8(terminal.take_answers()).unwrap();
    assert_eq!(answers.replace("\x1b[?", ""), "1u0u1u0u1u0u");
    terminal.write("\x1b[>1u".repeat(1000).as_bytes());
    terminal.write(b"\x1b[<16u\x1b[?u\x1b[>4;2m");
    assert_eq!(
        (terminal.take_answers(), terminal.modes().other_keys),
        (b"\x1b[?0u".to_vec(), 2)
    );
}

#[test]
fn the_cursor_takes_its_look() {
    let look = |number: u8| after(2, 5, &format!("\x1b[{number} q")).cursor_look();
    use Shape::{Bar, Block, Underline};
    let expected = [
        (Block, true),
        (Block, true),
        (Block, false),
        (Underline, true),
        (Underline, false),
        (Bar, true),
        (Bar, false),
        (Block, true),
    ];
    assert_eq!([0, 1, 2, 3, 4, 5, 6, 7].map(look), expected);
}

#[test]
fn titles_are_clean_and_can_be_put_back() {
    let mut terminal = after(
        2,
        5,
        "\x1b]0;one\u{85}\x07\x1b[22t\x1b]2;two\x07\x1b[23t\x1b[23t",
    );
    assert_eq!(terminal.title(), "one");
    assert_eq!(terminal.take_events(), [Event::Title]);
    terminal.write(format!("\x1b]2;{}\x07", "x".repeat(999)).as_bytes());
    assert_eq!(terminal.title().len(), 256);
    terminal.write("\x1b]2;a\u{202e}b\u{2066}c\u{2028}d\x07".as_bytes());
    assert_eq!(terminal.title(), "abcd", "nothing turns the text around");
}

#[test]
fn copied_text_must_be_real_base64() {
    let copied = |text: &str| after(2, 5, &format!("\x1b]52;c;{text}\x07")).take_events();
    for (text, expected) in [
        ("SGk=", "Hi"),
        ("SGkh", "Hi!"),
        ("SA==", "H"),
        ("SA", "H"),
        ("+/8", ""),
    ] {
        let expected = if expected.is_empty() {
            vec![]
        } else {
            vec![Event::Copy(expected.into())]
        };
        assert_eq!(copied(text), expected, "{text}");
    }
    for wrong in ["", "S", "S===", "S*==", "/w=="] {
        assert_eq!(copied(wrong), [], "{wrong}");
    }
}

#[test]
fn links_lead_only_to_what_was_written() {
    let terminal = after(
        2,
        9,
        "\x1b]8;id=1;https://beonux.com\x1b\\a\x1b]8;;\x1b\\b\x1b]8;;https://beonux.com\x07c",
    );
    let links: Vec<_> = terminal
        .screen()
        .line(0)
        .unwrap()
        .runs
        .iter()
        .map(|run| run.style.link)
        .collect();
    assert_eq!(links, [1, 0, 1]);
    assert_eq!(
        (terminal.link(1), terminal.link(0), terminal.link(2)),
        (Some("https://beonux.com"), None, None)
    );
    let long = after(2, 5, &format!("\x1b]8;;{}\x07x", "a".repeat(3000)));
    assert_eq!(long.link(1), None);
}

#[test]
fn a_reset_keeps_the_link_out_of_it() {
    // SGR 0 ends the look, not the link.
    let terminal = after(2, 5, "\x1b]8;;https://beonux.com\x07\x1b[1m\x1b[mx");
    assert_eq!(
        terminal.screen().line(0).unwrap().runs[0].style,
        Style {
            link: 1,
            ..Style::default()
        }
    );
}

#[test]
fn lines_are_drawn_with_the_second_set() {
    assert_eq!(rows(&after(1, 9, "\x1b(0lqk\x1b(Bq"))[0], "┌─┐q");
    assert_eq!(rows(&after(1, 9, "\x1b)0q\x0eq\x0fq"))[0], "q─q");
    assert_eq!(rows(&after(1, 9, "\x1b(0A日"))[0], "A日");
}

#[test]
fn a_character_can_be_repeated() {
    assert_eq!(rows(&after(1, 9, "a\x1b[3b"))[0], "aaaa");
}

#[test]
fn a_reset_puts_everything_back() {
    let mut terminal = after(3, 9, "a\x1b[?1049h\x1b[?25l\x1b[?2004h\x1b[31m\x1bcx");
    assert!(terminal.modes().shows_cursor && !terminal.modes().frames_paste);
    assert_eq!(
        (rows(&terminal)[0].as_str(), terminal.is_alternate()),
        ("x", false)
    );
    assert_eq!(
        terminal.screen().line(0).unwrap().runs[0].style,
        Style::default()
    );
    terminal.write(b"\x1b[?25l\x1b[4h\x1b(0\x1b[!p");
    assert!(terminal.modes().shows_cursor && !terminal.screen().inserts);
    terminal.write(b"\x1b#8");
    assert_eq!(
        rows(&terminal),
        ["E".repeat(9), "E".repeat(9), "E".repeat(9)]
    );
}

#[test]
fn bells_are_told_once_and_have_a_limit() {
    assert_eq!(after(2, 5, "\x07\x07\x07").take_events(), [Event::Bell]);
    let many: String = (0..999)
        .map(|number| format!("\x07\x1b]2;{number}\x07"))
        .collect();
    assert_eq!(after(2, 5, &many).take_events().len(), 256);
}

#[test]
fn strange_orders_change_nothing() {
    let strange = "\x1b[?5x\x1b[5x\x1b[>5x\x1b[=5x\x1b[5;5$x\x1b[>5$p\x1b[5 x\x1b[5!x\x1b[5\"x\x1b[9n\x1b[9t\x1b[9h\x1b[9g\x1b[9c\x1b%G\x1bz\x01\x1b]999;x\x07\x1b]133;Z\x07\x1b]133\x07\x1b]4;x;y\x07";
    let terminal = after(2, 9, &format!("a{strange}b"));
    assert_eq!(rows(&terminal)[0], "ab");
}

#[test]
fn a_new_size_during_an_editor_keeps_the_text_above_the_prompt() {
    for (first, then) in [(6, 4), (4, 6), (6, 2)] {
        let text = "one\r\ntwo\r\nthree\r\n$ edit\r\n\x1b[?1049h\x1b[2J\x1b[Hediting";
        let mut terminal = after(first, 20, text);
        terminal.resize(then, 20);
        terminal.write(b"\x1b[?1049l$ \x1b[J");
        let screen = terminal.screen();
        let lines = screen.numbers().filter_map(|number| screen.line(number));
        let text: Vec<String> = lines.map(|line| line.text.trim_end().to_owned()).collect();
        assert_eq!(
            text[..5],
            ["one", "two", "three", "$ edit", "$"],
            "{first} to {then}"
        );
    }
}

#[test]
fn the_same_screen_twice_is_one_change() {
    let terminal = after(2, 20, "usual\x1b[?1049h\x1b[Hone\x1b[?1049htwo");
    assert_eq!(rows(&terminal)[0], "onetwo");
    let terminal = after(2, 20, "usual\x1b[?1049l!");
    assert_eq!(rows(&terminal)[0], "usual!");
}

#[test]
fn mode_1048_only_keeps_the_cursor() {
    let terminal = after(3, 20, "ab\x1b[?1048h\r\ncd\x1b[?1048lX");
    assert_eq!(rows(&terminal), ["abX", "cd", ""]);
    assert!(!terminal.is_alternate());
}

#[test]
fn the_same_title_twice_is_told_once() {
    let mut terminal = after(2, 20, "\x1b]2;name\x07");
    assert_eq!(terminal.take_events(), [Event::Title]);
    terminal.write(b"\x1b]2;name\x07");
    assert!(terminal.take_events().is_empty());
}

#[test]
fn a_program_hears_of_another_theme_if_it_asks() {
    let light = Theme {
        ground: [250; 3],
        ..support::THEME
    };
    let mut terminal = after(2, 5, "");
    terminal.set_theme(light);
    assert_eq!(terminal.take_answers(), b"");
    terminal.write(b"\x1b[?996n\x1b[?2031h\x1b[?2031$p");
    assert_eq!(terminal.take_answers(), b"\x1b[?997;2n\x1b[?2031;1$y");
    terminal.set_theme(support::THEME);
    terminal.set_theme(support::THEME);
    assert_eq!(terminal.take_answers(), b"\x1b[?997;1n");
}

#[test]
fn an_editor_says_that_it_wants_the_letters_for_itself() {
    let has_editor = |text: &str| after(2, 5, text).modes().has_editor;
    let on = "\x1b]1337;SetUserVar=beonux_editor=MQ==\x07";
    assert!(has_editor(on));
    assert!(!has_editor(&format!(
        "{on}\x1b]1337;SetUserVar=beonux_editor=\x07"
    )));
    assert!(!has_editor(&format!("{on}\x1b]133;A\x07")));
    assert!(!has_editor(
        "\x1b]1337;SetUserVar=other=MQ==\x07\x1b]1337;SetUserVar=beonux_editor=!\x07"
    ));
}
