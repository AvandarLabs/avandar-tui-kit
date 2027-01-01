//! From values to the rows and columns of a plot.

use avandar_tui_widgets::style::width::cell_width;

use super::PlotPoint;
use crate::{cells::to_whole_cells, format::quantity_to_text};

/// The smallest and the largest end of an axis.
const SMALLEST_MAXIMUM: f64 = 0.1;
const LARGEST_MAXIMUM: f64 = 1e300;

/// From this maximum on, a number in the middle of the axis can be two
/// characters longer than the maximum's own.
const WIDE_MIDDLE_FROM: f64 = 5_000.0;

/// The next 1, 2, 5 or 10 times a power of ten at or above `largest`, which
/// counts as at least 0.1 and at most 1e300.
///
/// Use it to scale something beside a plot to the same rounded end, for
/// example a legend or a second chart.
#[must_use]
pub fn axis_maximum_for(largest: f64) -> f64 {
    let is_missing = !largest.is_finite();
    let largest = if is_missing {
        SMALLEST_MAXIMUM
    } else {
        largest
    };
    let largest = largest.clamp(SMALLEST_MAXIMUM, LARGEST_MAXIMUM);
    let magnitude = 10.0_f64.powf(largest.log10().floor());
    let factor = [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .find(|factor| largest <= magnitude * factor)
        .unwrap_or(10.0);
    magnitude * factor
}

/// The cells of the column that holds the axis' numbers. It follows from the
/// maximum alone, so the plot's width does not depend on its height.
pub fn measure_value_column(maximum: f64) -> usize {
    let minimum = if maximum < WIDE_MIDDLE_FROM { 5 } else { 6 };
    (cell_width(&quantity_to_text(maximum)) + 1).max(minimum)
}

/// The number beside grid row `row`, when it has one: the first, the middle
/// and the last row do.
pub fn find_row_value(maximum: f64, num_rows: u16, row: u16) -> Option<f64> {
    let last_row = num_rows - 1;
    (row == 0 || row == num_rows / 2 || row == last_row)
        .then(|| maximum * f64::from(last_row - row) / f64::from(last_row))
}

/// What a plot's grid spans.
#[derive(Debug, Clone, Copy)]
pub struct Scale {
    pub x_end: f64,
    pub maximum: f64,
    pub num_columns: u16,
    pub num_rows: u16,
}

impl Scale {
    /// The column that holds `x`.
    pub fn find_column(&self, x: f64) -> u16 {
        let last_column = self.num_columns.saturating_sub(1);
        let column = (x / self.x_end).clamp(0.0, 1.0) * f64::from(last_column);
        to_whole_cells(column.round(), last_column)
    }

    /// The column and the row that hold `point`.
    pub fn find_cell(&self, point: PlotPoint) -> (u16, u16) {
        let last_row = self.num_rows.saturating_sub(1);
        let row = (1.0 - point.y / self.maximum).clamp(0.0, 1.0) * f64::from(last_row);
        (
            self.find_column(point.x),
            to_whole_cells(row.round(), last_row),
        )
    }
}
