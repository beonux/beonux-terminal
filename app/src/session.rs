// SPDX-License-Identifier: GPL-3.0-or-later
//! A program at work. One thread reads what it writes, another writes what is typed, so that the
//! window never waits for a program that is slow.

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::Thread;
use std::time::{Duration, Instant};

use beonux_terminal::colours::Theme;
use beonux_terminal::selection::Place;
use beonux_terminal::terminal::{Terminal, MOST_ANSWERS};
use beonux_terminal_session::files::{check_room, FOR_PROGRAM};
use beonux_terminal_session::{Line, Size};

use crate::budget::Watcher;
use crate::start::Start;

/// Enough for the few calls of a thread, and little of the memory.
const STACK: usize = 128 * 1024;

/// A program that lets the reader wait for so long is not in a hurry.
const PAUSE: Duration = Duration::from_millis(1);

/// How long the reader collects small pieces for a tab that nobody sees. Programs that show that
/// they work draw about twelve times a second, so this makes one piece of three. A program that
/// writes more than the kernel holds meanwhile would have to wait, so for it the usual time counts.
const BEHIND: Duration = Duration::from_millis(233);

/// The kernel gives a little more than this at once while a program writes without end.
const FULL: usize = 4000;

/// A program that writes so little at once, and does not pause, would wake the reader thousands of
/// times a second.
const SMALL: usize = 256;

/// After so many small pieces without a pause the reader rests: a large one is often split.
const MANY: u32 = 4;

/// So long a key waits for its answer. A shell needs less than one millisecond.
const ANSWERING: Duration = Duration::from_millis(3);

/// Bytes for the program, and how many of them count as answers.
type Sent = (Vec<u8>, usize);

/// What the window and the reader share.
struct Shared {
    terminal: Mutex<Terminal>,
    /// How many pieces the program has written. It grows while the terminal is held.
    pieces: AtomicU64,
    /// Rings after each piece.
    has_written: Condvar,
    /// The window wants the terminal now, so the reader lets it go first.
    is_wanted: AtomicBool,
    /// The window has been told of a change and has not looked yet.
    is_told: AtomicBool,
    /// The window shows something else in its place.
    is_behind: AtomicBool,
    /// Nobody looks any more, so what a program still writes is lost.
    is_closed: AtomicBool,
    /// How many milliseconds the reader collects small pieces.
    collecting: AtomicU64,
    /// How many bytes of answers the program has not read yet.
    unread: AtomicUsize,
}

impl Shared {
    /// Sends an answer. A program that asks without end and never reads loses the rest of them,
    /// or they would fill the memory of the computer.
    fn send_answer(&self, answer: Vec<u8>, to: &Sender<Sent>) {
        let length = answer.len();
        if self.unread.load(Ordering::Relaxed) + length <= MOST_ANSWERS {
            self.unread.fetch_add(length, Ordering::Relaxed);
            let _ = to.send((answer, length));
        }
    }
}

/// A program and its terminal.
pub struct Session {
    shared: Arc<Shared>,
    line: Line,
    typed: Sender<Sent>,
    /// The thread that reads, to wake it up while it collects.
    reader: Thread,
    child: Child,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, form: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        form.debug_struct("Session")
            .field("child", &self.child)
            .finish_non_exhaustive()
    }
}

fn thread(name: &str, work: impl FnOnce() + Send + 'static) -> std::io::Result<Thread> {
    let started = std::thread::Builder::new()
        .name(name.to_owned())
        .stack_size(STACK)
        .spawn(work)?;
    Ok(started.thread().clone())
}

fn millis(watcher: Watcher) -> u64 {
    watcher.collecting().as_millis() as u64
}

/// Starts a program if there is room for its files: GTK ends the whole process when none is left.
fn start_line(starter: &Path, command: &Command, size: Size) -> std::io::Result<(Line, Child)> {
    check_room(FOR_PROGRAM)?;
    Line::start(starter, command, size)
}

/// Tells the size of a cell, which decides how large pictures are.
fn set_cell(terminal: &mut Terminal, size: Size) {
    let side = |pixels: u16, count: u16| u32::from(pixels / count.max(1));
    terminal.set_cell(side(size.width, size.columns), side(size.height, size.rows));
}

impl Session {
    /// Starts a program. `starter` is the path of `beonux-terminal-start`. `tell` is called in another thread after a change, once until the next
    /// [`Self::look`].
    pub fn start(
        starter: &Path,
        start: &Start,
        size: Size,
        (kept_lines, theme): (usize, Theme),
        tell: impl Fn(bool) + Send + 'static,
    ) -> std::io::Result<Self> {
        let (line, child) = start_line(starter, &start.command, size)?;
        let mut terminal = Terminal::new(size.rows.into(), size.columns.into(), kept_lines, theme);
        set_cell(&mut terminal, size);
        terminal.show_kept(&start.text);
        let shared = Arc::new(Shared {
            terminal: Mutex::new(terminal),
            pieces: AtomicU64::new(0),
            has_written: Condvar::new(),
            is_wanted: AtomicBool::new(false),
            is_told: AtomicBool::new(false),
            is_behind: AtomicBool::new(false),
            is_closed: AtomicBool::new(false),
            collecting: AtomicU64::new(millis(Watcher::Reading)),
            unread: AtomicUsize::new(0),
        });
        let (typed, to_write) = channel::<Sent>();
        let (mut writer, own) = (line.try_clone()?, Arc::clone(&shared));
        thread("write", move || {
            while let Ok((bytes, answers)) = to_write.recv() {
                if writer.write_all(&bytes).is_err() {
                    break;
                }
                own.unread.fetch_sub(answers, Ordering::Relaxed);
            }
        })?;
        let (ours, answers, own) = (line.try_clone()?, typed.clone(), Arc::clone(&shared));
        let reader = thread("read", move || read(ours, &own, &answers, tell))?;
        Ok(Self {
            shared,
            line,
            typed,
            reader,
            child,
        })
    }

    /// The terminal. The reader waits meanwhile, so let it go soon.
    pub fn terminal(&self) -> MutexGuard<'_, Terminal> {
        self.shared.is_wanted.store(true, Ordering::Release);
        let terminal = self
            .shared
            .terminal
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        self.shared.is_wanted.store(false, Ordering::Release);
        terminal
    }

    /// The terminal, to show it. The next change is told again.
    pub fn look(&self) -> MutexGuard<'_, Terminal> {
        self.shared.is_told.store(false, Ordering::Release);
        self.terminal()
    }

    /// Whether something was written since the last look.
    pub fn is_told(&self) -> bool {
        self.shared.is_told.load(Ordering::Acquire)
    }

    /// Says whether the window shows something else in its place. `tell` hears it. Who comes to
    /// the front sees at once what was written.
    pub fn set_behind(&self, is_behind: bool) {
        self.shared.is_behind.store(is_behind, Ordering::Release);
        if !is_behind {
            self.reader.unpark();
        }
    }

    /// Lets the reader collect as long as this person can wait.
    pub fn collect_for(&self, watcher: Watcher) {
        let collecting = millis(watcher);
        self.shared.collecting.store(collecting, Ordering::Relaxed);
    }

    /// Writes to the program, without waiting for it.
    pub fn write(&self, bytes: Vec<u8>) {
        // It fails when the program has ended, and then nobody reads.
        let _ = self.typed.send((bytes, 0));
        self.reader.unpark();
    }

    /// Writes what was typed, and gives the program a moment to answer. Whether it did.
    ///
    /// GTK makes its next picture right after a key. An answer that is there by then is in it, and
    /// a later one waits for the next picture of the screen.
    pub fn ask(&self, bytes: Vec<u8>) -> bool {
        let terminal = self.terminal();
        let before = self.shared.pieces.load(Ordering::Relaxed);
        self.write(bytes);
        let is_silent = |_: &mut Terminal| self.shared.pieces.load(Ordering::Relaxed) == before;
        let waited = self
            .shared
            .has_written
            .wait_timeout_while(terminal, ANSWERING, is_silent)
            .unwrap_or_else(PoisonError::into_inner);
        !waited.1.timed_out()
    }

    /// Tells the program and the terminal a new size. These places stay at their characters.
    pub fn resize(&self, size: Size, places: &mut [Place]) {
        let mut terminal = self.terminal();
        set_cell(&mut terminal, size);
        terminal.resize_following(size.rows.into(), size.columns.into(), places);
        drop(terminal);
        // It fails when the program has ended.
        let _ = self.line.resize(size);
    }

    /// The number of the process, to wait for its end.
    pub fn process_number(&self) -> u32 {
        self.child.id()
    }
}

impl Drop for Session {
    /// Closes the terminal of the program, as when a window is closed.
    fn drop(&mut self) {
        self.shared.is_closed.store(true, Ordering::Release);
        self.line.hang_up(&self.child);
    }
}

/// How fast a program writes, and how long the reader rests after each piece.
#[derive(Default)]
struct Pace {
    /// How many small pieces came without a larger one between them.
    small: u32,
    /// Whether a full piece came since the last rest.
    is_hurried: bool,
}

impl Pace {
    /// The rest after a piece of this length that came after this time. `usual` is how long
    /// the one who looks can wait, and `calm` the same where the program writes little.
    fn rest(
        &mut self,
        length: usize,
        waited: Duration,
        usual: Duration,
        calm: Duration,
    ) -> Duration {
        self.is_hurried |= length >= FULL;
        self.small = if length < SMALL {
            self.small.saturating_add(1)
        } else {
            0
        };
        // A full piece has more behind it, even if the program was held up before it.
        if waited > PAUSE && length < FULL {
            if std::mem::take(&mut self.is_hurried) {
                usual
            } else {
                calm
            }
        } else if self.small >= MANY {
            // The kernel holds what comes meanwhile.
            PAUSE
        } else {
            Duration::ZERO
        }
    }
}

/// Gives a piece to the terminal, once the window does not want it. What the program is answered.
fn take(shared: &Shared, piece: &[u8]) -> Vec<u8> {
    while shared.is_wanted.load(Ordering::Acquire) {
        std::thread::yield_now();
    }
    let mut terminal = shared
        .terminal
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    terminal.write(piece);
    let answer = terminal.take_answers();
    shared.pieces.fetch_add(1, Ordering::Relaxed);
    drop(terminal);
    shared.has_written.notify_one();
    answer
}

fn read(mut line: Line, shared: &Shared, answers: &Sender<Sent>, tell: impl Fn(bool)) {
    let mut bytes = vec![0; 1 << 16];
    let mut asked = Instant::now();
    let mut pace = Pace::default();
    while let Ok(length @ 1..) = line.read(&mut bytes) {
        let is_behind = shared.is_behind.load(Ordering::Acquire);
        let waited = asked.elapsed();
        if shared.is_closed.load(Ordering::Acquire) {
            break;
        }
        let answer = take(shared, &bytes[..length]);
        let usual = Duration::from_millis(shared.collecting.load(Ordering::Relaxed));
        let calm = if is_behind { BEHIND } else { usual };
        let rest = pace.rest(length, waited, usual, calm);
        // A program that asks something waits for more answers, so it is not held up.
        let is_asking = !answer.is_empty();
        if is_asking {
            shared.send_answer(answer, answers);
        }
        let is_news = !shared.is_told.swap(true, Ordering::AcqRel);
        if is_news {
            tell(is_behind);
        }
        // The first piece for an open window is drawn soon, and the next one may belong to it.
        let can_rest = is_behind || !is_news;
        if can_rest && !rest.is_zero() && !is_asking {
            // A key ends it early, so that its answer does not wait.
            std::thread::park_timeout(rest);
        }
        asked = Instant::now();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WAIT: Duration = Duration::from_millis(13);

    #[test]
    fn a_program_that_pauses_is_collected() {
        let mut pace = Pace::default();
        let mut rest = |length| pace.rest(length, 2 * PAUSE, WAIT, BEHIND);
        assert_eq!(rest(90), BEHIND);
        assert_eq!(rest(FULL), Duration::ZERO);
        assert_eq!(rest(90), WAIT, "it had to wait for the reader");
        assert_eq!(rest(90), BEHIND);
    }

    #[test]
    fn only_many_small_pieces_hold_up_a_program_without_a_pause() {
        let mut pace = Pace::default();
        let mut rest = |length| pace.rest(length, Duration::ZERO, WAIT, WAIT);
        for _ in 1..MANY {
            assert_eq!(rest(90), Duration::ZERO);
        }
        assert_eq!(rest(90), PAUSE);
        assert_eq!(rest(1000), Duration::ZERO, "a larger one ends it");
        assert_eq!(rest(90), Duration::ZERO);
    }
}
