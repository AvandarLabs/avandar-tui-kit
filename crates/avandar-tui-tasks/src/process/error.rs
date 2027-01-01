//! Why a run failed, and what could not be proved gone.

use std::{error::Error, fmt, io, time::Duration};

use super::output::{ProcessOutput, ProcessStream};

/// What could not be proved gone.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessesLeft {
    /// The child itself is still alive.
    Child,
    /// The child ended, and something attached to it is still alive.
    Descendants,
    /// The system gave no conclusive answer. Something attached to the child may
    /// still be alive, also after the child was collected.
    Unknown,
}

/// Why a run failed. No variant names the command, its arguments, its
/// environment or its output.
#[non_exhaustive]
#[derive(Debug)]
pub enum ProcessError {
    /// The child, or a thread for it, could not be started. No child is
    /// running.
    Start {
        /// What the system said.
        source: io::Error,
    },
    /// The system could not say for a whole cleanup budget whether the child
    /// still runs, so the run was ended.
    Wait {
        /// What the system said last.
        source: io::Error,
    },
    /// Reading the child's output failed, so the run was ended.
    Read {
        /// The stream that could not be read.
        stream: ProcessStream,
        /// What the system said.
        source: io::Error,
    },
    /// The child ran longer than this and was ended.
    TimedOut {
        /// The time it had.
        timeout: Duration,
    },
    /// The child wrote more than this and was ended.
    OutputLimitExceeded {
        /// The stream it wrote to.
        stream: ProcessStream,
        /// The bytes it was allowed.
        limit: usize,
    },
    /// The app ended the child.
    Cancelled,
    /// Something else in the app collected the child. How it ended is not
    /// known. Its id was not signaled after that, and what it started may
    /// still run.
    Lost,
    /// The cleanup budget ended without evidence that everything is gone. A
    /// [`Process`](super::Process) that is still there keeps the processes, and
    /// its `kill` tries again.
    ///
    /// Once the app has let go, a reaper goes on. Where a Unix system does not
    /// show its processes, it may collect the ended child without that evidence.
    /// This error stays true then: what the child started may still run.
    CleanupIncomplete {
        /// What is left.
        left: ProcessesLeft,
        /// What the run itself came to. `None` when an earlier error of this
        /// kind carried it.
        run: Option<Box<Result<ProcessOutput, Self>>>,
    },
    /// The async form was used outside a tokio runtime.
    NoRuntime,
}

const fn stream_to_name(stream: ProcessStream) -> &'static str {
    match stream {
        ProcessStream::Stdout => "standard output",
        ProcessStream::Stderr => "standard error",
    }
}

impl fmt::Display for ProcessError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Start { source } => {
                write!(formatter, "Could not start the child process: {source}")
            }
            Self::Wait { source } => write!(
                formatter,
                "The system could not say whether the child process still ran: {source}"
            ),
            Self::Read { stream, source } => write!(
                formatter,
                "Could not read the child process's {}: {source}",
                stream_to_name(*stream)
            ),
            Self::TimedOut { timeout } => {
                write!(formatter, "The child process ran longer than {timeout:?}")
            }
            Self::OutputLimitExceeded { stream, limit } => write!(
                formatter,
                "The child process wrote more than {limit} bytes to its {}",
                stream_to_name(*stream)
            ),
            Self::Cancelled => formatter.write_str("The child process was cancelled"),
            Self::Lost => formatter
                .write_str("Something else collected the child process, so its result is lost"),
            Self::CleanupIncomplete { left, .. } => formatter.write_str(match left {
                ProcessesLeft::Child => "The child process could not be ended",
                ProcessesLeft::Descendants => {
                    "The child process ended, but something it started still runs"
                }
                ProcessesLeft::Unknown => {
                    "The system could not say whether the child process and what it started are gone"
                }
            }),
            Self::NoRuntime => {
                formatter.write_str("An async child process needs a running tokio runtime")
            }
        }
    }
}

impl Error for ProcessError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Start { source } | Self::Wait { source } | Self::Read { source, .. } => {
                Some(source)
            }
            Self::CleanupIncomplete { run, .. } => match run.as_deref() {
                Some(Err(error)) => Some(error),
                _ => None,
            },
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::process::ExitStatus;

    use super::*;

    fn create_source() -> io::Error {
        io::Error::other("what the system said")
    }

    #[test]
    fn every_error_says_what_happened() {
        use ProcessError::{
            Cancelled, CleanupIncomplete, Lost, NoRuntime, OutputLimitExceeded, Read, Start,
            TimedOut, Wait,
        };

        let stream = ProcessStream::Stderr;
        let timeout = Duration::from_secs(5);
        let source = create_source;
        let incomplete = |left| CleanupIncomplete { left, run: None };
        #[rustfmt::skip]
        let errors = [
            (Start { source: source() }, "not start the child process: what the system said"),
            (Wait { source: source() }, "whether the child process still ran: what the system said"),
            (Read { stream, source: source() }, "child process's standard error: what the system said"),
            (TimedOut { timeout }, "ran longer than 5s"),
            (OutputLimitExceeded { stream, limit: 7 }, "wrote more than 7 bytes to its standard error"),
            (Cancelled, "was cancelled"),
            (Lost, "its result is lost"),
            (incomplete(ProcessesLeft::Child), "The child process could not be ended"),
            (incomplete(ProcessesLeft::Descendants), "something it started still runs"),
            (incomplete(ProcessesLeft::Unknown), "The system could not say"),
            (NoRuntime, "needs a running tokio runtime"),
        ];
        for (error, expected) in errors {
            assert!(error.to_string().contains(expected), "{error}");
        }
    }

    #[test]
    fn an_error_leads_to_the_one_that_caused_it() {
        let start = ProcessError::Start {
            source: create_source(),
        };
        assert_eq!(start.source().unwrap().to_string(), "what the system said");

        let incomplete = |run| ProcessError::CleanupIncomplete {
            left: ProcessesLeft::Unknown,
            run: Some(Box::new(run)),
        };
        let cause = incomplete(Err(ProcessError::Cancelled));
        assert_eq!(
            cause.source().unwrap().to_string(),
            ProcessError::Cancelled.to_string()
        );
        let output = ProcessOutput {
            status: ExitStatus::default(),
            stdout: Vec::new(),
            stderr: Vec::new(),
            is_stdout_truncated: false,
            is_stderr_truncated: false,
            has_stream_left_open: false,
        };
        assert!(incomplete(Ok(output)).source().is_none());
        assert!(ProcessError::Lost.source().is_none());
    }
}
