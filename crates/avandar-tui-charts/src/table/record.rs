//! A box-drawn table for a receipt or a status.

use avandar_tui_widgets::style::{
    theme::{Role, Theme},
    width::{WidthLimit, cell_width},
    wrap::wrap_line,
};
use ratatui::{
    buffer::Buffer,
    layout::{HorizontalAlignment, Rect},
    text::Line,
    widgets::Widget,
};

use crate::{
    format::pad_to_width,
    glyph::{BOX_BOTTOM, BOX_MIDDLE, BOX_TOP, HORIZONTAL_LINE, VERTICAL_LINE},
    row::{RowBuilder, measure_column, to_drawn_text},
    widget::{ChartWidget, draw_lines},
};

#[cfg(test)]
thread_local! {
    /// The rows boxed on this thread, for the tests.
    pub static BOXED_ROWS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// What labels a value in the stacked form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StackedLabels {
    /// `Header: value`, one line per column.
    #[default]
    Headers,
    /// `first cell: second cell`, for a table of names and values. Only a
    /// row of exactly two cells; any other is labelled by the headers.
    FirstColumn,
}

/// A table drawn as a box, or as stacked records when the box does not fit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordTable {
    headers: Vec<String>,
    rows: Vec<Vec<String>>,
    title: Option<String>,
    empty_text: Option<String>,
    stacked_labels: StackedLabels,
}

impl RecordTable {
    /// One header per column. Missing cells are blank and extra ones ignored.
    #[must_use]
    pub const fn new(headers: Vec<String>, rows: Vec<Vec<String>>) -> Self {
        Self {
            headers,
            rows,
            title: None,
            empty_text: None,
            stacked_labels: StackedLabels::Headers,
        }
    }

    /// A line above the table, with a blank one before the table or
    /// each record.
    #[must_use]
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// The line shown under a table with no rows. Default: none.
    #[must_use]
    pub fn with_empty_text(mut self, text: impl Into<String>) -> Self {
        self.empty_text = Some(text.into());
        self
    }

    /// What labels a value when the records are stacked.
    #[must_use]
    pub const fn with_stacked_labels(mut self, labels: StackedLabels) -> Self {
        self.stacked_labels = labels;
        self
    }

    /// The box, or the stacked records when any line of it is wider than
    /// `width`. Values wrap and are never cut. Cells past the last header are
    /// ignored, and the stacked form leaves out missing cells and any header
    /// that labels no value.
    ///
    /// A control character in any text, a line break or tab included, is drawn
    /// as one space, [`WidthLimit::Natural`] too. Natural is always a box and
    /// otherwise keeps every text as passed; a width in cells also rewrites
    /// the clusters terminals disagree on. A width of zero gives no lines.
    #[must_use]
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>> {
        if width == WidthLimit::Cells(0) {
            return Vec::new();
        }
        let drawn = self.to_drawn(width);
        let widths = drawn.measure_widths();
        if let WidthLimit::Cells(width) = width
            && !drawn.is_box_fitting(&widths, width)
        {
            return drawn.draw_stack(width, theme);
        }
        drawn
            .draw_box(&widths)
            .iter()
            .map(|(text, role)| create_line(text, *role, theme))
            .collect()
    }

    /// A widget that draws the lines of [`Self::to_lines`] for its area.
    #[must_use]
    pub const fn to_widget(&self, theme: &Theme) -> ChartWidget<'_, Self> {
        ChartWidget::new(self, theme)
    }

    /// The same table with every text as it is drawn. A control character is a
    /// space, in print too: a line break inside a cell would break the box.
    fn to_drawn(&self, limit: WidthLimit) -> Self {
        let clean = |text: &String| {
            let text = text.replace(char::is_control, " ");
            to_drawn_text(&text, limit).into_owned()
        };
        Self {
            headers: self.headers.iter().map(clean).collect(),
            rows: self
                .rows
                .iter()
                .map(|row| row.iter().map(clean).collect())
                .collect(),
            title: self.title.as_ref().map(clean),
            empty_text: self.empty_text.as_ref().map(clean),
            stacked_labels: self.stacked_labels,
        }
    }

    fn measure_widths(&self) -> Vec<usize> {
        (0..self.headers.len())
            .map(|column| {
                let cells = self.rows.iter().filter_map(|row| row.get(column));
                measure_column(cells.chain([&self.headers[column]]).map(String::as_str), 0)
            })
            .collect()
    }

    /// Whether every line of the box is within `limit` cells. The border is as
    /// wide as every row, so no row has to be built to tell.
    fn is_box_fitting(&self, widths: &[usize], limit: u16) -> bool {
        let border = build_border(widths, BOX_TOP);
        [
            Some(border.as_str()),
            self.title.as_deref(),
            self.find_empty_text(),
        ]
        .into_iter()
        .flatten()
        .all(|text| cell_width(text) <= usize::from(limit))
    }

    fn draw_box(&self, widths: &[usize]) -> Vec<(String, Role)> {
        let mut lines = Vec::new();
        if let Some(title) = &self.title {
            lines.extend([
                (title.clone(), Role::Heading),
                (String::new(), Role::Heading),
            ]);
        }
        lines.push((build_border(widths, BOX_TOP), Role::Muted));
        lines.push((build_row(&self.headers, widths), Role::Accent));
        lines.push((build_border(widths, BOX_MIDDLE), Role::Muted));
        lines.extend(
            self.rows
                .iter()
                .map(|row| {
                    #[cfg(test)]
                    BOXED_ROWS.set(BOXED_ROWS.get() + 1);
                    (build_row(row, widths), Role::Value)
                }),
        );
        lines.push((build_border(widths, BOX_BOTTOM), Role::Muted));
        lines.extend(
            self.find_empty_text()
                .map(|text| (text.to_owned(), Role::Muted)),
        );
        lines
    }

    fn draw_stack(&self, width: u16, theme: &Theme) -> Vec<Line<'static>> {
        let wrap = |text: &str, role| wrap_line(&create_line(text, role, theme), width);
        let mut lines: Vec<_> = self
            .title
            .iter()
            .flat_map(|title| wrap(title, Role::Heading))
            .collect();
        for row in &self.rows {
            lines.push(Line::default());
            lines.extend(
                self.label_values(row)
                    .iter()
                    .flat_map(|text| wrap(text, Role::Value)),
            );
        }
        lines.extend(
            self.find_empty_text()
                .into_iter()
                .flat_map(|text| wrap(text, Role::Muted)),
        );
        lines
    }

    fn label_values(&self, row: &[String]) -> Vec<String> {
        match (self.stacked_labels, row) {
            (StackedLabels::FirstColumn, [name, value]) if self.headers.len() >= 2 => {
                vec![format!("{name}: {value}")]
            }
            (StackedLabels::FirstColumn | StackedLabels::Headers, _) => {
                let labelled = self.headers.iter().zip(row);
                labelled
                    .map(|(header, cell)| format!("{header}: {cell}"))
                    .collect()
            }
        }
    }

    fn find_empty_text(&self) -> Option<&str> {
        self.empty_text.as_deref().filter(|_| self.rows.is_empty())
    }
}

fn create_line(text: &str, role: Role, theme: &Theme) -> Line<'static> {
    let mut row = RowBuilder::default();
    row.push(text, theme.style(role));
    row.into_line()
}

/// `corners` are the left end, the crossing and the right end.
fn build_border(widths: &[usize], corners: [char; 3]) -> String {
    let [left, crossing, right] = corners;
    let line = HORIZONTAL_LINE.to_string();
    let parts: Vec<_> = widths.iter().map(|width| line.repeat(width + 2)).collect();
    format!("{left}{}{right}", parts.join(&crossing.to_string()))
}

fn build_row(cells: &[String], widths: &[usize]) -> String {
    let mut row = VERTICAL_LINE.to_string();
    for (column, width) in widths.iter().enumerate() {
        let cell = cells.get(column).map_or("", String::as_str);
        row.push(' ');
        row.push_str(&pad_to_width(cell, *width, HorizontalAlignment::Left));
        row.push(' ');
        row.push(VERTICAL_LINE);
    }
    // A box without columns still has two ends, as its borders do.
    if widths.is_empty() {
        row.push(VERTICAL_LINE);
    }
    row
}

impl Widget for ChartWidget<'_, RecordTable> {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let lines = self
            .part
            .to_lines(WidthLimit::Cells(area.width), &self.theme);
        draw_lines(&lines, area, buffer);
    }
}
