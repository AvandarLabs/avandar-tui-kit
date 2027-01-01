//! What can go wrong when a log is read or a target is opened.

use std::error::Error;
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitStatus;
use std::{fmt, io};

/// Why reading or opening failed.
///
/// An error names a program, or the log file the app asked for. It never holds
/// a target, an argument or a line of text.
#[non_exhaustive]
#[derive(Debug)]
pub enum DocumentError {
    /// The end of a log could not be read.
    ReadLog {
        /// The file.
        path: PathBuf,
        /// Why it could not be read.
        source: io::Error,
    },
    /// The path is a directory, a pipe or a device.
    NotAFile {
        /// The path.
        path: PathBuf,
    },
    /// Nothing could be started to open the target.
    Open {
        /// The program that did not start. `None` for the system handler.
        program: Option<OsString>,
        /// Why it did not start.
        source: io::Error,
    },
    /// The command ran and reported a failure.
    CommandFailed {
        /// The program.
        program: OsString,
        /// What it reported.
        status: ExitStatus,
    },
    /// This opener cannot do that.
    Unsupported {
        /// What it cannot do, as a noun phrase.
        what: &'static str,
    },
}

impl fmt::Display for DocumentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ReadLog { path, .. } => {
                write!(formatter, "could not read the log {}", path.display())
            }
            Self::NotAFile { path } => write!(formatter, "{} is not a file", path.display()),
            Self::Open {
                program: Some(program),
                ..
            } => write!(formatter, "could not start {}", program.display()),
            Self::Open { program: None, .. } => {
                formatter.write_str("the system could not open the target")
            }
            Self::CommandFailed { program, status } => {
                write!(formatter, "{} failed: {status}", program.display())
            }
            Self::Unsupported { what } => write!(formatter, "{what} is not supported here"),
        }
    }
}

impl Error for DocumentError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::ReadLog { source, .. } | Self::Open { source, .. } => Some(source),
            Self::NotAFile { .. } | Self::CommandFailed { .. } | Self::Unsupported { .. } => None,
        }
    }
}
