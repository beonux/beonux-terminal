// SPDX-License-Identifier: GPL-3.0-or-later
//! What a person changes in the list: the name of a session, and the order.

use std::rc::Rc;

use gtk::gdk;
use gtk::prelude::*;

use super::Window;
use crate::list::{moved, neighbour, Entry};
use crate::tab::Tab;

impl Window {
    pub(super) fn add_order(self: &Rc<Self>) {
        self.add("rename", |window| window.ask_name());
        for (name, is_up) in [("session-up", true), ("session-down", false)] {
            self.add(name, move |window| {
                let own = window.tab().map(|tab| tab.number);
                let onto = own.and_then(|own| neighbour(&window.entries(), own, is_up));
                own.zip(onto)
                    .inspect(|(own, onto)| window.move_session(*own, *onto));
            });
        }
    }

    fn entries(&self) -> Vec<Entry> {
        self.tabs.borrow().iter().map(Tab::entry).collect()
    }

    /// Opens the field for the name of the session in use, and the list for it.
    fn ask_name(&self) {
        let Some(tab) = self.tab() else { return };
        self.open_list();
        tab.ask_name();
    }

    /// Hears when a name is given, and when a line is dragged to another one.
    pub(super) fn connect_order(self: &Rc<Self>, tab: &Tab) {
        let (weak, number) = (Rc::downgrade(self), tab.number);
        tab.naming.connect(move |by_key| {
            let Some(window) = weak.upgrade() else { return };
            let tabs = window.tabs();
            let Some(tab) = tabs.iter().find(|tab| tab.number == number) else {
                return;
            };
            tab.show_name();
            window.rename(tab);
            window.program.keep_soon();
            if by_key {
                window.leave_list();
            }
        });
        let weak = Rc::downgrade(self);
        tab.connect_rename(move || {
            weak.upgrade().inspect(|window| window.ask_name());
        });
        tab.head.add_controller(self.target(tab.number));
        tab.lead(source(tab));
    }

    /// Takes a line that is let go over this one.
    fn target(self: &Rc<Self>, onto: u32) -> gtk::DropTarget {
        let target = gtk::DropTarget::new(u32::static_type(), gdk::DragAction::MOVE);
        let weak = Rc::downgrade(self);
        target.connect_drop(move |_, value, _, _| {
            let window = weak.upgrade();
            let number = value.get::<u32>().ok();
            let known = window.zip(number);
            known.is_some_and(|(window, number)| {
                let is_own = window.place(number).is_some();
                if is_own {
                    window.move_session(number, onto);
                }
                is_own
            })
        });
        target
    }

    /// Brings a session to the place of another one.
    pub fn move_session(&self, number: u32, onto: u32) {
        let order = moved(&self.entries(), number, onto);
        let seen = self.tab().map(|tab| tab.number);
        let place = |tab: &Tab| order.iter().position(|number| *number == tab.number);
        self.tabs.borrow_mut().sort_by_key(place);
        let seen = seen.and_then(|seen| self.place(seen));
        seen.inspect(|seen| self.seen.set(*seen));
        self.show_list();
        self.program.keep_soon();
    }
}

/// Lets a pointer take this line along, and a finger that rests on it first.
fn source(tab: &Tab) -> gtk::DragSource {
    let source = gtk::DragSource::builder()
        .actions(gdk::DragAction::MOVE)
        .content(&gdk::ContentProvider::for_value(&tab.number.to_value()))
        // The button below it would keep the press for itself.
        .propagation_phase(gtk::PropagationPhase::Capture)
        .build();
    let head = tab.head.downgrade();
    source.connect_drag_begin(move |source, _| {
        head.upgrade().inspect(|head: &gtk::Box| {
            let picture = gtk::WidgetPaintable::new(Some(head));
            source.set_icon(Some(&picture.current_image()), 21, 21);
        });
    });
    source
}
