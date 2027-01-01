//! Where a reader is in a data table.

use std::ops::Range;

use avandar_tui_widgets::style::width::WidthLimit;
use ratatui::layout::Size;

use super::{DataTable, window::ColumnWidths};

/// Where a reader is in a [`DataTable`]: the selected cell, which only
/// [`Self::apply`] moves, and the view around it, which
/// [`Self::record_size`] keeps fitting.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DataTableState {
    selected_row: usize,
    selected_column: usize,
    first_column: usize,
    scroll: usize,
    // What the last record found.
    num_rows: usize,
    num_columns: usize,
    visible: Range<usize>,
    page: u16,
    max_scroll: usize,
    drawn_row: Option<usize>,
}

/// A step a reader takes in a [`DataTable`]. The app binds keys to them.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DataTableMotion {
    /// One row up. While the view is past the selection, after reading the
    /// notes, a page down or a scroll, one line back toward it instead.
    PreviousRow,
    /// One row down, and from the last row on one line into the notes.
    NextRow,
    /// The first row, scrolled to the start.
    FirstRow,
    /// The last row, scrolled to the end.
    LastRow,
    /// One page back. The selection stays.
    PageUp,
    /// One page on. The selection stays.
    PageDown,
    /// One column to the left.
    PreviousColumn,
    /// One column to the right.
    NextColumn,
    /// The first column of the table.
    FirstColumn,
    /// The last column of the table.
    LastColumn,
    /// The first column on screen, which never moves the window.
    FirstVisibleColumn,
    /// The last column on screen, which never moves the window.
    LastVisibleColumn,
    /// Take the selected cell.
    Activate,
}

/// What a motion did.
#[non_exhaustive]
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataTableOutcome {
    /// The table has no cells, or none was recorded yet.
    Ignored,
    /// The selection or the view may have moved.
    Consumed,
    /// `Activate` on a cell. The position is in the table recorded last: an
    /// app that has since replaced its data looks the row up with
    /// `rows().get(row)`.
    Activated {
        /// Its position in [`DataTable::rows`].
        row: usize,
        /// Its position in [`DataTable::columns`].
        column: usize,
    },
}

impl DataTableState {
    /// The first cell, before any draw.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Moves, starting from the cell drawn as selected, in the table and page
    /// recorded last. `Ignored` before the first record. A page of no lines
    /// counts as one, and `FirstVisibleColumn` and `LastVisibleColumn` mean
    /// the window of the last record.
    pub fn apply(&mut self, motion: DataTableMotion) -> DataTableOutcome {
        let Some((last_row, last_column)) = self.settle_selection() else {
            return DataTableOutcome::Ignored;
        };
        let page = usize::from(self.page.max(1));
        match motion {
            DataTableMotion::PreviousRow => self.move_up(),
            DataTableMotion::NextRow => self.move_down(last_row),
            DataTableMotion::FirstRow => (self.selected_row, self.scroll) = (0, 0),
            DataTableMotion::LastRow => {
                (self.selected_row, self.scroll) = (last_row, self.max_scroll);
            }
            DataTableMotion::PageUp => self.scroll = self.scroll.saturating_sub(page),
            DataTableMotion::PageDown => self.scroll = self.scroll.saturating_add(page),
            DataTableMotion::PreviousColumn => {
                self.selected_column = self.selected_column.saturating_sub(1);
            }
            DataTableMotion::NextColumn => {
                self.selected_column = (self.selected_column + 1).min(last_column);
            }
            DataTableMotion::FirstColumn => self.selected_column = 0,
            DataTableMotion::LastColumn => self.selected_column = last_column,
            DataTableMotion::FirstVisibleColumn => self.selected_column = self.visible.start,
            DataTableMotion::LastVisibleColumn => {
                self.selected_column = self.visible.end.saturating_sub(1);
            }
            DataTableMotion::Activate => {
                return DataTableOutcome::Activated {
                    row: self.selected_row,
                    column: self.selected_column,
                };
            }
        }
        self.scroll = self.scroll.min(self.max_scroll);
        self.drawn_row = Some(self.selected_row);
        DataTableOutcome::Consumed
    }

    /// Records what is about to be drawn, for the next motion: the counts of
    /// rows and columns, the page, the visible columns and the scroll limit.
    /// Never changes the selection. The widget calls it. An app that uses the
    /// lines alone calls it with the size it draws them at. Any size and any
    /// table are accepted: a selection past the end of the data is kept, and
    /// drawn as the last row or column.
    pub fn record_size(&mut self, table: &DataTable, size: Size) {
        self.num_rows = table.rows.len();
        self.num_columns = table.columns.len();
        let widths = ColumnWidths::measure(table, WidthLimit::Cells(size.width));
        self.visible = widths.find_window(
            self.first_column,
            self.selected_column,
            usize::from(size.width),
        );
        self.first_column = self.visible.start;

        let num_header_rows = table.list_header(size.height).len();
        let page = usize::from(size.height).saturating_sub(num_header_rows);
        let page = u16::try_from(page).unwrap_or(u16::MAX);
        let drawn_row = self.selected_row(table);
        // A reader past the row is reading the notes, and stays there.
        let is_past = self.drawn_row.is_some_and(|row| self.scroll > row);
        let is_changed = self.page != page || self.drawn_row != drawn_row;
        self.page = page;
        self.drawn_row = drawn_row;
        if let Some(row) = drawn_row.filter(|_| is_changed && !is_past) {
            self.reveal(row);
        }
        let num_lines = table.rows.len() + table.wrap_notes(size.width).len();
        self.max_scroll = num_lines.saturating_sub(usize::from(page));
        self.scroll = self.scroll.min(self.max_scroll);
    }

    /// The row `table` draws as selected, or `None` when it has no rows.
    #[must_use]
    pub fn selected_row(&self, table: &DataTable) -> Option<usize> {
        let last_row = table.rows.len().checked_sub(1)?;
        Some(self.selected_row.min(last_row))
    }

    /// The column `table` draws as selected, or `None` when it has none.
    #[must_use]
    pub fn selected_column(&self, table: &DataTable) -> Option<usize> {
        let last_column = table.columns.len().checked_sub(1)?;
        Some(self.selected_column.min(last_column))
    }

    /// The columns of the last record.
    #[must_use]
    pub fn visible_columns(&self) -> Range<usize> {
        self.visible.clone()
    }

    /// The first body line shown, and the largest it can be.
    #[must_use]
    pub const fn scroll_position(&self) -> (usize, usize) {
        (self.scroll, self.max_scroll)
    }

    /// Scrolls by `rows`, negative toward the start, and returns the rows it
    /// moved, with the sign of `rows`. It stops at the first line and at the
    /// limit of the last record. The selection stays.
    pub fn scroll_by(&mut self, rows: i32) -> i32 {
        let scroll_before = self.scroll;
        let distance = usize::try_from(rows.unsigned_abs()).unwrap_or(usize::MAX);
        self.scroll = if rows < 0 {
            scroll_before.saturating_sub(distance)
        } else {
            scroll_before.saturating_add(distance).min(self.max_scroll)
        };
        let num_moved_rows = i32::try_from(self.scroll.abs_diff(scroll_before)).unwrap_or(i32::MAX);
        num_moved_rows * rows.signum()
    }

    /// Shows the first body line. The selection stays.
    pub const fn scroll_to_start(&mut self) {
        self.scroll = 0;
    }

    /// Shows the last body line. The selection stays.
    pub const fn scroll_to_end(&mut self) {
        self.scroll = self.max_scroll;
    }

    /// Body lines on one page, from the last record.
    #[must_use]
    pub const fn page_rows(&self) -> u16 {
        self.page
    }

    /// Moves a selection past the recorded data to the cell drawn for it, and
    /// returns the last row and column, or `None` when there are no cells.
    fn settle_selection(&mut self) -> Option<(usize, usize)> {
        let last_row = self.num_rows.checked_sub(1)?;
        let last_column = self.num_columns.checked_sub(1)?;
        self.selected_row = self.selected_row.min(last_row);
        self.selected_column = self.selected_column.min(last_column);
        Some((last_row, last_column))
    }

    /// Back through the notes first, and then up a row.
    fn move_up(&mut self) {
        if self.scroll > self.selected_row {
            self.scroll -= 1;
        } else {
            self.selected_row = self.selected_row.saturating_sub(1);
            self.reveal(self.selected_row);
        }
    }

    /// Down a row, and from the last one on into the notes.
    fn move_down(&mut self, last_row: usize) {
        if self.selected_row == last_row {
            self.scroll = self.scroll.saturating_add(1);
        } else {
            self.selected_row += 1;
            self.reveal(self.selected_row);
        }
    }

    /// Scrolls just enough to show `row`.
    fn reveal(&mut self, row: usize) {
        let page = usize::from(self.page.max(1));
        self.scroll = self.scroll.clamp((row + 1).saturating_sub(page), row);
    }
}
