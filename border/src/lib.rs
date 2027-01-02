// SPDX-License-Identifier: MIT OR Apache-2.0
//! The engine of the Beonux terminal for programs in C and Swift, as `include/beonux_terminal.h`
//! declares it.
//!
//! Three rules hold for every function:
//!
//! - A pointer to nothing is allowed everywhere and means "no terminal", "no bytes" or "no room".
//! - What has no fixed length is copied to a place of the caller. The function says how long all of
//!   it is, and copies nothing if the room is too small, so that the caller can ask again.
//! - A terminal is used by one thread at a time.
#![deny(unsafe_op_in_unsafe_fn)]
#![warn(missing_docs)]

mod memory;
mod shown;

use beonux_terminal::keys;
use beonux_terminal::terminal::{Event, Terminal};
use memory::{give, items};
pub use shown::{Block, Cursor, Lines, Run, Theme};

/// A session: the engine, and what waits for the caller.
#[derive(Debug)]
pub struct Session {
    terminal: Terminal,
    /// For the program. They wait here until the caller has room for all of them.
    answers: Vec<u8>,
}

/// The line that was asked for does not exist.
pub const NO_LINE: usize = usize::MAX;
/// The program asks for attention.
pub const BELL: u32 = 1;
/// The title has changed.
pub const TITLE: u32 = 1 << 1;
/// A command began, ran or ended.
pub const BLOCK: u32 = 1 << 2;

/// Keys without a character come after the last character of Unicode, in this order.
const FIRST_KEY: u32 = 0x11_0000;
const KEYS: [keys::Key; 14] = [
    keys::Key::Enter,
    keys::Key::Tab,
    keys::Key::Backspace,
    keys::Key::Escape,
    keys::Key::Up,
    keys::Key::Down,
    keys::Key::Right,
    keys::Key::Left,
    keys::Key::Home,
    keys::Key::End,
    keys::Key::Insert,
    keys::Key::Delete,
    keys::Key::PageUp,
    keys::Key::PageDown,
];

/// A new session, or nothing without a theme.
///
/// # Safety
///
/// `theme` is null or points to a theme.
#[no_mangle]
pub unsafe extern "C" fn beonux_terminal_new(
    rows: u16,
    columns: u16,
    kept_lines: u32,
    theme: *const Theme,
) -> *mut Session {
    // SAFETY: the caller promises that it is null or a theme.
    let Some(theme) = (unsafe { theme.as_ref() }) else {
        return std::ptr::null_mut();
    };
    let terminal = Terminal::new(
        rows.into(),
        columns.into(),
        kept_lines as usize,
        theme.into(),
    );
    Box::into_raw(Box::new(Session {
        terminal,
        answers: Vec::new(),
    }))
}

/// Ends a session.
///
/// # Safety
///
/// `session` is null or comes from [`beonux_terminal_new`], and nobody uses it afterwards.
#[no_mangle]
pub unsafe extern "C" fn beonux_terminal_free(session: *mut Session) {
    if !session.is_null() {
        // SAFETY: it was made by `Box::into_raw`, and the caller gives it back only once.
        drop(unsafe { Box::from_raw(session) });
    }
}

/// Obeys what a program has written.
///
/// # Safety
///
/// `session` is null or in use by this thread alone. `bytes` is null or has `length` bytes.
#[no_mangle]
pub unsafe extern "C" fn beonux_terminal_write(
    session: *mut Session,
    bytes: *const u8,
    length: usize,
) {
    // SAFETY: the caller promises both.
    if let (Some(session), bytes) = unsafe { (session.as_mut(), items(bytes, length)) } {
        session.terminal.write(bytes);
        session.answers.extend(session.terminal.take_answers());
    }
}

/// Takes a new size.
///
/// # Safety
///
/// `session` is null or in use by this thread alone.
#[no_mangle]
pub unsafe extern "C" fn beonux_terminal_resize(session: *mut Session, rows: u16, columns: u16) {
    // SAFETY: the caller promises it.
    if let Some(session) = unsafe { session.as_mut() } {
        session.terminal.resize(rows.into(), columns.into());
    }
}

/// Takes other colours. A program that has asked for it hears of a change between light and dark.
///
/// # Safety
///
/// `session` is null or in use by this thread alone. `theme` is null or points to a theme.
#[no_mangle]
pub unsafe extern "C" fn beonux_terminal_set_theme(session: *mut Session, theme: *const Theme) {
    // SAFETY: the caller promises both.
    if let (Some(session), Some(theme)) = unsafe { (session.as_mut(), theme.as_ref()) } {
        session.terminal.set_theme(theme.into());
        session.answers.extend(session.terminal.take_answers());
    }
}

/// Hands over what the program must receive as an answer, once. Says how many bytes there are.
///
/// # Safety
///
/// `session` is null or in use by this thread alone. `to` is null or has room for `room` bytes.
#[no_mangle]
pub unsafe extern "C" fn beonux_terminal_take_answers(
    session: *mut Session,
    to: *mut u8,
    room: usize,
) -> usize {
    // SAFETY: the caller promises it.
    let Some(session) = (unsafe { session.as_mut() }) else {
        return 0;
    };
    // SAFETY: the caller promises that so much room is there.
    let (length, is_given) = unsafe { give(&session.answers, to, room) };
    if is_given {
        session.answers.clear();
    }
    length
}

/// What has happened since the last call, as a sum of [`BELL`], [`TITLE`] and [`BLOCK`].
///
/// # Safety
///
/// `session` is null or in use by this thread alone.
#[no_mangle]
pub unsafe extern "C" fn beonux_terminal_take_events(session: *mut Session) -> u32 {
    // SAFETY: the caller promises it.
    let events = unsafe { session.as_mut() }.map(|session| session.terminal.take_events());
    let bits = events.iter().flatten().map(|event| match event {
        Event::Bell => BELL,
        Event::Title => TITLE,
        Event::Block => BLOCK,
        // The clipboard, the notices and the signs of a Mac are for later.
        Event::Copy(_) | Event::Note(_) | Event::Progress | Event::Status | Event::Ended(_) => 0,
    });
    bits.fold(0, |sum, bit| sum | bit)
}

/// The title, as UTF-8. Says how many bytes it has.
///
/// # Safety
///
/// `session` is null or in use by this thread alone. `to` is null or has room for `room` bytes.
#[no_mangle]
pub unsafe extern "C" fn beonux_terminal_title(
    session: *const Session,
    to: *mut u8,
    room: usize,
) -> usize {
    // SAFETY: the caller promises it.
    let title = unsafe { session.as_ref() }.map_or("", |session| session.terminal.title());
    // SAFETY: the caller promises that so much room is there.
    unsafe { give(title.as_bytes(), to, room) }.0
}

/// Which lines there are.
///
/// # Safety
///
/// `session` is null or in use by this thread alone.
#[no_mangle]
pub unsafe extern "C" fn beonux_terminal_lines(session: *const Session) -> Lines {
    // SAFETY: the caller promises it.
    unsafe { session.as_ref() }.map_or_else(Lines::default, |session| Lines::of(&session.terminal))
}

/// Where the cursor is and how it looks.
///
/// # Safety
///
/// `session` is null or in use by this thread alone.
#[no_mangle]
pub unsafe extern "C" fn beonux_terminal_cursor(session: *const Session) -> Cursor {
    // SAFETY: the caller promises it.
    unsafe { session.as_ref() }
        .map_or_else(Cursor::default, |session| Cursor::of(&session.terminal))
}

/// The text of a line, as UTF-8. Says how many bytes it has, or [`NO_LINE`].
///
/// # Safety
///
/// `session` is null or in use by this thread alone. `to` is null or has room for `room` bytes.
#[no_mangle]
pub unsafe extern "C" fn beonux_terminal_text(
    session: *const Session,
    line: u64,
    to: *mut u8,
    room: usize,
) -> usize {
    // SAFETY: the caller promises it.
    let session = unsafe { session.as_ref() };
    let line = session.and_then(|session| session.terminal.screen().line(line));
    line.map_or(NO_LINE, |line| {
        // SAFETY: the caller promises that so much room is there.
        unsafe { give(line.text.as_bytes(), to, room) }.0
    })
}

/// How the text of a line looks, from left to right. Says how many runs there are, or [`NO_LINE`].
///
/// # Safety
///
/// `session` is null or in use by this thread alone. `to` is null or has room for `room` runs.
#[no_mangle]
pub unsafe extern "C" fn beonux_terminal_runs(
    session: *const Session,
    line: u64,
    to: *mut Run,
    room: usize,
) -> usize {
    // SAFETY: the caller promises it.
    let runs = unsafe { session.as_ref() }.and_then(|session| Run::all(&session.terminal, line));
    // SAFETY: the caller promises that so much room is there.
    runs.map_or(NO_LINE, |runs| unsafe { give(&runs, to, room) }.0)
}

/// The address of a link. Says how many bytes it has.
///
/// # Safety
///
/// `session` is null or in use by this thread alone. `to` is null or has room for `room` bytes.
#[no_mangle]
pub unsafe extern "C" fn beonux_terminal_link(
    session: *const Session,
    link: u16,
    to: *mut u8,
    room: usize,
) -> usize {
    // SAFETY: the caller promises it.
    let session = unsafe { session.as_ref() };
    let address = session.and_then(|session| session.terminal.link(link));
    // SAFETY: the caller promises that so much room is there.
    unsafe { give(address.unwrap_or_default().as_bytes(), to, room) }.0
}

/// What the program receives for a key. Says how many bytes it is: none for an unknown key.
///
/// # Safety
///
/// `session` is null or in use by this thread alone. `to` is null or has room for `room` bytes.
#[no_mangle]
pub unsafe extern "C" fn beonux_terminal_key(
    session: *const Session,
    key: u32,
    held: u8,
    to: *mut u8,
    room: usize,
) -> usize {
    // SAFETY: the caller promises it.
    let session = unsafe { session.as_ref() };
    let bytes = session.zip(key_of(key)).map(|(session, key)| {
        let terminal = &session.terminal;
        keys::bytes(key, held, terminal.modes(), terminal.is_alternate())
    });
    // SAFETY: the caller promises that so much room is there.
    unsafe { give(&bytes.unwrap_or_default(), to, room) }.0
}

/// What the program receives for pasted text. What is no UTF-8 in it is replaced.
///
/// # Safety
///
/// `session` is null or in use by this thread alone. `text` is null or has `length` bytes, and `to`
/// is null or has room for `room` bytes.
#[no_mangle]
pub unsafe extern "C" fn beonux_terminal_paste(
    session: *const Session,
    text: *const u8,
    length: usize,
    to: *mut u8,
    room: usize,
) -> usize {
    // SAFETY: the caller promises both.
    let (session, text) = unsafe { (session.as_ref(), items(text, length)) };
    let text = String::from_utf8_lossy(text);
    let bytes = session.map(|session| keys::pasted(&text, session.terminal.modes()));
    // SAFETY: the caller promises that so much room is there.
    unsafe { give(&bytes.unwrap_or_default(), to, room) }.0
}

/// How many structured command blocks are kept.
///
/// # Safety
///
/// `session` is null or in use by this thread alone.
#[no_mangle]
pub unsafe extern "C" fn beonux_terminal_block_count(session: *const Session) -> usize {
    // SAFETY: the caller promises it.
    unsafe { session.as_ref() }.map_or(0, |session| session.terminal.blocks().len())
}

/// Metadata for the block at `index`, or zeroed defaults when out of range.
///
/// # Safety
///
/// `session` is null or in use by this thread alone.
#[no_mangle]
pub unsafe extern "C" fn beonux_terminal_block_at(session: *const Session, index: usize) -> Block {
    // SAFETY: the caller promises it.
    unsafe { session.as_ref() }
        .and_then(|session| session.terminal.blocks().at(index))
        .map_or_else(Block::default, Block::of)
}

/// The command text of the block at `index`. Says how many UTF-8 bytes it has.
///
/// # Safety
///
/// `session` is null or in use by this thread alone. `to` is null or has room for `room` bytes.
#[no_mangle]
pub unsafe extern "C" fn beonux_terminal_block_command(
    session: *const Session,
    index: usize,
    to: *mut u8,
    room: usize,
) -> usize {
    // SAFETY: the caller promises it.
    let command = unsafe { session.as_ref() }
        .and_then(|session| session.terminal.blocks().at(index))
        .map(|block| block.command.as_bytes())
        .unwrap_or_default();
    // SAFETY: the caller promises that so much room is there.
    unsafe { give(command, to, room) }.0
}

/// The working folder of the block at `index`. Says how many UTF-8 bytes it has.
///
/// # Safety
///
/// `session` is null or in use by this thread alone. `to` is null or has room for `room` bytes.
#[no_mangle]
pub unsafe extern "C" fn beonux_terminal_block_folder(
    session: *const Session,
    index: usize,
    to: *mut u8,
    room: usize,
) -> usize {
    // SAFETY: the caller promises it.
    let folder = unsafe { session.as_ref() }
        .and_then(|session| session.terminal.blocks().at(index))
        .and_then(|block| block.folder.as_deref())
        .map(str::as_bytes)
        .unwrap_or_default();
    // SAFETY: the caller promises that so much room is there.
    unsafe { give(folder, to, room) }.0
}

/// A character, or one of the keys after them.
fn key_of(number: u32) -> Option<keys::Key> {
    let Some(at) = number.checked_sub(FIRST_KEY) else {
        return char::from_u32(number).map(keys::Key::Character);
    };
    let at = at as usize;
    let function = || {
        let number = u8::try_from(at - KEYS.len() + 1).ok()?;
        (number <= 12).then_some(keys::Key::Function(number))
    };
    KEYS.get(at).copied().or_else(function)
}
