//! Tables: a grid when it fits, and one `Header: value` line per cell when a
//! column would have no cell.

use std::ops::Range;
use std::sync::Arc;

use avandar_tui_widgets::style::{
    Role, Theme, WidthLimit, allocate_column_widths, cell_width, text_to_portable,
    wrap_line_to_rows,
};
use ratatui::layout::Alignment;
use ratatui::style::Style;
use ratatui::text::{Line, Span};

use crate::document::layout::{LinePart, WrappedLine, push_prefix};
use crate::document::line_map::PreparedLine;
use crate::document::logical_line::LogicalLine;
use crate::document::row::{DocumentRow, RowBuilder, RowPlace};
use crate::markdown::HORIZONTAL_LINE;

/// The left end, the joint and the right end of each border.
const TOP: [&str; 3] = ["┌", "┬", "┐"];
const MIDDLE: [&str; 3] = ["├", "┼", "┤"];
const BOTTOM: [&str; 3] = ["└", "┴", "┘"];
const SIDE: &str = "│";
/// What stands for the rest of a cut cell, and ends a cut header in a label.
pub const CUT: &str = "…";

/// Every glyph drawn here that is not text of the document.
#[cfg(test)]
pub const GLYPHS: [&[&str]; 4] = [&TOP, &MIDDLE, &BOTTOM, &[SIDE, CUT]];

/// What the rows of a table share.
#[derive(PartialEq, Eq)]
pub struct Table {
    /// Where the text of each column stands.
    pub alignments: Vec<Alignment>,
    /// The header of each column, cut to the length of a label.
    pub labels: Vec<String>,
    /// How many rows there are, the header included.
    pub num_rows: usize,
    /// The widest cell of each column as it is.
    pub natural_widths: Vec<u16>,
    /// The widest cell of each column as it is drawn on a screen.
    pub drawn_widths: Vec<u16>,
}

/// One row of a table. Its line's text is its cells with a tab between them.
#[derive(Clone, PartialEq, Eq)]
pub struct TableRow {
    /// The table it belongs to.
    pub table: Arc<Table>,
    /// Its number. The header is 0.
    pub index: usize,
    /// Where each cell the row has is in the line's text.
    pub cells: Vec<Range<usize>>,
}

/// One table row on its way to drawn rows.
struct TableRowLayout<'a> {
    row: &'a TableRow,
    line: &'a LogicalLine,
    document_line: usize,
    row_width: u16,
    is_natural: bool,
    theme: &'a Theme,
}

impl TableRow {
    /// The drawn rows of this table row, its borders included.
    pub fn lay_out(
        &self,
        line: &LogicalLine,
        document_line: usize,
        width: WidthLimit,
        theme: &Theme,
    ) -> Vec<DocumentRow> {
        let mut layout = TableRowLayout {
            row: self,
            line,
            document_line,
            row_width: u16::MAX,
            is_natural: true,
            theme,
        };
        let WidthLimit::Cells(row_width) = width else {
            return layout.lay_out_grid(&self.table.natural_widths);
        };
        layout.row_width = row_width;
        layout.is_natural = false;
        let available = row_width.saturating_sub(layout.prefix_cells());
        self.table.column_widths(available).map_or_else(
            || layout.lay_out_stack(),
            |widths| layout.lay_out_grid(&widths),
        )
    }

    const fn is_header(&self) -> bool {
        self.index == 0
    }

    fn is_last(&self) -> bool {
        self.index + 1 == self.table.num_rows
    }
}

impl Table {
    /// The width of each column in `available` cells. `None` when a column
    /// would have none.
    fn column_widths(&self, available: u16) -> Option<Vec<u16>> {
        let num_columns = u16::try_from(self.alignments.len()).unwrap_or(u16::MAX);
        // A border and two blanks for each column, and the last border.
        let num_frame_cells = num_columns.saturating_mul(3).saturating_add(1);
        let available = available.checked_sub(num_frame_cells)?;
        if available < num_columns {
            return None;
        }
        let wanted: usize = self.drawn_widths.iter().copied().map(usize::from).sum();
        if wanted <= usize::from(available) {
            return Some(self.drawn_widths.clone());
        }
        Some(allocate_column_widths(&self.drawn_widths, available))
    }
}

impl TableRowLayout<'_> {
    fn prefix_cells(&self) -> u16 {
        let builder = self.create_row_builder(true);
        u16::try_from(builder.num_cells()).unwrap_or(u16::MAX)
    }

    fn create_row_builder(&self, is_first_row: bool) -> RowBuilder {
        let mut builder = RowBuilder::default();
        push_prefix(
            &mut builder,
            self.line,
            is_first_row,
            self.row_width,
            self.theme,
        );
        builder
    }

    fn lay_out_grid(&self, widths: &[u16]) -> Vec<DocumentRow> {
        let end = self.line.text.len();
        let mut rows = Vec::new();
        if self.row.is_header() {
            rows.push(self.lay_out_border(TOP, widths, 0, true));
        } else if self.row.index == 1 {
            rows.push(self.lay_out_border(MIDDLE, widths, 0, true));
        }
        let is_last = self.row.is_last();
        let cells = self.lay_out_cells(widths, rows.is_empty());
        let is_border = !cells.has_text();
        rows.push(cells.build(RowPlace {
            document_line: self.document_line,
            is_wrapped: is_last,
            is_border,
            source: 0..end,
            next_start: end,
            ..RowPlace::default()
        }));
        if is_last {
            rows.push(self.lay_out_border(BOTTOM, widths, end, false));
        }
        rows
    }

    /// A border, which stands at `offset` of the text and says nothing.
    fn lay_out_border(
        &self,
        [left, joint, right]: [&str; 3],
        widths: &[u16],
        offset: usize,
        is_wrapped: bool,
    ) -> DocumentRow {
        let columns: Vec<String> = widths
            .iter()
            .map(|width| HORIZONTAL_LINE.repeat(usize::from(*width) + 2))
            .collect();
        let mut builder = self.create_row_builder(offset == 0 && is_wrapped);
        builder.push_added(
            format!("{left}{}{right}", columns.join(joint)),
            self.theme.style(Role::Muted),
        );
        builder.build(RowPlace {
            document_line: self.document_line,
            is_wrapped,
            is_border: true,
            is_frame: true,
            source: offset..offset,
            next_start: offset,
            ..RowPlace::default()
        })
    }

    fn lay_out_cells(&self, widths: &[u16], is_first_row: bool) -> RowBuilder {
        let border = self.theme.style(Role::Muted);
        let mut builder = self.create_row_builder(is_first_row);
        builder.push_added(SIDE, border);
        let columns = widths.iter().zip(&self.row.table.alignments);
        for (column, (width, alignment)) in columns.enumerate() {
            let cell = self.row.cells.get(column);
            let num_cells = cell.map_or(0, |cell| self.cell_cells(cell, *width));
            let num_blanks = width.saturating_sub(num_cells);
            let num_left_blanks = match alignment {
                Alignment::Right => num_blanks,
                Alignment::Center => num_blanks / 2,
                Alignment::Left => 0,
            };
            builder.push_added(" ".repeat(usize::from(num_left_blanks) + 1), Style::new());
            if let Some(cell) = cell {
                self.push_cell(&mut builder, cell, *width);
            }
            let num_right_blanks = usize::from(num_blanks - num_left_blanks) + 1;
            builder.push_added(" ".repeat(num_right_blanks), Style::new());
            builder.push_added(SIDE, border);
        }
        builder
    }

    /// How many cells of a column `width` wide a cell's text takes.
    fn cell_cells(&self, cell: &Range<usize>, width: u16) -> u16 {
        let mut builder = RowBuilder::default();
        self.push_cell(&mut builder, cell, width);
        u16::try_from(builder.num_cells()).unwrap_or(u16::MAX)
    }

    /// Draws a cell's text. What does not fit is `…`, which stands for the
    /// rest of the cell.
    fn push_cell(&self, builder: &mut RowBuilder, cell: &Range<usize>, width: u16) {
        let style = if self.row.is_header() {
            self.theme.style(Role::Heading)
        } else {
            Style::new()
        };
        let text = &self.line.text[cell.clone()];
        if self.is_natural {
            builder.push_whole(text, cell.clone(), style);
            return;
        }
        let num_cells = cell_width(&text_to_portable(text));
        let is_cut = num_cells > usize::from(width);
        let limit = if is_cut { width - 1 } else { width };
        let rows = wrap_line_to_rows(&Line::from(Span::raw(text.to_owned())), u16::MAX);
        let Some(row) = rows.first() else { return };
        let mut column = 0;
        while usize::from(column) < num_cells {
            let source = row.source_at(column);
            let drawn = text_to_portable(&text[source.clone()]);
            let end = column + u16::try_from(cell_width(&drawn)).unwrap_or(1).max(1);
            if end > limit {
                break;
            }
            builder.push_whole(
                drawn,
                cell.start + source.start..cell.start + source.end,
                style,
            );
            column = end;
        }
        if is_cut {
            let rest = cell.start + row.source_at(column).start..cell.end;
            builder.push_whole(CUT, rest, style);
        }
    }

    /// Each cell on its own wrapped line after its header. A blank row stands
    /// between two table rows. The header alone draws nothing, unless there
    /// are no other rows.
    fn lay_out_stack(&self) -> Vec<DocumentRow> {
        if self.row.is_header() && !self.row.is_last() {
            return Vec::new();
        }
        let mut rows = Vec::new();
        if self.row.index > 1 {
            rows.push(self.create_row_builder(true).build(RowPlace {
                document_line: self.document_line,
                is_wrapped: true,
                is_border: true,
                is_frame: true,
                ..RowPlace::default()
            }));
        }
        let heading = self.theme.style(Role::Heading);
        for (column, cell) in self.row.cells.iter().enumerate() {
            let mut prepared = PreparedLine::default();
            let text = &self.line.text[cell.clone()];
            if self.row.is_header() {
                prepared.push_copied(text, cell.start, heading);
            } else {
                let label = &self.row.table.labels[column];
                prepared.push_added(&format!("{label}: "), heading);
                prepared.push_copied(text, cell.start, Style::new());
            }
            let following_cell = self.row.cells.get(column + 1);
            let part = LinePart {
                range: cell.clone(),
                next_start: following_cell.map_or(self.line.text.len(), |cell| cell.start),
                is_last: following_cell.is_none(),
                is_border: cell.is_empty(),
            };
            let wrapped_line = WrappedLine {
                line: self.line,
                document_line: self.document_line,
                row_width: self.row_width,
                view_width: self.row_width,
                theme: self.theme,
            };
            rows.extend(wrapped_line.to_rows(prepared, &part));
        }
        rows
    }
}
