//! What can go wrong when borrowing, reading or giving back the terminal.

use std::error::Error;
use std::{fmt, io};

use crate::guard::TerminalStep;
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
    /// Another guard in this process has the terminal.
    AlreadyActive,
    /// A setup step failed. Every step before it was undone, in reverse.
    Enter {
        /// The step that failed.
        step: TerminalStep,
        /// Why it failed.
        source: io::Error,
        /// The steps whose undo failed while rolling back, which can include
        /// `step` itself. `enter` drops its guard before it returns, which
        /// tries them again, so one may have been undone since. After `resume`
        /// they are tried again by `restore` or the drop. Keyboard flags are
        /// not tried again once the alternate screen was left.
        rollback_failures: Vec<StepFailure>,
    },
    /// Some steps could not be undone. Every other step was.
    Restore {
        /// Each step whose undo failed. Never empty. They are still in force,
        /// except keyboard flags once the alternate screen was left.
        failures: Vec<StepFailure>,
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

/// One step that could not be undone.
#[derive(Debug)]
#[non_exhaustive]
pub struct StepFailure {
    /// The step that could not be undone.
    pub step: TerminalStep,
    /// Why undoing it failed.
    pub source: io::Error,
}

impl fmt::Display for TermError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoTerminal { choice, .. } => formatter.write_str(match choice {
                ScreenChoice::Stdout => "Standard output is not a terminal",
                ScreenChoice::Stderr => "Standard error is not a terminal",
                ScreenChoice::ControllingTerminal => "There is no controlling terminal",
            }),
            Self::AlreadyActive => {
                formatter.write_str("Another guard in this process has the terminal")
            }
            Self::Enter {
                step,
                rollback_failures,
                ..
            } => {
                write!(formatter, "Could not turn on {}", step.name())?;
                if rollback_failures.is_empty() {
                    return Ok(());
                }
                write!(
                    formatter,
                    ", and {} could not be undone",
                    build_step_list(rollback_failures)
                )
            }
            Self::Restore { failures } => {
                write!(formatter, "Could not undo {}", build_step_list(failures))
            }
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
            Self::Enter { source, .. } | Self::Read { source } | Self::Write { source } => {
                Some(source)
            }
            Self::Restore { failures } => failures
                .first()
                .map(|failure| &failure.source as &(dyn Error + 'static)),
            Self::AlreadyActive | Self::Unsupported { .. } => None,
        }
    }
}

fn build_step_list(failures: &[StepFailure]) -> String {
    let names: Vec<&str> = failures.iter().map(|failure| failure.step.name()).collect();
    names.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_failure(step: TerminalStep, message: &str) -> StepFailure {
        StepFailure {
            step,
            source: io::Error::other(message.to_owned()),
        }
    }

    /// An error, its sentence and the cause it keeps.
    type ErrorCase = (TermError, &'static str, Option<&'static str>);

    /// The errors of borrowing the terminal.
    fn create_borrow_error_cases() -> [ErrorCase; 5] {
        [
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
                TermError::AlreadyActive,
                "Another guard in this process has the terminal",
                None,
            ),
            (
                TermError::Enter {
                    step: TerminalStep::Paste,
                    source: io::Error::other("closed"),
                    rollback_failures: Vec::new(),
                },
                "Could not turn on paste reporting",
                Some("closed"),
            ),
            (
                TermError::Enter {
                    step: TerminalStep::App,
                    source: io::Error::other("closed"),
                    rollback_failures: vec![create_failure(TerminalStep::RawMode, "gone")],
                },
                "Could not turn on the app's own step, and raw mode could not be undone",
                Some("closed"),
            ),
        ]
    }

    /// The errors of using it and giving it back.
    fn create_use_error_cases() -> [ErrorCase; 4] {
        [
            (
                TermError::Restore {
                    failures: vec![
                        create_failure(TerminalStep::KeyboardFlags, "first"),
                        create_failure(TerminalStep::AlternateScreen, "second"),
                    ],
                },
                "Could not undo keyboard flags, the alternate screen",
                Some("first"),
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
        ]
    }

    #[test]
    fn every_error_says_what_was_being_done_and_keeps_the_first_cause() {
        let cases = create_borrow_error_cases()
            .into_iter()
            .chain(create_use_error_cases());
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
