//! The text between two cells of the last layout.

use std::borrow::Cow;
use std::ops::Range;

use super::LogState;
use crate::document::source::{join_lines, snap_range};
use crate::document::{DocumentCell, DocumentPosition};

impl LogState {
    /// The text between two cells of the last layout, both included, as
    /// positions for [`LogState::source_text`]. Lines are counted from the
    /// oldest one kept.
    #[must_use]
    pub fn positions_between(
        &self,
        first: DocumentCell,
        last: DocumentCell,
    ) -> Range<DocumentPosition> {
        let positions = self.window.positions_between(first, last);
        self.to_kept_position(positions.start)..self.to_kept_position(positions.end)
    }

    /// A position of the last layout, counted from the oldest line kept.
    fn to_kept_position(&self, position: DocumentPosition) -> DocumentPosition {
        position
            .line
            .checked_sub(self.num_dropped)
            .map_or_else(DocumentPosition::default, |line| DocumentPosition {
                line,
                offset: position.offset,
            })
    }

    /// The text from one position to another, its lines joined with `\n`. The
    /// same as [`Document::source_text`](crate::Document::source_text).
    #[must_use]
    pub fn source_text(&self, range: Range<DocumentPosition>) -> Cow<'_, str> {
        let lines = self.lines.as_slice();
        snap_range(lines, range).map_or(Cow::Borrowed(""), |range| join_lines(lines, range))
    }

    /// One line of the last layout. `None` when it is gone. The
    /// `SelectableSurface::text` of a log's
    /// [`DocumentSurface`](crate::DocumentSurface) reads its lines here.
    #[cfg(feature = "mouse")]
    pub(crate) fn laid_out_line_text(&self, line: usize) -> Option<&str> {
        let line = line.checked_sub(self.num_dropped)?;
        self.lines
            .as_slice()
            .get(line)
            .map(|line| line.text.as_str())
    }

    /// The positions between two cells of the last layout, both included,
    /// with lines counted as that layout did. The `SelectableSurface::text`
    /// of a log's [`DocumentSurface`](crate::DocumentSurface) calls this, and
    /// reads those lines with `LogState::laid_out_line_text`.
    #[cfg(feature = "mouse")]
    pub(crate) fn laid_out_positions_between(
        &self,
        first: DocumentCell,
        last: DocumentCell,
    ) -> Range<DocumentPosition> {
        self.window.positions_between(first, last)
    }

    /// How many rows went from the front since every line was laid out.
    #[cfg(feature = "mouse")]
    pub(crate) const fn num_rows_gone(&self) -> i64 {
        self.num_rows_gone
    }
}
