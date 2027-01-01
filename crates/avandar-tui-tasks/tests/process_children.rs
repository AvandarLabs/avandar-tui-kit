//! Real children and grandchildren, through the public API.

#![cfg(feature = "process")]

mod common;

use std::{
    io::ErrorKind,
    process::Command,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use avandar_tui_tasks::{
    CancelToken, OutputOverflow, Process, ProcessError, ProcessInput, ProcessLine, ProcessOutput,
    ProcessSettings, ProcessStatus, ProcessStream, StreamMode, run_process,
};
#[cfg(unix)]
use common::can_start_as_another_user;
use common::{Family, LONG, Listener, fixture};

/// Settings whose waits a test only runs into when it has failed.
fn patient() -> ProcessSettings {
    let mut settings = ProcessSettings::default();
    settings.stream_grace = LONG;
    settings.cleanup_budget = LONG;
    settings
}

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
    let mut process = Process::spawn(fixture(arguments), settings, Instant::now())?;
    finish(&mut process)
}

/// Starts a child with a grandchild of this kind.
fn start_family(kind: &str, settings: ProcessSettings) -> (Process, Family) {
    let listener = Listener::new();
    let command = fixture(&["parent", &listener.address(), kind]);
    let process = Process::spawn(command, settings, Instant::now()).unwrap();
    let mut family = Family::accept(&listener);
    assert!(family.child.is_alive() && family.grandchild.is_alive());
    (process, family)
}

#[test]
fn a_finished_child_leaves_its_status_and_its_output() {
    let command = fixture(&["write", "to output", "to error"]);
    let mut process = Process::spawn(command, patient(), Instant::now()).unwrap();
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
    let output = run(&["exit", "3"], patient()).unwrap();

    assert_eq!(output.status.code(), Some(3));
}

#[test]
fn a_program_that_does_not_exist_does_not_start() {
    let command = Command::new("avandar-tui-tasks-no-such-program");

    let error = Process::spawn(command, patient(), Instant::now()).unwrap_err();

    assert!(matches!(error, ProcessError::Start { source }
        if source.kind() == ErrorKind::NotFound));
}

#[test]
fn both_streams_are_read_past_their_limit() {
    let mut settings = patient();
    settings.output_limit = 1_000;

    let output = run(&["fill", "1000000"], settings).unwrap();

    assert!(output.status.success());
    assert_eq!(output.stdout, [b'o'; 1_000]);
    assert_eq!(output.stderr, [b'e'; 1_000]);
    assert!(output.is_stdout_truncated && output.is_stderr_truncated);
    assert!(!output.has_stream_left_open);
}

#[test]
fn output_past_the_limit_can_fail_the_run() {
    let mut settings = patient();
    settings.output_limit = 1_000;
    settings.stderr = StreamMode::Discard;
    settings.overflow = OutputOverflow::Fail;

    let exact = run(&["fill", "1000"], settings.clone()).unwrap();
    let error = run(&["fill", "1001"], settings).unwrap_err();

    assert_eq!(exact.stdout.len(), 1_000);
    assert!(matches!(
        error,
        ProcessError::OutputLimitExceeded {
            stream: ProcessStream::Stdout,
            limit: 1_000,
        }
    ));
}

#[test]
fn input_larger_than_a_pipe_arrives_whole() {
    let input: Vec<u8> = (0..=u8::MAX).cycle().take(300_000).collect();
    let mut settings = patient();
    settings.stdin = ProcessInput::Bytes(input.clone());
    settings.output_limit = input.len();

    let output = run(&["echo"], settings).unwrap();

    assert!(output.stdout == input && output.stderr == input);
    assert!(!output.is_stdout_truncated && !output.is_stderr_truncated);
}

#[test]
fn a_child_may_ignore_its_input() {
    let mut settings = patient();
    settings.stdin = ProcessInput::Bytes(vec![0; 1_000_000]);

    let output = run(&["exit", "0"], settings).unwrap();

    assert!(output.status.success());
}

#[test]
fn lines_of_both_streams_come_as_they_are_read() {
    let mut settings = patient();
    settings.stdout = StreamMode::Lines;
    settings.stderr = StreamMode::Lines;
    let command = fixture(&["write", "one\r\n\ntwo", "three\n"]);
    let mut process = Process::spawn(command, settings, Instant::now()).unwrap();

    let mut lines = Vec::new();
    let (output, num_dropped_lines) = follow_at(&mut process, Instant::now(), &mut lines);

    let of = |stream| -> Vec<&str> {
        let lines = lines.iter().filter(|line| line.stream == stream);
        lines.map(|line| line.text.as_str()).collect()
    };
    assert_eq!(of(ProcessStream::Stdout), ["one", "", "two"]);
    assert_eq!(of(ProcessStream::Stderr), ["three"]);
    assert_eq!(num_dropped_lines, 0);
    assert_eq!(output.unwrap().stdout, b"");
}

#[test]
fn lines_nobody_has_room_for_are_counted() {
    let mut settings = patient();
    settings.stdout = StreamMode::Lines;
    settings.num_lines_kept = 0;
    let command = fixture(&["write", "1\n2\n3\n4\n5", ""]);
    let mut process = Process::spawn(command, settings, Instant::now()).unwrap();

    let mut lines = Vec::new();
    let (output, num_dropped_lines) = follow_at(&mut process, Instant::now(), &mut lines);

    assert!(output.is_ok());
    assert_eq!((lines.len(), num_dropped_lines), (0, 5));
}

#[test]
fn a_normal_end_ends_what_the_child_started() {
    let (mut process, mut family) = start_family("quiet", patient());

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
    let mut settings = patient();
    settings.timeout = Some(timeout);
    let (mut process, mut family) = start_family("loud", settings);
    let deadline = process.next_deadline().unwrap();
    let almost = deadline.checked_sub(Duration::from_millis(1)).unwrap();
    assert!(matches!(
        process.poll(almost).status,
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
    let (mut process, mut family) = start_family("loud", patient());

    process.kill(Instant::now());
    let error = finish(&mut process).unwrap_err();

    assert!(matches!(error, ProcessError::Cancelled));
    assert_eq!(process.child_pid(), None);
    family.wait_until_gone();
}

#[test]
fn a_drop_ends_the_child_and_what_it_started() {
    let (process, mut family) = start_family("loud", patient());

    drop(process);

    family.wait_until_gone();
}

#[test]
fn a_stream_held_by_a_grandchild_is_read_until_the_grace_is_over() {
    let (mut process, mut family) = start_family("loud", patient());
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

/// Polls until the child is collected, which is once nothing attached to it is
/// left.
#[cfg(unix)]
fn wait_for_collection(process: &mut Process, now: Instant) {
    let started = Instant::now();
    while process.child_pid().is_some() {
        assert!(matches!(process.poll(now).status, ProcessStatus::Running));
        assert!(started.elapsed() < LONG, "the child was not collected");
        thread::yield_now();
    }
}

#[cfg(unix)]
#[test]
fn a_child_that_something_else_collected_is_lost() {
    use rustix::process::{Pid, WaitOptions, waitpid};

    let (mut process, mut family) = start_family("loud", patient());
    let child = Pid::from_raw(process.child_pid().unwrap().try_into().unwrap());
    family.child.end_normally();
    assert!(waitpid(child, WaitOptions::empty()).unwrap().is_some());

    let error = finish(&mut process).unwrap_err();

    assert!(matches!(error, ProcessError::Lost));
    assert_eq!(process.child_pid(), None);
    drop(process);
    assert!(family.grandchild.is_alive());
}

#[cfg(unix)]
#[test]
fn a_grandchild_that_left_the_group_is_not_ended() {
    let mut settings = patient();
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

#[cfg(unix)]
#[test]
fn a_stream_held_outside_the_group_is_reported_as_left_open() {
    let mut settings = patient();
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

#[cfg(unix)]
#[test]
fn a_survivor_of_another_user_is_an_incomplete_cleanup() {
    use avandar_tui_tasks::ProcessesLeft;

    if !can_start_as_another_user() {
        return;
    }
    let mut settings = patient();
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

/// Starts `run_process` on a thread of its own, so a run that never returns
/// fails its test. The result comes over the channel.
fn start_run(
    command: Command,
    settings: ProcessSettings,
    cancel: CancelToken,
) -> mpsc::Receiver<Result<ProcessOutput, ProcessError>> {
    let (send, receive) = mpsc::channel();
    thread::spawn(move || send.send(run_process(command, settings, &cancel)));
    receive
}

#[test]
fn a_run_on_this_thread_returns_its_result() {
    let command = fixture(&["write", "to output", "to error"]);

    let output = run_process(command, patient(), &CancelToken::new()).unwrap();

    assert!(output.status.success());
    assert_eq!(output.stdout, b"to output");
    assert_eq!(output.stderr, b"to error");
}

#[test]
fn a_run_on_this_thread_can_be_cancelled_from_another() {
    let listener = Listener::new();
    let command = fixture(&["parent", &listener.address(), "loud"]);
    let cancel = CancelToken::new();
    let run = start_run(command, patient(), cancel.clone());
    let mut family = Family::accept(&listener);

    cancel.cancel();

    let error = run.recv_timeout(LONG).expect("no result").unwrap_err();
    assert!(matches!(error, ProcessError::Cancelled));
    family.wait_until_gone();
}

#[test]
fn a_run_cancelled_before_its_start_starts_nothing() {
    let cancel = CancelToken::new();
    cancel.cancel();
    let command = Command::new("avandar-tui-tasks-no-such-program");

    let error = run_process(command, patient(), &cancel).unwrap_err();

    assert!(matches!(error, ProcessError::Cancelled));
}

#[test]
fn a_run_on_this_thread_reads_the_clock_itself() {
    let listener = Listener::new();
    let command = fixture(&["hold", &listener.address(), "child"]);
    let mut settings = patient();
    settings.timeout = Some(Duration::from_millis(1));

    let run = start_run(command, settings, CancelToken::new());

    let error = run.recv_timeout(LONG).expect("no result").unwrap_err();
    assert!(matches!(error, ProcessError::TimedOut { .. }));
}
