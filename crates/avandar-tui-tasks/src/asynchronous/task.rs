//! At most one future at a time, for a check or a read the app starts now and
//! collects later.

use std::{fmt, sync::Arc};

use tokio::{runtime::Handle, task::JoinHandle};

use super::run_future_caught;
use crate::{
    error::TaskError,
    slot::Slot,
    task::{TaskStart, TaskStatus},
    worker::discard,
};

/// [`Task`](crate::Task) for a future. Runs it on the current runtime.
///
/// ```
/// use avandar_tui_tasks::{AsyncTask, TaskStart, TaskStatus};
///
/// # tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(async {
/// let mut task = AsyncTask::new();
/// assert_eq!(task.start(async { 6 * 7 }), TaskStart::Started);
///
/// // In an app this is one pass of its loop.
/// let answer = loop {
///     match task.collect() {
///         TaskStatus::Pending => tokio::task::yield_now().await,
///         TaskStatus::Finished(answer) => break answer,
///         other => panic!("no answer: {other:?}"),
///     }
/// };
/// assert_eq!(answer, 42);
/// # });
/// ```
pub struct AsyncTask<T> {
    pending: Option<Run<T>>,
}

struct Run<T> {
    answer: Arc<Slot<Result<T, TaskError>>>,
    /// Missing outside a runtime. The answer says so.
    future: Option<JoinHandle<()>>,
}

impl<T: Send + 'static> AsyncTask<T> {
    /// A task with nothing started.
    #[must_use]
    pub const fn new() -> Self {
        Self { pending: None }
    }

    /// Spawns `work`, unless earlier work is pending. Outside a runtime the
    /// next [`Self::collect`] reports [`TaskError::NoRuntime`].
    pub fn start(&mut self, work: impl Future<Output = T> + Send + 'static) -> TaskStart {
        if self.pending.is_some() {
            return TaskStart::AlreadyPending;
        }
        let Ok(runtime) = Handle::try_current() else {
            // Holds the app's values, whose destructors may panic.
            discard(work);
            let answer = Arc::new(Slot::new(Some(Err(TaskError::NoRuntime))));
            self.pending = Some(Run {
                answer,
                future: None,
            });
            return TaskStart::Started;
        };
        let answer = Arc::new(Slot::new(None));
        let future_answer = Arc::clone(&answer);
        let future = Some(runtime.spawn(async move {
            drop(future_answer.put(run_future_caught(work).await));
        }));
        self.pending = Some(Run { answer, future });
        TaskStart::Started
    }

    /// The result, if there is one. Not async, and never waits.
    pub fn collect(&mut self) -> TaskStatus<T> {
        let Some(run) = &self.pending else {
            return TaskStatus::Idle;
        };
        // Asked first: the answer is there before the future has ended.
        let has_ended = run.future.as_ref().is_none_or(JoinHandle::is_finished);
        let answer = match run.answer.take() {
            Some(answer) => answer,
            None if has_ended => Err(TaskError::Cancelled),
            None => return TaskStatus::Pending,
        };
        self.abort();
        match answer {
            Ok(result) => TaskStatus::Finished(result),
            Err(error) => TaskStatus::Failed(error),
        }
    }

    /// Whether work is running or its result is waiting.
    #[must_use]
    pub const fn is_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// Aborts the future and forgets its result.
    ///
    /// A finished future's ready, uncollected result is dropped on the calling
    /// thread, as in [`Task::cancel`](crate::Task::cancel). Its destructor must
    /// not block. If it panics, the hook runs there before the panic is caught.
    /// If the future is still running, the last owner drops the result.
    pub fn cancel(&mut self) {
        self.abort();
    }
}

impl<T> AsyncTask<T> {
    fn abort(&mut self) {
        if let Some(run) = self.pending.take() {
            if let Some(future) = run.future {
                future.abort();
            }
            discard(run.answer);
        }
    }
}

impl<T: Send + 'static> Default for AsyncTask<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Drop for AsyncTask<T> {
    /// Aborts without joining. The same destructor rules apply as on cancel.
    fn drop(&mut self) {
        self.abort();
    }
}

impl<T> fmt::Debug for AsyncTask<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AsyncTask")
            .field("is_pending", &self.pending.is_some())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use tokio::{runtime::Builder, sync::oneshot, task::yield_now};

    use super::*;
    use crate::asynchronous::testing::{DropSignal, LONG, on_both_runtimes, wait_until};

    /// Collects until there is something other than pending work.
    async fn wait_for_answer<T: Send + 'static>(task: &mut AsyncTask<T>) -> TaskStatus<T> {
        loop {
            match task.collect() {
                TaskStatus::Pending => yield_now().await,
                status => return status,
            }
        }
    }

    #[test]
    fn work_starts_once_and_its_result_is_returned_once() {
        on_both_runtimes(|| async {
            let (send, receive) = oneshot::channel();
            let mut task = AsyncTask::new();
            assert!(matches!(task.collect(), TaskStatus::Idle));

            assert_eq!(
                task.start(async { receive.await.unwrap() }),
                TaskStart::Started
            );
            assert!(matches!(task.collect(), TaskStatus::Pending));
            assert!(task.is_pending());
            assert_eq!(task.start(async { 0 }), TaskStart::AlreadyPending);

            send.send(7).unwrap();
            assert!(matches!(
                wait_for_answer(&mut task).await,
                TaskStatus::Finished(7)
            ));
            assert!(matches!(task.collect(), TaskStatus::Idle));
            assert!(!task.is_pending());
        });
    }

    #[test]
    fn a_cancelled_answer_is_never_taken_for_a_new_one() {
        on_both_runtimes(|| async {
            let mut task = AsyncTask::new();
            for _ in 0..100 {
                assert_eq!(task.start(async { "old" }), TaskStart::Started);
                yield_now().await;
                task.cancel();
                assert!(matches!(task.collect(), TaskStatus::Idle));

                assert_eq!(task.start(async { "new" }), TaskStart::Started);
                assert!(matches!(
                    wait_for_answer(&mut task).await,
                    TaskStatus::Finished("new")
                ));
            }
        });
    }

    #[test]
    fn a_panic_is_a_failure_with_its_message() {
        on_both_runtimes(|| async {
            let mut task = AsyncTask::<()>::new();
            let work = async {
                yield_now().await;
                panic!("text");
            };
            assert_eq!(task.start(work), TaskStart::Started);

            let status = wait_for_answer(&mut task).await;

            assert!(
                matches!(status, TaskStatus::Failed(TaskError::Panicked { message })
                if message.as_deref() == Some("text"))
            );
            assert!(!task.is_pending());
        });
    }

    #[test]
    fn a_cancel_and_a_drop_abort_the_future() {
        on_both_runtimes(|| async {
            for is_dropped in [false, true] {
                let (signal, mut was_dropped) = DropSignal::new();
                let mut task = AsyncTask::<()>::new();
                let work = async move {
                    let _signal = signal;
                    std::future::pending::<()>().await;
                };
                assert_eq!(task.start(work), TaskStart::Started);
                yield_now().await;

                if is_dropped {
                    drop(task);
                } else {
                    task.cancel();
                    assert!(!task.is_pending());
                }

                was_dropped.recv().await;
            }
        });
    }

    /// The panic hook is process-wide. Install it only in the isolated run.
    #[test]
    fn cancelling_a_finished_result_runs_its_panic_hook_here() {
        use std::{env, panic, process::Command, sync::mpsc, thread};

        const CHILD: &str = "TASKS_TEST_CANCEL_HOOK";
        struct Bomb;
        impl Drop for Bomb {
            fn drop(&mut self) {
                panic!("uncollected result");
            }
        }

        if env::var_os(CHILD).is_none() {
            let output = Command::new(env::current_exe().unwrap())
                .args(["--exact", "asynchronous::task::tests::cancelling_a_finished_result_runs_its_panic_hook_here"])
                .env(CHILD, "1")
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
            return;
        }

        on_both_runtimes(|| async {
            let mut task = AsyncTask::new();
            assert_eq!(task.start(async { Bomb }), TaskStart::Started);
            let future = task.pending.as_ref().unwrap().future.as_ref().unwrap();
            wait_until(|| future.is_finished()).await;
            let (send, receive) = mpsc::channel();
            let previous = panic::take_hook();
            panic::set_hook(Box::new(move |_| {
                let _ = send.send(thread::current().id());
            }));
            task.cancel();
            panic::set_hook(previous);
            assert_eq!(receive.try_recv(), Ok(thread::current().id()));
            assert!(matches!(task.collect(), TaskStatus::Idle));
        });
    }

    #[test]
    fn work_without_a_runtime_is_a_failure() {
        let mut task = AsyncTask::new();
        assert_eq!(task.start(async { 1 }), TaskStart::Started);
        assert!(matches!(
            task.collect(),
            TaskStatus::Failed(TaskError::NoRuntime)
        ));
        assert!(matches!(task.collect(), TaskStatus::Idle));

        let runtime = Builder::new_current_thread().build().unwrap();
        runtime.block_on(async {
            assert_eq!(task.start(std::future::pending()), TaskStart::Started);
        });
        assert!(matches!(task.collect(), TaskStatus::Pending));
        drop(runtime);
        assert!(matches!(
            task.collect(),
            TaskStatus::Failed(TaskError::Cancelled)
        ));
    }

    #[test]
    fn work_without_a_runtime_is_reported_when_it_cannot_be_dropped() {
        struct Bomb;
        impl Drop for Bomb {
            fn drop(&mut self) {
                panic!("dropped");
            }
        }
        let mut task = AsyncTask::new();
        let bomb = Bomb;

        assert_eq!(task.start(async move { drop(bomb) }), TaskStart::Started);

        assert!(matches!(
            task.collect(),
            TaskStatus::Failed(TaskError::NoRuntime)
        ));
    }

    /// An app's loop may run for as long as the app does without a pause.
    /// Tokio's own handles stop answering such a future after 128 results.
    #[test]
    fn a_future_that_never_pauses_can_collect_forever() {
        let runtime = Builder::new_multi_thread()
            .worker_threads(1)
            .build()
            .unwrap();
        runtime.block_on(async {
            let mut task = AsyncTask::new();
            let started = std::time::Instant::now();
            for number in 0..1_000 {
                assert_eq!(task.start(async move { number }), TaskStart::Started);
                let answer = loop {
                    match task.collect() {
                        TaskStatus::Pending => {
                            assert!(started.elapsed() < LONG, "gave up");
                            std::thread::yield_now();
                        }
                        TaskStatus::Finished(answer) => break answer,
                        status => panic!("no answer, but {status:?}"),
                    }
                };
                assert_eq!(answer, number);
            }
        });
    }
}
