//! What a child reads, what happens to its output, and how long it may take.

use std::{fmt, time::Duration};

/// What the child reads.
#[non_exhaustive]
#[derive(Clone, Default, PartialEq, Eq)]
pub enum ProcessInput {
    /// Nothing: it sees the end of its input at once.
    #[default]
    Empty,
    /// These bytes, then the end of its input.
    Bytes(Vec<u8>),
}

impl fmt::Debug for ProcessInput {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => formatter.write_str("Empty"),
            Self::Bytes(bytes) => formatter
                .debug_struct("Bytes")
                .field("length", &bytes.len())
                .finish(),
        }
    }
}

/// What happens to one of the child's output streams.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StreamMode {
    /// Kept, up to the limit, for [`ProcessOutput`](super::ProcessOutput).
    #[default]
    Capture,
    /// Handed over line by line as it comes.
    Lines,
    /// Not connected.
    Discard,
}

/// What happens when captured output passes the limit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OutputOverflow {
    /// Keep the first bytes, read and drop the rest.
    #[default]
    Truncate,
    /// End the child and report
    /// [`ProcessError::OutputLimitExceeded`](super::ProcessError::OutputLimitExceeded).
    Fail,
}

/// How a child is run. Change the fields of a default value.
///
/// ```
/// use avandar_tui_tasks::{ProcessSettings, StreamMode};
///
/// let mut settings = ProcessSettings::default();
/// settings.stderr = StreamMode::Lines;
/// settings.timeout = Some(std::time::Duration::from_secs(30));
/// ```
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessSettings {
    /// Default: empty.
    pub stdin: ProcessInput,
    /// Default: captured.
    pub stdout: StreamMode,
    /// Default: captured.
    pub stderr: StreamMode,
    /// Bytes kept from each captured stream. Default 65,536.
    pub output_limit: usize,
    /// Default: truncate.
    pub overflow: OutputOverflow,
    /// Bytes kept of one line. The rest of that line is dropped. Default
    /// 8,192.
    pub line_limit: usize,
    /// Lines kept until the app collects them. Older ones are dropped first.
    /// Default 1,000.
    pub num_lines_kept: usize,
    /// Time for the whole run. Default none.
    pub timeout: Option<Duration>,
    /// How long a stream may stay open after the child itself ended, because
    /// something it started holds it. Default 2 s.
    pub stream_grace: Duration,
    /// How long ending a run may take, until nothing attached to it is left.
    /// Also the longest a drop waits. Default 1 s.
    pub cleanup_budget: Duration,
}

impl Default for ProcessSettings {
    fn default() -> Self {
        Self {
            stdin: ProcessInput::default(),
            stdout: StreamMode::default(),
            stderr: StreamMode::default(),
            output_limit: 65_536,
            overflow: OutputOverflow::default(),
            line_limit: 8_192,
            num_lines_kept: 1_000,
            timeout: None,
            stream_grace: Duration::from_secs(2),
            cleanup_budget: Duration::from_secs(1),
        }
    }
}
