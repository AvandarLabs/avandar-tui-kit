//! The parser's cells to one logical line per table row.

use std::ops::Range;
use std::sync::Arc;

use avandar_tui_widgets::style::{cell_width, text_to_portable, truncate_to_width};
use ratatui::layout::Alignment;
use unicode_segmentation::UnicodeSegmentation;

use super::table::{CUT, Table, TableRow};
use crate::document::logical_line::{LineKind, LogicalLine, PieceStyle};

/// The most cells of a header in the `Header: value` label of a stacked cell.
const MAX_LABEL_CELLS: usize = 32;
/// The most bytes of such a header, which marks that take no cells add to.
const MAX_LABEL_BYTES: usize = 256;

/// Collects the cells of a table while it is read.
pub struct TableBuilder {
    alignments: Vec<Alignment>,
    rows: Vec<Vec<String>>,
    cell: String,
    /// Where the open row ends in the source.
    row_end: usize,
}

impl TableBuilder {
    /// A table with a column for each alignment.
    pub fn new(alignments: Vec<pulldown_cmark::Alignment>) -> Self {
        Self {
            alignments: alignments
                .into_iter()
                .map(markdown_to_ratatui_alignment)
                .collect(),
            rows: Vec::new(),
            cell: String::new(),
            row_end: usize::MAX,
        }
    }

    /// Starts the header or a row, which ends at `row_end` of the source.
    pub fn start_row(&mut self, row_end: usize) {
        self.row_end = row_end;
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

    /// Ends the open cell, which is at `source`. The parser fills a short row
    /// with empty cells at its end: those are not kept.
    pub fn finish_cell(&mut self, source: &Range<usize>) {
        if source.is_empty() && source.start >= self.row_end {
            return;
        }
        let cell = std::mem::take(&mut self.cell);
        if let Some(row) = self.rows.last_mut() {
            row.push(cell);
        }
    }

    /// One logical line per row, with the cells the row has.
    pub fn build(self) -> Vec<LogicalLine> {
        let header = self.rows.first().into_iter().flatten();
        let labels = header.map(|name| build_label(name)).collect();
        let table = Arc::new(Table {
            natural_widths: self.widest_cells(cell_width),
            drawn_widths: self.widest_cells(|cell| cell_width(&text_to_portable(cell))),
            labels,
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
                let cells = self.rows.iter().filter_map(|row| row.get(column));
                let cells = cells.map(|cell| measure(cell));
                let widest = cells.max().unwrap_or(0).max(1);
                u16::try_from(widest).unwrap_or(u16::MAX)
            })
            .collect()
    }
}

/// A header as it stands in a label: cut to its cells, and then to its bytes
/// after the last whole grapheme cluster that fits.
fn build_label(header: &str) -> String {
    let label = truncate_to_width(header, MAX_LABEL_CELLS);
    if label.len() <= MAX_LABEL_BYTES {
        return label.into_owned();
    }
    let budget = MAX_LABEL_BYTES - CUT.len();
    let end = label
        .grapheme_indices(true)
        .map(|(start, cluster)| start + cluster.len())
        .take_while(|end| *end <= budget)
        .last()
        .unwrap_or(0);
    format!("{}{CUT}", &label[..end])
}

const fn markdown_to_ratatui_alignment(alignment: pulldown_cmark::Alignment) -> Alignment {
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
