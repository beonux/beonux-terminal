// SPDX-License-Identifier: MIT OR Apache-2.0
//! What a program tells the window: heard also while nobody sees the view.

use std::time::Duration;

use beonux_terminal::block::{Block, Stage};
use beonux_terminal::terminal::{Event, Note, Terminal};
use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

use super::blocks::{has_failed, lasted, words, STOPPED};
use super::{behind, names, Notice, View};
use crate::texts::say;

/// How long a view waits for a picture that the desktop may never ask for, before it listens.
const COVERED: Duration = Duration::from_secs(1);
/// A command that ran for so long tells its end to a person who looks elsewhere.
const LONG: Duration = Duration::from_secs(10);

impl View {
    /// The program has written something. A view that is seen draws it with the next picture of
    /// the screen. The desktop asks for no pictures of a window that is covered, and a view behind
    /// another tab has none, so these also listen from time to time.
    pub(super) fn hear(&self) {
        if !self.is_mapped() {
            self.set_behind(true);
            return behind::ask();
        }
        self.draw_when_affordable();
        if self.is_looked_at() || self.imp().is_listening.replace(true) {
            return;
        }
        let weak = self.downgrade();
        glib::timeout_add_local_once(COVERED, move || {
            weak.upgrade().inspect(Self::listen);
        });
    }

    /// Takes the news, unless a picture has done so.
    fn listen(&self) {
        self.imp().is_listening.set(false);
        if !self.is_mapped() || !self.is_up_to_date() {
            self.take_news(true);
        }
    }

    /// Tells the view whether another program in its tab is in use.
    pub fn set_beside(&self, is_beside: bool) {
        self.imp().is_beside.set(is_beside);
    }

    /// Whether another window is in use.
    pub(super) fn is_elsewhere(&self) -> bool {
        let window = self.root().and_downcast::<gtk::Window>();
        window.is_some_and(|window| !window.is_active())
    }

    /// Whether a person has this program before them.
    #[must_use]
    pub fn is_looked_at(&self) -> bool {
        self.is_mapped() && !self.is_elsewhere()
    }

    /// Does what the program asks of the window.
    pub(super) fn take_news(&self, is_hidden: bool) {
        let news = self.with(|state| {
            let session = state.session.as_ref()?;
            let mut terminal = if is_hidden {
                session.look()
            } else {
                session.terminal()
            };
            let events = terminal.take_events().into_iter();
            let news = events.filter_map(|event| notice(&terminal, event));
            Some(news.collect::<Vec<_>>())
        });
        for one in news.flatten().unwrap_or_default() {
            match one {
                News::Copy(text) => self.clipboard().set_text(&text),
                News::Tell(notice) => self.tell(notice),
            }
        }
    }
}

/// What a view does with an event.
enum News {
    Copy(String),
    Tell(Notice),
}

fn notice(terminal: &Terminal, event: Event) -> Option<News> {
    let notice = match event {
        Event::Bell => Notice::Bell,
        Event::Title | Event::Block => Notice::Title,
        Event::Copy(text) => return Some(News::Copy(text)),
        Event::Note(note) => Notice::Note(note),
        Event::Progress => Notice::Progress(terminal.progress()),
        Event::Status => Notice::Status(terminal.status()),
        Event::Ended(number) => Notice::Note(end(terminal.blocks().numbered(number)?)?),
    };
    Some(News::Tell(notice))
}

/// What to say about a long command that has ended. Only the name of its program: the other words
/// may hold a password, and a notice can be seen by all who see the screen.
fn end(block: &Block) -> Option<Note> {
    let Stage::Ended { exit, time } = block.stage else {
        return None;
    };
    let name = names::of_program(&block.command);
    let title = if name.is_empty() {
        say("Terminal")
    } else {
        name
    };
    let text = if has_failed(block) {
        words(exit, time)?
    } else {
        say(&format!("Done after {}", lasted(time)))
    };
    // Who stopped it knows that it has ended.
    let is_news = time >= LONG && exit != Some(STOPPED);
    is_news.then_some(Note { title, text })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(command: &str, exit: i32, seconds: u64) -> Option<Note> {
        end(&Block {
            number: 1,
            command: command.to_owned(),
            folder: None,
            stage: Stage::Ended {
                exit: Some(exit),
                time: Duration::from_secs(seconds),
            },
        })
    }

    #[test]
    fn only_a_long_command_tells_its_end() {
        assert_eq!(told("make", 0, 9), None);
        assert_eq!(told("make", 130, 99), None, "somebody stopped it");
        let note = told("make", 0, 125).unwrap();
        assert_eq!(
            (note.title.as_str(), note.text.as_str()),
            ("make", "Done after 2 min 5 s")
        );
        let note = told("make", 2, 125).unwrap();
        assert_eq!(note.text, "Failed after 2 min 5 s (code 2)");
    }

    #[test]
    fn a_notice_shows_no_words_that_may_be_secret() {
        let note = told("curl --user me:secret example.org", 0, 60).unwrap();
        assert_eq!(note.title, "curl");
        let note = told("TOKEN=\"my secret\" curl example.org", 0, 60).unwrap();
        assert_eq!(note.title, "curl");
        let note = told("TOKEN=$(show secret) curl", 0, 60).unwrap();
        assert_eq!(note.title, say("Terminal"));
    }
}
