// SPDX-License-Identifier: MIT OR Apache-2.0
//! How much of the processor drawing may take: a fixed share of one core for the whole program,
//! however many windows there are and however slow the computer is.
//!
//! Each picture pays for the work since the last one. The next one waits until the time in between
//! makes up for it, so a fast computer draws every picture and a Raspberry Pi draws as many as it
//! can afford. The threads that read what programs write count too, up to as much as the drawing:
//! a large output should not stop the pictures. A picture is never left out for good: the last one always comes.

use std::time::{Duration, Instant};

use beonux_terminal_session::clock::Used;

/// One part in this many.
const PARTS: u32 = 34;
/// A picture that took longer was held up by something else, such as the start of the program.
const DEAREST: Duration = Duration::from_millis(20);

/// So long after a key somebody still waits for what it does.
const ACTING: Duration = Duration::from_millis(377);

/// Who waits for a picture, and so how long it may wait at most.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Watcher {
    /// A person who has just typed or scrolled.
    Acting,
    /// A person who reads what comes.
    Reading,
    /// Nobody for sure: another window is in use.
    Elsewhere,
}

impl Watcher {
    /// Who waits, if somebody typed or scrolled in this window so long ago, and if the desktop says
    /// that another window is in use. Whoever acts in a window looks at it, and the desktop may
    /// say so late.
    #[must_use]
    pub fn of(acted: Option<Duration>, is_elsewhere: bool) -> Self {
        if acted.is_some_and(|ago| ago < ACTING) {
            Self::Acting
        } else if is_elsewhere {
            Self::Elsewhere
        } else {
            Self::Reading
        }
    }

    /// The longest time from one picture to the next.
    #[must_use]
    pub const fn patience(self) -> Duration {
        Duration::from_millis(match self {
            Self::Acting => 34,
            Self::Reading => 89,
            Self::Elsewhere => 987,
        })
    }

    /// How long the reader collects small pieces while the window has not drawn the last one. It
    /// is shorter than the time between two pictures, so nobody sees it.
    #[must_use]
    pub const fn collecting(self) -> Duration {
        Duration::from_millis(match self {
            Self::Acting | Self::Reading => 13,
            Self::Elsewhere => 55,
        })
    }
}

/// What the thread that draws has used, and when it may draw again.
#[derive(Clone, Copy, Debug)]
pub struct Budget {
    free_at: Instant,
    paid: Used,
}

impl Budget {
    /// Nothing is used yet.
    #[must_use]
    pub fn new(now: Instant) -> Self {
        Self {
            free_at: now,
            paid: Used::default(),
        }
    }

    /// How long a view waits that made its last picture at `last`.
    #[must_use]
    pub fn wait(&self, now: Instant, last: Option<Instant>, watcher: Watcher) -> Duration {
        let latest = last.map_or(now, |last| last + watcher.patience());
        self.free_at.min(latest).saturating_duration_since(now)
    }

    /// So much of the processor is used by now, by this thread, which draws, and by the others,
    /// which read. What is new since the last payment is paid for.
    pub fn pay(&mut self, now: Instant, used: Used) {
        let drawing = used.own.saturating_sub(self.paid.own);
        let reading = used.others.saturating_sub(self.paid.others);
        let cost = (drawing + reading.min(drawing)).min(DEAREST);
        self.free_at = self.free_at.max(now) + cost * (PARTS - 1);
        self.paid = used;
    }
}
