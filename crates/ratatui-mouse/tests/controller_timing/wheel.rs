//! Wheel routing to the hovered target, panes, and the alternate screen.

use crate::common::pane::create_pane_request;
use crate::common::pane::create_text_pane;
use crate::common::{ControllerHarness, TestTarget};
use crossterm::event::MouseEventKind::{Down, ScrollDown, ScrollLeft, ScrollRight, ScrollUp, Up};
use crossterm::event::{KeyModifiers, MouseButton::Left};
use ratatui_mouse::{
    ContentPoint, MouseEncoding, MouseOutcome, MouseTracking, NoSurfaces, ScrollPosition,
    SelectableSurface,
};

#[test]
fn wheel_reports_hovered_target_and_preserves_all_directions() {
    let mut harness = ControllerHarness::new(NoSurfaces);
    for (kind, rows, columns) in [
        (ScrollUp, -3, 0),
        (ScrollDown, 3, 0),
        (ScrollLeft, 0, -3),
        (ScrollRight, 0, 3),
    ] {
        let report = harness.mouse(kind, 31, 6, KeyModifiers::CONTROL);
        assert_eq!(
            report.outcome,
            MouseOutcome::Wheel {
                target: TestTarget::Right,
                rows,
                columns,
                modifiers: KeyModifiers::CONTROL
            }
        );
        assert_eq!(report.pressed_target, None);
    }
    assert_eq!(
        harness.mouse(ScrollDown, 0, 0, KeyModifiers::NONE).outcome,
        MouseOutcome::Ignored
    );
    let _ = harness.mouse(Down(Left), 11, 6, KeyModifiers::NONE);
    assert!(matches!(
        harness.mouse(ScrollDown, 31, 6, KeyModifiers::NONE).outcome,
        MouseOutcome::Wheel {
            target: TestTarget::Right,
            rows: 3,
            columns: 0,
            ..
        }
    ));
}

#[test]
fn wheel_during_selection_updates_content_end() {
    let rows = ["text"; 100];
    let mut scroll = ScrollPosition::default();
    let mut harness =
        ControllerHarness::new(create_text_pane(TestTarget::Right, &rows, &mut scroll));
    let _ = harness.mouse(Down(Left), 31, 6, KeyModifiers::NONE);
    let report = harness.mouse(ScrollDown, 11, 7, KeyModifiers::NONE);
    assert_eq!(report.outcome, MouseOutcome::Consumed);
    assert_eq!(harness.surfaces.origin().line, 3);
    assert_eq!(
        harness.controller.selection().unwrap().range().end,
        ContentPoint { line: 5, column: 0 }
    );
    let report = harness.mouse(ScrollRight, 31, 6, KeyModifiers::NONE);
    assert_eq!(report.outcome, MouseOutcome::Consumed);
    assert_eq!(harness.surfaces.origin().line, 3);
    assert_eq!(
        harness.controller.selection().unwrap().range().end,
        ContentPoint { line: 4, column: 1 }
    );
    let _ = harness.mouse(ScrollUp, 31, 6, KeyModifiers::NONE);
    assert_eq!(harness.surfaces.origin().line, 0);
    let _ = harness.mouse(Up(Left), 31, 6, KeyModifiers::NONE);
    let range = harness.controller.selection().unwrap().range();
    assert!(matches!(
        harness.mouse(ScrollDown, 31, 6, KeyModifiers::NONE).outcome,
        MouseOutcome::Wheel { rows: 3, .. }
    ));
    assert_eq!(harness.controller.selection().unwrap().range(), range);
    assert_eq!(harness.surfaces.origin().line, 0);
}

#[test]
fn pane_wheel_forwards_unless_bypassed_and_gesture_keeps_press_time_tracking() {
    let rows = ["text"; 10];
    let mut scroll = ScrollPosition::default();
    let mut harness =
        ControllerHarness::new(create_text_pane(TestTarget::Right, &rows, &mut scroll));
    harness.surfaces.request = Some(create_pane_request(
        MouseTracking::ButtonMotion,
        MouseEncoding::Sgr,
    ));
    for (kind, expected) in [
        (ScrollUp, b"\x1b[<64;2;2M".as_slice()),
        (ScrollDown, b"\x1b[<65;2;2M"),
        (ScrollLeft, b"\x1b[<66;2;2M"),
        (ScrollRight, b"\x1b[<67;2;2M"),
    ] {
        assert_eq!(
            harness.mouse(kind, 31, 6, KeyModifiers::NONE).outcome,
            MouseOutcome::Forward {
                target: TestTarget::Right,
                bytes: expected.to_vec()
            }
        );
    }
    assert!(matches!(
        harness
            .mouse(ScrollDown, 31, 6, KeyModifiers::SHIFT)
            .outcome,
        MouseOutcome::Wheel { rows: 3, .. }
    ));
    harness.controller.settings_mut().is_passthrough_enabled = false;
    assert!(matches!(
        harness.mouse(ScrollDown, 31, 6, KeyModifiers::NONE).outcome,
        MouseOutcome::Wheel { rows: 3, .. }
    ));
    harness.controller.settings_mut().is_passthrough_enabled = true;
    let _ = harness.mouse(Down(Left), 31, 6, KeyModifiers::NONE);
    harness.surfaces.request = Some(create_pane_request(MouseTracking::Off, MouseEncoding::Sgr));
    let report = harness.mouse(ScrollDown, 11, 9, KeyModifiers::NONE);
    assert_eq!(
        report.outcome,
        MouseOutcome::Forward {
            target: TestTarget::Right,
            bytes: b"\x1b[<65;1;4M".to_vec()
        }
    );
}

#[test]
fn alternate_screen_wheel_uses_vertical_arrow_keys_only() {
    let rows = ["text"; 10];
    let mut scroll = ScrollPosition::default();
    let mut harness =
        ControllerHarness::new(create_text_pane(TestTarget::Right, &rows, &mut scroll));
    let mut request = create_pane_request(MouseTracking::Off, MouseEncoding::Sgr);
    request.is_alternate_screen = true;
    harness.surfaces.request = Some(request);
    assert_eq!(
        harness.mouse(ScrollDown, 31, 6, KeyModifiers::NONE).outcome,
        MouseOutcome::Forward {
            target: TestTarget::Right,
            bytes: b"\x1b[B\x1b[B\x1b[B".to_vec()
        }
    );
    request.is_application_cursor = true;
    harness.surfaces.request = Some(request);
    assert_eq!(
        harness.mouse(ScrollUp, 31, 6, KeyModifiers::NONE).outcome,
        MouseOutcome::Forward {
            target: TestTarget::Right,
            bytes: b"\x1bOA\x1bOA\x1bOA".to_vec()
        }
    );
    assert!(matches!(
        harness.mouse(ScrollLeft, 31, 6, KeyModifiers::NONE).outcome,
        MouseOutcome::Wheel {
            rows: 0,
            columns: -3,
            ..
        }
    ));
    harness.controller.settings_mut().is_wheel_to_arrows_enabled = false;
    assert!(matches!(
        harness.mouse(ScrollDown, 31, 6, KeyModifiers::NONE).outcome,
        MouseOutcome::Wheel { rows: 3, .. }
    ));
}
