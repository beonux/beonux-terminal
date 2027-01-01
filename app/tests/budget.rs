// SPDX-License-Identifier: MIT OR Apache-2.0
//! The share of the processor that drawing takes, tried with a clock that is only counted.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use beonux_terminal_app::budget::{Budget, Watcher};
use beonux_terminal_session::clock::Used;
use std::time::{Duration, Instant};

const SECOND: Duration = Duration::from_secs(1);

/// Lets windows draw for ten seconds whenever they may, each picture at this cost. Says how many
/// pictures each made, and the share of the time that drawing took. For each picture others read
/// for `reading`.
fn drawn_beside(watchers: &[Watcher], cost: Duration, reading: Duration) -> (Vec<u32>, f64) {
    let start = Instant::now();
    let (mut now, mut budget) = (start, Budget::new(start));
    let mut used = Used::default();
    let mut last = vec![None; watchers.len()];
    let mut counts = vec![0; watchers.len()];
    while now < start + 10 * SECOND {
        for (at, &watcher) in watchers.iter().enumerate() {
            if budget.wait(now, last[at], watcher).is_zero() {
                last[at] = Some(now);
                now += cost;
                used.own += cost;
                used.others += reading;
                budget.pay(now, used);
                counts[at] += 1;
            }
        }
        now += Duration::from_micros(500);
    }
    let all: u32 = counts.iter().sum();
    (counts, (cost * all).as_secs_f64() / 10.0)
}

fn drawn(watchers: &[Watcher], cost: Duration) -> (Vec<u32>, f64) {
    drawn_beside(watchers, cost, Duration::ZERO)
}

#[test]
fn reading_counts_as_much_as_drawing_at_most() {
    let cost = Duration::from_micros(600);
    let drawn = |reading| drawn_beside(&[Watcher::Reading], cost, reading).1;
    let (alone, with_half, with_much) = (drawn(Duration::ZERO), drawn(cost / 2), drawn(SECOND));
    assert!(
        (with_half * 1.5 - alone).abs() < 0.002,
        "{with_half} {alone}"
    );
    assert!(
        (with_much * 2.0 - alone).abs() < 0.002,
        "{with_much} {alone}"
    );
}

#[test]
fn one_window_stays_within_its_share() {
    for micros in [100, 600, 1200, 3000] {
        let (_, share) = drawn(&[Watcher::Reading], Duration::from_micros(micros));
        assert!(share < 0.0415, "{micros}: {share}");
    }
}

#[test]
fn eight_windows_share_one_budget() {
    let mut watchers = [Watcher::Elsewhere; 8];
    watchers[0] = Watcher::Reading;
    let (counts, share) = drawn(&watchers, Duration::from_micros(600));
    assert!(share < 0.0415, "{share}");
    // None starves: each makes one picture a second at least.
    assert!(counts.iter().all(|&count| count >= 10), "{counts:?}");
}

#[test]
fn windows_that_nobody_uses_make_room_for_much_reading() {
    let (cost, reading) = (Duration::from_micros(600), Duration::from_millis(5));
    let watchers = [Watcher::Elsewhere; 8];
    let (counts, share) = drawn_beside(&watchers, cost, reading);
    assert!(counts.iter().all(|&count| count == 11), "{counts:?}");
    assert!(share < 0.006, "{share}");
    // The one in use draws as before.
    let (with_much, _) = drawn_beside(&[Watcher::Reading], cost, reading);
    let (with_little, _) = drawn_beside(&[Watcher::Reading], cost, cost);
    assert_eq!(with_much, with_little);
}

#[test]
fn windows_that_nobody_uses_draw_together() {
    let start = Instant::now();
    let mut budget = Budget::new(start);
    let (own, others) = (Duration::from_millis(1), SECOND);
    budget.pay(start, Used { own, others });
    let now = start + Duration::from_millis(500);
    let wait = |last| {
        let last = start + Duration::from_millis(last);
        budget.wait(now, Some(last), Watcher::Elsewhere)
    };
    assert_eq!(wait(10), Duration::from_millis(487));
    assert_eq!(wait(490), wait(10));
}

#[test]
fn a_large_output_that_is_over_holds_up_nobody() {
    let start = Instant::now();
    let mut budget = Budget::new(start);
    let (own, others) = (Duration::from_millis(1), 60 * SECOND);
    budget.pay(start, Used { own, others });
    let later = start + SECOND;
    let wait = budget.wait(later, Some(later), Watcher::Elsewhere);
    assert_eq!(wait, Duration::ZERO);
}

#[test]
fn a_person_who_types_waits_34_milliseconds_at_most() {
    // Twenty times as slow as the computer on which this was written.
    let (counts, _) = drawn(&[Watcher::Acting], Duration::from_millis(12));
    assert!(counts[0] >= 200, "{counts:?}");
}

#[test]
fn the_first_picture_after_a_rest_comes_at_once() {
    let start = Instant::now();
    let mut budget = Budget::new(start);
    let used = Used {
        own: SECOND,
        others: SECOND,
    };
    budget.pay(start, used);
    let later = start + SECOND;
    assert_eq!(
        budget.wait(later, Some(start), Watcher::Elsewhere),
        Duration::ZERO
    );
    assert_eq!(budget.wait(start, None, Watcher::Elsewhere), Duration::ZERO);
}

#[test]
fn who_types_in_a_window_is_there_whatever_the_desktop_says() {
    let ago = |millis| Some(Duration::from_millis(millis));
    for is_elsewhere in [false, true] {
        assert_eq!(Watcher::of(ago(0), is_elsewhere), Watcher::Acting);
        assert_eq!(Watcher::of(ago(376), is_elsewhere), Watcher::Acting);
    }
    assert_eq!(Watcher::of(ago(377), false), Watcher::Reading);
    assert_eq!(Watcher::of(None, false), Watcher::Reading);
    assert_eq!(Watcher::of(ago(377), true), Watcher::Elsewhere);
    assert_eq!(Watcher::of(None, true), Watcher::Elsewhere);
}

#[test]
fn a_reader_collects_for_less_than_the_time_between_two_pictures() {
    for watcher in [Watcher::Acting, Watcher::Reading, Watcher::Elsewhere] {
        assert!(watcher.collecting() < watcher.patience(), "{watcher:?}");
    }
    assert!(Watcher::Acting.collecting() < Watcher::Elsewhere.collecting());
}
