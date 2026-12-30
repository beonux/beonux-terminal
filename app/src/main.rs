// SPDX-License-Identifier: MIT OR Apache-2.0
//! Beonux Terminal. See the library.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

fn main() -> gtk::glib::ExitCode {
    beonux_terminal_app::program::run(std::env::args_os().collect())
}
