//! Redraw deadlines and interval limits under injected time.

use crate::common::pane::create_text_pane;
use crate::common::{ControllerHarness, TestTarget};
use crate::{drag_outside, tick};
use crossterm::event::MouseEventKind::{Down, Drag};
use crossterm::event::{Event, KeyModifiers, MouseButton::Left};
use ratatui::layout::Rect;
use ratatui_mouse::{ScrollPosition, SelectableSurface};
use std::time::Duration;

#[test]
fn redraw_budget_delivers_pending_change_at_deadline() {
    let rows = ["text"; 10];
    let mut scroll = ScrollPosition::default();
    let mut harness =
        ControllerHarness::new(create_text_pane(TestTarget::Right, &rows, &mut scroll));
    let start = harness.now;
    assert!(
        harness
            .mouse(Down(Left), 31, 6, KeyModifiers::NONE)
            .is_redraw_due
    );
    harness.now += Duration::from_millis(1);
    assert!(
        !harness
            .mouse(Drag(Left), 32, 6, KeyModifiers::NONE)
            .is_redraw_due
    );
    assert_eq!(
        harness.controller.next_deadline(),
        Some(start + Duration::from_millis(16))
    );
    assert!(!tick(&mut harness).is_redraw_due);
    harness.now = start + Duration::from_millis(16);
    assert!(tick(&mut harness).is_redraw_due);
    assert_eq!(harness.controller.next_deadline(), None);
    assert!(!tick(&mut harness).is_redraw_due);
    assert!(
        !harness
            .mouse(Drag(Left), 32, 6, KeyModifiers::NONE)
            .is_redraw_due
    );
    assert_eq!(harness.controller.next_deadline(), None);
    harness.now += Duration::from_millis(1);
    assert!(!harness.event(&Event::FocusLost).is_redraw_due);
    assert_eq!(
        harness.controller.next_deadline(),
        Some(start + Duration::from_millis(32))
    );
    harness.now = start + Duration::from_millis(32);
    assert!(tick(&mut harness).is_redraw_due);
}

#[test]
fn direct_selection_clear_is_redrawn_on_next_tick() {
    let rows = ["text"; 10];
    let mut scroll = ScrollPosition::default();
    let mut harness =
        ControllerHarness::new(create_text_pane(TestTarget::Right, &rows, &mut scroll));
    let _ = harness.mouse(Down(Left), 31, 6, KeyModifiers::NONE);
    assert!(harness.controller.clear_selection());
    assert_eq!(
        harness.controller.next_deadline(),
        Some(harness.now + Duration::from_millis(16))
    );
    harness.now += Duration::from_millis(16);
    assert!(tick(&mut harness).is_redraw_due);
}

#[test]
fn zero_intervals_and_maximum_settings_stay_bounded_in_a_one_cell_area() {
    let rows = ["text"; 100];
    let mut scroll = ScrollPosition {
        line: 20,
        column: 0,
    };
    let mut harness =
        ControllerHarness::new(create_text_pane(TestTarget::Right, &rows, &mut scroll));
    harness.areas.clear();
    harness
        .areas
        .push(Rect::new(30, 5, 1, 1), TestTarget::Right);
    let settings = harness.controller.settings_mut();
    settings.redraw_interval = Duration::ZERO;
    settings.auto_scroll_interval = Duration::ZERO;
    settings.auto_scroll_max_rows = 0;
    settings.edge_margin_rows = u16::MAX;
    let _ = harness.mouse(Down(Left), 30, 5, KeyModifiers::NONE);
    let _ = harness.mouse(Drag(Left), 30, 5, KeyModifiers::NONE);
    let _ = tick(&mut harness);
    assert_eq!(harness.surfaces.origin().line, 20);
    assert_eq!(harness.controller.next_deadline(), None);
    harness.controller.settings_mut().auto_scroll_max_rows = u16::MAX;
    let _ = harness.mouse(Drag(Left), 30, 5, KeyModifiers::NONE);
    let _ = tick(&mut harness);
    assert_eq!(harness.surfaces.origin().line, 19);
    assert_eq!(harness.controller.next_deadline(), Some(harness.now));
    let _ = harness.mouse(Drag(Left), u16::MAX, u16::MAX, KeyModifiers::NONE);
    let _ = tick(&mut harness);
    assert_eq!(harness.surfaces.origin().line, 96);
}

#[test]
fn overflowing_intervals_do_not_panic() {
    let rows = ["text"; 100];
    let mut scroll = ScrollPosition::default();
    let mut harness =
        ControllerHarness::new(create_text_pane(TestTarget::Right, &rows, &mut scroll));
    harness.controller.settings_mut().auto_scroll_interval = Duration::MAX;
    harness.controller.settings_mut().redraw_interval = Duration::MAX;
    drag_outside(&mut harness);
    assert_eq!(harness.controller.next_deadline(), Some(harness.now));
    let _ = tick(&mut harness);
    assert_eq!(harness.surfaces.origin().line, 10);
    let _ = tick(&mut harness);
    assert_eq!(harness.surfaces.origin().line, 10);
}
