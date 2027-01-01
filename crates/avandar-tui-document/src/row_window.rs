//! The rows of a layout and the part of them in view, shared by documents and
//! logs.

use std::ops::Range;

use ratatui::layout::Size;
use ratatui::text::Line;

use crate::document::{DocumentCell, DocumentPosition, DocumentRow};
use crate::row_paint::cut_row;

/// The rows of the last layout, and which of them are in view.
#[derive(Clone, Default)]
pub struct RowWindow {
    rows: Vec<DocumentRow>,
    /// The cell at the top left.
    first: DocumentCell,
    /// The first row before a tall view moved it up. A smaller view goes back
    /// to it.
    wanted_row: usize,
    /// What the wanted row shows, for a layout with other rows.
    anchor: RowAnchor,
    size: Size,
    widest_row: u32,
    /// Whether the rows are of other content than the place was taken from.
    is_replaced: bool,
}

/// The place in the text that the first row in view shows.
#[derive(Clone, Copy)]
struct RowAnchor {
    position: DocumentPosition,
    /// Whether it was the first row of its line, which may be a border.
    is_line_start: bool,
    /// For a border or a label row, how many rows above it start alike.
    /// `None` for a row with text of its own.
    num_alike_above: Option<usize>,
}

impl Default for RowAnchor {
    /// The top of the document, whatever its first row draws.
    fn default() -> Self {
        Self {
            position: DocumentPosition::default(),
            is_line_start: true,
            num_alike_above: None,
        }
    }
}

impl RowWindow {
    /// Every row.
    pub fn rows(&self) -> &[DocumentRow] {
        &self.rows
    }

    /// The cell at the top left of the view.
    pub const fn first(&self) -> DocumentCell {
        self.first
    }

    /// The size of the last layout.
    pub const fn size(&self) -> Size {
        self.size
    }

    /// Says that the content changed. The next layout for a view with cells
    /// takes the place to keep from where it lands.
    pub const fn replace_content(&mut self) {
        self.is_replaced = true;
    }

    /// Takes the rows of a new layout. What was at the top stays there.
    pub fn set_rows(&mut self, rows: Vec<DocumentRow>) {
        self.widest_row = rows.iter().map(DocumentRow::num_cells).max().unwrap_or(0);
        self.rows = rows;
        self.wanted_row = self.row_of(self.anchor);
    }

    /// Adds the rows of lines that came at the end.
    pub fn push_rows(&mut self, rows: Vec<DocumentRow>) {
        let widest_row = rows.iter().map(DocumentRow::num_cells).max().unwrap_or(0);
        self.widest_row = self.widest_row.max(widest_row);
        self.rows.extend(rows);
    }

    /// Takes the first `num_lines` lines out and counts the others from 0.
    /// The text in view stays in view, or the first row that is left. Returns
    /// how many rows went.
    pub fn drop_lines(&mut self, num_lines: usize) -> usize {
        if num_lines == 0 {
            return 0;
        }
        let num_rows = rows_of_line(&self.rows, num_lines).start;
        self.rows.drain(..num_rows);
        self.widest_row = 0;
        for row in &mut self.rows {
            row.move_to_line(row.document_line() - num_lines);
            self.widest_row = self.widest_row.max(row.num_cells());
        }
        self.first.row = self.first.row.saturating_sub(num_rows);
        self.wanted_row = self.wanted_row.saturating_sub(num_rows);
        let line = self.anchor.position.line.checked_sub(num_lines);
        self.anchor = line.map_or_else(RowAnchor::default, |line| {
            let mut anchor = self.anchor;
            anchor.position.line = line;
            anchor
        });
        num_rows
    }

    /// Takes the size of the view and keeps its last page full.
    pub fn resize(&mut self, size: Size) {
        self.size = size;
        self.first.row = self.wanted_row.min(self.last_first_row());
        if size.width > 0 && size.height > 0 {
            self.first.column = self.first.column.min(self.last_first_column());
            if self.is_replaced {
                self.wanted_row = self.first.row;
                self.anchor = self.anchor_of(self.first.row);
                self.is_replaced = false;
            }
        }
    }

    /// Scrolls by `rows` and returns the rows moved.
    pub fn scroll_by(&mut self, rows: i32) -> i32 {
        // A taller view may have moved the first row up. Moving by nothing
        // must not forget where a smaller one goes back to.
        if rows == 0 {
            return 0;
        }
        let first_row_before = self.first.row;
        let distance = usize::try_from(rows.unsigned_abs()).unwrap_or(usize::MAX);
        let row = if rows < 0 {
            first_row_before.saturating_sub(distance)
        } else {
            first_row_before.saturating_add(distance)
        };
        self.scroll_to_row(row.min(self.last_first_row()));
        rows_moved(first_row_before, self.first.row)
    }

    /// Scrolls sideways by `columns` cells, up to the widest row.
    pub fn scroll_sideways(&mut self, columns: i32) {
        if self.rows.is_empty() {
            return;
        }
        let column = self.first.column.saturating_add_signed(columns);
        self.first.column = column.min(self.last_first_column());
    }

    /// Puts `row` at the top. Without rows the place is kept as it is.
    pub fn scroll_to_row(&mut self, row: usize) {
        if self.rows.is_empty() {
            return;
        }
        self.first.row = row;
        self.wanted_row = row;
        self.anchor = self.anchor_of(row);
    }

    /// Puts the first row at the top. Unlike [`RowWindow::scroll_to_row`],
    /// this also works without rows: the next layout shows the start.
    pub fn scroll_to_start(&mut self) {
        self.first.row = 0;
        self.wanted_row = 0;
        self.anchor = RowAnchor::default();
    }

    /// Puts the first column at the left edge.
    pub const fn scroll_to_first_column(&mut self) {
        if !self.rows.is_empty() {
            self.first.column = 0;
        }
    }

    /// The first row in view when the last row is at the bottom.
    pub fn last_first_row(&self) -> usize {
        self.rows
            .len()
            .saturating_sub(usize::from(self.size.height))
    }

    /// The first column in view when the widest row ends at the right edge.
    fn last_first_column(&self) -> u32 {
        self.widest_row.saturating_sub(u32::from(self.size.width))
    }

    /// Brings `row` into view by the smallest distance.
    pub fn reveal_row(&mut self, row: usize) {
        self.reveal_rows(row, row + 1);
    }

    /// Brings `row` into view by the smallest distance, with the borders next
    /// to it when there is room.
    pub fn reveal_row_with_borders(&mut self, row: usize) {
        let height = usize::from(self.size.height);
        let line = self.rows[row].document_line();
        let is_border = |row: &DocumentRow| row.is_border() && row.document_line() == line;
        let num_above = self.rows[..row]
            .iter()
            .rev()
            .take_while(|row| is_border(row));
        let mut start = row - num_above.count();
        let num_below = self.rows[row + 1..].iter().take_while(|row| is_border(row));
        let mut end = row + 1 + num_below.count();
        if end - start > height {
            start = row;
            end = row + 1;
        }
        self.reveal_rows(start, end);
    }

    /// Brings `start..end`, which fits the view, into it.
    fn reveal_rows(&mut self, start: usize, end: usize) {
        let height = usize::from(self.size.height);
        if start < self.first.row {
            self.scroll_to_row(start);
        } else if end > self.first.row + height {
            self.scroll_to_row(end - height);
        }
    }

    /// Brings `num_cells` cells from `column` into view.
    pub fn reveal_columns(&mut self, column: u32, num_cells: u32) {
        let width = u32::from(self.size.width);
        let end = column.saturating_add(num_cells);
        if column < self.first.column || num_cells > width {
            self.first.column = column;
        } else if end > self.first.column + width {
            self.first.column = end - width;
        }
    }

    /// The rows in view, cut to it.
    pub fn visible_lines(&self) -> Vec<Line<'static>> {
        self.rows
            .iter()
            .skip(self.first.row)
            .take(usize::from(self.size.height))
            .map(|row| cut_row(row, self.first.column, self.size.width))
            .collect()
    }

    /// The text between two cells, both included, in either order.
    pub fn positions_between(
        &self,
        first: DocumentCell,
        last: DocumentCell,
    ) -> Range<DocumentPosition> {
        let (first, last) = (first.min(last), first.max(last));
        let start = self.rows.get(first.row).map_or_else(
            || self.end(),
            |row| DocumentPosition {
                line: row.document_line(),
                offset: row
                    .text_from(first.column)
                    .map_or_else(|| row.next_start(), |drawn| drawn.source.start),
            },
        );
        let end = self.rows.get(last.row).map_or_else(
            || self.end(),
            |row| DocumentPosition {
                line: row.document_line(),
                offset: row
                    .text_until(last.column)
                    .map_or_else(|| row.source_range().start, |drawn| drawn.source.end),
            },
        );
        start..end.max(start)
    }

    /// The end of the last row's line.
    fn end(&self) -> DocumentPosition {
        self.rows
            .last()
            .map_or_else(DocumentPosition::default, |row| DocumentPosition {
                line: row.document_line(),
                offset: row.next_start(),
            })
    }

    fn anchor_of(&self, row: usize) -> RowAnchor {
        let Some(first) = self.rows.get(row) else {
            return RowAnchor::default();
        };
        let line = first.document_line();
        let above = row.checked_sub(1).and_then(|above| self.rows.get(above));
        let offset = first.source_range().start;
        let is_alike = |other: &&DocumentRow| {
            other.document_line() == line && other.source_range().start == offset
        };
        let num_alike_above = first
            .is_border()
            .then(|| self.rows[..row].iter().rev().take_while(is_alike).count());
        RowAnchor {
            position: DocumentPosition { line, offset },
            is_line_start: above.is_none_or(|above| above.document_line() != line),
            num_alike_above,
        }
    }

    fn row_of(&self, anchor: RowAnchor) -> usize {
        let rows = rows_of_line(&self.rows, anchor.position.line);
        if anchor.is_line_start || rows.is_empty() {
            return rows.start.min(self.rows.len().saturating_sub(1));
        }
        let offset = anchor.position.offset;
        let line_rows = &self.rows[rows.clone()];
        // A grid's border and header start alike, as do a stacked label and
        // its value: a row with text is the last of them, and any other row
        // is found by its place among them.
        let end = line_rows.partition_point(|row| row.source_range().start <= offset);
        let last = end.saturating_sub(1);
        let row_in_line = anchor.num_alike_above.map_or(last, |num_alike_above| {
            let first = line_rows.partition_point(|row| row.source_range().start < offset);
            last.min(first + num_alike_above)
        });
        rows.start + row_in_line
    }
}

/// The rows from `first_row_before` to `first_row_after`, negative toward the
/// start. It is what a scroll returns.
pub fn rows_moved(first_row_before: usize, first_row_after: usize) -> i32 {
    let distance = first_row_after.abs_diff(first_row_before);
    let distance = i32::try_from(distance).unwrap_or(i32::MAX);
    if first_row_after < first_row_before {
        -distance
    } else {
        distance
    }
}

/// The rows that draw one logical line. Where they would be when none does.
pub fn rows_of_line(rows: &[DocumentRow], line: usize) -> Range<usize> {
    let start = rows.partition_point(|row| row.document_line() < line);
    let end = rows.partition_point(|row| row.document_line() <= line);
    start..end
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::row::{RowBuilder, RowPlace};

    #[test]
    fn a_new_view_starts_above_a_row_without_text() {
        let row = |source: Range<usize>| {
            RowBuilder::default().build(RowPlace {
                source,
                ..RowPlace::default()
            })
        };
        let mut window = RowWindow::default();
        window.set_rows(vec![row(0..0), row(0..3)]);
        window.resize(Size::new(5, 1));
        assert_eq!(window.first().row, 0);
    }
}
