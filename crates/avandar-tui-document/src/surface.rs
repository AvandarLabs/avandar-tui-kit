//! A document or a log as something text can be selected in, through the map
//! from its cells to its text.

use std::fmt;
use std::ops::{Range, RangeInclusive};

use ratatui_mouse::{ContentPoint, ContentRange, SelectableSurface, WordCharacters};
use unicode_segmentation::UnicodeSegmentation;

use crate::document::source::snap_offset;
use crate::document::{DocumentCell, DocumentPosition, DocumentRow, DocumentState};
use crate::log::LogState;
use crate::row_window::rows_of_line;

/// What a surface needs from the state it selects in. A content line is a row.
trait SurfaceSource {
    /// Every row of the last layout.
    fn rows(&self) -> &[DocumentRow];
    /// The number of the first of them.
    fn first_row(&self) -> i64;
    fn scroll_offset(&self) -> DocumentCell;
    fn positions_between(&self, first: DocumentCell, last: DocumentCell)
    -> Range<DocumentPosition>;
    /// One line of the text between two positions, from 0 at the first.
    fn line_text(&self, line: usize) -> Option<&str>;
    fn scroll_by(&mut self, rows: i32) -> i32;
}

impl SurfaceSource for DocumentState {
    fn rows(&self) -> &[DocumentRow] {
        Self::rows(self)
    }

    fn first_row(&self) -> i64 {
        0
    }

    fn scroll_offset(&self) -> DocumentCell {
        Self::scroll_offset(self)
    }

    fn positions_between(
        &self,
        first: DocumentCell,
        last: DocumentCell,
    ) -> Range<DocumentPosition> {
        Self::positions_between(self, first, last)
    }

    fn line_text(&self, line: usize) -> Option<&str> {
        self.document().line_text(line)
    }

    fn scroll_by(&mut self, rows: i32) -> i32 {
        Self::scroll_by(self, rows)
    }
}

/// Lines and rows are those of the last layout, so that a selection stays on
/// its text while lines come and go.
impl SurfaceSource for LogState {
    fn rows(&self) -> &[DocumentRow] {
        Self::rows(self)
    }

    fn first_row(&self) -> i64 {
        self.num_rows_gone()
    }

    fn scroll_offset(&self) -> DocumentCell {
        Self::scroll_offset(self)
    }

    fn positions_between(
        &self,
        first: DocumentCell,
        last: DocumentCell,
    ) -> Range<DocumentPosition> {
        self.laid_out_positions_between(first, last)
    }

    fn line_text(&self, line: usize) -> Option<&str> {
        self.laid_out_line_text(line)
    }

    fn scroll_by(&mut self, rows: i32) -> i32 {
        Self::scroll_by(self, rows)
    }
}

/// A document or a log as something text can be selected in. Made by
/// [`DocumentState::to_surface_mut`] and [`LogState::to_surface_mut`].
/// `Debug` shows counts and no text.
///
/// A content line is a row of the last layout. Drop document selections
/// on width, theme or content changes. Log points survive eviction of
/// older lines until a new layout renumbers the rows, as described on
/// [`LogState::to_surface_mut`].
pub struct DocumentSurface<'a> {
    source: &'a mut dyn SurfaceSource,
}

impl DocumentState {
    /// The document as something text can be selected in.
    ///
    /// A content line is a row of the last layout, so there is nothing to
    /// select before [`DocumentState::lay_out`]. The points of a selection go
    /// stale when the width, the theme or the document changes: drop the
    /// selection then.
    pub fn to_surface_mut(&mut self) -> DocumentSurface<'_> {
        DocumentSurface { source: self }
    }
}

impl LogState {
    /// The log as something text can be selected in. Its rows are numbered
    /// from the first line the log held, so a selection stays on its text when
    /// old lines go. Drop the selection after [`LogState::replace_lines`],
    /// [`LogState::clear`] or a fresh layout that renumbers rows, including a
    /// change of width or theme. A selection with no remaining rows copies
    /// nothing.
    pub fn to_surface_mut(&mut self) -> DocumentSurface<'_> {
        DocumentSurface { source: self }
    }
}

impl fmt::Debug for DocumentSurface<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DocumentSurface")
            .field("num_rows", &self.source.rows().len())
            .field("scroll_offset", &self.source.scroll_offset())
            .finish_non_exhaustive()
    }
}

impl DocumentSurface<'_> {
    /// The cell at `point`. A point above the first row is its first cell.
    fn cell_at(&self, point: ContentPoint) -> DocumentCell {
        let row = point.line.saturating_sub(self.source.first_row());
        if row < 0 {
            return DocumentCell::default();
        }
        DocumentCell {
            row: usize::try_from(row).unwrap_or(usize::MAX),
            column: point.column,
        }
    }

    fn row_at(&self, line: i64) -> Option<&DocumentRow> {
        let row = usize::try_from(line.checked_sub(self.source.first_row())?).ok()?;
        self.source.rows().get(row)
    }

    fn point_at(&self, row: usize, column: u32) -> ContentPoint {
        ContentPoint {
            line: self
                .source
                .first_row()
                .saturating_add(i64::try_from(row).unwrap_or(i64::MAX)),
            column,
        }
    }

    /// The first and the last cell that draw a part of `text` in `line`.
    fn cells_of(&self, line: usize, text: &Range<usize>) -> Option<ContentRange> {
        let rows = self.source.rows();
        rows_of_line(rows, line)
            .flat_map(|index| {
                rows[index]
                    .drawn_text()
                    .filter(|drawn| drawn.source.start < text.end && drawn.source.end > text.start)
                    .map(move |drawn| ContentRange {
                        start: self.point_at(index, drawn.column),
                        end: self.point_at(index, drawn.last_column()),
                    })
            })
            .reduce(ContentRange::union)
    }
}

impl SelectableSurface for DocumentSurface<'_> {
    fn origin(&self) -> ContentPoint {
        let first = self.source.scroll_offset();
        self.point_at(first.row, first.column)
    }

    fn line_bounds(&self) -> RangeInclusive<i64> {
        let num_rows = i64::try_from(self.source.rows().len()).unwrap_or(i64::MAX);
        let first = self.source.first_row();
        first..=first.saturating_add(num_rows).saturating_sub(1)
    }

    fn character_at(&mut self, point: ContentPoint) -> ContentRange {
        self.row_at(point.line)
            .and_then(|row| self.cells_of(row.document_line(), &row.source_at(point.column)?))
            .unwrap_or_else(|| ContentRange::new(point, point))
    }

    fn word_at(
        &mut self,
        point: ContentPoint,
        word_characters: &WordCharacters,
    ) -> Option<ContentRange> {
        let row = self.row_at(point.line)?;
        let character = row.source_at(point.column)?;
        let text = self.source.line_text(row.document_line())?;
        let word = find_word(text, &character, word_characters)?;
        self.cells_of(row.document_line(), &word)
    }

    fn line_at(&mut self, line: i64) -> ContentRange {
        let Some(row) = self.row_at(line) else {
            let point = ContentPoint { line, column: 0 };
            return ContentRange::new(point, point);
        };
        let rows = self.source.rows();
        let line_rows = rows_of_line(rows, row.document_line());
        let last = line_rows.end - 1;
        ContentRange::new(
            self.point_at(line_rows.start, 0),
            self.point_at(last, rows[last].num_cells().saturating_sub(1)),
        )
    }

    fn text(&mut self, range: ContentRange) -> String {
        if range.start.max(range.end).line < self.source.first_row() {
            return String::new();
        }
        let positions = self
            .source
            .positions_between(self.cell_at(range.start), self.cell_at(range.end));
        if positions.start >= positions.end {
            return String::new();
        }
        let mut copied = String::new();
        let mut has_line = false;
        for line in positions.start.line..=positions.end.line {
            // A line that went since the last layout adds nothing.
            let Some(text) = self.source.line_text(line) else {
                continue;
            };
            let start = if line == positions.start.line {
                snap_offset(text, positions.start.offset, false)
            } else {
                0
            };
            let end = if line == positions.end.line {
                snap_offset(text, positions.end.offset, true)
            } else {
                text.len()
            };
            if has_line {
                copied.push('\n');
            }
            has_line = true;
            copied.push_str(text.get(start..end).unwrap_or_default().trim_end());
        }
        copied.truncate(copied.trim_end_matches('\n').len());
        copied
    }

    fn scroll_by(&mut self, rows: i32) -> i32 {
        self.source.scroll_by(rows)
    }
}

/// The word of `text` that holds a part of `character`, which may start with
/// clusters that draw nothing.
fn find_word(
    text: &str,
    character: &Range<usize>,
    word_characters: &WordCharacters,
) -> Option<Range<usize>> {
    let is_in_character = |start: &usize| *start < character.end;
    let mut start = None;
    for (cluster_start, cluster) in text.grapheme_indices(true) {
        let is_in_word = cluster.chars().next().is_some_and(|character| {
            !character.is_whitespace() && word_characters.contains(character)
        });
        if is_in_word {
            start.get_or_insert(cluster_start);
        } else if cluster_start > character.start && start.is_some() {
            return start
                .filter(is_in_character)
                .map(|start| start..cluster_start);
        } else if cluster_start >= character.end {
            return None;
        } else {
            start = None;
        }
    }
    start.filter(is_in_character).map(|start| start..text.len())
}
