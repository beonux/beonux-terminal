// SPDX-License-Identifier: MIT OR Apache-2.0
//! Both ends of a terminal line.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use beonux_terminal_session::{Line, Size};
use std::fs::File;

#[test]
fn only_a_terminal_line_can_be_connected() {
    let paper = File::open("/dev/null").unwrap();
    assert!(Line::connected(paper.into(), Size::default()).is_err());
    // The other end is a terminal as well, but has no end of its own.
    let ours = File::options()
        .read(true)
        .write(true)
        .open("/dev/ptmx")
        .unwrap();
    let (_line, theirs) = Line::connected(ours.into(), Size::default()).unwrap();
    assert!(Line::connected(theirs.into(), Size::default()).is_err());
}
