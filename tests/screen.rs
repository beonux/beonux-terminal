// SPDX-License-Identifier: MIT OR Apache-2.0
//! Text, movements, erasing and scrolling, as programs see them.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod support;

use beonux_terminal::selection::Place;
use beonux_terminal::style::Colour;
use beonux_terminal::terminal::Terminal;
use beonux_terminal::width::width;
use support::{above, after, place, rows, THEME};

/// Writes to a screen of 4 rows and 6 columns, and compares it.
fn shows(text: &str, expected: [&str; 4]) {
    assert_eq!(rows(&after(4, 6, text)), expected, "{text:?}");
}

#[test]
fn a_full_row_goes_on_in_the_next() {
    shows("abcdefgh", ["abcdef", "gh", "", ""]);
    // The sixth letter fills the row, and the next line begins below it, not one further.
    shows("abcdef\r\ngh", ["abcdef", "gh", "", ""]);
    shows("\x1b[?7labcdefgh", ["abcdeh", "", "", ""]);
}

#[test]
fn a_wide_character_never_lies_over_the_end_of_a_row() {
    shows("abcde日", ["abcde", "日", "", ""]);
    shows("\x1b[?7labcde日", ["abcd日", "", "", ""]);
}

/// Characters for which there is room are written together, and that must not show.
#[test]
fn text_of_other_languages_is_the_same_at_once_and_one_by_one() {
    let marked = "e\u{301}日本\u{fe0f}語ё";
    let long = "Привет 日本語 é한국 ".repeat(9);
    for before in [
        "",
        "日本語日本語\r\x1b[C",
        "\x1b[4h",
        "\x1b[?7l",
        "\x1b[7;31m",
    ] {
        for text in [marked, long.as_str(), "ab日cd語", "ééééééé日é"] {
            for columns in [1, 2, 3, 6, 7, 63, 64, 65, 200] {
                let whole = after(4, columns, &format!("{before}{text}"));
                let mut parts = after(4, columns, before);
                text.chars()
                    .for_each(|one| parts.write(one.to_string().as_bytes()));
                let line = |terminal: &Terminal, number| terminal.screen().line(number);
                for number in whole.screen().numbers() {
                    let (one, other) = (line(&whole, number), line(&parts, number));
                    assert_eq!(
                        format!("{one:?}"),
                        format!("{other:?}"),
                        "{before:?} {text}"
                    );
                }
                assert_eq!(place(&whole), place(&parts), "{before:?} {text} {columns}");
            }
        }
    }
}

#[test]
fn half_a_wide_character_never_stays() {
    shows("日本\x1b[1;2Hx", [" x本", "", "", ""]);
    shows("日本\x1b[1;1Hx", ["x 本", "", "", ""]);
    shows("a日b\x1b[1;1H日", ["日 b", "", "", ""]);
    shows("日本\x1b[1;2H\x1b[K", ["", "", "", ""]);
    shows(
        "日本\x1b[1;2H\x1b[P",
        ["  本", "", "", ""].map(|row| if row.is_empty() { row } else { " 本" }),
    );
}

#[test]
fn a_mark_joins_the_character_before_it() {
    shows("e\u{301}日\u{301}x", ["e\u{301}日\u{301}x", "", "", ""]);
    shows("abcdef\u{301}", ["abcdef\u{301}", "", "", ""]);
    shows("\u{301}a", ["a", "", "", ""]);
    // A long tail of marks cannot fill the memory.
    let many = format!("e{}", "\u{301}".repeat(1000));
    assert!(rows(&after(4, 6, &many))[0].len() < 10);
}

#[test]
fn widths_follow_unicode() {
    let widths = [
        ('a', 1),
        ('é', 1),
        ('日', 2),
        ('👩', 2),
        ('\u{301}', 0),
        ('\u{200D}', 0),
    ];
    for (character, expected) in widths {
        assert_eq!(width(character), expected, "{character:?}");
    }
    assert_eq!(
        [
            width('\u{AD}'),
            width('\u{85}'),
            width('│'),
            width('\u{1160}')
        ],
        [1, 0, 1, 0]
    );
}

#[test]
fn movements_stay_on_the_screen() {
    for (text, expected) in [
        ("\x1b[3;4H", (2, 3)),
        ("\x1b[99;99H", (3, 5)),
        ("\x1b[3;4H\x1b[A\x1b[C", (1, 4)),
        ("\x1b[3;4H\x1b[9A\x1b[9D", (0, 0)),
        ("\x1b[9B\x1b[9C", (3, 5)),
        ("\x1b[3;4H\x1b[2G", (2, 1)),
        ("\x1b[3;4H\x1b[2d", (1, 3)),
        ("\x1b[3;4H\x1b[E", (3, 0)),
        ("\x1b[3;4H\x1b[F", (1, 0)),
        ("ab\x08", (0, 1)),
        ("\x1b[3;4H\x1b7\x1b[H\x1b8", (2, 3)),
        ("\x1b[3;4H\x1b[s\x1b[H\x1b[u", (2, 3)),
        ("\x1b[3;4H\x1bE", (3, 0)),
    ] {
        assert_eq!(place(&after(4, 6, text)), expected, "{text:?}");
    }
}

#[test]
fn tabs_stop_where_they_are_set() {
    for (text, expected) in [
        ("\t", 8),
        ("\t\t\t", 19),
        ("\x1b[2I", 16),
        ("\x1b[2I\x1b[Z", 8),
        ("\x1b[Z", 0),
        ("\x1b[4G\x1bH\r\t", 3),
        ("\x1b[9G\x1b[g\r\t", 16),
        ("\x1b[3g\t", 19),
    ] {
        assert_eq!(place(&after(4, 20, text)), (0, expected), "{text:?}");
    }
}

#[test]
fn erasing_takes_the_right_part() {
    let full = "aaaaaa\r\nbbbbbb\r\ncccccc\r\ndddddd\x1b[2;3H";
    let shows = |order: &str, expected| shows(&format!("{full}{order}"), expected);
    shows("\x1b[K", ["aaaaaa", "bb", "cccccc", "dddddd"]);
    shows("\x1b[1K", ["aaaaaa", "   bbb", "cccccc", "dddddd"]);
    shows("\x1b[2K", ["aaaaaa", "", "cccccc", "dddddd"]);
    shows("\x1b[J", ["aaaaaa", "bb", "", ""]);
    shows("\x1b[1J", ["", "   bbb", "cccccc", "dddddd"]);
    shows("\x1b[2J", ["", "", "", ""]);
    shows("\x1b[2X", ["aaaaaa", "bb  bb", "cccccc", "dddddd"]);
    shows("\x1b[9J\x1b[9K", ["aaaaaa", "bbbbbb", "cccccc", "dddddd"]);
}

#[test]
fn gaps_open_and_close_at_the_cursor() {
    let full = "abcdef\r\nbbbbbb\r\ncccccc\r\ndddddd\x1b[1;3H";
    let shows = |order: &str, expected| shows(&format!("{full}{order}"), expected);
    shows("\x1b[2@", ["ab  cd", "bbbbbb", "cccccc", "dddddd"]);
    shows("\x1b[2P", ["abef", "bbbbbb", "cccccc", "dddddd"]);
    shows("\x1b[L", ["", "abcdef", "bbbbbb", "cccccc"]);
    shows("\x1b[M", ["bbbbbb", "cccccc", "dddddd", ""]);
    shows("\x1b[99M", ["", "", "", ""]);
    shows(
        "\x1b[4hxy\x1b[4lz",
        ["abxyzd", "bbbbbb", "cccccc", "dddddd"],
    );
}

#[test]
fn only_the_region_scrolls() {
    let full = "a\r\nb\r\nc\r\nd\x1b[2;3r";
    let shows = |order: &str, expected| shows(&format!("{full}{order}"), expected);
    shows("\x1b[3;1H\n", ["a", "c", "", "d"]);
    shows("\x1b[2;1H\x1bM", ["a", "", "b", "d"]);
    shows("\x1b[S", ["a", "c", "", "d"]);
    shows("\x1b[T", ["a", "", "b", "d"]);
    shows("\x1b[4;1H\nx", ["a", "b", "c", "x"]);
    shows("\x1b[1;1H\x1b[L", ["a", "b", "c", "d"]);
    shows("\x1b[2;1H\x1b[L", ["a", "", "b", "d"]);
    shows("\x1b[?6h\x1b[2;1Hx", ["a", "b", "x", "d"]);
    shows("\x1b[?6h\x1b[99;1Hx", ["a", "b", "x", "d"]);
    // A region of one row is refused.
    shows("\x1b[3;3r\x1b[3;1H\n", ["a", "c", "", "d"]);
}

#[test]
fn lines_that_leave_the_top_go_into_the_history() {
    let terminal = after(2, 6, "a\r\nb\r\nc\r\nd");
    assert_eq!(
        (above(&terminal), rows(&terminal)),
        (vec!["a".into(), "b".into()], vec!["c".into(), "d".into()])
    );
    // Not from a region that begins lower, and not from a program in the whole window.
    assert!(above(&after(4, 6, "\x1b[2;4r\x1b[4;1H\n\n\n")).is_empty());
    assert!(above(&after(2, 6, "\x1b[?1049h\n\n\n\x1b[?1049l")).is_empty());
}

#[test]
fn the_history_keeps_its_limit_and_its_numbers() {
    let text: String = (0..150).map(|number| format!("{number}\r\n")).collect();
    let mut terminal = after(1, 6, &text);
    assert_eq!(terminal.screen().numbers(), 0..151);
    let text: String = (150..1000).map(|number| format!("{number}\r\n")).collect();
    terminal.write(text.as_bytes());
    // At least the 100 lines that were asked for, and less than two pages of 256 more.
    assert_eq!(terminal.screen().numbers(), 512..1001);
    for number in 512..1000 {
        assert_eq!(
            *terminal.screen().line(number).unwrap().text,
            *number.to_string()
        );
    }
    assert_eq!(terminal.screen().line(511), None);
    terminal.write(b"\x1b[3J");
    assert_eq!(terminal.screen().numbers(), 1000..1001);
}

#[test]
fn a_new_width_wraps_the_text_again() {
    let mut terminal = after(3, 6, "abcdefgh\r\n日本語日\r\n$ x");
    terminal.resize(3, 4);
    assert_eq!(
        (above(&terminal).concat(), rows(&terminal)),
        (
            "abcdefgh".into(),
            vec!["日本".into(), "語日".into(), "$ x".into()]
        )
    );
    assert_eq!(place(&terminal), (2, 3));
    terminal.resize(5, 20);
    assert_eq!(rows(&terminal), ["abcdefgh", "日本語日", "$ x", "", ""]);
    assert_eq!(place(&terminal), (2, 3));
    terminal.resize(5, 3);
    assert_eq!(rows(&terminal)[4], "$ x");
}

#[test]
fn a_column_that_a_wide_character_left_empty_is_no_text() {
    let mut terminal = after(3, 5, "日本語");
    assert_eq!(rows(&terminal), ["日本", "語", ""]);
    for columns in [20, 3, 7, 5, 20] {
        terminal.resize(3, columns);
    }
    assert_eq!(
        above(&terminal).concat() + &rows(&terminal).concat(),
        "日本語"
    );
}

#[test]
fn more_styles_than_the_first_table_holds_are_all_kept() {
    let colour = |number: usize| format!("\x1b[38;2;{};{};9mx", number / 256, number % 256);
    let text: String = (0..5000).map(colour).collect();
    let mut terminal = after(50, 100, &text);
    let styles = |terminal: &beonux_terminal::terminal::Terminal| -> Vec<_> {
        let lines = terminal
            .screen()
            .numbers()
            .map(|n| terminal.screen().line(n).unwrap());
        lines
            .flat_map(|line| line.runs.into_vec())
            .map(|run| run.style.text)
            .collect()
    };
    let expected: Vec<_> = (0..5000_usize)
        .map(|number| Colour::exact((number / 256) as u8, (number % 256) as u8, 9))
        .collect();
    assert_eq!(styles(&terminal), expected);
    terminal.resize(50, 73);
    let all = styles(&terminal);
    assert!(all.iter().all(|colour| expected.contains(colour)));
    assert_eq!(all.last(), expected.last());
}

#[test]
fn marks_stay_when_the_width_changes() {
    let many: String = ('\u{300}'..'\u{340}')
        .map(|mark| format!("e{mark}"))
        .collect();
    let mut terminal = after(9, 40, &many);
    terminal.resize(9, 7);
    assert_eq!(above(&terminal).concat() + &rows(&terminal).concat(), many);
}

#[test]
fn the_cursor_keeps_its_letter_at_every_width() {
    for columns in 1..30 {
        let mut terminal = after(6, 12, "one two three four\x1b[1;5H");
        terminal.resize(6, columns);
        terminal.write(b"X");
        let all = above(&terminal).concat() + &rows(&terminal).concat();
        let all = all.replace(' ', "");
        // Below three columns the 18 letters need more than six rows.
        let kept = if columns < 3 {
            "oneXwo"
        } else {
            "oneXwothreefour"
        };
        assert!(all.starts_with(kept), "{columns}: {all}");
    }
}

#[test]
fn a_program_in_the_whole_window_leaves_the_text_alone() {
    let mut terminal = after(4, 6, "one\x1b[?1049h\x1b[Htwo");
    assert!(terminal.is_alternate());
    assert_eq!(rows(&terminal)[0], "two");
    terminal.resize(4, 2);
    assert_eq!(rows(&terminal)[0], "tw");
    terminal.write(b"\x1b[?1049l");
    assert_eq!(rows(&terminal)[..2], ["on", "e"]);
}

#[test]
fn a_wrong_size_is_brought_into_the_limits() {
    let mut terminal = after(0, 0, "a日b");
    assert_eq!(terminal.screen().size(), (1, 1));
    terminal.resize(usize::MAX, usize::MAX);
    assert_eq!(terminal.screen().size(), (1000, 1000));
}

#[test]
fn stamps_change_only_with_the_text() {
    let mut terminal = after(4, 6, "a\r\nb\r\nc\r\nd");
    terminal.screen_mut().stamp_changes();
    let stamps = |terminal: &beonux_terminal::terminal::Terminal| {
        terminal
            .screen()
            .numbers()
            .map(|n| terminal.screen().stamp(n).unwrap())
            .collect::<Vec<_>>()
    };
    let before = stamps(&terminal);
    terminal.write(b"\r\ne");
    terminal.screen_mut().stamp_changes();
    let after = stamps(&terminal);
    assert_eq!(after[..4], before[..]);
    assert!(!before.contains(&after[4]));
}

#[test]
fn a_row_that_scrolls_in_has_the_colour_of_the_ground() {
    let mut terminal = after(2, 3, "\x1b[44ma\r\nb\r\nc");
    let line = terminal.screen().line(2).unwrap();
    assert_eq!(&*line.text, "c  ");
    assert!(line
        .runs
        .iter()
        .all(|run| run.style.ground == Colour::numbered(4)));
    // Usual blanks have no end that has to be kept.
    terminal.write(b"\x1b[m\r\nd");
    assert_eq!(&*terminal.screen().line(3).unwrap().text, "d");
}

#[test]
fn outside_of_the_region_the_cursor_moves_to_the_edges() {
    let region = "\x1b[3;4r";
    assert_eq!(
        place(&after(6, 5, &format!("{region}\x1b[2;1H\x1b[9A"))),
        (0, 0)
    );
    assert_eq!(
        place(&after(6, 5, &format!("{region}\x1b[5;1H\x1b[9B"))),
        (5, 0)
    );
    assert_eq!(
        place(&after(6, 5, &format!("{region}\x1b[2;1H\x1bM\x1bM"))),
        (0, 0)
    );
    let text = format!("a\r\nb\r\nc\r\nd{region}\x1b[1;1H\x1b[M\x1b[L");
    assert_eq!(rows(&after(6, 5, &text))[..4], ["a", "b", "c", "d"]);
}

#[test]
fn a_wide_character_leaves_a_window_of_one_column() {
    let mut terminal = after(2, 4, "日x");
    terminal.resize(4, 1);
    let text: String = rows(&terminal).concat();
    assert_eq!(text, "x");
}

#[test]
fn a_line_that_is_gone_or_not_there_yet_is_nothing() {
    let text = "line\r\n".repeat(20_000);
    let mut terminal = after(3, 5, &text);
    let kept = terminal.screen_mut().numbers();
    assert!(kept.start > 0);
    for number in [0, kept.end, u64::MAX] {
        let screen = terminal.screen();
        assert!(
            screen.line(number).is_none() && screen.stamp(number).is_none(),
            "{number}"
        );
        assert!(screen.marks(number).is_none(), "{number}");
    }
    let screen = terminal.screen();
    assert!(screen.marks(kept.start).is_some() && screen.stamp(kept.start).is_some());
}

#[test]
fn a_line_feed_can_also_return() {
    assert_eq!(
        rows(&after(3, 5, "\x1b[20hab\ncd\x1b[20l\ne")),
        ["ab", "cd", "  e"]
    );
    assert_eq!(
        rows(&after(3, 5, "ab\x1bDc\x1bE\x1bZd")),
        ["ab", "  c", "d"]
    );
}

#[test]
fn the_private_erasure_is_the_usual_one() {
    assert_eq!(rows(&after(2, 5, "ab\r\ncd\x1b[?2J")), ["", ""]);
}

#[test]
fn a_letter_in_the_room_that_a_wide_one_left_is_kept() {
    // No room for the wide one in the last column, which a letter fills later.
    let terminal = after(3, 4, "abc日\x1b[1;4Hd");
    let line = terminal.screen().line(0).unwrap();
    assert_eq!((&*line.text, line.is_wrapped), ("abcd", true));
}

/// The characters at these places.
fn characters_at(terminal: &Terminal, places: &[Place]) -> Vec<Option<char>> {
    let character = |&(number, wanted): &Place| {
        let line = terminal.screen().line(number)?;
        let mut all = line.characters();
        all.find(|(column, _)| *column == wanted)
            .map(|(_, character)| character)
    };
    places.iter().map(character).collect()
}

#[test]
fn places_stay_at_their_characters_at_every_width() {
    let mut terminal = Terminal::new(6, 30, 5000, THEME);
    for number in 0..900_u32 {
        let own: String = (0..number % 90)
            .filter_map(|at| char::from_u32(0x4E00 + (number * 90 + at) % 20_000))
            .collect();
        terminal.write(format!("{own}\r\n").as_bytes());
    }
    terminal.write("the last 漢字 row".as_bytes());
    let lines = terminal.screen().numbers();
    let all: Vec<Place> = lines
        .flat_map(|number| {
            let line = terminal.screen().line(number).unwrap();
            let columns: Vec<usize> = line.characters().map(|(column, _)| column).collect();
            columns.into_iter().step_by(7).map(move |at| (number, at))
        })
        .collect();
    let mut places = all.clone();
    let before = characters_at(&terminal, &places);
    assert!(before.len() > 4000 && before.iter().all(Option::is_some));
    for (rows, columns) in [(6, 11), (9, 64), (3, 200), (6, 30)] {
        terminal.resize_following(rows, columns, &mut places);
        assert_eq!(characters_at(&terminal, &places), before, "{columns}");
    }
    assert_eq!(places, all, "back where they were");
    // To the right of the text, and lines that are not there.
    let end = terminal.screen().numbers().end;
    let mut odd = [(end - 1, 25), (end + 9, 3)];
    terminal.resize_following(6, 10, &mut odd);
    assert_eq!(odd[0].0, terminal.screen().numbers().end - 1);
    assert_eq!(odd[1], (end + 9, 3));
}
