// SPDX-License-Identifier: MIT OR Apache-2.0
//! How the programs of a tab share its place. Each division is a `gtk::Paned`, so a mouse, a finger
//! and a screen reader find a border that they know.

use std::cell::Cell;

use beonux_terminal::places::{Divided, Place, Shell};
use gtk::graphene::Rect;
use gtk::prelude::*;
use gtk::Orientation;

/// No border comes closer to the edge than this, so no program is lost behind it.
const LEAST: i32 = 89;
/// The ground between two cards, as in the style sheet.
const GAP: i32 = 5;
/// How far a key moves a border.
const STEP: i32 = 34;

/// Where to go from a program.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Way {
    /// To the left.
    Left,
    /// To the right.
    Right,
    /// Up.
    Up,
    /// Down.
    Down,
}

impl Way {
    const fn along(self) -> Orientation {
        match self {
            Self::Left | Self::Right => Orientation::Horizontal,
            Self::Up | Self::Down => Orientation::Vertical,
        }
    }

    const fn is_back(self) -> bool {
        matches!(self, Self::Left | Self::Up)
    }

    /// How far `other` lies in this way from `own`, if it lies there and beside it.
    fn distance(self, own: &Rect, other: &Rect) -> Option<f32> {
        let sides = |one: &Rect| match self.along() {
            Orientation::Horizontal => [one.x(), one.width(), one.y(), one.height()],
            _ => [one.y(), one.height(), one.x(), one.width()],
        };
        let ([start, length, across, breadth], [start2, length2, across2, breadth2]) =
            (sides(own), sides(other));
        let gap = if self.is_back() {
            start - (start2 + length2)
        } else {
            start2 - (start + length)
        };
        let is_beside = across2 < across + breadth && across < across2 + breadth2;
        (gap >= 0.0 && is_beside).then_some(gap)
    }
}

/// The next of these places in this way. Of those equally near the first one counts.
#[must_use]
pub fn next(own: &Rect, places: &[Rect], way: Way) -> Option<usize> {
    let near = places.iter().enumerate();
    let near = near.filter_map(|(at, place)| Some((at, way.distance(own, place)?)));
    near.min_by(|(_, one), (_, other)| one.total_cmp(other))
        .map(|(at, _)| at)
}

/// The place of a program in a tab that is one wide and one high, as if each border were in the
/// middle. So it is known before anything is drawn, and also while others are hidden.
#[must_use]
pub fn place(page: &gtk::Widget) -> Rect {
    let whole = Rect::new(0.0, 0.0, 1.0, 1.0);
    borders(page).fold(whole, |place, (paned, inner)| {
        let is_first = paned.start_child().as_ref() == Some(&inner);
        let start = if is_first { 0.0 } else { 0.5 };
        let (x, y, width, height) = (place.x(), place.y(), place.width(), place.height());
        if paned.orientation() == Orientation::Horizontal {
            Rect::new(x / 2.0 + start, y, width / 2.0, height)
        } else {
            Rect::new(x, y / 2.0 + start, width, height / 2.0)
        }
    })
}

/// Puts `new` beside `page` or below it, each on half of `size`. Says whether that is enough.
pub fn divide(page: &gtk::Widget, new: &gtk::Widget, along: Orientation, size: i32) -> bool {
    if size < 2 * LEAST {
        return false;
    }
    let half = (size - GAP) / 2;
    let_go(page);
    let paned = gtk::Paned::builder().orientation(along).build();
    replace(page, paned.upcast_ref());
    paned.set_start_child(Some(page));
    paned.set_end_child(Some(new));
    paned.set_position(half);
    keep_inside(&paned);
    true
}

/// Two places that share one, of which the first has so many thousandths.
#[must_use]
pub fn halves(first: &gtk::Widget, second: &gtk::Widget, is_beside: bool, part: u16) -> gtk::Paned {
    let along = if is_beside {
        Orientation::Horizontal
    } else {
        Orientation::Vertical
    };
    let paned = gtk::Paned::builder().orientation(along).build();
    paned.set_start_child(Some(first));
    paned.set_end_child(Some(second));
    // The size is not known before somebody looks at it. The name keeps the part until then.
    paned.set_widget_name(&part.to_string());
    let has_size = Cell::new(false);
    paned.connect_max_position_notify(move |paned| {
        if !has_size.replace(true) {
            paned.set_position(paned.max_position() * i32::from(part) / 1000);
            keep_inside(paned);
        }
    });
    paned
}

/// How many thousandths the first half has.
fn part(paned: &gtk::Paned) -> u16 {
    let (now, most) = (paned.position(), paned.max_position());
    let named = paned.widget_name().parse().ok();
    // It stays the same through many restarts, though a pixel is more than a thousandth.
    let is_at = |part: &u16| most == i32::MAX || most * i32::from(*part) / 1000 == now;
    named.filter(is_at).unwrap_or_else(|| {
        let part = now.saturating_mul(1000) / most.max(1);
        u16::try_from(part.clamp(0, 1000)).unwrap_or(500)
    })
}

/// The places as they are now. `shell` says what comes back at a page. If nothing does, the other
/// half has the whole place.
pub fn kept(widget: &gtk::Widget, shell: &impl Fn(&gtk::Widget) -> Option<Shell>) -> Option<Place> {
    let Some(paned) = widget.downcast_ref::<gtk::Paned>() else {
        return shell(widget).map(Place::Shell);
    };
    let half = |child: Option<gtk::Widget>| kept(&child?, shell);
    match (half(paned.start_child()), half(paned.end_child())) {
        (Some(first), Some(second)) => Some(Place::Divided(Box::new(Divided {
            is_beside: paned.orientation() == Orientation::Horizontal,
            part: part(paned),
            first,
            second,
        }))),
        (first, second) => first.or(second),
    }
}

/// Lets no border come too close to the edge.
fn keep_inside(paned: &gtk::Paned) {
    paned.connect_position_notify(|paned| {
        let most = paned.max_position();
        let now = paned.position();
        let kept = now.clamp(LEAST, (most - LEAST).max(LEAST));
        if kept != now && most > 2 * LEAST {
            paned.set_position(kept);
        }
    });
}

/// Takes a program out, and gives its place to those beside it.
pub fn take_out(page: &gtk::Widget) {
    let Some(paned) = page.parent().and_downcast::<gtk::Paned>() else {
        let holder = page.parent().and_downcast::<gtk::Box>();
        holder.inspect(|holder| holder.remove(page));
        return;
    };
    let_go(paned.upcast_ref());
    let other = beside(&paned, page);
    paned.set_start_child(gtk::Widget::NONE);
    paned.set_end_child(gtk::Widget::NONE);
    if let Some(other) = other {
        replace(paned.upcast_ref(), &other);
    }
}

/// Moves the nearest border of this program that can go this way.
pub fn move_border(page: &gtk::Widget, way: Way) {
    let mut above = borders(page).map(|(paned, _)| paned);
    if let Some(paned) = above.find(|paned| paned.orientation() == way.along()) {
        let by = if way.is_back() { -STEP } else { STEP };
        paned.set_position(paned.position() + by);
    }
}

/// Shows this program alone, or all of them again.
pub fn show_others(page: &gtk::Widget, are_seen: bool) {
    for (paned, inner) in borders(page) {
        beside(&paned, &inner).inspect(|other| other.set_visible(are_seen));
    }
}

/// Every border round this program from the nearest on, with what lies on its side of it.
fn borders(page: &gtk::Widget) -> impl Iterator<Item = (gtk::Paned, gtk::Widget)> {
    let inner = std::iter::successors(Some(page.clone()), WidgetExt::parent);
    inner.map_while(|inner| Some((inner.parent().and_downcast()?, inner)))
}

fn beside(paned: &gtk::Paned, page: &gtk::Widget) -> Option<gtk::Widget> {
    let children = [paned.start_child(), paned.end_child()];
    children.into_iter().flatten().find(|child| child != page)
}

/// Takes the keyboard from what is about to move. GTK would look for it in the wrong place.
fn let_go(page: &gtk::Widget) {
    let window = page.root().and_downcast::<gtk::Window>();
    if let Some(window) = window {
        let focus = GtkWindowExt::focus(&window);
        if focus.is_some_and(|focus| focus.is_ancestor(page)) {
            GtkWindowExt::set_focus(&window, gtk::Widget::NONE);
        }
    }
}

/// Puts `new` where `old` was.
fn replace(old: &gtk::Widget, new: &gtk::Widget) {
    let parent = old.parent();
    if let Some(paned) = parent.and_downcast_ref::<gtk::Paned>() {
        let position = paned.position();
        if paned.start_child().as_ref() == Some(old) {
            paned.set_start_child(Some(new));
        } else {
            paned.set_end_child(Some(new));
        }
        paned.set_position(position);
    } else if let Some(page) = parent.and_downcast_ref::<gtk::Box>() {
        page.remove(old);
        page.append(new);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_next_place_is_the_nearest_beside_it() {
        // One at the left, and two at the right, one above the other.
        let places = [
            Rect::new(0.0, 0.0, 100.0, 100.0),
            Rect::new(100.0, 0.0, 100.0, 50.0),
            Rect::new(100.0, 50.0, 100.0, 50.0),
            Rect::new(200.0, 0.0, 100.0, 100.0),
        ];
        let from = |at: usize, way| next(&places[at], &places, way);
        assert_eq!(from(0, Way::Right), Some(1));
        assert_eq!(from(1, Way::Down), Some(2));
        assert_eq!(from(2, Way::Up), Some(1));
        assert_eq!(from(2, Way::Left), Some(0));
        assert_eq!(from(2, Way::Right), Some(3));
        assert_eq!(from(3, Way::Left), Some(1));
        assert_eq!(from(0, Way::Left), None);
        assert_eq!(from(0, Way::Down), None);
    }
}
