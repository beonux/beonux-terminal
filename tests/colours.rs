// SPDX-License-Identifier: MIT OR Apache-2.0
//! Colours and looks of text.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod support;

use beonux_terminal::colours::{contrast, read, readable, Colours, Name, Theme};
use beonux_terminal::style::{attribute, Colour, Style, Underline};
use support::after;

/// The look of the letter after this sequence.
fn style(order: &str) -> Style {
    let terminal = after(2, 20, &format!("\x1b[{order}mx"));
    terminal.screen().line(0).unwrap().runs[0].style
}

#[test]
fn attributes_go_on_and_off() {
    for (on, off, bit) in [
        (1, 22, attribute::BOLD),
        (2, 22, attribute::FAINT),
        (3, 23, attribute::ITALIC),
        (5, 25, attribute::BLINK),
        (7, 27, attribute::INVERSE),
        (8, 28, attribute::HIDDEN),
        (9, 29, attribute::STRUCK),
    ] {
        assert!(style(&on.to_string()).has(bit), "{on}");
        assert_eq!(style(&format!("{on};{off}")), Style::default(), "{on}");
    }
    assert_eq!(style("1;3;31;0"), Style::default());
}

#[test]
fn every_way_to_write_a_colour_is_read() {
    let exact = Colour::exact(1, 2, 3);
    for order in ["38;2;1;2;3", "38:2:1:2:3", "38:2::1:2:3"] {
        assert_eq!(style(order).text, exact, "{order}");
    }
    assert_eq!(style("48;5;200").ground, Colour::numbered(200));
    assert_eq!(style("58:5:9").line, Colour::numbered(9));
    assert_eq!(style("58:5:9;59").line, Colour::USUAL);
    assert_eq!(
        [style("31").text, style("97").text],
        [1, 15].map(Colour::numbered)
    );
    assert_eq!(
        [style("42").ground, style("100").ground],
        [2, 8].map(Colour::numbered)
    );
    assert_eq!(style("31;42;39;49"), Style::default());
    // The numbers after a colour are read as attributes again.
    assert!(style("38;5;1;1").has(attribute::BOLD));
    for wrong in ["38;2;999;0;0", "38;5", "38;7", "38:7", "38;5;256", "77"] {
        assert_eq!(style(wrong).text, Colour::USUAL, "{wrong}");
    }
}

#[test]
fn underlines_have_five_kinds() {
    use Underline::*;
    let kinds = [None, Single, Double, Curly, Dotted, Dashed];
    for (number, kind) in kinds.into_iter().enumerate() {
        assert_eq!(style(&format!("4:{number}")).underline, kind);
    }
    assert_eq!(
        [
            style("4").underline,
            style("21").underline,
            style("4;24").underline
        ],
        [Single, Double, None]
    );
}

#[test]
fn erased_cells_keep_only_the_ground() {
    let terminal = after(2, 5, "\x1b[1;31;44m\x1b[K");
    let run = terminal.screen().line(0).unwrap().runs[0];
    assert_eq!(
        (run.columns, run.style),
        (
            5,
            Style {
                ground: Colour::numbered(4),
                ..Style::default()
            }
        )
    );
}

#[test]
fn colours_change_and_go_back() {
    let mut terminal = after(
        2,
        5,
        "\x1b]4;1;rgb:f/80/0000;2;#010203\x07\x1b]12;#040506\x07",
    );
    let named =
        |terminal: &beonux_terminal::terminal::Terminal, name| terminal.colours().named(name);
    assert_eq!(named(&terminal, Name::Numbered(1)), [255, 128, 0]);
    terminal.write(b"\x1b]104;1\x07\x1b]112\x07");
    assert_eq!(
        [Name::Numbered(1), Name::Numbered(2), Name::Cursor].map(|name| named(&terminal, name)),
        [[4; 3], [1, 2, 3], [3; 3]]
    );
    terminal.write(b"\x1b]104\x07\x1b]10;#\xc3\xa9aaaa\x07\x1b]10;rgb:1/2\x07\x1b]10;rgb:1/2/3/4\x07\x1b]10;rgb:+1/2/3\x07\x1b]110\x07\x1b]111\x07");
    assert_eq!(
        [Name::Numbered(2), Name::Text].map(|name| named(&terminal, name)),
        [[4; 3], [1; 3]]
    );
    assert_eq!(
        [16, 231, 232, 255].map(|number| named(&terminal, Name::Numbered(number))),
        [[0; 3], [255; 3], [8; 3], [238; 3]]
    );
    terminal.set_theme(beonux_terminal::colours::Theme {
        text: [9; 3],
        ..support::THEME
    });
    assert_eq!(terminal.colours().exact(Colour::USUAL, Name::Text), [9; 3]);
    assert_eq!(
        terminal.colours().exact(Colour::numbered(1), Name::Text),
        [4; 3]
    );
    assert_eq!(
        terminal.colours().exact(Colour::exact(7, 8, 9), Name::Text),
        [7, 8, 9]
    );
}

#[test]
fn every_colour_can_be_read_on_the_page() {
    let (light, dark) = ([0xF3, 0xEC, 0xE2], [0x0D, 0x0D, 0x17]);
    let parts = [0, 85, 170, 255];
    for (ground, strongest) in [(light, [0x2A, 0x23, 0x20]), (dark, [0xF1, 0xF0, 0xF8])] {
        for number in 0..64 {
            let colour = [parts[number / 16], parts[number / 4 % 4], parts[number % 4]];
            let read = readable(colour, ground, strongest);
            assert!(contrast(read, ground) >= 7.0, "{colour:?} on {ground:?}");
            let was_readable = contrast(colour, ground) >= 7.0;
            assert_eq!(read == colour, was_readable, "{colour:?} on {ground:?}");
        }
    }
}

#[test]
fn a_colour_with_a_fault_is_no_colour() {
    assert_eq!(read("rgb:1/22/333"), Some([0x11, 0x22, 0x33]));
    let faults = [
        "",
        "red",
        "#12345",
        "#12345x",
        "#+12345",
        "rgb:",
        "rgb:1",
        "rgb:1/2",
        "rgb:1/2/3/4",
        "rgb:x/2/3",
        "rgb:1/x/3",
        "rgb:1/2/x",
        "rgb:1/2/12345",
        "rgb:1/2/+3",
    ];
    for text in faults {
        assert_eq!(read(text), None, "{text}");
    }
}

#[test]
fn a_look_that_is_cut_off_changes_nothing() {
    for order in [
        "38",
        "38;5",
        "38;5;256",
        "38;2",
        "38;2;1",
        "38;2;1;2",
        "38;2;256;1;1",
        "38;2;1;256;1",
        "38;2;1;1;256",
        "38;9",
    ] {
        assert_eq!(style(order).text, Colour::USUAL, "{order}");
    }
}

#[test]
fn an_unknown_number_or_colour_changes_nothing() {
    let terminal = after(
        2,
        20,
        "\x1b]4;x;#010203\x07\x1b]4;300;#010203\x07\x1b]4;1;red\x07",
    );
    assert_eq!(terminal.colours().named(Name::Numbered(1)), [4; 3]);
}

/// Dark letters on a light page, and numbered colours between both.
const PAGE: Theme = Theme {
    text: [20; 3],
    ground: [250; 3],
    cursor: [20; 3],
    numbered: [[200; 3]; 16],
};

fn seen(order: &str, is_picture: bool) -> ([u8; 3], Option<[u8; 3]>) {
    Colours::new(PAGE).pair(&style(order), is_picture)
}

#[test]
fn letters_are_seen_on_every_colour_of_the_theme() {
    assert_eq!(seen("0", false), ([20; 3], None));
    let (letters, ground) = seen("31", false);
    assert_eq!(ground, None);
    assert!(contrast(letters, PAGE.ground) >= 7.0, "{letters:?}");
    let (letters, ground) = seen("37;41", false);
    assert_eq!(ground, Some([200; 3]));
    assert!(contrast(letters, [200; 3]) >= 7.0, "{letters:?}");
}

#[test]
fn colours_that_a_program_has_chosen_exactly_stay() {
    let chosen = "38;2;90;90;90;48;2;80;80;80";
    assert_eq!(seen(chosen, false), ([90; 3], Some([80; 3])));
    // Without a colour for the letters, the better one of the two usual ones.
    assert_eq!(seen("48;2;0;0;0", false), ([250; 3], Some([0; 3])));
    assert_eq!(seen("48;2;255;255;255", false), ([20; 3], Some([255; 3])));
}

#[test]
fn a_picture_keeps_its_colours_and_faint_letters_are_nearer_to_the_ground() {
    assert_eq!(seen("31", true), ([200; 3], None));
    assert_eq!(seen("2", false), ([77; 3], None));
    assert_eq!(seen("7", false), ([250; 3], Some([20; 3])));
    assert_eq!(seen("2;7", false), ([169; 3], Some([20; 3])));
}

/// The page and the letters of Beonux, in light and in dark.
const PAGES: [(&str, &str); 2] = [("#F2ECE3", "#2A2320"), ("#0D0D18", "#F1F0F8")];

#[test]
fn faint_letters_can_still_be_read() {
    for (ground, text) in PAGES.map(|(ground, text)| (read(ground).unwrap(), read(text).unwrap())) {
        let theme = Theme {
            text,
            ground,
            ..PAGE
        };
        let (faint, _) = Colours::new(theme).pair(&style("2"), false);
        assert!(contrast(faint, ground) >= 7.0, "{faint:?} on {ground:?}");
        assert!(contrast(faint, ground) < contrast(text, ground));
        let (inverse, block) = Colours::new(theme).pair(&style("2;7"), false);
        assert!(contrast(inverse, block.unwrap()) >= 7.0, "{inverse:?}");
    }
}
