//! Real children of an app that runs on tokio.

#![cfg(all(feature = "process", feature = "tokio"))]

mod common;

use std::{process::Command, sync::mpsc, thread, time::Duration};

use avandar_tui_tasks::{AsyncProcess, ProcessError, ProcessSettings, ProcessStream, StreamMode};
use common::{Family, LONG, Listener, fixture};
use tokio::runtime::{Builder, Runtime};

fn create_runtimes() -> [Runtime; 2] {
    [Builder::new_current_thread(), Builder::new_multi_thread()]
        .map(|mut builder| builder.enable_time().build().unwrap())
}

/// The future's answer. A test whose answer never comes fails here.
async fn within<Answer>(future: impl Future<Output = Answer>) -> Answer {
    tokio::time::timeout(LONG, future)
        .await
        .expect("no answer came")
}

/// Settings whose waits a test only runs into when it has failed.
fn patient() -> ProcessSettings {
    let mut settings = ProcessSettings::default();
    settings.stream_grace = LONG;
    settings.cleanup_budget = LONG;
    settings
}

fn lines_from_stdout() -> ProcessSettings {
    let mut settings = patient();
    settings.stdout = StreamMode::Lines;
    settings
}

/// Accepts a child and its grandchild on a thread, so the runtime goes on.
async fn accept_family(listener: Listener) -> Family {
    let family = thread::spawn(move || Family::accept(&listener));
    while !family.is_finished() {
        tokio::task::yield_now().await;
    }
    family.join().unwrap()
}

#[test]
fn lines_come_first_and_the_result_after_them() {
    for runtime in create_runtimes() {
        runtime.block_on(async {
            let command = fixture(&["write", "one\ntwo", "error"]);
            let mut process = AsyncProcess::spawn(command, lines_from_stdout()).unwrap();

            let mut lines = Vec::new();
            while let Some(line) = within(process.next_line()).await {
                assert_eq!(line.stream, ProcessStream::Stdout);
                lines.push(line.text);
            }
            let output = within(process.finish()).await.unwrap();

            assert_eq!(lines, ["one", "two"]);
            assert!(output.status.success());
            assert_eq!(output.stderr, b"error");
        });
    }
}

#[test]
fn a_reader_that_was_dropped_loses_no_line() {
    for runtime in create_runtimes() {
        runtime.block_on(async {
            let listener = Listener::new();
            let address = listener.address();
            let command = fixture(&["parent", &address, "quiet"]);
            let mut settings = lines_from_stdout();
            // On Windows the grandchild holds the child's streams until the
            // job ends, so they only end once the grace is over.
            if cfg!(windows) {
                settings.stream_grace = Duration::from_millis(100);
            }
            let mut process = AsyncProcess::spawn(command, settings).unwrap();
            assert!(process.child_pid().is_some());
            let mut family = Family::accept(&listener);
            assert_eq!(within(process.next_line()).await.unwrap().text, "child");

            // Nothing was written yet, so this reader gives up.
            {
                let reader = std::pin::pin!(process.next_line());
                assert!(poll_once(reader).await.is_none());
            }
            family.child.write_line();

            let line = within(process.next_line()).await.unwrap();
            assert_eq!(line.text, "child was told to write");
            family.child.end_normally();
            assert_eq!(within(process.next_line()).await, None);
            assert!(within(process.finish()).await.is_ok());
            family.wait_until_gone();
        });
    }
}

/// The future's answer, if it has one right now.
async fn poll_once<Answer>(mut future: impl Future<Output = Answer> + Unpin) -> Option<Answer> {
    use std::{future::poll_fn, pin::Pin, task::Poll};

    poll_fn(|context| {
        Poll::Ready(match Pin::new(&mut future).poll(context) {
            Poll::Ready(answer) => Some(answer),
            Poll::Pending => None,
        })
    })
    .await
}

#[test]
fn a_timeout_ends_an_async_run() {
    for runtime in create_runtimes() {
        runtime.block_on(async {
            let listener = Listener::new();
            let mut settings = patient();
            settings.timeout = Some(Duration::from_millis(1));
            let command = fixture(&["hold", &listener.address(), "child"]);

            let process = AsyncProcess::spawn(command, settings).unwrap();
            let error = within(process.finish()).await;

            assert!(matches!(error, Err(ProcessError::TimedOut { .. })));
        });
    }
}

#[test]
fn a_drop_ends_the_child_and_what_it_started() {
    for runtime in create_runtimes() {
        let listener = Listener::new();
        let command = fixture(&["parent", &listener.address(), "loud"]);
        let _guard = runtime.enter();
        let process = AsyncProcess::spawn(command, patient()).unwrap();
        let mut family = Family::accept(&listener);
        assert!(family.child.is_alive() && family.grandchild.is_alive());

        drop(process);

        family.wait_until_gone();
    }
}

#[test]
fn an_aborted_future_ends_the_process_it_holds() {
    for runtime in create_runtimes() {
        runtime.block_on(async {
            let listener = Listener::new();
            let command = fixture(&["parent", &listener.address(), "loud"]);
            let run = tokio::spawn(async {
                AsyncProcess::spawn(command, patient())
                    .unwrap()
                    .finish()
                    .await
            });
            let mut family = accept_family(listener).await;

            run.abort();

            assert!(within(run).await.unwrap_err().is_cancelled());
            family.wait_until_gone();
        });
    }
}

#[test]
fn a_dropped_runtime_ends_the_processes_its_futures_hold() {
    for runtime in create_runtimes() {
        let listener = Listener::new();
        let command = fixture(&["parent", &listener.address(), "loud"]);
        let _run = runtime.spawn(async {
            AsyncProcess::spawn(command, patient())
                .unwrap()
                .finish()
                .await
        });
        let mut family = runtime.block_on(accept_family(listener));

        // A runtime waits for its blocking threads, so a run that does not
        // end would hold this drop for ever.
        let (send, receive) = mpsc::channel();
        thread::spawn(move || {
            drop(runtime);
            send.send(())
        });
        receive.recv_timeout(LONG).expect("the runtime did not end");

        family.wait_until_gone();
    }
}

#[test]
fn a_run_whose_runtime_never_ran_it_is_cancelled() {
    let runtime = Builder::new_current_thread().build().unwrap();
    let listener = Listener::new();
    let command = fixture(&["hold", &listener.address(), "child"]);
    let (open_gate, gate) = mpsc::channel::<()>();
    let (send, receive) = mpsc::channel();
    // This thread stays one of the runtime's after the runtime is gone, and a
    // runtime that has shut down takes no driver.
    runtime.spawn_blocking(move || {
        gate.recv_timeout(LONG).expect("the gate stayed shut");
        send.send(AsyncProcess::spawn(command, patient()))
    });
    runtime.shutdown_background();
    open_gate.send(()).unwrap();
    let mut process = receive.recv_timeout(LONG).expect("no process").unwrap();

    // The child was ended and collected on the way.
    assert_eq!(process.child_pid(), None);
    let [other, _] = create_runtimes();
    other.block_on(async {
        assert_eq!(within(process.next_line()).await, None);
        let error = within(process.finish()).await;
        assert!(matches!(error, Err(ProcessError::Cancelled)));
    });
}

#[test]
fn a_child_that_fails_to_start_holds_no_thread() {
    for runtime in create_runtimes() {
        let command = Command::new("avandar-tui-tasks-no-such-program");
        let guard = runtime.enter();
        let error = AsyncProcess::spawn(command, patient()).unwrap_err();
        drop(guard);
        assert!(matches!(error, ProcessError::Start { .. }));

        // A runtime waits for its blocking threads, so one that still waits
        // for a child would hold this drop for ever.
        let (send, receive) = mpsc::channel();
        thread::spawn(move || {
            drop(runtime);
            send.send(())
        });
        receive.recv_timeout(LONG).expect("the runtime did not end");
    }
}

#[test]
fn an_async_process_needs_a_runtime() {
    let error = AsyncProcess::spawn(fixture(&["exit", "0"]), patient()).unwrap_err();

    assert!(matches!(error, ProcessError::NoRuntime));
}
