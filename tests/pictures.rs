// SPDX-License-Identifier: MIT OR Apache-2.0
//! Pictures that programs send: the orders of the Kitty terminal, and Sixel.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod support;

use beonux_terminal::line::COVERED;
use beonux_terminal::pictures::Format;
use beonux_terminal::terminal::{Shown, Terminal};
use support::{after, all, answer, order, rows, RED};

/// The start of a PNG file with 20 by 42 pixels.
const FILE: &str = "iVBORw0KGgoAAAANSUhEUgAAABQAAAAq";

/// A picture of 20 by 42 pixels, which is 2.5 by 2 cells.
fn shown(keys: &str) -> String {
    order(&format!("a=T,f=100,{keys}"), FILE)
}

/// The first line of each picture on the screen.
fn lines(terminal: &Terminal) -> Vec<u64> {
    all(terminal).iter().map(|shown| shown.line).collect()
}

#[test]
fn a_picture_begins_at_the_cursor_and_the_text_goes_on_behind_it() {
    let terminal = after(5, 20, &format!("ab{}c", shown("i=1")));
    let [shown] = &all(&terminal)[..] else {
        panic!("one picture");
    };
    assert_eq!((shown.line, shown.place.column), (0, 2));
    assert_eq!(shown.place.size, [2.5, 2.0]);
    assert_eq!(shown.place.cells(), [3, 2]);
    assert_eq!(
        (shown.picture.size, shown.picture.format),
        ([20, 42], Format::Png)
    );
    assert_eq!(rows(&terminal)[..2], ["ab", "     c"]);
    // At the end of the line the text goes on in the next one.
    let terminal = after(5, 20, &format!("{}c", shown_wide()));
    assert_eq!(rows(&terminal)[..2], ["", "c"]);
    let terminal = after(5, 20, &format!("ab{}c", self::shown("C=1")));
    assert_eq!(rows(&terminal)[0], "abc");
}

fn shown_wide() -> String {
    shown("c=20,r=1")
}

#[test]
fn a_program_chooses_the_size_and_the_part() {
    let size = |keys: &str| {
        let terminal = after(5, 20, &shown(keys));
        let place = all(&terminal)[0].place.clone();
        (place.size, place.offset, place.part)
    };
    let whole = [0, 0, 20, 42];
    assert_eq!(size("c=5"), ([5.0, 4.0], [0.0; 2], whole));
    assert_eq!(size("r=1"), ([1.25, 1.0], [0.0; 2], whole));
    assert_eq!(size("c=4,r=3"), ([4.0, 3.0], [0.0; 2], whole));
    assert_eq!(size("c=99999,r=1").0, [1000.0, 1.0]);
    assert_eq!(size("x=4,y=21,w=8"), ([1.0, 1.0], [0.0; 2], [4, 21, 8, 21]));
    assert_eq!(size("h=99,X=2,Y=99").1, [0.25, 20.0 / 21.0]);
}

#[test]
fn a_picture_stays_with_its_line() {
    let mut terminal = after(4, 20, &format!("one\r\n{}\r\n", shown("i=1")));
    assert_eq!(lines(&terminal), [1]);
    terminal.write(b"\n\n\n\n\nend");
    assert_eq!(lines(&terminal), [1], "in the history");
    let last = terminal.screen().numbers().end - 1;
    assert_eq!(
        terminal.pictures(2..=last).len(),
        1,
        "its second row is seen"
    );
    assert_eq!(terminal.pictures(3..=last).len(), 0);
    terminal.resize(4, 2);
    assert_eq!(lines(&terminal), [2], "the first line is two now");
    terminal.write(b"\x1b[2J\x1b[3J");
    assert_eq!(lines(&terminal), []);
}

#[test]
fn an_empty_screen_has_no_picture() {
    for clear in ["\x1b[2J", "\x1b[H\x1b[J", "\x1bc", "\x1b[?1049h"] {
        let terminal = after(4, 20, &format!("{}{clear}", shown("i=1")));
        assert_eq!(lines(&terminal), [], "{clear:?}");
    }
    // Also not the lower half of one that begins above it.
    let mut terminal = after(4, 20, &format!("{}\r\n\n\n", shown("i=1")));
    assert_eq!(terminal.pictures(1..=4).len(), 1);
    terminal.write(b"\x1b[H\x1b[J");
    assert_eq!(all(&terminal).len(), 0);
    // A part of the screen is not the screen.
    let terminal = after(4, 20, &format!("{}\x1b[J\x1b[K", shown("i=1")));
    assert_eq!(lines(&terminal), [0]);
    // What an editor has shown goes with it, and what was there before comes back.
    let editor = format!("{}\x1b[?1049h\x1b[2;1H{}", shown("i=1"), shown("i=2"));
    let mut terminal = after(4, 20, &editor);
    assert_eq!(lines(&terminal), [1]);
    terminal.write(b"\x1b[?1049l");
    assert_eq!(lines(&terminal), [0]);
}

#[test]
fn a_new_prompt_leaves_the_picture_in_its_line() {
    let text = format!("{}\x1b[H\x1b]133;A\x07$ \x1b]133;A\x07$ ", shown("i=1"));
    assert_eq!(lines(&after(4, 20, &text)), [0]);
}

#[test]
fn a_picture_may_come_in_pieces() {
    let (first, second) = FILE.split_at(8);
    let text = [
        order("a=T,f=100,i=7,m=1", first),
        order("m=1", ""),
        order("m=0", second),
    ];
    let mut terminal = after(5, 20, &text.concat());
    assert_eq!(all(&terminal)[0].picture.size, [20, 42]);
    assert_eq!(terminal.take_answers(), b"\x1b_Gi=7;OK\x1b\\");
    // Another order to take pictures away ends it.
    let text = [
        order("a=T,f=100,i=7,m=1", first),
        order("a=d", ""),
        shown("i=8"),
    ];
    assert_eq!(answer(&text.concat()), "\x1b_Gi=8;OK\x1b\\");
}

#[test]
fn a_program_hears_what_became_of_its_picture() {
    let said = |keys: &str, text: &str| {
        let answer = answer(&order(keys, text));
        let answer = answer.strip_prefix("\x1b_G").unwrap_or(&answer);
        answer.strip_suffix("\x1b\\").unwrap_or(answer).to_owned()
    };
    for (keys, text, wanted) in [
        ("a=q,i=1,f=24,s=2,v=1", RED, "i=1;OK"),
        ("a=q,i=1,f=24,s=1,v=1", RED, "i=1;OK"),
        ("a=q,i=1,f=24,s=2,v=1,o=z", "AAAA", "i=1;OK"),
        ("a=q,i=1,s=1,v=1", "AAAAAA==", "i=1;OK"),
        ("a=q,i=1,q=1,s=1,v=1", "AAAAAA==", ""),
        ("a=q,s=1,v=1", "AAAAAA==", ""),
        ("a=T,i=3,p=4,f=100", FILE, "i=3,p=4;OK"),
        ("I=5,f=100", FILE, "i=1,I=5;OK"),
        (
            "a=q,i=1,f=24,s=2,v=2",
            RED,
            "i=1;ENODATA:pixels are missing",
        ),
        ("a=q,i=1,q=2,f=24,s=2,v=2", RED, ""),
        (
            "a=q,i=1,f=24,s=0,v=2",
            RED,
            "i=1;EINVAL:a size that cannot be shown",
        ),
        (
            "a=q,i=1,f=24,s=9000,v=9000",
            RED,
            "i=1;EINVAL:a size that cannot be shown",
        ),
        ("a=q,i=1,f=100", RED, "i=1;EBADPNG:no PNG file"),
        // Files that end before their size.
        (
            "a=q,i=1,f=100",
            "iVBORw0KGgoAAAANSUhEUg==",
            "i=1;EBADPNG:no PNG file",
        ),
        (
            "a=q,i=1,f=100",
            "iVBORw0KGgoAAAANSUhEUgAAAAAA",
            "i=1;EBADPNG:no PNG file",
        ),
        ("a=q,i=1,f=99", RED, "i=1;EINVAL:unknown format"),
        ("a=q,i=1,o=y", RED, "i=1;EINVAL:unknown packing"),
        ("a=q,i=1,s=2", "?", "i=1;EINVAL:this is not base64"),
        ("a=q,i=1,s=2", "A", "i=1;EINVAL:this is not base64"),
        ("a=f,i=1", RED, "i=1;EINVAL:pictures do not move here"),
        ("a=p,i=1", "", "i=1;ENOENT:there is no such picture"),
        ("a=T,i=1,f=100,x=20", FILE, "i=1;EINVAL:this part is empty"),
        ("a=T,i=1,f=100,y=999", FILE, "i=1;EINVAL:this part is empty"),
    ] {
        assert_eq!(said(keys, text), wanted, "{keys}");
    }
}

#[test]
fn an_order_that_makes_no_sense_is_no_order() {
    for keys in [
        "a=q,i=1,=",
        "a=q,i=one",
        "a=q,i=\u{e9}",
        "a=q,\u{e9}=1",
        "a=q,i=1,s",
    ] {
        assert_eq!(answer(&order(keys, RED)), "", "{keys}");
    }
    assert_eq!(answer("\x1b_G\x1b\\\x1b_Xi=1\x1b\\"), "");
    let mut terminal = after(5, 20, "");
    terminal.write(b"\x1b_Ga=q,i=1,\xE9=1;/wAA\x1b\\\x1b_Ga=q,i=1,s=\xE9\xE9;/wAA\x1b\\");
    assert_eq!(terminal.take_answers(), b"");
}

#[test]
fn the_bytes_go_with_the_last_place() {
    let twice = format!("{}\x1b[3;5H{}", shown("i=1,p=1"), order("a=p,i=1,p=2", ""));
    let after_order = |keys: &str| {
        let mut terminal = after(5, 20, &format!("{twice}{}", order(keys, "")));
        terminal.take_answers();
        terminal.write(order("a=p,i=1,p=9", "").as_bytes());
        String::from_utf8(terminal.take_answers()).unwrap()
    };
    assert!(after_order("a=d,d=I,i=1,p=1").contains("OK"));
    assert!(after_order("a=d,d=A").contains("ENOENT"));
    // A program that gives only a number gets an id that is free.
    let named = format!("{}{}", shown("i=7"), order("a=t,I=3,f=24,s=2,v=1", RED));
    assert!(answer(&named).ends_with("i=8,I=3;OK\x1b\\"));
    // A view may ask for more lines than there are.
    let text = format!(
        "{twice}{}{}",
        shown("U=1,i=5,c=2,r=1"),
        cells(5, &[&[0, 0]])
    );
    assert_eq!(after(5, 20, &text).pictures(0..=1000).len(), 3);
}

#[test]
fn no_program_makes_the_terminal_read_a_file() {
    for medium in ["f", "t", "s", "\u{e9}", "300"] {
        let answer = answer(&order(
            &format!("a=T,i=1,f=100,t={medium}"),
            "L2V0Yy9wYXNzd2Q=",
        ));
        assert!(!answer.contains("OK"), "{medium}: {answer}");
    }
    let refused = answer(&order("a=q,i=1,t=f,s=1,v=1", "L2V0Yy9wYXNzd2Q="));
    assert_eq!(
        refused,
        "\x1b_Gi=1;EBADF:only pictures that come with their bytes\x1b\\"
    );
}

#[test]
fn a_picture_is_sent_once_and_shown_often() {
    let mut terminal = after(5, 20, &order("a=t,f=100,i=1", FILE));
    assert_eq!(all(&terminal).len(), 0);
    terminal.write(order("a=p,i=1,p=1,C=1", "").as_bytes());
    terminal.write(b"\r\n");
    terminal.write(order("a=p,i=1,p=2,C=1,z=-1", "").as_bytes());
    assert_eq!(
        lines(&terminal),
        [1, 0],
        "the one behind the text comes first"
    );
    // The same place again moves it.
    terminal.write(b"\r\n");
    terminal.write(order("a=p,i=1,p=2,C=1", "").as_bytes());
    assert_eq!(lines(&terminal), [0, 2]);
    // The same picture again takes the old one away.
    terminal.write(order("a=t,f=100,i=1", FILE).as_bytes());
    assert_eq!(lines(&terminal), []);
}

#[test]
fn a_program_takes_its_pictures_away() {
    let two = format!(
        "{}\x1b[3;5H{}\x1b[4;6H",
        shown("i=1,p=1,I=9"),
        shown("i=2,p=1,z=5")
    );
    for (keys, wanted) in [
        ("a=d", vec![]),
        ("a=d,d=A", vec![]),
        ("a=d,d=i,i=1", vec![2]),
        ("a=d,d=I,i=1,p=1", vec![2]),
        ("a=d,d=i,i=1,p=2", vec![0, 2]),
        ("a=d,d=i,i=5", vec![0, 2]),
        ("a=d,d=n,I=9", vec![2]),
        ("a=d,d=c", vec![0]),
        ("a=d,d=p,x=3,y=2", vec![2]),
        ("a=d,d=p,x=4,y=2", vec![0, 2]),
        ("a=d,d=q,x=5,y=3,z=5", vec![0]),
        ("a=d,d=q,x=5,y=3,z=4", vec![0, 2]),
        ("a=d,d=x,x=1", vec![2]),
        ("a=d,d=y,y=4", vec![0]),
        ("a=d,d=z,z=5", vec![0]),
        ("a=d,d=f", vec![0, 2]),
    ] {
        let mut terminal = after(5, 20, &two);
        terminal.take_answers();
        terminal.write(order(keys, "").as_bytes());
        assert_eq!(lines(&terminal), wanted, "{keys}");
        assert_eq!(terminal.take_answers(), b"");
        // A capital letter also takes the bytes.
        terminal.write(order("a=p,i=1", "").as_bytes());
        let is_gone = keys.contains("d=A") || keys.contains("d=I");
        let answer = String::from_utf8(terminal.take_answers()).unwrap();
        assert_eq!(answer.contains("ENOENT"), is_gone, "{keys}");
    }
    let mut empty = after(5, 20, "");
    assert_eq!(empty.pictures(0..=1000).len(), 0);
    empty.write(order("a=d", "").as_bytes());
    assert_eq!(all(&empty).len(), 0);
}

/// The marks for 0, 1 and 2.
const DIGITS: [char; 3] = ['\u{305}', '\u{30D}', '\u{30E}'];

/// Cells for a picture that is sent with this id. Each has its marks.
fn cells(id: u32, marks: &[&[usize]]) -> String {
    let [_, red, green, blue] = id.to_be_bytes();
    let mut text = format!("\x1b[38;2;{red};{green};{blue}m");
    for marks in marks {
        text.push(COVERED);
        text.extend(marks.iter().map(|&mark| DIGITS[mark]));
    }
    text + "\x1b[m"
}

/// Line, first column, number of cells, and the cell of the picture that is shown first.
fn parts(terminal: &Terminal) -> Vec<(u64, usize, usize, [f32; 2])> {
    let part = |shown: &Shown<'_>| {
        let place = &shown.place;
        let from = place.offset.map(|side| -side);
        (shown.line, place.column, shown.cells.unwrap(), from)
    };
    all(terminal).iter().map(part).collect()
}

#[test]
fn characters_can_stand_for_a_picture() {
    // 20 by 42 pixels are 5 by 4 cells when they are twice as large.
    let picture = shown("U=1,i=66051,c=5,r=4");
    let after_picture = |text: &str| after(5, 20, &format!("{picture}{text}"));
    assert_eq!(all(&after_picture("")).len(), 0);
    let rows = format!(
        "ab{}\r\n{}",
        cells(66051, &[&[0, 0], &[0, 1], &[0, 2]]),
        cells(66051, &[&[1, 0], &[1, 1]])
    );
    let terminal = after_picture(&rows);
    assert_eq!(
        parts(&terminal),
        [(0, 2, 3, [0.0, 0.0]), (1, 0, 2, [0.0, 1.0])]
    );
    assert_eq!(all(&terminal)[0].place.size, [5.0, 4.0]);
    // What marks leave out comes from the cell before.
    let terminal = after_picture(&cells(66051, &[&[1], &[1], &[]]));
    assert_eq!(parts(&terminal), [(0, 0, 3, [0.0, 1.0])]);
    let terminal = after_picture(&cells(66051, &[&[0, 0], &[0, 2], &[1]]));
    let starts: Vec<_> = parts(&terminal).iter().map(|part| part.3).collect();
    assert_eq!(starts, [[0.0, 0.0], [2.0, 0.0], [0.0, 1.0]]);
    // Such a picture outlives an empty screen, as the program only writes its text again.
    let text = format!("{}\x1b[H\x1b[2J", cells(66051, &[&[0, 0]]));
    let mut terminal = after_picture(&text);
    assert_eq!(all(&terminal).len(), 0);
    (0..200).for_each(|_| terminal.write(order("a=T,f=24,s=2,v=1", RED).as_bytes()));
    terminal.write(format!("\x1b[2J{}", cells(66051, &[&[0, 0]])).as_bytes());
    let in_text = |shown: &&Shown<'_>| shown.cells.is_some();
    assert_eq!(all(&terminal).iter().filter(in_text).count(), 1);
    // Nobody has sent this one.
    assert_eq!(all(&after_picture(&cells(5, &[&[0, 0]]))).len(), 0);
}

#[test]
fn a_picture_in_the_text_keeps_its_proportions() {
    // 2.5 by 2 cells in a room of 5 by 2: it stands in the middle.
    let text = format!(
        "{}{}",
        shown("U=1,i=5,c=5,r=2"),
        "\x1b[38;5;5m\u{10EEEE}\u{305}\u{305}"
    );
    let terminal = after(5, 20, &text);
    let place = &all(&terminal)[0].place;
    assert_eq!((place.size, place.offset), ([2.5, 2.0], [1.25, 0.0]));
}

#[test]
fn ids_and_places_of_any_size_are_named() {
    // The third mark is the highest byte of the id.
    let id = 2 << 24 | 7;
    let text = format!(
        "{}{}",
        shown(&format!("U=1,i={id},c=2,r=1")),
        cells(7, &[&[0, 0, 2], &[], &[0, 0, 1]])
    );
    assert_eq!(
        parts(&after(5, 20, &text)),
        [(0, 0, 2, parts(&after(5, 20, &text))[0].3)]
    );
    // The colour of the underline is the number of the place.
    let two = format!(
        "{}{}",
        shown("U=1,i=5,p=1,c=2,r=1"),
        order("a=p,U=1,i=5,p=2,c=9,r=1", "")
    );
    let width = |number: u32| {
        let text = format!("{two}\x1b[38;5;5;58;5;{number}m\u{10EEEE}\u{305}\u{305}");
        let terminal = after(5, 20, &text);
        let left = all(&terminal).first().map(|shown| shown.place.offset[0]);
        left
    };
    assert!(width(2) > width(1) && width(1).is_some());
    assert_eq!(width(3), None);
}
