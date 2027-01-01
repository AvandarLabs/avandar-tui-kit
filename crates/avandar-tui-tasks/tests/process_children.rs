//! Real children and grandchildren, through the public API.

#![cfg(feature = "process")]

mod common;

#[cfg(unix)]
#[path = "process_children/escapes.rs"]
mod escapes;
#[path = "process_children/output.rs"]
mod output;
#[path = "process_children/run.rs"]
mod run;
#[path = "common/settings.rs"]
mod settings;

use std::{
    io::ErrorKind,
    process::Command,
    thread,
    time::{Duration, Instant},
};

use avandar_tui_tasks::{
    Process, ProcessError, ProcessLine, ProcessOutput, ProcessSettings, ProcessStatus,
};
use common::{Family, LONG, Listener, create_fixture_command};
use settings::create_patient_settings;

/// Polls at `now` until the run has a result. Adds the lines to `lines` and
/// counts what was dropped.
///
/// The clock of the run stands still, so none of its waits ends while the
/// streams are still being read, however slow the machine is.
fn follow_at(
    process: &mut Process,
    now: Instant,
    lines: &mut Vec<ProcessLine>,
) -> (Result<ProcessOutput, ProcessError>, usize) {
    let mut num_dropped_lines = 0;
    let started = Instant::now();
    loop {
        let report = process.poll(now);
        lines.extend(report.lines);
        num_dropped_lines += report.num_dropped_lines;
        match report.status {
            ProcessStatus::Finished(output) => return (Ok(output), num_dropped_lines),
            ProcessStatus::Failed(error) => return (Err(error), num_dropped_lines),
            ProcessStatus::Running | ProcessStatus::Unknown => thread::yield_now(),
            status => panic!("no result, but {status:?}"),
        }
        assert!(started.elapsed() < LONG, "the run did not end");
    }
}

fn finish_at(process: &mut Process, now: Instant) -> Result<ProcessOutput, ProcessError> {
    follow_at(process, now, &mut Vec::new()).0
}

fn finish(process: &mut Process) -> Result<ProcessOutput, ProcessError> {
    finish_at(process, Instant::now())
}

/// Runs the fixture with these arguments to its result.
fn run(arguments: &[&str], settings: ProcessSettings) -> Result<ProcessOutput, ProcessError> {
    let mut process = Process::spawn(create_fixture_command(arguments), settings, Instant::now())?;
    finish(&mut process)
}

/// Starts a child with a grandchild of this kind.
fn start_family(kind: &str, settings: ProcessSettings) -> (Process, Family) {
    let listener = Listener::new();
    let command = create_fixture_command(&["parent", &listener.address(), kind]);
    let process = Process::spawn(command, settings, Instant::now()).unwrap();
    let mut family = Family::accept(&listener);
    assert!(family.child.is_alive() && family.grandchild.is_alive());
    (process, family)
}

#[test]
fn a_finished_child_leaves_its_status_and_its_output() {
    let command = create_fixture_command(&["write", "to output", "to error"]);
    let mut process = Process::spawn(command, create_patient_settings(), Instant::now()).unwrap();
    assert!(process.child_pid().is_some());

    let output = finish(&mut process).unwrap();

    assert!(output.status.success());
    assert_eq!(output.stdout, b"to output");
    assert_eq!(output.stderr, b"to error");
    assert!(!output.is_stdout_truncated && !output.is_stderr_truncated);
    assert!(!output.has_stream_left_open);
    assert_eq!(process.child_pid(), None);
    let status = process.poll(Instant::now()).status;
    assert!(matches!(status, ProcessStatus::Settled));
}

#[test]
fn a_failing_status_is_a_result() {
    let output = run(&["exit", "3"], create_patient_settings()).unwrap();

    assert_eq!(output.status.code(), Some(3));
}

#[test]
fn a_program_that_does_not_exist_does_not_start() {
    let command = Command::new("avandar-tui-tasks-no-such-program");

    let error = Process::spawn(command, create_patient_settings(), Instant::now()).unwrap_err();

    assert!(matches!(error, ProcessError::Start { source }
        if source.kind() == ErrorKind::NotFound));
}

#[test]
fn a_normal_end_ends_what_the_child_started() {
    let (mut process, mut family) = start_family("quiet", create_patient_settings());

    family.child.end_normally();
    // On Windows the grandchild holds the child's streams until the job ends,
    // so they do not end by themselves: the clock moves past the grace.
    let result = if cfg!(windows) {
        let grace_end = wait_for_grace(&mut process, Instant::now());
        finish_at(&mut process, grace_end)
    } else {
        finish(&mut process)
    };
    let output = result.unwrap();

    assert!(output.status.success());
    assert_eq!(output.stdout, b"child\n");
    family.wait_until_gone();
}

/// Polls at `now` until the child's own end is seen, which starts the grace.
/// Returns when that is over.
fn wait_for_grace(process: &mut Process, now: Instant) -> Instant {
    loop {
        assert!(matches!(process.poll(now).status, ProcessStatus::Running));
        if let Some(deadline) = process.next_deadline() {
            return deadline;
        }
        assert!(now.elapsed() < LONG, "the child's end was not seen");
        thread::yield_now();
    }
}

#[test]
fn a_child_out_of_time_is_ended_with_what_it_started() {
    let timeout = Duration::from_secs(3_600);
    let mut settings = create_patient_settings();
    settings.timeout = Some(timeout);
    let (mut process, mut family) = start_family("loud", settings);
    let deadline = process.next_deadline().unwrap();
    let almost_deadline = deadline.checked_sub(Duration::from_millis(1)).unwrap();
    assert!(matches!(
        process.poll(almost_deadline).status,
        ProcessStatus::Running
    ));
    assert_eq!(process.next_deadline(), Some(deadline));

    let _ = process.poll(deadline);
    let error = finish(&mut process).unwrap_err();

    assert!(matches!(error, ProcessError::TimedOut { timeout: time } if time == timeout));
    family.wait_until_gone();
}

#[test]
fn a_kill_ends_the_child_and_what_it_started() {
    let (mut process, mut family) = start_family("loud", create_patient_settings());

    process.kill(Instant::now());
    let error = finish(&mut process).unwrap_err();

    assert!(matches!(error, ProcessError::Cancelled));
    assert_eq!(process.child_pid(), None);
    family.wait_until_gone();
}

#[test]
fn a_drop_ends_the_child_and_what_it_started() {
    let (process, mut family) = start_family("loud", create_patient_settings());

    drop(process);

    family.wait_until_gone();
}

#[test]
fn a_stream_held_by_a_grandchild_is_read_until_the_grace_is_over() {
    let (mut process, mut family) = start_family("loud", create_patient_settings());
    let now = Instant::now();
    family.child.end_normally();
    let deadline = wait_for_grace(&mut process, now);
    assert_eq!(deadline, now + LONG);
    family.grandchild.write_line();

    let output = finish_at(&mut process, deadline).unwrap();

    assert!(output.status.success());
    assert_eq!(output.stdout, b"child\ngrandchild was told to write\n");
    assert!(!output.is_stdout_truncated && !output.has_stream_left_open);
    family.wait_until_gone();
}
