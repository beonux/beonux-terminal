// SPDX-License-Identifier: MIT OR Apache-2.0
//! What stood in a terminal, as text that shows it again.

use super::Terminal;
use crate::block::Stage;
use crate::line::COVERED;

impl Terminal {
    /// The last lines before the prompt, at most so many, with their colours. Links and blocks are
    /// not in it. Writing it to another terminal shows them there.
    #[must_use]
    pub fn kept(&self, most: usize) -> String {
        let main = &self.state.main;
        let asking = self.blocks().last();
        let asking = asking.filter(|block| block.stage == Stage::Asking);
        let end = asking.and_then(|block| self.start(block.number));
        let end = end.unwrap_or_else(|| main.end());
        let numbers = main.numbers();
        let start = numbers.start.max(end.saturating_sub(most as u64));
        let mut text = String::new();
        for line in (start..end).filter_map(|number| main.line(number)) {
            let mut place = 0;
            for run in &line.runs {
                let next = place + run.bytes as usize;
                text.push_str(&run.style.order());
                text.push_str(&line.text[place..next].replace(COVERED, " "));
                place = next;
            }
            text.push_str(if line.is_wrapped { "" } else { "\x1b[m\r\n" });
        }
        text
    }

    /// Shows such a text, before a program starts. Whatever else is in it, nothing answers and
    /// nothing rings.
    pub fn show_kept(&mut self, text: &str) {
        self.write(text.as_bytes());
        self.take_answers();
        self.take_events();
    }
}
