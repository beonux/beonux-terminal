// SPDX-License-Identifier: MIT OR Apache-2.0
//! What a screen reader gets of a view: the text that can be seen, and the place of the cursor.
//!
//! Nothing here works before a screen reader has asked for the first time.

use std::ops::Range;

use beonux_terminal::line::Line;
use beonux_terminal::screen::Screen;
use beonux_terminal::width::width;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{glib, AccessibleTextContentChange as Change, AccessibleTextGranularity as Unit};

use super::state::{Imp, State};
use super::View;

/// The lines that can be seen, as one text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Page {
    /// The number of the first line.
    first: u64,
    /// Where each line begins in the text.
    starts: Vec<usize>,
    text: Vec<char>,
    cursor: usize,
}

/// Puts a part of the next page in the place of a part of the last one.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Step {
    old: Range<usize>,
    new: Range<usize>,
}

impl Step {
    /// The same change, so many letters further on.
    fn moved(self, by: usize) -> Self {
        let moved = |part: Range<usize>| part.start + by..part.end + by;
        Self {
            old: moved(self.old),
            new: moved(self.new),
        }
    }
}

impl Page {
    fn new(screen: &Screen, numbers: Range<u64>) -> Self {
        let mut page = Self {
            first: numbers.start,
            ..Self::default()
        };
        let cursor = screen.cursor();
        let cursor_line = screen.top() + cursor.row as u64;
        for number in numbers {
            let line = screen.line(number).unwrap_or_default();
            page.starts.push(page.text.len());
            page.text.extend(line.characters().map(|one| one.1));
            if number == cursor_line {
                page.put_cursor(&line, cursor.column + usize::from(cursor.is_past_end));
            }
            if !line.is_wrapped {
                page.text.push('\n');
            }
        }
        page
    }

    /// Puts the cursor into the last line, before this column. The engine leaves out blanks at the
    /// end, but who types one has to hear it.
    fn put_cursor(&mut self, line: &Line, column: usize) {
        let start = self.text.len() - line.text.chars().count();
        let before = line.characters().take_while(|one| one.0 < column).count();
        let used: usize = line.text.chars().map(width).sum();
        let blanks = column.saturating_sub(used);
        self.text.extend(std::iter::repeat_n(' ', blanks));
        self.cursor = start + before + blanks;
    }

    /// Where the line with this number begins, or would begin.
    fn start_of(&self, number: u64) -> usize {
        let line = usize::try_from(number.saturating_sub(self.first)).unwrap_or(usize::MAX);
        self.starts.get(line).copied().unwrap_or(self.text.len())
    }

    /// What has changed: first the lines that came or went above, then the rest. Lines that only
    /// moved up are not new, so that nobody hears them twice.
    fn steps(&self, next: &Self) -> Vec<Step> {
        let first = self.first.max(next.first);
        let (old, new) = (self.start_of(first), next.start_of(first));
        let above = Step {
            old: 0..old,
            new: 0..new,
        };
        // The lines above are changed already when the rest is done.
        let rest = difference(&self.text[old..], &next.text[new..]).moved(new);
        let is_change = |step: &Step| !step.old.is_empty() || !step.new.is_empty();
        [above, rest].into_iter().filter(is_change).collect()
    }

    fn part(&self, part: Range<usize>) -> String {
        let end = part.end.min(self.text.len());
        self.text[part.start.min(end)..end].iter().collect()
    }

    /// The letter, word or line at this place.
    fn around(&self, place: usize, unit: Unit) -> Range<usize> {
        let place = place.min(self.text.len());
        match unit {
            Unit::Character => place..(place + 1).min(self.text.len()),
            Unit::Word => self.between(place, |left, right| {
                left.is_whitespace() && !right.is_whitespace()
            }),
            _ => self.between(place, |left, _| left == '\n'),
        }
    }

    /// The part around this place, between two places where something begins.
    fn between(&self, place: usize, begins: impl Fn(char, char) -> bool) -> Range<usize> {
        let is_start = |&at: &usize| begins(self.text[at - 1], self.text[at]);
        let last = self.text.len();
        let start = (1..last.min(place + 1)).rev().find(is_start).unwrap_or(0);
        let end = (place + 1..last).find(is_start).unwrap_or(last);
        start..end
    }
}

/// The part in the middle that differs.
fn difference(old: &[char], new: &[char]) -> Step {
    let before = shared(old.iter(), new.iter());
    let (left, right) = (&old[before..], &new[before..]);
    let after = shared(left.iter().rev(), right.iter().rev());
    Step {
        old: before..old.len() - after,
        new: before..new.len() - after,
    }
}

/// How many letters are the same from the beginning on.
fn shared<'a>(one: impl Iterator<Item = &'a char>, other: impl Iterator<Item = &'a char>) -> usize {
    one.zip(other)
        .take_while(|(one, other)| one == other)
        .count()
}

impl State {
    fn page(&self) -> Page {
        // The lines are placed from the last one up.
        let first = self.placed.last().map_or(0, |line| line.number);
        let end = self.placed.first().map_or(0, |line| line.number + 1);
        let page =
            |session: &crate::session::Session| Page::new(session.terminal().screen(), first..end);
        self.session.as_ref().map(page).unwrap_or_default()
    }
}

impl View {
    /// Tells a screen reader what the last picture has changed, if one listens.
    pub(super) fn tell_reader(&self) {
        let Some(mut told) = self.imp().page.borrow().clone() else {
            return;
        };
        let Some(next) = self.with(|state| state.page()) else {
            return;
        };
        let has_moved = told.cursor != next.cursor;
        for step in told.steps(&next) {
            self.tell_step(&mut told, &next, step);
        }
        self.imp().page.replace(Some(next));
        if has_moved {
            self.update_caret_position();
        }
    }

    /// GTK wants to hear of what goes while it is still there, and of what comes when it is.
    fn tell_step(&self, told: &mut Page, next: &Page, Step { old, new }: Step) {
        if !old.is_empty() {
            self.update_contents(Change::Remove, old.start as u32, old.end as u32);
            told.text.drain(old);
            self.imp().page.replace(Some(told.clone()));
        }
        if !new.is_empty() {
            let text = next.text[new.clone()].iter().copied();
            told.text.splice(new.start..new.start, text);
            self.imp().page.replace(Some(told.clone()));
            self.update_contents(Change::Insert, new.start as u32, new.end as u32);
        }
    }

    /// The text that a screen reader gets, and the place of the cursor in it.
    #[must_use]
    pub fn read(&self) -> (String, usize) {
        self.imp()
            .read(|page| (page.part(0..usize::MAX), page.cursor))
    }
}

impl Imp {
    /// Looks at the page. Who asks for the first time also hears of every change from then on.
    fn read<T>(&self, look: impl FnOnce(&Page) -> T) -> T {
        let has_page = self.page.borrow().is_some();
        if !has_page {
            let page = self.obj().with(|state| state.page()).unwrap_or_default();
            self.page.replace(Some(page));
        }
        look(self.page.borrow().as_ref().unwrap_or(&Page::default()))
    }
}

impl AccessibleTextImpl for Imp {
    fn contents(&self, start: u32, end: u32) -> Option<glib::Bytes> {
        let text = self.read(|page| page.part(start as usize..end as usize));
        Some(glib::Bytes::from_owned(text.into_bytes()))
    }

    fn contents_at(&self, offset: u32, unit: Unit) -> Option<(u32, u32, glib::Bytes)> {
        let (part, text) = self.read(|page| {
            let part = page.around(offset as usize, unit);
            (part.clone(), page.part(part))
        });
        let bytes = glib::Bytes::from_owned(text.into_bytes());
        Some((part.start as u32, part.end as u32, bytes))
    }

    fn caret_position(&self) -> u32 {
        self.read(|page| page.cursor as u32)
    }

    fn selection(&self) -> Vec<gtk::AccessibleTextRange> {
        Vec::new()
    }

    fn attributes(
        &self,
        _offset: u32,
    ) -> Vec<(gtk::AccessibleTextRange, glib::GString, glib::GString)> {
        Vec::new()
    }

    fn default_attributes(&self) -> Vec<(glib::GString, glib::GString)> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use beonux_terminal::terminal::Terminal;

    fn screen(written: &str) -> Page {
        let mut terminal = Terminal::new(4, 10, 100, crate::theme::palette(false).theme);
        terminal.write(written.as_bytes());
        let screen = terminal.screen();
        Page::new(screen, screen.top()..screen.end())
    }

    /// Goes from one page to the next by its steps, and returns what came.
    fn follow(old: &Page, new: &Page) -> Vec<String> {
        let mut text = old.text.clone();
        let steps = old.steps(new);
        for step in &steps {
            text.splice(step.old.clone(), new.text[step.new.clone()].iter().copied());
        }
        assert_eq!(text, new.text, "the steps do not lead to the next page");
        steps.into_iter().map(|step| new.part(step.new)).collect()
    }

    #[test]
    fn the_cursor_stands_behind_what_was_typed() {
        let page = screen("one\r\n$ wide 漢x");
        assert_eq!(page.part(0..usize::MAX), "one\n$ wide 漢x\n");
        assert_eq!(page.part(page.cursor - 1..page.cursor), "x");
    }

    #[test]
    fn a_blank_that_was_typed_is_told() {
        let (old, new) = (screen("$ ls"), screen("$ ls "));
        assert_eq!(follow(&old, &new), [" "]);
        assert_eq!(new.cursor, 5);
    }

    #[test]
    fn a_wrapped_line_is_one_line() {
        let page = screen("0123456789abc\r\nd");
        let line = page.around(11, Unit::Line);
        assert_eq!(page.part(line), "0123456789abc\n");
    }

    #[test]
    fn only_new_text_is_told() {
        let (old, new) = (screen("$ "), screen("$ ls"));
        assert_eq!(follow(&old, &new), ["ls"]);
        assert!(follow(&new, &new).is_empty());
    }

    #[test]
    fn lines_that_move_up_are_not_told_again() {
        let old = screen("1\r\n2\r\n3\r\n4");
        let new = screen("1\r\n2\r\n3\r\n4\r\n5\r\n6");
        assert_eq!(follow(&old, &new), ["", "5\n6\n"]);
        assert_eq!(follow(&new, &old), ["1\n2\n", ""]);
    }

    #[test]
    fn pages_without_a_shared_line_are_told_whole() {
        let old = screen("1");
        let new = screen("1\r\n2\r\n3\r\n4\r\n5\r\n6\r\n7");
        assert_eq!(follow(&old, &new).concat(), "4\n5\n6\n7\n");
        assert_eq!(follow(&Page::default(), &old), ["1\n"]);
    }

    #[test]
    fn letters_words_and_lines_are_found() {
        let page = screen("ab cd\r\nef");
        let around = |place, unit| page.part(page.around(place, unit));
        assert_eq!(around(1, Unit::Character), "b");
        assert_eq!(around(1, Unit::Word), "ab ");
        assert_eq!(around(4, Unit::Word), "cd\n");
        assert_eq!(around(7, Unit::Line), "ef\n");
        assert_eq!(around(99, Unit::Character), "");
        assert_eq!(Page::default().around(3, Unit::Line), 0..0);
    }
}
