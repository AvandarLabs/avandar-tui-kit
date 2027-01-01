//! Which output the app draws on, and a writer for it.
//!
//! crossterm reads keys from standard input when it is a terminal, and from the
//! controlling terminal otherwise. So an app that draws on standard error or on
//! the controlling terminal works with its other streams in a pipe.

use std::io::{self, Write};

use crate::error::TermError;

#[cfg(unix)]
#[path = "screen/unix.rs"]
mod platform;
#[cfg(windows)]
#[path = "screen/windows.rs"]
mod platform;
#[cfg(any(windows, test))]
mod whole_text;

#[cfg(test)]
mod tests;

/// Where the app draws.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ScreenChoice {
    /// Standard output.
    #[default]
    Stdout,
    /// Standard error. Leaves standard output free for the app's result.
    Stderr,
    /// `/dev/tty`, or `CONOUT$` on Windows, whatever the streams point at.
    ControllingTerminal,
}

/// A writer for one screen. The guard has one, the app's ratatui backend has
/// another, and a third can write a clipboard sequence while drawing.
///
/// Every write goes straight to the terminal. An app that writes in many small
/// pieces can put it in a [`BufWriter`](std::io::BufWriter).
#[derive(Debug)]
pub struct TerminalOutput {
    choice: ScreenChoice,
    target: platform::Target,
}

impl TerminalOutput {
    /// Opens `choice` for writing.
    ///
    /// # Errors
    ///
    /// [`TermError::NoTerminal`] when there is no controlling terminal, or the
    /// system refuses a handle. A stream that was closed or redirected still
    /// opens: ask [`is_terminal`](Self::is_terminal).
    pub fn open(choice: ScreenChoice) -> Result<Self, TermError> {
        platform::Target::open(choice)
            .map(|target| Self { choice, target })
            .map_err(|source| TermError::NoTerminal {
                choice,
                source: Some(source),
            })
    }

    /// Another writer for the same screen.
    ///
    /// # Errors
    ///
    /// [`TermError::NoTerminal`] when the system refuses a second handle.
    pub fn try_clone(&self) -> Result<Self, TermError> {
        self.target
            .try_clone()
            .map(|target| Self {
                choice: self.choice,
                target,
            })
            .map_err(|source| TermError::NoTerminal {
                choice: self.choice,
                source: Some(source),
            })
    }

    /// The choice it was opened with.
    #[must_use]
    pub const fn choice(&self) -> ScreenChoice {
        self.choice
    }

    /// Whether what is written reaches a terminal and not a file or a pipe.
    #[must_use]
    pub fn is_terminal(&self) -> bool {
        self.target.is_terminal()
    }
}

impl Write for TerminalOutput {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.target.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.target.flush()
    }
}
