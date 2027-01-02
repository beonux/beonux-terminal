// SPDX-License-Identifier: GPL-3.0-or-later
//! Several programs in one tab, and how each of them opens and closes.

use std::rc::Rc;

use beonux_look::button::Weight;
use gtk::prelude::*;
use gtk::Orientation;

use super::Window;
use crate::pane::Pane;
use crate::panes::Way;
use crate::question::Question;
use crate::start::Start;
use crate::tab::Tab;
use crate::texts::say;
use crate::view::View;

/// The ways, with the names of their actions.
const WAYS: [(Way, &str, &str); 4] = [
    (Way::Left, "go-left", "border-left"),
    (Way::Right, "go-right", "border-right"),
    (Way::Up, "go-up", "border-up"),
    (Way::Down, "go-down", "border-down"),
];

impl Window {
    pub(super) fn add_shared(self: &Rc<Self>) {
        self.add("shell-beside", |window| {
            window.divide(Orientation::Horizontal)
        });
        self.add("shell-below", |window| window.divide(Orientation::Vertical));
        self.add("one-or-all", |window| {
            window.tab().inspect(|tab| {
                tab.show_one_or_all();
                window.show(tab);
            });
        });
        for (way, go, border) in WAYS {
            self.add(go, move |window| window.go(way));
            self.add(border, move |window| {
                window.tab().inspect(|tab| tab.move_border(way));
            });
        }
    }

    /// Something that runs this program, with the colours and letters of this window.
    pub(super) fn pane(&self, start: Start) -> Pane {
        Pane::new(start, self.program.palette.get(), &self.settings())
    }

    /// Finds the tab of the program each time, because its place changes when others close.
    pub(super) fn connect_pane(self: &Rc<Self>, pane: &Pane) {
        let (weak, view) = (Rc::downgrade(self), pane.view.downgrade());
        pane.connect(move |notice| {
            if let Some((window, view)) = weak.upgrade().zip(view.upgrade()) {
                window
                    .tab_of(&view)
                    .inspect(|tab| window.hear(tab, &view, notice));
            }
        });
    }

    /// The program that has the keyboard is the one in use, whoever gave it the keyboard.
    pub(super) fn follow_keyboard(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        self.window.connect_focus_widget_notify(move |window| {
            let focus = GtkWindowExt::focus(window);
            let own = weak.upgrade();
            if let Some((focus, own)) = focus.zip(own) {
                own.tab().inspect(|tab| own.enter(tab, &focus));
            }
        });
    }

    fn enter(&self, tab: &Tab, focus: &gtk::Widget) {
        let panes = tab.panes();
        let mut others = panes.iter().filter(|pane| pane.view != tab.view());
        if let Some(pane) = others.find(|pane| focus.is_ancestor(&pane.page)) {
            tab.enter(&pane.view);
            self.rename(tab);
            tab.show_sign();
        }
    }

    /// Opens another shell in this tab, in the same folder.
    fn divide(self: &Rc<Self>, along: Orientation) {
        let Some(tab) = self.tab() else { return };
        let pane = self.pane(self.program.shell(tab.view().folder()));
        self.connect_pane(&pane);
        if !tab.divide(along, pane) {
            WidgetExt::display(&self.window).beep();
        }
        self.show(&tab);
    }

    fn go(&self, way: Way) {
        let Some(tab) = self.tab() else { return };
        if let Some(next) = tab.next(way) {
            tab.show_all();
            tab.enter(&next);
        }
        self.show(&tab);
    }

    /// Shows what has changed in the tab that is seen.
    pub(super) fn show(&self, tab: &Tab) {
        self.rename(tab);
        tab.show_sign();
        tab.view().grab_focus();
        self.see();
    }

    /// Every program of the window.
    pub(super) fn views(&self) -> Vec<View> {
        let tabs = self.tabs.borrow();
        let panes = tabs.iter().flat_map(Tab::panes);
        panes.map(|pane| pane.view).collect()
    }

    /// Closes a program, its tab with the last one, and the window with the last tab.
    pub(super) fn close(self: &Rc<Self>, view: &View) {
        let Some(tab) = self.tab_of(view) else { return };
        if tab.take_out(view) {
            self.renew(&tab);
        } else if let Some(at) = self.place(tab.number) {
            self.close_tab(at);
        }
    }

    fn tab_of(&self, view: &View) -> Option<Tab> {
        self.tabs.borrow().iter().find(|tab| tab.has(view)).cloned()
    }

    /// Shows a tab that has lost a program, if it is the one that is seen.
    fn renew(&self, tab: &Tab) {
        if self.tab().is_some_and(|seen| seen.number == tab.number) {
            return self.show(tab);
        }
        self.rename(tab);
        tab.show_sign();
    }

    pub(super) fn ask_to_close_tab(self: &Rc<Self>, at: usize) {
        let tab = self.tabs.borrow().get(at).cloned();
        let views = |tab: Tab| tab.panes().into_iter().map(|pane| pane.view).collect();
        if let Some(views) = tab.map(views) {
            self.ask_to_close(views);
        }
    }

    /// Closes these programs, after a question if a command still runs in one of them.
    pub(super) fn ask_to_close(self: &Rc<Self>, views: Vec<View>) {
        if !views.iter().any(View::is_busy) {
            self.close_all(&views);
            return;
        }
        let question = Question {
            text: &say("A command is still running."),
            detail: &say("It stops if you close it."),
            other: Some((&say("Close"), Weight::Danger)),
            main: &say("Keep it open"),
        };
        let weak = Rc::downgrade(self);
        question.ask(&self.window, move |is_taken| {
            let Some(window) = weak.upgrade() else { return };
            if is_taken {
                window.close_all(&views);
            } else {
                window.tab().inspect(|tab| tab.view().focus_soon());
            }
        });
    }

    fn close_all(self: &Rc<Self>, views: &[View]) {
        if self.views().iter().all(|view| views.contains(view)) {
            self.may_close.set(true);
            self.window.close();
            return;
        }
        views.iter().for_each(|view| self.close(view));
    }
}
