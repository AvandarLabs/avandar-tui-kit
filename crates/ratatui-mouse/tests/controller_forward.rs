//! Press-time forwarding route and pane-relative gesture coordinates.

pub mod common;

use common::pane::{TextPane, create_pane_request, create_text_pane};
use common::{ControllerHarness, TestTarget};
use crossterm::event::MouseButton::{Left, Middle, Right};
use crossterm::event::MouseEventKind::{Down, Drag, Up};
use crossterm::event::{Event, KeyModifiers, MouseEventKind};
use ratatui::layout::Rect;
use ratatui_mouse::{MouseEncoding, MouseOutcome, MouseTracking, ScrollPosition};

fn create_pane(scroll: &mut ScrollPosition) -> TextPane<'_> {
    TextPane {
        request: Some(create_pane_request(
            MouseTracking::AnyMotion,
            MouseEncoding::Sgr,
        )),
        ..create_text_pane(
            TestTarget::Left,
            &["alpha", "beta", "gamma", "delta"],
            scroll,
        )
    }
}

fn assert_forward(outcome: &MouseOutcome<TestTarget>, expected: &[u8]) {
    assert_eq!(
        outcome,
        &MouseOutcome::Forward {
            target: TestTarget::Left,
            bytes: expected.to_vec(),
        }
    );
}

#[test]
fn forward_route_is_fixed_at_press() {
    let mut scroll = ScrollPosition::default();
    let mut harness = ControllerHarness::new(create_pane(&mut scroll));
    let press = harness.mouse(Down(Left), 12, 6, KeyModifiers::NONE);
    assert_eq!(press.pressed_target, Some(TestTarget::Left));
    assert_forward(&press.outcome, b"\x1b[<0;3;2M");
    assert_eq!(harness.controller.gesture_owner(), Some(&TestTarget::Left));
    harness.surfaces.request = Some(create_pane_request(
        MouseTracking::Off,
        MouseEncoding::Default,
    ));
    harness.controller.settings_mut().is_passthrough_enabled = false;
    assert!(!harness.controller.settings().is_passthrough_enabled);
    let drag = harness.mouse(Drag(Left), 35, 9, KeyModifiers::ALT);
    assert_forward(&drag.outcome, b"\x1b[<40;10;4M");
    let release = harness.mouse(Up(Left), 35, 9, KeyModifiers::SHIFT);
    assert_forward(&release.outcome, b"\x1b[<4;10;4m");
    assert!(release.pressed_target.is_none());
    assert!(harness.controller.selection().is_none());
    assert_eq!(harness.controller.gesture_owner(), None);
}

#[test]
fn bare_motion_is_ignored_with_and_without_an_active_forward_gesture() {
    let mut scroll = ScrollPosition::default();
    let mut harness = ControllerHarness::new(create_pane(&mut scroll));
    for is_pressed in [false, true] {
        if is_pressed {
            let _ = harness.mouse(Down(Right), 12, 6, KeyModifiers::NONE);
        }
        let report = harness.mouse(MouseEventKind::Moved, 35, 9, KeyModifiers::NONE);
        assert_eq!(report.outcome, MouseOutcome::Ignored);
        assert!(report.pressed_target.is_none());
        assert!(!report.is_redraw_due);
    }
    assert_eq!(harness.controller.gesture_owner(), Some(&TestTarget::Left));
}

#[test]
fn forward_uses_current_owner_area_and_drops_vanished_owners() {
    let mut scroll = ScrollPosition::default();
    let mut harness = ControllerHarness::new(create_pane(&mut scroll));
    let _ = harness.mouse(Down(Right), 12, 6, KeyModifiers::NONE);
    harness.areas.clear();
    harness.areas.push(Rect::new(2, 3, 4, 2), TestTarget::Left);
    let report = harness.mouse(Drag(Right), 35, 9, KeyModifiers::CONTROL);
    assert_forward(&report.outcome, b"\x1b[<50;4;2M");
    harness.areas.clear();
    let report = harness.event(&Event::FocusGained);
    assert!(matches!(
        report.outcome,
        MouseOutcome::Ignored | MouseOutcome::Consumed
    ));
    assert_eq!(harness.controller.gesture_owner(), None);
    let orphan = harness.mouse(Up(Right), 12, 6, KeyModifiers::NONE);
    assert!(matches!(
        orphan.outcome,
        MouseOutcome::Ignored | MouseOutcome::Consumed
    ));
}

#[test]
fn press_only_tracking_drops_release_without_leaving_a_gesture() {
    let mut scroll = ScrollPosition::default();
    let mut harness = ControllerHarness::new(create_pane(&mut scroll));
    harness.surfaces.request = Some(create_pane_request(
        MouseTracking::Press,
        MouseEncoding::Sgr,
    ));
    let _ = harness.mouse(Down(Middle), 12, 6, KeyModifiers::NONE);
    let release = harness.mouse(Up(Middle), 12, 6, KeyModifiers::NONE);
    assert_eq!(release.outcome, MouseOutcome::Consumed);
    assert_eq!(harness.controller.gesture_owner(), None);
}
