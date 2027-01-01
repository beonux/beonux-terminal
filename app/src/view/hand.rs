// SPDX-License-Identifier: MIT OR Apache-2.0
//! The mouse and a touchpad.

use beonux_terminal::keys::{bytes, held, Key};
use beonux_terminal::layout::Position;
use beonux_terminal::mouse::{self, Button, Deed};
use beonux_terminal::selection::{Place, Selection, Unit};
use beonux_terminal::terminal::Mouse;
use gtk::glib::Propagation;
use gtk::prelude::*;
use gtk::{gdk, gio};

use super::state::SIDE;
use super::{finger, View};
use crate::input::holding;

/// How many lines one notch of a wheel moves.
const NOTCH: f64 = 3.0;

/// How far above the first line a finger still means that line, as a finger is not exact.
const NEAR: f64 = 21.0;

pub fn connect(view: &View) {
    let click = connect_click(view);
    connect_movement(view);
    connect_wheel(view);
    finger::connect(view, &click);
}

fn button(number: u32) -> Option<Button> {
    match number {
        gdk::BUTTON_PRIMARY => Some(Button::Left),
        gdk::BUTTON_MIDDLE => Some(Button::Middle),
        gdk::BUTTON_SECONDARY => Some(Button::Right),
        _ => None,
    }
}

fn is_finger(gesture: &impl IsA<gtk::EventController>) -> bool {
    let device = gesture.current_event_device();
    device.is_some_and(|device| device.source() == gdk::InputSource::Touchscreen)
}

fn connect_click(view: &View) -> gtk::GestureClick {
    let click = gtk::GestureClick::builder().button(0).build();
    let weak = view.downgrade();
    click.connect_pressed(move |click, times, x, y| {
        let Some(view) = weak.upgrade() else { return };
        if is_finger(click) {
            view.finger_down((x, y));
            if view.is_for_program((x, y)) {
                view.grab_focus();
            } else {
                // Nothing else hears of this finger, above all not the keyboard on the screen.
                click.set_state(gtk::EventSequenceState::Claimed);
            }
        } else {
            view.grab_focus();
            let keys = holding(click.current_event_state());
            view.button_down(button(click.current_button()), times, (x, y), keys);
        }
    });
    let weak = view.downgrade();
    click.connect_released(move |click, _, x, y| {
        let Some(view) = weak.upgrade() else { return };
        if is_finger(click) {
            if view.finger_up((x, y)) {
                view.ask_for_keyboard((x, y), click.current_event());
            }
        } else {
            let keys = holding(click.current_event_state());
            view.button_up(button(click.current_button()), (x, y), keys);
        }
    });
    view.add_controller(click.clone());
    click
}

fn connect_movement(view: &View) {
    let movement = gtk::EventControllerMotion::new();
    let weak = view.downgrade();
    movement.connect_motion(move |movement, x, y| {
        let Some(view) = weak.upgrade() else { return };
        let state = movement.current_event_state();
        let held = [
            (gdk::ModifierType::BUTTON1_MASK, Button::Left),
            (gdk::ModifierType::BUTTON2_MASK, Button::Middle),
            (gdk::ModifierType::BUTTON3_MASK, Button::Right),
        ];
        let held = held.into_iter().find(|(mask, _)| state.contains(*mask));
        view.moved(held.map(|(_, button)| button), (x, y), holding(state));
    });
    view.add_controller(movement);
    view.set_cursor_from_name(Some("text"));
}

fn connect_wheel(view: &View) {
    let flags =
        gtk::EventControllerScrollFlags::VERTICAL | gtk::EventControllerScrollFlags::KINETIC;
    let wheel = gtk::EventControllerScroll::new(flags);
    let weak = view.downgrade();
    wheel.connect_scroll(move |wheel, _, by| {
        let Some(view) = weak.upgrade() else {
            return Propagation::Proceed;
        };
        let line = view.with(|state| state.measures().line).unwrap_or(21.0);
        let is_wheel = wheel.unit() == gdk::ScrollUnit::Wheel;
        let pixels = if is_wheel { by * NOTCH * line } else { by };
        view.turn(-pixels, holding(wheel.current_event_state()));
        Propagation::Stop
    });
    view.add_controller(wheel);
}

impl View {
    /// The line and column at this point, and its row on the screen of the program.
    pub(super) fn place_at(&self, (x, y): (f64, f64)) -> Option<(Place, usize)> {
        self.with(|state| {
            let fonts = state.fonts.as_ref()?;
            let column = ((x - SIDE) / f64::from(fonts.width)).max(0.0) as usize;
            let column = column.min(usize::from(state.size.columns).saturating_sub(1));
            let line = state
                .placed
                .iter()
                .find(|line| line.top <= y)
                .or(state.placed.last())?;
            let top = state.session.as_ref()?.terminal().screen().top();
            let row = usize::try_from(line.number.saturating_sub(top)).ok()?;
            Some((
                (line.number, column),
                row.min(usize::from(state.size.rows) - 1),
            ))
        })
        .flatten()
    }

    /// Where a text is in the last picture, a little inside of its first letter. One that begins
    /// with a line feed is the start of a line.
    #[must_use]
    pub fn place_of(&self, text: &str) -> Option<(f64, f64)> {
        let (wanted, is_start) = (text.trim_start_matches('\n'), text.starts_with('\n'));
        self.with(|state| {
            let width = f64::from(state.fonts.as_ref()?.width);
            let terminal = state.session.as_ref()?.terminal();
            state.placed.iter().find_map(|placed| {
                let line = terminal.screen().line(placed.number)?;
                let at = line.text.find(wanted).filter(|&at| at == 0 || !is_start)?;
                let column = line.text[..at].chars().count() as f64;
                Some((SIDE + (column + 0.5) * width, placed.top + 3.0))
            })
        })
        .flatten()
    }

    /// Whether a finger at this point means the program that reads what is typed: neither old text
    /// nor the empty part above the first line.
    #[must_use]
    pub fn is_for_program(&self, point: (f64, f64)) -> bool {
        let line = self.place_at(point).map(|((line, _), _)| line);
        let is_above = self.with(|state| {
            let first = state.placed.last();
            first.is_some_and(|first| point.1 < first.top - NEAR)
        });
        let is_elsewhere = self.with_terminal(|terminal| {
            let start = terminal
                .blocks()
                .last()
                .and_then(|last| terminal.start(last.number));
            let is_old = line.zip(start).is_some_and(|(line, start)| line < start);
            !terminal.is_alternate() && (is_old || is_above == Some(true))
        });
        is_elsewhere != Some(true)
    }

    /// Whether the program has the mouse. Shift keeps it for the person.
    pub(super) fn is_theirs(&self, keys: u8) -> bool {
        let wants = self.with_terminal(|terminal| terminal.modes().mouse != Mouse::Nothing);
        keys & held::SHIFT == 0 && wants == Some(true)
    }

    pub(super) fn report(&self, deed: Deed, point: (f64, f64), keys: u8) {
        let Some(((_, column), row)) = self.place_at(point) else {
            return;
        };
        let bytes = self
            .with_terminal(|terminal| mouse::bytes(deed, (row, column), keys, terminal.modes()));
        if let Some(bytes) = bytes.flatten() {
            self.write(bytes);
        }
    }

    /// A button goes down at this point, for the first, second or third time in a row.
    pub fn button_down(&self, button: Option<Button>, times: i32, point: (f64, f64), keys: u8) {
        let Some(button) = button else { return };
        if self.is_theirs(keys) {
            self.report(Deed::Press(button), point, keys);
            return;
        }
        let place = self.place_at(point).map(|(place, _)| place);
        match (button, place) {
            (Button::Left, Some(place)) => {
                let unit = match (times - 1) % 3 {
                    0 => Unit::Character,
                    1 => Unit::Word,
                    _ => Unit::Line,
                };
                self.with(|state| {
                    (state.pointer, state.pressed) = (Some(place), Some(place));
                    let marked = Selection {
                        start: place,
                        end: place,
                        unit,
                    };
                    state.selection = (unit != Unit::Character).then_some(marked);
                });
                self.draw_soon();
            }
            (Button::Middle, _) => self.paste(true),
            _ => {}
        }
    }

    /// The mouse moves to this point, with this button held.
    pub fn moved(&self, button: Option<Button>, point: (f64, f64), keys: u8) {
        self.with(|state| state.hovered = point);
        if self.is_theirs(keys) {
            self.report(Deed::Move(button), point, keys);
            return;
        }
        if button != Some(Button::Left) {
            return;
        }
        self.mark_to(point);
    }

    /// Marks from where the marking began up to this point.
    pub(super) fn mark_to(&self, point: (f64, f64)) {
        let Some((place, _)) = self.place_at(point) else {
            return;
        };
        self.with(|state| match (&mut state.selection, state.pointer) {
            (Some(marked), Some(_)) => marked.end = place,
            (None, Some(start)) if start != place => {
                state.selection = Some(Selection {
                    start,
                    end: place,
                    unit: Unit::Character,
                });
            }
            _ => {}
        });
        self.draw_soon();
    }

    /// A button goes up at this point.
    pub fn button_up(&self, button: Option<Button>, point: (f64, f64), keys: u8) {
        let Some(button) = button else { return };
        if self.is_theirs(keys) {
            self.report(Deed::Release(button), point, keys);
            return;
        }
        if button != Button::Left || self.keep_marked() {
            return;
        }
        let Some(place) = self.with(|state| state.pressed.take()).flatten() else {
            return;
        };
        if keys & held::CONTROL != 0 {
            self.open_link(place);
        } else {
            self.tap(place.0);
        }
    }

    /// Puts marked text where the middle button pastes from. Says whether there is any.
    pub(super) fn keep_marked(&self) -> bool {
        let marked = self.with(|state| {
            state.pointer = None;
            let terminal = state.session.as_ref()?.terminal();
            state.selection.map(|marked| marked.text(terminal.screen()))
        });
        let marked = marked.flatten();
        if let Some(text) = &marked {
            self.primary_clipboard().set_text(text);
        }
        marked.is_some()
    }

    /// Chooses the block of this line, or no block if it was chosen.
    fn tap(&self, line: u64) {
        let block = self.with_terminal(|terminal| {
            let block = (!terminal.is_alternate())
                .then(|| terminal.block_at(line))
                .flatten()?;
            // The one that waits for a command has nothing to do anything with.
            let has_run = !terminal.blocks().numbered(block)?.command.is_empty();
            has_run.then_some(block)
        });
        let chosen = self.with(|state| state.chosen).flatten();
        self.choose(block.flatten().filter(|&block| Some(block) != chosen));
    }

    /// Opens a link that the program has written, if it is one of the web.
    fn open_link(&self, (number, column): Place) {
        let link = self.with_terminal(|terminal| {
            let line = terminal.screen().line(number)?;
            let mut end = 0;
            let run = line.runs.iter().find(|run| {
                end += run.columns as usize;
                column < end
            })?;
            terminal.link(run.style.link).map(str::to_owned)
        });
        if let Some(link) = link.flatten().filter(|link| is_web(link)) {
            let window = self.root().and_downcast::<gtk::Window>();
            gtk::UriLauncher::new(&link).launch(window.as_ref(), gio::Cancellable::NONE, |_| {});
        }
    }

    /// Scrolls up by this many pixels, or tells the program.
    pub fn turn(&self, by: f64, keys: u8) {
        let is_theirs = self.is_theirs(keys);
        let is_alternate = self.with_terminal(beonux_terminal::terminal::Terminal::is_alternate);
        if is_theirs || is_alternate == Some(true) {
            let lines = self.whole_lines(by);
            let one = self.wheel_bytes(lines > 0.0, is_theirs, keys);
            self.write(one.repeat(lines.abs() as usize));
        } else {
            self.scroll(by);
        }
    }

    fn scroll(&self, by: f64) {
        let height = f64::from(self.height());
        self.with(|state| {
            let Some(session) = &state.session else {
                return;
            };
            let terminal = session.terminal();
            let measures = state.measures();
            state.position = measures.scroll(terminal.screen(), state.position, by, height);
        });
        self.draw_soon();
    }

    /// The lines that these pixels make, together with what was left of the last ones.
    fn whole_lines(&self, by: f64) -> f64 {
        let lines = self.with(|state| {
            let line = state.measures().line;
            state.turned += by;
            let lines = (state.turned / line).trunc();
            state.turned -= lines * line;
            lines
        });
        lines.unwrap_or(0.0)
    }

    /// What a program receives for one line. One without the mouse gets an arrow key.
    fn wheel_bytes(&self, is_up: bool, is_theirs: bool, keys: u8) -> Vec<u8> {
        let point = self.with(|state| state.hovered).unwrap_or_default();
        let ((_, column), row) = self.place_at(point).unwrap_or_default();
        let (button, key) = if is_up {
            (Button::WheelUp, Key::Up)
        } else {
            (Button::WheelDown, Key::Down)
        };
        let written = self.with_terminal(|terminal| {
            if is_theirs {
                mouse::bytes(Deed::Press(button), (row, column), keys, terminal.modes())
            } else {
                Some(bytes(key, 0, terminal.modes(), true))
            }
        });
        written.flatten().unwrap_or_default()
    }

    /// Scrolls by whole windows, for the keyboard.
    pub fn scroll_window(&self, is_up: bool) {
        let page = f64::from(self.height()) * 0.9;
        self.turn(if is_up { page } else { -page }, held::SHIFT);
    }

    /// Shows the end.
    pub fn scroll_to_end(&self) {
        self.with(|state| state.position = Position::default());
        self.draw_soon();
    }
}

/// Whether a link leads to the web. A program could write any other, such as one to a file or an app.
fn is_web(link: &str) -> bool {
    link.starts_with("https://") || link.starts_with("http://")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_links_to_the_web_are_opened() {
        assert!(is_web("https://beonux.com") && is_web("http://beonux.com"));
        let others = [
            "file:///etc/passwd",
            "javascript:1",
            "ssh://a",
            "https:",
            " https://a",
            "",
        ];
        assert!(!others.into_iter().any(is_web));
    }
}
