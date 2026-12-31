// SPDX-License-Identifier: MIT OR Apache-2.0
//! Pictures that programs send as Sixel, and the room for all pictures.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod support;

use beonux_terminal::line::COVERED;
use beonux_terminal::terminal::Terminal;
use support::{after, all, order, place, rows, RED};

/// Sixel dots with its frame.
fn sixel(data: &str) -> String {
    format!("\x1bP0;1q{data}\x1b\\")
}

/// The colour of a dot, and whether it is painted.
fn dot(terminal: &Terminal, column: usize, row: usize) -> [u8; 4] {
    let picture = all(terminal)[0].picture;
    let start = (row * picture.size[0] as usize + column) * 4;
    picture.bytes.as_ref()[start..start + 4].try_into().unwrap()
}

#[test]
fn sixel_dots_have_their_colours() {
    let terminal = after(5, 20, &sixel("#1;2;100;0;0#1!3~$#2;2;0;50;0@-#1A"));
    let picture = all(&terminal)[0].picture;
    assert_eq!(picture.size, [3, 8]);
    assert_eq!(dot(&terminal, 0, 0), [0, 127, 0, 255]);
    assert_eq!(dot(&terminal, 1, 0), [255, 0, 0, 255]);
    assert_eq!(dot(&terminal, 0, 6), [0; 4]);
    assert_eq!(dot(&terminal, 0, 7), [255, 0, 0, 255]);
    // By hue: blue is 0, red 120 and green 240.
    for (hue, wanted) in [
        (0, [0, 0, 255, 255]),
        (120, [255, 0, 0, 255]),
        (240, [0, 255, 0, 255]),
    ] {
        let terminal = after(5, 20, &sixel(&format!("#5;1;{hue};50;100~")));
        assert_eq!(dot(&terminal, 0, 0), wanted, "{hue}");
    }
    // A stroke without dots leaves room, and a letter without a meaning does nothing.
    let terminal = after(5, 20, &sixel("??%~"));
    assert_eq!(all(&terminal)[0].picture.size, [3, 6]);
    assert_eq!(dot(&terminal, 0, 0), [0; 4]);
    // A number that no colour has changes nothing, and more than five are too many.
    let terminal = after(5, 20, &sixel("#1#9999;2;1;1;1;1;1~"));
    assert_eq!(dot(&terminal, 0, 0), [51, 51, 204, 255]);
    // The size may be told, and the rest stays empty.
    let terminal = after(5, 20, &sixel("\"1;1;16;42\n~"));
    assert_eq!(all(&terminal)[0].picture.size, [16, 42]);
}

#[test]
fn sixel_goes_where_something_else_is_written() {
    let picture = sixel("\"1;1;16;42~");
    let terminal = after(5, 20, &format!("a{picture}"));
    assert_eq!(place(&terminal), (1, 1));
    let covered = |terminal: &Terminal, row: u64| {
        let line = terminal.screen().line(row).unwrap();
        line.text.chars().filter(|&one| one == COVERED).count()
    };
    assert_eq!((covered(&terminal, 0), covered(&terminal, 1)), (2, 2));
    assert!(all(&terminal)[0].place.is_in_cells);
    let terminal = after(5, 20, &format!("a{picture}\x1b[H  "));
    assert_eq!((covered(&terminal, 0), covered(&terminal, 1)), (1, 2));
    // Nobody copies it, and what comes back after a restart does not have it.
    let mut terminal = after(5, 20, &format!("a{picture}\r\nb"));
    assert_eq!(terminal.kept(9).matches(COVERED).count(), 0);
    let line = terminal.screen().line(0).unwrap();
    assert_eq!(line.characters().last(), Some((2, ' ')));
    // A narrow window cuts it.
    terminal.resize(5, 2);
    assert_eq!(rows(&terminal)[2], "b");
    assert_eq!(covered(&terminal, 0), 1);
}

#[test]
fn a_new_picture_in_the_same_place_replaces_the_old_one() {
    let picture = sixel("\"1;1;16;42~");
    let terminal = after(5, 20, &format!("{picture}\x1b[H{picture}"));
    assert_eq!(all(&terminal).len(), 1);
    let small = sixel("~");
    let terminal = after(5, 20, &format!("{picture}\x1b[H{small}"));
    assert_eq!(all(&terminal).len(), 2);
}

#[test]
fn a_string_that_is_no_picture_does_nothing() {
    for data in ["", "$-", "!99999", "\"1;1;9999;9999"] {
        assert_eq!(all(&after(5, 20, &sixel(data))).len(), 0, "{data}");
    }
    for text in ["\x1bP0q", "\x1bP+q\x1b\\", "\x1bP1;2\x1b\\", "\x1bPq~\x18"] {
        assert_eq!(all(&after(5, 20, text)).len(), 0, "{text:?}");
    }
    // So much painting would hold up the window.
    let much = "!10000~$".repeat(2000);
    assert_eq!(all(&after(5, 20, &sixel(&much))).len(), 0);
    // Nothing is painted below the largest height.
    let deep = format!("~{}~", "-".repeat(9000));
    assert_eq!(all(&after(5, 20, &sixel(&deep)))[0].picture.size, [1, 6]);
}

#[test]
fn programs_can_ask_for_sizes() {
    let mut terminal = after(5, 20, "");
    terminal.set_cell(10, 20);
    terminal.set_cell(0, 20);
    terminal.write(b"\x1b[14t\x1b[16t\x1b[?1;1S\x1b[?2;1;0S\x1b[?3;1S\x1b[c");
    let answers = String::from_utf8(terminal.take_answers()).unwrap();
    let wanted = "\x1b[4;100;200t\x1b[6;20;10t\x1b[?1;0;1024S\x1b[?2;0;4096;4096S\x1b[?3;1S";
    assert_eq!(answers, format!("{wanted}\x1b[?62;4;22;52c"));
}

#[test]
fn the_memory_for_pictures_has_a_limit() {
    // Many small ones: those that left the history go, and the count has an end.
    let mut terminal = after(5, 20, "");
    let small = order("a=T,f=24,s=2,v=1", RED);
    for _ in 0..3000 {
        terminal.write(small.as_bytes());
    }
    assert!((1..=1024).contains(&all(&terminal).len()));
    let named = |id: usize| order(&format!("a=t,q=2,f=24,s=2,v=1,i={id}"), RED);
    (1..=1500).for_each(|id| terminal.write(named(id).as_bytes()));
    terminal.write(order("a=p,i=1", "").as_bytes());
    terminal.write(order("a=p,i=1500", "").as_bytes());
    let answers = String::from_utf8(terminal.take_answers()).unwrap();
    assert!(answers.contains("i=1;ENOENT") && answers.contains("i=1500;OK"));
    for number in 1..=1500 {
        let again = order(&format!("a=p,q=2,i=1500,p={number}"), "");
        terminal.write(again.as_bytes());
    }
    assert!(all(&terminal).len() <= 1024);
}

#[test]
fn a_picture_that_is_too_large_is_refused() {
    let mut terminal = after(5, 20, "");
    let piece = "A".repeat(1 << 19);
    terminal.write(order("a=t,i=1,s=1000,v=1000,m=1", &piece).as_bytes());
    let more = order("m=1", &piece);
    (0..180).for_each(|_| terminal.write(more.as_bytes()));
    terminal.write(order("m=0", "").as_bytes());
    let answers = String::from_utf8(terminal.take_answers()).unwrap();
    assert_eq!(answers, "\x1b_Gi=1;EFBIG:the picture is too large\x1b\\");
}

#[test]
fn a_large_picture_takes_the_room_of_the_oldest() {
    let mut terminal = after(5, 20, &order("a=t,i=1,f=24,s=2,v=1", RED));
    // 64 million bytes, of which nearly all are empty.
    let large = sixel("\"1;1;4000;4000~");
    terminal.write(large.as_bytes());
    terminal.write(format!("\x1b[5;1H{large}").as_bytes());
    let sizes = all(&terminal)
        .iter()
        .map(|shown| shown.picture.size)
        .collect::<Vec<_>>();
    assert_eq!(sizes, [[4000, 4000]]);
    terminal.take_answers();
    terminal.write(order("a=p,i=1", "").as_bytes());
    let answers = String::from_utf8(terminal.take_answers()).unwrap();
    assert!(answers.contains("i=1;ENOENT"));
}
