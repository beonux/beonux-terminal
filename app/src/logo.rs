// SPDX-License-Identifier: MIT OR Apache-2.0
//! The logo of Beonux, drawn from its own file in the colour of the text beside it.
//!
//! A set of icons has a logo too, but that of its own system: outside of Beonux it would be GNOME's.

use gtk::glib;
use gtk::graphene::Point;
use gtk::gsk;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

const DRAWING: &str = include_str!("../logo/beonux.svg");
/// The width and the height of the drawing.
const SIDE: f32 = 16.0;
/// And on the screen, as the other symbols of a bar.
const SHOWN: i32 = 21;

/// The lines of the drawing.
fn outline() -> Option<gsk::Path> {
    let (_, rest) = DRAWING.split_once(" d=\"")?;
    let (lines, _) = rest.split_once('"')?;
    gsk::Path::parse(lines).ok()
}

mod imp {
    use super::*;

    /// What GTK keeps for the logo.
    #[derive(Debug, Default)]
    pub struct Imp {
        outline: std::cell::OnceCell<Option<gsk::Path>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Imp {
        const NAME: &'static str = "BeonuxLogo";
        type Type = super::Logo;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Imp {}

    impl WidgetImpl for Imp {
        fn measure(&self, _: gtk::Orientation, _: i32) -> (i32, i32, i32, i32) {
            (SHOWN, SHOWN, -1, -1)
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let Some(outline) = self.outline.get_or_init(outline) else {
                return;
            };
            let logo = self.obj();
            let [width, height] = [logo.width(), logo.height()].map(|side| side as f32);
            let scale = width.min(height) / SIDE;
            let edge = |side: f32| (side - scale * SIDE) / 2.0;
            snapshot.translate(&Point::new(edge(width), edge(height)));
            snapshot.scale(scale, scale);
            snapshot.append_fill(outline, gsk::FillRule::Winding, &logo.color());
        }
    }
}

glib::wrapper! {
    /// The logo as a widget. A screen reader has the name of the button around it.
    pub struct Logo(ObjectSubclass<imp::Imp>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Default for Logo {
    fn default() -> Self {
        glib::Object::builder()
            .property("accessible-role", gtk::AccessibleRole::Presentation)
            .property("valign", gtk::Align::Center)
            .property("halign", gtk::Align::Center)
            .build()
    }
}
