//! A request to stop, which background work can look at and wait on.

use std::{
    fmt,
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

/// Something that happens once and that threads can wait for.
#[derive(Default)]
pub(crate) struct Flag {
    is_set: Mutex<bool>,
    changed: Condvar,
}

impl Flag {
    /// Sets the flag and wakes every thread that waits for it.
    pub(crate) fn set(&self) {
        *self.lock() = true;
        self.changed.notify_all();
    }

    /// Whether the flag was set.
    pub(crate) fn is_set(&self) -> bool {
        *self.lock()
    }

    /// Waits until the flag is set, for at most `duration`. Returns whether it
    /// is set.
    pub(crate) fn wait_timeout(&self, duration: Duration) -> bool {
        let (is_set, _) = self
            .changed
            .wait_timeout_while(self.lock(), duration, |is_set| !*is_set)
            .unwrap_or_else(PoisonError::into_inner);
        *is_set
    }

    fn lock(&self) -> MutexGuard<'_, bool> {
        self.is_set.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl fmt::Debug for Flag {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Flag")
            .field("is_set", &self.is_set())
            .finish()
    }
}

/// A request to stop, shared between the owner of some work and the work.
///
/// Clones share one request. It cannot be taken back: new work gets a new
/// token.
#[derive(Debug, Clone, Default)]
pub struct CancelToken {
    request: Arc<Flag>,
}

impl CancelToken {
    /// A token nobody has cancelled.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Asks the work to stop and wakes anything in [`Self::wait_timeout`].
    pub fn cancel(&self) {
        self.request.set();
    }

    /// Whether the work was asked to stop.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.request.is_set()
    }

    /// Waits for `duration`, or until cancelled. Returns whether the token is
    /// cancelled. Use it in place of a sleep inside background work.
    #[must_use]
    pub fn wait_timeout(&self, duration: Duration) -> bool {
        self.request.wait_timeout(duration)
    }
}

#[cfg(test)]
mod tests {
    use std::{sync::mpsc, thread};

    use super::*;

    const LONG: Duration = Duration::from_secs(60);

    #[test]
    fn clones_share_one_request() {
        let token = CancelToken::new();
        let clone = token.clone();
        assert!(!clone.is_cancelled());

        token.cancel();

        assert!(clone.is_cancelled());
    }

    #[test]
    fn a_wait_ends_when_another_thread_cancels() {
        let token = CancelToken::new();
        let waiting = token.clone();
        let (say_cancelled, was_cancelled) = mpsc::channel();
        // No limit of its own, so only a wake-up can end this wait.
        thread::spawn(move || say_cancelled.send(waiting.wait_timeout(Duration::MAX)));

        token.cancel();

        assert_eq!(was_cancelled.recv_timeout(LONG), Ok(true));
    }

    #[test]
    fn a_cancelled_token_does_not_wait() {
        let token = CancelToken::new();
        token.cancel();

        assert!(token.wait_timeout(Duration::MAX));
    }

    #[test]
    fn a_wait_that_runs_out_says_nobody_cancelled() {
        assert!(!CancelToken::new().wait_timeout(Duration::ZERO));
    }
}
