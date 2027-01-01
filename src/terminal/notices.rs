// SPDX-License-Identifier: MIT OR Apache-2.0
//! Notices, progress and states: what a program tells a person who looks elsewhere (OSC 9, 777, 99
//! and 7501).

use super::{Event, State};
use crate::base64;

/// The most characters of the title of a notice, and of its text.
const LONGEST: (usize, usize) = (128, 1024);
/// The kinds of numbered orders that share OSC 9 with the notices.
const ORDERS: std::ops::RangeInclusive<u8> = 1..=12;

/// What a program tells a person.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Note {
    /// The first line. It may be empty.
    pub title: String,
    /// The rest. It may be empty, but not both.
    pub text: String,
}

/// How far a program has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    /// It works, and has done so many hundredths.
    Working(u8),
    /// It works, and does not know how much is left.
    Unknown,
    /// It has stopped with a fault, after so many hundredths.
    Failed(u8),
    /// It waits, after so many hundredths.
    Waiting(u8),
}

/// What a program says that it does (OSC 7501, the Program Status Protocol).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// It works.
    Working,
    /// It waits for a person.
    Blocked,
    /// It has done what it was asked for.
    Done,
    /// It has nothing to do.
    Idle,
    /// It has stopped with a fault.
    Failed,
}

/// The part of a notice that has come so far. Kitty sends long ones in pieces.
#[derive(Debug, Default)]
pub(super) struct Pieces {
    name: String,
    note: Note,
}

/// The keys of a notice of Kitty.
struct Keys<'a>(&'a str);

impl<'a> Keys<'a> {
    fn value(&self, wanted: &str) -> Option<&'a str> {
        let mut pairs = self.0.split(':').filter_map(|pair| pair.split_once('='));
        pairs.find_map(|(key, value)| (key == wanted).then_some(value))
    }

    /// The name that holds the pieces together.
    fn name(&self) -> String {
        let name = self.value("i").unwrap_or_default();
        name.chars().take(64).collect()
    }

    /// The text itself, which may come in base64.
    fn content(&self, written: &str) -> String {
        if self.value("e") != Some("1") {
            return written.to_owned();
        }
        let bytes = base64::decoded(written.as_bytes()).unwrap_or_default();
        String::from_utf8(bytes).unwrap_or_default()
    }
}

impl State {
    pub(super) fn obey_notice(&mut self, number: &str, rest: &str) {
        match number {
            "9" => self.obey_nine(rest),
            "99" => self.obey_kitty_notice(rest),
            "777" => self.obey_notify(rest),
            "7501" => self.obey_status(rest),
            _ => {}
        }
    }

    /// `TEXT`, or `4;KIND;HUNDREDTHS` for progress. Other numbered orders are not for us.
    fn obey_nine(&mut self, rest: &str) {
        let order = rest.split_once(';');
        let number = order.and_then(|(number, _)| number.parse().ok());
        match order {
            Some(("4", progress)) => self.set_progress(progress),
            _ if number.is_some_and(|number| ORDERS.contains(&number)) => {}
            _ => self.note("", rest),
        }
    }

    /// `notify;TITLE;TEXT`.
    fn obey_notify(&mut self, rest: &str) {
        if let Some(rest) = rest.strip_prefix("notify;") {
            let (title, text) = rest.split_once(';').unwrap_or((rest, ""));
            self.note(title, text);
        }
    }

    /// `state=STATE:KEY=VALUE`. Of the other keys none is kept: a list shows the state and no more.
    fn obey_status(&mut self, rest: &str) {
        let status = match Keys(rest).value("state") {
            Some("working") => Some(Status::Working),
            Some("blocked") => Some(Status::Blocked),
            Some("done") => Some(Status::Done),
            Some("idle") => Some(Status::Idle),
            Some("error") => Some(Status::Failed),
            Some("clear") => None,
            _ => return,
        };
        self.show_status(status);
    }

    pub(super) fn show_status(&mut self, status: Option<Status>) {
        if self.status != status {
            self.status = status;
            self.tell(Event::Status);
        }
    }

    /// The notices of Kitty: `KEY=VALUE:KEY=VALUE;TEXT`, perhaps in several pieces.
    fn obey_kitty_notice(&mut self, rest: &str) {
        let (keys, written) = rest.split_once(';').unwrap_or((rest, ""));
        let keys = Keys(keys);
        let part = keys.value("p").unwrap_or("title");
        if part == "?" {
            return self.answer_parts(&keys.name());
        }
        self.add_piece(keys.name(), part, &keys.content(written));
        if keys.value("d") != Some("0") {
            let Note { title, text } = std::mem::take(&mut self.pieces).note;
            self.note(&title, &text);
        }
    }

    /// Says which parts of a notice we know. The name goes back to the program, so it has to be
    /// plain.
    fn answer_parts(&mut self, name: &str) {
        let is_plain = |one: char| one.is_ascii_alphanumeric() || "-_+.".contains(one);
        if name.chars().all(is_plain) {
            self.answer(&format!("\x1b]99;i={name}:p=?;p=title,body\x1b\\"));
        }
    }

    /// Adds a piece to the notice of this name. Another name begins a new notice.
    fn add_piece(&mut self, name: String, part: &str, content: &str) {
        if self.pieces.name != name {
            let note = Note::default();
            self.pieces = Pieces { name, note };
        }
        let note = &mut self.pieces.note;
        match part {
            "title" => add(&mut note.title, content, LONGEST.0),
            "body" => add(&mut note.text, content, LONGEST.1),
            _ => {}
        }
    }

    fn note(&mut self, title: &str, text: &str) {
        let mut note = Note::default();
        add(&mut note.title, title, LONGEST.0);
        add(&mut note.text, text, LONGEST.1);
        if note != Note::default() {
            self.tell(Event::Note(note));
        }
    }

    /// `KIND;HUNDREDTHS`, and 0 takes the progress away.
    fn set_progress(&mut self, order: &str) {
        let (kind, hundredths) = order.split_once(';').unwrap_or((order, ""));
        let hundredths: u32 = hundredths.trim_end_matches(';').parse().unwrap_or(0);
        let hundredths = hundredths.min(100) as u8;
        let progress = match kind {
            "0" => None,
            "1" => Some(Progress::Working(hundredths)),
            "2" => Some(Progress::Failed(hundredths)),
            "3" => Some(Progress::Unknown),
            "4" => Some(Progress::Waiting(hundredths)),
            _ => return,
        };
        self.show_progress(progress);
    }

    pub(super) fn show_progress(&mut self, progress: Option<Progress>) {
        if self.progress != progress {
            self.progress = progress;
            self.tell(Event::Progress);
        }
    }
}

/// Whether a character may stand in a title or a notice. Those that control do not, nor those that
/// turn the text after them around: with them a name could read as another one.
#[must_use]
pub fn is_shown(one: char) -> bool {
    !one.is_control() && !matches!(one, '\u{2028}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// Adds a text without the signs that control something, up to so many characters.
fn add(place: &mut String, text: &str, longest: usize) {
    let room = longest.saturating_sub(place.chars().count());
    let clean = text.chars().map(|one| if one == '\n' { ' ' } else { one });
    place.extend(clean.filter(|&one| is_shown(one)).take(room));
}
