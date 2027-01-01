// SPDX-License-Identifier: MIT OR Apache-2.0
//! The list of sessions at the left: those that need a person first, then the projects.

use std::cell::RefCell;

use gtk::prelude::*;

use crate::bar;
use crate::tab::Tab;
use crate::texts::say;

/// Its width, a golden step.
pub const WIDTH: i32 = 233;
/// From this width of the window on it stands beside the shells. Before, it lies over them.
pub const BESIDE: i32 = 610;

/// What the list has to know of a session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The number of its tab.
    pub number: u32,
    /// The project that it works in.
    pub project: String,
    /// Whether it cannot go on without a person.
    pub needs: bool,
}

/// A heading with the sessions under it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    /// The project. Without one these are the sessions that need a person.
    pub project: Option<String>,
    /// The numbers of the tabs.
    pub tabs: Vec<u32>,
}

/// The order of the list. A project keeps its place while its sessions go to the top and come back.
#[must_use]
pub fn arranged(entries: &[Entry]) -> Vec<Group> {
    let needs = entries.iter().filter(|entry| entry.needs);
    let mut groups = vec![Group {
        project: None,
        tabs: needs.map(|entry| entry.number).collect(),
    }];
    for entry in entries {
        let project = Some(entry.project.clone());
        let at = groups.iter().position(|group| group.project == project);
        let at = at.unwrap_or_else(|| {
            let tabs = Vec::new();
            groups.push(Group { project, tabs });
            groups.len() - 1
        });
        if !entry.needs {
            groups[at].tabs.push(entry.number);
        }
    }
    groups.retain(|group| !group.tabs.is_empty());
    groups
}

/// The session above this one, or below it, while nobody is at the top for being waited for.
#[must_use]
pub fn neighbour(entries: &[Entry], number: u32, is_up: bool) -> Option<u32> {
    let calm = |entry: &Entry| Entry {
        needs: false,
        ..entry.clone()
    };
    let entries: Vec<Entry> = entries.iter().map(calm).collect();
    let groups = arranged(&entries);
    let order: Vec<u32> = groups.into_iter().flat_map(|group| group.tabs).collect();
    let at = order.iter().position(|other| *other == number)?;
    let next = if is_up { at.checked_sub(1)? } else { at + 1 };
    order.get(next).copied()
}

/// The order of the tabs once `number` was brought to the place of `onto`. In its own project it is
/// only this session that moves. Over another project all of its own one moves, because a session
/// cannot leave its folder.
#[must_use]
pub fn moved(entries: &[Entry], number: u32, onto: u32) -> Vec<u32> {
    let of = |number| entries.iter().find(|entry| entry.number == number);
    let known = of(number).zip(of(onto)).filter(|_| number != onto);
    let parts = known.map(|(own, other)| (part(entries, own, other), part(entries, other, own)));
    let (moving, aim) = parts.unwrap_or_default();
    let beside = beside(&moving, &aim);
    let mut order: Vec<usize> = (0..entries.len()).collect();
    order.sort_by_key(|at| {
        if moving.contains(at) {
            beside
        } else {
            (*at, 0)
        }
    });
    order.iter().map(|at| entries[*at].number).collect()
}

/// Down it goes behind the last one there, and up before the first.
fn beside(moving: &[usize], aim: &[usize]) -> (usize, i8) {
    let is_down = moving.first() < aim.first();
    let (at, side) = if is_down {
        (aim.last(), 1)
    } else {
        (aim.first(), -1)
    };
    (at.copied().unwrap_or(0), side)
}

/// The places of what moves as one with this session, seen from another: itself, or its project.
fn part(entries: &[Entry], own: &Entry, other: &Entry) -> Vec<usize> {
    let is_same = own.project == other.project;
    let is_part = |entry: &Entry| {
        let is_own = entry.number == own.number;
        is_own || (!is_same && entry.project == own.project)
    };
    let parts = entries.iter().enumerate();
    let parts = parts.filter(|(_, entry)| is_part(entry));
    parts.map(|(at, _)| at).collect()
}

/// The list as it is drawn.
#[derive(Debug)]
pub struct List {
    /// All of it.
    pub whole: gtk::Box,
    /// The buttons over it. In a narrow window they would lie under the handle of the desktop.
    pub acts: gtk::Box,
    lines: gtk::Box,
    roll: gtk::ScrolledWindow,
    shown: RefCell<Vec<Group>>,
}

impl List {
    /// An empty list, with this menu at its top.
    #[must_use]
    pub fn new(menu: &gtk::MenuButton) -> Self {
        let lines = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .accessible_role(gtk::AccessibleRole::List)
            .build();
        lines.update_property(&[gtk::accessible::Property::Label(&say("Sessions"))]);
        let roll = gtk::ScrolledWindow::builder()
            .child(&lines)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            // The keys go to its lines, and it follows them.
            .focusable(false)
            .build();
        let whole = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .width_request(WIDTH)
            .hexpand(false)
            .halign(gtk::Align::Start)
            .css_classes(["list"])
            .visible(false)
            .build();
        let (top, acts) = bar::top(menu);
        whole.append(&top);
        whole.append(&roll);
        Self {
            whole,
            acts,
            lines,
            roll,
            shown: RefCell::default(),
        }
    }

    /// The numbers of the tabs, from above.
    #[must_use]
    pub fn order(&self) -> Vec<u32> {
        let shown = self.shown.borrow();
        shown.iter().flat_map(|group| group.tabs.clone()).collect()
    }

    /// Shows these tabs in their order. Nothing is drawn anew if it is the same as before.
    pub fn show(&self, tabs: &[Tab]) {
        let entries: Vec<Entry> = tabs.iter().map(Tab::entry).collect();
        let groups = arranged(&entries);
        // No line moves away under a name that a person writes.
        let is_named = tabs.iter().any(|tab| tab.naming.is_open());
        if is_named || *self.shown.borrow() == groups {
            return;
        }
        self.draw(&groups, tabs);
        self.shown.replace(groups);
    }

    fn draw(&self, groups: &[Group], tabs: &[Tab]) {
        // Who walks through the list with the keys stays at the line where they are.
        let walked = tabs.iter().find_map(|tab| tab.head.focus_child());
        while let Some(line) = self.lines.first_child() {
            self.lines.remove(&line);
        }
        for group in groups {
            self.lines.append(&heading(group));
            let of = |number: &u32| tabs.iter().find(|tab| tab.number == *number);
            for tab in group.tabs.iter().filter_map(of) {
                tab.show_project(group.project.is_none());
                self.lines.append(&tab.head);
            }
        }
        walked.inspect(|button| {
            button.grab_focus();
        });
    }

    /// Takes a tab out that is closed.
    pub fn forget(&self, tab: &Tab) {
        if tab.head.parent().is_some() {
            self.lines.remove(&tab.head);
        }
    }

    /// Rolls until this tab is seen.
    pub fn uncover(&self, tab: &Tab) {
        if let Some(place) = tab.head.compute_bounds(&self.lines) {
            let (top, height) = (f64::from(place.y()), f64::from(place.height()));
            self.roll.vadjustment().clamp_page(top, top + height);
        }
    }
}

/// The name of a group, and how many sessions it has.
fn heading(group: &Group) -> gtk::Box {
    let name = gtk::Label::builder()
        .label(group.project.clone().unwrap_or_else(|| say("Needs you")))
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .build();
    let count = gtk::Label::builder()
        .label(group.tabs.len().to_string())
        .css_classes(["count"])
        .build();
    let class = if group.project.is_none() {
        "needed"
    } else {
        "project"
    };
    let line = gtk::Box::builder()
        .css_classes(["group", class])
        .accessible_role(gtk::AccessibleRole::ListItem)
        .build();
    line.append(&name);
    line.append(&count);
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(number: u32, project: &str, needs: bool) -> Entry {
        let project = project.to_owned();
        Entry {
            number,
            project,
            needs,
        }
    }

    fn group(project: Option<&str>, tabs: &[u32]) -> Group {
        let project = project.map(str::to_owned);
        Group {
            project,
            tabs: tabs.to_vec(),
        }
    }

    #[test]
    fn projects_come_in_the_order_of_their_first_session() {
        let entries = [
            entry(1, "snake", false),
            entry(2, "site", false),
            entry(3, "snake", false),
        ];
        let wanted = [group(Some("snake"), &[1, 3]), group(Some("site"), &[2])];
        assert_eq!(arranged(&entries), wanted);
        assert_eq!(arranged(&[]), []);
    }

    #[test]
    fn a_session_moves_in_its_project_and_a_project_as_a_whole() {
        let entries = [
            entry(1, "snake", false),
            entry(2, "site", false),
            entry(3, "snake", true),
            entry(4, "snake", false),
        ];
        assert_eq!(moved(&entries, 1, 4), [2, 3, 4, 1]);
        assert_eq!(moved(&entries, 4, 1), [4, 1, 2, 3]);
        assert_eq!(moved(&entries, 2, 1), [2, 1, 3, 4]);
        assert_eq!(moved(&entries, 3, 2), [2, 1, 3, 4]);
        assert_eq!(moved(&entries, 3, 3), [1, 2, 3, 4], "its own place");
        assert_eq!(moved(&entries, 9, 1), [1, 2, 3, 4], "it is closed already");
    }

    #[test]
    fn the_neighbour_is_the_line_above_or_below() {
        let entries = [
            entry(1, "snake", false),
            entry(2, "site", false),
            entry(3, "snake", true),
        ];
        assert_eq!(neighbour(&entries, 1, false), Some(3));
        assert_eq!(neighbour(&entries, 3, false), Some(2));
        assert_eq!(neighbour(&entries, 3, true), Some(1));
        assert_eq!(neighbour(&entries, 1, true), None);
        assert_eq!(neighbour(&entries, 2, false), None);
        assert_eq!(neighbour(&entries, 9, true), None);
    }

    #[test]
    fn who_needs_a_person_stands_first_and_only_there() {
        let entries = [
            entry(1, "snake", true),
            entry(2, "site", false),
            entry(3, "snake", false),
        ];
        let wanted = [
            group(None, &[1]),
            group(Some("snake"), &[3]),
            group(Some("site"), &[2]),
        ];
        assert_eq!(arranged(&entries), wanted);
        // A project without other sessions has no heading.
        assert_eq!(arranged(&entries[..1]), [group(None, &[1])]);
    }
}
