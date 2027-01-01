//! Requests and lane names whose destructors panic.

use std::cmp::Ordering;

use crate::{
    CancelToken, TaskError,
    jobs::{
        JobLanes, JobRequest, JobSettings, JobStart,
        test_support::{LONG, settle},
    },
    worker::refusal,
};

/// A request that panics when it is dropped, either itself or its copies.
struct Fragile {
    is_armed: bool,
    is_copy_armed: bool,
    gate: CancelToken,
}

impl Fragile {
    /// The lane's own copy panics; the ones workers get do not.
    fn kept(gate: &CancelToken) -> Self {
        Self {
            is_armed: true,
            is_copy_armed: false,
            gate: gate.clone(),
        }
    }

    /// The copies workers get panic; the lane's own does not.
    fn copied() -> Self {
        Self {
            is_armed: false,
            is_copy_armed: true,
            gate: CancelToken::new(),
        }
    }

    fn sturdy() -> Self {
        Self {
            is_armed: false,
            is_copy_armed: false,
            gate: CancelToken::new(),
        }
    }
}

impl Clone for Fragile {
    fn clone(&self) -> Self {
        Self {
            is_armed: self.is_copy_armed,
            is_copy_armed: false,
            gate: self.gate.clone(),
        }
    }
}

impl Drop for Fragile {
    fn drop(&mut self) {
        assert!(!self.is_armed, "dropped");
    }
}

type FragileLanes = JobLanes<u8, (), Fragile, ()>;

/// Lanes whose jobs end when their gate opens.
fn create_fragile_lanes() -> FragileLanes {
    JobLanes::new(JobSettings::default(), |request: Fragile, _| {
        assert!(request.gate.wait_timeout(LONG), "the gate stayed shut");
    })
}

fn create_open_gate() -> CancelToken {
    let gate = CancelToken::new();
    gate.cancel();
    gate
}

fn start_in_first_lane(lanes: &mut FragileLanes, work: Fragile) {
    let started = lanes.start(JobRequest::new(0, work));
    assert!(matches!(started, JobStart::Accepted(_)));
}

#[test]
fn a_request_that_cannot_be_dropped_still_settles_and_the_next_one_runs() {
    let mut lanes = create_fragile_lanes();
    let next = Fragile::sturdy();
    next.gate.cancel();
    start_in_first_lane(&mut lanes, Fragile::kept(&create_open_gate()));
    start_in_first_lane(&mut lanes, next);

    assert!(settle(&mut lanes).result.is_ok());
    assert!(settle(&mut lanes).result.is_ok());
    assert_eq!(lanes.num_unsettled(), 0);
}

#[test]
fn a_drop_gets_past_a_running_request_that_cannot_be_dropped() {
    let gate = CancelToken::new();
    let mut lanes = create_fragile_lanes();
    start_in_first_lane(&mut lanes, Fragile::kept(&gate));

    drop(lanes);
    gate.cancel();
}

#[test]
fn a_drop_gets_past_a_queued_request_that_cannot_be_dropped() {
    let gate = CancelToken::new();
    let mut lanes = create_fragile_lanes();
    let mut running = Fragile::sturdy();
    running.gate = gate.clone();
    start_in_first_lane(&mut lanes, running);
    start_in_first_lane(&mut lanes, Fragile::kept(&gate));
    start_in_first_lane(&mut lanes, Fragile::kept(&gate));

    drop(lanes);
    gate.cancel();
}

#[test]
fn a_copy_that_cannot_be_dropped_keeps_the_error_of_a_refused_start() {
    refusal::script(&[true, true]);
    let mut lanes = create_fragile_lanes();
    start_in_first_lane(&mut lanes, Fragile::copied());

    let settlement = settle(&mut lanes);

    assert!(matches!(settlement.result, Err(TaskError::Start { .. })));
}

/// A lane name that panics when it is dropped, either itself or its copies.
/// All of them name the same lane.
struct FragileName {
    is_armed: bool,
    is_copy_armed: bool,
}

impl Ord for FragileName {
    fn cmp(&self, _: &Self) -> Ordering {
        Ordering::Equal
    }
}

impl PartialOrd for FragileName {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for FragileName {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for FragileName {}

impl Clone for FragileName {
    fn clone(&self) -> Self {
        Self {
            is_armed: self.is_copy_armed,
            is_copy_armed: false,
        }
    }
}

impl Drop for FragileName {
    fn drop(&mut self) {
        assert!(!self.is_armed, "dropped");
    }
}

/// Settles the only job of a lane, which empties it.
fn assert_an_emptied_lane_settles(name: FragileName) {
    let mut lanes: JobLanes<FragileName, (), (), ()> =
        JobLanes::new(JobSettings::default(), |(), _| {});
    let started = lanes.start(JobRequest::new(name, ()));
    assert!(matches!(started, JobStart::Accepted(_)));
    for lane in lanes.lanes.values() {
        lane.wait_for_answer(LONG);
    }

    assert!(lanes.collect().is_some());
    assert!(lanes.lanes.is_empty());
}

#[test]
fn an_emptied_lane_whose_name_cannot_be_dropped_still_settles() {
    assert_an_emptied_lane_settles(FragileName {
        is_armed: true,
        is_copy_armed: false,
    });
}

#[test]
fn an_emptied_lane_whose_copied_name_cannot_be_dropped_still_settles() {
    assert_an_emptied_lane_settles(FragileName {
        is_armed: false,
        is_copy_armed: true,
    });
}
