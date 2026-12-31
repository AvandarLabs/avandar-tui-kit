//! Two pure state machines. One waits for events to go quiet. The other waits
//! for a value to stop changing, and paces what is done about it.

mod value;

use std::time::{Duration, Instant};

pub use value::{ValueDebounceSettings, ValueDebouncer};

/// What [`Debouncer::tick`] found.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DebounceOutcome {
    /// Nothing is due.
    Ignored,
    /// The events went quiet. Returned once, and the debouncer is idle again.
    Settled,
}

/// Turns a burst of events into one, after they stop.
///
/// A window that ends exactly now has ended. A deadline too far away to
/// represent never comes.
///
/// ```
/// use std::time::{Duration, Instant};
/// use avandar_tui_tasks::{DebounceOutcome, Debouncer};
///
/// let start = Instant::now();
/// let mut saves = Debouncer::new(Duration::from_millis(300));
/// saves.record_event(start);
/// saves.record_event(start + Duration::from_millis(200));
///
/// let deadline = saves.next_deadline().unwrap();
/// assert_eq!(deadline, start + Duration::from_millis(500));
/// assert_eq!(saves.tick(deadline), DebounceOutcome::Settled);
/// ```
#[derive(Debug, Clone)]
pub struct Debouncer {
    window: Duration,
    deadline: Option<Instant>,
}

impl Debouncer {
    /// Settles once `window` has passed without an event.
    #[must_use]
    pub const fn new(window: Duration) -> Self {
        Self {
            window,
            deadline: None,
        }
    }

    /// An event arrived: the window starts again.
    pub fn record_event(&mut self, now: Instant) {
        self.deadline = now.checked_add(self.window);
    }

    /// When the window ends, or `None` with no event waiting.
    #[must_use]
    pub const fn next_deadline(&self) -> Option<Instant> {
        self.deadline
    }

    /// Settles when the window has ended.
    pub fn tick(&mut self, now: Instant) -> DebounceOutcome {
        if self.deadline.is_none_or(|deadline| deadline > now) {
            return DebounceOutcome::Ignored;
        }
        self.deadline = None;
        DebounceOutcome::Settled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Duration = Duration::from_millis(300);
    const ALMOST_WINDOW: Duration = Duration::from_millis(299);

    #[test]
    fn a_burst_settles_once_at_the_exact_end_of_the_window() {
        let start = Instant::now();
        let mut debouncer = Debouncer::new(WINDOW);
        assert_eq!(debouncer.tick(start), DebounceOutcome::Ignored);
        assert_eq!(debouncer.next_deadline(), None);

        debouncer.record_event(start);
        let last_event = start + ALMOST_WINDOW;
        debouncer.record_event(last_event);
        let end = last_event + WINDOW;

        assert_eq!(debouncer.next_deadline(), Some(end));
        assert_eq!(
            debouncer.tick(last_event + ALMOST_WINDOW),
            DebounceOutcome::Ignored
        );
        assert_eq!(debouncer.tick(end), DebounceOutcome::Settled);
        assert_eq!(debouncer.tick(end + WINDOW), DebounceOutcome::Ignored);
        assert_eq!(debouncer.next_deadline(), None);
    }

    #[test]
    fn a_window_too_long_to_represent_never_ends() {
        let start = Instant::now();
        let mut debouncer = Debouncer::new(Duration::MAX);

        debouncer.record_event(start);

        assert_eq!(debouncer.next_deadline(), None);
        assert_eq!(debouncer.tick(start + WINDOW), DebounceOutcome::Ignored);
    }
}
