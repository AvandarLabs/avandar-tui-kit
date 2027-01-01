//! What dropping the lanes waits for and what it leaves.

use std::{
    sync::mpsc::TryRecvError,
    time::{Duration, Instant},
};

use super::{LaneName, Work, create_lanes};
use crate::{
    CancelToken,
    jobs::{
        JobRequest, JobSettings,
        test_support::{LONG, accept},
    },
};

#[test]
fn a_drop_waits_for_a_running_change_and_starts_nothing() {
    let (mut lanes, calls) = create_lanes(JobSettings { drop_wait: LONG });
    let gate = CancelToken::new();
    accept(
        &mut lanes,
        JobRequest::new(
            LaneName::Change,
            Work::AnswerWhenOpen("change", gate.clone()),
        )
        .holding_quit(),
    );
    accept(
        &mut lanes,
        JobRequest::new(LaneName::Change, Work::Answer("queued")).holding_quit(),
    );
    assert_eq!(calls.recv_timeout(LONG).unwrap().0, "change");
    gate.cancel();

    drop(lanes);

    // The worker is gone, and with it the sender: the running job has ended
    // and the queued one never began. Asking without waiting is the point.
    assert_eq!(calls.try_recv(), Err(TryRecvError::Disconnected));
}

#[test]
fn a_drop_does_not_wait_for_a_preview() {
    let gate = CancelToken::new();
    // Longer than a job stays at the gate, so a drop that waited for the
    // preview would see it end.
    let (mut lanes, calls) = create_lanes(JobSettings {
        drop_wait: LONG * 2,
    });
    accept(
        &mut lanes,
        JobRequest::new(
            LaneName::Preview,
            Work::AnswerWhenOpen("preview", gate.clone()),
        ),
    );
    calls.recv_timeout(LONG).unwrap();

    drop(lanes);

    // The job still holds the sender, so the drop did not wait for it.
    assert_eq!(calls.try_recv(), Err(TryRecvError::Empty));
    gate.cancel();
}

#[test]
fn a_drop_does_not_wait_past_its_limit() {
    let gate = CancelToken::new();
    let (mut lanes, calls) = create_lanes(JobSettings {
        drop_wait: Duration::ZERO,
    });
    accept(
        &mut lanes,
        JobRequest::new(
            LaneName::Change,
            Work::AnswerWhenOpen("change", gate.clone()),
        )
        .holding_quit(),
    );
    calls.recv_timeout(LONG).unwrap();

    drop(lanes);

    assert_eq!(calls.try_recv(), Err(TryRecvError::Empty));
    gate.cancel();
}

#[test]
fn a_drop_gives_a_running_change_its_whole_limit() {
    let drop_wait = Duration::from_millis(50);
    let (mut lanes, calls) = create_lanes(JobSettings { drop_wait });
    let gate = CancelToken::new();
    accept(
        &mut lanes,
        JobRequest::new(
            LaneName::Change,
            Work::AnswerWhenOpen("change", gate.clone()),
        )
        .holding_quit(),
    );
    calls.recv_timeout(LONG).unwrap();

    let started = Instant::now();
    drop(lanes);

    assert!(started.elapsed() >= drop_wait);
    gate.cancel();
}
