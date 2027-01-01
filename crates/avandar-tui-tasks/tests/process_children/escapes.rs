//! What gets away from a run: a child somebody else collected, a grandchild
//! outside the group and a process of another user.

use std::{
    thread,
    time::{Duration, Instant},
};

use avandar_tui_tasks::{Process, ProcessError, ProcessStatus, StreamMode};

use super::{finish, start_family, wait_for_grace};
use crate::{
    common::{LONG, can_start_as_another_user},
    settings::create_patient_settings,
};

/// Polls until the child is collected, which is once nothing attached to it is
/// left.
fn wait_for_collection(process: &mut Process, now: Instant) {
    let started = Instant::now();
    while process.child_pid().is_some() {
        assert!(matches!(process.poll(now).status, ProcessStatus::Running));
        assert!(started.elapsed() < LONG, "the child was not collected");
        thread::yield_now();
    }
}

#[test]
fn a_child_that_something_else_collected_is_lost() {
    use rustix::process::{Pid, WaitOptions, waitpid};

    let (mut process, mut family) = start_family("loud", create_patient_settings());
    let child = Pid::from_raw(process.child_pid().unwrap().try_into().unwrap());
    family.child.end_normally();
    assert!(waitpid(child, WaitOptions::empty()).unwrap().is_some());

    let error = finish(&mut process).unwrap_err();

    assert!(matches!(error, ProcessError::Lost));
    assert_eq!(process.child_pid(), None);
    drop(process);
    assert!(family.grandchild.is_alive());
}

#[test]
fn a_grandchild_that_left_the_group_is_not_ended() {
    let mut settings = create_patient_settings();
    settings.stderr = StreamMode::Discard;
    let (mut process, mut family) = start_family("apart", settings);
    let now = Instant::now();
    process.kill(now);
    family.child.wait_until_closed();
    family.grandchild.write_line();

    // Nothing attached is left, and the stream is still open. It is given up
    // a second later.
    wait_for_collection(&mut process, now);
    assert!(matches!(process.poll(now).status, ProcessStatus::Running));
    let deadline = process.next_deadline().unwrap();
    assert_eq!(deadline, now + Duration::from_secs(1));
    let status = process.poll(deadline).status;

    assert!(matches!(
        status,
        ProcessStatus::Failed(ProcessError::Cancelled)
    ));
    assert!(family.grandchild.is_alive());
}

#[test]
fn a_stream_held_outside_the_group_is_reported_as_left_open() {
    let mut settings = create_patient_settings();
    settings.stderr = StreamMode::Discard;
    let (mut process, mut family) = start_family("apart", settings);
    family.child.end_normally();
    let grace_end = wait_for_grace(&mut process, Instant::now());
    let _ = process.poll(grace_end);

    wait_for_collection(&mut process, grace_end);
    assert!(matches!(
        process.poll(grace_end).status,
        ProcessStatus::Running
    ));
    let deadline = process.next_deadline().unwrap();
    assert_eq!(deadline, grace_end + Duration::from_secs(1));
    let status = process.poll(deadline).status;

    let ProcessStatus::Finished(output) = status else {
        panic!("the run is over, not {status:?}");
    };
    assert!(output.status.success());
    assert!(output.has_stream_left_open && output.is_stdout_truncated);
    assert!(family.grandchild.is_alive());
}

#[test]
fn a_survivor_of_another_user_is_an_incomplete_cleanup() {
    use avandar_tui_tasks::ProcessesLeft;

    if !can_start_as_another_user() {
        return;
    }
    let mut settings = create_patient_settings();
    settings.stdout = StreamMode::Discard;
    let (mut process, mut family) = start_family("other-user", settings);
    let mut now = Instant::now();
    let started = now;

    // Each time the whole budget is over at once. The first answers may come
    // from before the child itself was gone.
    loop {
        assert!(started.elapsed() < LONG, "the survivor was not noticed");
        process.kill(now);
        now += LONG;
        if let ProcessStatus::Failed(ProcessError::CleanupIncomplete { left, .. }) =
            process.poll(now).status
            && left == ProcessesLeft::Descendants
        {
            break;
        }
        thread::yield_now();
    }

    assert!(family.grandchild.is_alive());
    assert!(process.child_pid().is_some());
    family.grandchild.end_normally();
    while !matches!(process.poll(now).status, ProcessStatus::Settled) {
        assert!(started.elapsed() < LONG, "the end was not noticed");
        thread::yield_now();
    }
}
