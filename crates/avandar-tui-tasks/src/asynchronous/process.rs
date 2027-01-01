//! A child that belongs to an async app.

use std::{
    fmt, io,
    process::Command,
    sync::{Arc, mpsc},
    time::Instant,
};

use tokio::{
    runtime::Handle,
    sync::{Notify, oneshot},
};

use crate::{
    cancel::CancelToken,
    process::{
        Process, ProcessError, ProcessLine, ProcessOutput, ProcessSettings,
        board::{Board, NextLine},
        run::drive,
        streams::IdleThread,
    },
    worker::{discard, run_caught},
};

/// [`Process`] for async code.
///
/// It is a [`Process`], driven on a thread of its own, which is started before
/// the child: limits, timeouts, cleanup and errors are the same. Dropping it,
/// or a future that holds it, cancels the run. That thread starts the cleanup
/// within 25 ms and waits at most the cleanup budget, and a reaper takes over
/// what is left. It does not wait any longer for an output stream that
/// something outside the group holds. None of this needs a free thread of
/// tokio's blocking pool.
///
/// A run that has a result is let go of, also while this value is still there.
/// There is no second try after `CleanupIncomplete`.
///
/// Each run also submits one blocking task to its Tokio runtime. That task may
/// queue. Once running, it occupies one thread of the blocking pool until the
/// run ends. If the runtime discards the task, it cancels the run. Only the
/// wake-up for [`next_line`](Self::next_line) and the result of
/// [`finish`](Self::finish) may wait for a free thread of that pool. Do not
/// block its last thread on them.
///
/// A runtime that is dropped waits for its blocking threads, so drop this
/// before the runtime. `shutdown_background` does not wait: an app that uses
/// it finishes its processes first.
pub struct AsyncProcess {
    board: Arc<Board>,
    cancel: CancelToken,
    has_news: Arc<Notify>,
    result: oneshot::Receiver<Result<ProcessOutput, ProcessError>>,
}

impl AsyncProcess {
    /// Starts `command` as [`Process::spawn`] does, with one more thread, which
    /// drives the run. The timeout starts now.
    ///
    /// # Errors
    ///
    /// [`ProcessError::NoRuntime`] outside a runtime, or
    /// [`ProcessError::Start`], also when a thread could not be started. No
    /// child is running then. When the system refuses tokio a thread, the
    /// app's panic hook has run on the calling thread. A busy blocking pool
    /// alone is no error.
    pub fn spawn(command: Command, settings: ProcessSettings) -> Result<Self, ProcessError> {
        let Ok(runtime) = Handle::try_current() else {
            // The command may hold the app's values, and dropping them may
            // panic.
            discard(command);
            return Err(ProcessError::NoRuntime);
        };
        // Asked for before the child is started, so a child is never left
        // without its supervisor, and a refusal leaves no child.
        let supervision = match start_supervision(&runtime) {
            Ok(supervision) => supervision,
            Err(error) => {
                discard(command);
                return Err(error);
            }
        };
        let process = Process::spawn(command, settings, Instant::now())?;
        Ok(Self::supervise(process, supervision))
    }

    /// Hands `process` to the thread that drives it from now on.
    fn supervise(process: Process, (supervisor, hand_over): Supervision) -> Self {
        let board = Arc::clone(process.board());
        let cancel = CancelToken::new();
        let has_news = Arc::new(Notify::new());
        let (sender, result) = oneshot::channel();
        let (running_guard, run_ended) = mpsc::channel();
        let driver = Driver {
            process,
            cancel: cancel.clone(),
            sender,
            has_news: NotifyOnDrop(Arc::clone(&has_news)),
            #[cfg(test)]
            after_look: None,
        };
        let drive_run = move || {
            driver.run();
            drop(running_guard);
        };
        let tie = RuntimeTie {
            cancel: cancel.clone(),
            run_ended,
        };
        release_tied(&hand_over, tie, || supervisor.give(drive_run));
        Self {
            board,
            cancel,
            has_news,
            result,
        }
    }

    /// As [`Process::child_pid`].
    #[must_use]
    pub fn child_pid(&self) -> Option<u32> {
        self.board.child_id()
    }

    /// The next line, or `None` once every stream has ended. Dropping this
    /// future loses no line. A reader that falls more than `num_lines_kept`
    /// lines behind misses the oldest ones.
    pub async fn next_line(&mut self) -> Option<ProcessLine> {
        loop {
            match self.board.next_line() {
                NextLine::Line(line) => return Some(line),
                NextLine::Over => return None,
                // News that came since the look above ends this at once.
                NextLine::NotYet => self.has_news.notified().await,
            }
        }
    }

    /// Waits for the end of the run. Lines nobody read are dropped.
    ///
    /// # Errors
    ///
    /// As [`run_process`](crate::run_process). After `CleanupIncomplete` the
    /// run is let go of, whether or not this was called: a reaper goes on, and
    /// on Unix it may collect the ended child without proof that what it
    /// started is gone. [`ProcessError::Cancelled`] when the runtime discarded
    /// the run's blocking task.
    pub async fn finish(mut self) -> Result<ProcessOutput, ProcessError> {
        let result = (&mut self.result).await;
        result.unwrap_or(Err(ProcessError::Cancelled))
    }
}

impl Drop for AsyncProcess {
    /// Cancels, never waits, and claims nothing.
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

impl fmt::Debug for AsyncProcess {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AsyncProcess")
            .field("child_pid", &self.child_pid())
            .field("state", &self.board.known().child)
            .finish_non_exhaustive()
    }
}

/// What the supervisor works on. The fields are dropped in this order, so
/// whoever waits for a line hears of every way out.
struct Driver {
    process: Process,
    cancel: CancelToken,
    sender: oneshot::Sender<Result<ProcessOutput, ProcessError>>,
    has_news: NotifyOnDrop,
    /// What a test does after every look at the run.
    #[cfg(test)]
    after_look: Option<Box<dyn Fn() + Send>>,
}

impl Driver {
    fn run(mut self) {
        let result = drive(&mut self.process, &self.cancel, true, || {
            #[cfg(test)]
            if let Some(after_look) = &self.after_look {
                after_look();
            }
            self.has_news.0.notify_one();
        });
        drop(self.sender.send(result));
    }
}

/// Ties a run to its runtime. A Tokio blocking task waits with it for the end
/// of the run. When the runtime discards that task, dropping this cancels the
/// run and waits for its cleanup.
struct RuntimeTie {
    cancel: CancelToken,
    /// Nothing is sent: this ends with the run.
    run_ended: mpsc::Receiver<()>,
}

impl Drop for RuntimeTie {
    fn drop(&mut self) {
        self.cancel.cancel();
        let _ = self.run_ended.recv();
    }
}

/// The thread that will drive a run, and where its runtime's task waits for
/// the tie.
type Supervision = (IdleThread, mpsc::Sender<RuntimeTie>);

/// Starts the thread that drives a run, and submits the blocking task that
/// ties it to `runtime`. Each ends when it is given nothing.
fn start_supervision(runtime: &Handle) -> Result<Supervision, ProcessError> {
    let supervisor =
        IdleThread::start("tasks-driver").map_err(|source| ProcessError::Start { source })?;
    let (hand_over, handed_over) = mpsc::channel::<RuntimeTie>();
    // Tokio panics when the system refuses a thread.
    run_caught(|| {
        runtime.spawn_blocking(move || {
            if let Ok(tie) = handed_over.recv() {
                let _ = tie.run_ended.recv();
            }
        })
    })
    .map_err(|_| ProcessError::Start {
        source: io::Error::other("no thread to follow the child"),
    })?;
    Ok((supervisor, hand_over))
}

/// Releases the driver, once the runtime's task has its tie.
fn release_tied(hand_over: &mpsc::Sender<RuntimeTie>, tie: RuntimeTie, release: impl FnOnce()) {
    // A runtime that has shut down discarded the task at once. The run is then
    // cancelled before the driver can decide anything.
    let sent = hand_over
        .send(tie)
        .inspect_err(|error| error.0.cancel.cancel());
    release();
    // Dropped last, because dropping a tie waits for the end of the run.
    drop(sent);
}

struct NotifyOnDrop(Arc<Notify>);

impl Drop for NotifyOnDrop {
    fn drop(&mut self) {
        self.0.notify_one();
    }
}

#[cfg(test)]
mod release_tests;
#[cfg(test)]
mod tests {
    use std::{
        sync::atomic::{AtomicU32, Ordering},
        time::Duration,
    };

    use super::*;
    use crate::{
        asynchronous::testing::{LONG, on_both_runtimes},
        process::{
            common::{Listener, create_fixture_command},
            tests::{count_looks_of_a_cancelled_run, start_with_an_open_stream},
        },
        worker::refusal,
    };

    #[test]
    fn a_run_whose_task_was_discarded_is_cancelled_before_its_driver_goes() {
        let listener = Listener::new();
        // It holds, so only the crate ends it.
        let command = create_fixture_command(&["hold", &listener.address(), "child"]);
        let settings = ProcessSettings {
            timeout: Some(Duration::ZERO),
            cleanup_budget: LONG,
            ..ProcessSettings::default()
        };
        let cancel = CancelToken::new();
        let (sender, mut result) = oneshot::channel();
        let (running_guard, run_ended) = mpsc::channel();
        let driver = Driver {
            process: Process::spawn(command, settings, Instant::now()).unwrap(),
            cancel: cancel.clone(),
            sender,
            has_news: NotifyOnDrop(Arc::new(Notify::new())),
            after_look: None,
        };
        // What a runtime that has shut down leaves: nobody takes the tie.
        let (hand_over, handed_over) = mpsc::channel();
        drop(handed_over);

        // The driver runs to its end at the moment it is released.
        release_tied(&hand_over, RuntimeTie { cancel, run_ended }, || {
            driver.run();
            drop(running_guard);
        });

        let result = result.try_recv().expect("the run has no result");
        assert!(
            matches!(result, Err(ProcessError::Cancelled)),
            "not {result:?}"
        );
    }

    #[test]
    fn abandoned_async_run_skips_extra_stream_wait() {
        let (process, after_look) = start_with_an_open_stream();
        let cancel = CancelToken::new();
        cancel.cancel();
        let (sender, mut result) = oneshot::channel();
        let num_looks = Arc::new(AtomicU32::new(0));
        let counter = Arc::clone(&num_looks);
        let driver = Driver {
            process,
            cancel,
            sender,
            has_news: NotifyOnDrop(Arc::new(Notify::new())),
            after_look: Some(Box::new(move || {
                after_look(counter.fetch_add(1, Ordering::Relaxed) + 1);
            })),
        };

        driver.run();

        let result = result.try_recv().expect("the run has no result");
        assert!(
            matches!(result, Err(ProcessError::Cancelled)),
            "not {result:?}"
        );
        // As many as under an owner that is gone, and fewer than under one that
        // is still there.
        let num_looks = num_looks.load(Ordering::Relaxed);
        assert_eq!(num_looks, count_looks_of_a_cancelled_run(true));
        assert!(num_looks < count_looks_of_a_cancelled_run(false));
    }

    #[test]
    fn a_thread_that_would_not_start_leaves_no_child() {
        // The one that drives the run, the one that owns the child, and one
        // for each output.
        for num_started in 0..4 {
            on_both_runtimes(|| async move {
                let mut script = vec![false; num_started];
                script.push(true);
                refusal::script(&script);
                // An attempt to start this would say that it was not found.
                let command = Command::new("avandar-tui-tasks-no-such-program");

                let error = AsyncProcess::spawn(command, ProcessSettings::default()).unwrap_err();

                let ProcessError::Start { source } = error else {
                    panic!("a refused thread is a failed start, not {error:?}");
                };
                assert_eq!(source.to_string(), "refused by the test");
            });
        }
    }
}
