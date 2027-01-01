// SPDX-License-Identifier: MIT OR Apache-2.0
//! Which windows, tabs and shells there were, as text for a file. After a restart they come back.
//!
//! Each line is one part. A division has its two halves in the lines after it:
//!
//! ```text
//! beonux-terminal 1
//! window 987 610 0
//! tab 1 Release%20notes
//! beside 500
//! shell /home/ada
//! below 618
//! shell /home/ada/work
//! shell /tmp
//! ```

use std::ffi::OsString;
use std::fmt::Write;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

/// The first line. Another version may write other lines.
const HEAD: &str = "beonux-terminal 1";
/// More divisions inside of each other fit into no window.
const DEEPEST: usize = 16;
/// The most shells that come back.
const MOST: usize = 256;
/// The largest window in pixels, each way.
const LARGEST: i32 = 16_384;

/// A shell, or a division with two halves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// A shell.
    Shell(Shell),
    /// Two places that share one.
    Divided(Box<Divided>),
}

/// What comes back of a shell.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shell {
    /// The folder that it was in.
    pub folder: PathBuf,
    /// What stood in it, if the person wants that to be kept.
    pub text: String,
}

/// Two places that share one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Divided {
    /// Beside each other, and not one below the other.
    pub is_beside: bool,
    /// How much the first one has, in thousandths.
    pub part: u16,
    /// The left or upper one.
    pub first: Place,
    /// The right or lower one.
    pub second: Place,
}

/// A tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tab {
    /// Its shells.
    pub place: Place,
    /// Which of them is in use, counted from the left and from above.
    pub used: usize,
    /// The name that a person gave it, or nothing.
    pub name: String,
}

/// A window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Window {
    /// Its width and height in pixels.
    pub size: (i32, i32),
    /// The tab that is seen.
    pub seen: usize,
    /// Its tabs. There is at least one.
    pub tabs: Vec<Tab>,
}

/// The text for the file.
#[must_use]
pub fn write(windows: &[Window]) -> String {
    let mut text = format!("{HEAD}\n");
    for window in windows {
        let (width, height) = window.size;
        // Writing into a text cannot fail.
        let _ = writeln!(text, "window {width} {height} {}", window.seen);
        for tab in &window.tabs {
            let _ = write!(text, "tab {}", tab.used);
            if !tab.name.is_empty() {
                text.push(' ');
                hide(tab.name.as_bytes(), &mut text);
            }
            text.push('\n');
            write_place(&tab.place, &mut text);
        }
    }
    text
}

fn write_place(place: &Place, text: &mut String) {
    match place {
        Place::Shell(shell) => {
            text.push_str("shell ");
            hide(shell.folder.as_os_str().as_bytes(), text);
            if !shell.text.is_empty() {
                text.push(' ');
                hide(shell.text.as_bytes(), text);
            }
            text.push('\n');
        }
        Place::Divided(divided) => {
            let way = if divided.is_beside { "beside" } else { "below" };
            let _ = writeln!(text, "{way} {}", divided.part);
            write_place(&divided.first, text);
            write_place(&divided.second, text);
        }
    }
}

/// Writes bytes as one word: what is no plain sign becomes `%` and two digits.
fn hide(bytes: &[u8], text: &mut String) {
    for &byte in bytes {
        if byte.is_ascii_graphic() && byte != b'%' {
            text.push(char::from(byte));
        } else {
            let _ = write!(text, "%{byte:02X}");
        }
    }
}

/// The bytes behind such a word.
fn shown(word: &str) -> Option<Vec<u8>> {
    let (start, hidden) = word.split_once('%').unwrap_or((word, ""));
    let mut bytes = start.as_bytes().to_vec();
    let has_hidden = start.len() < word.len();
    for part in hidden.split('%').filter(|_| has_hidden) {
        let (digits, rest) = part.split_at_checked(2)?;
        bytes.push(u8::from_str_radix(digits, 16).ok()?);
        bytes.extend(rest.as_bytes());
    }
    Some(bytes)
}

/// The windows in the text of a file, or nothing if a line makes no sense: half of a window would
/// be worse than none.
#[must_use]
pub fn read(text: &str) -> Option<Vec<Window>> {
    let mut lines = text.lines();
    if lines.next()? != HEAD {
        return None;
    }
    let mut reader = Reader { lines, shells: 0 };
    let mut windows: Vec<Window> = Vec::new();
    while let Some(line) = reader.lines.next() {
        if let Some(used) = line.strip_prefix("tab ") {
            windows.last_mut()?.tabs.push(reader.tab(used)?);
        } else {
            windows.push(window(line.strip_prefix("window ")?)?);
        }
    }
    let are_whole = windows.iter().all(|window| !window.tabs.is_empty());
    are_whole.then_some(windows)
}

/// A window without its tabs: its width, its height and the tab that is seen.
fn window(line: &str) -> Option<Window> {
    let words: Vec<&str> = line.split(' ').collect();
    let &[width, height, seen] = words.as_slice() else {
        return None;
    };
    let size = |word: &str| {
        let size = word.parse().ok()?;
        (1..=LARGEST).contains(&size).then_some(size)
    };
    Some(Window {
        size: (size(width)?, size(height)?),
        seen: seen.parse().ok()?,
        tabs: Vec::new(),
    })
}

struct Reader<'t> {
    lines: std::str::Lines<'t>,
    shells: usize,
}

impl Reader<'_> {
    fn tab(&mut self, line: &str) -> Option<Tab> {
        let (used, name) = line.split_once(' ').unwrap_or((line, ""));
        let used = used.parse().ok()?;
        let name = String::from_utf8(shown(name)?).ok()?;
        let place = self.place(DEEPEST)?;
        Some(Tab { place, used, name })
    }

    fn place(&mut self, deepest: usize) -> Option<Place> {
        let (kind, rest) = self.lines.next()?.split_once(' ')?;
        match kind {
            "shell" => self.shell(rest).map(Place::Shell),
            "beside" | "below" => self.divided(kind == "beside", rest, deepest.checked_sub(1)?),
            _ => None,
        }
    }

    fn shell(&mut self, rest: &str) -> Option<Shell> {
        self.shells += 1;
        let (folder, text) = rest.split_once(' ').unwrap_or((rest, ""));
        let folder = PathBuf::from(OsString::from_vec(shown(folder)?));
        let text = String::from_utf8(shown(text)?).ok()?;
        (self.shells <= MOST).then_some(Shell { folder, text })
    }

    fn divided(&mut self, is_beside: bool, part: &str, deepest: usize) -> Option<Place> {
        let part = part.parse().ok().filter(|part| *part <= 1000)?;
        let (first, second) = (self.place(deepest)?, self.place(deepest)?);
        Some(Place::Divided(Box::new(Divided {
            is_beside,
            part,
            first,
            second,
        })))
    }
}

impl Place {
    /// A shell in this folder, without a text.
    #[must_use]
    pub fn shell(folder: &Path) -> Self {
        Self::Shell(Shell {
            folder: folder.to_owned(),
            text: String::new(),
        })
    }
}
