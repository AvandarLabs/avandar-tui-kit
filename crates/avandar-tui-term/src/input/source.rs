//! Where events come from.

use std::io;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event};

/// The longest single wait asked of the system. macOS refuses one of 2^31
/// seconds or more.
const LONGEST_STEP: Duration = Duration::from_secs(24 * 60 * 60);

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
        let start = Instant::now();
        loop {
            if event::poll(calculate_step(wait, start.elapsed()))? {
                return Ok(true);
            }
            if start.elapsed() >= wait {
                return Ok(false);
            }
        }
    }

    fn read(&mut self) -> io::Result<Event> {
        event::read()
    }
}

/// How long to wait next, with `elapsed` of `wait` already gone.
pub(super) fn calculate_step(wait: Duration, elapsed: Duration) -> Duration {
    wait.saturating_sub(elapsed).min(LONGEST_STEP)
}
