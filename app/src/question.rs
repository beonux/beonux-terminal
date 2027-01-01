// SPDX-License-Identifier: MIT OR Apache-2.0
//! A short question in a window of its own, with the buttons of all Beonux apps.

use std::cell::Cell;
use std::rc::Rc;

use beonux_look::button::{words, Weight};
use gtk::prelude::*;
use gtk::{gdk, glib};

/// The width of the text, in letters.
const WIDTH: i32 = 34;

/// What is asked. Every text is in the language of the person.
#[derive(Clone, Debug)]
pub struct Question<'a> {
    /// What is the matter.
    pub text: &'a str,
    /// What that means, or nothing.
    pub detail: &'a str,
    /// The button that takes something away. Return never presses it.
    pub danger: Option<&'a str>,
    /// The main button. Escape does the same.
    pub main: &'a str,
}

impl Question<'_> {
    /// Shows the question above a window, and tells once whether the person took the dangerous
    /// button. Closing it in any other way means no. Returns the window of the question.
    pub fn ask(
        &self,
        above: &impl IsA<gtk::Window>,
        heard: impl FnOnce(bool) + 'static,
    ) -> gtk::Window {
        let window = gtk::Window::builder()
            .transient_for(above)
            .modal(true)
            .resizable(false)
            .title(self.text)
            .css_classes(["beonux", "question"])
            // An own bar, though an empty one, keeps the desktop from drawing another.
            .titlebar(&gtk::Box::default())
            .build();
        let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
        page.add_css_class("page");
        page.append(&line(self.text, "text"));
        if !self.detail.is_empty() {
            page.append(&line(self.detail, "detail"));
        }
        let main = whole(words(self.main, Weight::Main));
        let is_taken = Rc::new(Cell::new(false));
        page.append(&self.buttons(&main, &is_taken));
        window.set_child(Some(&page));
        window.set_default_widget(Some(&main));
        gtk::prelude::GtkWindowExt::set_focus(&window, Some(&main));
        close_with_escape(&window);
        let heard = Cell::new(Some(heard));
        window.connect_close_request(move |_| {
            if let Some(heard) = heard.take() {
                heard(is_taken.get());
            }
            glib::Propagation::Proceed
        });
        window.present();
        window
    }

    /// What takes away, then a space, then the main one.
    fn buttons(&self, main: &gtk::Button, is_taken: &Rc<Cell<bool>>) -> gtk::Box {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.add_css_class("buttons");
        if let Some(danger) = self.danger {
            let danger = whole(words(danger, Weight::Danger));
            let is_taken = Rc::clone(is_taken);
            danger.connect_clicked(move |button| {
                is_taken.set(true);
                end(button);
            });
            row.append(&danger);
        }
        main.set_hexpand(true);
        main.set_halign(gtk::Align::End);
        main.connect_clicked(end);
        row.append(main);
        row
    }
}

/// Asks for the room of all its words in one line. Without this, GTK makes a button only as wide as
/// two lines need wherever small letters leave room for both, and breaks a word for it.
fn whole(button: gtk::Button) -> gtk::Button {
    let label = button.child().and_downcast::<gtk::Label>();
    label.inspect(|label| label.set_natural_wrap_mode(gtk::NaturalWrapMode::None));
    button
}

fn line(text: &str, class: &str) -> gtk::Label {
    gtk::Label::builder()
        .label(text)
        .css_classes([class])
        .wrap(true)
        .max_width_chars(WIDTH)
        .xalign(0.0)
        .build()
}

fn end(button: &gtk::Button) {
    let window = button.root().and_downcast::<gtk::Window>();
    window.inspect(gtk::Window::close);
}

fn close_with_escape(window: &gtk::Window) {
    let keys = gtk::EventControllerKey::new();
    let weak = window.downgrade();
    keys.connect_key_pressed(move |_, key, _, _| {
        if key != gdk::Key::Escape {
            return glib::Propagation::Proceed;
        }
        weak.upgrade().inspect(gtk::Window::close);
        glib::Propagation::Stop
    });
    window.add_controller(keys);
}
