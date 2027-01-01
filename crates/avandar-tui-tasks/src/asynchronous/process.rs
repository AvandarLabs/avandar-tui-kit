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
    },
    worker::{discard, run_caught},
};

/// [`Process`] for async code.
///
/// It is a [`Process`], driven on one thread of tokio's blocking pool: limits,
/// timeouts, cleanup and errors are the same. Dropping it, or a future that
/// holds it, cancels the run.
///
/// It holds one thread of tokio's blocking pool for the whole run. While no
/// thread is free, nothing follows the child: no timeout, no cleanup and no
/// wake-up for `next_line`. Once it has a thread, a cancel starts the cleanup
/// within 25 ms. That takes at most the cleanup budget. A dropped
/// `AsyncProcess` does not wait any longer for an output stream that something
/// outside the group holds.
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
    /// Starts `command` as [`Process::spawn`] does. The timeout starts now.
    ///
    /// # Errors
    ///
    /// [`ProcessError::NoRuntime`] outside a runtime, or
    /// [`ProcessError::Start`], also when no thread could be started. When
    /// the system refuses tokio a thread, the app's panic hook has run on the
    /// calling thread.
    pub fn spawn(command: Command, settings: ProcessSettings) -> Result<Self, ProcessError> {
        let Ok(runtime) = Handle::try_current() else {
            // The command may hold the app's values, and dropping them may
            // panic.
            discard(command);
            return Err(ProcessError::NoRuntime);
        };
        // The thread is asked for before the child is started, so a child is
        // never left without one.
        let hand_over = match start_driver_thread(&runtime) {
            Ok(hand_over) => hand_over,
            Err(error) => {
                discard(command);
                return Err(error);
            }
        };
        let process = Process::spawn(command, settings, Instant::now())?;
        let board = Arc::clone(process.board());
        let cancel = CancelToken::new();
        let has_news = Arc::new(Notify::new());
        let (sender, result) = oneshot::channel();
        let driver = Driver {
            process,
            cancel: cancel.clone(),
            sender,
            has_news: NotifyOnDrop(Arc::clone(&has_news)),
        };
        // A runtime that is shutting down takes no driver, and dropping it
        // here ends the child.
        drop(hand_over.send(driver));
        Ok(Self {
            board,
            cancel,
            has_news,
            result,
        })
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
    /// As [`run_process`](crate::run_process): after `CleanupIncomplete` a
    /// reaper goes on. [`ProcessError::Cancelled`] when the runtime went away
    /// first.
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

/// What the blocking thread works on. The fields are dropped in this order,
/// so whoever waits for a line hears of every way out, also of a runtime that
/// never ran this.
struct Driver {
    process: Process,
    cancel: CancelToken,
    sender: oneshot::Sender<Result<ProcessOutput, ProcessError>>,
    has_news: NotifyOnDrop,
}

impl Driver {
    fn run(mut self) {
        let result = drive(&mut self.process, &self.cancel, true, || {
            self.has_news.0.notify_one();
        });
        drop(self.sender.send(result));
    }
}

/// Asks for a blocking thread that drives whatever it is sent. It ends when
/// the sender is dropped without sending.
fn start_driver_thread(runtime: &Handle) -> Result<mpsc::Sender<Driver>, ProcessError> {
    let (hand_over, handed_over) = mpsc::channel::<Driver>();
    // Tokio panics when the system refuses a thread.
    run_caught(|| {
        runtime.spawn_blocking(move || {
            if let Ok(driver) = handed_over.recv() {
                driver.run();
            }
        })
    })
    .map_err(|_| ProcessError::Start {
        source: io::Error::other("no thread to follow the child"),
    })?;
    Ok(hand_over)
}

struct NotifyOnDrop(Arc<Notify>);

impl Drop for NotifyOnDrop {
    fn drop(&mut self) {
        self.0.notify_one();
    }
}
