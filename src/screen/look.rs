// SPDX-License-Identifier: MIT OR Apache-2.0
//! The styles and marks in use on a screen.

use super::Screen;
use crate::looks::Looks;
use crate::style::Style;
use std::collections::HashSet;

impl Screen {
    /// The number of the style of the cursor.
    pub(super) fn look(&mut self) -> u16 {
        if let Some(look) = self.look {
            return look;
        }
        let style = self.cursor.style;
        let look = self.numbered(|looks| looks.of_style(style));
        self.look = Some(look);
        look
    }

    /// The number of the style of erased cells.
    pub(super) fn erased_look(&mut self) -> u16 {
        let style = self.cursor.style.erased();
        if style == Style::default() {
            return 0;
        }
        self.numbered(|looks| looks.of_style(style))
    }

    /// Asks for a number. If the table is full, it is made anew from what is on the screen.
    pub(super) fn numbered(&mut self, ask: impl Fn(&mut Looks) -> Option<u16>) -> u16 {
        ask(&mut self.looks)
            .or_else(|| {
                self.renew_looks();
                ask(&mut self.looks)
            })
            // More than 65,535 looks on one screen: the rest are drawn as usual.
            .unwrap_or(0)
    }

    fn renew_looks(&mut self) {
        let cells = || self.rows.iter().flat_map(|row| row.cells());
        let styles = cells().map(|cell| cell.style).collect::<HashSet<_>>().len();
        let marks = cells().map(|cell| cell.marks).collect::<HashSet<_>>().len();
        let old = self.looks.renew(styles, marks);
        for row in self.rows.iter_mut() {
            // The row looks the same, so it keeps its stamp.
            for cell in row.cells_as_they_look() {
                cell.style = self.looks.of_style(old.style(cell.style)).unwrap_or(0);
                cell.marks = self.looks.of_marks(old.marks(cell.marks)).unwrap_or(0);
            }
        }
        self.look = None;
    }
}
