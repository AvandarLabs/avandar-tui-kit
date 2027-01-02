//! Input that is queued on a Linux terminal and raises no wakeup of its own.
//!
//! crossterm reads at most 1,024 bytes for one wakeup and is woken only when
//! more arrives. Writing a terminal's line settings back unchanged wakes its
//! readers. That is how the Linux line discipline happens to work, not
//! something it promises, so a wake that brings nothing is an error.

use std::io;

/// A terminal whose queued input can be counted and woken.
pub(super) trait QueuedTerminal {
    /// The bytes that wait to be read.
    fn count_queued(&mut self) -> io::Result<u64>;

    /// Writes the line settings back unchanged, if the terminal may be touched
    /// now. Says whether it did.
    fn rewrite_settings(&mut self) -> io::Result<bool>;
}

/// Wakes queued input once and says whether `poll_once` then has an event.
///
/// # Errors
///
/// When the terminal or `poll_once` fails, and when the wake took nothing from
/// the queue.
pub(super) fn wake_queued(
    terminal: &mut impl QueuedTerminal,
    poll_once: impl FnOnce() -> io::Result<bool>,
) -> io::Result<bool> {
    let num_queued = terminal.count_queued()?;
    if num_queued == 0 || !terminal.rewrite_settings()? {
        return Ok(false);
    }
    if poll_once()? {
        return Ok(true);
    }
    if terminal.count_queued()? >= num_queued {
        return Err(io::Error::other(
            "Input is waiting on the terminal and was not read",
        ));
    }
    Ok(false)
}
