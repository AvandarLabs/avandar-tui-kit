//! Tests for dividing an area, and for the focus.

use super::*;

const AREA: Rect = Rect::new(4, 2, 100, 30);

fn divide(settings: SplitSettings) -> (Rect, Rect) {
    let areas = SplitState::new(settings).areas(AREA);
    (areas.primary, areas.secondary)
}

#[test]
fn panes_are_side_by_side_and_equal_by_default() {
    let (primary, secondary) = divide(SplitSettings::default());
    assert_eq!(primary, Rect::new(4, 2, 50, 30));
    assert_eq!(secondary, Rect::new(54, 2, 50, 30));
}

#[test]
fn every_setting_moves_the_border() {
    let settings = SplitSettings::default()
        .with_primary_percent(30)
        .with_gutter(1)
        .with_primary_side(SplitSide::End);
    let (primary, secondary) = divide(settings.clone());
    assert_eq!(primary, Rect::new(74, 2, 30, 30));
    assert_eq!(secondary, Rect::new(4, 2, 69, 30));

    let (primary, secondary) = divide(settings.with_direction(Direction::Vertical));
    assert_eq!(primary, Rect::new(4, 23, 100, 9));
    assert_eq!(secondary, Rect::new(4, 2, 100, 20));
}

#[test]
fn a_share_is_kept_between_1_and_99() {
    for (percent, kept_percent) in [(0, 1), (1, 1), (99, 99), (100, 99), (u16::MAX, 99)] {
        let settings = SplitSettings::default().with_primary_percent(percent);
        assert_eq!(settings.primary_percent, kept_percent);
    }
    // The field is public, so a value may come in without the method.
    let settings = SplitSettings {
        primary_percent: 0,
        ..SplitSettings::default()
    };
    // At 200 cells, 1 percent is 2 cells, and 0 percent would be 1.
    let areas = SplitState::new(settings).areas(Rect::new(0, 0, 200, 1));
    assert_eq!(areas.primary.width, 2);
}

#[test]
fn both_panes_are_there_for_as_long_as_the_area_has_two_cells() {
    for width in 0..12 {
        for gutter in 0..5 {
            for percent in [1, 50, 99] {
                let settings = SplitSettings::default()
                    .with_primary_percent(percent)
                    .with_gutter(gutter);
                let area = Rect::new(7, 0, width, 3);
                let areas = SplitState::new(settings).areas(area);
                assert_eq!(areas.primary.left(), area.left());
                assert_eq!(areas.secondary.right(), area.right());
                assert!(areas.primary.right() <= areas.secondary.left());
                assert_eq!(areas.primary.width > 0, width > 0);
                assert_eq!(areas.secondary.width > 0, width > 1);
            }
        }
    }
}

#[test]
fn the_focus_says_whether_it_moved() {
    let mut split = SplitState::new(SplitSettings::default());
    assert_eq!(split.focused_pane(), SplitPane::Primary);
    assert!(!split.focus(SplitPane::Primary));
    assert!(split.focus(SplitPane::Secondary));
    assert!(!split.focus_side(SplitSide::End));
    assert!(split.focus_side(SplitSide::Start));
    assert_eq!(split.focused_pane(), SplitPane::Primary);
}

#[test]
fn a_swap_moves_the_panes_and_not_the_focus() {
    let mut split = SplitState::new(SplitSettings::default().with_primary_percent(20));
    split.swap_sides();
    assert_eq!(split.focused_pane(), SplitPane::Primary);
    assert_eq!(split.pane_on(SplitSide::Start), SplitPane::Secondary);
    assert_eq!(split.pane_on(SplitSide::End), SplitPane::Primary);
    assert_eq!(split.areas(AREA).primary, Rect::new(84, 2, 20, 30));
    assert!(!split.focus_side(SplitSide::End));
    assert!(split.focus_side(SplitSide::Start));
    assert_eq!(split.focused_pane(), SplitPane::Secondary);
    split.swap_sides();
    assert_eq!(split.areas(AREA).primary, Rect::new(4, 2, 20, 30));
}

#[test]
fn a_tight_area_keeps_its_gap_with_the_primary_on_either_side() {
    for side in [SplitSide::Start, SplitSide::End] {
        for width in 0..12_u16 {
            for gutter in 0..14 {
                let settings = SplitSettings::default()
                    .with_gutter(gutter)
                    .with_primary_side(side);
                let areas = SplitState::new(settings).areas(Rect::new(7, 0, width, 3));
                let (start, end) = match side {
                    SplitSide::Start => (areas.primary, areas.secondary),
                    SplitSide::End => (areas.secondary, areas.primary),
                };
                assert_eq!(start.left(), 7);
                assert_eq!(end.right(), 7 + width);
                assert_eq!(
                    end.left() - start.right(),
                    gutter.min(width.saturating_sub(2))
                );
            }
        }
    }
}
