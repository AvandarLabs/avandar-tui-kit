//! A worker that died, or never started, and the one that finds out.

use std::sync::mpsc::RecvTimeoutError;

use super::{Calls, LaneName, Work, create_lanes};
use crate::{
    TaskError,
    jobs::{
        JobMode, JobRequest, JobSettings,
        test_support::{LONG, accept, settle},
    },
    worker::refusal,
};

/// Every call still to come, once no worker can make another.
fn drain(calls: &Calls) -> Vec<(&'static str, JobMode)> {
    std::iter::from_fn(|| match calls.recv_timeout(LONG) {
        Ok(call) => Some(call),
        Err(RecvTimeoutError::Disconnected) => None,
        Err(RecvTimeoutError::Timeout) => panic!("a worker never ended"),
    })
    .collect()
}

#[test]
fn a_dead_worker_is_followed_by_one_that_finds_out() {
    let (mut lanes, calls) = create_lanes(JobSettings::default());
    let first = accept(
        &mut lanes,
        JobRequest::new(LaneName::Change, Work::PanicOnRun).with_target("file"),
    );
    accept(
        &mut lanes,
        JobRequest::new(LaneName::Change, Work::Answer("second")),
    );

    let settlement = settle(&mut lanes);

    assert_eq!(settlement.id, first);
    assert_eq!(settlement.result.unwrap(), "found out");
    assert!(settlement.is_reconciled);
    let settlement = settle(&mut lanes);
    assert!(!settlement.is_reconciled);
    drop(lanes);
    assert_eq!(
        drain(&calls),
        [
            ("panics once", JobMode::Run),
            ("panics once", JobMode::Reconcile),
            ("second", JobMode::Run)
        ]
    );
}

#[test]
fn two_dead_workers_settle_the_job_with_the_error() {
    let (mut lanes, calls) = create_lanes(JobSettings::default());
    accept(
        &mut lanes,
        JobRequest::new(LaneName::Change, Work::PanicAlways),
    );
    let second = accept(
        &mut lanes,
        JobRequest::new(LaneName::Change, Work::Answer("second")),
    );

    let settlement = settle(&mut lanes);

    assert!(settlement.is_reconciled);
    assert!(matches!(
        settlement.result,
        Err(TaskError::Panicked { message: Some(message) }) if message == "died"
    ));
    assert_eq!(settle(&mut lanes).id, second);
    drop(lanes);
    let modes: Vec<_> = drain(&calls).into_iter().map(|(_, mode)| mode).collect();
    assert_eq!(modes, [JobMode::Run, JobMode::Reconcile, JobMode::Run]);
}

#[test]
fn a_thread_that_would_not_start_counts_as_a_dead_worker() {
    refusal::script(&[true]);
    let (mut lanes, calls) = create_lanes(JobSettings::default());
    accept(
        &mut lanes,
        JobRequest::new(LaneName::Change, Work::Answer("")),
    );

    let settlement = settle(&mut lanes);

    assert!(settlement.is_reconciled);
    assert_eq!(calls.recv_timeout(LONG).unwrap().1, JobMode::Reconcile);

    refusal::script(&[true, true]);
    accept(
        &mut lanes,
        JobRequest::new(LaneName::Change, Work::Answer("")),
    );
    assert!(matches!(
        settle(&mut lanes).result,
        Err(TaskError::Start { .. })
    ));
}
