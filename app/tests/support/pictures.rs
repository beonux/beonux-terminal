// SPDX-License-Identifier: MIT OR Apache-2.0
//! Pictures that programs send, as they look in the window.

use gtk::prelude::*;
use gtk::{gdk, gio, glib};

use crate::looks::pixels;
use crate::stage::Stage;

const RED: [u8; 3] = [255, 0, 0];
const BLUE: [u8; 3] = [0, 0, 255];

/// The first number and how many there are to the last.
fn extent(numbers: impl Iterator<Item = usize> + Clone) -> Option<[usize; 2]> {
    let first = numbers.clone().min()?;
    Some([first, numbers.max()? + 1 - first])
}

/// Left, top, width and height of everything in this colour, and how many pixels have it.
fn area(stage: &Stage, [red, green, blue]: [u8; 3]) -> Option<([usize; 4], usize)> {
    let (bytes, line) = pixels(stage);
    // The bytes of a pixel begin with blue.
    let is_it = |pixel: &[u8]| pixel[..3] == [blue, green, red];
    let places = bytes.chunks(4).enumerate();
    let places = places.filter_map(|(place, pixel)| is_it(pixel).then_some(place));
    let places: Vec<usize> = places.collect();
    let across = line / 4;
    let [left, width] = extent(places.iter().map(|place| place % across))?;
    let [top, height] = extent(places.iter().map(|place| place / across))?;
    Some(([left, top, width, height], places.len()))
}

/// Writes an order for the terminal into a file, and shows it.
fn show(stage: &Stage, keys: &str, bytes: &[u8]) {
    let text = glib::base64_encode(bytes);
    let pieces: Vec<&str> = text
        .as_bytes()
        .chunks(4096)
        .map(|piece| std::str::from_utf8(piece).unwrap())
        .collect();
    let mut order = String::new();
    for (number, piece) in pieces.iter().enumerate() {
        let keys = if number == 0 { keys } else { "q=2" };
        let has_more = u8::from(number + 1 < pieces.len());
        order.push_str(&format!("\x1b_G{keys},q=2,m={has_more};{piece}\x1b\\"));
    }
    std::fs::write(stage.home.join("picture"), order).unwrap();
    stage.run("clear; cat picture; echo");
}

/// A picture of one colour.
fn plain(colour: [u8; 3], pixels: usize) -> Vec<u8> {
    colour.repeat(pixels)
}

fn png(colour: [u8; 3], width: usize, height: usize) -> Vec<u8> {
    let bytes = glib::Bytes::from_owned(plain(colour, width * height));
    let format = gdk::MemoryFormat::R8g8b8;
    let texture = gdk::MemoryTexture::new(width as i32, height as i32, format, &bytes, width * 3);
    texture.save_to_png_bytes().to_vec()
}

fn packed(bytes: &[u8]) -> Vec<u8> {
    let zlib = gio::ZlibCompressor::new(gio::ZlibCompressorFormat::Zlib, -1);
    let stream = gio::MemoryInputStream::from_bytes(&glib::Bytes::from(bytes));
    let stream = gio::ConverterInputStream::new(&stream, &zlib);
    let mut packed = vec![0; bytes.len() + 99];
    let (length, _) = stream
        .read_all(&mut packed, gio::Cancellable::NONE)
        .unwrap();
    packed.truncate(length);
    packed
}

pub fn shows_what_programs_send() {
    let stage = Stage::new("pictures", "$ ");
    let (cell, _) = cell(&stage);
    // The same place in every kind: ten cells wide and three lines high.
    let raw = plain(RED, 100 * 50);
    let large = png(BLUE, 1000, 500);
    let kinds: [(&str, &str, Vec<u8>, [u8; 3]); 5] = [
        ("raw", "f=24,s=100,v=50", raw.clone(), RED),
        ("packed", "f=24,s=100,v=50,o=z", packed(&raw), RED),
        ("a small file", "f=100", png(BLUE, 40, 20), BLUE),
        ("a large file", "f=100", large, BLUE),
        ("behind the text", "f=24,s=100,v=50,z=-1", raw.clone(), RED),
    ];
    for (name, keys, bytes, colour) in kinds {
        show(&stage, &format!("a=T,{keys},c=10,r=3"), &bytes);
        stage.wait(name, |stage| area(stage, colour).is_some());
        let ([left, _, width, height], count) = area(&stage, colour).unwrap();
        assert_eq!((left, width), (21, 10 * cell[0]), "{name}");
        assert_eq!(height, 3 * cell[1], "{name}");
        assert_eq!(count, width * height, "{name}");
        stage.shoot(&format!("picture-{}", name.replace(' ', "-")));
    }
    // Characters that stand for it, as programs write them in tmux.
    show(&stage, "a=T,f=24,s=100,v=50,i=1,U=1,c=6,r=2", &raw);
    assert_eq!(area(&stage, RED), None);
    stage.run("printf '\\e[38;5;1m\\U10EEEE\\u0305\\U10EEEE\\U10EEEE\\e[m\\n'");
    let ([left, _, width, height], _) = area(&stage, RED).unwrap();
    assert_eq!((left, width), (21, 3 * cell[0]));
    assert!(height <= cell[1], "one line of two");
    // Damaged bytes show nothing, and the next picture is seen again.
    show(&stage, "a=T,f=24,s=100,v=50,o=z,c=10,r=3", &raw);
    assert_eq!(area(&stage, RED), None);
    // The right half of a picture that is half red and half blue.
    let halves = [plain(RED, 10), plain(BLUE, 10)].concat();
    show(&stage, "a=T,f=24,s=20,v=1,x=10,c=4,r=2", &halves);
    let (blue, _) = area(&stage, BLUE).unwrap();
    // Ten pixels are made four cells wide, so the first ones are mixed with their neighbour.
    assert!((3 * cell[0]..=4 * cell[0]).contains(&blue[2]), "{blue:?}");
    assert_eq!(area(&stage, RED), None);
}

/// Width and height of a cell, which the terminal tells to programs.
fn cell(stage: &Stage) -> ([usize; 2], String) {
    stage.run("clear; printf '\\e[16t'; IFS= read -rsd t size; echo \"${size#*[}\"");
    let text = stage.text();
    let sizes = text
        .lines()
        .find(|line| line.starts_with("6;"))
        .expect("a size");
    let mut sizes = sizes.split(';').skip(1).map(|size| size.parse().unwrap());
    let (height, width) = (sizes.next().unwrap(), sizes.next().unwrap());
    ([width, height], text)
}

pub fn goes_where_text_is_written() {
    let stage = Stage::new("sixel", "$ ");
    let ([width, height], _) = cell(&stage);
    // Eight cells wide and two lines high.
    let row = format!("#1!{}~-", width * 8);
    let dots = row.repeat((height * 2).div_ceil(6));
    let picture = format!(
        "\x1bPq\"1;1;{};{}#1;2;100;0;0{dots}\x1b\\",
        width * 8,
        height * 2
    );
    std::fs::write(stage.home.join("sixel"), picture).unwrap();
    stage.run("clear; cat sixel; echo");
    stage.wait("a picture", |stage| area(stage, RED).is_some());
    let (whole, count) = area(&stage, RED).unwrap();
    assert_eq!((whole[0], whole[2]), (21, width * 8));
    stage.shoot("sixel");
    // Three blanks in its first line.
    stage.run("clear; cat sixel; printf '\\e[A\\e[2C   \\n\\n'");
    let (after, left) = area(&stage, RED).unwrap();
    assert_eq!(after[2], whole[2]);
    assert_eq!(count - left, 3 * width * height);
    stage.shoot("sixel-text");
}
