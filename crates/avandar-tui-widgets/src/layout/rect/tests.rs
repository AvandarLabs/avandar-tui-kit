//! Tests for centered and inset rectangles.

use super::*;

/// Every size up to 9 by 9, away from the corner of the screen.
fn all_areas() -> impl Iterator<Item = Rect> {
    (0..=9).flat_map(|width| (0..=9).map(move |height| Rect::new(3, 5, width, height)))
}

#[test]
fn an_odd_cell_left_over_goes_to_the_right_and_the_bottom() {
    let area = Rect::new(10, 20, 9, 6);
    let centered = centered_rect(area, Size::new(4, 3));
    assert_eq!(centered, Rect::new(12, 21, 4, 3));
}

#[test]
fn a_centered_rectangle_never_leaves_its_area() {
    let area = Rect::new(10, 20, 9, 6);
    assert_eq!(centered_rect(area, Size::new(40, 40)), area);
    assert_eq!(
        centered_rect(area, Size::new(40, 2)),
        Rect::new(10, 22, 9, 2)
    );
    for area in all_areas() {
        for wanted in all_areas() {
            let centered = centered_rect(area, wanted.as_size());
            assert_eq!(centered.intersection(area), centered);
            assert_eq!(centered.width, wanted.width.min(area.width));
            assert_eq!(centered.height, wanted.height.min(area.height));
        }
    }
}

#[test]
fn an_inset_rectangle_loses_the_same_at_both_ends() {
    let area = Rect::new(10, 20, 9, 6);
    assert_eq!(inset_rect(area, 2, 1), Rect::new(12, 21, 5, 4));
    assert_eq!(inset_rect(area, 0, 0), area);
}

#[test]
fn an_inset_that_leaves_nothing_is_empty_in_the_middle() {
    let area = Rect::new(10, 20, 9, 6);
    let middle = Rect::new(14, 23, 0, 0);
    for (horizontal, vertical) in [(5, 0), (0, 3), (5, 3), (u16::MAX, u16::MAX)] {
        assert_eq!(inset_rect(area, horizontal, vertical), middle);
    }
    for area in all_areas() {
        for inset in 0..6 {
            let inner = inset_rect(area, inset, inset);
            assert!(inner.x >= area.x && inner.right() <= area.right());
            assert!(inner.y >= area.y && inner.bottom() <= area.bottom());
        }
    }
}
