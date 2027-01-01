//! Order within a lane and across lanes, targets and quitting.

use super::{LaneName, Work, create_lanes};
use crate::{
    CancelToken,
    jobs::{
        JobMode, JobRequest, JobSettings, JobStart,
        test_support::{LONG, accept, settle},
    },
};

#[test]
fn a_lane_runs_and_settles_its_jobs_in_order() {
    let (mut lanes, calls) = create_lanes(JobSettings::default());
    let gate = CancelToken::new();
    let first = accept(
        &mut lanes,
        JobRequest::new(
            LaneName::Change,
            Work::AnswerWhenOpen("first", gate.clone()),
        ),
    );
    let second = accept(
        &mut lanes,
        JobRequest::new(LaneName::Change, Work::Answer("second")),
    );
    assert!(first < second);
    assert_eq!(calls.recv_timeout(LONG).unwrap(), ("first", JobMode::Run));
    assert!(lanes.collect().is_none());
    assert!(calls.try_recv().is_err(), "the second job has to wait");

    gate.cancel();

    let settlement = settle(&mut lanes);
    assert_eq!(settlement.id, first);
    assert_eq!(settlement.result.unwrap(), "first");
    assert!(!settlement.is_reconciled);
    assert_eq!(settle(&mut lanes).id, second);
    assert_eq!(lanes.num_unsettled(), 0);
    assert!(lanes.collect().is_none());
}

#[test]
fn lanes_run_side_by_side_and_are_collected_in_lane_order() {
    let (mut lanes, calls) = create_lanes(JobSettings::default());
    let gate = CancelToken::new();
    let preview = accept(
        &mut lanes,
        JobRequest::new(
            LaneName::Preview,
            Work::AnswerWhenOpen("preview", gate.clone()),
        ),
    );
    let change = accept(
        &mut lanes,
        JobRequest::new(
            LaneName::Change,
            Work::AnswerWhenOpen("change", gate.clone()),
        ),
    );
    // Both have begun while neither can end.
    let mut begun = [
        calls.recv_timeout(LONG).unwrap().0,
        calls.recv_timeout(LONG).unwrap().0,
    ];
    begun.sort_unstable();
    assert_eq!(begun, ["change", "preview"]);

    gate.cancel();

    assert_eq!(settle(&mut lanes).id, change);
    assert_eq!(settle(&mut lanes).id, preview);
}

#[test]
fn a_target_is_worked_on_once_at_a_time_in_all_lanes() {
    let (mut lanes, _calls) = create_lanes(JobSettings::default());
    let gate = CancelToken::new();
    let request = |lane| {
        JobRequest::new(lane, Work::AnswerWhenOpen("done", gate.clone())).with_target("file")
    };
    let first = accept(&mut lanes, request(LaneName::Change));

    assert_eq!(
        lanes.start(request(LaneName::Change)),
        JobStart::DuplicateTarget(first)
    );
    assert_eq!(
        lanes.start(request(LaneName::Preview)),
        JobStart::DuplicateTarget(first)
    );
    assert_eq!(lanes.num_unsettled(), 1);

    gate.cancel();
    assert_eq!(settle(&mut lanes).id, first);
    let second = accept(&mut lanes, request(LaneName::Change));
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
            JobRequest::new(LaneName::Change, work).holding_quit(),
        );
    }
    accept(
        &mut lanes,
        JobRequest::new(
            LaneName::Preview,
            Work::AnswerWhenOpen("preview", gate.clone()),
        ),
    );

    assert_eq!(
        format!("{lanes:?}"),
        "JobLanes { num_unsettled: 3, num_holding_quit: 2 }"
    );
    gate.cancel();
    assert_eq!(settle(&mut lanes).result.unwrap(), "change");
    assert_eq!(lanes.num_holding_quit(), 1);
}
