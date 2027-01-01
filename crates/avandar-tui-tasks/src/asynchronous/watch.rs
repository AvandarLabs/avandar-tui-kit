//! A value computed again and again by a future, with the latest one there to
//! read.

use std::{
    fmt,
    sync::{Arc, OnceLock},
};

use tokio::{runtime::Handle, task::JoinHandle};

use super::run_future_caught;
use crate::{
    error::TaskError,
    watch::{LatestValue, WatchSettings, WatchStatus},
    worker::discard,
};

/// [`Watch`](crate::Watch) for an async computation.
///
/// Needs the runtime's timer. Without it the computation panics, and
/// [`Self::status`] says so.
pub struct AsyncWatch<T> {
    latest: LatestValue<T>,
    /// Set by the future when the computation panicked.
    panic: Arc<OnceLock<Option<String>>>,
    future: JoinHandle<()>,
    is_stopped: bool,
}

impl<T: Send + Sync + 'static> AsyncWatch<T> {
    /// Runs `compute` at once and then every interval, on the current runtime.
    ///
    /// `initial` is what readers see before the first run ends. `None` from
    /// `compute` keeps the value there is.
    ///
    /// # Errors
    ///
    /// [`TaskError::NoRuntime`] outside a runtime.
    pub fn start<Compute, Run>(
        settings: WatchSettings,
        initial: Option<T>,
        compute: Compute,
    ) -> Result<Self, TaskError>
    where
        Compute: FnMut() -> Run + Send + 'static,
        Run: Future<Output = Option<T>> + Send + 'static,
    {
        let Ok(runtime) = Handle::try_current() else {
            // Both hold the app's values, whose destructors may panic. Each is
            // dropped by itself, so that two panics do not meet.
            discard(initial);
            discard(compute);
            return Err(TaskError::NoRuntime);
        };
        let latest = LatestValue::new(initial);
        let panic = Arc::new(OnceLock::new());
        let runs = compute_forever(settings, latest.clone(), compute);
        let future_panic = Arc::clone(&panic);
        let future = runtime.spawn(async move {
            if let Err(TaskError::Panicked { message }) = run_future_caught(runs).await {
                let _ = future_panic.set(message);
            }
        });
        Ok(Self {
            latest,
            panic,
            future,
            is_stopped: false,
        })
    }

    /// The latest value.
    #[must_use]
    pub fn latest(&self) -> Option<Arc<T>> {
        self.latest.latest()
    }

    /// A handle to the latest value, for another thread or future.
    #[must_use]
    pub fn reader(&self) -> LatestValue<T> {
        self.latest.clone()
    }

    /// Whether the computation still runs. It is stopped as well when its
    /// runtime is gone.
    #[must_use]
    pub fn status(&self) -> WatchStatus {
        self.current_status()
    }

    /// Aborts the computation. `stop_wait` is not used.
    pub fn stop(&mut self) {
        self.abort();
    }
}

/// Runs never overlap: the next one starts an interval after this one ended.
async fn compute_forever<T, Run>(
    settings: WatchSettings,
    values: LatestValue<T>,
    mut compute: impl FnMut() -> Run + Send,
) where
    T: Send + Sync,
    Run: Future<Output = Option<T>> + Send,
{
    loop {
        if let Some(value) = compute().await {
            values.publish(value);
        }
        tokio::time::sleep(settings.interval).await;
    }
}

impl<T> AsyncWatch<T> {
    fn current_status(&self) -> WatchStatus {
        // Asked first: the message is there before the future has ended.
        let has_ended = self.is_stopped || self.future.is_finished();
        match self.panic.get() {
            Some(message) => WatchStatus::Panicked {
                message: message.clone(),
            },
            None if has_ended => WatchStatus::Stopped,
            None => WatchStatus::Running,
        }
    }

    fn abort(&mut self) {
        self.is_stopped = true;
        self.future.abort();
    }
}

impl<T> Drop for AsyncWatch<T> {
    fn drop(&mut self) {
        self.abort();
    }
}

impl<T> fmt::Debug for AsyncWatch<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AsyncWatch")
            .field("status", &self.current_status())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::{runtime::Builder, sync::mpsc};

    use super::*;
    use crate::asynchronous::testing::{DropSignal, on_both_runtimes, wait_until};

    fn create_settings(interval: Duration) -> WatchSettings {
        WatchSettings {
            interval,
            ..WatchSettings::default()
        }
    }

    #[test]
    fn readers_see_the_initial_value_and_then_each_new_one() {
        on_both_runtimes(|| async {
            let (say_begun, mut has_begun) = mpsc::unbounded_channel();
            let (answers, answer) = mpsc::unbounded_channel::<Option<i32>>();
            let answer = Arc::new(tokio::sync::Mutex::new(answer));
            let watch = AsyncWatch::start(create_settings(Duration::ZERO), Some(1), move || {
                let (say_begun, answer) = (say_begun.clone(), Arc::clone(&answer));
                async move {
                    say_begun.send(()).unwrap();
                    answer.lock().await.recv().await.flatten()
                }
            })
            .unwrap();
            has_begun.recv().await.unwrap();
            let reader = watch.reader();
            assert_eq!(reader.latest().as_deref(), Some(&1));

            for (value, expected) in [(Some(2), 2), (None, 2), (Some(3), 3)] {
                answers.send(value).unwrap();
                has_begun.recv().await.unwrap();
                assert_eq!(watch.latest().as_deref(), Some(&expected));
                assert_eq!(watch.status(), WatchStatus::Running);
            }

            drop(watch);
            assert_eq!(reader.latest().as_deref(), Some(&3));
        });
    }

    #[test]
    fn a_stop_ends_a_run_and_the_wait_between_runs() {
        on_both_runtimes(|| async {
            for is_waiting in [true, false] {
                let (signal, mut was_dropped) = DropSignal::new();
                let (say_begun, mut has_begun) = mpsc::unbounded_channel();
                let mut watch =
                    AsyncWatch::start(create_settings(Duration::MAX), None::<()>, move || {
                        let _ = &signal;
                        say_begun.send(()).unwrap();
                        async move {
                            if !is_waiting {
                                std::future::pending::<()>().await;
                            }
                            None
                        }
                    })
                    .unwrap();
                has_begun.recv().await.unwrap();

                watch.stop();
                watch.stop();

                was_dropped.recv().await;
                assert_eq!(watch.status(), WatchStatus::Stopped);
            }
        });
    }

    #[test]
    fn a_panic_keeps_the_value_and_shows_in_the_status() {
        on_both_runtimes(|| async {
            let mut num_runs = 0;
            let watch = AsyncWatch::start(create_settings(Duration::ZERO), None, move || {
                num_runs += 1;
                let number = num_runs;
                async move {
                    assert!(number < 3, "run {number}");
                    Some(number)
                }
            })
            .unwrap();

            wait_until(|| watch.status() != WatchStatus::Running).await;

            let message = Some("run 3".to_owned());
            assert_eq!(watch.status(), WatchStatus::Panicked { message });
            assert_eq!(watch.latest().as_deref(), Some(&2));
        });
    }

    #[test]
    fn a_runtime_without_a_timer_shows_in_the_status() {
        let runtime = Builder::new_current_thread().build().unwrap();
        runtime.block_on(async {
            let watch =
                AsyncWatch::start(create_settings(Duration::ZERO), None, || async { Some(1) })
                    .unwrap();

            wait_until(|| watch.status() != WatchStatus::Running).await;

            assert!(matches!(watch.status(), WatchStatus::Panicked { .. }));
            assert_eq!(watch.latest().as_deref(), Some(&1));
        });
    }

    #[test]
    fn a_missing_runtime_is_reported_when_nothing_can_be_dropped() {
        struct Bomb(bool);
        impl Drop for Bomb {
            fn drop(&mut self) {
                assert!(!self.0, "dropped");
            }
        }
        for (is_initial_armed, is_compute_armed) in [(true, false), (false, true), (true, true)] {
            let initial = Some(Bomb(is_initial_armed));
            let captured = Bomb(is_compute_armed);
            let compute = move || {
                let _ = &captured;
                async { None }
            };

            let started = AsyncWatch::start(create_settings(Duration::MAX), initial, compute);

            assert!(matches!(started, Err(TaskError::NoRuntime)));
        }
    }

    #[test]
    fn a_watcher_needs_a_runtime_and_stops_with_it() {
        let start =
            || AsyncWatch::start(create_settings(Duration::MAX), Some(1), || async { None });
        assert!(matches!(start(), Err(TaskError::NoRuntime)));

        let runtime = Builder::new_current_thread().enable_time().build().unwrap();
        let watch = runtime.block_on(async { start().unwrap() });
        assert_eq!(watch.status(), WatchStatus::Running);
        drop(runtime);

        assert_eq!(watch.status(), WatchStatus::Stopped);
        assert_eq!(watch.latest().as_deref(), Some(&1));
    }
}
