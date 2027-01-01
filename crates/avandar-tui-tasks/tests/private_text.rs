//! Nothing this crate prints holds text that came from somewhere else.

use std::{
    error::Error,
    fmt::Debug,
    time::{Duration, Instant},
};

use avandar_tui_tasks::{
    InputQueue, JobLanes, JobRequest, JobSettings, JobStart, LastGood, LatestValue, TakeOnce, Task,
    TaskError, TaskStart, TaskStatus, WatchStatus,
};

const MARKER: &str = "private words";

fn assert_silent(value: &impl Debug) {
    let shown = format!("{value:?} {value:#?}");
    assert!(!shown.contains(MARKER), "{shown}");
}

fn create_panic() -> TaskError {
    TaskError::Panicked {
        message: Some(MARKER.to_owned()),
    }
}

#[test]
fn errors_do_not_quote_a_panic() {
    let error = create_panic();

    assert_silent(&error);
    assert!(!error.to_string().contains(MARKER));
    assert!(error.source().is_none());
}

#[test]
fn tasks_do_not_show_results_or_panics() {
    let mut task = Task::new();
    assert_eq!(task.start(|_| MARKER), TaskStart::Started);

    assert_silent(&task);
    assert_silent(&TaskStatus::<()>::Failed(create_panic()));
}

#[test]
fn readings_and_queues_do_not_show_notes_or_typed_text() {
    let mut readings = LastGood::<i32>::new();
    readings.record_failure(MARKER);
    assert_silent(&readings);

    let mut queue = InputQueue::new();
    queue.push(MARKER);
    queue.show(MARKER);
    assert_silent(&queue);
}

#[test]
fn shared_slots_and_watchers_do_not_show_what_they_hold() {
    assert_silent(&LatestValue::new(Some(MARKER)));
    let request = TakeOnce::new();
    assert_eq!(request.put(MARKER), None);
    assert_silent(&request);
    assert_silent(&WatchStatus::Panicked {
        message: Some(MARKER.to_owned()),
    });
}

#[test]
fn lanes_and_settlements_do_not_show_requests_or_panics() {
    let mut lanes = JobLanes::new(JobSettings::default(), |_: &str, _| panic!("{MARKER}"));
    let request = JobRequest::<_, &str, _>::new(0, MARKER).with_target(MARKER);
    assert!(matches!(lanes.start(request), JobStart::Accepted(_)));
    assert_silent(&lanes);

    let deadline = Instant::now() + Duration::from_secs(60);
    let settlement = loop {
        assert!(Instant::now() < deadline, "the job did not settle");
        match lanes.collect() {
            Some(settlement) => break settlement,
            None => std::thread::yield_now(),
        }
    };
    assert!(matches!(
        &settlement.result,
        Err(TaskError::Panicked { message: Some(message) }) if message == MARKER
    ));
    assert_silent(&settlement);
}

#[cfg(feature = "process")]
mod process {
    use avandar_tui_tasks::{ProcessInput, ProcessLine, ProcessSettings, ProcessStream};

    use super::{MARKER, assert_silent};

    /// Settings that hold the marker as the child's input.
    fn create_settings() -> ProcessSettings {
        let mut settings = ProcessSettings::default();
        settings.stdin = ProcessInput::Bytes(MARKER.as_bytes().to_vec());
        settings
    }

    #[test]
    fn input_and_lines_do_not_show_their_text() {
        assert_silent(&create_settings());
        assert_silent(&ProcessLine {
            stream: ProcessStream::Stderr,
            text: MARKER.to_owned(),
        });
    }
}
