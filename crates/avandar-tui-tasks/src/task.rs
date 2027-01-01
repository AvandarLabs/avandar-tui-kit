//! At most one piece of background work, for a check or a read the app starts
//! now and collects later.

use std::{fmt, time::Duration};

use crate::{
    cancel::CancelToken,
    error::TaskError,
    worker::{Run, Worker, wait_for_all},
};

/// What happened to a request to start.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskStart {
    /// The work is running.
    Started,
    /// Refused: earlier work is still pending or its result was not
    /// collected.
    AlreadyPending,
}

/// What [`Task::collect`] found.
#[must_use]
#[non_exhaustive]
#[derive(Debug)]
pub enum TaskStatus<T> {
    /// Nothing was started, or the result was already collected.
    Idle,
    /// The work is still running.
    Pending,
    /// The work finished. Returned once.
    Finished(T),
    /// The work ended without a result. Returned once.
    Failed(TaskError),
}

/// One cancellable piece of work on a thread of its own.
///
/// Two runs can overlap after a [`Self::cancel`]: work that must not overlap
/// with itself belongs in a lane of [`crate::JobLanes`].
///
/// ```
/// use avandar_tui_tasks::{Task, TaskStart, TaskStatus};
///
/// let mut task = Task::new();
/// assert_eq!(task.start(|_token| 6 * 7), TaskStart::Started);
///
/// // In an app this is one pass of its loop, which never waits here.
/// let answer = loop {
///     match task.collect() {
///         TaskStatus::Pending => std::thread::yield_now(),
///         TaskStatus::Finished(answer) => break answer,
///         other => panic!("no answer: {other:?}"),
///     }
/// };
/// assert_eq!(answer, 42);
/// ```
pub struct Task<T> {
    pending: Option<Run<T>>,
    /// Threads the app asks nothing of any more, and that may still run.
    earlier: Vec<Worker>,
    drop_wait: Duration,
}

impl<T: Send + 'static> Task<T> {
    /// A task with nothing started. Dropping it waits up to 500 ms for work
    /// that was cancelled to notice.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            pending: None,
            earlier: Vec::new(),
            drop_wait: Duration::from_millis(500),
        }
    }

    /// Changes how long a drop waits.
    #[must_use]
    pub const fn with_drop_wait(mut self, drop_wait: Duration) -> Self {
        self.drop_wait = drop_wait;
        self
    }

    /// Starts `work` on a new thread, unless earlier work is pending.
    ///
    /// `work` should look at the token between steps: a thread cannot be
    /// stopped from outside. A thread that cannot start is reported by the
    /// next [`Self::collect`].
    pub fn start(&mut self, work: impl FnOnce(&CancelToken) -> T + Send + 'static) -> TaskStart {
        if self.pending.is_some() {
            return TaskStart::AlreadyPending;
        }
        self.pending = Some(Run::start("tasks-task", work));
        TaskStart::Started
    }

    /// The result, if there is one. Never waits.
    pub fn collect(&mut self) -> TaskStatus<T> {
        let Some(run) = &self.pending else {
            return TaskStatus::Idle;
        };
        let Some(answer) = run.take_answer() else {
            return TaskStatus::Pending;
        };
        // The work is over, so it is not cancelled: a clone of its token may
        // still be in use.
        self.keep_for_drop(Run::finish);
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

    /// Cancels the work and forgets its result. It never joins the task's
    /// worker. New work may start at once.
    ///
    /// A result that is ready and not collected is dropped by whichever side
    /// lets go of it last, normally the thread that cancels or drops the task.
    /// Its destructor runs there, so it must not block: a cancel or a drop
    /// waits for it, and the drop wait does not bound that. A result that
    /// owns a [`crate::Watch`], for one, waits for that watcher's own
    /// `stop_wait`. If its destructor panics there, the panic is swallowed, but the panic
    /// hook has run on that thread. If the app's hook gives the terminal back,
    /// the app must set it up again afterwards.
    pub fn cancel(&mut self) {
        self.let_go();
    }
}

impl<T> Task<T> {
    /// Lets go of the pending work and keeps its thread for the drop.
    fn let_go(&mut self) {
        self.keep_for_drop(Run::let_go);
    }

    /// Ends the pending run with `end` and keeps the thread it hands back.
    fn keep_for_drop(&mut self, end: fn(Run<T>) -> Option<Worker>) {
        self.earlier.retain(|worker| !worker.has_ended());
        self.earlier.extend(self.pending.take().and_then(end));
    }
}

impl<T: Send + 'static> Default for Task<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Drop for Task<T> {
    /// Cancels pending work, then waits within the drop wait for the closure
    /// of every thread this task started to finish. What is left finishes
    /// unwatched. Work whose result was collected is not cancelled.
    ///
    /// This is not a thread join: a thread, and the destructors of its
    /// thread-local values, may not have finished when the drop returns.
    ///
    /// The drop wait covers only those threads. A result that is ready and not
    /// collected is dropped here first, and its destructor must not block.
    fn drop(&mut self) {
        self.let_go();
        wait_for_all(&self.earlier, self.drop_wait);
    }
}

impl<T> fmt::Debug for Task<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Task")
            .field("is_pending", &self.pending.is_some())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use std::{
        panic::panic_any,
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
            mpsc,
        },
        thread::{self, ThreadId},
    };

    use super::*;
    use crate::worker::refusal;

    const LONG: Duration = Duration::from_secs(60);

    fn wait_for_answer<T>(task: &Task<T>) {
        let run = task.pending.as_ref().unwrap();
        assert!(run.has_ended_within(LONG), "the work did not end");
    }

    /// Work that ends when it is cancelled and counts that it did.
    fn count_when_cancelled(num_ended: &Arc<AtomicUsize>) -> impl FnOnce(&CancelToken) + use<> {
        let num_ended = Arc::clone(num_ended);
        move |token| {
            if token.wait_timeout(LONG) {
                num_ended.fetch_add(1, Ordering::SeqCst);
            }
        }
    }

    #[test]
    fn work_starts_once_and_its_result_is_returned_once() {
        let (send, receive) = mpsc::channel();
        let mut task = Task::new();
        assert!(matches!(task.collect(), TaskStatus::Idle));

        assert_eq!(
            task.start(move |_| receive.recv().unwrap()),
            TaskStart::Started
        );
        assert!(matches!(task.collect(), TaskStatus::Pending));
        assert!(task.is_pending());
        assert_eq!(task.start(|_| 0), TaskStart::AlreadyPending);

        send.send(7).unwrap();
        wait_for_answer(&task);
        assert_eq!(task.start(|_| 0), TaskStart::AlreadyPending);
        assert!(matches!(task.collect(), TaskStatus::Finished(7)));
        assert!(matches!(task.collect(), TaskStatus::Idle));
        assert!(!task.is_pending());
    }

    #[test]
    fn a_cancelled_answer_is_never_taken_for_a_new_one() {
        let mut task = Task::new();
        // The first answer is there already, the second is still to come.
        assert_eq!(task.start(|_| "old, ready"), TaskStart::Started);
        wait_for_answer(&task);
        task.cancel();
        assert!(matches!(task.collect(), TaskStatus::Idle));

        let (send, receive) = mpsc::channel::<()>();
        let work = move |_: &CancelToken| {
            let _ = receive.recv();
            "old, late"
        };
        assert_eq!(task.start(work), TaskStart::Started);
        task.cancel();

        assert_eq!(task.start(|_| "new"), TaskStart::Started);
        drop(send);
        wait_for_answer(&task);
        assert!(task.earlier.iter().all(|worker| worker.wait(LONG)));

        assert!(matches!(task.collect(), TaskStatus::Finished("new")));
        assert!(matches!(task.collect(), TaskStatus::Idle));
    }

    #[test]
    fn a_panic_is_a_failure_with_the_message_it_had() {
        let number = 7;
        let mut task = Task::new();
        for (kind, expected) in [("text", Some("text")), ("made", Some("7")), ("other", None)] {
            let work = move |_: &CancelToken| match kind {
                "text" => panic!("text"),
                "made" => panic!("{number}"),
                _ => panic_any(1),
            };
            assert_eq!(task.start(work), TaskStart::Started);
            wait_for_answer(&task);

            let TaskStatus::Failed(TaskError::Panicked { message }) = task.collect() else {
                panic!("a panic has to be reported");
            };
            assert_eq!(message.as_deref(), expected);
            assert!(!task.is_pending());
        }
    }

    #[test]
    fn a_thread_that_would_not_start_is_reported_once() {
        refusal::script(&[true]);
        let mut task = Task::new();

        assert_eq!(task.start(|_| 1), TaskStart::Started);

        assert!(matches!(
            task.collect(),
            TaskStatus::Failed(TaskError::Start { .. })
        ));
        assert!(matches!(task.collect(), TaskStatus::Idle));
    }

    #[test]
    fn a_thread_that_would_not_start_is_reported_when_the_work_cannot_be_dropped() {
        struct Bomb;
        impl Drop for Bomb {
            fn drop(&mut self) {
                panic!("dropped");
            }
        }
        refusal::script(&[true]);
        let mut task = Task::new();
        let bomb = Bomb;

        let work = move |_: &CancelToken| drop(bomb);
        assert_eq!(task.start(work), TaskStart::Started);

        assert!(matches!(
            task.collect(),
            TaskStatus::Failed(TaskError::Start { .. })
        ));
    }

    #[test]
    fn collecting_a_result_does_not_cancel_the_work_that_made_it() {
        let mut task = Task::new();
        assert_eq!(task.start(CancelToken::clone), TaskStart::Started);
        wait_for_answer(&task);

        let TaskStatus::Finished(token) = task.collect() else {
            panic!("the work finished");
        };
        drop(task);

        assert!(!token.is_cancelled());
    }

    #[test]
    fn a_drop_waits_for_all_work_that_notices() {
        let num_ended = Arc::new(AtomicUsize::new(0));
        let mut task = Task::new().with_drop_wait(LONG);
        for _ in 0..3 {
            task.cancel();
            assert_eq!(
                task.start(count_when_cancelled(&num_ended)),
                TaskStart::Started
            );
        }

        drop(task);

        assert_eq!(num_ended.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn a_drop_gives_up_on_work_that_does_not_notice() {
        let (send, receive) = mpsc::channel::<()>();
        let (say_ended, has_ended) = mpsc::channel();
        let mut task = Task::new().with_drop_wait(Duration::from_millis(1));
        let work = move |_: &CancelToken| {
            let _ = receive.recv_timeout(LONG);
            say_ended.send(()).unwrap();
        };
        assert_eq!(task.start(work), TaskStart::Started);

        drop(task);

        assert!(has_ended.try_recv().is_err());
        drop(send);
        has_ended.recv_timeout(LONG).unwrap();
    }

    #[test]
    fn a_result_nobody_takes_may_panic_when_it_is_dropped() {
        struct Bomb;
        impl Drop for Bomb {
            fn drop(&mut self) {
                panic!("dropped");
            }
        }
        let mut task = Task::new();
        assert_eq!(task.start(|_| Bomb), TaskStart::Started);
        wait_for_answer(&task);

        task.cancel();

        assert!(!task.is_pending());
    }

    #[test]
    fn a_ready_result_nobody_takes_is_dropped_by_the_thread_that_cancels() {
        struct SayWhereDropped(mpsc::Sender<ThreadId>);
        impl Drop for SayWhereDropped {
            fn drop(&mut self) {
                let _ = self.0.send(thread::current().id());
            }
        }
        let (say_dropped, dropped_on) = mpsc::channel();
        let mut task = Task::new();
        let work = move |_: &CancelToken| SayWhereDropped(say_dropped);
        assert_eq!(task.start(work), TaskStart::Started);
        wait_for_answer(&task);

        task.cancel();

        assert_eq!(dropped_on.try_recv(), Ok(thread::current().id()));
    }

    #[test]
    fn debug_shows_only_whether_work_is_pending() {
        assert_eq!(
            format!("{:?}", Task::<String>::new()),
            "Task { is_pending: false, .. }"
        );
    }
}
