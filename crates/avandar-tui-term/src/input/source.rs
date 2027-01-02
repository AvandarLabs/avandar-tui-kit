//! Where events come from.

use std::io;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event};
#[cfg(windows)]
use crossterm_winapi::{Console, Handle};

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
///
/// On Linux, crossterm 0.29 leaves waiting input unread once it exceeds one
/// read. This source wakes it, so read through it or through an
/// [`InputReader`](super::InputReader) and not crossterm directly. It does so
/// only on a raw terminal in the foreground, and expects to be the only reader.
///
/// A poll can outlast its wait: crossterm waits for the rest of a character or
/// escape sequence of which only part has arrived.
#[derive(Debug, Clone, Copy, Default)]
pub struct CrosstermEvents;

impl EventSource for CrosstermEvents {
    fn poll(&mut self, wait: Duration) -> io::Result<bool> {
        // Input that an earlier read left queued raises no wakeup on Linux.
        #[cfg(target_os = "linux")]
        if event::poll(Duration::ZERO)? || super::linux_tty::recover_queued_input()? {
            return Ok(true);
        }
        let start = Instant::now();
        loop {
            if event::poll(calculate_step(wait, start.elapsed()))? {
                return Ok(true);
            }
            if start.elapsed() >= wait {
                return poll_queued();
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

/// Whether an event is among the console records that are already waiting.
///
/// Once its time is up, crossterm's `poll` says no after one record that is no
/// event to it: Shift, Ctrl or Alt by itself, or the first half of a character
/// above U+FFFF. It would hide every key queued behind that record.
#[cfg(windows)]
fn poll_queued() -> io::Result<bool> {
    let console = Console::from(Handle::current_in_handle()?);
    poll_past_records(
        || event::poll(Duration::ZERO),
        || console.number_of_console_input_events(),
    )
}

/// Only the Windows console has records that hide the ones behind them.
#[cfg(not(windows))]
#[expect(
    clippy::unnecessary_wraps,
    reason = "matches the Windows one, where reading can fail"
)]
const fn poll_queued() -> io::Result<bool> {
    Ok(false)
}

/// Whether `poll_once` finds an event before `count_waiting` says that the
/// queue is empty.
#[cfg(any(windows, test))]
pub(super) fn poll_past_records(
    mut poll_once: impl FnMut() -> io::Result<bool>,
    mut count_waiting: impl FnMut() -> io::Result<u32>,
) -> io::Result<bool> {
    loop {
        if poll_once()? {
            return Ok(true);
        }
        if count_waiting()? == 0 {
            return Ok(false);
        }
    }
}
