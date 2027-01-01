//! What a run reads from its child, and what it writes to it.

use std::time::Instant;

use avandar_tui_tasks::{
    OutputOverflow, Process, ProcessError, ProcessInput, ProcessStream, StreamMode,
};

use super::{follow_at, run};
use crate::{common::create_fixture_command, settings::create_patient_settings};

#[test]
fn both_streams_are_read_past_their_limit() {
    let mut settings = create_patient_settings();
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
    let mut settings = create_patient_settings();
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
    let mut settings = create_patient_settings();
    settings.stdin = ProcessInput::Bytes(input.clone());
    settings.output_limit = input.len();

    let output = run(&["echo"], settings).unwrap();

    assert!(output.stdout == input && output.stderr == input);
    assert!(!output.is_stdout_truncated && !output.is_stderr_truncated);
}

#[test]
fn a_child_may_ignore_its_input() {
    let mut settings = create_patient_settings();
    settings.stdin = ProcessInput::Bytes(vec![0; 1_000_000]);

    let output = run(&["exit", "0"], settings).unwrap();

    assert!(output.status.success());
}

#[test]
fn lines_of_both_streams_come_as_they_are_read() {
    let mut settings = create_patient_settings();
    settings.stdout = StreamMode::Lines;
    settings.stderr = StreamMode::Lines;
    let command = create_fixture_command(&["write", "one\r\n\ntwo", "three\n"]);
    let mut process = Process::spawn(command, settings, Instant::now()).unwrap();

    let mut lines = Vec::new();
    let (output, num_dropped_lines) = follow_at(&mut process, Instant::now(), &mut lines);

    let texts_of = |stream| -> Vec<&str> {
        let lines = lines.iter().filter(|line| line.stream == stream);
        lines.map(|line| line.text.as_str()).collect()
    };
    assert_eq!(texts_of(ProcessStream::Stdout), ["one", "", "two"]);
    assert_eq!(texts_of(ProcessStream::Stderr), ["three"]);
    assert_eq!(num_dropped_lines, 0);
    assert_eq!(output.unwrap().stdout, b"");
}

#[test]
fn lines_nobody_has_room_for_are_counted() {
    let mut settings = create_patient_settings();
    settings.stdout = StreamMode::Lines;
    settings.num_lines_kept = 0;
    let command = create_fixture_command(&["write", "1\n2\n3\n4\n5", ""]);
    let mut process = Process::spawn(command, settings, Instant::now()).unwrap();

    let mut lines = Vec::new();
    let (output, num_dropped_lines) = follow_at(&mut process, Instant::now(), &mut lines);

    assert!(output.is_ok());
    assert_eq!((lines.len(), num_dropped_lines), (0, 5));
}
