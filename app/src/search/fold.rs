// SPDX-License-Identifier: MIT OR Apache-2.0
//! Where the parts of the search go: on one line, or on two in a narrow shell.

use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{Allocation, Orientation, Widget};

/// The entry has at least this width on one line with all buttons, a golden step.
const ENTRY: i32 = 89;

mod inner {
    use super::*;

    #[derive(Debug, Default)]
    pub struct Imp;

    #[glib::object_subclass]
    impl ObjectSubclass for Imp {
        const NAME: &'static str = "BeonuxTerminalFold";
        type Type = super::Fold;
        type ParentType = gtk::LayoutManager;
    }

    impl ObjectImpl for Imp {}

    impl LayoutManagerImpl for Imp {
        fn request_mode(&self, _: &Widget) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, bar: &Widget, way: Orientation, size: i32) -> (i32, i32, i32, i32) {
            let parts = Parts::of(bar);
            if way == Orientation::Horizontal {
                return (parts.least(), parts.usual(), -1, -1);
            }
            let lines = if size >= 0 && parts.is_folded(size) {
                2
            } else {
                1
            };
            let height = lines * parts.line();
            (height, height, -1, -1)
        }

        fn allocate(&self, bar: &Widget, width: i32, _: i32, _: i32) {
            Parts::of(bar).place(width);
        }
    }
}

glib::wrapper! {
    /// Puts the last button beside the entry, and those between them below it when there is no room.
    pub struct Fold(ObjectSubclass<inner::Imp>) @extends gtk::LayoutManager;
}

impl Default for Fold {
    fn default() -> Self {
        glib::Object::new()
    }
}

/// The entry, the buttons that go below it in a narrow shell, and the last button.
struct Parts {
    entry: Option<Widget>,
    between: Vec<Widget>,
    last: Option<Widget>,
}

impl Parts {
    fn of(bar: &Widget) -> Self {
        let mut all = std::iter::successors(bar.first_child(), WidgetExt::next_sibling);
        let entry = all.next();
        let mut between: Vec<Widget> = all.collect();
        let last = between.pop();
        Self {
            entry,
            between,
            last,
        }
    }

    fn entry(&self) -> (i32, i32) {
        let size = |entry: &Widget| entry.measure(Orientation::Horizontal, -1);
        self.entry.as_ref().map_or((0, 0), |entry| {
            let (least, usual, ..) = size(entry);
            (least, usual)
        })
    }

    fn last(&self) -> i32 {
        self.last.as_ref().map_or(0, usual)
    }

    fn between(&self) -> i32 {
        self.between.iter().map(usual).sum()
    }

    /// The width on two lines.
    fn least(&self) -> i32 {
        (self.entry().0 + self.last()).max(self.between())
    }

    /// The width on one line.
    fn usual(&self) -> i32 {
        self.entry().1 + self.between() + self.last()
    }

    fn is_folded(&self, width: i32) -> bool {
        width < ENTRY.max(self.entry().0) + self.between() + self.last()
    }

    /// The height of a line.
    fn line(&self) -> i32 {
        let all = self.entry.iter().chain(&self.between).chain(&self.last);
        let heights = all.map(|part| part.measure(Orientation::Vertical, -1).1);
        heights.max().unwrap_or(0)
    }

    fn place(&self, width: i32) {
        let (line, first) = (self.line(), width - self.last());
        let put = |part: &Widget, x, y, width| {
            part.size_allocate(&Allocation::new(x, y, width, line), -1);
        };
        // The buttons end at the right, below the last one or before it.
        let is_folded = self.is_folded(width);
        let (end, y) = if is_folded { (width, line) } else { (first, 0) };
        let mut x = end - self.between();
        let entry = if is_folded { first } else { x };
        self.entry.iter().for_each(|part| put(part, 0, 0, entry));
        for part in &self.between {
            put(part, x, y, usual(part));
            x += usual(part);
        }
        let last = self.last.iter();
        last.for_each(|part| put(part, first, 0, usual(part)));
    }
}

fn usual(part: &Widget) -> i32 {
    part.measure(Orientation::Horizontal, -1).1
}
