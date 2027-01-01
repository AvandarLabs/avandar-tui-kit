//! `run_process`: a run followed on a thread that may wait.

use std::{process::Command, sync::mpsc, thread, time::Duration};

use avandar_tui_tasks::{CancelToken, ProcessError, ProcessOutput, ProcessSettings, run_process};

use crate::{
    common::{Family, LONG, Listener, create_fixture_command},
    settings::create_patient_settings,
};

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
    let command = create_fixture_command(&["write", "to output", "to error"]);

    let output = run_process(command, create_patient_settings(), &CancelToken::new()).unwrap();

    assert!(output.status.success());
    assert_eq!(output.stdout, b"to output");
    assert_eq!(output.stderr, b"to error");
}

#[test]
fn a_run_on_this_thread_can_be_cancelled_from_another() {
    let listener = Listener::new();
    let command = create_fixture_command(&["parent", &listener.address(), "loud"]);
    let cancel = CancelToken::new();
    let run = start_run(command, create_patient_settings(), cancel.clone());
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

    let error = run_process(command, create_patient_settings(), &cancel).unwrap_err();

    assert!(matches!(error, ProcessError::Cancelled));
}

#[test]
fn a_run_on_this_thread_reads_the_clock_itself() {
    let listener = Listener::new();
    let command = create_fixture_command(&["hold", &listener.address(), "child"]);
    let mut settings = create_patient_settings();
    settings.timeout = Some(Duration::from_millis(1));

    let run = start_run(command, settings, CancelToken::new());

    let error = run.recv_timeout(LONG).expect("no result").unwrap_err();
    assert!(matches!(error, ProcessError::TimedOut { .. }));
}
