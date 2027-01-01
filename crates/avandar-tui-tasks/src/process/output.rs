//! What a run gives back: lines while it goes on, and its output at the end.

use std::{fmt, process::ExitStatus};

use super::error::ProcessError;

/// One of the child's output streams.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProcessStream {
    /// Its standard output.
    Stdout,
    /// Its standard error.
    Stderr,
}

/// One line, without its line ending. Bytes that are not UTF-8 are replaced.
#[derive(Clone, PartialEq, Eq)]
pub struct ProcessLine {
    /// Where the child wrote it.
    pub stream: ProcessStream,
    /// The child's own text, escape codes included. Clean it before drawing.
    pub text: String,
}

impl fmt::Debug for ProcessLine {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ProcessLine")
            .field("stream", &self.stream)
            .field("text_length", &self.text.len())
            .finish()
    }
}

/// What a finished child left.
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq)]
pub struct ProcessOutput {
    /// How the child ended. A failing status is a result, not an error.
    pub status: ExitStatus,
    /// What was captured of its standard output.
    pub stdout: Vec<u8>,
    /// What was captured of its standard error.
    pub stderr: Vec<u8>,
    /// Whether it wrote more to its standard output than was kept.
    pub is_stdout_truncated: bool,
    /// Whether it wrote more to its standard error than was kept.
    pub is_stderr_truncated: bool,
    /// Something that left the child's group still held an output stream when
    /// the run stopped waiting for it. That stream is marked truncated too.
    /// What comes after that is read and dropped. Input alone does not set
    /// this.
    ///
    /// In the run of an incomplete cleanup it may also be something that is
    /// still attached.
    pub has_stream_left_open: bool,
}

impl fmt::Debug for ProcessOutput {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ProcessOutput")
            .field("status", &self.status)
            .field("stdout_length", &self.stdout.len())
            .field("stderr_length", &self.stderr.len())
            .field("is_stdout_truncated", &self.is_stdout_truncated)
            .field("is_stderr_truncated", &self.is_stderr_truncated)
            .field("has_stream_left_open", &self.has_stream_left_open)
            .finish()
    }
}

/// How a run stands.
#[must_use]
#[non_exhaustive]
#[derive(Debug)]
pub enum ProcessStatus {
    /// The child runs, or what is left of the run is being read and ended.
    Running,
    /// The system gave no clear answer about the child. It is still owned and
    /// may still be running. A later poll may know more.
    Unknown,
    /// The child ended, its output is complete, and nothing attached to it is
    /// left. Returned once.
    Finished(ProcessOutput),
    /// The run failed. Returned once, except that a retry asked for with
    /// `Process::kill` after `CleanupIncomplete` returns that error again, with
    /// no `run`, if it too ends without evidence. Nothing attached is left,
    /// except after `Lost` and `CleanupIncomplete`.
    Failed(ProcessError),
    /// The run came back as [`ProcessError::CleanupIncomplete`], and there is
    /// still no evidence that everything is gone.
    CleanupPending,
    /// The result was returned, and there is nothing more to do. Unless that
    /// result was [`ProcessError::Lost`], nothing attached is left. No line
    /// comes after the report that says so.
    Settled,
}

/// What one [`Process::poll`](super::Process::poll) found.
#[must_use]
#[derive(Debug)]
pub struct ProcessReport {
    /// Lines since the last poll, in the order they were read.
    pub lines: Vec<ProcessLine>,
    /// Lines dropped since the last poll because nobody collected them.
    pub num_dropped_lines: usize,
    /// How the run stands.
    pub status: ProcessStatus,
}
