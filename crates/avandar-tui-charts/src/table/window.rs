//! How wide each column is, and which of them are on screen.

use std::ops::Range;

use avandar_tui_widgets::style::width::{WidthLimit, cell_width};

use super::{DataTable, TableColumn, header};
use crate::{
    format::text_or_missing,
    row::{measure_column, to_drawn_text},
};

#[cfg(test)]
thread_local! {
    /// The column widths summed on this thread, for the tests.
    pub static SUMMED_COLUMNS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Room for the brackets around a selected cell.
pub const BRACKETS_WIDTH: usize = 2;

/// What lies between a column and the one before it in the table. The column
/// before counts even when it is off screen, so a column looks the same at
/// every place of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Boundary {
    Group,
    Subgroup,
    Plain,
}

impl Boundary {
    /// The boundary before column `index`.
    pub fn find(columns: &[TableColumn], index: usize) -> Self {
        let before = index.checked_sub(1).and_then(|before| columns.get(before));
        match (before, columns.get(index)) {
            (Some(before), Some(column)) if before.group == column.group => {
                if before.subgroup == column.subgroup {
                    Self::Plain
                } else {
                    Self::Subgroup
                }
            }
            _ => Self::Group,
        }
    }

    /// The cells of the gap.
    pub const fn width(self) -> usize {
        match self {
            Self::Group => 3,
            Self::Subgroup | Self::Plain => 2,
        }
    }
}

/// The widths of a table's columns as they are drawn.
#[derive(Debug, Clone)]
pub struct ColumnWidths {
    pub label: usize,
    gaps: Vec<usize>,
    columns: Vec<usize>,
    narrowed: Option<usize>,
}

impl ColumnWidths {
    /// On a screen a column is as wide as its heading asks. In print it grows
    /// with its texts, since none of them is cut.
    pub fn measure(table: &DataTable, limit: WidthLimit) -> Self {
        let labels = table.rows.iter().map(|row| &row.label);
        let labels: Vec<_> = labels
            .chain([&table.label_heading])
            .map(|label| to_drawn_text(label, limit))
            .collect();
        let columns = table.columns.iter().map(|column| {
            let heading = to_drawn_text(&column.heading, limit);
            measure_column([&*heading], column.minimum_width) + BRACKETS_WIDTH
        });
        let gaps = 0..table.columns.len();
        let mut widths = Self {
            label: measure_column(labels.iter().map(AsRef::as_ref), table.minimum_label_width),
            gaps: gaps
                .map(|index| Boundary::find(&table.columns, index).width())
                .collect(),
            columns: columns.collect(),
            narrowed: None,
        };
        if limit == WidthLimit::Natural {
            widths.grow(table);
        }
        widths
    }

    /// Widens columns for the longest cell, and the last column under a shared
    /// heading for a heading longer than its columns.
    fn grow(&mut self, table: &DataTable) {
        for row in &table.rows {
            for (index, width) in self.columns.iter_mut().enumerate() {
                *width = cell_width(text_or_missing(row.cell(index))).max(*width);
            }
        }
        for level in [header::Level::Subgroup, header::Level::Group] {
            for run in header::find_runs(&table.columns, 0..table.columns.len(), level) {
                let heading = level.text(&table.columns[run.start]);
                let missing = cell_width(heading).saturating_sub(self.span(&run));
                self.columns[run.end - 1] += missing;
            }
        }
    }

    /// The cells of `range` without the gap before its first column.
    pub fn span(&self, range: &Range<usize>) -> usize {
        let columns: usize = self.columns[range.clone()].iter().sum();
        let gaps: usize = self.gaps[range.clone()].iter().skip(1).sum();
        columns + gaps
    }

    /// The columns on screen in a window `width` cells wide. It starts where
    /// it did, unless the selected column would be outside.
    pub fn find_window(&self, first: usize, selected: usize, width: usize) -> Range<usize> {
        let num_columns = self.columns.len();
        let Some(selected) = num_columns.checked_sub(1).map(|last| last.min(selected)) else {
            return 0..0;
        };
        // The label and the columns from `start` on, each with the gap before
        // it, kept as one sum so that a long jump stays linear.
        let cells = |index: usize| {
            #[cfg(test)]
            SUMMED_COLUMNS.set(SUMMED_COLUMNS.get() + 1);
            self.gaps[index] + self.columns[index]
        };
        let mut start = first.min(selected);
        let mut used = self.label + (start..=selected).map(cells).sum::<usize>();
        while start < selected && used > width {
            used -= cells(start);
            start += 1;
        }
        let mut end = selected + 1;
        while end < num_columns && used + cells(end) <= width {
            used += cells(end);
            end += 1;
        }
        start..end
    }

    /// Narrows the only column of a window that has no room for all of it.
    pub fn narrow(&mut self, window: &Range<usize>, width: usize) {
        if window.len() == 1 {
            let before = self.label + self.gaps[window.start];
            let column = &mut self.columns[window.start];
            let room = width.saturating_sub(before);
            if room < *column {
                *column = room;
                self.narrowed = Some(window.start);
            }
        }
    }

    /// Whether column `index` has less room than it was measured for.
    pub fn is_narrowed(&self, index: usize) -> bool {
        self.narrowed == Some(index)
    }

    pub fn column(&self, index: usize) -> usize {
        self.columns[index]
    }
}
