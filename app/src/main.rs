// SPDX-License-Identifier: GPL-3.0-or-later
//! Beonux Terminal. See the library.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

fn main() -> gtk::glib::ExitCode {
    beonux_terminal_app::program::run(std::env::args_os().collect())
}
