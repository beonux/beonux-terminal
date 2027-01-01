// SPDX-License-Identifier: MIT OR Apache-2.0
//! The lines that have left the screen at its top.
//!
//! New lines go into an open page. When it is full, it is packed to about a fifth, and its bytes
//! follow those of the others in one ring. The oldest leave the ring at its front, so a program
//! that writes without end needs no new memory once the history is full, and leaves no holes.

mod page;

use crate::line::{Line, Marks, Row, Run};
use crate::looks::Looks;
use crate::packing::{pack, unpack, Places};
use page::{marks_at, Page};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::ops::Range;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Lines in a page.
const PAGE: usize = 256;

/// A narrow window needs more lines for the same text. Nothing is lost up to this many times as many.
const NARROW: usize = 4;

/// The ring may be empty by this many bytes more than by half before it gives room back.
const SPARE: usize = 65_536;

/// Room that is needed for a moment only, so all histories of a program share it.
struct Bench {
    places: Places,
    bytes: Vec<u8>,
    packed: Vec<u8>,
}

static BENCH: Mutex<Bench> = Mutex::new(Bench {
    places: Places::new(),
    bytes: Vec::new(),
    packed: Vec::new(),
});

impl Bench {
    /// The bench, empty. One very wide page leaves no room behind.
    fn take() -> MutexGuard<'static, Self> {
        let mut bench = BENCH.lock().unwrap_or_else(PoisonError::into_inner);
        let own = &mut *bench;
        for list in [&mut own.bytes, &mut own.packed] {
            list.clear();
            list.shrink_to(2 * SPARE);
        }
        bench
    }
}

/// A page whose bytes are in the ring.
#[derive(Debug)]
struct Full {
    /// Where its bytes end, counted from the first that were ever in the ring.
    end: u64,
    /// Searched often, so they are not packed.
    marks: Box<[(u16, Marks)]>,
}

/// The last lines. Each has a number that never changes while the width stays.
#[derive(Debug, Default)]
pub struct History {
    full: VecDeque<Full>,
    /// The bytes of all full pages, from the oldest on.
    ring: VecDeque<u8>,
    /// How many bytes have left the ring.
    gone: u64,
    /// The page with room for the next line.
    open: Page,
    /// The number of the first line.
    start: u64,
    most: usize,
    /// Empty between two rows, and kept for its room.
    runs: Vec<Run>,
    /// The full page that was looked at last, by the number of its first line.
    seen: RefCell<Option<(u64, Page)>>,
}

impl History {
    /// An empty history that keeps at least this many lines, and less than two pages more.
    #[must_use]
    pub fn new(most: usize) -> Self {
        Self {
            most,
            ..Self::default()
        }
    }

    /// Adds a row at the end. The oldest pages go when enough lines are left without them.
    pub(crate) fn push(&mut self, row: &Row, looks: &Looks) {
        self.make_room(self.most);
        row.write(looks, self.open.text_mut(), &mut self.runs);
        self.runs.drain(..).for_each(|run| self.open.pack(&run));
        self.open.end_line(row.is_wrapped, row.marks, row.stamp);
    }

    /// Adds a line that was there before the window got another width.
    pub(crate) fn push_line(&mut self, line: &Line) {
        // The history may hold nearly two pages more than it has to.
        self.add(line, NARROW * (self.most + 2 * PAGE));
    }

    fn add(&mut self, line: &Line, most: usize) {
        self.make_room(most);
        self.open.text_mut().extend_from_slice(line.text.as_bytes());
        line.runs.iter().for_each(|run| self.open.pack(run));
        self.open.end_line(line.is_wrapped, line.marks, line.stamp);
    }

    /// Sees to it that the open page has room for a line, in a history of this many.
    fn make_room(&mut self, most: usize) {
        if self.open.len() < PAGE {
            return;
        }
        // Two at a time lead back from the many lines of a narrow window.
        let more = (self.full.len() + 1).saturating_sub(most.div_ceil(PAGE));
        self.close_page();
        self.drop_oldest(more.min(2));
    }

    /// Packs the open page, and begins a new one.
    fn close_page(&mut self) {
        let mut bench = Bench::take();
        let bench = &mut *bench;
        self.open.write(&mut bench.bytes);
        pack(&bench.bytes, &mut bench.places, &mut bench.packed);
        self.put(&bench.packed);
        self.full.push_back(Full {
            end: self.gone + self.ring.len() as u64,
            marks: self.open.marks.as_slice().into(),
        });
        self.open.clear();
        self.seen.take();
    }

    /// Adds bytes to the ring, which grows by little more than it needs.
    fn put(&mut self, packed: &[u8]) {
        let wanted = self.ring.len() + packed.len();
        if wanted > self.ring.capacity() {
            self.ring.reserve_exact(packed.len() + wanted / 16);
        }
        self.ring.extend(packed);
    }

    fn drop_oldest(&mut self, count: usize) {
        if let Some(last) = self.full.drain(..count).next_back() {
            self.ring.drain(..(last.end - self.gone) as usize);
            self.gone = last.end;
        }
        self.start += (count * PAGE) as u64;
        if self.ring.capacity() > 2 * self.ring.len() + SPARE {
            self.ring.shrink_to(self.ring.len() + SPARE);
        }
    }

    /// The numbers of all lines.
    #[must_use]
    pub fn numbers(&self) -> Range<u64> {
        let lines = self.full.len() * PAGE + self.open.len();
        self.start..self.start + lines as u64
    }

    /// The line with this number, if it is still there.
    #[must_use]
    pub fn line(&self, number: u64) -> Option<Line> {
        self.look(number, Page::line)
    }

    /// The stamp of the line with this number.
    #[must_use]
    pub fn stamp(&self, number: u64) -> Option<u64> {
        self.look(number, Page::stamp)
    }

    /// What begins at the line with this number.
    #[must_use]
    pub fn marks(&self, number: u64) -> Option<Marks> {
        let (page, place) = self.place(number)?;
        let full = self.full.get(page).map(|full| &*full.marks);
        Some(marks_at(full.unwrap_or(&self.open.marks), place))
    }

    fn place(&self, number: u64) -> Option<(usize, usize)> {
        self.numbers().contains(&number).then(|| {
            let place = (number - self.start) as usize;
            (place / PAGE, place % PAGE)
        })
    }

    /// Looks at the line with this number in its page.
    fn look<T>(&self, number: u64, look: impl Fn(&Page, usize) -> Option<T>) -> Option<T> {
        let (page, place) = self.place(number)?;
        if page == self.full.len() {
            return look(&self.open, place);
        }
        let mut seen = self.seen.borrow_mut();
        look(self.see(page, &mut seen)?, place)
    }

    /// This full page, which is unpacked unless it was the last that was looked at.
    fn see<'s>(&self, page: usize, seen: &'s mut Option<(u64, Page)>) -> Option<&'s Page> {
        let first = self.start + (page * PAGE) as u64;
        if seen.as_ref().is_none_or(|(number, _)| *number != first) {
            let room = seen.take().map(|(_, page)| page).unwrap_or_default();
            *seen = Some((first, self.unpacked(page, room)?));
        }
        seen.as_ref().map(|(_, page)| page)
    }

    /// The lists of a full page, in the room of another one.
    fn unpacked(&self, page: usize, mut room: Page) -> Option<Page> {
        let mut bench = Bench::take();
        let bench = &mut *bench;
        let begin = page
            .checked_sub(1)
            .map_or(self.gone, |page| self.full[page].end);
        let full = &self.full[page];
        let place = (begin - self.gone) as usize..(full.end - self.gone) as usize;
        bench.packed.extend(self.ring.range(place));
        unpack(&bench.packed, &mut bench.bytes)?;
        room.read(&bench.bytes)?;
        room.marks.extend_from_slice(&full.marks);
        Some(room)
    }

    /// Takes all lines out. The next one gets the number of the first of them.
    pub fn take(&mut self) -> Self {
        let next = Self {
            start: self.start,
            ..Self::new(self.most)
        };
        std::mem::replace(self, next)
    }

    /// Forgets all lines. Their numbers are not used again.
    pub fn clear(&mut self) {
        *self = Self {
            start: self.numbers().end,
            ..Self::new(self.most)
        };
    }
}

#[cfg(test)]
mod against_a_plain_list;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::{Colour, Style};

    /// Adds a page of lines that are a little longer or shorter each time.
    fn add_page(history: &mut History, round: usize) {
        for place in 0..PAGE {
            let long = 60 + (round * 7 + place * 13) % 40;
            let runs = [Run {
                style: Style::default(),
                columns: long as u32,
                bytes: long as u32,
            }];
            history.add(
                &Line {
                    text: "x".repeat(long).into(),
                    runs: runs.into(),
                    ..Line::default()
                },
                history.most,
            );
        }
    }

    #[test]
    fn a_full_history_stays_in_the_same_memory() {
        let mut history = History::new(40 * PAGE);
        (0..100).for_each(|round| add_page(&mut history, round));
        let room = history.ring.capacity();
        for round in 100..400 {
            add_page(&mut history, round);
            assert_eq!(history.ring.capacity(), room, "after page {round}");
        }
        assert!(room < 40 * PAGE * 16, "{room} bytes are too many");
    }

    #[test]
    fn a_history_that_keeps_nothing_starts_each_page_empty() {
        let mut history = History::new(0);
        (0..3).for_each(|round| add_page(&mut history, round));
        assert_eq!(history.numbers(), 512..768);
        let last = Line {
            text: "last".into(),
            ..Line::default()
        };
        history.add(&last, 0);
        assert_eq!(history.numbers(), 768..769);
        assert_eq!(&*history.line(768).unwrap_or_default().text, "last");
    }

    #[test]
    fn the_room_of_one_wide_page_is_given_back() {
        let mut history = History::new(4 * PAGE);
        // Numbers that look like chance, so that nothing can be packed.
        let mut state = 88_172_645_463_325_252_u64;
        let mut letter = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            char::from(33 + (state >> 9) as u8 % 90)
        };
        let mut wide = || Line {
            text: (0..1000).map(|_| letter()).collect::<String>().into(),
            ..Line::default()
        };
        (0..3 * PAGE).for_each(|_| history.add(&wide(), 4 * PAGE));
        assert!(history.ring.capacity() > 2 * SPARE);
        (0..8).for_each(|round| add_page(&mut history, round));
        assert!(history.ring.capacity() < 2 * SPARE);
        assert!(history.open.text_mut().capacity() < 100_000);
    }

    #[test]
    fn a_page_that_cannot_be_read_shows_nothing() {
        let mut history = History::new(4 * PAGE);
        (0..2).for_each(|round| add_page(&mut history, round));
        assert!(history.line(0).is_some());
        history.seen.take();
        history.ring.iter_mut().for_each(|byte| *byte = 255);
        assert!(history.line(0).is_none() && history.stamp(0).is_none());
        assert!(history.line(300).is_some(), "the open page is not packed");
        // One byte that was packed well, and is no page.
        history.ring = VecDeque::from([0x10, 255]);
        history.full[0].end = 2;
        assert!(history.line(0).is_none());
    }

    #[test]
    fn a_line_without_its_looks_is_told_apart() {
        let mut page = Page::default();
        // One line with a run, but no run follows.
        assert_eq!(page.read(&[1, 0, 0, 0, 2, 0]), Some(()));
        assert!(page.line(0).is_none());
        // One with a run of a style that is not there.
        assert_eq!(page.read(&[1, 1, 0, 0, 2, 0, 0, 1, 0]), Some(()));
        assert!(page.line(0).is_some_and(|line| line.runs.is_empty()));
    }

    #[test]
    fn bytes_that_end_too_early_are_no_page() {
        let mut page = Page::default();
        let style = Style {
            text: Colour::exact(1, 200, 3),
            ..Style::default()
        };
        for stamp in [900, 3, u64::MAX] {
            page.text_mut().extend_from_slice("漢字 text".as_bytes());
            page.pack(&Run {
                style,
                columns: 9,
                bytes: 11,
            });
            page.end_line(stamp == 3, Marks::default(), stamp);
        }
        let (mut bytes, mut again) = (Vec::new(), Page::default());
        page.write(&mut bytes);
        assert_eq!(again.read(&bytes), Some(()));
        let lines = |page: &Page| (0..4).map(|place| page.line(place)).collect::<Vec<_>>();
        assert_eq!(lines(&again), lines(&page));
        let text = 3 * "漢字 text".len();
        for end in 0..bytes.len() - text {
            assert_eq!(again.read(&bytes[..end]), None, "{end} bytes");
        }
        // Too little text gives no line, and neither does what is no text.
        assert_eq!(again.read(&bytes[..bytes.len() - text]), Some(()));
        assert!(again.line(0).is_none());
        page.text_mut().fill(255);
        assert!(page.line(0).is_none());
    }
}
