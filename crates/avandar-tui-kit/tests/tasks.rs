//! The umbrella's features for background work reach the tasks crate.
#![cfg(feature = "tasks")]

use avandar_tui_kit::tasks::{Task, TaskStart};

#[test]
fn umbrella_tasks_reexport_is_usable() {
    let mut task = Task::new();
    assert_eq!(task.start(|_token| 1), TaskStart::Started);
    assert!(task.is_pending());
}

#[cfg(feature = "process")]
#[test]
fn the_process_feature_brings_child_processes() {
    use avandar_tui_kit::tasks::{Process, ProcessSettings};

    let command = std::process::Command::new("avandar-tui-kit-no-such-program");
    let now = std::time::Instant::now();
    assert!(Process::spawn(command, ProcessSettings::default(), now).is_err());
}

#[cfg(feature = "tokio")]
#[test]
fn the_tokio_feature_brings_the_async_forms() {
    use avandar_tui_kit::tasks::{AsyncTask, TaskError, TaskStatus};

    let mut task = AsyncTask::new();
    assert_eq!(task.start(async { 1 }), TaskStart::Started);
    assert!(matches!(
        task.collect(),
        TaskStatus::Failed(TaskError::NoRuntime)
    ));
}
