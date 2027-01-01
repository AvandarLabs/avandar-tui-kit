//! Where events come from.

use std::io;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event};

/// Where events come from. Tests give a scripted one.
pub trait EventSource {
    /// Whether an event is ready within `wait`.
    ///
    /// # Errors
    ///
    /// When the terminal cannot be read.
    fn poll(&mut self, wait: Duration) -> io::Result<bool>;

    /// The next event. Called only after `poll` said yes.
    ///
    /// # Errors
    ///
    /// When the terminal cannot be read.
    fn read(&mut self) -> io::Result<Event>;

    /// The clock the reader's waits use.
    fn now(&self) -> Instant {
        Instant::now()
    }
}

/// crossterm's events.
#[derive(Debug, Clone, Copy, Default)]
pub struct CrosstermEvents;

impl EventSource for CrosstermEvents {
    fn poll(&mut self, wait: Duration) -> io::Result<bool> {
        event::poll(wait)
    }

    fn read(&mut self) -> io::Result<Event> {
        event::read()
    }
}
