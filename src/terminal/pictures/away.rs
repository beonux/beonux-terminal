// SPDX-License-Identifier: MIT OR Apache-2.0
//! Takes pictures away.

use super::order::Order;
use crate::pictures::Placement;
use crate::terminal::State;

impl State {
    /// Takes away the pictures that can be seen, as the whole screen is emptied.
    pub(in crate::terminal) fn clear_pictures(&mut self) {
        self.hide_pictures(false, |_, _| true);
        self.prune_pictures();
    }

    /// The first row of each picture on the screen, by the number of its line. It is below 0 if the
    /// picture begins above the screen.
    fn first_rows(&self) -> Vec<(u32, i64)> {
        let screen = self.alternate.as_ref().unwrap_or(&self.main);
        let top = screen.top();
        let shown = self.pictures_in(top..=screen.numbers().end - 1);
        let row = |line: u64| line as i64 - top as i64;
        let rows = shown
            .iter()
            .map(|shown| (shown.place.anchor, row(shown.line)));
        rows.collect()
    }

    /// Takes pictures away that can be seen and for which this holds. It gets the first row.
    fn hide_pictures(&mut self, frees: bool, is_it: impl Fn(&Placement, i64) -> bool) {
        if self.pictures.is_empty() {
            return;
        }
        let rows = self.first_rows();
        self.pictures.hide(frees, |place| {
            let row = rows.iter().find(|(anchor, _)| *anchor == place.anchor);
            row.is_some_and(|&(_, row)| is_it(place, row))
        });
    }

    /// `d=a` takes all away that can be seen, other letters choose. Capital ones free the memory.
    pub(super) fn delete_pictures(&mut self, order: &Order) {
        let letter = order.letter(b'd', b'a');
        if matches!(letter, b'i' | b'I' | b'n' | b'N') {
            return self.delete_named(order, letter);
        }
        let wanted = self.wanted_cells(order, letter.to_ascii_lowercase());
        let depth = order.get(b'z') as i32;
        let has_depth = matches!(letter, b'q' | b'Q' | b'z' | b'Z');
        let Some(wanted) = wanted else { return };
        self.hide_pictures(letter.is_ascii_uppercase(), |place, top| {
            has(place, top, wanted) && (!has_depth || place.depth == depth)
        });
    }

    /// The column and the row that a picture has to touch. Nothing in one of them means any.
    fn wanted_cells(&self, order: &Order, letter: u8) -> Option<[Option<i64>; 2]> {
        let told = |key| Some(i64::from(order.get(key)) - 1);
        let screen = self.alternate.as_ref().unwrap_or(&self.main);
        let cursor = screen.cursor();
        match letter {
            b'a' | b'z' => Some([None, None]),
            b'c' => Some([Some(cursor.column as i64), Some(cursor.row as i64)]),
            b'p' | b'q' => Some([told(b'x'), told(b'y')]),
            b'x' => Some([told(b'x'), None]),
            b'y' => Some([None, told(b'y')]),
            _ => None,
        }
    }

    /// Takes one picture away, or one of its places.
    fn delete_named(&mut self, order: &Order, letter: u8) {
        let mut name = order.name();
        if letter.eq_ignore_ascii_case(&b'i') {
            name.number = 0;
        } else {
            name.id = 0;
        }
        let Some((serial, _)) = self.pictures.find(name) else {
            return;
        };
        let number = order.get(b'p');
        let is_it =
            |place: &Placement| place.picture == serial && (number == 0 || place.number == number);
        self.pictures.hide(false, is_it);
        if letter.is_ascii_uppercase() {
            self.pictures.remove_unused(serial);
        }
    }
}

/// Whether a picture that begins in this row touches this column and this row.
fn has(place: &Placement, top: i64, [column, row]: [Option<i64>; 2]) -> bool {
    let [columns, rows] = place.cells().map(|count| count as i64);
    let left = place.column as i64;
    let is_in = |start: i64, count: i64, wanted: Option<i64>| {
        wanted.is_none_or(|wanted| (start..start + count).contains(&wanted))
    };
    is_in(left, columns, column) && is_in(top, rows, row)
}
