// SPDX-License-Identifier: MIT OR Apache-2.0
//! Fingers. One that moves scrolls, one that taps chooses, and one that rests on a word marks it
//! and takes more while it moves on.

use beonux_terminal::mouse::{Button, Deed};
use beonux_terminal::selection::{Selection, Unit};
use gtk::gdk;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

use super::View;

/// All of these see the same finger, together with the gesture that hears of a click.
pub fn connect(view: &View, click: &gtk::GestureClick) {
    let drag = gtk::GestureDrag::builder().touch_only(true).build();
    let last = std::rc::Rc::new(std::cell::Cell::new(0.0));
    let own = last.clone();
    drag.connect_drag_begin(move |_, _, _| own.set(0.0));
    let weak = view.downgrade();
    drag.connect_drag_update(move |drag, x, y| {
        let by = y - last.replace(y);
        let start = drag.start_point().unwrap_or_default();
        weak.upgrade()
            .inspect(|view| view.finger_moved((start.0 + x, start.1 + y), by));
    });
    let weak = view.downgrade();
    drag.connect_drag_end(move |_, _, _| {
        weak.upgrade().inspect(|view| {
            view.keep_marked();
        });
    });
    let rest = gtk::GestureLongPress::builder().touch_only(true).build();
    let weak = view.downgrade();
    rest.connect_pressed(move |_, x, y| {
        weak.upgrade().inspect(|view| view.finger_rests((x, y)));
    });
    view.add_controller(drag.clone());
    view.add_controller(rest.clone());
    drag.group_with(click);
    rest.group_with(click);
}

impl View {
    /// A finger goes down at this point. What it means does not change when the window does.
    pub fn finger_down(&self, point: (f64, f64)) {
        let place = self.place_at(point).map(|(place, _)| place);
        self.with(|state| {
            (state.pressed, state.pointer) = (place, None);
            state.selection = None;
        });
        self.draw_soon();
    }

    /// A finger has stayed at this point: it marks the word there.
    pub fn finger_rests(&self, point: (f64, f64)) {
        let Some((place, _)) = self.place_at(point) else {
            return;
        };
        self.with(|state| {
            (state.pointer, state.pressed) = (Some(place), None);
            state.selection = Some(Selection {
                start: place,
                end: place,
                unit: Unit::Word,
            });
        });
        self.draw_soon();
    }

    /// A finger comes to this point, by so much further down than before.
    pub fn finger_moved(&self, point: (f64, f64), by: f64) {
        if self.is_marking() {
            self.mark_to(point);
        } else {
            self.turn(by, 0);
        }
    }

    /// A finger that has not moved leaves this point.
    pub fn finger_up(&self, point: (f64, f64)) {
        // It has told nothing before, as it could have begun to scroll.
        if self.is_theirs(0) && !self.is_marking() {
            self.report(Deed::Press(Button::Left), point, 0);
        }
        if self.is_marking() {
            self.keep_marked();
        } else {
            self.button_up(Some(Button::Left), point, 0);
        }
    }

    /// Asks for the keyboard on the screen, if this point is where a person types. They may have
    /// closed it before.
    pub(super) fn ask_for_keyboard(&self, point: (f64, f64), event: Option<gdk::Event>) {
        let is_marked = self.with(|state| state.selection.is_some()) == Some(true);
        if self.is_for_program(point) && !is_marked {
            self.imp().method.activate_osk(event);
        }
    }

    fn is_marking(&self) -> bool {
        self.with(|state| state.pointer.is_some()) == Some(true)
    }
}
