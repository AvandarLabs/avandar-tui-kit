//! Lanes with real threads. A job waits for a token the test cancels, so no
//! test depends on time. The one exception checks that a drop takes at least
//! its limit, a lower bound that correct code cannot fail.

use std::{
    sync::{
        Mutex,
        mpsc::{self, TryRecvError},
    },
    time::{Duration, Instant},
};

use super::*;
use crate::{CancelToken, TaskError, worker::refusal};

const LONG: Duration = Duration::from_secs(60);

/// The two lanes of an app. Changes come first in `collect`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Change,
    Preview,
}

/// What a job does.
#[derive(Clone)]
enum Work {
    Answer(&'static str),
    AnswerWhenOpen(&'static str, CancelToken),
    PanicOnRun,
    PanicAlways,
}

type Lanes = JobLanes<Kind, &'static str, Work, &'static str>;
type Calls = mpsc::Receiver<(&'static str, JobMode)>;

/// Lanes whose worker reports each call.
fn create_lanes(settings: JobSettings) -> (Lanes, Calls) {
    let (send, calls) = mpsc::channel();
    let send = Mutex::new(send);
    let lanes = JobLanes::new(settings, move |work: Work, mode| {
        let name = match &work {
            Work::Answer(name) | Work::AnswerWhenOpen(name, _) => name,
            Work::PanicOnRun => "panics once",
            Work::PanicAlways => "panics always",
        };
        let _ = send.lock().unwrap().send((name, mode));
        match work {
            Work::Answer(answer) => answer,
            Work::AnswerWhenOpen(answer, gate) => {
                assert!(gate.wait_timeout(LONG), "the test never opened the gate");
                answer
            }
            Work::PanicOnRun if mode == JobMode::Reconcile => "found out",
            Work::PanicOnRun | Work::PanicAlways => panic!("died"),
        }
    });
    (lanes, calls)
}

fn accept(lanes: &mut Lanes, request: JobRequest<Kind, &'static str, Work>) -> JobId {
    match lanes.start(request) {
        JobStart::Accepted(id) => id,
        JobStart::DuplicateTarget(id) => panic!("{id:?} already works on this"),
    }
}

/// Waits for the running jobs and collects one.
fn settle_one(lanes: &mut Lanes) -> JobSettlement<&'static str> {
    loop {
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

#[test]
fn a_lane_runs_and_settles_its_jobs_in_order() {
    let (mut lanes, calls) = create_lanes(JobSettings::default());
    let gate = CancelToken::new();
    let first = accept(
        &mut lanes,
        JobRequest::new(Kind::Change, Work::AnswerWhenOpen("first", gate.clone())),
    );
    let second = accept(
        &mut lanes,
        JobRequest::new(Kind::Change, Work::Answer("second")),
    );
    assert!(first < second);
    assert_eq!(calls.recv().unwrap(), ("first", JobMode::Run));
    assert!(lanes.collect().is_none());
    assert!(calls.try_recv().is_err(), "the second job has to wait");

    gate.cancel();

    let settlement = settle_one(&mut lanes);
    assert_eq!(settlement.id, first);
    assert_eq!(settlement.result.unwrap(), "first");
    assert!(!settlement.is_reconciled);
    assert_eq!(settle_one(&mut lanes).id, second);
    assert_eq!(lanes.num_unsettled(), 0);
    assert!(lanes.collect().is_none());
}

#[test]
fn lanes_run_side_by_side_and_settle_in_their_own_order() {
    let (mut lanes, calls) = create_lanes(JobSettings::default());
    let gate = CancelToken::new();
    let preview = accept(
        &mut lanes,
        JobRequest::new(Kind::Preview, Work::AnswerWhenOpen("preview", gate.clone())),
    );
    let change = accept(
        &mut lanes,
        JobRequest::new(Kind::Change, Work::AnswerWhenOpen("change", gate.clone())),
    );
    // Both have begun while neither can end.
    let mut begun = [calls.recv().unwrap().0, calls.recv().unwrap().0];
    begun.sort_unstable();
    assert_eq!(begun, ["change", "preview"]);

    gate.cancel();

    assert_eq!(settle_one(&mut lanes).id, change);
    assert_eq!(settle_one(&mut lanes).id, preview);
}

#[test]
fn a_target_is_worked_on_once_at_a_time_in_all_lanes() {
    let (mut lanes, _calls) = create_lanes(JobSettings::default());
    let gate = CancelToken::new();
    let request = |lane| {
        JobRequest::new(lane, Work::AnswerWhenOpen("done", gate.clone())).with_target("file")
    };
    let first = accept(&mut lanes, request(Kind::Change));

    assert_eq!(
        lanes.start(request(Kind::Change)),
        JobStart::DuplicateTarget(first)
    );
    assert_eq!(
        lanes.start(request(Kind::Preview)),
        JobStart::DuplicateTarget(first)
    );
    assert_eq!(lanes.num_unsettled(), 1);

    gate.cancel();
    assert_eq!(settle_one(&mut lanes).id, first);
    let second = accept(&mut lanes, request(Kind::Change));
    assert!(first < second);
}

#[test]
fn only_marked_jobs_hold_quitting() {
    let (mut lanes, _calls) = create_lanes(JobSettings::default());
    let gate = CancelToken::new();
    for _ in 0..2 {
        let work = Work::AnswerWhenOpen("change", gate.clone());
        accept(
            &mut lanes,
            JobRequest::new(Kind::Change, work).holding_quit(),
        );
    }
    accept(
        &mut lanes,
        JobRequest::new(Kind::Preview, Work::AnswerWhenOpen("preview", gate.clone())),
    );

    assert_eq!(
        format!("{lanes:?}"),
        "JobLanes { num_unsettled: 3, num_holding_quit: 2 }"
    );
    gate.cancel();
    assert_eq!(settle_one(&mut lanes).result.unwrap(), "change");
    assert_eq!(lanes.num_holding_quit(), 1);
}

#[test]
fn a_dead_worker_is_followed_by_one_that_finds_out() {
    let (mut lanes, calls) = create_lanes(JobSettings::default());
    let first = accept(
        &mut lanes,
        JobRequest::new(Kind::Change, Work::PanicOnRun).with_target("file"),
    );
    accept(
        &mut lanes,
        JobRequest::new(Kind::Change, Work::Answer("second")),
    );

    let settlement = settle_one(&mut lanes);

    assert_eq!(settlement.id, first);
    assert_eq!(settlement.result.unwrap(), "found out");
    assert!(settlement.is_reconciled);
    let settlement = settle_one(&mut lanes);
    assert!(!settlement.is_reconciled);
    drop(lanes);
    assert_eq!(
        calls.iter().collect::<Vec<_>>(),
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
    accept(&mut lanes, JobRequest::new(Kind::Change, Work::PanicAlways));
    let second = accept(
        &mut lanes,
        JobRequest::new(Kind::Change, Work::Answer("second")),
    );

    let settlement = settle_one(&mut lanes);

    assert!(settlement.is_reconciled);
    assert!(matches!(
        settlement.result,
        Err(TaskError::Panicked { message: Some(message) }) if message == "died"
    ));
    assert_eq!(settle_one(&mut lanes).id, second);
    drop(lanes);
    let modes: Vec<_> = calls.iter().map(|(_, mode)| mode).collect();
    assert_eq!(modes, [JobMode::Run, JobMode::Reconcile, JobMode::Run]);
}

#[test]
fn a_thread_that_would_not_start_counts_as_a_dead_worker() {
    refusal::script(&[true]);
    let (mut lanes, calls) = create_lanes(JobSettings::default());
    accept(&mut lanes, JobRequest::new(Kind::Change, Work::Answer("")));

    let settlement = settle_one(&mut lanes);

    assert!(settlement.is_reconciled);
    assert_eq!(calls.recv().unwrap().1, JobMode::Reconcile);

    refusal::script(&[true, true]);
    accept(&mut lanes, JobRequest::new(Kind::Change, Work::Answer("")));
    assert!(matches!(
        settle_one(&mut lanes).result,
        Err(TaskError::Start { .. })
    ));
}

#[test]
fn a_drop_waits_for_a_running_change_and_starts_nothing() {
    let (mut lanes, calls) = create_lanes(JobSettings { drop_wait: LONG });
    let gate = CancelToken::new();
    accept(
        &mut lanes,
        JobRequest::new(Kind::Change, Work::AnswerWhenOpen("change", gate.clone())).holding_quit(),
    );
    accept(
        &mut lanes,
        JobRequest::new(Kind::Change, Work::Answer("queued")).holding_quit(),
    );
    assert_eq!(calls.recv().unwrap().0, "change");
    gate.cancel();

    drop(lanes);

    // The worker is gone, and with it the sender: the running job has ended
    // and the queued one never began. Asking without waiting is the point.
    assert_eq!(calls.try_recv(), Err(TryRecvError::Disconnected));
}

#[test]
fn a_drop_does_not_wait_for_a_preview_or_past_its_limit() {
    let gate = CancelToken::new();
    // Longer than a job stays at the gate, so a drop that waited for the
    // preview would see it end.
    let (mut lanes, calls) = create_lanes(JobSettings {
        drop_wait: LONG * 2,
    });
    accept(
        &mut lanes,
        JobRequest::new(Kind::Preview, Work::AnswerWhenOpen("preview", gate.clone())),
    );
    calls.recv().unwrap();
    drop(lanes);
    // The job still holds the sender, so the drop did not wait for it.
    assert_eq!(calls.try_recv(), Err(TryRecvError::Empty));

    let settings = JobSettings {
        drop_wait: Duration::ZERO,
    };
    let (mut lanes, calls) = create_lanes(settings);
    accept(
        &mut lanes,
        JobRequest::new(Kind::Change, Work::AnswerWhenOpen("change", gate.clone())).holding_quit(),
    );
    calls.recv().unwrap();
    drop(lanes);
    assert_eq!(calls.try_recv(), Err(TryRecvError::Empty));

    // Both jobs are still at the gate, which opens only now.
    gate.cancel();
}

#[test]
fn a_drop_gives_a_running_change_its_whole_limit() {
    let drop_wait = Duration::from_millis(50);
    let (mut lanes, calls) = create_lanes(JobSettings { drop_wait });
    let gate = CancelToken::new();
    accept(
        &mut lanes,
        JobRequest::new(Kind::Change, Work::AnswerWhenOpen("change", gate.clone())).holding_quit(),
    );
    calls.recv().unwrap();

    let started = Instant::now();
    drop(lanes);

    assert!(started.elapsed() >= drop_wait);
    gate.cancel();
}
