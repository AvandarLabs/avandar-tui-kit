//! Edge scrolling during a drag, and every way it stops.

use crate::common::pane::{TextPane, create_text_pane};
use crate::common::{ControllerHarness, TestTarget};
use crate::{drag_outside, tick};
use crossterm::event::MouseEventKind::{Down, Drag, ScrollDown, ScrollRight, Up};
use crossterm::event::{Event, KeyModifiers, MouseButton::Left};
use ratatui_mouse::{MouseOutcome, ScrollPosition, SelectableSurface};
use std::time::Duration;

#[test]
fn edge_ticks_scroll_without_new_events() {
    let rows = ["text"; 100];
    let mut scroll = ScrollPosition::default();
    let mut harness =
        ControllerHarness::new(create_text_pane(TestTarget::Right, &rows, &mut scroll));
    drag_outside(&mut harness);
    assert_eq!(harness.controller.next_deadline(), Some(harness.now));
    assert_eq!(harness.surfaces.origin().line, 0);
    for _ in 0..20 {
        let _ = harness.mouse(Drag(Left), 31, 28, KeyModifiers::NONE);
    }
    assert_eq!(harness.surfaces.origin().line, 0);
    let _ = tick(&mut harness);
    assert_eq!(harness.surfaces.origin().line, 10);
    assert_eq!(harness.controller.selection().unwrap().range().end.line, 13);
    harness.now += Duration::from_millis(16);
    let _ = tick(&mut harness);
    assert_eq!(
        harness.controller.next_deadline(),
        Some(harness.now + Duration::from_millis(44))
    );
    harness.now += Duration::from_millis(10);
    let _ = harness.mouse(Drag(Left), 31, 9, KeyModifiers::NONE);
    let _ = tick(&mut harness);
    assert_eq!(harness.surfaces.origin().line, 10);
    harness.now += Duration::from_millis(34);
    let _ = tick(&mut harness);
    assert_eq!(harness.surfaces.origin().line, 11);
    harness.now += Duration::from_secs(5);
    let _ = tick(&mut harness);
    assert_eq!(harness.surfaces.origin().line, 12);
    assert_eq!(
        harness.controller.next_deadline(),
        Some(harness.now + Duration::from_millis(60))
    );
}

#[test]
fn edges_scroll_up_and_stop_at_content_boundary() {
    let rows = ["text"; 100];
    let mut scroll = ScrollPosition { line: 2, column: 0 };
    let mut harness =
        ControllerHarness::new(create_text_pane(TestTarget::Right, &rows, &mut scroll));
    let _ = harness.mouse(Down(Left), 31, 6, KeyModifiers::NONE);
    let _ = harness.mouse(Drag(Left), 31, 3, KeyModifiers::NONE);
    assert_eq!(harness.controller.next_deadline(), Some(harness.now));
    let _ = tick(&mut harness);
    assert_eq!(harness.surfaces.origin().line, 0);
    harness.now += Duration::from_millis(60);
    let _ = tick(&mut harness);
    assert_eq!(harness.controller.next_deadline(), None);
    let _ = harness.mouse(Drag(Left), 31, 3, KeyModifiers::NONE);
    assert_eq!(harness.controller.next_deadline(), Some(harness.now));
}

#[test]
fn returning_inside_stops_edge_work() {
    let rows = ["text"; 100];
    let mut scroll = ScrollPosition::default();
    let mut harness =
        ControllerHarness::new(create_text_pane(TestTarget::Right, &rows, &mut scroll));
    drag_outside(&mut harness);
    assert_eq!(harness.controller.next_deadline(), Some(harness.now));
    let _ = harness.mouse(Drag(Left), 31, 6, KeyModifiers::NONE);
    harness.now += Duration::from_millis(16);
    let _ = tick(&mut harness);
    assert_eq!(harness.controller.next_deadline(), None);
    assert_eq!(harness.surfaces.origin().line, 0);
}

// Ends an edge-scrolling drag in one of nine ways, numbered 0 to 8.
fn apply_cancellation(harness: &mut ControllerHarness<TextPane<'_>>, cancellation: u8) {
    match cancellation {
        0 => {
            let _ = harness.mouse(Up(Left), 31, 28, KeyModifiers::NONE);
        }
        1 => {
            let _ = harness.event(&Event::Resize(80, 24));
        }
        2 => {
            let _ = harness.event(&Event::FocusLost);
        }
        3 => assert!(harness.controller.cancel_gesture()),
        4 => assert!(harness.controller.clear_selection()),
        5 => assert!(harness.controller.forget_target(&TestTarget::Right)),
        6 => harness.areas.clear(),
        7 => harness.surfaces.is_present = false,
        _ => {
            let _ = harness.mouse(Down(Left), 11, 6, KeyModifiers::NONE);
        }
    }
}

#[test]
fn cancellation_clears_edge_work_on_events_and_ticks() {
    let rows = ["text"; 100];
    for cancellation in 0..9 {
        let mut scroll = ScrollPosition::default();
        let mut harness =
            ControllerHarness::new(create_text_pane(TestTarget::Right, &rows, &mut scroll));
        drag_outside(&mut harness);
        assert_eq!(harness.controller.next_deadline(), Some(harness.now));
        apply_cancellation(&mut harness, cancellation);
        harness.now += Duration::from_millis(16);
        let _ = tick(&mut harness);
        assert_eq!(
            harness.controller.next_deadline(),
            None,
            "case {cancellation}"
        );
        assert_eq!(harness.surfaces.origin().line, 0, "case {cancellation}");
    }
}

#[test]
fn partial_boundary_scroll_clears_future_edge_work() {
    let rows = ["text"; 100];
    let mut scroll = ScrollPosition { line: 2, column: 0 };
    let mut harness =
        ControllerHarness::new(create_text_pane(TestTarget::Right, &rows, &mut scroll));
    let _ = harness.mouse(Down(Left), 31, 6, KeyModifiers::NONE);
    let _ = harness.mouse(Drag(Left), 31, 0, KeyModifiers::NONE);
    let _ = tick(&mut harness);
    assert_eq!(harness.surfaces.origin().line, 0);
    harness.now += Duration::from_millis(16);
    let _ = tick(&mut harness);
    assert_eq!(harness.controller.next_deadline(), None);
}

#[test]
fn wheel_inside_owner_clears_stale_edge_work() {
    let rows = ["text"; 100];
    for (kind, expected_origin) in [(ScrollDown, 3), (ScrollRight, 0)] {
        let mut scroll = ScrollPosition::default();
        let mut harness =
            ControllerHarness::new(create_text_pane(TestTarget::Right, &rows, &mut scroll));
        drag_outside(&mut harness);
        assert_eq!(harness.controller.next_deadline(), Some(harness.now));
        let report = harness.mouse(kind, 31, 6, KeyModifiers::NONE);
        assert_eq!(report.outcome, MouseOutcome::Consumed);
        assert_eq!(harness.surfaces.origin().line, expected_origin);
        let _ = tick(&mut harness);
        assert_eq!(harness.surfaces.origin().line, expected_origin);
        harness.now += Duration::from_millis(16);
        let _ = tick(&mut harness);
        assert_eq!(harness.controller.next_deadline(), None);
        harness.now += Duration::from_millis(60);
        let _ = tick(&mut harness);
        assert_eq!(harness.surfaces.origin().line, expected_origin);
    }
}

#[test]
fn wheel_outside_refreshes_overshoot_and_preserves_edge_deadline() {
    let rows = ["text"; 100];
    let mut scroll = ScrollPosition::default();
    let mut harness =
        ControllerHarness::new(create_text_pane(TestTarget::Right, &rows, &mut scroll));
    drag_outside(&mut harness);
    let _ = tick(&mut harness);
    assert_eq!(harness.surfaces.origin().line, 10);
    let start = harness.now;
    harness.now += Duration::from_millis(10);
    let report = harness.mouse(ScrollDown, 31, 9, KeyModifiers::NONE);
    assert_eq!(report.outcome, MouseOutcome::Consumed);
    assert_eq!(harness.surfaces.origin().line, 13);
    let _ = tick(&mut harness);
    assert_eq!(harness.surfaces.origin().line, 13);
    harness.now = start + Duration::from_millis(16);
    let _ = tick(&mut harness);
    assert_eq!(
        harness.controller.next_deadline(),
        Some(start + Duration::from_millis(60))
    );
    harness.now = start + Duration::from_millis(60);
    let _ = tick(&mut harness);
    assert_eq!(harness.surfaces.origin().line, 14);
    assert_eq!(harness.controller.selection().unwrap().range().end.line, 17);
}
