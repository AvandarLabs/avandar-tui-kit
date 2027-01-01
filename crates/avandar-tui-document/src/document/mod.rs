//! What a view shows, and the state of reading it.

use std::fmt;

use avandar_tui_widgets::style::{Theme, WidthLimit};
use ratatui::text::Line;

pub mod layout;
pub mod line_map;
pub mod logical_line;
pub mod motion;
pub mod row;
pub mod settings;
pub mod source;
pub mod state;
pub mod view;

pub use motion::{DocumentMotion, DocumentOutcome};
pub use row::{DocumentCell, DocumentRow};
pub use settings::{DocumentSettings, LineOverflow};
pub use source::DocumentPosition;
pub use state::DocumentState;
pub use view::DocumentView;

use layout::{LayoutRules, lay_out_line, to_natural_lines};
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

    /// Lines that were read from `source` and say it in their own way.
    #[cfg(feature = "markdown")]
    pub(crate) const fn from_logical_lines(source: String, lines: Vec<LogicalLine>) -> Self {
        Self {
            source: Some(source),
            lines,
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

    /// Every row, for output that is not a view.
    ///
    /// With `Cells`, no row is wider than the limit, so preformatted lines
    /// wrap here too, and `Cells(0)` gives no rows. `Natural` gives one row
    /// per line, and a table's borders, and never rewrites, wraps or
    /// truncates. A table's rows are all padded to its widest cells.
    #[must_use]
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>> {
        let width = match width {
            WidthLimit::Natural => {
                let lines = self.lines.iter();
                return lines
                    .flat_map(|line| to_natural_lines(line, theme))
                    .collect();
            }
            WidthLimit::Cells(width) => width,
        };
        let settings = DocumentSettings {
            preformatted_overflow: LineOverflow::Wrap,
            ..DocumentSettings::default()
        };
        let rules = LayoutRules {
            width,
            theme,
            settings: &settings,
        };
        self.lay_out(rules)
            .into_iter()
            .map(DocumentRow::into_line)
            .collect()
    }

    /// Every row by `rules`.
    pub(crate) fn lay_out(&self, rules: LayoutRules<'_>) -> Vec<DocumentRow> {
        self.lines
            .iter()
            .enumerate()
            .flat_map(|(index, line)| lay_out_line(line, index, rules))
            .collect()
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
