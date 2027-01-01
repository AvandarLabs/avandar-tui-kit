//! Horizontal bars, one per row.

use avandar_tui_widgets::style::{
    fit::truncate_line,
    theme::{Paint, Role, Theme},
    width::WidthLimit,
};
use ratatui::{
    buffer::Buffer,
    layout::{HorizontalAlignment, Rect},
    text::Line,
    widgets::Widget,
};

use crate::{
    cells::{find_peak, to_u16, to_whole_cells},
    format::pad_to_width,
    glyph::HORIZONTAL_EIGHTHS,
    row::{RowBuilder, measure_column, to_drawn_text},
    widget::{ChartWidget, draw_lines},
};

/// Bars narrower than this say nothing, so they are left out.
const MINIMUM_BAR_WIDTH: u16 = 4;

/// A horizontal bar `width` cells wide, filled to `value / maximum` at an
/// eighth of a cell. Empty for zero, and at least one eighth for anything
/// above it.
#[must_use]
pub fn build_bar(value: f64, maximum: f64, width: u16) -> String {
    let is_drawable = |number: f64| number.is_finite() && number > 0.0;
    if !is_drawable(value) || !is_drawable(maximum) || width == 0 {
        return String::new();
    }
    let filled = (value / maximum).clamp(0.0, 1.0) * f64::from(width);
    let num_whole = to_whole_cells(filled, width);
    let remainder = filled - f64::from(num_whole);
    let [.., full] = HORIZONTAL_EIGHTHS;
    let mut bar = full.to_string().repeat(usize::from(num_whole));
    // A positive ratio can round to zero, and still gets its eighth.
    if num_whole < width && (remainder > 0.0 || num_whole == 0) {
        let num_eighths = to_whole_cells((remainder * 8.0).ceil(), 8).max(1);
        bar.push(HORIZONTAL_EIGHTHS[usize::from(num_eighths) - 1]);
    }
    bar
}

/// One row of a [`BarChart`].
#[derive(Debug, Clone, PartialEq)]
pub struct BarRow {
    label: String,
    value: Option<f64>,
    figure: String,
    paint: Paint,
    note: String,
}

impl BarRow {
    /// `figure` is the value as the app writes it. `None` draws no bar.
    pub fn new(label: impl Into<String>, value: Option<f64>, figure: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value,
            figure: figure.into(),
            paint: Paint::Role(Role::Value),
            note: String::new(),
        }
    }

    /// The style of the whole row except its note. Default: `Role::Value`.
    #[must_use]
    pub fn with_paint(mut self, paint: impl Into<Paint>) -> Self {
        self.paint = paint.into();
        self
    }

    /// Text after the bar, with its own leading spaces. Drawn muted.
    #[must_use]
    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.note = note.into();
        self
    }
}

/// How wide the columns of a [`BarChart`] are.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarChartSettings {
    /// The most cells a bar takes. Default 34.
    pub bar_width: u16,
    /// The label column is at least this wide. Default 0.
    pub minimum_label_width: u16,
    /// The figure column is at least this wide. Default 0.
    pub minimum_figure_width: u16,
}

impl Default for BarChartSettings {
    fn default() -> Self {
        Self {
            bar_width: 34,
            minimum_label_width: 0,
            minimum_figure_width: 0,
        }
    }
}

/// One labelled bar per row, all on one scale from zero to the largest value.
#[derive(Debug, Clone, PartialEq)]
pub struct BarChart {
    rows: Vec<BarRow>,
    settings: BarChartSettings,
}

/// Cells for the label, the figure and the bar.
#[derive(Debug, Clone, Copy)]
struct Widths {
    label: usize,
    figure: usize,
    bar: u16,
}

impl BarChart {
    /// Rows from top to bottom, in the order given.
    pub fn new(rows: impl IntoIterator<Item = BarRow>) -> Self {
        Self {
            rows: rows.into_iter().collect(),
            settings: BarChartSettings::default(),
        }
    }

    /// The same chart with other column widths.
    #[must_use]
    pub const fn with_settings(mut self, settings: BarChartSettings) -> Self {
        self.settings = settings;
        self
    }

    /// The largest value, or `None` when no row has one above zero. The app
    /// asks this before it decides to draw at all.
    #[must_use]
    pub fn peak(&self) -> Option<f64> {
        find_peak(self.rows.iter().map(|row| row.value))
    }

    /// One line per row. Bars and then text give way when `width` is narrow.
    #[must_use]
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>> {
        if width == WidthLimit::Cells(0) {
            return Vec::new();
        }
        let widths = self.measure(width);
        let peak = self.peak().unwrap_or_default();
        self.rows
            .iter()
            .map(|row| row.to_line(peak, widths, width, theme))
            .map(|line| match width {
                WidthLimit::Natural => line,
                WidthLimit::Cells(width) => truncate_line(&line, usize::from(width)),
            })
            .collect()
    }

    /// A widget that draws the lines of [`Self::to_lines`] for its area.
    #[must_use]
    pub const fn to_widget(&self, theme: &Theme) -> ChartWidget<'_, Self> {
        ChartWidget::new(self, theme)
    }

    fn measure(&self, limit: WidthLimit) -> Widths {
        let settings = &self.settings;
        let labels: Vec<_> = self
            .rows
            .iter()
            .map(|row| to_drawn_text(&row.label, limit))
            .collect();
        let figures: Vec<_> = self
            .rows
            .iter()
            .map(|row| to_drawn_text(&row.figure, limit))
            .collect();
        let label = measure_column(
            labels.iter().map(AsRef::as_ref),
            settings.minimum_label_width,
        );
        let figure = measure_column(
            figures.iter().map(AsRef::as_ref),
            settings.minimum_figure_width,
        );
        let bar = match limit {
            WidthLimit::Natural => settings.bar_width,
            WidthLimit::Cells(width) => {
                let num_free = to_u16(usize::from(width).saturating_sub(label + figure + 2));
                Some(num_free.min(settings.bar_width))
                    .filter(|bar| *bar >= MINIMUM_BAR_WIDTH)
                    .unwrap_or_default()
            }
        };
        Widths { label, figure, bar }
    }
}

impl BarRow {
    fn to_line(
        &self,
        peak: f64,
        widths: Widths,
        limit: WidthLimit,
        theme: &Theme,
    ) -> Line<'static> {
        let style = self.paint.to_style(theme);
        let label = to_drawn_text(&self.label, limit);
        let figure = to_drawn_text(&self.figure, limit);
        let mut row = RowBuilder::default();
        row.push(
            &pad_to_width(&label, widths.label, HorizontalAlignment::Left),
            style,
        );
        row.push(" ", style);
        row.push(
            &pad_to_width(&figure, widths.figure, HorizontalAlignment::Right),
            style,
        );
        row.push(" ", style);
        row.push(
            &build_bar(self.value.unwrap_or_default(), peak, widths.bar),
            style,
        );
        row.push(&to_drawn_text(&self.note, limit), theme.style(Role::Muted));
        row.into_line()
    }
}

impl Widget for ChartWidget<'_, BarChart> {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let lines = self
            .part
            .to_lines(WidthLimit::Cells(area.width), &self.theme);
        draw_lines(&lines, area, buffer);
    }
}
