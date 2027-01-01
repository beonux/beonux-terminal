// SPDX-License-Identifier: MIT OR Apache-2.0
//! Where the list of sessions lies: beside the shells, over them in a narrow window, or nowhere.

use std::cell::Cell;
use std::rc::Rc;

use gtk::gdk::Key;
use gtk::glib;
use gtk::prelude::*;

use super::Window;
use crate::bar::{self, Bar};
use crate::list::{self, List};
use crate::sign::Sign;
use crate::tab::Tab;
use crate::texts::say;

/// What is round the shells.
#[derive(Debug)]
pub struct Sides {
    pub(super) list: List,
    pub(super) bar: Bar,
    /// The bar and the shells. It begins where the list beside it ends.
    shells: gtk::Box,
    /// Lies over the shells while the list does. A press on it takes the list away.
    veil: gtk::Button,
    /// Whether a person wants the list beside the shells, once they have said so.
    wish: Cell<Option<bool>>,
    /// The list lies over the shells of a narrow window.
    is_over: Cell<bool>,
    has_buttons: bool,
}

/// Where the list is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Nowhere,
    Beside,
    Over,
}

/// Whether a list has room beside the shells. A window that has no size yet gets the usual one.
const fn is_wide(width: i32) -> bool {
    width == 0 || width >= list::BESIDE
}

/// Where the list belongs in a window of this width with so many sessions.
fn place(width: i32, count: usize, wish: Option<bool>, is_over: bool) -> Place {
    let is_wide = is_wide(width);
    if is_wide && wish.unwrap_or(count > 1) {
        Place::Beside
    } else if !is_wide && is_over {
        Place::Over
    } else {
        Place::Nowhere
    }
}

impl Sides {
    /// The sides of this window, with its shells between them.
    pub(super) fn new(
        window: &gtk::ApplicationWindow,
        stack: &gtk::Stack,
        has_buttons: bool,
    ) -> Self {
        let list = List::new(&bar::main_menu());
        let bar = Bar::new(&bar::main_menu(), has_buttons);
        let shells = gtk::Box::new(gtk::Orientation::Vertical, 0);
        stack.set_vexpand(true);
        shells.append(&bar.whole);
        shells.append(stack);
        let veil = gtk::Button::builder()
            .css_classes(["veil"])
            .visible(false)
            .focusable(false)
            .action_name("win.list")
            .build();
        veil.update_property(&[gtk::accessible::Property::Label(&say("Close"))]);
        let all = gtk::Overlay::builder()
            .child(&shells)
            .css_classes(["whole"])
            .build();
        all.add_overlay(&veil);
        all.add_overlay(&list.whole);
        window.set_child(Some(&all));
        // GTK would draw a bar of its own.
        window.set_titlebar(Some(&gtk::Box::builder().visible(false).build()));
        Self {
            list,
            bar,
            shells,
            veil,
            wish: Cell::new(None),
            is_over: Cell::new(false),
            has_buttons,
        }
    }

    /// The menus in the bar and in the list.
    pub(super) fn menus(&self) -> Vec<gtk::MenuButton> {
        let mut waiting: Vec<gtk::Widget> = vec![
            self.list.whole.clone().upcast(),
            self.bar.whole.clone().upcast(),
        ];
        let mut menus = Vec::new();
        while let Some(widget) = waiting.pop() {
            match widget.downcast::<gtk::MenuButton>() {
                Ok(menu) => menus.push(menu),
                Err(widget) => {
                    let first = widget.first_child();
                    waiting.extend(std::iter::successors(first, WidgetExt::next_sibling));
                }
            }
        }
        menus
    }

    /// The height of the bar, before there is a window.
    pub(super) fn height(&self) -> i32 {
        self.bar.whole.measure(gtk::Orientation::Vertical, -1).1
    }

    fn place(&self, width: i32, count: usize) -> Place {
        place(width, count, self.wish.get(), self.is_over.get())
    }

    /// Puts the list where it belongs. Nothing moves slowly, so a program hears of one new size.
    fn lay_out(&self, width: i32, tabs: &[Tab]) {
        let place = self.place(width, tabs.len());
        let has_list = place == Place::Beside;
        let (whole, start) = (&self.list.whole, if has_list { list::WIDTH } else { 0 });
        whole.set_visible(place != Place::Nowhere);
        self.list.acts.set_visible(has_list);
        self.veil.set_visible(place == Place::Over);
        if self.shells.margin_start() != start {
            self.shells.set_margin_start(start);
        }
        for (class, is_so) in [("beside", has_list), ("over", place == Place::Over)] {
            if is_so {
                whole.add_css_class(class);
                self.shells.add_css_class(class);
            } else {
                whole.remove_css_class(class);
                self.shells.remove_css_class(class);
            }
        }
        self.bar.fit(has_list, tabs.len() > 1, self.has_buttons);
        tabs.iter().for_each(|tab| tab.show_heads(has_list));
    }
}

impl Window {
    pub(super) fn add_list(self: &Rc<Self>) {
        self.add("list", |window| window.turn_list());
        let weak = Rc::downgrade(self);
        let keys = gtk::EventControllerKey::new();
        keys.connect_key_pressed(move |_, key, _, _| {
            let window = weak.upgrade().filter(|_| key == Key::Escape);
            window.map_or(glib::Propagation::Proceed, |window| {
                window.leave_list();
                glib::Propagation::Stop
            })
        });
        self.sides.list.whole.add_controller(keys);
    }

    /// Shows the list, or takes it away.
    fn turn_list(&self) {
        let (width, sides) = (self.window.width(), &self.sides);
        let is_shown = sides.place(width, self.count()) != Place::Nowhere;
        if is_wide(width) {
            sides.wish.set(Some(!is_shown));
        } else {
            sides.is_over.set(!is_shown);
        }
        self.show_list();
        if is_shown {
            self.leave_list();
        } else {
            self.tab().inspect(|tab| {
                tab.head.child_focus(gtk::DirectionType::TabForward);
            });
        }
    }

    /// Shows the list if it is not there, also for a single session.
    pub(super) fn open_list(&self) {
        let sides = &self.sides;
        if sides.place(self.window.width(), self.count()) == Place::Nowhere {
            self.turn_list();
        }
    }

    /// Gives the keyboard back to the shell, and takes away a list that lies over it.
    pub(super) fn leave_list(&self) {
        self.hide_over();
        self.tab().inspect(|tab| tab.view().focus_soon());
    }

    /// Takes away a list that lies over the shells.
    pub(super) fn hide_over(&self) {
        self.sides.is_over.set(false);
        self.show_list();
    }

    /// Shows the sessions as they are now, and the list where it belongs.
    pub(super) fn show_list(&self) {
        let tabs = self.tabs.borrow();
        self.sides.list.show(&tabs);
        self.sides.lay_out(self.window.width(), &tabs);
        let seen = self.seen.get();
        let others = tabs.iter().enumerate().filter(|(at, _)| *at != seen);
        let loudest = others.map(|(_, tab)| tab.sign()).max();
        let loudest = loudest.filter(|sign| *sign >= Sign::News);
        let meaning = loudest.map_or_else(String::new, Sign::meaning);
        self.sides.bar.mark(&meaning);
        if let Some(tab) = tabs.get(seen) {
            self.name_in_bar(tab);
        }
    }

    /// Says in the bar what the cards do not say themselves.
    fn name_in_bar(&self, tab: &Tab) {
        let bar = &self.sides.bar;
        if tab.panes().len() > 1 {
            return bar.say(&tab.project(), "");
        }
        let pane = tab.pane();
        let title = self.window.title().unwrap_or_default();
        // A shell at its question is named after its folder already.
        let has_title = pane.view.told_title().is_some();
        let place = if has_title {
            pane.place()
        } else {
            String::new()
        };
        bar.say(&title, &place);
    }

    /// The numbers of the sessions, from above.
    #[must_use]
    pub fn order(&self) -> Vec<u32> {
        self.sides.list.order()
    }

    /// The line of this session in the list.
    #[must_use]
    pub fn line(&self, number: u32) -> Option<gtk::Widget> {
        let at = self.place(number)?;
        Some(self.tabs.borrow()[at].head.clone().upcast())
    }

    /// Rolls the list until the session in use is seen, once it has its place.
    pub(super) fn uncover(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        glib::idle_add_local_once(move || {
            let window = weak.upgrade();
            let tab = window.as_ref().and_then(|window| window.tab());
            window
                .zip(tab)
                .inspect(|(window, tab)| window.sides.list.uncover(tab));
        });
    }

    /// The next session in the order of the list, or the one before.
    pub(super) fn step(self: &Rc<Self>, by: isize) {
        let order = self.order();
        let seen = self.tab().map(|tab| tab.number);
        let Some(at) = order.iter().position(|number| Some(*number) == seen) else {
            return;
        };
        let next = (at.cast_signed() + by).rem_euclid(order.len().cast_signed());
        let next = self.place(order[next.cast_unsigned()]);
        next.inspect(|next| self.choose(*next));
    }

    /// The size that a shell has in a new window.
    pub(super) fn first_size(&self, width: i32, height: i32) -> (i32, i32) {
        let edge = super::EDGE;
        (width - 2 * edge, height - self.sides.height() - edge - 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_comes_with_the_second_session() {
        assert_eq!(place(987, 1, None, false), Place::Nowhere);
        assert_eq!(place(987, 2, None, false), Place::Beside);
        assert_eq!(
            place(0, 2, None, false),
            Place::Beside,
            "before it has a size"
        );
        assert_eq!(
            place(987, 1, Some(true), false),
            Place::Beside,
            "a person wants it"
        );
        assert_eq!(
            place(987, 9, Some(false), false),
            Place::Nowhere,
            "a person does not"
        );
    }

    #[test]
    fn in_a_narrow_window_it_lies_over_the_shells_only_on_request() {
        assert_eq!(place(609, 9, None, false), Place::Nowhere);
        assert_eq!(place(609, 9, Some(true), false), Place::Nowhere);
        assert_eq!(place(609, 9, None, true), Place::Over);
        assert_eq!(place(610, 9, None, true), Place::Beside);
    }
}
