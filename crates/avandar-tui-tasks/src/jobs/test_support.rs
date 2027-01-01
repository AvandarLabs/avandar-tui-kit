//! What both lane suites need to queue a job and to wait for one.

use std::time::{Duration, Instant};

use super::*;

/// A wait that only ever ends a test that has already failed.
pub const LONG: Duration = Duration::from_secs(60);

/// Queues a job that nothing else stands in the way of.
pub fn accept<L, K, R, S>(lanes: &mut JobLanes<L, K, R, S>, request: JobRequest<L, K, R>) -> JobId
where
    L: Ord + Clone,
    K: PartialEq,
    R: Clone + Send + 'static,
    S: Send + 'static,
{
    match lanes.start(request) {
        JobStart::Accepted(id) => id,
        JobStart::DuplicateTarget(id) => panic!("{id:?} already works on this"),
    }
}

/// Waits for the running jobs and collects one.
pub fn settle<L, K, R, S>(lanes: &mut JobLanes<L, K, R, S>) -> JobSettlement<S>
where
    L: Ord + Clone,
    K: PartialEq,
    R: Clone + Send + 'static,
    S: Send + 'static,
{
    let deadline = Instant::now() + LONG;
    loop {
        assert!(Instant::now() < deadline, "no job settled");
        for lane in lanes.lanes.values() {
            lane.wait_for_answer(LONG);
        }
        if let Some(settlement) = lanes.collect() {
            return settlement;
        }
        // A worker died and the next one looks at what it did.
        assert_ne!(lanes.num_unsettled(), 0, "nothing left to settle");
    }
}
