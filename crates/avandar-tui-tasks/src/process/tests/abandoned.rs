//! What becomes of a keeper when the system never shows who is left of its
//! run.

use std::{sync::Arc, thread};

use super::{
    super::*,
    BUDGET, create_ended_child, poll_until,
    runs::{Runs, spend_budget},
};
use crate::{
    cancel::CancelToken,
    process::{
        common::LONG,
        decision::{ChildState, Cleanup},
        fake::{FakeGroup, System},
        group::{Left, ListEvidence, SignalOutcome},
    },
};

const UNAVAILABLE: Left = Left::Unclear(ListEvidence::Unavailable);
const INCONSISTENT: Left = Left::Unclear(ListEvidence::Inconsistent);
const UNPROVED: Cleanup = Cleanup::Left(ProcessesLeft::Unknown);

/// Starts a run whose child ends well, and spends its budget.
fn start_and_spend(runs: &mut Runs, fake: &FakeGroup) -> Process {
    let now = Instant::now();
    let mut process = runs.start(fake, BUDGET, now);
    let (left, run) = spend_budget(&mut process, now);
    assert_eq!(left, ProcessesLeft::Unknown);
    assert!(run.unwrap().unwrap().status.success());
    assert_eq!(process.child_pid(), Some(42));
    process
}

/// The child was collected, once and last of all, and nothing was proved.
fn assert_released(fake: &FakeGroup, board: &Board) {
    let calls = fake.calls();
    assert_eq!(calls.last(), Some(&"collect"));
    assert_eq!(calls.iter().filter(|call| **call == "collect").count(), 1);
    assert_eq!(board.known().cleanup, UNPROVED);
    assert_eq!(board.child_id(), None);
}

#[test]
fn abandoned_runs_collect_once_when_listing_is_unavailable() {
    const NUM_ONE_BY_ONE: usize = 128;
    const NUM_TOGETHER: usize = 16;
    let mut runs = Runs::default();

    for num_before in 0..NUM_ONE_BY_ONE {
        let fake = FakeGroup::hidden();
        let process = start_and_spend(&mut runs, &fake);
        let board = Arc::clone(&process.board);

        drop(process);

        runs.census.wait_until_empty();
        assert_eq!(runs.census.counts().num_collected, num_before + 1);
        assert_released(&fake, &board);
    }

    let fakes = [(); NUM_TOGETHER].map(|()| FakeGroup::hidden());
    let processes = fakes
        .each_ref()
        .map(|fake| start_and_spend(&mut runs, fake));
    let boards = processes
        .each_ref()
        .map(|process| Arc::clone(&process.board));
    let counts = runs.census.counts();
    assert_eq!(counts.live_keepers, NUM_TOGETHER);
    assert_eq!(counts.num_collected, NUM_ONE_BY_ONE);

    drop(processes);

    runs.census.wait_until_empty();
    let num_collected = runs.census.counts().num_collected;
    assert_eq!(num_collected, NUM_ONE_BY_ONE + NUM_TOGETHER);
    for (fake, board) in fakes.iter().zip(&boards) {
        assert_released(fake, board);
    }
}

#[test]
fn a_drop_that_spends_the_budget_itself_lets_go_too() {
    let ended_by_the_drop = FakeGroup::hidden();
    ended_by_the_drop.live_until_signaled();
    for fake in [FakeGroup::hidden(), ended_by_the_drop] {
        let mut runs = Runs::default();
        let process = runs.start(&fake, Duration::from_millis(1), Instant::now());
        let board = Arc::clone(&process.board);

        drop(process);

        runs.census.wait_until_empty();
        assert_released(&fake, &board);
    }
}

/// A real child. Only the list is played: a job is never let go of like this,
/// because Windows counts what is in it.
#[test]
fn a_real_child_is_collected_without_proof_except_on_windows() {
    let now = Instant::now();
    let mut runs = Runs::default();
    let mut process = runs.start_real(BUDGET, now);
    let (left, run) = spend_budget(&mut process, now);
    assert_eq!(left, ProcessesLeft::Unknown);
    assert_eq!(run.unwrap().unwrap().status.code(), Some(7));
    let board = Arc::clone(&process.board);

    drop(process);

    if cfg!(windows) {
        runs.census.wait_for_a_whole_pass();
        assert_eq!(runs.census.counts().num_collected, 0);
        runs.show_lists();
    }
    runs.census.wait_until_empty();
    assert_eq!(runs.census.counts().num_collected, 1);
    let expected = if cfg!(windows) {
        Cleanup::Gone
    } else {
        UNPROVED
    };
    assert_eq!(board.known().cleanup, expected);
    assert_eq!(board.child_id(), None);
}

/// What speaks against an empty group, or leaves it open whether the child may
/// be collected.
fn create_conflicts() -> [(&'static str, FakeGroup); 7] {
    let ended = create_ended_child();
    let create_hidden = |system, signals: &[SignalOutcome]| {
        let fake = FakeGroup::hidden();
        fake.answer_signals(system, signals);
        fake
    };
    let reached = [SignalOutcome::Sent, SignalOutcome::MacPermissionDenied];
    let killed_on_macos = create_hidden(System::MacOs, &reached);
    killed_on_macos.live_until_signaled();
    [
        (
            "a living child",
            FakeGroup::new(&[ChildState::Alive], &[UNAVAILABLE]),
        ),
        (
            "no clear answer about the child",
            FakeGroup::new(&[ChildState::Unknown], &[UNAVAILABLE]),
        ),
        (
            "no signal that counts",
            create_hidden(System::Linux, &[SignalOutcome::Ineligible]),
        ),
        (
            "a survivor before the list was gone",
            FakeGroup::new(&[ended], &[Left::Somebody, UNAVAILABLE]),
        ),
        (
            "a wrong list before it was gone",
            FakeGroup::new(&[ended], &[INCONSISTENT, UNAVAILABLE]),
        ),
        (
            "a signal that reached somebody",
            create_hidden(System::MacOs, &reached),
        ),
        ("a signal that reached the child", killed_on_macos),
    ]
}

#[test]
fn a_live_owner_or_conflicting_evidence_keeps_retries() {
    keep_the_child_of_a_live_owner();
    for (name, fake) in create_conflicts() {
        let now = Instant::now();
        let mut runs = Runs::default();
        let mut process = runs.start(&fake, BUDGET, now);
        process.kill(now);
        let (_, run) = spend_budget(&mut process, now);
        assert!(matches!(run, Some(Err(ProcessError::Cancelled))), "{name}");
        let board = Arc::clone(&process.board);

        drop(process);

        runs.census.wait_for_a_whole_pass();
        assert_eq!(runs.census.counts().num_collected, 0, "{name}");
        assert_eq!(board.child_id(), Some(42), "{name}");

        runs.show_lists();
        runs.census.wait_until_empty();
        assert_eq!(runs.census.counts().num_collected, 1, "{name}");
        assert_eq!(board.known().cleanup, Cleanup::Gone, "{name}");
    }
}

/// The budget is spent and the list is missing, but somebody can still ask for
/// another try.
fn keep_the_child_of_a_live_owner() {
    let mut runs = Runs::default();
    let mut process = start_and_spend(&mut runs, &FakeGroup::hidden());
    // Neither of these says that the owner is gone.
    process.board.close();
    process.decision.abandon();

    runs.census.wait_for_a_whole_pass();

    assert_eq!(runs.census.counts().num_collected, 0);
    assert_eq!(process.child_pid(), Some(42));

    runs.show_lists();
    let later = Instant::now() + LONG;
    process.kill(later);
    let _ = poll_until(&mut process, later, |status| {
        matches!(status, ProcessStatus::Settled)
    });
    runs.census.wait_until_empty();
    assert_eq!(runs.census.counts().num_collected, 1);
}

#[test]
fn a_drop_lets_go_of_nothing_while_its_budget_lasts() {
    for is_another_try in [false, true] {
        let mut runs = Runs::default();
        let fake = FakeGroup::hidden();
        let mut process = if is_another_try {
            start_and_spend(&mut runs, &fake)
        } else {
            runs.start(&fake, BUDGET, Instant::now())
        };
        if is_another_try {
            process.kill(Instant::now());
        }
        process.cleanup_budget = LONG;
        let board = Arc::clone(&process.board);

        let dropping = thread::spawn(move || drop(process));
        let started = Instant::now();
        while !board.request().is_abandoned {
            assert!(started.elapsed() < LONG, "the drop never began");
            thread::yield_now();
        }

        runs.census.wait_for_a_whole_pass();
        assert_eq!(runs.census.counts().num_collected, 0);
        assert!(!board.request().is_budget_spent);

        runs.show_lists();
        dropping.join().unwrap();
        assert_eq!(board.known().cleanup, Cleanup::Gone);
    }
}

#[test]
fn the_blocking_form_lets_go_when_it_returns() {
    for is_cancelled in [false, true] {
        let fake = FakeGroup::hidden();
        let cancel = CancelToken::new();
        if is_cancelled {
            fake.live_until_signaled();
            cancel.cancel();
        }
        let mut runs = Runs::default();
        let process = runs.start(&fake, Duration::ZERO, Instant::now());
        let board = Arc::clone(&process.board);

        let result = run::run_to_end(process, &cancel);

        let Err(ProcessError::CleanupIncomplete { run, .. }) = result else {
            panic!("a cleanup without evidence is an error, not {result:?}");
        };
        match *run.unwrap() {
            Ok(output) => assert!(!is_cancelled && output.status.success()),
            Err(error) => assert!(is_cancelled && matches!(error, ProcessError::Cancelled)),
        }
        runs.census.wait_until_empty();
        assert_released(&fake, &board);
    }
}
