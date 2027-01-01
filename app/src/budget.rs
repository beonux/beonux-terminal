// SPDX-License-Identifier: MIT OR Apache-2.0
//! How much of the processor drawing may take: a fixed share of one core for the whole program,
//! however many windows there are and however slow the computer is.
//!
//! Each picture pays for the work since the last one. The next one waits until the time in between
//! makes up for it, so a fast computer draws every picture and a Raspberry Pi draws as many as it
//! can afford. The threads that read what programs write count too, up to as much as the drawing:
//! a large output should not stop the pictures. A window that nobody uses pays for all the reading,
//! so its pictures make room when there is much to read, and then all such windows draw at the same
//! moments. A picture is never left out for good: the
//! last one always comes.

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
    /// From here on the common moments are counted.
    began: Instant,
    free_at: Instant,
    /// The same for a window that nobody uses. Never further away than its patience.
    free_elsewhere_at: Instant,
    paid: Used,
}

impl Budget {
    /// Nothing is used yet.
    #[must_use]
    pub fn new(now: Instant) -> Self {
        Self {
            began: now,
            free_at: now,
            free_elsewhere_at: now,
            paid: Used::default(),
        }
    }

    /// How long a view waits that made its last picture at `last`.
    #[must_use]
    pub fn wait(&self, now: Instant, last: Option<Instant>, watcher: Watcher) -> Duration {
        let (free_at, latest) = match (watcher, last) {
            (_, None) => return Duration::ZERO,
            (Watcher::Elsewhere, Some(last)) => (
                self.free_at.max(self.free_elsewhere_at),
                self.next_beat(last),
            ),
            (_, Some(last)) => (self.free_at, last + watcher.patience()),
        };
        free_at.min(latest).saturating_duration_since(now)
    }

    /// The next moment at which all windows that nobody uses draw together, so that GTK goes through
    /// its work once for all of them.
    fn next_beat(&self, last: Instant) -> Instant {
        let beat = Watcher::Elsewhere.patience();
        let before = last.saturating_duration_since(self.began).as_nanos() / beat.as_nanos();
        self.began + beat * (before as u32 + 1)
    }

    /// So much of the processor is used by now, by this thread, which draws, and by the others,
    /// which read. What is new since the last payment is paid for.
    pub fn pay(&mut self, now: Instant, used: Used) {
        let drawing = used.own.saturating_sub(self.paid.own);
        let reading = used.others.saturating_sub(self.paid.others);
        let cost = (drawing + reading.min(drawing)).min(DEAREST);
        self.free_at = self.free_at.max(now) + cost * (PARTS - 1);
        // No debt stays from a large output that is over: after this time everybody may draw.
        let latest = now + Watcher::Elsewhere.patience();
        let all = (drawing + reading).min(Watcher::Elsewhere.patience()) * (PARTS - 1);
        self.free_elsewhere_at = (self.free_elsewhere_at.max(now) + all).min(latest);
        self.paid = used;
    }
}
