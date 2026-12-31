// SPDX-License-Identifier: MIT OR Apache-2.0
//! The bar of a window: the "b" with its menu, and the place for the tabs.

use beonux_look::{button, menu};
use gtk::prelude::*;

use crate::program::SHORTCUTS;
use crate::texts::say;

/// The bar at the top. The tabs stay in its left half, because Beonux has a control in the middle
/// of the upper edge of every window.
pub fn head(menu: &gtk::MenuButton, tabs: &gtk::Box, has_buttons: bool) -> gtk::WindowHandle {
    let half = |align| gtk::Box::builder().hexpand(true).halign(align).build();
    let (left, right) = (half(gtk::Align::Fill), half(gtk::Align::End));
    left.append(menu);
    let scroller = gtk::ScrolledWindow::builder()
        .child(tabs)
        .vscrollbar_policy(gtk::PolicyType::Never)
        .hscrollbar_policy(gtk::PolicyType::External)
        .propagate_natural_width(true)
        .build();
    left.append(&scroller);
    let more = button::round("list-add-symbolic", &say("New tab"));
    more.set_action_name(Some("win.new-tab"));
    left.append(&more);
    if has_buttons {
        right.append(&gtk::WindowControls::new(gtk::PackType::End));
    }
    let bar = gtk::Box::builder()
        .homogeneous(true)
        .css_classes(["bar"])
        .build();
    bar.append(&left);
    bar.append(&right);
    gtk::WindowHandle::builder().child(&bar).build()
}

/// The menu of the window, behind the "b", with the keys for each line.
pub fn main_menu() -> gtk::MenuButton {
    let lines = [
        ("tab-new-symbolic", "New tab", "win.new-tab"),
        ("window-new-symbolic", "New window", "app.new-window"),
        ("view-dual-symbolic", "Shell beside", "win.shell-beside"),
        ("view-paged-symbolic", "Shell below", "win.shell-below"),
        ("edit-find-symbolic", "Find", "win.find"),
        ("zoom-in-symbolic", "Larger text", "win.larger"),
        ("zoom-out-symbolic", "Smaller text", "win.smaller"),
    ];
    let texts = lines.map(|(_, name, action)| {
        let keys = SHORTCUTS.iter().find(|(own, _, _)| *own == action);
        (say(name), keys.map_or("", |(_, _, shown)| shown))
    });
    let lines: Vec<menu::Line<'_>> = lines
        .iter()
        .zip(&texts)
        .map(|(&(symbol, _, action), (name, keys))| menu::Line {
            symbol,
            name,
            keys,
            action,
        })
        .collect();
    menu::of(&say("Menu"), &lines)
}
