//! What a view shows, and the state of reading it.

use std::fmt;

use ratatui::text::Line;

pub mod logical_line;
pub mod source;

pub use source::DocumentPosition;

use logical_line::LogicalLine;

/// What a view shows. It has no cursor and no scroll position: those belong
/// to [`DocumentState`]. `Debug` shows counts and no text.
#[derive(Clone, PartialEq, Eq)]
pub struct Document {
    source: Option<String>,
    lines: Vec<LogicalLine>,
    /// Where each line starts in the source, when the lines are its own.
    line_starts: Option<Vec<usize>>,
}

impl Document {
    /// Plain text. Line feeds, carriage returns with a line feed, and lone
    /// carriage returns all end a line.
    pub fn from_text(text: impl Into<String>) -> Self {
        let source = text.into();
        let mut lines = Vec::new();
        let mut line_starts = Vec::new();
        let mut start = 0;
        while start < source.len() {
            let rest = &source[start..];
            let length = rest.find(['\n', '\r']).unwrap_or(rest.len());
            let ending = &rest[length..];
            let ending_length = if ending.starts_with("\r\n") {
                2
            } else {
                ending.len().min(1)
            };
            lines.push(LogicalLine::from_plain_text(&rest[..length]));
            line_starts.push(start);
            start += length + ending_length;
        }
        Self {
            source: Some(source),
            lines,
            line_starts: Some(line_starts),
        }
    }

    /// Lines the app styled itself. Each is one logical line: a line feed
    /// inside a span does not split it.
    pub fn from_lines(lines: impl IntoIterator<Item = Line<'static>>) -> Self {
        Self {
            source: None,
            lines: lines
                .into_iter()
                .map(|line| LogicalLine::from_styled_line(&line))
                .collect(),
            line_starts: None,
        }
    }

    /// The text this was made from, unchanged. `None` for
    /// [`Document::from_lines`].
    #[must_use]
    pub fn source(&self) -> Option<&str> {
        self.source.as_deref()
    }

    /// Whether there is nothing to show.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
}

impl fmt::Debug for Document {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Document")
            .field("num_lines", &self.lines.len())
            .field("num_source_bytes", &self.source.as_ref().map(String::len))
            .finish_non_exhaustive()
    }
}
