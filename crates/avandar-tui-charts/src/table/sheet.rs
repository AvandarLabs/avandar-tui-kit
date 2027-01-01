//! Drawing the rows of a data table for one width.

use std::ops::Range;

use avandar_tui_widgets::style::{
    fit::{truncate_line, truncate_to_width},
    theme::{Role, Theme},
    width::{WidthLimit, cell_width},
};
use ratatui::{layout::HorizontalAlignment, style::Style, text::Line};

use super::{
    DataTable,
    header::{Level, find_runs},
    window::{BRACKETS_WIDTH, Boundary, ColumnWidths},
};
use crate::{
    format::{pad_to_width, text_or_missing},
    glyph::{GROUP_EDGE, SUBGROUP_EDGE},
    row::{RowBuilder, to_drawn_text},
};

#[cfg(test)]
thread_local! {
    /// The rows [`Sheet::draw_row`] drew on this thread, for the tests.
    pub static DRAWN_ROWS: std::cell::RefCell<Vec<usize>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// A table with its widths and window settled. Positions are those of the
/// whole table.
pub struct Sheet<'a> {
    pub table: &'a DataTable,
    pub limit: WidthLimit,
    pub widths: ColumnWidths,
    pub window: Range<usize>,
    pub selected_row: Option<usize>,
    pub selected_column: Option<usize>,
}

impl Sheet<'_> {
    pub fn draw_header(&self, level: Level, theme: &Theme) -> Line<'static> {
        let heading = theme.style(Role::Heading);
        let mut line = RowBuilder::default();
        if level == Level::Leaf {
            line.push(&self.pad_label(&self.table.label_heading), heading);
            for index in self.window.clone() {
                let is_selected = self.selected_column == Some(index);
                let style = if is_selected {
                    theme.style(Role::Prompt)
                } else {
                    heading
                };
                line.push(self.separator(index, true), heading);
                line.push(
                    &self.fit_cell(&self.table.columns[index].heading, index, is_selected),
                    style,
                );
            }
        } else {
            line.push(&" ".repeat(self.widths.label), heading);
            for run in find_runs(&self.table.columns, self.window.clone(), level) {
                line.push(self.separator(run.start, level == Level::Subgroup), heading);
                line.push(&self.center_over(&run, level), heading);
            }
        }
        self.cut(line)
    }

    pub fn draw_row(&self, row_index: usize, theme: &Theme) -> Line<'static> {
        #[cfg(test)]
        DRAWN_ROWS.with_borrow_mut(|rows| rows.push(row_index));
        let row = &self.table.rows[row_index];
        let style = row.paint.to_style(theme);
        let mut line = RowBuilder::default();
        line.push(&self.pad_label(&row.label), style);
        for index in self.window.clone() {
            let is_selected_column = self.selected_column == Some(index);
            let is_selected = is_selected_column && self.selected_row == Some(row_index);
            let cell_style: Style = if is_selected_column {
                row.selected_paint.to_style(theme)
            } else {
                style
            };
            line.push(self.separator(index, false), style);
            let text = text_or_missing(row.cell(index));
            line.push(&self.fit_cell(text, index, is_selected), cell_style);
        }
        self.cut(line)
    }

    fn pad_label(&self, label: &str) -> String {
        let label = to_drawn_text(label, self.limit);
        pad_to_width(&label, self.widths.label, HorizontalAlignment::Left)
    }

    /// The gap before a column. Only headings show the edge of a subgroup.
    fn separator(&self, index: usize, is_subgroup_shown: bool) -> &'static str {
        match Boundary::find(&self.table.columns, index) {
            Boundary::Group => GROUP_EDGE,
            Boundary::Subgroup if is_subgroup_shown => SUBGROUP_EDGE,
            Boundary::Subgroup | Boundary::Plain => "  ",
        }
    }

    /// A shared heading over its columns and the gaps between them.
    fn center_over(&self, run: &Range<usize>, level: Level) -> String {
        let width = self.widths.span(run);
        let text = level.text(&self.table.columns[run.start]);
        let text = match self.limit {
            WidthLimit::Natural => text.into(),
            WidthLimit::Cells(_) => truncate_to_width(text, width),
        };
        pad_to_width(&text, width, HorizontalAlignment::Center)
    }

    /// A cell aligned right in its column. One that is too long is cut, and
    /// keeps its closing bracket. In a narrowed column it is trimmed first.
    fn fit_cell(&self, text: &str, index: usize, is_selected: bool) -> String {
        let width = self.widths.column(index);
        let mut text = to_drawn_text(text, self.limit);
        let brackets_width = if is_selected { BRACKETS_WIDTH } else { 0 };
        if self.widths.is_narrowed(index) && cell_width(&text) + brackets_width > width {
            text = text.trim().to_owned().into();
        }
        let text = if is_selected {
            format!("[{text}]").into()
        } else {
            text
        };
        let fitted = match self.limit {
            WidthLimit::Cells(_) if cell_width(&text) > width => {
                let bracket = if is_selected && width > 1 { "]" } else { "" };
                format!(
                    "{}{bracket}",
                    truncate_to_width(&text, width - bracket.len())
                )
                .into()
            }
            WidthLimit::Natural | WidthLimit::Cells(_) => text,
        };
        pad_to_width(&fitted, width, HorizontalAlignment::Right)
    }

    fn cut(&self, line: RowBuilder) -> Line<'static> {
        match self.limit {
            WidthLimit::Natural => line.into_line(),
            WidthLimit::Cells(width) => truncate_line(&line.into_line(), usize::from(width)),
        }
    }
}
