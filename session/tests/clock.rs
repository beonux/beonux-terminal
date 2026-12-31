// SPDX-License-Identifier: MIT OR Apache-2.0
//! The time on a processor.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use beonux_terminal_session::clock::used;
use std::time::Duration;

const SOME: Duration = Duration::from_millis(30);

/// Works until this thread has had some time on a processor.
fn work() {
    let start = used().own;
    while used().own - start < SOME {}
}

#[test]
fn the_time_of_other_threads_is_counted_apart() {
    let before = used();
    work();
    let own = used();
    assert!(own.own >= before.own + SOME);
    std::thread::spawn(work).join().unwrap();
    let after = used();
    assert!(after.others >= own.others + SOME);
    assert!(after.own < own.own + SOME, "waiting is no work");
}
