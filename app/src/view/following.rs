// SPDX-License-Identifier: MIT OR Apache-2.0
//! The same text stays in sight when the window gets another width and its lines are wrapped anew.

use beonux_terminal::layout::Placed;
use beonux_terminal_session::Size;

use super::state::State;

impl State {
    /// Tells the program and the terminal a new size. Who reads old lines still has the same one at
    /// the top, and what is marked stays marked, and in sight if it was.
    pub fn resize(&mut self, size: Size, before: f64) {
        self.size = size;
        let old = self.seen_lines(before);
        let top = old.iter().rfind(|line| line.top >= 0.0);
        let shows_marked = self.selection.is_some_and(|marked| {
            let start = marked.start.0;
            old.iter().any(|line| line.number == start)
        });
        let Some(line) = self.move_marked(size, top.map(|line| line.number)) else {
            return;
        };
        if let Some(top) = top {
            self.keep_in_sight((line, top.top), shows_marked);
        }
    }

    /// Wraps all lines again, moves the marks with their text, and says where this line is now.
    fn move_marked(&mut self, size: Size, line: Option<u64>) -> Option<u64> {
        let marked = self.selection.as_mut();
        let ends = marked.as_ref().map(|marked| (marked.start, marked.end));
        let (start, end) = ends.unwrap_or_default();
        let mut places = [start, end, (line.unwrap_or_default(), 0)];
        self.session.as_ref()?.resize(size, &mut places);
        if let Some(marked) = marked {
            [marked.start, marked.end] = [places[0], places[1]];
        }
        Some(places[2].0)
    }

    /// The lines in sight of somebody who reads old ones. Nothing at the end, where the newest
    /// lines stay in sight.
    fn seen_lines(&self, height: f64) -> Vec<Placed> {
        let Some(session) = self.session.as_ref().filter(|_| !self.position.is_end()) else {
            return Vec::new();
        };
        let terminal = session.terminal();
        if terminal.is_alternate() {
            return Vec::new();
        }
        let measures = self.measures();
        measures.place(terminal.screen(), self.position, height)
    }

    fn keep_in_sight(&mut self, top: (u64, f64), shows_marked: bool) {
        let measures = self.measures();
        if let Some(session) = &self.session {
            self.position = measures.from_top(session.terminal().screen(), top, self.height);
        }
        self.placed = self.seen_lines(self.height);
        if let Some(marked) = self.selection.filter(|_| shows_marked) {
            self.show(marked.start.0);
        }
    }
}
