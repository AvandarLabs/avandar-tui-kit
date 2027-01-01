//! The app's `Clone`, `Drop`, `Eq` and `Ord` panicking under the lanes. No
//! job may be lost and no lane may jam.

use std::{
    cmp::Ordering,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst},
    },
    time::Duration,
};

use super::*;
use crate::TaskError;

const LONG: Duration = Duration::from_secs(60);

/// Panics on drop when armed.
struct Bomb(bool);

impl Drop for Bomb {
    fn drop(&mut self) {
        assert!(!self.0, "dropped");
    }
}

impl PartialEq for Bomb {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Clone for Bomb {
    fn clone(&self) -> Self {
        Self(false)
    }
}

/// A request that can be copied a set number of times.
struct Scarce {
    num_copies: Arc<AtomicUsize>,
    is_dying: bool,
}

impl Scarce {
    fn new(num_copies: usize) -> Self {
        Self {
            num_copies: Arc::new(AtomicUsize::new(num_copies)),
            is_dying: false,
        }
    }
}

impl Clone for Scarce {
    fn clone(&self) -> Self {
        let mut num_left = self.num_copies.load(SeqCst);
        loop {
            assert!(num_left > 0, "no copy left");
            let taken = self
                .num_copies
                .compare_exchange(num_left, num_left - 1, SeqCst, SeqCst);
            match taken {
                Ok(_) => break,
                Err(num_now) => num_left = num_now,
            }
        }
        Self {
            num_copies: Arc::clone(&self.num_copies),
            is_dying: self.is_dying,
        }
    }
}

/// A lane name whose parts break when told to. All of them name one lane.
struct Name {
    drop_panics: bool,
    clone_panics: bool,
    is_order_broken: Arc<AtomicBool>,
}

impl Name {
    fn sound() -> Self {
        Self {
            drop_panics: false,
            clone_panics: false,
            is_order_broken: Arc::default(),
        }
    }
}

impl Clone for Name {
    fn clone(&self) -> Self {
        assert!(!self.clone_panics, "cloned");
        Self {
            drop_panics: false,
            clone_panics: false,
            is_order_broken: Arc::clone(&self.is_order_broken),
        }
    }
}

impl Drop for Name {
    fn drop(&mut self) {
        assert!(!self.drop_panics, "dropped");
    }
}

impl Ord for Name {
    fn cmp(&self, _: &Self) -> Ordering {
        assert!(!self.is_order_broken.load(SeqCst), "compared");
        Ordering::Equal
    }
}

impl PartialOrd for Name {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Name {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Name {}

fn create_named_lanes() -> JobLanes<Name, (), (), ()> {
    JobLanes::new(JobSettings::default(), |(), _| {})
}

fn create_scarce_lanes() -> JobLanes<u8, (), Scarce, ()> {
    JobLanes::new(JobSettings::default(), |request: Scarce, _| {
        assert!(!request.is_dying, "died");
    })
}

fn create_bomb_lanes() -> JobLanes<u8, Bomb, Bomb, ()> {
    JobLanes::new(JobSettings::default(), |_, _| {})
}

fn accept<L, K, R>(lanes: &mut JobLanes<L, K, R, ()>, request: JobRequest<L, K, R>) -> JobId
where
    L: Ord + Clone,
    K: PartialEq,
    R: Clone + Send + 'static,
{
    match lanes.start(request) {
        JobStart::Accepted(id) => id,
        JobStart::DuplicateTarget(id) => panic!("{id:?} already works on this"),
    }
}

fn settle<L, K, R>(lanes: &mut JobLanes<L, K, R, ()>) -> JobSettlement<()>
where
    L: Ord + Clone,
    K: PartialEq,
    R: Clone + Send + 'static,
{
    loop {
        for lane in lanes.lanes.values() {
            lane.wait_for_answer(LONG);
        }
        if let Some(settlement) = lanes.collect() {
            return settlement;
        }
        assert_ne!(lanes.num_unsettled(), 0, "nothing left to settle");
    }
}

#[test]
fn a_job_for_a_lane_that_exists_survives_its_spare_name() {
    let mut lanes = create_named_lanes();
    accept(&mut lanes, JobRequest::new(Name::sound(), ()));
    let mut spare = Name::sound();
    spare.drop_panics = true;

    accept(&mut lanes, JobRequest::new(spare, ()));

    assert_eq!(lanes.num_unsettled(), 2);
}

#[test]
fn a_drop_gets_past_a_lane_name_that_cannot_be_dropped() {
    let mut lanes = create_named_lanes();
    let mut name = Name::sound();
    name.drop_panics = true;
    accept(&mut lanes, JobRequest::new(name, ()));

    drop(lanes);
}

#[test]
fn a_name_that_cannot_be_copied_keeps_its_empty_lane_and_the_settlement() {
    let mut lanes = create_named_lanes();
    let mut name = Name::sound();
    name.clone_panics = true;
    let first = accept(&mut lanes, JobRequest::new(name, ()));

    assert_eq!(settle(&mut lanes).id, first);
    assert_eq!(lanes.num_unsettled(), 0);
    let second = accept(&mut lanes, JobRequest::new(Name::sound(), ()));
    assert_eq!(settle(&mut lanes).id, second);
}

#[test]
fn a_name_that_cannot_be_compared_any_more_still_settles() {
    let mut lanes = create_named_lanes();
    let name = Name::sound();
    let is_order_broken = Arc::clone(&name.is_order_broken);
    let id = accept(&mut lanes, JobRequest::new(name, ()));
    is_order_broken.store(true, SeqCst);

    assert_eq!(settle(&mut lanes).id, id);
    assert_eq!(lanes.num_unsettled(), 0);
}

#[test]
fn a_request_that_cannot_be_copied_settles_and_the_next_one_runs() {
    let mut lanes = create_scarce_lanes();
    let first = accept(&mut lanes, JobRequest::new(0, Scarce::new(0)));
    let second = accept(&mut lanes, JobRequest::new(0, Scarce::new(1)));

    let settlement = settle(&mut lanes);
    assert_eq!(settlement.id, first);
    assert!(matches!(settlement.result, Err(TaskError::Panicked { .. })));
    assert!(settlement.is_reconciled);
    let settlement = settle(&mut lanes);
    assert_eq!(settlement.id, second);
    assert!(settlement.result.is_ok());
}

#[test]
fn a_waiting_request_that_cannot_be_copied_keeps_the_settlement_before_it() {
    let mut lanes = create_scarce_lanes();
    let first = accept(&mut lanes, JobRequest::new(0, Scarce::new(1)));
    let second = accept(&mut lanes, JobRequest::new(0, Scarce::new(0)));
    let third = accept(&mut lanes, JobRequest::new(0, Scarce::new(1)));

    assert_eq!(settle(&mut lanes).id, first);
    assert_eq!(settle(&mut lanes).id, second);
    assert_eq!(settle(&mut lanes).id, third);
}

#[test]
fn a_request_that_cannot_be_copied_again_settles_without_a_reconcile_run() {
    let mut lanes = create_scarce_lanes();
    let request = Scarce {
        is_dying: true,
        ..Scarce::new(1)
    };
    let id = accept(&mut lanes, JobRequest::new(0, request));

    let settlement = settle(&mut lanes);

    assert_eq!(settlement.id, id);
    assert!(matches!(settlement.result, Err(TaskError::Panicked { .. })));
    assert_eq!(lanes.num_unsettled(), 0);
}

/// A request whose target and work both panic on drop.
fn doubly_armed() -> JobRequest<u8, Bomb, Bomb> {
    JobRequest::new(0, Bomb(true)).with_target(Bomb(true))
}

#[test]
fn a_job_with_two_bombs_settles() {
    let mut lanes = create_bomb_lanes();
    accept(&mut lanes, doubly_armed());

    assert!(settle(&mut lanes).result.is_ok());
}

#[test]
fn a_drop_gets_past_a_running_and_a_waiting_job_with_two_bombs() {
    let mut lanes = create_bomb_lanes();
    accept(&mut lanes, JobRequest::new(0, Bomb(true)));
    accept(&mut lanes, JobRequest::new(0, Bomb(true)).holding_quit());
    drop(lanes);

    let mut lanes = create_bomb_lanes();
    accept(&mut lanes, doubly_armed());
    drop(lanes);
}

#[test]
fn a_refused_request_with_two_bombs_is_still_an_answer() {
    let mut lanes = create_bomb_lanes();
    let request = JobRequest::new(0, Bomb(false)).with_target(Bomb(false));
    let id = accept(&mut lanes, request);

    assert_eq!(lanes.start(doubly_armed()), JobStart::DuplicateTarget(id));
}

/// A comparison inside `start` is the caller's to see. Nothing changes.
#[test]
fn a_comparison_that_panics_in_start_leaves_the_lanes_as_they_were() {
    let mut lanes = create_named_lanes();
    let name = Name::sound();
    let is_order_broken = Arc::clone(&name.is_order_broken);
    let first = accept(&mut lanes, JobRequest::new(name, ()));
    let broken = Name::sound();
    broken.is_order_broken.store(true, SeqCst);

    let started = catch_unwind(AssertUnwindSafe(|| {
        lanes.start(JobRequest::new(broken, ()))
    }));

    assert!(started.is_err());
    assert!(!is_order_broken.load(SeqCst));
    assert_eq!(lanes.num_unsettled(), 1);
    assert_eq!(settle(&mut lanes).id, first);
}
