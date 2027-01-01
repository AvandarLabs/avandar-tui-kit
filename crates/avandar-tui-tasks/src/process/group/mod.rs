//! A child and everything attached to it, as the system sees them.
//!
//! This is the only place with platform branches. On Unix the child leads a
//! process group, and the system's list of processes says who is in it. On
//! Windows the child is in a job object before it runs, and the job counts its
//! processes.

#[cfg(any(all(unix, not(target_os = "macos")), test))]
mod mount;
mod signal;
#[cfg(any(unix, test))]
mod table;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

use std::{
    io::{self, Read, Write},
    process::{ChildStderr, ChildStdin, ChildStdout, ExitStatus},
};

pub use signal::SignalOutcome;
#[cfg(unix)]
pub use unix::start;
#[cfg(windows)]
pub use windows::start;

/// What a look at the child says.
#[derive(Debug)]
pub enum Look {
    /// It runs.
    Alive,
    /// It ended, and nobody has collected it. Its id is still taken.
    Ended(ExitStatus),
    /// The system gave no clear answer.
    Unknown(io::Error),
    /// Something else collected it. Its id may belong to another process now.
    Lost,
}

/// Who is left of a group whose child has ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Left {
    /// The system knows of nobody.
    Nobody,
    /// Something the child started is alive.
    Somebody,
    /// The system gave no conclusive answer, for this reason.
    Unclear(ListEvidence),
}

/// Why the list of processes does not say who is left. Only the keeper tells
/// these apart: to the app all are `ProcessesLeft::Unknown`.
///
/// When there is more than one reason, the last of them in this order counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ListEvidence {
    /// The system is known to keep the list, or some of it, from the app.
    /// Nothing that was seen speaks against an empty group.
    #[cfg(any(unix, test))]
    Unavailable,
    /// The list, or some of it, was not read this time, as when too many files
    /// are open. That speaks neither for nor against an empty group, and does
    /// not show that the app lacks access.
    #[cfg(any(unix, test))]
    Unread,
    /// What was read is not what it should be, or nothing accounts for what the
    /// system refused.
    Inconsistent,
}

impl ListEvidence {
    /// Whether the list is out of the app's reach, and nothing is known to be
    /// wrong with what it did see.
    pub const fn is_unavailable(self) -> bool {
        match self {
            #[cfg(any(unix, test))]
            Self::Unavailable => true,
            #[cfg(any(unix, test))]
            Self::Unread | Self::Inconsistent => false,
            #[cfg(not(any(unix, test)))]
            Self::Inconsistent => false,
        }
    }
}

/// The child and everything attached to it. One thread owns this, so looking,
/// ending, asking and collecting never overlap.
pub trait Group: Send {
    /// Looks at the child without collecting it.
    fn look(&mut self) -> Look;

    /// Ends every process of the group. Call it right after a look that did
    /// not say [`Look::Lost`]. Only a look that found the child makes the
    /// signal count, and only the next one.
    fn end(&mut self) -> SignalOutcome;

    /// Whether the last signal is known to have reached a living process, also
    /// when it counts for nothing. Only macOS says.
    fn has_reached_somebody(&self) -> bool;

    /// Asks who is left once the child has ended.
    fn who_is_left(&mut self) -> Left;

    /// How often in a row [`Left::Nobody`] has to be the answer.
    fn num_looks_needed(&self) -> u32;

    /// Collects the ended child. `None` when something else did.
    fn collect(&mut self) -> Option<ExitStatus>;
}

/// A child that was just started, with the streams that are connected.
pub struct Started {
    pub group: Box<dyn Group>,
    pub id: u32,
    pub stdin: Option<Box<dyn Write + Send>>,
    pub stdout: Option<Box<dyn Read + Send>>,
    pub stderr: Option<Box<dyn Read + Send>>,
}

impl Started {
    fn new(
        group: Box<dyn Group>,
        id: u32,
        stdin: Option<ChildStdin>,
        stdout: Option<ChildStdout>,
        stderr: Option<ChildStderr>,
    ) -> Self {
        Self {
            group,
            id,
            stdin: stdin.map(|stream| Box::new(stream) as _),
            stdout: stdout.map(|stream| Box::new(stream) as _),
            stderr: stderr.map(|stream| Box::new(stream) as _),
        }
    }
}

#[cfg(test)]
mod tests;
