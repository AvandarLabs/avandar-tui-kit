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

    /// The saved place while the character drawn under the cursor holds it,
    /// or else the start of that character.
    fn token_position(&self) -> Option<DocumentPosition> {
        let saved_position = self.cursor()?;
        if self.layout_key.is_none() {
            return Some(saved_position);
        }
        let cell = self.cursor_cell()?;
        let row = self.rows().get(cell.row)?;
        let line = row.document_line();
        let drawn_range = row.source_at(cell.column)?;
        if line == saved_position.line && drawn_range.contains(&saved_position.offset) {
            return Some(saved_position);
        }
        let offset = drawn_range.start;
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
    /// Whether the selected cells include this record, whose first field is
    /// empty, from its left border on its first row of cells through the last
    /// cell of its last one. Borders and spacers around them do not count.
    /// `false` for any line but a table record that starts with a tab.
    /// [`DocumentState::positions_between`] asks, to keep that tab.
    pub(super) fn covers_record(
        &self,
        start: DocumentCell,
        end: DocumentCell,
        line: usize,
    ) -> bool {
        use crate::document::logical_line::LineKind;
        use crate::row_window::rows_of_line;

        let Some(record) = self.document.lines.get(line) else {
            return false;
        };
        if !matches!(record.kind, LineKind::TableRow(_)) || !record.text.starts_with('\t') {
            return false;
        }
        let is_cells = |row: &usize| !self.rows()[*row].is_frame();
        let mut rows = rows_of_line(self.rows(), line).filter(is_cells);
        let Some(first_row) = rows.next() else {
            return false;
        };
        let last_row = rows.next_back().unwrap_or(first_row);
        let last_column = self.rows()[last_row].num_cells().saturating_sub(1);
        let first_cell = DocumentCell {
            row: first_row,
            column: self.rows()[first_row].text_column(),
        };
        let last_cell = DocumentCell {
            row: last_row,
            column: last_column,
        };
        start <= first_cell && end >= last_cell
    }
}
