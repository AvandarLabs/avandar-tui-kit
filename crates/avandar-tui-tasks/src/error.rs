//! Why background work gave no result.

use std::{error::Error, fmt, io};

/// Why background work gave no result.
#[non_exhaustive]
pub enum TaskError {
    /// The system would not start a thread.
    Start {
        /// What the system said.
        source: io::Error,
    },
    /// The work panicked. The message is there when the panic carried text.
    ///
    /// It can quote whatever the work was doing, so neither `Debug` nor
    /// `Display` shows it.
    Panicked {
        /// The panic's own text.
        message: Option<String>,
    },
    /// The runtime dropped the work before it finished.
    Cancelled,
    /// An async form was started outside a tokio runtime.
    NoRuntime,
}

impl fmt::Debug for TaskError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Start { source } => formatter
                .debug_struct("Start")
                .field("source", source)
                .finish(),
            Self::Panicked { message } => formatter
                .debug_struct("Panicked")
                .field("message_length", &message.as_ref().map(String::len))
                .finish(),
            Self::Cancelled => formatter.write_str("Cancelled"),
            Self::NoRuntime => formatter.write_str("NoRuntime"),
        }
    }
}

impl fmt::Display for TaskError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Start { source } => {
                write!(formatter, "Could not start a background thread: {source}")
            }
            Self::Panicked {
                message: Some(message),
            } => write!(
                formatter,
                "Background work panicked with a message of {} bytes",
                message.len()
            ),
            Self::Panicked { message: None } => {
                formatter.write_str("Background work panicked without a message")
            }
            Self::Cancelled => {
                formatter.write_str("The runtime dropped background work before it finished")
            }
            Self::NoRuntime => {
                formatter.write_str("Background work was started outside a tokio runtime")
            }
        }
    }
}

impl Error for TaskError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Start { source } => Some(source),
            Self::Panicked { .. } | Self::Cancelled | Self::NoRuntime => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_is_described_by_the_length_of_its_message() {
        let error = TaskError::Panicked {
            message: Some("private words".to_owned()),
        };

        assert_eq!(
            error.to_string(),
            "Background work panicked with a message of 13 bytes"
        );
        assert_eq!(
            format!("{error:?}"),
            "Panicked { message_length: Some(13) }"
        );
        assert!(error.source().is_none());
    }

    #[test]
    fn a_thread_that_would_not_start_keeps_its_cause() {
        let error = TaskError::Start {
            source: io::Error::other("no room"),
        };

        assert_eq!(
            error.to_string(),
            "Could not start a background thread: no room"
        );
        assert_eq!(error.source().unwrap().to_string(), "no room");
    }
}
