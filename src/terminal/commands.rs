// SPDX-License-Identifier: MIT OR Apache-2.0
//! Operating system commands: titles, colours, links, the clipboard, and the marks of the shell.

use super::notices::is_shown;
use super::{Event, State};
use crate::base64;
use crate::block::Stage;
use crate::colours::{read, written, Name};
use crate::selection::text_of;
use std::time::Instant;

/// The most characters of a title.
const LONGEST_TITLE: usize = 256;
/// The most bytes of a folder.
const LONGEST_FOLDER: usize = 4096;

/// Whether this is the prompt of a second line, in the kinds of the Kitty terminal.
fn goes_on<'a>(mut parts: impl Iterator<Item = &'a str>) -> bool {
    parts.any(|part| matches!(part, "k=s" | "k=c"))
}

impl State {
    pub(super) fn obey_command(&mut self, bytes: &[u8]) {
        let text = String::from_utf8_lossy(bytes);
        let (number, rest) = text.split_once(';').unwrap_or((&text, ""));
        match number {
            "0" | "2" => self.set_title(rest.to_owned()),
            "4" => self.obey_numbered_colours(rest),
            "7" => self.set_folder(rest),
            "8" => self.set_link(rest),
            "10" | "11" | "12" => {
                let names = [Name::Text, Name::Ground, Name::Cursor];
                self.obey_colour(names[usize::from(bytes[1] - b'0')], number, rest);
            }
            "52" => self.copy(rest),
            "133" => self.obey_mark(rest),
            "1337" => self.set_variable(rest),
            _ => self.reset_colours(number, rest),
        }
    }

    /// `SetUserVar=NAME=VALUE`, with the value in base64. One name means something to us.
    fn set_variable(&mut self, rest: &str) {
        if let Some(value) = rest.strip_prefix("SetUserVar=beonux_editor=") {
            let value = base64::decoded(value.as_bytes());
            self.modes.has_editor = value.is_some_and(|value| !value.is_empty());
        }
    }

    pub(super) fn set_title(&mut self, title: String) {
        let clean = title
            .chars()
            .filter(|&one| is_shown(one))
            .take(LONGEST_TITLE)
            .collect();
        if self.title != clean {
            self.title = clean;
            self.tell(Event::Title);
        }
    }

    /// Pairs of a number and a colour, or a question mark to ask for it.
    fn obey_numbered_colours(&mut self, rest: &str) {
        let mut parts = rest.split(';');
        while let (Some(number), Some(value)) = (parts.next(), parts.next()) {
            if let Ok(place) = number.parse() {
                self.obey_colour(Name::Numbered(place), &format!("4;{number}"), value);
            }
        }
    }

    fn obey_colour(&mut self, name: Name, order: &str, value: &str) {
        if value == "?" {
            let colour = written(self.colours.named(name));
            self.answer(&format!("\x1b]{order};{colour}\x1b\\"));
        } else if let Some(colour) = read(value) {
            self.colours.set(name, colour);
        }
    }

    fn reset_colours(&mut self, number: &str, rest: &str) {
        match number {
            "104" if rest.is_empty() => self.colours.reset_numbered(),
            "104" => {
                let numbers = rest.split(';').filter_map(|number| number.parse().ok());
                numbers.for_each(|number| self.colours.reset(Name::Numbered(number)));
            }
            "110" => self.colours.reset(Name::Text),
            "111" => self.colours.reset(Name::Ground),
            "112" => self.colours.reset(Name::Cursor),
            _ => self.obey_notice(number, rest),
        }
    }

    /// `file://computer/folder`, with `%20` and the like for some characters.
    fn set_folder(&mut self, address: &str) {
        let Some(rest) = address.strip_prefix("file://") else {
            return;
        };
        let Some(start) = rest.find('/') else { return };
        let folder = without_percent(&rest[start..]);
        self.folder = folder
            .filter(|folder| folder.len() <= LONGEST_FOLDER && !folder.contains(char::is_control));
    }

    fn set_link(&mut self, rest: &str) {
        let address = rest.split_once(';').map_or("", |(_, address)| address);
        let number = self.links.number(address);
        self.screen().style_mut().link = number;
    }

    /// Text for the clipboard. A question for its content gets no answer: it may be a password.
    fn copy(&mut self, rest: &str) {
        let content = rest.split_once(';').map_or("", |(_, content)| content);
        if content == "?" || content.is_empty() {
            return;
        }
        let text = base64::decoded(content.as_bytes()).map(String::from_utf8);
        if let Some(Ok(text)) = text {
            self.tell(Event::Copy(text));
        }
    }

    /// `A` before the prompt, `B` before what is typed, `C` before the output, `D` at the end.
    fn obey_mark(&mut self, rest: &str) {
        let mut parts = rest.split(';');
        let mark = parts.next();
        if self.is_inside_program(mark) {
            return;
        }
        match mark {
            Some("A") if goes_on(&mut parts) => {}
            Some("A") => self.begin_block(),
            Some("B") => self.begin_typing(),
            Some("C") => {
                let told = parts.find_map(|part| part.strip_prefix("cmdline_url="));
                self.run_block(told.and_then(without_percent));
            }
            Some("D") => self.end_block(parts.next()),
            _ => {}
        }
    }

    /// Whether this mark comes from inside of a program in the whole window, which has no blocks.
    /// The shell that started the program says that it has ended, or asks for the next one. Then
    /// this goes back to the main screen.
    fn is_inside_program(&mut self, mark: Option<&str>) -> bool {
        if self.alternate.is_none() {
            return false;
        }
        let last = self.blocks.last();
        let is_running = last.is_some_and(|block| matches!(block.stage, Stage::Running(_)));
        if !is_running || !matches!(mark, Some("A" | "D")) {
            return true;
        }
        self.set_alternate(1049, false);
        false
    }

    fn end_block(&mut self, exit: Option<&str>) {
        let exit = exit.and_then(|number| number.parse().ok());
        let running = self.blocks.last();
        let running = running.filter(|block| matches!(block.stage, Stage::Running(_)));
        let ended = running.map(|block| Event::Ended(block.number));
        self.blocks.end(exit, Instant::now());
        self.tell(Event::Block);
        ended.into_iter().for_each(|event| self.tell(event));
    }

    fn begin_typing(&mut self) {
        let cursor = self.main.cursor();
        let place = (self.main.top() + cursor.row as u64, cursor.column);
        // Where the first line begins, also when a second one has its own mark.
        self.typed_from.get_or_insert(place);
    }

    fn begin_block(&mut self) {
        self.modes.take_back();
        // A program that was stopped could not take its progress and its state away.
        self.show_progress(None);
        self.show_status(None);
        let last = self.blocks.last();
        let unused = last.filter(|block| block.stage == Stage::Asking);
        if let Some(number) = unused.map(|block| block.number) {
            // The shell draws the same prompt again, and not always in the same row.
            self.main.unmark(number);
        }
        let block = self.blocks.begin(self.folder.clone());
        let marks = &mut self.main.current_row().marks;
        (marks.block, marks.is_output) = (block, false);
        self.typed_from = None;
        self.tell(Event::Block);
    }

    /// The shell may tell the command. Otherwise it is read from the screen, where a prompt at the
    /// right side would be part of it.
    fn run_block(&mut self, told: Option<String>) {
        let from = self.typed_from.take();
        let command = told.or_else(|| from.map(|from| self.typed_text(from)));
        self.blocks
            .run(command.unwrap_or_default().trim(), Instant::now());
        self.main.current_row().marks.is_output = true;
        self.tell(Event::Block);
    }
}

impl State {
    /// The text from this line and column to the cursor.
    fn typed_text(&self, (first, column): (u64, usize)) -> String {
        let last = self.main.top() + self.main.cursor().row as u64;
        let from = |number| if number == first { column } else { 0 };
        text_of(&self.main, first..=last, |number, _| {
            from(number)..usize::MAX
        })
    }
}

/// Puts back the bytes that `%` and two digits stand for.
fn without_percent(text: &str) -> Option<String> {
    let mut parts = text.split('%');
    let mut bytes = parts.next().unwrap_or_default().as_bytes().to_vec();
    for part in parts {
        let digits = part.get(..2)?;
        let byte = digits.chars().try_fold(0, |byte, digit| {
            digit.to_digit(16).map(|digit| byte * 16 + digit)
        });
        bytes.push(byte? as u8);
        bytes.extend_from_slice(&part.as_bytes()[2..]);
    }
    String::from_utf8(bytes).ok()
}
