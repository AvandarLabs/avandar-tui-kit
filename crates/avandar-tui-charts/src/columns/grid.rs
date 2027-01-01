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
    let rows = f64::from(height);
    let filled_rows = (average / maximum).clamp(0.0, 1.0) * rows;
    let nearest_row = filled_rows.round();
    // Only the rounding error of the division may move a value onto a
    // boundary, so that the average shares the top row of an equal bar.
    let tolerance = 4.0 * f64::EPSILON * filled_rows;
    let top = if (filled_rows - nearest_row).abs() <= tolerance {
        nearest_row
    } else {
        filled_rows.ceil()
    };
    to_whole_cells(rows - top, height.saturating_sub(1))
}

#[cfg(test)]
mod tests {
    use super::find_average_row;

    #[test]
    fn average_rows_match_integer_arithmetic() {
        for height in 1_u16..=30 {
            for peak in 10_u32..=120 {
                for divisor in [1_u32, 10, 100, 7] {
                    for value in 0..=peak {
                        let scale = f64::from(divisor);
                        let expected = (peak - value) * u32::from(height) / peak;
                        let row = find_average_row(
                            f64::from(value) / scale,
                            f64::from(peak) / scale,
                            height,
                        );
                        assert_eq!(u32::from(row), expected.min(u32::from(height - 1)));
                    }
                }
                for sum in 0..=7 * peak {
                    let expected = (7 * peak - sum) * u32::from(height) / (7 * peak);
                    let row = find_average_row(f64::from(sum) / 7.0, f64::from(peak), height);
                    assert_eq!(u32::from(row), expected.min(u32::from(height - 1)));
                }
            }
        }
        assert_eq!(find_average_row(-1.0, 10.0, 5), 4);
        assert_eq!(find_average_row(12.0, 10.0, 5), 0);
    }
}
