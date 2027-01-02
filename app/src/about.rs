// SPDX-License-Identifier: GPL-3.0-or-later
//! The windows behind the last lines of the menu: the guide, and the one on the app itself.

use beonux_look::about::{self, About};
use beonux_look::guide;
use gtk::prelude::*;

use crate::texts::{is_french, say};

/// The manual in both languages, which is a part of the program.
const MANUAL: &str = include_str!("USER-MANUAL.md");
const FRENCH: &str = include_str!("USER-MANUAL.fr.md");

const VERSION: &str = env!("CARGO_PKG_VERSION");
const LICENCE: &str = env!("CARGO_PKG_LICENSE");

/// The manual in the language of the person.
fn manual(is_french: bool) -> &'static str {
    if is_french {
        FRENCH
    } else {
        MANUAL
    }
}

/// Opens the guide beside this window.
pub fn guide(over: &impl IsA<gtk::Window>) {
    guide::open(over, &say("Terminal User Guide"), manual(is_french()));
}

/// Opens the window on the app over this one.
pub fn about(over: &impl IsA<gtk::Window>) {
    about::open(
        over,
        &About {
            title: &say("About Terminal"),
            name: &say("Terminal"),
            version: &say(&format!("Version {VERSION}")),
            sentence: &say("Give commands to this computer"),
            licence: &[
                say("© 2026 Sebastien Rousseau and Beonux contributors"),
                say(&format!("Free software, {LICENCE}")),
            ]
            .join("\n"),
            page: (&say("Website"), "https://beonux.com"),
            close: &say("Close"),
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_gets_the_guide_in_their_language() {
        assert!(manual(true).contains("# Beonux Terminal : guide"));
        assert!(manual(false).contains("# Beonux Terminal: user manual"));
    }
}
