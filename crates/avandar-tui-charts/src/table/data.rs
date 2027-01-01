//! A table with a fixed first column and a window of columns beside it.

use avandar_tui_widgets::style::{
    theme::{Paint, Role, Theme},
    width::WidthLimit,
};
use ratatui::text::Line;

use super::{header::list_levels, sheet::Sheet, window::ColumnWidths};

/// A column of a [`DataTable`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableColumn {
    pub(super) heading: String,
    pub(super) minimum_width: u16,
    pub(super) group: String,
    pub(super) subgroup: String,
}

impl TableColumn {
    /// The column is as wide as its heading or `minimum_width`, plus two
    /// cells for the brackets of a selection. On a screen a longer cell does
    /// not widen it: the cell is cut and ends in `…`. In
    /// [`WidthLimit::Natural`] print the column grows instead. When the screen
    /// narrows the only column shown, a heading or cell that no longer fits
    /// loses its outer spaces before it is cut.
    pub fn new(heading: impl Into<String>, minimum_width: u16) -> Self {
        Self {
            heading: heading.into(),
            minimum_width,
            group: String::new(),
            subgroup: String::new(),
        }
    }

    /// Neighbors with the same group share a heading above them. Columns of
    /// one name that are not next to each other each get their own. An empty
    /// name is no heading, and a heading row that no column names is not drawn.
    #[must_use]
    pub fn with_group(mut self, group: impl Into<String>) -> Self {
        self.group = group.into();
        self
    }

    /// A second level inside a group. Neighbors share it only when their
    /// group is the same too.
    #[must_use]
    pub fn with_subgroup(mut self, subgroup: impl Into<String>) -> Self {
        self.subgroup = subgroup.into();
        self
    }

    /// The heading as the app gave it.
    #[must_use]
    pub fn heading(&self) -> &str {
        &self.heading
    }
}

/// A row of a [`DataTable`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableRow {
    pub(super) label: String,
    cells: Vec<Option<String>>,
    pub(super) paint: Paint,
    pub(super) selected_paint: Paint,
}

impl TableRow {
    /// The cells go to the columns in order. `None` is a missing value, and
    /// so is a column past the last cell: both are drawn as
    /// [`MISSING`](crate::MISSING). `Some` of an empty text is drawn blank.
    /// Cells past the last column are not drawn. The table aligns cells itself,
    /// so pass unpadded text.
    pub fn new(label: impl Into<String>, cells: Vec<Option<String>>) -> Self {
        Self {
            label: label.into(),
            cells,
            paint: Paint::Role(Role::Value),
            selected_paint: Paint::Role(Role::Accent),
        }
    }

    /// Default `Role::Value`.
    #[must_use]
    pub fn with_paint(mut self, paint: impl Into<Paint>) -> Self {
        self.paint = paint.into();
        self
    }

    /// This row's cell in the selected column. Default `Role::Accent`.
    #[must_use]
    pub fn with_selected_paint(mut self, paint: impl Into<Paint>) -> Self {
        self.selected_paint = paint.into();
        self
    }

    /// The label as the app gave it, whatever was drawn.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// A cell's text as the app gave it. `None` for a missing value and for a
    /// column the row does not have.
    #[must_use]
    pub fn cell(&self, column: usize) -> Option<&str> {
        self.cells.get(column)?.as_deref()
    }
}

/// Rows and columns to browse, or to print whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataTable {
    pub(super) columns: Vec<TableColumn>,
    pub(super) rows: Vec<TableRow>,
    pub(super) label_heading: String,
    pub(super) minimum_label_width: u16,
    pub(super) notes: Vec<Line<'static>>,
}

impl DataTable {
    /// A table whose first column has no heading yet.
    #[must_use]
    pub const fn new(columns: Vec<TableColumn>, rows: Vec<TableRow>) -> Self {
        Self {
            columns,
            rows,
            label_heading: String::new(),
            minimum_label_width: 0,
            notes: Vec::new(),
        }
    }

    /// The heading of the first column, and the least width it takes.
    #[must_use]
    pub fn with_label_column(mut self, heading: impl Into<String>, minimum_width: u16) -> Self {
        self.label_heading = heading.into();
        self.minimum_label_width = minimum_width;
        self
    }

    /// Lines below the rows, wrapped to the width, that scroll with them.
    #[must_use]
    pub fn with_notes(mut self, notes: Vec<Line<'static>>) -> Self {
        self.notes = notes;
        self
    }

    /// The columns beside the first one.
    #[must_use]
    pub fn columns(&self) -> &[TableColumn] {
        &self.columns
    }

    /// The rows, in the order given.
    #[must_use]
    pub fn rows(&self) -> &[TableRow] {
        &self.rows
    }

    /// The whole table with nothing selected. `Cells` shows the columns that
    /// fit, from the first. Notes are left out.
    ///
    /// `Natural` writes every text as given, tabs and line breaks included,
    /// so one returned line can hold a line break. `Cells` makes the text
    /// portable and cuts what does not fit; `Cells(0)` returns no lines.
    #[must_use]
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>> {
        let mut widths = ColumnWidths::measure(self, width);
        let window = match width {
            WidthLimit::Cells(0) => return Vec::new(),
            WidthLimit::Natural => 0..self.columns.len(),
            WidthLimit::Cells(cells) => widths.find_window(0, 0, usize::from(cells)),
        };
        if let WidthLimit::Cells(cells) = width {
            widths.narrow(&window, usize::from(cells));
        }
        let sheet = Sheet {
            table: self,
            limit: width,
            widths,
            window,
            selected_row: None,
            selected_column: None,
        };
        let header = list_levels(self, usize::MAX).into_iter();
        header
            .map(|level| sheet.draw_header(level, theme))
            .chain((0..self.rows.len()).map(|row| sheet.draw_row(row, theme)))
            .collect()
    }
}
