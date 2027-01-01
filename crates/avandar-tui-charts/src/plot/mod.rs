//! Several series on one pair of axes, drawn with ASCII.

mod axis;
mod grid;
mod scale;
mod smooth;
#[cfg(test)]
mod tests;

use avandar_tui_widgets::style::{
    theme::{Paint, Role, Theme},
    width::{WidthLimit, cell_width, text_to_portable},
};
use ratatui::{
    buffer::Buffer,
    layout::{HorizontalAlignment, Rect, Size},
    style::Style,
    text::Line,
    widgets::Widget,
};

pub use scale::axis_maximum_for;
pub use smooth::smooth_curve;

use crate::{
    cells::{find_peak, to_u16},
    fit::ChartFit,
    format::{pad_to_width, quantity_to_text},
    row::{RowBuilder, to_drawn_symbol},
    widget::{ChartWidget, draw_lines},
};
use grid::Grid;
use scale::Scale;

/// Fewer columns or rows than these do not show a curve.
const MINIMUM_COLUMNS: u16 = 8;
const MINIMUM_ROWS: u16 = 3;

/// A place in a plot, in the app's units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlotPoint {
    /// Along the horizontal axis, from 0.
    pub x: f64,
    /// Along the vertical axis, from 0.
    pub y: f64,
}

/// What tells a series apart without color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlotPattern {
    /// `-`, `|`, `/` and `\` by direction.
    Solid,
    /// The solid strokes with every fourth cell left out.
    Dashed,
    /// `.` in every cell.
    Dotted,
}

/// A symbol at an exact point, drawn over every line. ASCII is the
/// convention: `o` where something began, `x` where it ended.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlotMarker {
    /// Where it is.
    pub point: PlotPoint,
    /// One character, one cell wide. Any other is drawn as `?`.
    pub symbol: char,
}

/// One line of a [`LinePlot`].
#[derive(Debug, Clone, PartialEq)]
pub struct PlotSeries {
    points: Vec<PlotPoint>,
    pattern: PlotPattern,
    paint: Paint,
    cutoff: f64,
    markers: Vec<PlotMarker>,
}

/// A label under the plot, centered on `x`.
#[derive(Debug, Clone, PartialEq)]
pub struct PlotTick {
    /// Where it is on the horizontal axis.
    pub x: f64,
    /// The text.
    pub label: String,
}

/// Lines over one horizontal and one vertical axis, both from zero.
#[derive(Debug, Clone, PartialEq)]
pub struct LinePlot {
    series: Vec<PlotSeries>,
    x_end: f64,
    ticks: Vec<PlotTick>,
    end_label: Option<EndLabel>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct EndLabel {
    series_index: usize,
    text: String,
}

/// Where everything of a plot goes, once its size is known.
struct Layout {
    value_column: usize,
    scale: Scale,
    tick_rows: Vec<String>,
}

impl PlotPoint {
    const fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

impl PlotSeries {
    /// Points in order of `x`. A point that is not finite breaks the line.
    pub fn new(points: Vec<PlotPoint>, pattern: PlotPattern, paint: impl Into<Paint>) -> Self {
        Self {
            points,
            pattern,
            paint: paint.into(),
            cutoff: f64::INFINITY,
            markers: Vec::new(),
        }
    }

    /// Nothing is drawn past this `x`: the line stops exactly there, between
    /// points if it has to, and later markers are left out. A cutoff that is
    /// not finite means no cutoff.
    #[must_use]
    pub const fn with_cutoff(mut self, x: f64) -> Self {
        self.cutoff = if x.is_finite() { x } else { f64::INFINITY };
        self
    }

    /// Symbols over the lines.
    #[must_use]
    pub fn with_markers(mut self, markers: Vec<PlotMarker>) -> Self {
        self.markers = markers;
        self
    }

    /// The points that are drawn, in runs that a missing point breaks. The last
    /// run ends at the cutoff.
    fn find_runs(&self) -> Vec<Vec<PlotPoint>> {
        let mut runs = Vec::new();
        let mut run: Vec<PlotPoint> = Vec::new();
        for point in &self.points {
            if !point.is_finite() {
                runs.push(std::mem::take(&mut run));
            } else if point.x <= self.cutoff {
                run.push(*point);
            } else {
                let end = run
                    .last()
                    .filter(|last| last.x < self.cutoff)
                    .map(|last| cut_segment(*last, *point, self.cutoff));
                run.extend(end);
                break;
            }
        }
        runs.push(run);
        runs.retain(|run| !run.is_empty());
        runs
    }

    fn find_markers(&self) -> impl Iterator<Item = PlotMarker> {
        self.markers
            .iter()
            .copied()
            .filter(|marker| marker.point.is_finite() && marker.point.x <= self.cutoff)
    }
}

/// The point at `x` on the way from `start` to `end`.
fn cut_segment(start: PlotPoint, end: PlotPoint, x: f64) -> PlotPoint {
    let fraction = (x - start.x) / (end.x - start.x);
    let risen = (end.y - start.y) * fraction;
    PlotPoint {
        x,
        y: start.y + risen,
    }
}

impl LinePlot {
    /// Later series are drawn over earlier ones. The horizontal axis runs
    /// from 0 to `x_end`. An `x_end` that is missing or below 1 counts as 1.
    /// A point past `x_end` is drawn in the last column, so end a longer series
    /// with `with_cutoff(x_end)`.
    #[must_use]
    pub const fn new(series: Vec<PlotSeries>, x_end: f64) -> Self {
        Self {
            series,
            x_end: if x_end.is_finite() {
                x_end.max(1.0)
            } else {
                1.0
            },
            ticks: Vec::new(),
            end_label: None,
        }
    }

    /// Labels under the axis, in order of `x`. Labels that collide take extra
    /// rows from the grid, and an empty label or one wider than the plot is
    /// left out.
    #[must_use]
    pub fn with_ticks(mut self, ticks: Vec<PlotTick>) -> Self {
        self.ticks = ticks;
        self
    }

    /// Text in a column of its own at the right, on the row where the last
    /// drawn point of `series_index` falls, in that series' paint.
    #[must_use]
    pub fn with_end_label(mut self, series_index: usize, text: impl Into<String>) -> Self {
        let text = text_to_portable(&text.into()).into_owned();
        self.end_label = Some(EndLabel { series_index, text });
        self
    }

    /// The columns the lines get out of `width`, whatever the height. Ticks
    /// do not change it, so an app asks before it picks how many to make.
    #[must_use]
    pub fn plot_width(&self, width: u16) -> u16 {
        let value_column = scale::measure_value_column(self.find_maximum());
        to_u16(usize::from(width).saturating_sub(value_column + 1 + self.measure_end_column()))
    }

    /// Whether the plot draws at `size`, and why not.
    #[must_use]
    pub fn fit(&self, size: Size) -> ChartFit {
        self.lay_out(size).err().unwrap_or(ChartFit::Fits)
    }

    /// The grid, the axis and the tick rows. Blank lines when [`Self::fit`] is
    /// not [`ChartFit::Fits`].
    #[must_use]
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        let Ok(layout) = self.lay_out(size) else {
            return vec![Line::default(); usize::from(size.height)];
        };
        let muted = theme.style(Role::Muted);
        let mut lines = self.draw_grid(&layout, theme);
        let margin = " ".repeat(layout.value_column);
        let axis = "-".repeat(usize::from(layout.scale.num_columns));
        let mut push_muted = |text: &str| {
            let mut line = RowBuilder::default();
            line.push(text, muted);
            lines.push(line.into_line());
        };
        push_muted(&format!("{margin}+{axis}"));
        for labels in &layout.tick_rows {
            push_muted(&format!("{margin} {labels}"));
        }
        lines
    }

    /// A widget that draws the lines of [`Self::to_lines`] for its area.
    #[must_use]
    pub const fn to_widget(&self, theme: &Theme) -> ChartWidget<'_, Self> {
        ChartWidget::new(self, theme)
    }

    fn find_maximum(&self) -> f64 {
        let runs = self.series.iter().flat_map(PlotSeries::find_runs);
        let points: Vec<_> = runs.flatten().collect();
        // Without a point nothing is drawn, so no marker counts either.
        let markers = self.series.iter().flat_map(PlotSeries::find_markers);
        let markers = markers.filter(|_| !points.is_empty());
        let drawn = points
            .iter()
            .copied()
            .chain(markers.map(|marker| marker.point));
        let largest = find_peak(drawn.map(|point| Some(point.y)));
        axis_maximum_for(largest.unwrap_or_default())
    }

    /// The end label and the space before it.
    fn measure_end_column(&self) -> usize {
        let label = self.end_label.as_ref();
        label.map_or(0, |label| cell_width(&label.text) + 1)
    }

    /// Where everything goes at `size`, or why the plot cannot draw there.
    fn lay_out(&self, size: Size) -> Result<Layout, ChartFit> {
        // Settles in one direction: the maximum gives the width, the width and
        // the ticks give the tick rows, and those give the grid's rows.
        if self
            .series
            .iter()
            .all(|series| series.find_runs().is_empty())
        {
            return Err(ChartFit::NoData);
        }
        let maximum = self.find_maximum();
        let mut scale = Scale {
            x_end: self.x_end,
            maximum,
            num_columns: self.plot_width(size.width),
            num_rows: 0,
        };
        if scale.num_columns < MINIMUM_COLUMNS {
            return Err(ChartFit::TooSmall);
        }
        // The height less the axis and the fewest rows a grid may have.
        let max_tick_rows = size.height.saturating_sub(MINIMUM_ROWS + 1);
        let tick_rows = axis::build_tick_rows(&self.ticks, &scale, max_tick_rows.into())
            .ok_or(ChartFit::TooSmall)?;
        scale.num_rows = size.height.saturating_sub(to_u16(tick_rows.len() + 1));
        if scale.num_rows < MINIMUM_ROWS {
            return Err(ChartFit::TooSmall);
        }
        Ok(Layout {
            value_column: scale::measure_value_column(maximum),
            scale,
            tick_rows,
        })
    }

    fn draw_grid(&self, layout: &Layout, theme: &Theme) -> Vec<Line<'static>> {
        let grid = Grid::draw(&self.series, layout.scale);
        let muted = theme.style(Role::Muted);
        let screen = WidthLimit::Cells(u16::MAX);
        let label_row = self.find_label_row(&layout.scale);
        (0..layout.scale.num_rows)
            .zip(grid.rows())
            .map(|(row, cells)| {
                let mut line = RowBuilder::default();
                line.push(&layout.build_value_cell(row), muted);
                for cell in cells {
                    let (symbol, style) = cell.map_or((' ', Style::new()), |stroke| {
                        let paint = self.series[stroke.series_index].paint;
                        (
                            to_drawn_symbol(stroke.symbol, screen),
                            paint.to_style(theme),
                        )
                    });
                    line.push(&symbol.to_string(), style);
                }
                self.draw_end_label(&mut line, label_row == Some(row), theme);
                line.into_line()
            })
            .collect()
    }

    /// The row where the last drawn point of the labelled series falls.
    fn find_label_row(&self, scale: &Scale) -> Option<u16> {
        let series = self.series.get(self.end_label.as_ref()?.series_index)?;
        let last = series.find_runs().into_iter().flatten().last()?;
        Some(scale.find_cell(last).1)
    }

    /// The end label on its row, and blanks as wide on every other one.
    fn draw_end_label(&self, line: &mut RowBuilder, is_label_row: bool, theme: &Theme) {
        let Some(label) = &self.end_label else {
            return;
        };
        let series = self.series.get(label.series_index).filter(|_| is_label_row);
        if let Some(series) = series {
            line.push(" ", Style::new());
            line.push(&label.text, series.paint.to_style(theme));
        } else {
            line.push(&" ".repeat(self.measure_end_column()), Style::new());
        }
    }
}

impl Layout {
    /// The value beside a row, aligned right, and the axis.
    fn build_value_cell(&self, row: u16) -> String {
        let value = scale::find_row_value(self.scale.maximum, self.scale.num_rows, row);
        // A number that does not fit is left out, never pushed into the plot.
        let text = value
            .map(quantity_to_text)
            .filter(|text| cell_width(text) <= self.value_column)
            .unwrap_or_default();
        let column = pad_to_width(&text, self.value_column, HorizontalAlignment::Right);
        format!("{column}|")
    }
}

impl Widget for ChartWidget<'_, LinePlot> {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let lines = self.part.to_lines(area.as_size(), &self.theme);
        draw_lines(&lines, area, buffer);
    }
}
