//! Lanes with real threads. A job waits for a token the test cancels, so no
//! test depends on time. The one exception checks that a drop takes at least
//! its limit, a lower bound that correct code cannot fail.

use std::{
    cmp::Ordering,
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

fn open_gate() -> CancelToken {
    let gate = CancelToken::new();
    gate.cancel();
    gate
}

fn start_in_first_lane(lanes: &mut FragileLanes, work: Fragile) {
    let started = lanes.start(JobRequest::new(0, work));
    assert!(matches!(started, JobStart::Accepted(_)));
}

fn settle_fragile(lanes: &mut FragileLanes) -> JobSettlement<()> {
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
fn a_request_that_cannot_be_dropped_still_settles_and_the_next_one_runs() {
    let mut lanes = create_fragile_lanes();
    let next = Fragile::sturdy();
    next.gate.cancel();
    start_in_first_lane(&mut lanes, Fragile::kept(&open_gate()));
    start_in_first_lane(&mut lanes, next);

    assert!(settle_fragile(&mut lanes).result.is_ok());
    assert!(settle_fragile(&mut lanes).result.is_ok());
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

    let settlement = settle_fragile(&mut lanes);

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
