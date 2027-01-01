//! What can go wrong with a pane.

use std::{fmt, io};

/// What went wrong with a pane. No variant and no message holds a program, an
/// argument, a directory, a variable or typed text.
#[non_exhaustive]
#[derive(Debug)]
pub enum PtyError {
    /// The system gave no pseudo-terminal.
    OpenTerminal {
        /// The system's error, when there was one.
        source: Option<io::Error>,
    },
    /// The directory to start in does not exist or is not a directory.
    MissingDirectory,
    /// The program is not in the child's `PATH`, or not at the path given.
    ProgramNotFound,
    /// The program was found and could not be started.
    Spawn {
        /// The system's error, when there was one.
        source: Option<io::Error>,
    },
    /// The child could not be put under the pane's control in time. It was
    /// ended before it ran.
    Contain {
        /// The system's error, when there was one.
        source: Option<io::Error>,
    },
    /// The child, or something it left on its terminal, is alive.
    StillRunning {
        /// How many processes were seen alive, at least.
        live_count: usize,
    },
    /// The system gave no clear answer whether anything is still alive.
    CleanupUncertain,
    /// Something else collected the child. What it left cannot be found.
    ChildLost,
    /// There is no child to write to.
    NotRunning,
    /// Untracked sequences did not get through before the child ended.
    WritesDropped {
        /// How many.
        count: usize,
    },
    /// Reading the child's output failed.
    Read {
        /// The system's error.
        source: io::Error,
    },
    /// Writing to the child failed.
    Write {
        /// The system's error.
        source: io::Error,
    },
    /// The child could not be told its new size.
    Resize {
        /// The system's error, when there was one.
        source: Option<io::Error>,
    },
    /// This platform cannot do it.
    Unsupported {
        /// What, in a few words.
        what: &'static str,
    },
}

impl fmt::Display for PtyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OpenTerminal { .. } => {
                formatter.write_str("the system could not open a pseudo-terminal")
            }
            Self::MissingDirectory => formatter
                .write_str("the directory to start in does not exist or is not a directory"),
            Self::ProgramNotFound => formatter.write_str("the program to start was not found"),
            Self::Spawn { .. } => formatter.write_str("the program could not be started"),
            Self::Contain { .. } => formatter
                .write_str("the program could not be put under control in time and was ended"),
            Self::StillRunning { live_count } => {
                write!(
                    formatter,
                    "at least {live_count} of the pane's processes are still running"
                )
            }
            Self::CleanupUncertain => {
                formatter.write_str("the system did not say whether anything is still running")
            }
            Self::ChildLost => {
                formatter.write_str("the program ended and something else collected it")
            }
            Self::NotRunning => formatter.write_str("no program is running in the pane"),
            Self::WritesDropped { count } => {
                write!(
                    formatter,
                    "{count} writes did not reach the program before it ended"
                )
            }
            Self::Read { .. } => formatter.write_str("the program's output could not be read"),
            Self::Write { .. } => formatter.write_str("the program's input could not be written"),
            Self::Resize { .. } => {
                formatter.write_str("the program could not be told the pane's new size")
            }
            Self::Unsupported { what } => {
                write!(formatter, "this platform does not support {what}")
            }
        }
    }
}

impl std::error::Error for PtyError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::OpenTerminal { source }
            | Self::Spawn { source }
            | Self::Contain { source }
            | Self::Resize { source } => source.as_ref().map(|error| error as _),
            Self::Read { source } | Self::Write { source } => Some(source),
            Self::MissingDirectory
            | Self::ProgramNotFound
            | Self::StillRunning { .. }
            | Self::CleanupUncertain
            | Self::ChildLost
            | Self::NotRunning
            | Self::WritesDropped { .. }
            | Self::Unsupported { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error as _;

    use super::*;

    fn every_error() -> Vec<PtyError> {
        let refused = || io::Error::from(io::ErrorKind::PermissionDenied);
        vec![
            PtyError::OpenTerminal {
                source: Some(refused()),
            },
            PtyError::MissingDirectory,
            PtyError::ProgramNotFound,
            PtyError::Spawn {
                source: Some(refused()),
            },
            PtyError::Contain {
                source: Some(refused()),
            },
            PtyError::StillRunning { live_count: 2 },
            PtyError::CleanupUncertain,
            PtyError::ChildLost,
            PtyError::NotRunning,
            PtyError::WritesDropped { count: 3 },
            PtyError::Read { source: refused() },
            PtyError::Write { source: refused() },
            PtyError::Resize {
                source: Some(refused()),
            },
            PtyError::Unsupported {
                what: "a program that is not for a console",
            },
        ]
    }

    #[test]
    fn every_error_reads_as_one_sentence_of_its_own() {
        let mut messages: Vec<String> = every_error().iter().map(ToString::to_string).collect();

        assert!(
            messages
                .iter()
                .all(|message| !message.is_empty() && !message.contains(['\n', '.']))
        );
        messages.sort_unstable();
        messages.dedup();
        assert_eq!(messages.len(), every_error().len());
    }

    #[test]
    fn a_missing_directory_and_an_unsupported_wish_say_so_in_full() {
        let unsupported = PtyError::Unsupported {
            what: "a program that is not for a console",
        };

        assert_eq!(
            PtyError::MissingDirectory.to_string(),
            "the directory to start in does not exist or is not a directory"
        );
        assert_eq!(
            unsupported.to_string(),
            "this platform does not support a program that is not for a console"
        );
    }

    #[test]
    fn counts_are_in_the_message() {
        let still_running = PtyError::StillRunning { live_count: 2 }.to_string();
        let dropped = PtyError::WritesDropped { count: 3 }.to_string();

        assert!(still_running.contains('2'), "{still_running}");
        assert!(dropped.contains('3'), "{dropped}");
    }

    #[test]
    fn the_system_error_is_the_source_when_there_is_one() {
        for error in every_error() {
            let has_cause = matches!(
                error,
                PtyError::OpenTerminal { .. }
                    | PtyError::Spawn { .. }
                    | PtyError::Contain { .. }
                    | PtyError::Read { .. }
                    | PtyError::Write { .. }
                    | PtyError::Resize { .. }
            );

            assert_eq!(error.source().is_some(), has_cause, "{error:?}");
        }
        assert!(PtyError::Spawn { source: None }.source().is_none());
    }
}
