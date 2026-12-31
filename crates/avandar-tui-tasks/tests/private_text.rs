//! Nothing this crate prints holds text that came from somewhere else.

use std::{error::Error, fmt::Debug};

use avandar_tui_tasks::{
    InputQueue, LastGood, LatestValue, TakeOnce, Task, TaskError, TaskStart, TaskStatus,
    WatchStatus,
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
