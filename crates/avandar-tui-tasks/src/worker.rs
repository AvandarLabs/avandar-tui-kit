//! A named thread, the token that asks it to stop, and a flag that says it has
//! ended. Also how a panic in the app's code becomes a value.

use std::{
    any::Any,
    io, mem,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use crate::{
    cancel::{CancelToken, Flag},
    error::TaskError,
    slot::Slot,
};

/// Runs the app's code. A panic in it becomes a value.
///
/// Whatever the code was changing is not looked at again after a panic, which
/// is why unwinding through it is safe here.
pub fn run_caught<T>(work: impl FnOnce() -> T) -> Result<T, TaskError> {
    catch_unwind(AssertUnwindSafe(work)).map_err(|payload| TaskError::Panicked {
        message: payload_to_message(payload),
    })
}

/// Drops a value whose destructor is the app's and may panic.
pub fn discard<T>(value: T) {
    drop(run_caught(move || drop(value)));
}

fn payload_to_message(payload: Box<dyn Any + Send>) -> Option<String> {
    let payload = match payload.downcast::<String>() {
        Ok(message) => return Some(*message),
        Err(payload) => payload,
    };
    match payload.downcast::<&'static str>() {
        Ok(message) => Some((*message).to_owned()),
        Err(payload) => {
            // A panic can carry any value, so its destructor can panic too.
            // The second payload is leaked: dropping it could go on forever.
            if let Err(second) = catch_unwind(AssertUnwindSafe(|| drop(payload))) {
                mem::forget(second);
            }
            None
        }
    }
}

/// Sets the flag on every way out of the thread.
struct SetOnDrop(Arc<Flag>);

impl Drop for SetOnDrop {
    fn drop(&mut self) {
        self.0.set();
    }
}

/// A thread of this crate. Dropping it leaves the thread alone.
pub struct Worker {
    token: CancelToken,
    ended: Arc<Flag>,
    /// Told when a wait for this worker begins.
    #[cfg(test)]
    pub(crate) wait_started: Option<std::sync::mpsc::Sender<()>>,
}

impl Worker {
    /// Starts a thread called `name` that runs `work`.
    pub fn start(name: &str, work: impl FnOnce(&CancelToken) + Send + 'static) -> io::Result<Self> {
        // Shared with the thread, so that `work` is still here when no thread
        // starts. Its captures are the app's, and dropping them may panic.
        let unstarted_work = Arc::new(Slot::new(Some(work)));
        let thread_work = Arc::clone(&unstarted_work);
        let started = Self::spawn(name, move |token| {
            if let Some(work) = thread_work.take() {
                work(token);
            }
        });
        if started.is_err() {
            discard(unstarted_work.take());
        }
        started
    }

    fn spawn(name: &str, work: impl FnOnce(&CancelToken) + Send + 'static) -> io::Result<Self> {
        #[cfg(test)]
        refusal::next_start()?;
        let token = CancelToken::new();
        let ended = Arc::new(Flag::default());
        let thread_token = token.clone();
        let set_on_drop = SetOnDrop(Arc::clone(&ended));
        thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                // Declared first, so it is set after everything `work` holds
                // has been dropped.
                let _set_on_drop = set_on_drop;
                drop(run_caught(move || work(&thread_token)));
            })?;
        Ok(Self {
            token,
            ended,
            #[cfg(test)]
            wait_started: None,
        })
    }

    /// Asks the work to stop, without waiting.
    pub fn cancel(&self) {
        self.token.cancel();
    }

    /// Whether the work and everything it held are gone.
    pub fn has_ended(&self) -> bool {
        self.ended.is_set()
    }

    /// Waits for the worker closure to finish, for at most `limit`. Returns
    /// whether it did.
    ///
    /// This is not a thread join: the thread, and the destructors of its
    /// thread-local values, may not have finished yet.
    pub fn wait(&self, limit: Duration) -> bool {
        #[cfg(test)]
        if let Some(started) = &self.wait_started {
            let _ = started.send(());
        }
        self.ended.wait_timeout(limit)
    }
}

/// Waits for all of `workers` to end, for at most `limit` together.
pub fn wait_for_all<'worker>(workers: impl IntoIterator<Item = &'worker Worker>, limit: Duration) {
    let started = Instant::now();
    for worker in workers {
        worker.wait(limit.saturating_sub(started.elapsed()));
    }
}

/// A thread that gives one answer.
pub struct Run<T> {
    answer: Arc<Slot<Result<T, TaskError>>>,
    /// Missing when no thread started. The answer says why.
    worker: Option<Worker>,
}

impl<T: Send + 'static> Run<T> {
    /// Starts `work` on a thread called `name`.
    pub fn start(name: &str, work: impl FnOnce(&CancelToken) -> T + Send + 'static) -> Self {
        let answer = Arc::new(Slot::new(None));
        let thread_answer = Arc::clone(&answer);
        let started = Worker::start(name, move |token| {
            drop(thread_answer.put(run_caught(|| work(token))));
        });
        let worker = match started {
            Ok(worker) => Some(worker),
            Err(source) => {
                drop(answer.put(Err(TaskError::Start { source })));
                None
            }
        };
        Self { answer, worker }
    }
}

impl<T> Run<T> {
    /// A run that never got a thread: `error` is its answer.
    pub fn failed(error: TaskError) -> Self {
        Self {
            answer: Arc::new(Slot::new(Some(Err(error)))),
            worker: None,
        }
    }

    /// The answer, once.
    pub fn take_answer(&self) -> Option<Result<T, TaskError>> {
        self.answer.take()
    }

    /// Hands back the thread of a run whose answer was taken. Its token is
    /// left alone.
    pub fn finish(self) -> Option<Worker> {
        self.worker
    }

    /// Asks the work to stop, gives up its answer, and hands back the thread
    /// to wait for later.
    ///
    /// The side that lets go of an answer last drops it. That is this one when
    /// the work was faster.
    pub fn let_go(self) -> Option<Worker> {
        if let Some(worker) = &self.worker {
            worker.cancel();
        }
        discard(self.answer);
        self.worker
    }
}

#[cfg(test)]
impl<T> Run<T> {
    /// Has `started` told when a wait for this run's worker begins.
    pub(crate) fn report_wait(&mut self, started: std::sync::mpsc::Sender<()>) {
        self.worker.as_mut().expect("worker started").wait_started = Some(started);
    }

    /// Waits for the thread to end, if there is one.
    pub fn has_ended_within(&self, limit: Duration) -> bool {
        self.worker.as_ref().is_none_or(|worker| worker.wait(limit))
    }
}

/// Lets a test say which of the next thread starts fail.
#[cfg(test)]
pub mod refusal {
    use std::{cell::RefCell, collections::VecDeque, io};

    thread_local! {
        static SCRIPT: RefCell<VecDeque<bool>> = const { RefCell::new(VecDeque::new()) };
    }

    /// The next starts from this test's thread: `true` fails one. After the
    /// last entry every start works again.
    pub fn script(is_refused: &[bool]) {
        SCRIPT.with_borrow_mut(|script| script.extend(is_refused));
    }

    /// Fails when the script says so.
    pub fn next_start() -> io::Result<()> {
        if SCRIPT.with_borrow_mut(VecDeque::pop_front) == Some(true) {
            return Err(io::Error::other("refused by the test"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::{panic::panic_any, sync::mpsc};

    use super::*;

    const LONG: Duration = Duration::from_secs(60);

    /// A value whose destructor panics.
    struct Bomb;

    impl Drop for Bomb {
        fn drop(&mut self) {
            panic!("dropped");
        }
    }

    fn get_panic_message_from_work(work: impl FnOnce()) -> Option<String> {
        match run_caught(work) {
            Err(TaskError::Panicked { message }) => message,
            other => panic!("expected a panic, got {other:?}"),
        }
    }

    #[test]
    fn a_panic_becomes_its_message() {
        assert_eq!(
            get_panic_message_from_work(|| panic!("text")).as_deref(),
            Some("text")
        );
        let number = 7;
        assert_eq!(
            get_panic_message_from_work(|| panic!("number {number}")).as_deref(),
            Some("number 7")
        );
        assert_eq!(get_panic_message_from_work(|| panic_any(7)), None);
    }

    #[test]
    fn a_panic_that_carries_a_bomb_is_a_panic_without_a_message() {
        assert_eq!(get_panic_message_from_work(|| panic_any(Bomb)), None);
        discard(Bomb);
    }

    #[test]
    fn a_thread_has_a_name_and_says_when_it_ended() {
        let (send, receive) = mpsc::channel();
        // Asserted here and not in the work, where a panic would be caught.
        let (say_cancelled, was_cancelled) = mpsc::channel();
        let worker = Worker::start("tasks-test", move |token| {
            send.send(thread::current().name().map(str::to_owned))
                .unwrap();
            say_cancelled.send(token.wait_timeout(LONG)).unwrap();
        })
        .unwrap();

        assert_eq!(
            receive.recv_timeout(LONG).unwrap().as_deref(),
            Some("tasks-test")
        );
        assert!(!worker.wait(Duration::ZERO));
        worker.cancel();
        assert!(worker.wait(LONG));
        assert!(worker.has_ended());
        assert_eq!(was_cancelled.recv_timeout(LONG), Ok(true));
    }

    #[test]
    fn an_answer_nobody_takes_may_panic_when_it_is_dropped() {
        let (send, receive) = mpsc::channel::<()>();
        let run = Run::start("tasks-test", move |_| {
            let _ = receive.recv();
            Bomb
        });

        let worker = run.let_go().unwrap();
        drop(send);

        assert!(worker.wait(LONG));
    }

    #[test]
    fn a_thread_that_would_not_start_is_the_answer() {
        refusal::script(&[true]);
        let run = Run::start("tasks-test", |_| 1);

        assert!(run.has_ended_within(Duration::ZERO));
        assert!(matches!(
            run.take_answer(),
            Some(Err(TaskError::Start { .. }))
        ));
    }
}
