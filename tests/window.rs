// SPDX-License-Identifier: MIT OR Apache-2.0
//! Where lines are on the window, and characters that are drawn.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod support;

use beonux_terminal::layout::{Measures, Position};
use beonux_terminal::shapes::{shape, Shape, SIGN};
use beonux_terminal::terminal::Terminal;
use support::after;

const MEASURES: Measures = Measures {
    line: 20.0,
    around_block: 10.0,
    above_output: 5.0,
    below_last: 15.0,
};

/// Two blocks: lines 0 to 2, and 3.
fn two_blocks() -> Terminal {
    after(
        10,
        9,
        "\x1b]133;A\x07$ \x1b]133;B\x07x\r\n\x1b]133;C\x07a\r\nb\r\n\x1b]133;D\x07\x1b]133;A\x07$ ",
    )
}

fn tops(terminal: &Terminal, position: Position, height: f64) -> Vec<(u64, f64)> {
    let lines = MEASURES.place(terminal.screen(), position, height);
    lines.iter().map(|line| (line.number, line.top)).collect()
}

#[test]
fn blocks_and_output_have_room_above_them() {
    let terminal = two_blocks();
    let lines = tops(&terminal, Position::default(), 200.0);
    // 21 above a block, and 5 above its output.
    assert_eq!(lines, [(3, 165.0), (2, 124.0), (1, 104.0), (0, 79.0)]);
    let lines = MEASURES.place(terminal.screen(), Position::default(), 200.0);
    assert_eq!(
        lines
            .iter()
            .map(|line| line.begins_block)
            .collect::<Vec<_>>(),
        [true, false, false, true]
    );
}

#[test]
fn lines_above_the_window_are_left_out() {
    assert_eq!(
        tops(&two_blocks(), Position::default(), 60.0),
        [(3, 25.0), (2, -16.0)]
    );
}

#[test]
fn a_whole_window_of_rows_fits_with_the_room_of_its_block() {
    let rows = MEASURES.rows(226.0);
    assert_eq!((rows, MEASURES.rows(225.0), MEASURES.rows(1.0)), (10, 9, 1));
}

#[test]
fn scrolling_moves_the_text_by_that_many_pixels_and_back() {
    let text = "\x1b]133;A\x07x\r\n".repeat(40);
    let terminal = after(5, 9, &text);
    let screen = terminal.screen();
    let start = tops(&terminal, Position::default(), 100.0);
    let mut position = Position::default();
    for by in [3.0, 40.0, 0.5, 200.0] {
        position = MEASURES.scroll(screen, position, by, 100.0);
    }
    let moved = tops(&terminal, position, 100.0);
    let (number, top) = moved[2];
    let before = MEASURES.place(screen, Position::default(), 9999.0);
    let before = before
        .iter()
        .find(|line| line.number == number)
        .unwrap()
        .top
        - 9899.0;
    assert_eq!(top - before, 243.5);
    assert!(!position.is_end());
    position = MEASURES.scroll(screen, position, -243.5, 100.0);
    assert_eq!(tops(&terminal, position, 100.0), start);
    assert!(MEASURES.scroll(screen, position, -1.0, 100.0).is_end());
}

#[test]
fn nobody_scrolls_past_the_oldest_line() {
    let terminal = after(5, 9, &"x\r\n".repeat(40));
    let screen = terminal.screen();
    let top = MEASURES.scroll(screen, Position::default(), 1e9, 100.0);
    let lines = tops(&terminal, top, 100.0);
    assert_eq!(*lines.last().unwrap(), (0, 0.0));
    // Everything fits, so there is nowhere to go.
    let short = after(5, 9, "x");
    assert!(MEASURES
        .scroll(short.screen(), Position::default(), 50.0, 100.0)
        .is_end());
}

#[test]
fn text_stays_in_its_place_while_more_is_written() {
    let mut terminal = after(5, 9, &"x\r\n".repeat(40));
    let position = MEASURES.scroll(terminal.screen(), Position::default(), 33.0, 100.0);
    let before = tops(&terminal, position, 100.0);
    terminal.write(b"y\r\ny\r\n");
    assert_eq!(tops(&terminal, position, 100.0), before);
    assert_ne!(tops(&terminal, Position::default(), 100.0), before);
    assert_eq!(tops(&terminal, Position::at(9), 100.0)[0], (9, 65.0));
}

/// The cell as text, eight pixels wide and sixteen high.
fn drawn(character: char) -> String {
    let Some(Shape::Rectangles(rectangles, _)) = shape(character, [8.0, 16.0], 1.0) else {
        panic!("{character} is not made of rectangles");
    };
    let is_in = |x: f32, y: f32| {
        rectangles.iter().any(|[left, top, width, height]| {
            (*left..left + width).contains(&x) && (*top..top + height).contains(&y)
        })
    };
    let row = |y: u8| {
        (0..8u8)
            .map(|x| if is_in(x.into(), y.into()) { '#' } else { '.' })
            .collect()
    };
    (0..16).map(row).collect::<Vec<String>>().join("\n")
}

/// The rows from the sixth to the eleventh, where the lines meet.
fn meeting(character: char) -> Vec<String> {
    drawn(character)
        .lines()
        .skip(5)
        .take(5)
        .map(str::to_owned)
        .collect()
}

#[test]
fn box_lines_meet_in_the_middle() {
    assert_eq!(
        meeting('─'),
        ["........", "........", "########", "........", "........"]
    );
    assert_eq!(
        meeting('┌'),
        ["........", "........", "...#####", "...#....", "...#...."]
    );
    assert_eq!(
        meeting('┘'),
        ["...#....", "...#....", "####....", "........", "........"]
    );
    assert_eq!(
        meeting('┼'),
        ["...#....", "...#....", "########", "...#....", "...#...."]
    );
}

#[test]
fn double_lines_have_clean_corners() {
    assert_eq!(
        meeting('╔'),
        ["........", "..######", "..#.....", "..#.####", "..#.#..."]
    );
    assert_eq!(
        meeting('╝'),
        ["..#.#...", "###.#...", "....#...", "#####...", "........"]
    );
    assert_eq!(
        meeting('╬'),
        ["..#.#...", "###.####", "........", "###.####", "..#.#..."]
    );
    assert_eq!(
        meeting('╠'),
        ["..#.#...", "..#.####", "..#.....", "..#.####", "..#.#..."]
    );
}

#[test]
fn heavy_lines_are_twice_as_thick() {
    assert_eq!(
        meeting('━'),
        ["........", "........", "########", "########", "........"]
    );
    assert_eq!(meeting('┃')[0], "...##...");
    assert_eq!(
        meeting('┏'),
        ["........", "........", "...#####", "...#####", "...##..."]
    );
    assert_eq!(
        meeting('┛'),
        ["...##...", "...##...", "#####...", "#####...", "........"]
    );
    assert_eq!(meeting('┠')[2], "...#####");
}

#[test]
fn every_line_reaches_the_edge_of_its_cell() {
    let names = "─━│┃┌┐└┘├┤┬┴┼═║╔╗╚╝╠╣╦╩╬╪╫╞╡╥╨╴╵╶╷";
    for character in names.chars() {
        let picture = drawn(character);
        let rows: Vec<&str> = picture.lines().collect();
        let edges = [
            rows.iter().any(|row| row.starts_with('#')),
            rows.iter().any(|row| row.ends_with('#')),
            rows[0].contains('#'),
            rows[15].contains('#'),
        ];
        let flat = "─━═╴".contains(character);
        assert!(edges.contains(&true) && (!flat || edges[0]), "{character}");
    }
}

#[test]
fn blocks_fill_their_part_of_the_cell() {
    let filled = |character| drawn(character).matches('#').count();
    let counts = "▀▁▄█▉▌▏▐▔▕▖▗▘▙▚▛▜▝▞▟"
        .chars()
        .map(filled)
        .collect::<Vec<_>>();
    let expected = [
        64, 16, 64, 128, 112, 64, 16, 64, 16, 16, 32, 32, 32, 96, 64, 96, 96, 32, 64, 96,
    ];
    assert_eq!(counts, expected);
    for (character, strength) in [('░', 0.25), ('▒', 0.5), ('▓', 0.75)] {
        let Some(Shape::Rectangles(_, found)) = shape(character, [8.0, 16.0], 1.0) else {
            panic!()
        };
        assert_eq!(found, strength);
    }
}

#[test]
fn round_corners_and_points_are_shapes_of_their_own() {
    let of = |character| shape(character, [8.0, 16.0], 1.0);
    assert_eq!(
        of('╭'),
        Some(Shape::Bend([[8.0, 7.5], [3.5, 7.5], [3.5, 16.0]], 1.0))
    );
    assert_eq!(
        of('╯'),
        Some(Shape::Bend([[0.0, 7.5], [3.5, 7.5], [3.5, 0.0]], 1.0))
    );
    assert!(matches!(of('╮'), Some(Shape::Bend(..))) && matches!(of('╰'), Some(Shape::Bend(..))));
    assert_eq!(
        of('\u{e0b0}'),
        Some(Shape::Corners(vec![[0.0, 0.0], [8.0, 8.0], [0.0, 16.0]]))
    );
    assert_eq!(
        of('\u{e0b2}'),
        Some(Shape::Corners(vec![[8.0, 0.0], [0.0, 8.0], [8.0, 16.0]]))
    );
    assert_eq!([of('a'), of('╱'), of('┄')], [None, None, None]);
}

#[test]
fn the_sign_of_a_terminal_stays_in_its_room() {
    for (size, pixel) in [([16.0, 21.0], 1.0), ([33.0, 42.0], 0.5), ([8.0, 12.0], 1.0)] {
        let Some(Shape::Strokes(lines, thickness)) = shape(SIGN, size, pixel) else {
            panic!("no sign");
        };
        assert_eq!(lines.len(), 3, "a frame, a prompt and a line");
        assert_eq!(lines[0].first(), lines[0].last());
        assert!(thickness >= pixel);
        let half = thickness / 2.0;
        for [x, y] in lines.into_iter().flatten() {
            assert!(x >= half && x + half <= size[0], "{x} in {size:?}");
            assert!(y >= half && y + half <= size[1], "{y} in {size:?}");
        }
    }
}

#[test]
fn the_same_line_can_be_put_at_the_top_again() {
    let terminal = after(5, 9, &"\x1b]133;A\x07x\r\na\r\nb\r\n".repeat(30));
    let screen = terminal.screen();
    for by in [37.5, 200.0, 801.0, 5000.0] {
        let position = MEASURES.scroll(screen, Position::default(), by, 300.0);
        let lines = tops(&terminal, position, 300.0);
        let top = lines.iter().rfind(|(_, top)| *top >= 0.0).unwrap();
        let again = MEASURES.from_top(screen, *top, 300.0);
        assert_eq!(tops(&terminal, again, 300.0), lines, "{by} pixels up");
    }
    // Too little text below it: then the end is in sight.
    let last = (screen.end() - 2, 10.0);
    assert!(MEASURES.from_top(screen, last, 300.0).is_end());
    assert!(MEASURES.from_top(screen, (u64::MAX, 0.0), 300.0).is_end());
}
