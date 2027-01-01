//! Nothing this crate prints holds text that came from somewhere else.

#[cfg(feature = "process")]
mod common;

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
    use std::{error::Error, process::Command, time::Instant};

    use avandar_tui_tasks::{
        CancelToken, Process, ProcessError, ProcessInput, ProcessLine, ProcessSettings,
        ProcessStream, ProcessesLeft, StreamMode, run_process,
    };

    use super::{
        MARKER, assert_silent,
        common::{LONG, create_fixture_command},
    };

    /// Settings that hold the marker as the child's input. A test only runs
    /// into their waits when it has failed.
    fn create_settings() -> ProcessSettings {
        let mut settings = ProcessSettings::default();
        settings.stream_grace = LONG;
        settings.cleanup_budget = LONG;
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

    fn assert_silent_error(error: &ProcessError) {
        assert_silent(error);
        assert!(!error.to_string().contains(MARKER), "{error}");
        if let Some(source) = error.source() {
            assert!(!source.to_string().contains(MARKER), "{source}");
        }
    }

    #[test]
    fn processes_do_not_show_their_command_their_input_or_their_lines() {
        let mut settings = create_settings();
        settings.stdout = StreamMode::Lines;
        let mut command = create_fixture_command(&["write", MARKER, MARKER]);
        command.env("PRIVATE", MARKER);
        // The clock of the run stands still, so none of its waits ends while
        // the streams are still being read.
        let now = Instant::now();
        let mut process = Process::spawn(command, settings, now).unwrap();

        assert_silent(&process);
        let report = loop {
            let report = process.poll(now);
            assert_silent(&report);
            if !report.lines.is_empty() {
                break report;
            }
            assert!(now.elapsed() < LONG, "no line came");
            std::thread::yield_now();
        };

        let text = MARKER.to_owned();
        let stream = ProcessStream::Stdout;
        assert_eq!(report.lines, [ProcessLine { stream, text }]);
    }

    #[test]
    fn results_do_not_show_output() {
        let command = create_fixture_command(&["echo"]);
        let output = run_process(command, create_settings(), &CancelToken::new()).unwrap();
        assert_eq!(output.stdout, MARKER.as_bytes());

        assert_silent(&output);
        assert_silent_error(&ProcessError::CleanupIncomplete {
            left: ProcessesLeft::Unknown,
            run: Some(Box::new(Ok(output))),
        });
    }

    #[test]
    fn a_command_that_does_not_start_is_not_named() {
        let mut command = Command::new(MARKER);
        command.arg(MARKER).env("PRIVATE", MARKER);
        let mut elsewhere = create_fixture_command(&["exit", "0"]);
        elsewhere.current_dir(MARKER);

        for command in [command, elsewhere] {
            let error = Process::spawn(command, create_settings(), Instant::now()).unwrap_err();
            assert!(matches!(error, ProcessError::Start { .. }));
            assert_silent_error(&error);
        }
    }

    #[cfg(feature = "tokio")]
    #[test]
    fn async_processes_do_not_show_their_command() {
        use avandar_tui_tasks::AsyncProcess;

        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        runtime.block_on(async {
            let command = create_fixture_command(&["write", MARKER, MARKER]);
            assert_silent(&AsyncProcess::spawn(command, create_settings()).unwrap());
        });
    }
}

#[cfg(feature = "tokio")]
#[test]
fn async_forms_do_not_show_values_or_panics() {
    use avandar_tui_tasks::{AsyncTask, AsyncWatch, WatchSettings};

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    runtime.block_on(async {
        let mut task = AsyncTask::new();
        assert_eq!(task.start(async { MARKER }), TaskStart::Started);
        assert_silent(&task);

        let settings = WatchSettings::default();
        let watch = AsyncWatch::start(settings, Some(MARKER), || async { panic!("{MARKER}") });
        let watch = watch.unwrap();
        assert_silent(&watch);
        let started = Instant::now();
        while watch.status() == WatchStatus::Running {
            assert!(started.elapsed() < Duration::from_secs(600), "gave up");
            tokio::task::yield_now().await;
        }
        assert_silent(&watch);
    });
}
