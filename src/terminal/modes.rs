// SPDX-License-Identifier: MIT OR Apache-2.0
//! What programs switch on and off.

use super::State;
use crate::screen::{Part, Screen};

/// The most entries on the stack of the keyboard protocol, for each screen.
const MOST_KEYBOARDS: usize = 16;
/// The flags of the Kitty keyboard protocol that we keep: keys that cannot be mistaken.
const KNOWN_FLAGS: u8 = 1;

/// Which movements of the mouse a program wants to hear of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Mouse {
    #[default]
    Nothing,
    Clicks,
    Drags,
    Everything,
}

/// The switches that matter outside the screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Modes {
    /// Arrow keys send `ESC O` in the place of `ESC [`.
    pub has_application_arrows: bool,
    /// Whether the cursor is shown.
    pub shows_cursor: bool,
    /// What the mouse reports.
    pub mouse: Mouse,
    /// Whether it reports in the newer form, which has no limit of 223 columns.
    pub has_exact_mouse: bool,
    /// Whether the program wants to know when the window gains or loses the focus.
    pub reports_focus: bool,
    /// Whether pasted text comes in a frame, so that a program can tell it from typed text.
    pub frames_paste: bool,
    /// Whether the program is in the middle of a picture that should not be shown yet.
    pub is_drawing: bool,
    /// Whether the program wants to know when the theme changes between light and dark.
    pub tells_theme: bool,
    /// Whether the program is an editor that wants the letters with Control and Shift for itself.
    /// It says so with the variable `beonux_editor`.
    pub has_editor: bool,
    /// Whether a line feed also goes to the first column.
    pub returns_on_feed: bool,
    /// The flags of the keyboard protocol, for the main and the alternate screen.
    keyboards: [Vec<u8>; 2],
    /// xterm's older way to tell keys apart (modifyOtherKeys).
    pub other_keys: u8,
}

impl Default for Modes {
    fn default() -> Self {
        Self {
            has_application_arrows: false,
            shows_cursor: true,
            mouse: Mouse::Nothing,
            has_exact_mouse: false,
            reports_focus: false,
            frames_paste: false,
            is_drawing: false,
            tells_theme: false,
            has_editor: false,
            returns_on_feed: false,
            keyboards: Default::default(),
            other_keys: 0,
        }
    }
}

impl Modes {
    /// Takes back what a program that was killed has left switched on, and that a shell does not
    /// use at its prompt.
    pub(super) fn take_back(&mut self) {
        self.mouse = Mouse::Nothing;
        self.reports_focus = false;
        self.shows_cursor = true;
        self.is_drawing = false;
        self.has_editor = false;
    }

    /// The flags of the Kitty keyboard protocol on this screen.
    #[must_use]
    pub fn keyboard(&self, is_alternate: bool) -> u8 {
        self.keyboards[usize::from(is_alternate)]
            .last()
            .copied()
            .unwrap_or(0)
    }

    pub(super) fn push_keyboard(&mut self, is_alternate: bool, flags: u16) {
        let stack = &mut self.keyboards[usize::from(is_alternate)];
        if stack.len() == MOST_KEYBOARDS {
            stack.remove(0);
        }
        stack.push(known(flags));
    }

    pub(super) fn pop_keyboard(&mut self, is_alternate: bool, count: usize) {
        let stack = &mut self.keyboards[usize::from(is_alternate)];
        stack.truncate(stack.len().saturating_sub(count));
    }

    /// Way 1 replaces the flags, 2 adds to them, and 3 takes away.
    pub(super) fn change_keyboard(&mut self, is_alternate: bool, flags: u16, way: u16) {
        let flags = known(flags);
        let old = self.keyboard(is_alternate);
        let stack = &mut self.keyboards[usize::from(is_alternate)];
        stack.pop();
        stack.push(match way {
            2 => old | flags,
            3 => old & !flags,
            _ => flags,
        });
    }
}

fn known(flags: u16) -> u8 {
    flags.to_le_bytes()[0] & KNOWN_FLAGS
}

impl State {
    /// `CSI ? n h` and `CSI ? n l`.
    pub(super) fn set_private_mode(&mut self, mode: u16, is_on: bool) {
        match mode {
            1 => self.modes.has_application_arrows = is_on,
            6 => {
                self.screen().is_origin_in_region = is_on;
                self.screen().move_to(0, 0);
            }
            7 => self.screen().wraps = is_on,
            12 => self.blinks = is_on,
            25 => self.modes.shows_cursor = is_on,
            47 | 1047..=1049 => self.set_alternate(mode, is_on),
            _ => self.set_newer_mode(mode, is_on),
        }
    }

    /// The modes that came after the VT220.
    fn set_newer_mode(&mut self, mode: u16, is_on: bool) {
        match mode {
            1004 => self.modes.reports_focus = is_on,
            2004 => self.modes.frames_paste = is_on,
            2026 => self.modes.is_drawing = is_on,
            2031 => self.modes.tells_theme = is_on,
            _ => self.set_mouse_mode(mode, is_on),
        }
    }

    fn set_mouse_mode(&mut self, mode: u16, is_on: bool) {
        let mouse = match mode {
            1000 => Mouse::Clicks,
            1002 => Mouse::Drags,
            1003 => Mouse::Everything,
            1006 => {
                self.modes.has_exact_mouse = is_on;
                return;
            }
            _ => return,
        };
        self.modes.mouse = if is_on { mouse } else { Mouse::Nothing };
    }

    pub(super) fn set_alternate(&mut self, mode: u16, is_on: bool) {
        if mode == 1048 {
            return self.keep_or_restore_cursor(is_on);
        }
        if is_on == self.alternate.is_some() {
            return;
        }
        if is_on {
            if mode == 1049 {
                self.keep_or_restore_cursor(true);
            }
            let (rows, columns) = self.main.size();
            let mut screen = Screen::new(rows, columns, None);
            screen.restore_cursor(*self.main.cursor());
            screen.erase_in_screen(Part::All);
            self.alternate = Some(screen);
        } else {
            self.alternate = None;
            self.prune_pictures();
            if mode == 1049 {
                self.keep_or_restore_cursor(false);
            }
        }
    }

    /// Moves the kept place of the usual screen as far as a new size has moved its cursor, which was
    /// in row `old`. A shell would write over the text above it otherwise.
    pub(super) fn move_kept(&mut self, old: usize) {
        let new = self.main.cursor().row;
        let kept = &mut self.kept[0].row;
        *kept = (*kept + new).saturating_sub(old);
    }

    pub(super) fn keep_or_restore_cursor(&mut self, is_kept: bool) {
        let place = usize::from(self.alternate.is_some());
        if is_kept {
            self.kept[place] = *self.screen().cursor();
        } else {
            let kept = self.kept[place];
            self.screen().restore_cursor(kept);
        }
    }

    /// 1 if the mode is on, 2 if it is off, and 0 if we do not know it.
    pub(super) fn private_mode(&self, mode: u16) -> u8 {
        let screen = self.alternate.as_ref().unwrap_or(&self.main);
        let is_on = match mode {
            1 => self.modes.has_application_arrows,
            6 => screen.is_origin_in_region,
            7 => screen.wraps,
            12 => self.blinks,
            25 => self.modes.shows_cursor,
            1000 => self.modes.mouse == Mouse::Clicks,
            1002 => self.modes.mouse == Mouse::Drags,
            1003 => self.modes.mouse == Mouse::Everything,
            _ => return self.newer_private_mode(mode),
        };
        2 - u8::from(is_on)
    }

    fn newer_private_mode(&self, mode: u16) -> u8 {
        let is_on = match mode {
            1004 => self.modes.reports_focus,
            1006 => self.modes.has_exact_mouse,
            47 | 1047 | 1049 => self.alternate.is_some(),
            2004 => self.modes.frames_paste,
            2026 => self.modes.is_drawing,
            2031 => self.modes.tells_theme,
            _ => return 0,
        };
        2 - u8::from(is_on)
    }
}
