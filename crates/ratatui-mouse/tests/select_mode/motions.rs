//! Cursor motions across wrapped and wide rows, and their redraws.

use crate::common::pane::{TextPane, create_text_pane};
use crate::common::{ControllerHarness, TestTarget};
use crate::{command, enter, key};
use crossterm::event::KeyCode;
use ratatui_mouse::{
    ContentPoint, ScrollPosition, SelectableSurface, SelectionCommand, SelectionMotion,
};

#[test]
fn motions_cross_wrapped_wide_rows_and_clamp_at_content_limits() {
    use SelectionCommand::Move;
    use SelectionMotion::{
        Down, FirstLine, HalfPageDown, HalfPageUp, LastLine, Left, LineEnd, LineStart, PageDown,
        PageUp, Right, Up, WordBackward, WordForward,
    };
    let mut scroll = ScrollPosition::default();
    let mut harness = ControllerHarness::new(create_text_pane(
        TestTarget::Left,
        &["one two", "a界", "tail", "last row", "five", "six"],
        &mut scroll,
    ));
    harness.surfaces.surface = harness.surfaces.surface.with_wrapped_rows(&[false, true]);
    harness.areas.clear();
    harness
        .areas
        .push(ratatui::layout::Rect::new(10, 5, 3, 4), TestTarget::Left);
    let _ = enter(&mut harness, Some(ContentPoint { line: 1, column: 0 }));
    for (motion, expected) in [
        (Right, (1, 1)),
        (Right, (2, 0)),
        (Left, (1, 1)),
        (LineEnd, (2, 3)),
        (LineStart, (1, 0)),
        (Up, (0, 0)),
        (WordForward, (0, 4)),
        (WordBackward, (0, 0)),
        (HalfPageDown, (2, 0)),
        (PageDown, (5, 0)),
        (Down, (5, 0)),
        (LastLine, (5, 0)),
        (HalfPageUp, (3, 0)),
        (PageUp, (0, 0)),
        (FirstLine, (0, 0)),
        (Up, (0, 0)),
        (Left, (0, 0)),
    ] {
        let _ = command(&mut harness, Move(motion));
        assert_visible_cursor(&harness, expected, motion);
    }
}

fn assert_visible_cursor(
    harness: &ControllerHarness<TextPane<'_>>,
    expected: (i64, u32),
    motion: SelectionMotion,
) {
    assert_eq!(
        harness.controller.select_mode_cursor(),
        Some(ContentPoint {
            line: expected.0,
            column: expected.1
        }),
        "{motion:?}"
    );
    let origin = harness.surfaces.origin();
    assert!((origin.line..origin.line + 4).contains(&expected.0));
    if expected.0 == 5 {
        assert_eq!(origin.line, 2);
    }
    if expected.0 == 0 {
        assert_eq!(origin.line, 0);
    }
}

#[test]
fn key_motions_report_cursor_redraw_once_through_shared_timing() {
    let mut scroll = ScrollPosition::default();
    let mut harness =
        ControllerHarness::new(create_text_pane(TestTarget::Left, &["abc"], &mut scroll));
    harness.controller.settings_mut().redraw_interval = std::time::Duration::from_millis(16);
    let _ = enter(&mut harness, Some(ContentPoint { line: 0, column: 0 }));
    assert!(key(&mut harness, KeyCode::Right).is_redraw_due);
    assert!(!key(&mut harness, KeyCode::Left).is_redraw_due);
    assert_eq!(
        harness.controller.next_deadline(),
        Some(harness.now + std::time::Duration::from_millis(16))
    );
    harness.now += std::time::Duration::from_millis(16);
    let report = harness
        .controller
        .tick(harness.now, &harness.areas, &mut harness.surfaces);
    assert!(report.is_redraw_due);
    assert_eq!(harness.controller.next_deadline(), None);
}

#[test]
fn wrapped_row_motion_visits_trailing_cells_before_the_next_row() {
    let mut scroll = ScrollPosition::default();
    let mut harness = ControllerHarness::new(create_text_pane(
        TestTarget::Left,
        &["a界  ", "tail  "],
        &mut scroll,
    ));
    harness.surfaces.surface = harness.surfaces.surface.with_wrapped_rows(&[true]);
    harness.areas.clear();
    harness
        .areas
        .push(ratatui::layout::Rect::new(10, 5, 5, 4), TestTarget::Left);
    let _ = enter(&mut harness, Some(ContentPoint { line: 0, column: 1 }));
    for expected in [(0, 3), (0, 4), (1, 0)] {
        let _ = command(&mut harness, SelectionCommand::Move(SelectionMotion::Right));
        assert_eq!(
            harness.controller.select_mode_cursor(),
            Some(ContentPoint {
                line: expected.0,
                column: expected.1
            })
        );
    }
    let _ = command(
        &mut harness,
        SelectionCommand::Move(SelectionMotion::LineEnd),
    );
    assert_eq!(
        harness.controller.select_mode_cursor(),
        Some(ContentPoint { line: 1, column: 5 })
    );
}
