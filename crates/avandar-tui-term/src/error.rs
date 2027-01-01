//! What can go wrong when borrowing, reading or giving back the terminal.

use std::error::Error;
use std::{fmt, io};

use crate::screen::ScreenChoice;

/// Why borrowing, reading or giving back the terminal failed.
#[derive(Debug)]
#[non_exhaustive]
pub enum TermError {
    /// The chosen output is not a terminal, or there is no terminal to open.
    /// An app usually treats this as "not interactive".
    NoTerminal {
        /// Where the app wanted to draw.
        choice: ScreenChoice,
        /// Why it could not be opened. `None` when it opened and is a file or a
        /// pipe.
        source: Option<io::Error>,
    },
    /// Reading an event failed.
    Read {
        /// Why it failed.
        source: io::Error,
    },
    /// Writing a query or a mode failed.
    Write {
        /// Why it failed.
        source: io::Error,
    },
    /// This platform has no way to do it.
    Unsupported {
        /// What was asked for, as a phrase.
        what: &'static str,
    },
}

impl fmt::Display for TermError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoTerminal { choice, .. } => formatter.write_str(match choice {
                ScreenChoice::Stdout => "Standard output is not a terminal",
                ScreenChoice::Stderr => "Standard error is not a terminal",
                ScreenChoice::ControllingTerminal => "There is no controlling terminal",
            }),
            Self::Read { .. } => formatter.write_str("Could not read from the terminal"),
            Self::Write { .. } => formatter.write_str("Could not write to the terminal"),
            Self::Unsupported { what } => write!(formatter, "This platform has no {what}"),
        }
    }
}

impl Error for TermError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::NoTerminal { source, .. } => {
                source.as_ref().map(|error| error as &(dyn Error + 'static))
            }
            Self::Read { source } | Self::Write { source } => Some(source),
            Self::Unsupported { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_error_says_what_was_being_done_and_keeps_the_first_cause() {
        let cases = [
            (
                TermError::NoTerminal {
                    choice: ScreenChoice::Stderr,
                    source: None,
                },
                "Standard error is not a terminal",
                None,
            ),
            (
                TermError::NoTerminal {
                    choice: ScreenChoice::ControllingTerminal,
                    source: Some(io::Error::other("no device")),
                },
                "There is no controlling terminal",
                Some("no device"),
            ),
            (
                TermError::Read {
                    source: io::Error::other("closed"),
                },
                "Could not read from the terminal",
                Some("closed"),
            ),
            (
                TermError::Write {
                    source: io::Error::other("closed"),
                },
                "Could not write to the terminal",
                Some("closed"),
            ),
            (
                TermError::Unsupported {
                    what: "keyboard flags",
                },
                "This platform has no keyboard flags",
                None,
            ),
        ];
        for (error, message, cause) in cases {
            assert_eq!(error.to_string(), message);
            assert_eq!(
                error.source().map(ToString::to_string).as_deref(),
                cause,
                "{message}"
            );
        }
    }
}
