//! The last successful reading, kept while a new one is on its way and when it
//! fails.

use std::fmt;

/// The last successful reading, whether a new one is on its way, and what
/// went wrong last time.
///
/// A failure never takes the reading away. This type reads nothing itself: the
/// app tells it what a task returned.
///
/// ```
/// use avandar_tui_tasks::LastGood;
///
/// let mut readings = LastGood::new();
/// readings.record_success(21);
/// readings.start_refresh();
/// readings.record_failure("the server did not answer");
///
/// assert_eq!(readings.get(), Some(&21));
/// assert_eq!(readings.failure(), Some("the server did not answer"));
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct LastGood<T> {
    value: Option<T>,
    is_refreshing: bool,
    failure: Option<String>,
}

impl<T> LastGood<T> {
    /// Nothing read yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            value: None,
            is_refreshing: false,
            failure: None,
        }
    }

    /// The last good reading.
    #[must_use]
    pub const fn get(&self) -> Option<&T> {
        self.value.as_ref()
    }

    /// The last good reading, to change in place when a setting changes how
    /// it is read.
    #[must_use]
    pub const fn get_mut(&mut self) -> Option<&mut T> {
        self.value.as_mut()
    }

    /// Whether a reading is on its way.
    #[must_use]
    pub const fn is_refreshing(&self) -> bool {
        self.is_refreshing
    }

    /// What the last failed reading said, until one succeeds.
    #[must_use]
    pub fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    /// A reading started. The old one and its failure note stay.
    pub const fn start_refresh(&mut self) {
        self.is_refreshing = true;
    }

    /// A reading was given up with nothing to replace it.
    pub const fn cancel_refresh(&mut self) {
        self.is_refreshing = false;
    }

    /// A reading succeeded: it replaces the old one and clears the failure.
    pub fn record_success(&mut self, value: T) {
        *self = Self {
            value: Some(value),
            is_refreshing: false,
            failure: None,
        };
    }

    /// A reading failed: the old one stays, with this note beside it.
    pub fn record_failure(&mut self, message: impl Into<String>) {
        self.is_refreshing = false;
        self.failure = Some(message.into());
    }
}

impl<T> Default for LastGood<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: fmt::Debug> fmt::Debug for LastGood<T> {
    /// The app wrote the failure note, so only its length is shown.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LastGood")
            .field("value", &self.value)
            .field("is_refreshing", &self.is_refreshing)
            .field("failure_length", &self.failure.as_ref().map(String::len))
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_keeps_the_reading_and_a_success_clears_the_failure() {
        let mut readings = LastGood::default();
        assert_eq!(readings.get(), None);

        readings.start_refresh();
        readings.record_success(1);
        assert!(!readings.is_refreshing());

        readings.start_refresh();
        readings.record_failure("no answer");
        assert_eq!(readings.get(), Some(&1));
        assert_eq!(readings.failure(), Some("no answer"));
        assert!(!readings.is_refreshing());

        readings.start_refresh();
        assert_eq!(readings.failure(), Some("no answer"));
        readings.record_success(2);
        assert_eq!(readings.get(), Some(&2));
        assert_eq!(readings.failure(), None);
    }

    #[test]
    fn a_cancelled_refresh_changes_nothing_else() {
        let mut readings = LastGood::new();
        readings.record_success(1);
        readings.record_failure("no answer");
        let before = readings.clone();

        readings.start_refresh();
        assert!(readings.is_refreshing());
        readings.cancel_refresh();

        assert_eq!(readings, before);
    }

    #[test]
    fn a_reading_can_be_changed_in_place() {
        let mut readings = LastGood::new();
        assert_eq!(readings.get_mut(), None);
        readings.record_success(vec![1, 2]);

        readings.get_mut().unwrap().reverse();

        assert_eq!(readings.get(), Some(&vec![2, 1]));
    }

    #[test]
    fn debug_shows_the_length_of_a_note() {
        let mut readings = LastGood::<i32>::new();
        readings.record_failure("words");

        assert_eq!(
            format!("{readings:?}"),
            "LastGood { value: None, is_refreshing: false, failure_length: Some(5) }"
        );
    }
}
