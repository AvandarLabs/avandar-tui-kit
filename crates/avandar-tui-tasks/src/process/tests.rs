//! What a run comes to when the system does not play along, and when real
//! processes cannot be proved gone at first.

use std::{cell::Cell, process::ExitStatus, sync::Arc, thread};

use super::*;
use crate::{
    cancel::{CancelToken, Flag},
    process::{
        common::{Family, LONG, Listener, fixture},
        decision::{ChildState, Cleanup},
        fake::{FakeGroup, GatedGroup},
        group::Left,
    },
    worker::refusal,
};

const BUDGET: Duration = Duration::from_secs(1);

/// Settings without any stream.
fn silent() -> ProcessSettings {
    ProcessSettings {
        stdout: StreamMode::Discard,
        stderr: StreamMode::Discard,
        cleanup_budget: BUDGET,
        ..ProcessSettings::default()
    }
}

fn start_fake(fake: &FakeGroup, now: Instant) -> Process {
    Process::start(silent(), now, || Ok(fake.to_started())).unwrap()
}

fn ended() -> ChildState {
    ChildState::Ended(ExitStatus::default())
}

/// Polls at `now` until the status is one that `is_wanted`.
fn poll_until(
    process: &mut Process,
    now: Instant,
    is_wanted: impl Fn(&ProcessStatus) -> bool,
) -> ProcessStatus {
    let started = Instant::now();
    loop {
        let status = process.poll(now).status;
        if is_wanted(&status) {
            return status;
        }
        assert!(started.elapsed() < LONG, "still {status:?}");
        thread::yield_now();
    }
}

/// Waits until the keeper has said this about what is left.
fn wait_for_left(process: &Process, left: ProcessesLeft) {
    let started = Instant::now();
    while process.board.known().cleanup != Cleanup::Left(left) {
        assert!(started.elapsed() < LONG, "the keeper never said {left:?}");
        thread::yield_now();
    }
}

/// Waits until the keeper has proved that nothing is left.
fn wait_until_board_is_gone(board: &Board) {
    let started = Instant::now();
    while board.known().cleanup != Cleanup::Gone {
        assert!(started.elapsed() < LONG, "the keeper never finished");
        thread::yield_now();
    }
}

#[test]
fn a_run_without_a_clear_answer_ends_as_one_and_keeps_its_child() {
    let now = Instant::now();
    let fake = FakeGroup::new(&[ChildState::Unknown], &[Left::Nobody]);
    let mut process = start_fake(&fake, now);
    let _ = poll_until(&mut process, now, |status| {
        matches!(status, ProcessStatus::Unknown)
    });
    assert_eq!(process.next_deadline(), Some(now + BUDGET));

    let over = now + BUDGET;
    assert!(matches!(process.poll(over).status, ProcessStatus::Unknown));

    let status = process.poll(over + BUDGET).status;
    let ProcessStatus::Failed(ProcessError::CleanupIncomplete { left, run }) = status else {
        panic!("a cleanup without evidence is an error, not {status:?}");
    };
    assert_eq!(left, ProcessesLeft::Unknown);
    assert!(
        matches!(run.as_deref(), Some(Err(ProcessError::Wait { source }))
        if source.to_string() == "no clear answer")
    );
    assert_eq!(process.child_pid(), Some(42));

    fake.answer(ended(), Left::Nobody);
    let _ = poll_until(&mut process, over + BUDGET, |status| {
        matches!(status, ProcessStatus::Settled)
    });
    assert_eq!(process.child_pid(), None);
}

#[test]
fn no_line_comes_after_the_report_that_says_settled() {
    let now = Instant::now();
    let fake = FakeGroup::new(&[ended()], &[Left::Somebody]);
    let mut settings = silent();
    settings.num_lines_kept = 1;
    let mut process = Process::start(settings, now, || Ok(fake.to_started())).unwrap();
    process.kill(now);
    wait_for_left(&process, ProcessesLeft::Descendants);
    let _ = process.poll(now + BUDGET);
    let write = |process: &Process, text: &str| {
        process
            .board
            .keep_lines(ProcessStream::Stdout, vec![text.to_owned()]);
    };

    fake.answer(ended(), Left::Nobody);
    wait_until_board_is_gone(&process.board);
    write(&process, "dropped");
    write(&process, "queued");
    let report = process.poll(now + BUDGET);
    assert!(matches!(report.status, ProcessStatus::Settled));
    assert_eq!(report.lines.len(), 1);
    assert_eq!(report.lines[0].text, "queued");
    assert_eq!(report.num_dropped_lines, 1);

    write(&process, "after");
    write(&process, "later");
    let report = process.poll(now + BUDGET);
    assert_eq!(report.lines, [] as [ProcessLine; 0]);
    assert_eq!(report.num_dropped_lines, 0);
}

#[test]
fn output_after_a_drop_is_not_kept() {
    let fake = FakeGroup::new(&[ended()], &[Left::Nobody]);
    let mut settings = silent();
    settings.stdout = StreamMode::Capture;
    let process = Process::start(settings, Instant::now(), || Ok(fake.to_started())).unwrap();
    let board = Arc::clone(&process.board);
    board.keep_bytes(ProcessStream::Stdout, b"early");

    drop(process);
    board.keep_bytes(ProcessStream::Stdout, b"late");

    assert_eq!(board.take_output(ExitStatus::default()).stdout, b"");
}

/// Cancels a run whose child is gone while a stream stays open, and counts the
/// looks it takes to come to its result.
fn count_looks_of_a_cancelled_run(is_cancel_a_drop: bool) -> u32 {
    let fake = FakeGroup::new(&[ended()], &[Left::Nobody]);
    let gate = Arc::new(Flag::default());
    fake.answer_late(&gate);
    let mut settings = silent();
    // The fake has no output to read, so this stream never ends by itself.
    settings.stdout = StreamMode::Lines;
    let mut process = Process::start(settings, Instant::now(), || Ok(fake.to_started())).unwrap();
    let cancel = CancelToken::new();
    cancel.cancel();
    let num_looks = Cell::new(0);
    let board = Arc::clone(&process.board);

    let result = run::drive(&mut process, &cancel, is_cancel_a_drop, || {
        num_looks.set(num_looks.get() + 1);
        match num_looks.get() {
            // The first look came before the evidence. The next one has it.
            1 => {
                gate.set();
                wait_until_board_is_gone(&board);
            }
            // Ends the wait of an owner that is still there.
            3 => board.end_stream(ProcessStream::Stdout, None),
            _ => {}
        }
    });

    assert!(matches!(result, Err(ProcessError::Cancelled)));
    num_looks.get()
}

#[test]
fn only_a_dropped_owner_does_not_wait_for_an_open_stream() {
    assert_eq!(count_looks_of_a_cancelled_run(true), 2);
    assert!(count_looks_of_a_cancelled_run(false) >= 3);
}

#[test]
fn a_lost_child_is_reported_once() {
    let now = Instant::now();
    let fake = FakeGroup::new(&[ChildState::Lost], &[Left::Nobody]);
    let mut process = start_fake(&fake, now);

    let status = poll_until(&mut process, now, |status| {
        !matches!(status, ProcessStatus::Running)
    });

    assert!(matches!(status, ProcessStatus::Failed(ProcessError::Lost)));
    assert_eq!(process.child_pid(), None);
    process.kill(now);
    assert!(matches!(process.poll(now).status, ProcessStatus::Settled));
    drop(process);
    assert_eq!(fake.calls(), ["look"]);
}

#[test]
fn a_survivor_is_an_error_until_another_kill_ends_it() {
    let now = Instant::now();
    let fake = FakeGroup::new(&[ended()], &[Left::Somebody]);
    let mut process = start_fake(&fake, now);
    process.kill(now);
    wait_for_left(&process, ProcessesLeft::Descendants);

    let status = process.poll(now + BUDGET).status;
    let ProcessStatus::Failed(ProcessError::CleanupIncomplete { left, run }) = status else {
        panic!("a survivor is an error, not {status:?}");
    };
    assert_eq!(left, ProcessesLeft::Descendants);
    assert!(matches!(run.as_deref(), Some(Err(ProcessError::Cancelled))));
    assert!(matches!(
        process.poll(now + BUDGET).status,
        ProcessStatus::CleanupPending
    ));

    let later = now + LONG;
    process.kill(later);
    assert_eq!(process.next_deadline(), Some(later + BUDGET));
    assert!(matches!(
        process.poll(later + BUDGET).status,
        ProcessStatus::Failed(ProcessError::CleanupIncomplete { run: None, .. })
    ));
    assert!(!fake.calls().contains(&"collect"));

    fake.answer(ended(), Left::Nobody);
    process.kill(later);
    let _ = poll_until(&mut process, later, |status| {
        matches!(status, ProcessStatus::Settled)
    });
    assert_eq!(fake.calls().last(), Some(&"collect"));
}

#[test]
fn a_drop_gives_up_and_the_reaper_goes_on() {
    let fake = FakeGroup::new(&[ended()], &[Left::Somebody]);
    let mut process = start_fake(&fake, Instant::now());
    process.cleanup_budget = Duration::from_millis(1);
    let board = Arc::clone(&process.board);

    drop(process);

    assert_ne!(board.known().cleanup, Cleanup::Gone);
    fake.answer(ended(), Left::Nobody);
    board.wait_for_cleanup(LONG);
    assert_eq!(board.known().cleanup, Cleanup::Gone);
}

#[test]
fn an_answer_counts_however_late_it_comes() {
    let fake = FakeGroup::new(&[ended()], &[Left::Nobody]);
    let gate = Arc::new(Flag::default());
    fake.answer_late(&gate);
    let mut process = start_fake(&fake, Instant::now());
    process.cleanup_budget = Duration::from_millis(1);
    let board = Arc::clone(&process.board);

    // Returns while the first answer is still to come.
    drop(process);

    assert_ne!(board.known().cleanup, Cleanup::Gone);
    gate.set();
    board.wait_for_cleanup(LONG);
    assert_eq!(board.known().cleanup, Cleanup::Gone);
    // That answer was the first of the two clean looks: nothing began again.
    let calls = ["look", "end", "ask", "look", "ask", "collect"];
    assert_eq!(fake.calls(), calls);
}

#[test]
fn a_thread_that_would_not_start_leaves_no_child() {
    for num_started in 0..4 {
        let mut script = vec![false; num_started];
        script.push(true);
        refusal::script(&script);
        let settings = ProcessSettings {
            stdin: ProcessInput::Bytes(Vec::new()),
            ..ProcessSettings::default()
        };

        let result = Process::start(settings, Instant::now(), || {
            panic!("{num_started} threads are not enough for a child")
        });

        assert!(result.is_err());
    }
}

/// Starts a child with a grandchild, behind a gate that hides the end of both.
/// What the child writes to its output is captured.
fn start_gated(cleanup_budget: Duration, now: Instant) -> (Process, Family, Arc<Flag>) {
    let settings = ProcessSettings {
        stderr: StreamMode::Discard,
        cleanup_budget,
        ..ProcessSettings::default()
    };
    let listener = Listener::new();
    let mut command = fixture(&["parent", &listener.address(), "quiet"]);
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
        });
        Ok(Started { group, ..started })
    });
    let process = process.unwrap();
    let family = Family::accept(&listener);
    (process, family, gate)
}

#[test]
fn a_cleanup_that_came_back_incomplete_succeeds_when_asked_again() {
    let now = Instant::now();
    let (mut process, mut family, gate) = start_gated(BUDGET, now);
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
