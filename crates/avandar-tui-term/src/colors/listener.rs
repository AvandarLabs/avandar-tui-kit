//! Tells the answer to a background query from what a person types.

use std::time::{Duration, Instant};
use std::{fmt, mem};

use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind};

use super::reply::Progress;
use super::{BackgroundColor, BackgroundSettings};

/// Picks the answer out of an app's own event loop.
/// [`InputReader`](crate::input::InputReader) has one inside. `Debug` says how
/// many events are held, and not which.
pub struct BackgroundListener {
    /// `None` for a window that never ends.
    window_end: Option<Instant>,
    max_hold: Duration,
    /// Answers that may still come, one for each query.
    num_awaited_answers: usize,
    progress: Progress,
    /// Events that may be a person's, until it is known.
    held_events: Vec<Event>,
    held_since: Instant,
    /// The key that was taken last. Its release goes the same way.
    last_taken_key: Option<KeyCode>,
    color: Option<BackgroundColor>,
}

impl BackgroundListener {
    /// Starts listening. `now` is when the query was written.
    #[must_use]
    pub fn new(now: Instant, settings: &BackgroundSettings) -> Self {
        Self {
            window_end: now.checked_add(settings.listen_window),
            max_hold: settings.max_hold,
            num_awaited_answers: 1,
            progress: Progress::Nothing,
            held_events: Vec::new(),
            held_since: now,
            last_taken_key: None,
            color: None,
        }
    }

    /// Takes one event and returns the ones the app should handle now, in
    /// order. Usually that is the same event.
    #[must_use]
    pub fn filter_event(&mut self, event: Event, now: Instant) -> Vec<Event> {
        let Event::Key(key) = event else {
            return vec![event];
        };
        if key.kind == KeyEventKind::Release {
            return self.filter_release(key);
        }
        if !self.is_listening(now) {
            return self.pass(key);
        }
        let progress = mem::replace(&mut self.progress, Progress::Nothing);
        if let Some(progress) = progress.advance(&key) {
            self.take(key, progress, now);
            return Vec::new();
        }
        // The key may still be the start of an answer itself.
        let mut events = self.release_held();
        if let Some(progress) = Progress::Nothing.advance(&key) {
            self.take(key, progress, now);
        } else {
            events.extend(self.pass(key));
        }
        events
    }

    /// Returns events that were held too long.
    #[must_use]
    pub fn tick(&mut self, now: Instant) -> Vec<Event> {
        let is_due = self.next_deadline().is_some_and(|deadline| now >= deadline);
        if is_due || !self.is_listening(now) {
            self.release_held()
        } else {
            Vec::new()
        }
    }

    /// When to call `tick` next. `None` when nothing is held.
    #[must_use]
    pub fn next_deadline(&self) -> Option<Instant> {
        if self.held_events.is_empty() {
            return None;
        }
        self.held_since.checked_add(self.max_hold)
    }

    /// Whether an answer would still be recognized.
    #[must_use]
    pub fn is_listening(&self, now: Instant) -> bool {
        self.num_awaited_answers > 0 && self.window_end.is_none_or(|end| now < end)
    }

    /// The color that arrived, once.
    pub const fn take_color(&mut self) -> Option<BackgroundColor> {
        self.color.take()
    }

    /// Goes on listening after another query, for the answers to both.
    pub(crate) fn expect_another(&mut self, now: Instant, settings: &BackgroundSettings) {
        self.num_awaited_answers += 1;
        self.window_end = now.checked_add(settings.listen_window);
        self.max_hold = settings.max_hold;
    }

    /// Gives up the held events without losing the place in an answer, so that
    /// its rest is still swallowed.
    pub(crate) fn take_held(&mut self) -> Vec<Event> {
        mem::take(&mut self.held_events)
    }

    pub(crate) const fn count_held(&self) -> usize {
        self.held_events.len()
    }

    /// Returns what is held and forgets an unfinished answer.
    fn release_held(&mut self) -> Vec<Event> {
        self.progress = Progress::Nothing;
        self.last_taken_key = None;
        self.take_held()
    }

    fn pass(&mut self, key: KeyEvent) -> Vec<Event> {
        let mut events = self.release_held();
        events.push(Event::Key(key));
        events
    }

    /// Holds or swallows a key that brought the answer to `progress`.
    fn take(&mut self, key: KeyEvent, progress: Progress, now: Instant) {
        self.last_taken_key = Some(key.code);
        self.progress = progress;
        if self.progress.is_answer() {
            self.held_events.clear();
        } else {
            if self.held_events.is_empty() {
                self.held_since = now;
            }
            self.held_events.push(Event::Key(key));
        }
        if let Progress::Complete(color) = self.progress {
            self.progress = Progress::Nothing;
            self.num_awaited_answers -= 1;
            self.color = color.or(self.color);
        }
    }

    /// A release goes where its press went, and never before it.
    fn filter_release(&mut self, release: KeyEvent) -> Vec<Event> {
        let is_press_held = self
            .held_events
            .iter()
            .any(|event| matches!(event, Event::Key(key) if key.code == release.code));
        if is_press_held {
            self.held_events.push(Event::Key(release));
            return Vec::new();
        }
        if self.last_taken_key == Some(release.code) {
            self.last_taken_key = None;
            return Vec::new();
        }
        vec![Event::Key(release)]
    }
}

impl fmt::Debug for BackgroundListener {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("BackgroundListener")
            .field("num_held_events", &self.held_events.len())
            .field("num_awaited_answers", &self.num_awaited_answers)
            .finish_non_exhaustive()
    }
}
