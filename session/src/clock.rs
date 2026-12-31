// SPDX-License-Identifier: MIT OR Apache-2.0
//! The time that this process has had on a processor.

use std::time::Duration;

use rustix::time::{clock_gettime, ClockId};

/// How long the processors have worked for us.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Used {
    /// For the thread that asks.
    pub own: Duration,
    /// For all other threads of the process.
    pub others: Duration,
}

/// The time that was used since the process began.
#[must_use]
pub fn used() -> Used {
    let [process, own] = [ClockId::ProcessCPUTime, ClockId::ThreadCPUTime].map(|clock| {
        // Neither is ever negative.
        Duration::try_from(clock_gettime(clock)).unwrap_or_default()
    });
    let others = process.saturating_sub(own);
    Used { own, others }
}
