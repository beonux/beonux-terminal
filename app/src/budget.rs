// SPDX-License-Identifier: MIT OR Apache-2.0
//! How much of the processor drawing may take: a fixed share of one core for the whole program,
//! however many windows there are and however slow the computer is.
//!
//! Each picture pays for the work since the last one. The next one waits until the time in between
//! makes up for it, so a fast computer draws every picture and a Raspberry Pi draws as many as it
//! can afford. A picture is never left out for good: the last one always comes.

use std::time::{Duration, Instant};

/// One part in this many. Together with reading what programs write it stays below 5 %.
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
            Self::Elsewhere => 610,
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
    paid: Duration,
}

impl Budget {
    /// Nothing is used yet.
    #[must_use]
    pub const fn new(now: Instant) -> Self {
        Self {
            free_at: now,
            paid: Duration::ZERO,
        }
    }

    /// How long a view waits that made its last picture at `last`.
    #[must_use]
    pub fn wait(&self, now: Instant, last: Option<Instant>, watcher: Watcher) -> Duration {
        let latest = last.map_or(now, |last| last + watcher.patience());
        self.free_at.min(latest).saturating_duration_since(now)
    }

    /// The thread has now used this much of the processor since it began. What is new since the
    /// last payment is paid for, whatever it was spent on.
    pub fn pay(&mut self, now: Instant, used: Duration) {
        let cost = used.saturating_sub(self.paid).min(DEAREST);
        self.free_at = self.free_at.max(now) + cost * (PARTS - 1);
        self.paid = used;
    }
}

/// The time that this thread has had on a processor, as the kernel counts it.
#[must_use]
pub fn thread_time() -> Option<Duration> {
    let text = std::fs::read_to_string("/proc/thread-self/schedstat").ok()?;
    text.split(' ')
        .next()?
        .parse()
        .ok()
        .map(Duration::from_nanos)
}
