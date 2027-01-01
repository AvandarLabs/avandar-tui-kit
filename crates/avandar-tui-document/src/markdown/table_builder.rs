//! The parser's cells to one logical line per table row.

use std::sync::Arc;

use avandar_tui_widgets::style::{cell_width, text_to_portable};
use ratatui::layout::Alignment;

use super::table::{Table, TableRow};
use crate::document::logical_line::{LineKind, LogicalLine, PieceStyle};

/// Collects the cells of a table while it is read.
pub struct TableBuilder {
    alignments: Vec<Alignment>,
    rows: Vec<Vec<String>>,
    cell: String,
}

impl TableBuilder {
    /// A table with a column for each alignment.
    pub fn new(alignments: Vec<pulldown_cmark::Alignment>) -> Self {
        Self {
            alignments: alignments.into_iter().map(to_alignment).collect(),
            rows: Vec::new(),
            cell: String::new(),
        }
    }

    /// Starts the header or a row.
    pub fn start_row(&mut self) {
        self.rows.push(Vec::new());
    }

    /// Adds text to the open cell.
    pub fn push_text(&mut self, text: &str) {
        self.cell.push_str(text);
    }

    /// The text of the open cell so far.
    pub fn cell_text(&self) -> &str {
        &self.cell
    }

    /// Ends the open cell.
    pub fn finish_cell(&mut self) {
        let cell = std::mem::take(&mut self.cell);
        if let Some(row) = self.rows.last_mut() {
            row.push(cell);
        }
    }

    /// One logical line per row. A row with missing cells gets empty ones.
    pub fn build(mut self) -> Vec<LogicalLine> {
        let num_columns = self.alignments.len();
        for row in &mut self.rows {
            row.resize(num_columns, String::new());
        }
        let table = Arc::new(Table {
            natural_widths: self.widest_cells(cell_width),
            drawn_widths: self.widest_cells(|cell| cell_width(&text_to_portable(cell))),
            header: self.rows.first().cloned().unwrap_or_default(),
            num_rows: self.rows.len(),
            alignments: self.alignments,
        });
        self.rows
            .iter()
            .enumerate()
            .map(|(index, cells)| create_table_line(&table, index, cells))
            .collect()
    }

    fn widest_cells(&self, measure: impl Fn(&str) -> usize) -> Vec<u16> {
        (0..self.alignments.len())
            .map(|column| {
                let cells = self.rows.iter().map(|row| measure(&row[column]));
                let widest = cells.max().unwrap_or(0).max(1);
                u16::try_from(widest).unwrap_or(u16::MAX)
            })
            .collect()
    }
}

const fn to_alignment(alignment: pulldown_cmark::Alignment) -> Alignment {
    match alignment {
        pulldown_cmark::Alignment::Center => Alignment::Center,
        pulldown_cmark::Alignment::Right => Alignment::Right,
        pulldown_cmark::Alignment::Left | pulldown_cmark::Alignment::None => Alignment::Left,
    }
}

fn create_table_line(table: &Arc<Table>, index: usize, cells: &[String]) -> LogicalLine {
    let mut line = LogicalLine::default();
    let mut ranges = Vec::with_capacity(cells.len());
    for (column, cell) in cells.iter().enumerate() {
        if column > 0 {
            line.push_piece("\t", PieceStyle::default());
        }
        let start = line.text.len();
        line.push_piece(cell, PieceStyle::default());
        ranges.push(start..line.text.len());
    }
    line.kind = LineKind::TableRow(TableRow {
        table: Arc::clone(table),
        index,
        cells: ranges,
    });
    line
}
