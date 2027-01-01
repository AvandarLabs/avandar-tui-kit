//! Tests for keeping a row in view, and for scrolling a body.

use super::*;

#[test]
fn a_row_on_screen_moves_nothing() {
    for row in 3..8 {
        assert_eq!(first_row_to_show(3, row, 5, 20), 3);
    }
}

#[test]
fn a_row_off_screen_is_reached_by_the_shortest_way() {
    assert_eq!(first_row_to_show(3, 8, 5, 20), 4);
    assert_eq!(first_row_to_show(3, 2, 5, 20), 2);
    assert_eq!(first_row_to_show(3, 19, 5, 20), 15);
    assert_eq!(first_row_to_show(3, 0, 5, 20), 0);
}

#[test]
fn every_row_is_on_screen_and_no_row_is_blank() {
    for num_rows in 0..9 {
        for visible_rows in 1..9 {
            for row in 0..12 {
                for old_first_row in 0..12 {
                    let first_row = first_row_to_show(old_first_row, row, visible_rows, num_rows);
                    let last_row = row.min(num_rows.saturating_sub(1));
                    assert!(first_row <= last_row, "{first_row} hides {last_row}");
                    assert!(last_row < first_row + visible_rows);
                    assert!(first_row + visible_rows <= num_rows.max(visible_rows));
                    let again = first_row_to_show(first_row, row, visible_rows, num_rows);
                    assert_eq!(again, first_row);
                }
            }
        }
    }
}

#[test]
fn without_room_the_first_row_is_kept() {
    assert_eq!(first_row_to_show(7, 2, 0, 20), 7);
}

#[test]
fn a_body_stops_at_both_ends_and_says_how_far_it_moved() {
    assert_eq!(scroll_offset_by(4, 3, 5, 20), (7, 3));
    assert_eq!(scroll_offset_by(4, -3, 5, 20), (1, -3));
    assert_eq!(scroll_offset_by(4, -9, 5, 20), (0, -4));
    assert_eq!(scroll_offset_by(4, i32::MAX, 5, 20), (15, 11));
    assert_eq!(scroll_offset_by(4, i32::MIN, 5, 20), (0, -4));
    assert_eq!(scroll_offset_by(4, 0, 5, 20), (4, 0));
}

#[test]
fn a_body_that_fits_does_not_scroll() {
    assert_eq!(scroll_offset_by(0, 1, 5, 5), (0, 0));
    assert_eq!(scroll_offset_by(0, 1, 5, 0), (0, 0));
}

#[test]
fn a_window_of_no_rows_scrolls_as_a_window_of_one() {
    assert_eq!(scroll_offset_by(0, 9, 0, 3), (2, 2));
    assert_eq!(scroll_offset_by(0, 9, 1, 3), (2, 2));
}

#[test]
fn an_offset_past_the_last_page_counts_from_that_page() {
    assert_eq!(scroll_offset_by(usize::MAX, 1, 5, 20), (15, 0));
    assert_eq!(scroll_offset_by(90, -2, 5, 20), (13, -2));
}

#[test]
fn a_text_of_any_length_is_counted_without_overflow() {
    let (offset, moved_rows) = scroll_offset_by(0, i32::MAX, 1, usize::MAX);
    assert_eq!(offset, i32::MAX as usize);
    assert_eq!(moved_rows, i32::MAX);
    // One row more than `i32` holds, which only a move up can ask for.
    assert_eq!(
        scroll_offset_by(1 << 31, i32::MIN, 1, usize::MAX),
        (0, i32::MIN)
    );
    assert_eq!(
        first_row_to_show(0, usize::MAX, 1, usize::MAX),
        usize::MAX - 1
    );
}
