//! Which cell of a column chart holds what.

use std::ops::Range;

use crate::cells::to_whole_cells;

/// The cells of slot `index` out of `num_slots` in a plot `width` cells wide.
pub const fn find_slot(index: usize, num_slots: usize, width: u16) -> Range<usize> {
    let width = width as usize;
    index * width / num_slots..(index + 1) * width / num_slots
}

/// How many eighths of row `row` a bar fills, counted from the bottom of the
/// row. Row 0 is the top one of `height`.
pub fn count_filled_eighths(value: f64, maximum: f64, height: u16, row: u16) -> u16 {
    let num_filled_rows = value / maximum * f64::from(height);
    let num_rows_below = f64::from(height - row - 1);
    let filled = (num_filled_rows - num_rows_below).clamp(0.0, 1.0);
    to_whole_cells((filled * 8.0).round(), 8)
}

/// The row an average falls on.
pub fn find_average_row(average: f64, maximum: f64, height: u16) -> u16 {
    let num_rows_above = (1.0 - average / maximum) * f64::from(height);
    to_whole_cells(num_rows_above.floor(), height.saturating_sub(1))
}
