//! Vertical bars, one per period, with an optional average across them.

mod grid;

use avandar_tui_widgets::style::{
    theme::{Paint, Role, Theme},
    width::{cell_width, text_to_portable},
};
use ratatui::{
    buffer::Buffer,
    layout::{HorizontalAlignment, Rect, Size},
    style::Style,
    text::Line,
    widgets::Widget,
};

use crate::{
    cells::{find_peak, to_drawn_value, to_u16},
    fit::ChartFit,
    format::{number_to_text, pad_to_width},
    glyph::{AVERAGE_DOT, VERTICAL_EIGHTHS, VERTICAL_LINE},
    row::{RowBuilder, measure_column},
    widget::{ChartWidget, draw_lines},
};

/// A scale never ends below this, so a chart of zeros has one.
const SMALLEST_MAXIMUM: f64 = 0.1;

/// A period's label, in a long and a short form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnLabel {
    /// Used when the slot has a cell to spare.
    pub full: String,
    /// Used when the full one leaves no cell to spare and this one fits.
    pub short: String,
}

/// The scale and the styles of a [`ColumnChart`].
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq)]
pub struct ColumnChartSettings {
    /// Decimals of the scale's numbers. Default 1.
    pub num_scale_decimals: usize,
    /// The scale's column is at least this wide. Default 7.
    pub minimum_scale_width: u16,
    /// Default `Role::Accent`.
    pub bar_paint: Paint,
    /// Default `Role::Info`.
    pub average_paint: Paint,
    /// The scale's numbers and line. Default `Role::Accent`.
    pub scale_paint: Paint,
}

impl Default for ColumnChartSettings {
    fn default() -> Self {
        Self {
            num_scale_decimals: 1,
            minimum_scale_width: 7,
            bar_paint: Paint::Role(Role::Accent),
            average_paint: Paint::Role(Role::Info),
            scale_paint: Paint::Role(Role::Accent),
        }
    }
}

/// One vertical bar per period, all on one scale from zero.
#[derive(Debug, Clone, PartialEq)]
pub struct ColumnChart {
    values: Vec<Option<f64>>,
    labels: Vec<ColumnLabel>,
    average: Option<f64>,
    settings: ColumnChartSettings,
}

/// The plot beside the scale, once its size is known.
#[derive(Debug, Clone, Copy)]
struct Plot {
    width: u16,
    height: u16,
    maximum: f64,
    average_row: Option<u16>,
}

impl ColumnChart {
    /// Oldest first. `None` keeps an empty slot for a missing period.
    pub fn new(values: impl IntoIterator<Item = Option<f64>>) -> Self {
        Self {
            values: values.into_iter().map(to_drawn_value).collect(),
            labels: Vec::new(),
            average: None,
            settings: ColumnChartSettings::default(),
        }
    }

    /// One label per value. Without any there is no label row.
    #[must_use]
    pub fn with_labels(mut self, labels: impl IntoIterator<Item = ColumnLabel>) -> Self {
        self.labels = labels.into_iter().collect();
        self
    }

    /// Draws `average` as a dotted row, with its number on the scale. The app
    /// decides what it covers. `None` or a number that is not finite draws none.
    #[must_use]
    pub fn with_average(mut self, average: Option<f64>) -> Self {
        self.average = average.filter(|average| average.is_finite());
        self
    }

    /// The same chart with another scale or other styles.
    #[must_use]
    pub const fn with_settings(mut self, settings: ColumnChartSettings) -> Self {
        self.settings = settings;
        self
    }

    /// The smallest size that draws: the scale's column plus two cells per
    /// value, and one row above the labels. The width is capped at
    /// [`u16::MAX`]: a chart that needs more never fits.
    #[must_use]
    pub fn minimum_size(&self) -> Size {
        let width = to_u16(self.measure_minimum_width());
        Size::new(width, 1 + self.count_label_rows())
    }

    /// Whether the chart draws at `size`, and why not.
    #[must_use]
    pub fn fit(&self, size: Size) -> ChartFit {
        let minimum = self.minimum_size();
        if self.values.iter().all(Option::is_none) {
            ChartFit::NoData
        } else if usize::from(size.width) < self.measure_minimum_width()
            || size.height < minimum.height
        {
            ChartFit::TooSmall
        } else {
            ChartFit::Fits
        }
    }

    /// The scale and the bars from top to bottom, then the labels. Blank lines
    /// when [`Self::fit`] is not [`ChartFit::Fits`].
    #[must_use]
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        if self.fit(size) != ChartFit::Fits {
            return vec![Line::default(); usize::from(size.height)];
        }
        let plot = self.create_plot(size);
        let mut lines: Vec<_> = (0..plot.height)
            .map(|row| self.draw_row(&plot, row, theme))
            .collect();
        if !self.labels.is_empty() {
            lines.push(self.draw_labels(plot.width, theme));
        }
        lines
    }

    /// A widget that draws the lines of [`Self::to_lines`] for its area.
    #[must_use]
    pub const fn to_widget(&self, theme: &Theme) -> ChartWidget<'_, Self> {
        ChartWidget::new(self, theme)
    }

    fn count_label_rows(&self) -> u16 {
        u16::from(!self.labels.is_empty())
    }

    /// [`Self::minimum_size`]'s width before it is capped.
    fn measure_minimum_width(&self) -> usize {
        let num_slot_cells = self.values.len().saturating_mul(2);
        self.measure_scale()
            .saturating_add(1)
            .saturating_add(num_slot_cells)
    }

    fn maximum(&self) -> f64 {
        find_peak(self.values.iter().copied())
            .unwrap_or_default()
            .max(SMALLEST_MAXIMUM)
    }

    fn value_to_scale_text(&self, value: f64) -> String {
        number_to_text(Some(value), self.settings.num_scale_decimals)
    }

    /// The width of the scale's numbers.
    fn measure_scale(&self) -> usize {
        let maximum = self.value_to_scale_text(self.maximum());
        let average = self
            .average
            .map(|average| self.value_to_scale_text(average))
            .unwrap_or_default();
        measure_column([&*maximum, &*average], self.settings.minimum_scale_width)
    }

    fn create_plot(&self, size: Size) -> Plot {
        let height = size.height - self.count_label_rows();
        let maximum = self.maximum();
        Plot {
            width: size.width - to_u16(self.measure_scale() + 1),
            height,
            maximum,
            average_row: self
                .average
                .map(|average| grid::find_average_row(average, maximum, height)),
        }
    }

    fn draw_row(&self, plot: &Plot, row: u16, theme: &Theme) -> Line<'static> {
        let scale_style = self.settings.scale_paint.to_style(theme);
        let average_style = self.settings.average_paint.to_style(theme);
        let average = self.average.filter(|_| plot.average_row == Some(row));
        let (number, number_style) = match average {
            Some(average) => (self.value_to_scale_text(average), average_style),
            None if row == 0 => (self.value_to_scale_text(plot.maximum), scale_style),
            None if row == plot.height - 1 => ("0".to_owned(), scale_style),
            None => (String::new(), scale_style),
        };
        let mut line = RowBuilder::default();
        let number = pad_to_width(&number, self.measure_scale(), HorizontalAlignment::Right);
        line.push(&number, number_style);
        line.push(&VERTICAL_LINE.to_string(), scale_style);
        let bar_style = self.settings.bar_paint.to_style(theme);
        for symbol in self.find_bar_cells(plot, row) {
            let (symbol, style) = match (average.is_some(), symbol) {
                (true, None) => (AVERAGE_DOT, average_style),
                (true, Some(_)) => (AVERAGE_DOT, lay_over(average_style, bar_style)),
                (false, None) => (' ', Style::new()),
                (false, Some(symbol)) => (symbol, bar_style),
            };
            line.push(&symbol.to_string(), style);
        }
        line.into_line()
    }

    /// The bar's glyph in every cell of a row, or `None` where there is none.
    fn find_bar_cells(&self, plot: &Plot, row: u16) -> Vec<Option<char>> {
        let mut cells = vec![None; usize::from(plot.width)];
        for (index, value) in self.values.iter().enumerate() {
            let Some(value) = value else { continue };
            let num_eighths = grid::count_filled_eighths(*value, plot.maximum, plot.height, row);
            let Some(eighth) = usize::from(num_eighths).checked_sub(1) else {
                continue;
            };
            let slot = grid::find_slot(index, self.values.len(), plot.width);
            // The last cell stays blank, so bars never touch.
            cells[slot.start..slot.end - 1].fill(Some(VERTICAL_EIGHTHS[eighth]));
        }
        cells
    }

    fn draw_labels(&self, plot_width: u16, theme: &Theme) -> Line<'static> {
        let muted = theme.style(Role::Muted);
        let mut line = RowBuilder::default();
        line.push(&" ".repeat(self.measure_scale() + 1), Style::new());
        for index in 0..self.values.len() {
            let slot_width = grid::find_slot(index, self.values.len(), plot_width).len();
            let label = self
                .labels
                .get(index)
                .map(|label| label.find_fitting_form(slot_width))
                .unwrap_or_default();
            // Centered by hand: only the label's own text takes the style.
            let num_spare = slot_width.saturating_sub(cell_width(&label));
            line.push(&" ".repeat(num_spare / 2), Style::new());
            line.push(&label, muted);
            line.push(&" ".repeat(num_spare - num_spare / 2), Style::new());
        }
        line.into_line()
    }
}

impl ColumnLabel {
    /// The form that fits in `width` cells, or nothing.
    fn find_fitting_form(&self, width: usize) -> String {
        let (full, short) = (text_to_portable(&self.full), text_to_portable(&self.short));
        if cell_width(&full) < width {
            full.into_owned()
        } else if cell_width(&short) <= width {
            short.into_owned()
        } else {
            String::new()
        }
    }
}

/// An average's dot over a bar: its own text color on the bar's color, unless
/// the two are one color and the dot would not show.
fn lay_over(average: Style, bar: Style) -> Style {
    Style {
        bg: bar
            .bg
            .or(bar.fg)
            .filter(|color| Some(*color) != average.fg)
            .or(average.bg),
        ..average
    }
}

impl Widget for ChartWidget<'_, ColumnChart> {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let lines = self.part.to_lines(area.as_size(), &self.theme);
        draw_lines(&lines, area, buffer);
    }
}
