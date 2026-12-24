//! How select mode is entered, left, and intercepts keys before panes.

use crate::common::pane::{TextPane, create_text_pane};
use crate::common::{ControllerHarness, TestTarget};
use crate::{command, enter, key};
use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind,
};
use ratatui_mouse::{
    ContentPoint, MouseOutcome, PaneMouseRequest, ScrollPosition, SelectionCommand,
};

#[test]
fn select_mode_intercepts_before_pane_forwarding() {
    use ratatui_mouse::{MouseEncoding, MouseTracking};
    let mut scroll = ScrollPosition::default();
    let mut harness = ControllerHarness::new(create_text_pane(
        TestTarget::Left,
        &["one two"],
        &mut scroll,
    ));
    harness.surfaces.request = Some(PaneMouseRequest {
        tracking: MouseTracking::ButtonMotion,
        encoding: MouseEncoding::Sgr,
        is_alternate_screen: true,
        is_application_cursor: false,
    });
    let _ = enter(&mut harness, None);
    assert_key_interception(&mut harness);
    let _ = command(&mut harness, SelectionCommand::SelectWord);
    assert_eq!(
        harness
            .controller
            .selected_text(&mut harness.surfaces)
            .as_deref(),
        Some("one")
    );
    let wheel = harness.mouse(MouseEventKind::ScrollDown, 10, 5, KeyModifiers::NONE);
    assert!(matches!(wheel.outcome, MouseOutcome::Wheel { .. }));
    let press = harness.mouse(
        MouseEventKind::Down(MouseButton::Left),
        10,
        5,
        KeyModifiers::NONE,
    );
    assert!(matches!(press.outcome, MouseOutcome::Pressed { .. }));
    assert!(harness.controller.selection().is_some());
    let _ = harness.mouse(
        MouseEventKind::Down(MouseButton::Left),
        30,
        5,
        KeyModifiers::NONE,
    );
    assert!(harness.controller.select_mode_target().is_none());
}

fn assert_key_interception(harness: &mut ControllerHarness<TextPane<'_>>) {
    for should_map in [true, false] {
        harness
            .controller
            .settings_mut()
            .should_handle_select_mode_keys = should_map;
        assert_eq!(
            key(harness, KeyCode::Char('z')).outcome,
            MouseOutcome::Consumed
        );
        let previous_cursor = harness.controller.select_mode_cursor();
        assert_eq!(
            key(harness, KeyCode::Char('l')).outcome,
            MouseOutcome::Consumed
        );
        if should_map {
            assert_eq!(
                harness.controller.select_mode_cursor(),
                Some(ContentPoint { line: 0, column: 1 })
            );
        } else {
            assert_eq!(harness.controller.select_mode_cursor(), previous_cursor);
        }
        let release = harness.event(&Event::Key(KeyEvent::new_with_kind(
            KeyCode::Char('q'),
            KeyModifiers::NONE,
            KeyEventKind::Release,
        )));
        assert_eq!(release.outcome, MouseOutcome::Ignored);
        assert!(harness.controller.select_mode_target().is_some());
    }
}

#[test]
fn entry_requires_an_area_surface_and_content() {
    for missing in 0..3 {
        let mut scroll = ScrollPosition::default();
        let rows: &[&'static str] = if missing == 2 { &[] } else { &["abc"] };
        let mut harness =
            ControllerHarness::new(create_text_pane(TestTarget::Left, rows, &mut scroll));
        if missing == 0 {
            harness.areas.clear();
        }
        if missing == 1 {
            harness.surfaces.is_present = false;
        }
        assert_eq!(enter(&mut harness, None).outcome, MouseOutcome::Ignored);
        assert!(harness.controller.select_mode_target().is_none());
    }
}

#[test]
fn target_removal_and_custom_commands_leave_no_pending_mode() {
    for is_missing_area in [false, true] {
        let mut scroll = ScrollPosition::default();
        let mut harness =
            ControllerHarness::new(create_text_pane(TestTarget::Left, &["abc"], &mut scroll));
        let _ = enter(&mut harness, None);
        if is_missing_area {
            harness.areas.clear();
        } else {
            harness.surfaces.is_present = false;
        }
        let _ = command(&mut harness, SelectionCommand::ToggleCellSelection);
        assert!(harness.controller.select_mode_target().is_none());
    }
    let mut scroll = ScrollPosition::default();
    let mut harness =
        ControllerHarness::new(create_text_pane(TestTarget::Left, &["abc"], &mut scroll));
    let _ = enter(&mut harness, None);
    assert!(harness.controller.forget_target(&TestTarget::Left));
    assert!(harness.controller.select_mode_target().is_none());
    assert_eq!(
        command(&mut harness, SelectionCommand::Copy).outcome,
        MouseOutcome::Ignored
    );
}
