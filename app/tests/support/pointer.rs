// SPDX-License-Identifier: MIT OR Apache-2.0
//! A true pointer on the hidden screen, moved by its desktop.

use gtk::gio;
use gtk::glib::variant::ToVariant;
use gtk::glib::Variant;
use gtk::prelude::*;

use crate::stage::Stage;

const NAME: &str = "org.gnome.Mutter.RemoteDesktop";
/// The left button, as Linux counts them.
const LEFT: i32 = 0x110;

pub struct Pointer {
    bus: gio::DBusConnection,
    session: String,
}

impl Pointer {
    /// A pointer over this window, which then fills the screen.
    pub fn over(stage: &Stage) -> Self {
        stage.window.window.fullscreen();
        stage.wait("the whole screen", |stage| {
            stage.window.window.is_fullscreen() && stage.window.window.width() == 1280
        });
        stage.settle();
        let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).unwrap();
        let mut pointer = Self {
            bus,
            session: "/org/gnome/Mutter/RemoteDesktop".to_owned(),
        };
        let made = pointer.call(NAME, "CreateSession", None);
        pointer.session = made.child_value(0).str().unwrap().to_owned();
        pointer.tell("Start", None);
        pointer
    }

    fn call(&self, interface: &str, what: &str, words: Option<&Variant>) -> Variant {
        let flags = gio::DBusCallFlags::NONE;
        let none = gio::Cancellable::NONE;
        self.bus
            .call_sync(
                Some(NAME),
                &self.session,
                interface,
                what,
                words,
                None,
                flags,
                5000,
                none,
            )
            .unwrap()
    }

    fn tell(&self, what: &str, words: Option<&Variant>) {
        self.call(&format!("{NAME}.Session"), what, words);
    }

    /// Goes to this point of the screen, in steps as a hand does.
    pub fn go(&self, stage: &Stage, x: f64, y: f64) {
        let by = |x: f64, y: f64| {
            self.tell("NotifyPointerMotionRelative", Some(&(x, y).to_variant()));
            stage.settle();
        };
        // The corner is the only place that is known.
        by(-5000.0, -5000.0);
        by(x, y);
    }

    /// Moves on by so much, in steps.
    pub fn pull(&self, stage: &Stage, x: f64, y: f64) {
        for _ in 0..10 {
            let step = (x / 10.0, y / 10.0).to_variant();
            self.tell("NotifyPointerMotionRelative", Some(&step));
            stage.settle();
        }
    }

    /// Presses twice, as fast as a hand does.
    pub fn press_twice(&self, stage: &Stage) {
        for is_down in [true, false, true, false] {
            self.tell("NotifyPointerButton", Some(&(LEFT, is_down).to_variant()));
        }
        stage.settle();
    }

    pub fn press(&self, stage: &Stage, is_down: bool) {
        self.tell("NotifyPointerButton", Some(&(LEFT, is_down).to_variant()));
        stage.settle();
    }
}
