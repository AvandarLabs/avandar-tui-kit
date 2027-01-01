//! The reader an app's loop calls.

use std::collections::VecDeque;
use std::io::Write;
use std::time::{Duration, Instant};
use std::{fmt, mem};

use crossterm::event::{Event, KeyEvent, KeyEventKind};

use super::burst::{Part, PressedKeys, Run, classify_event, normalize_line_breaks};
use super::{CrosstermEvents, EventSource, InputSettings, KeyOrPaste, PasteBurstSettings};
use crate::colors::{
    BackgroundColor, BackgroundListener, BackgroundSettings, write_background_query,
};
use crate::error::TermError;

/// Reads the terminal's events, joins pastes and catches the answer to a color
/// query. `Debug` says how many events are held, and not which.
pub struct InputReader<S = CrosstermEvents> {
    source: S,
    settings: InputSettings,
    /// Keys that turned out to be no paste. They come back first.
    returned: VecDeque<Event>,
    /// Events that were read and not looked at yet.
    unread: VecDeque<Event>,
    pressed_keys: PressedKeys,
    /// The last paste was cut, and more of it is waiting.
    is_paste_cut: bool,
    listener: Option<BackgroundListener>,
    late_background: Option<BackgroundColor>,
}

impl InputReader {
    /// A reader of crossterm's events with the platform's own settings.
    #[must_use]
    pub fn new() -> Self {
        Self::with_source(CrosstermEvents, InputSettings::default())
    }
}

impl Default for InputReader {
    fn default() -> Self {
        Self::new()
    }
}

impl<S: EventSource> InputReader<S> {
    /// A reader of the events of `source`.
    pub fn with_source(source: S, settings: InputSettings) -> Self {
        Self {
            source,
            settings,
            returned: VecDeque::new(),
            unread: VecDeque::new(),
            pressed_keys: PressedKeys::default(),
            is_paste_cut: false,
            listener: None,
            late_background: None,
        }
    }

    /// The settings, to change them while running. An app that turns pastes on
    /// later sets `paste_burst` here and calls
    /// [`TerminalGuard::set_paste_enabled`](crate::guard::TerminalGuard::set_paste_enabled).
    pub const fn settings_mut(&mut self) -> &mut InputSettings {
        &mut self.settings
    }

    /// The next event within `wait`, or `None`. Events held back earlier come
    /// first, in order. A burst arrives as one `Event::Paste`. An awaited color
    /// reply does not arrive at all.
    ///
    /// # Errors
    ///
    /// [`TermError::Read`] when the terminal cannot be read.
    pub fn next_event(&mut self, wait: Duration) -> Result<Option<Event>, TermError> {
        if let Some(event) = self.returned.pop_front() {
            return Ok(Some(event));
        }
        let Some(event) = self.read_within(wait)? else {
            return Ok(None);
        };
        Ok(self.join_paste(event))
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
        while self.poll(Duration::ZERO)? {
            self.receive()?;
        }
        let mut discarded = mem::take(&mut self.returned);
        discarded.append(&mut self.unread);
        if let Some(listener) = &mut self.listener {
            discarded.extend(listener.take_held());
        }
        self.is_paste_cut = false;
        let mut has_force_quit = false;
        for event in discarded {
            self.pressed_keys.note(&event);
            if let Event::Key(key) = event
                && key.kind != KeyEventKind::Release
            {
                has_force_quit |= is_force_quit(&key);
            }
        }
        Ok(has_force_quit)
    }

    /// Writes the background query and waits up to `settings.wait` for the
    /// answer. Everything else read meanwhile comes back from the next calls.
    /// After a `None`, a late answer is still caught for the rest of
    /// `settings.listen_window`.
    ///
    /// # Errors
    ///
    /// - [`TermError::Write`] when the query cannot be written.
    /// - [`TermError::Read`] when the terminal cannot be read.
    pub fn request_background(
        &mut self,
        writer: &mut impl Write,
        settings: &BackgroundSettings,
    ) -> Result<Option<BackgroundColor>, TermError> {
        write_background_query(writer)?;
        self.listen_for_background(settings);
        let deadline = self.source.now().checked_add(settings.wait);
        loop {
            if let Some(color) = self.late_background.take() {
                return Ok(Some(color));
            }
            let remaining = calculate_remaining(deadline, self.source.now());
            if remaining.is_zero() {
                return Ok(None);
            }
            self.wait_for_event(remaining)?;
        }
    }

    /// The color a late answer brought, once.
    pub const fn take_late_background(&mut self) -> Option<BackgroundColor> {
        self.late_background.take()
    }

    fn listen_for_background(&mut self, settings: &BackgroundSettings) {
        let now = self.source.now();
        self.late_background = None;
        self.release_expired_events();
        match &mut self.listener {
            // An earlier query may still be answered. Both answers are caught.
            Some(listener) if listener.is_listening(now) => listener.expect_another(now, settings),
            listener => *listener = Some(BackgroundListener::new(now, settings)),
        }
    }

    /// Turns `event` and the keys that are already there into a paste, if they
    /// are one. The other events are kept for the next calls.
    fn join_paste(&mut self, event: Event) -> Option<Event> {
        let is_continued = mem::take(&mut self.is_paste_cut);
        if let Event::Paste(text) = event {
            return Some(Event::Paste(normalize_line_breaks(&text)));
        }
        let part = classify_event(&event, &self.pressed_keys);
        self.pressed_keys.note(&event);
        let (Some(settings), Part::Character(character)) =
            (self.settings.paste_burst.clone(), part)
        else {
            return Some(event);
        };
        let mut run = Run::new(&settings, is_continued);
        run.push(event, Some(character));
        self.extend_run(&mut run, &settings);
        match run.finish() {
            Ok(text) => Some(Event::Paste(normalize_line_breaks(&text))),
            Err(events) => {
                self.returned.extend(events);
                self.returned.pop_front()
            }
        }
    }

    /// Adds every event that belongs to `run`, and only waits for more once it
    /// is a paste.
    fn extend_run(&mut self, run: &mut Run, settings: &PasteBurstSettings) {
        loop {
            let wait = if run.is_paste() {
                settings.max_gap
            } else {
                Duration::ZERO
            };
            // What was read is passed on before a failure: a terminal that
            // cannot be read says so again on the next call.
            let Ok(Some(event)) = self.read_within(wait) else {
                return;
            };
            let character = match classify_event(&event, &self.pressed_keys) {
                Part::Character(character) if !run.is_full() => Some(character),
                Part::Release => None,
                part => {
                    self.is_paste_cut = run.is_paste() && part != Part::Other;
                    self.unread.push_front(event);
                    return;
                }
            };
            self.pressed_keys.note(&event);
            run.push(event, character);
        }
    }

    /// The next event within `wait` that is no part of a color reply.
    fn read_within(&mut self, wait: Duration) -> Result<Option<Event>, TermError> {
        let deadline = self.source.now().checked_add(wait);
        loop {
            if let Some(event) = self.unread.pop_front() {
                return Ok(Some(event));
            }
            let remaining = calculate_remaining(deadline, self.source.now());
            let was_event_read = self.wait_for_event(remaining)?;
            if remaining.is_zero() && !was_event_read {
                return Ok(self.unread.pop_front());
            }
        }
    }

    /// Reads one event, or waits until the time is up or a held event is due.
    /// Says whether it read one.
    fn wait_for_event(&mut self, wait: Duration) -> Result<bool, TermError> {
        let now = self.source.now();
        let held_until = self
            .listener
            .as_ref()
            .and_then(BackgroundListener::next_deadline);
        let wait = held_until.map_or(wait, |deadline| {
            wait.min(deadline.saturating_duration_since(now))
        });
        if self.poll(wait)? {
            self.receive()?;
            return Ok(true);
        }
        // Only now: what arrived in time may have waited for a busy app.
        self.release_expired_events();
        Ok(false)
    }

    fn poll(&mut self, wait: Duration) -> Result<bool, TermError> {
        self.source
            .poll(wait)
            .map_err(|source| TermError::Read { source })
    }

    /// Reads the event that `poll` promised, past the listener.
    fn receive(&mut self) -> Result<(), TermError> {
        let event = self
            .source
            .read()
            .map_err(|source| TermError::Read { source })?;
        let now = self.source.now();
        let Some(listener) = &mut self.listener else {
            self.unread.push_back(event);
            return Ok(());
        };
        self.unread.extend(listener.filter_event(event, now));
        if let Some(color) = listener.take_color() {
            self.late_background = Some(color);
        }
        Ok(())
    }

    fn release_expired_events(&mut self) {
        let now = self.source.now();
        if let Some(listener) = &mut self.listener {
            self.unread.extend(listener.tick(now));
        }
    }
}

impl<S> fmt::Debug for InputReader<S> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let num_listener_events = self
            .listener
            .as_ref()
            .map_or(0, BackgroundListener::count_held);
        formatter
            .debug_struct("InputReader")
            .field(
                "num_held_events",
                &(self.returned.len() + self.unread.len() + num_listener_events),
            )
            .finish_non_exhaustive()
    }
}

/// What is left until `deadline`. One too far away to express never comes.
fn calculate_remaining(deadline: Option<Instant>, now: Instant) -> Duration {
    deadline.map_or(Duration::MAX, |deadline| {
        deadline.saturating_duration_since(now)
    })
}
