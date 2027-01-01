//! One strip of cells per period, with marks where things happened.
//!
//! Positions are fractions of the row's own period, so a day of 23 or 25
//! hours fills its strip.

mod raster;
mod ruler;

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

pub use raster::{StripeCell, StripeMark, StripeSpan, rasterize_stripe};

use crate::{
    cells::to_u16,
    format::pad_to_width,
    glyph::VERTICAL_LINE,
    row::{RowBuilder, measure_column, to_drawn_symbol, to_drawn_text},
    widget::{ChartWidget, draw_lines},
};

/// How a mark is drawn in a [`StripeChart`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StripeGlyph {
    /// One character, one cell wide.
    pub symbol: char,
    /// Its style.
    pub paint: Paint,
}

/// One period of a [`StripeChart`].
#[derive(Debug, Clone, PartialEq)]
pub struct StripeRow {
    label: String,
    marks: Vec<StripeMark<StripeGlyph>>,
    elapsed: Option<f64>,
    figure: String,
    paint: Option<Paint>,
}

impl StripeRow {
    /// A row with its marks, where a later mark covers an earlier one.
    pub fn new(label: impl Into<String>, marks: Vec<StripeMark<StripeGlyph>>) -> Self {
        Self {
            label: label.into(),
            marks,
            elapsed: None,
            figure: String::new(),
            paint: None,
        }
    }

    /// The share of the period that has passed. Default: all of it.
    #[must_use]
    pub const fn with_elapsed(mut self, elapsed: f64) -> Self {
        self.elapsed = Some(elapsed);
        self
    }

    /// Text after the strip, aligned right.
    #[must_use]
    pub fn with_figure(mut self, figure: impl Into<String>) -> Self {
        self.figure = figure.into();
        self
    }

    /// One style for the whole row, in place of a style per piece.
    #[must_use]
    pub fn with_paint(mut self, paint: impl Into<Paint>) -> Self {
        self.paint = Some(paint.into());
        self
    }
}

/// A label above the strips, starting at the cell boundary nearest `position`;
/// one that rounds to the end of the strip is not drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct StripeTick {
    /// A fraction of the period, from 0.0 to 1.0.
    pub position: f64,
    /// The text.
    pub label: String,
}

/// The sizes and the border of a [`StripeChart`].
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StripeSettings {
    /// Cells per strip when there is room. Default 48, half an hour each for
    /// a day.
    pub num_cells: u16,
    /// A narrower strip has a multiple of this many cells. Default 12.
    pub cell_multiple: u16,
    /// The label column is at least this wide. Default 0.
    pub minimum_label_width: u16,
    /// The figure column is at least this wide. Default 0.
    pub minimum_figure_width: u16,
    /// The character on each side of a strip. Default U+2502.
    pub border: char,
}

impl Default for StripeSettings {
    fn default() -> Self {
        Self {
            num_cells: 48,
            cell_multiple: 12,
            minimum_label_width: 0,
            minimum_figure_width: 0,
            border: VERTICAL_LINE,
        }
    }
}

/// Strips one above the other, with an optional ruler.
#[derive(Debug, Clone, PartialEq)]
pub struct StripeChart {
    rows: Vec<StripeRow>,
    ticks: Vec<StripeTick>,
    settings: StripeSettings,
}

/// Cells for each column. No figure column when there is no room for it.
#[derive(Debug, Clone, Copy)]
struct Widths {
    label: usize,
    strip: u16,
    figure: Option<usize>,
}

impl StripeChart {
    /// Rows from top to bottom, in the order given.
    pub fn new(rows: impl IntoIterator<Item = StripeRow>) -> Self {
        Self {
            rows: rows.into_iter().collect(),
            ticks: Vec::new(),
            settings: StripeSettings::default(),
        }
    }

    /// The labels of the ruler row. Without any there is no ruler.
    #[must_use]
    pub fn with_ruler(mut self, ticks: impl IntoIterator<Item = StripeTick>) -> Self {
        self.ticks = ticks.into_iter().collect();
        self
    }

    /// The same chart with other sizes or another border.
    #[must_use]
    pub const fn with_settings(mut self, settings: StripeSettings) -> Self {
        self.settings = settings;
        self
    }

    /// The ruler, then one line per row.
    #[must_use]
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>> {
        if width == WidthLimit::Cells(0) {
            return Vec::new();
        }
        let widths = self.measure(width);
        let ruler = (!self.ticks.is_empty()).then(|| self.draw_ruler(widths, width, theme));
        let rows = self
            .rows
            .iter()
            .map(|row| self.draw_row(row, widths, width, theme));
        ruler
            .into_iter()
            .chain(rows)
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
        let WidthLimit::Cells(width) = limit else {
            return Widths {
                label,
                strip: settings.num_cells,
                figure: Some(figure),
            };
        };
        // Beside the label and the two borders.
        let num_free = usize::from(width).saturating_sub(label + 2);
        let full = num_free
            .checked_sub(figure)
            .and_then(|num_free| settings.fit_strip(num_free))
            .map(|strip| Widths {
                label,
                strip,
                figure: Some(figure),
            });
        full.unwrap_or_else(|| Widths {
            label,
            strip: settings
                .fit_strip(num_free)
                .unwrap_or_else(|| settings.cell_multiple.clamp(1, settings.num_cells.max(1))),
            figure: None,
        })
    }

    fn draw_ruler(&self, widths: Widths, limit: WidthLimit, theme: &Theme) -> Line<'static> {
        let mut row = RowBuilder::default();
        let muted = theme.style(Role::Muted);
        row.push(&" ".repeat(widths.label + 1), muted);
        row.push(&ruler::build_ruler(&self.ticks, widths.strip, limit), muted);
        row.into_line()
    }

    fn draw_row(
        &self,
        row: &StripeRow,
        widths: Widths,
        limit: WidthLimit,
        theme: &Theme,
    ) -> Line<'static> {
        let to_style = |paint: Paint| row.paint.unwrap_or(paint).to_style(theme);
        let muted = to_style(Role::Muted.into());
        let border = to_drawn_symbol(self.settings.border, limit).to_string();
        let label = to_drawn_text(&row.label, limit);
        let mut line = RowBuilder::default();
        line.push(
            &pad_to_width(&label, widths.label, HorizontalAlignment::Left),
            to_style(Role::Accent.into()),
        );
        line.push(&border, muted);
        for cell in rasterize_stripe(&row.marks, row.elapsed, widths.strip) {
            match cell {
                StripeCell::Marked(StripeGlyph { symbol, paint }) => {
                    line.push(&to_drawn_symbol(symbol, limit).to_string(), to_style(paint));
                }
                StripeCell::Empty | StripeCell::Pending => line.push(" ", muted),
            }
        }
        line.push(&border, muted);
        if let Some(width) = widths.figure {
            let figure = to_drawn_text(&row.figure, limit);
            line.push(
                &pad_to_width(&figure, width, HorizontalAlignment::Right),
                to_style(Role::Value.into()),
            );
        }
        line.into_line()
    }
}

impl StripeSettings {
    /// The cells of a strip that has `num_free` cells of room, or `None` when
    /// not even the smallest strip fits.
    fn fit_strip(&self, num_free: usize) -> Option<u16> {
        let num_free = to_u16(num_free);
        if self.num_cells <= num_free {
            return Some(self.num_cells);
        }
        let multiple = self.cell_multiple.max(1);
        Some(num_free / multiple * multiple).filter(|num_cells| *num_cells > 0)
    }
}

impl Widget for ChartWidget<'_, StripeChart> {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let lines = self
            .part
            .to_lines(WidthLimit::Cells(area.width), &self.theme);
        draw_lines(&lines, area, buffer);
    }
}
