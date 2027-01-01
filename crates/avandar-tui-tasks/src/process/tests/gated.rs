//! Real children behind a gate that hides their end, so a cleanup cannot be
//! proved at first.

use std::{sync::Arc, thread};

use super::{super::*, BUDGET, poll_until};
use crate::{
    cancel::Flag,
    process::{
        common::{Family, LONG, Listener, create_fixture_command},
        decision::Cleanup,
        fake::GatedGroup,
        group::ListEvidence,
    },
};

/// Starts a child with a grandchild, behind a gate that hides the end of both.
/// What the child writes to its output is captured.
fn start_gated(cleanup_budget: Duration, now: Instant) -> (Process, Family, Arc<Flag>) {
    let settings = ProcessSettings {
        stderr: StreamMode::Discard,
        cleanup_budget,
        ..ProcessSettings::default()
    };
    let listener = Listener::new();
    let mut command = create_fixture_command(&["parent", &listener.address(), "quiet"]);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let gate = Arc::new(Flag::default());
    let is_open = Arc::clone(&gate);
    let process = Process::start(settings, now, || {
        let started = group::start(command)?;
        let group = Box::new(GatedGroup {
            group: started.group,
            is_open,
            evidence: ListEvidence::Inconsistent,
        });
        Ok(Started { group, ..started })
    });
    let process = process.unwrap();
    let family = Family::accept(&listener);
    (process, family, gate)
}

/// Ends the child and waits for its streams. Returns the time at which the run
/// of a process started at `now` is over.
fn end_child_and_drain(process: &mut Process, family: &mut Family, now: Instant) -> Instant {
    family.child.end_normally();
    // On Windows the grandchild holds the child's streams until the job ends,
    // so the run is over only with the grace.
    let started = Instant::now();
    while process.next_deadline().is_none()
        || (!cfg!(windows) && process.board.known().are_streams_open)
    {
        let status = process.poll(now).status;
        assert!(matches!(status, ProcessStatus::Running));
        assert!(started.elapsed() < LONG, "the child never ended");
        thread::yield_now();
    }
    let over = if cfg!(windows) {
        now + ProcessSettings::default().stream_grace
    } else {
        now
    };
    let _ = process.poll(over);
    family.wait_until_gone();
    // What the child wrote is read before the budget is over.
    while process.board.known().are_streams_open {
        assert!(started.elapsed() < LONG, "the streams never ended");
        thread::yield_now();
    }
    over
}

#[test]
fn a_cleanup_that_came_back_incomplete_succeeds_when_asked_again() {
    let now = Instant::now();
    let (mut process, mut family, gate) = start_gated(BUDGET, now);
    let over = end_child_and_drain(&mut process, &mut family, now);

    let status = process.poll(over + BUDGET).status;
    let ProcessStatus::Failed(ProcessError::CleanupIncomplete { left, run }) = status else {
        panic!("a cleanup without evidence is an error, not {status:?}");
    };
    assert_eq!(left, ProcessesLeft::Unknown);
    let output = run.unwrap().unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"child\n");
    assert!(matches!(
        process.poll(over + BUDGET).status,
        ProcessStatus::CleanupPending
    ));

    gate.set();
    process.kill(over + BUDGET);
    let _ = poll_until(&mut process, over + BUDGET, |status| {
        matches!(status, ProcessStatus::Settled)
    });
    assert_eq!(process.child_pid(), None);
}

#[test]
fn a_drop_waits_for_the_evidence() {
    let (process, mut family, gate) = start_gated(LONG, Instant::now());
    gate.set();
    let board = Arc::clone(&process.board);

    drop(process);

    assert_eq!(board.known().cleanup, Cleanup::Gone);
    family.wait_until_gone();
}

#[test]
fn what_a_drop_could_not_prove_the_reaper_does() {
    let budget = Duration::from_millis(1);
    let (process, mut family, gate) = start_gated(budget, Instant::now());
    let board = Arc::clone(&process.board);

    drop(process);

    family.wait_until_gone();
    assert_ne!(board.known().cleanup, Cleanup::Gone);
    gate.set();
    board.wait_for_cleanup(LONG);
    assert_eq!(board.known().cleanup, Cleanup::Gone);
}
