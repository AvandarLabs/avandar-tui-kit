//! The two rules every list and every scrolling body follows.

#[cfg(test)]
mod tests;

/// The first row to show so that `row` is on screen, moving as little as
/// possible from `first_row` and leaving no blank rows after the last one.
///
/// Without room for a row there is nothing to move, and `first_row` stays for
/// the next size.
///
/// ```
/// use avandar_tui_widgets::layout::first_row_to_show;
///
/// // Rows 0 to 4 are on screen, and the highlight moves to row 6 of 20.
/// assert_eq!(first_row_to_show(0, 6, 5, 20), 2);
/// ```
#[must_use]
pub fn first_row_to_show(
    first_row: usize,
    row: usize,
    visible_rows: usize,
    num_rows: usize,
) -> usize {
    if visible_rows == 0 {
        return first_row;
    }
    let row = row.min(num_rows.saturating_sub(1));
    let first_with_row = (row + 1).saturating_sub(visible_rows);
    first_row
        .clamp(first_with_row, row)
        .min(num_rows.saturating_sub(visible_rows))
}

/// `offset` moved by `rows` and kept between 0 and the last full page. The
/// second value is how far it moved.
///
/// An `offset` past the last full page, which a shorter text or a taller
/// window leaves behind, counts from that page. A `visible_rows` of 0 is
/// treated as a window of one row.
///
/// ```
/// use avandar_tui_widgets::layout::scroll_offset_by;
///
/// // 20 rows in a window of 5: the last full page starts at row 15.
/// assert_eq!(scroll_offset_by(12, 10, 5, 20), (15, 3));
/// assert_eq!(scroll_offset_by(15, 1, 5, 20), (15, 0));
/// ```
#[must_use]
pub fn scroll_offset_by(
    offset: usize,
    rows: i32,
    visible_rows: usize,
    num_rows: usize,
) -> (usize, i32) {
    let last_page = num_rows.saturating_sub(visible_rows.max(1));
    let start = offset.min(last_page);
    let wanted_rows = usize::try_from(rows.unsigned_abs()).unwrap_or(usize::MAX);
    let end = if rows < 0 {
        start.saturating_sub(wanted_rows)
    } else {
        start.saturating_add(wanted_rows).min(last_page)
    };
    // `i32::MIN` rows are one more than `i32` counts upward.
    if end.abs_diff(start) == wanted_rows {
        return (end, rows);
    }
    let moved_rows = i32::try_from(end.abs_diff(start)).unwrap_or(i32::MAX);
    (end, moved_rows * rows.signum())
}
