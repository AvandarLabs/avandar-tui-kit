//! A value computed again and again on a thread, with the latest one there to
//! read, and a slot for one-off requests between threads.

mod latest;
mod take_once;

use std::{
    fmt,
    sync::{Arc, OnceLock},
    time::Duration,
};

pub use latest::LatestValue;
pub use take_once::TakeOnce;

use crate::{
    cancel::CancelToken,
    error::TaskError,
    worker::{Worker, discard, run_caught},
};

/// How a watcher runs. Change the fields of a default value.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchSettings {
    /// Time between the end of one run and the start of the next. Default
    /// 1 s.
    pub interval: Duration,
    /// How long stopping waits for a run in progress. Default 2 s.
    pub stop_wait: Duration,
}

impl Default for WatchSettings {
    fn default() -> Self {
        Self {
            interval: Duration::from_secs(1),
            stop_wait: Duration::from_secs(2),
        }
    }
}

/// Whether a watcher still runs.
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq)]
pub enum WatchStatus {
    /// The thread computes values, or waits to.
    Running,
    /// Stopped by the app, or the thread ended because its work cancelled
    /// the token.
    ///
    /// A stop that was asked for counts, whether or not the thread has ended.
    /// A run that outlived [`WatchSettings::stop_wait`] can still publish a
    /// value, or panic and turn the status into [`Self::Panicked`].
    Stopped,
    /// Its work panicked. The latest value stays readable.
    Panicked {
        /// The panic's own text, which `Debug` does not show.
        message: Option<String>,
    },
}

impl fmt::Debug for WatchStatus {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Running => formatter.write_str("Running"),
            Self::Stopped => formatter.write_str("Stopped"),
            Self::Panicked { message } => formatter
                .debug_struct("Panicked")
                .field("message_length", &message.as_ref().map(String::len))
                .finish(),
        }
    }
}

/// A thread that keeps one value fresh.
///
/// Runs never overlap: a slow run delays the next one. Stopping wakes a
/// watcher that waits between runs at once. Dropping it stops it, and waits
/// up to [`WatchSettings::stop_wait`] for a run in progress.
///
/// ```
/// use avandar_tui_tasks::{Watch, WatchSettings};
///
/// # fn main() -> Result<(), avandar_tui_tasks::TaskError> {
/// let mut settings = WatchSettings::default();
/// settings.interval = std::time::Duration::from_secs(5);
///
/// let watch = Watch::start(settings, Some(0), |_token| Some(1))?;
/// assert!(watch.latest().is_some());
/// # Ok(())
/// # }
/// ```
pub struct Watch<T> {
    latest: LatestValue<T>,
    /// Set by the thread when its work panicked.
    panic: Arc<OnceLock<Option<String>>>,
    worker: Worker,
    is_stopped: bool,
    settings: WatchSettings,
}

impl<T: Send + Sync + 'static> Watch<T> {
    /// Starts the thread. It runs `compute` at once and then every interval.
    ///
    /// `initial` is what readers see before the first run ends: pass a value
    /// computed beforehand when the first frame needs one. `None` from
    /// `compute` keeps the value there is.
    ///
    /// # Errors
    ///
    /// [`TaskError::Start`] when the thread would not start.
    pub fn start(
        settings: WatchSettings,
        initial: Option<T>,
        compute: impl FnMut(&CancelToken) -> Option<T> + Send + 'static,
    ) -> Result<Self, TaskError> {
        let interval = settings.interval;
        let latest = LatestValue::new(initial);
        let panic = Arc::new(OnceLock::new());
        let (values, thread_panic) = (latest.clone(), Arc::clone(&panic));
        let worker = Worker::start("tasks-watch", move |token| {
            let mut compute = compute;
            let result = run_caught(|| {
                run_until_cancelled(interval, token, || {
                    if let Some(value) = compute(token) {
                        values.publish(value);
                    }
                });
            });
            if let Err(TaskError::Panicked { message }) = result {
                let _ = thread_panic.set(message);
            }
            discard(compute);
        })
        .map_err(|source| TaskError::Start { source });
        let worker = match worker {
            Ok(worker) => worker,
            Err(error) => {
                // Holds `initial`, whose destructor may panic.
                discard(latest);
                return Err(error);
            }
        };
        Ok(Self {
            latest,
            panic,
            worker,
            is_stopped: false,
            settings,
        })
    }

    /// The latest value.
    #[must_use]
    pub fn latest(&self) -> Option<Arc<T>> {
        self.latest.latest()
    }

    /// A handle to the latest value, for another thread.
    #[must_use]
    pub fn reader(&self) -> LatestValue<T> {
        self.latest.clone()
    }

    /// Whether the watcher still runs. It reads [`WatchStatus::Stopped`] as
    /// soon as a stop is asked for, which can be before a run in progress
    /// has ended.
    #[must_use]
    pub fn status(&self) -> WatchStatus {
        self.current_status()
    }

    /// Asks the thread to stop, waiting up to `stop_wait`. Safe to call
    /// twice.
    ///
    /// Returns whether the worker closure finished in that time. That is not
    /// a thread join: the thread, and the destructors of its thread-local
    /// values, may not have finished yet. After `false` the run in progress
    /// goes on, and can still publish a value or panic.
    pub fn stop(&mut self) -> bool {
        self.stop_and_wait()
    }
}

/// Runs `step` now and after every `interval`, until cancelled.
fn run_until_cancelled(interval: Duration, token: &CancelToken, mut step: impl FnMut()) {
    while !token.is_cancelled() {
        step();
        if token.wait_timeout(interval) {
            return;
        }
    }
}

impl<T> Watch<T> {
    fn current_status(&self) -> WatchStatus {
        // Read before the panic: the thread stores a panic before it ends, so
        // a panic is never shown as stopped.
        let has_ended = self.worker.has_ended();
        match self.panic.get() {
            Some(message) => WatchStatus::Panicked {
                message: message.clone(),
            },
            None if self.is_stopped || has_ended => WatchStatus::Stopped,
            None => WatchStatus::Running,
        }
    }

    fn stop_and_wait(&mut self) -> bool {
        self.is_stopped = true;
        self.worker.cancel();
        self.worker.wait(self.settings.stop_wait)
    }
}

impl<T> Drop for Watch<T> {
    fn drop(&mut self) {
        self.stop_and_wait();
    }
}

impl<T> fmt::Debug for Watch<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Watch")
            .field("status", &self.current_status())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;
    use crate::worker::refusal;

    const LONG: Duration = Duration::from_secs(60);

    /// Runs follow each other at once, and a stop may take a minute.
    fn create_eager_settings() -> WatchSettings {
        WatchSettings {
            interval: Duration::ZERO,
            stop_wait: LONG,
        }
    }

    /// A watcher whose every run says that it began and then waits for what
    /// the test sends.
    struct Gated {
        watch: Watch<i32>,
        has_begun: mpsc::Receiver<()>,
        answer_sender: mpsc::Sender<Option<i32>>,
    }

    impl Gated {
        fn start(initial: Option<i32>) -> Self {
            let (say_begun, has_begun) = mpsc::channel();
            let (answer_sender, answer_receiver) = mpsc::channel::<Option<i32>>();
            let watch = Watch::start(create_eager_settings(), initial, move |_| {
                let _ = say_begun.send(());
                answer_receiver.recv_timeout(LONG).ok().flatten()
            })
            .unwrap();
            has_begun.recv_timeout(LONG).unwrap();
            Self {
                watch,
                has_begun,
                answer_sender,
            }
        }

        /// Ends the run in progress. The next one begins only after its value
        /// is there to read.
        fn answer(&self, value: Option<i32>) {
            self.answer_sender.send(value).unwrap();
            self.has_begun.recv_timeout(LONG).unwrap();
        }
    }

    #[test]
    fn readers_see_the_initial_value_and_then_each_new_one() {
        let gated = Gated::start(Some(1));
        assert_eq!(gated.watch.latest().as_deref(), Some(&1));

        gated.answer(Some(2));
        assert_eq!(gated.watch.latest().as_deref(), Some(&2));

        gated.answer(None);
        assert_eq!(gated.watch.latest().as_deref(), Some(&2));
        assert_eq!(gated.watch.status(), WatchStatus::Running);
        drop(gated.answer_sender);
    }

    #[test]
    fn runs_follow_each_other_until_stopped() {
        let (send, receive) = mpsc::channel();
        let mut watch = Watch::start(create_eager_settings(), None, move |_| {
            let _ = send.send(());
            Some(())
        })
        .unwrap();

        for _ in 0..100 {
            receive.recv_timeout(LONG).unwrap();
        }

        assert!(watch.stop());
        assert_eq!(watch.status(), WatchStatus::Stopped);
    }

    #[test]
    fn a_stop_between_runs_does_not_wait_for_the_interval() {
        let settings = WatchSettings {
            interval: Duration::MAX,
            stop_wait: LONG,
        };
        let (send, receive) = mpsc::channel();
        let mut watch = Watch::start(settings, None::<()>, move |_| {
            let _ = send.send(());
            None
        })
        .unwrap();
        receive.recv_timeout(LONG).unwrap();

        assert!(watch.stop());
        assert!(watch.stop());
        assert_eq!(watch.status(), WatchStatus::Stopped);
        assert_eq!(receive.try_iter().count(), 0);
    }

    #[test]
    fn work_that_cancels_its_own_token_leaves_a_stopped_watcher() {
        let watch = Watch::start(create_eager_settings(), None::<()>, |token| {
            token.cancel();
            None
        })
        .unwrap();
        assert!(watch.worker.wait(LONG));

        assert_eq!(watch.status(), WatchStatus::Stopped);
    }

    #[test]
    fn a_stop_gives_up_on_a_run_that_does_not_end() {
        let mut gated = Gated::start(None);
        gated.watch.settings.stop_wait = Duration::ZERO;

        assert!(!gated.watch.stop());
        assert_eq!(gated.watch.status(), WatchStatus::Stopped);

        gated.watch.settings.stop_wait = LONG;
        drop(gated.answer_sender);
        assert!(gated.watch.stop());
    }

    #[test]
    fn a_run_is_told_to_stop() {
        let (send, receive) = mpsc::channel();
        // Asserted here and not in the work, where a panic would be caught.
        let (say_cancelled, was_cancelled) = mpsc::channel();
        let watch = Watch::start(create_eager_settings(), None::<()>, move |token| {
            let _ = send.send(());
            let _ = say_cancelled.send(token.wait_timeout(LONG));
            None
        })
        .unwrap();
        receive.recv_timeout(LONG).unwrap();

        drop(watch);

        assert_eq!(was_cancelled.recv_timeout(LONG), Ok(true));
        assert_eq!(
            receive.recv_timeout(LONG),
            Err(mpsc::RecvTimeoutError::Disconnected),
            "the closure is gone after a drop"
        );
    }

    #[test]
    fn a_panic_keeps_the_value_and_shows_in_the_status() {
        let mut watch = Watch::start(create_eager_settings(), Some(1), |_| {
            panic!("private words")
        })
        .unwrap();
        let reader = watch.reader();
        assert!(watch.worker.wait(LONG));

        assert_eq!(
            watch.status(),
            WatchStatus::Panicked {
                message: Some("private words".to_owned())
            }
        );
        assert_eq!(
            format!("{watch:?}"),
            "Watch { status: Panicked { message_length: Some(13) } }"
        );
        assert!(watch.stop());
        assert_ne!(watch.status(), WatchStatus::Stopped);
        drop(watch);
        assert_eq!(reader.latest().as_deref(), Some(&1));
    }

    #[test]
    fn a_thread_that_would_not_start_is_an_error_when_nothing_can_be_dropped() {
        struct Bomb;
        impl Drop for Bomb {
            fn drop(&mut self) {
                panic!("dropped");
            }
        }

        refusal::script(&[true]);
        let bomb = Bomb;
        let work = move |_: &CancelToken| {
            let _ = &bomb;
            None::<()>
        };
        assert!(matches!(
            Watch::start(create_eager_settings(), None, work),
            Err(TaskError::Start { .. })
        ));

        refusal::script(&[true]);
        let result = Watch::start(create_eager_settings(), Some(Bomb), |_| None);
        assert!(matches!(result, Err(TaskError::Start { .. })));
    }

    #[test]
    fn a_thread_that_would_not_start_is_an_error() {
        refusal::script(&[true]);

        let result = Watch::start(create_eager_settings(), None::<()>, |_| None);

        assert!(matches!(result, Err(TaskError::Start { .. })));
    }
}
