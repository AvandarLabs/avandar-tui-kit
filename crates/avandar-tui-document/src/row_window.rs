//! The rows of a layout and the part of them in view, shared by documents and
//! logs.

use std::ops::Range;

use avandar_tui_widgets::style::cell_width;
use ratatui::buffer::Buffer;
use ratatui::layout::{Rect, Size};
use ratatui::text::{Line, Span};
use unicode_segmentation::UnicodeSegmentation;

use crate::document::row::to_columns;
use crate::document::{DocumentCell, DocumentPosition, DocumentRow};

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
}

/// The place in the text that the first row in view shows.
#[derive(Clone, Copy, Default)]
struct RowAnchor {
    position: DocumentPosition,
    /// Whether it was the first row of its line, which may be a border.
    is_line_start: bool,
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

    /// Takes the rows of a new layout. What was at the top stays there.
    pub fn set_rows(&mut self, rows: Vec<DocumentRow>) {
        self.widest_row = rows.iter().map(DocumentRow::num_cells).max().unwrap_or(0);
        self.rows = rows;
        self.wanted_row = self.row_of(self.anchor);
    }

    /// Takes the size of the view and keeps its last page full.
    pub fn resize(&mut self, size: Size) {
        self.size = size;
        self.first.row = self.wanted_row.min(self.last_first_row());
        if size.width > 0 && size.height > 0 {
            let last_column = self.widest_row.saturating_sub(u32::from(size.width));
            self.first.column = self.first.column.min(last_column);
        }
    }

    /// Scrolls by `rows` and returns the rows moved.
    pub fn scroll_by(&mut self, rows: i32) -> i32 {
        // A taller view may have moved the first row up. Moving by nothing
        // must not forget where a smaller one goes back to.
        if rows == 0 {
            return 0;
        }
        let before = self.first.row;
        let distance = usize::try_from(rows.unsigned_abs()).unwrap_or(usize::MAX);
        let row = if rows < 0 {
            before.saturating_sub(distance)
        } else {
            before.saturating_add(distance)
        };
        self.scroll_to_row(row.min(self.last_first_row()));
        let moved = i32::try_from(self.first.row.abs_diff(before)).unwrap_or(i32::MAX);
        if rows < 0 { -moved } else { moved }
    }

    /// Scrolls sideways by `columns` cells, up to the widest row.
    pub fn scroll_sideways(&mut self, columns: i32) {
        if self.rows.is_empty() {
            return;
        }
        let last_column = self.widest_row.saturating_sub(u32::from(self.size.width));
        let column = self.first.column.saturating_add_signed(columns);
        self.first.column = column.min(last_column);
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
        RowAnchor {
            position: DocumentPosition {
                line,
                offset: first.source_range().start,
            },
            is_line_start: above.is_none_or(|above| above.document_line() != line),
        }
    }

    fn row_of(&self, anchor: RowAnchor) -> usize {
        let rows = rows_of_line(&self.rows, anchor.position.line);
        if anchor.is_line_start || rows.is_empty() {
            return rows.start.min(self.rows.len().saturating_sub(1));
        }
        let offset = anchor.position.offset;
        let num_before =
            self.rows[rows.clone()].partition_point(|row| row.source_range().start <= offset);
        rows.start + num_before.saturating_sub(1)
    }
}

/// The rows that draw one logical line. Where they would be when none does.
pub fn rows_of_line(rows: &[DocumentRow], line: usize) -> Range<usize> {
    let start = rows.partition_point(|row| row.document_line() < line);
    let end = rows.partition_point(|row| row.document_line() <= line);
    start..end
}

/// The part of a row from `first_column` that fits `width`. A wide character
/// that the edge cuts in half is drawn as a space.
fn cut_row(row: &DocumentRow, first_column: u32, width: u16) -> Line<'static> {
    let end_column = first_column.saturating_add(u32::from(width));
    if first_column == 0 && row.num_cells() <= end_column {
        return row.line().clone();
    }
    let mut column = 0;
    let mut spans = Vec::new();
    for span in &row.line().spans {
        let mut content = String::new();
        for cluster in span.content.graphemes(true) {
            let start = column;
            column += to_columns(cell_width(cluster));
            if start >= first_column && column <= end_column {
                content.push_str(cluster);
            } else {
                let num_visible = column
                    .min(end_column)
                    .saturating_sub(start.max(first_column));
                content.extend((0..num_visible).map(|_| ' '));
            }
        }
        if !content.is_empty() {
            spans.push(Span::styled(content, span.style));
        }
        if column >= end_column {
            break;
        }
    }
    Line::from(spans).style(row.line().style)
}

/// Draws one line per row from the top of `area`.
pub fn render_lines(lines: &[Line<'static>], area: Rect, buffer: &mut Buffer) {
    let area = area.intersection(buffer.area);
    for (line, row) in lines.iter().zip(area.rows()) {
        if row.width > 0 && !line.spans.is_empty() {
            buffer.set_style(row, line.style);
            buffer.set_line(row.x, row.y, line, row.width);
        }
    }
}
