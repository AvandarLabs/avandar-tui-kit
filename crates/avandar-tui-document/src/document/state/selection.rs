//! The text under a cursor or a selection in the last layout.

use super::DocumentState;
use crate::document::DocumentPosition;
use crate::target::token::token_around;
use crate::target::{PathStyle, Target};

impl DocumentState {
    /// The whitespace-delimited token under the cursor, trimmed as
    /// [`token_at`](crate::token_at) trims it. A token broken over two rows is
    /// whole, and so is one in a table cell that was cut. Before layout
    /// the logical position determines the token. A hidden table header
    /// gives way to the character shown in its place.
    #[must_use]
    pub fn token_under_cursor(&self) -> Option<&str> {
        let position = self.token_position()?;
        token_around(self.document.line_text(position.line)?, position.offset)
    }

    /// The saved place, unless the last layout substituted another line.
    fn token_position(&self) -> Option<DocumentPosition> {
        let saved = self.cursor()?;
        if self.layout_key.is_none() {
            return Some(saved);
        }
        let cell = self.cursor_cell()?;
        let row = self.rows().get(cell.row)?;
        let line = row.document_line();
        if line == saved.line {
            return Some(saved);
        }
        let offset = row.source_at(cell.column)?.start;
        Some(DocumentPosition { line, offset })
    }

    /// What the token under the cursor names.
    #[must_use]
    pub fn target_under_cursor(&self, path_style: PathStyle) -> Option<Target> {
        Target::from_token(self.token_under_cursor()?, path_style)
    }
}

#[cfg(feature = "markdown")]
use crate::document::DocumentCell;

#[cfg(feature = "markdown")]
impl DocumentState {
    /// Whether the selected cells include this record from its first
    /// column through the last cell of its last row.
    pub(super) fn covers_record(&self, start: DocumentCell, end: DocumentCell, line: usize) -> bool {
        use crate::document::logical_line::LineKind;
        use crate::row_window::rows_of_line;

        let Some(record) = self.document.lines.get(line) else {
            return false;
        };
        if start.column != 0 || !matches!(record.kind, LineKind::TableRow(_))
            || !record.text.starts_with('\t')
        {
            return false;
        }
        let rows = rows_of_line(self.rows(), line);
        if rows.is_empty() || start.row != rows.start {
            return false;
        }
        let last = rows.end - 1;
        let column = self.rows()[last].num_cells().saturating_sub(1);
        end >= DocumentCell { row: last, column }
    }
}
