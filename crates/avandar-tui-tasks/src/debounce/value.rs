//! Waits for a value to hold still, and paces the attempts to act on it.

use std::time::{Duration, Instant};

/// How long a [`ValueDebouncer`] waits. Change the fields of a default value.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueDebounceSettings {
    /// How long a value has to stay the same. Default 3 s.
    pub window: Duration,
    /// How long to wait after a failed attempt. Default 3 s.
    pub retry_delay: Duration,
}

impl Default for ValueDebounceSettings {
    fn default() -> Self {
        Self {
            window: Duration::from_secs(3),
            retry_delay: Duration::from_secs(3),
        }
    }
}

/// Waits for a value to hold still, then says when to act on it and when to
/// try again.
///
/// ```
/// use std::time::Instant;
/// use avandar_tui_tasks::{ValueDebounceSettings, ValueDebouncer};
///
/// let settings = ValueDebounceSettings::default();
/// let start = Instant::now();
/// let settled = start + settings.window;
/// let mut signature = ValueDebouncer::new(settings);
///
/// signature.observe(&"abc", start);
/// assert!(!signature.is_due(start));
/// assert!(signature.is_due(settled));
///
/// signature.record_attempt(settled, true);
/// assert!(!signature.is_due(settled));
/// assert_eq!(signature.settled_value(settled), Some(&"abc"));
/// ```
#[derive(Debug, Clone)]
pub struct ValueDebouncer<T> {
    settings: ValueDebounceSettings,
    observed: Option<Observed<T>>,
}

/// The value there is now.
#[derive(Debug, Clone)]
struct Observed<T> {
    value: T,
    /// `None` when the window ends too far away to represent.
    settles_at: Option<Instant>,
    /// When the next attempt may be made. `None` once one has succeeded.
    due_at: Option<Instant>,
}

impl<T> Observed<T> {
    fn has_settled(&self, now: Instant) -> bool {
        self.settles_at.is_some_and(|settles_at| settles_at <= now)
    }
}

impl<T: Clone + PartialEq> ValueDebouncer<T> {
    /// A debouncer that has seen no value yet.
    #[must_use]
    pub const fn new(settings: ValueDebounceSettings) -> Self {
        Self {
            settings,
            observed: None,
        }
    }

    /// Records what the value is now. A different value starts the window
    /// again and is new work, even when it equals one handled before.
    pub fn observe(&mut self, value: &T, now: Instant) {
        if self
            .observed
            .as_ref()
            .is_some_and(|observed| observed.value == *value)
        {
            return;
        }
        let settles_at = now.checked_add(self.settings.window);
        self.observed = Some(Observed {
            value: value.clone(),
            settles_at,
            due_at: settles_at,
        });
    }

    /// The value, once it has held still for the window. It stays settled
    /// until a different one is observed.
    #[must_use]
    pub fn settled_value(&self, now: Instant) -> Option<&T> {
        self.observed
            .as_ref()
            .filter(|observed| observed.has_settled(now))
            .map(|observed| &observed.value)
    }

    /// Whether the settled value still needs an attempt and no retry delay is
    /// running.
    #[must_use]
    pub fn is_due(&self, now: Instant) -> bool {
        self.next_deadline().is_some_and(|due_at| due_at <= now)
    }

    /// Records an attempt. Success finishes this value. Failure starts the
    /// retry delay from `now`. Ignored when nothing has settled.
    ///
    /// It applies to the value observed now, whichever one was acted on. When
    /// an attempt runs on another thread while [`Self::observe`] goes on,
    /// record it only if every value observed since it started equals the one
    /// it acted on.
    pub fn record_attempt(&mut self, now: Instant, has_succeeded: bool) {
        let retry_at = now.checked_add(self.settings.retry_delay);
        if let Some(observed) = self
            .observed
            .as_mut()
            .filter(|observed| observed.has_settled(now))
        {
            observed.due_at = if has_succeeded { None } else { retry_at };
        }
    }

    /// The next moment `is_due` can turn true.
    ///
    /// An attempt that is running is not known here: until it is recorded, or
    /// a different value is observed, this stays in the past.
    #[must_use]
    pub fn next_deadline(&self) -> Option<Instant> {
        self.observed.as_ref()?.due_at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Duration = Duration::from_secs(3);
    const RETRY_DELAY: Duration = Duration::from_secs(5);
    const MOMENT: Duration = Duration::from_millis(1);
    const ALMOST_WINDOW: Duration = Duration::from_millis(2_999);
    const ALMOST_RETRY_DELAY: Duration = Duration::from_millis(4_999);

    fn create_debouncer() -> ValueDebouncer<&'static str> {
        ValueDebouncer::new(ValueDebounceSettings {
            window: WINDOW,
            retry_delay: RETRY_DELAY,
        })
    }

    #[test]
    fn a_value_settles_at_the_exact_end_of_its_window() {
        let start = Instant::now();
        let mut debouncer = create_debouncer();
        assert_eq!(debouncer.next_deadline(), None);
        assert_eq!(debouncer.settled_value(start), None);

        debouncer.observe(&"a", start);
        // Seeing the same value again does not start the window again.
        debouncer.observe(&"a", start + MOMENT);

        assert_eq!(debouncer.next_deadline(), Some(start + WINDOW));
        assert_eq!(debouncer.settled_value(start + ALMOST_WINDOW), None);
        assert!(!debouncer.is_due(start + ALMOST_WINDOW));
        assert_eq!(debouncer.settled_value(start + WINDOW), Some(&"a"));
        assert!(debouncer.is_due(start + WINDOW));
    }

    #[test]
    fn a_value_that_changes_back_is_new_work() {
        let start = Instant::now();
        let mut debouncer = create_debouncer();
        debouncer.observe(&"a", start);
        let settled = start + WINDOW;
        debouncer.record_attempt(settled, true);
        assert!(!debouncer.is_due(settled));

        debouncer.observe(&"b", settled);
        debouncer.observe(&"a", settled + MOMENT);

        assert_eq!(debouncer.settled_value(settled + WINDOW), None);
        assert!(debouncer.is_due(settled + MOMENT + WINDOW));
    }

    #[test]
    fn a_failed_attempt_is_due_again_after_the_delay() {
        let start = Instant::now();
        let mut debouncer = create_debouncer();
        debouncer.observe(&"a", start);
        // Nothing has settled yet, so this attempt does not count.
        debouncer.record_attempt(start, true);
        let settled = start + WINDOW;
        assert!(debouncer.is_due(settled));

        debouncer.record_attempt(settled, false);

        assert!(!debouncer.is_due(settled + ALMOST_RETRY_DELAY));
        assert_eq!(debouncer.next_deadline(), Some(settled + RETRY_DELAY));
        assert!(debouncer.is_due(settled + RETRY_DELAY));
        assert_eq!(debouncer.settled_value(settled), Some(&"a"));

        debouncer.record_attempt(settled + RETRY_DELAY, true);
        assert_eq!(debouncer.next_deadline(), None);
        assert_eq!(debouncer.settled_value(settled + RETRY_DELAY), Some(&"a"));
    }

    #[test]
    fn times_too_far_away_never_come() {
        let start = Instant::now();
        let mut debouncer = ValueDebouncer::new(ValueDebounceSettings {
            window: Duration::MAX,
            retry_delay: Duration::MAX,
        });
        debouncer.observe(&1, start);
        assert_eq!(debouncer.next_deadline(), None);
        assert_eq!(debouncer.settled_value(start + WINDOW), None);

        debouncer.settings.window = Duration::ZERO;
        debouncer.observe(&2, start);
        assert!(debouncer.is_due(start));
        debouncer.record_attempt(start, false);
        assert!(!debouncer.is_due(start + WINDOW));
    }
}
