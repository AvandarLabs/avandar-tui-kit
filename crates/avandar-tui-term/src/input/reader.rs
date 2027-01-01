//! The reader an app's loop calls.

use std::time::{Duration, Instant};

use crossterm::event::{Event, KeyEvent, KeyEventKind};

use super::{CrosstermEvents, EventSource, KeyOrPaste};
use crate::error::TermError;

/// Reads the terminal's events.
pub struct InputReader<S = CrosstermEvents> {
    source: S,
}

impl InputReader {
    /// A reader of crossterm's events.
    #[must_use]
    pub const fn new() -> Self {
        Self::with_source(CrosstermEvents)
    }
}

impl Default for InputReader {
    fn default() -> Self {
        Self::new()
    }
}

impl<S: EventSource> InputReader<S> {
    /// A reader of the events of `source`.
    pub const fn with_source(source: S) -> Self {
        Self { source }
    }

    /// The next event within `wait`, or `None`. Every line break in a paste is
    /// `\n`.
    ///
    /// # Errors
    ///
    /// [`TermError::Read`] when the terminal cannot be read.
    pub fn next_event(&mut self, wait: Duration) -> Result<Option<Event>, TermError> {
        if !self.poll(wait)? {
            return Ok(None);
        }
        Ok(Some(match self.receive()? {
            Event::Paste(text) => Event::Paste(normalize_line_breaks(&text)),
            event => event,
        }))
    }

    /// The next key or paste within `wait`. `None` for the end of the wait and
    /// at once for a resize or any other event: draw, and call again.
    ///
    /// # Errors
    ///
    /// [`TermError::Read`] when the terminal cannot be read.
    pub fn next_input(&mut self, wait: Duration) -> Result<Option<KeyOrPaste>, TermError> {
        let deadline = self.source.now().checked_add(wait);
        loop {
            let remaining = calculate_remaining(deadline, self.source.now());
            match self.next_event(remaining)? {
                Some(Event::Key(key)) if key.kind == KeyEventKind::Release => {}
                Some(Event::Key(key)) => return Ok(Some(KeyOrPaste::Key(key))),
                Some(Event::Paste(text)) => return Ok(Some(KeyOrPaste::Paste(text))),
                _ => return Ok(None),
            }
        }
    }

    /// Throws away everything typed so far, without waiting for more, and says
    /// whether any key in it asked to quit. `is_force_quit` sees every press
    /// thrown away. Resizes and every other event are thrown away too, so draw
    /// afterwards.
    ///
    /// # Errors
    ///
    /// [`TermError::Read`] when the terminal cannot be read.
    pub fn discard_pending(
        &mut self,
        mut is_force_quit: impl FnMut(&KeyEvent) -> bool,
    ) -> Result<bool, TermError> {
        let mut has_force_quit = false;
        while self.poll(Duration::ZERO)? {
            if let Event::Key(key) = self.receive()?
                && key.kind != KeyEventKind::Release
            {
                has_force_quit |= is_force_quit(&key);
            }
        }
        Ok(has_force_quit)
    }

    fn poll(&mut self, wait: Duration) -> Result<bool, TermError> {
        self.source
            .poll(wait)
            .map_err(|source| TermError::Read { source })
    }

    /// Reads the event that `poll` promised.
    fn receive(&mut self) -> Result<Event, TermError> {
        self.source
            .read()
            .map_err(|source| TermError::Read { source })
    }
}

/// `text` with `\n` for every line break.
fn normalize_line_breaks(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// What is left until `deadline`. One too far away to express never comes.
fn calculate_remaining(deadline: Option<Instant>, now: Instant) -> Duration {
    deadline.map_or(Duration::MAX, |deadline| {
        deadline.saturating_duration_since(now)
    })
}
