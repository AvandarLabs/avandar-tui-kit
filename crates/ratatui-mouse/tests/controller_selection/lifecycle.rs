//! Copy and keep flags, and when a selection is cleared or cancelled.

use crate::common::pane::create_text_pane;
use crate::common::{ControllerHarness, TestTarget};
use crate::{finish_cell_drag, selected_text};
use crossterm::event::KeyModifiers;
use crossterm::event::MouseButton::Left;
use crossterm::event::MouseEventKind::{Down, Drag, Up};
use ratatui::layout::Rect;
use ratatui_mouse::{ContentPoint, HighlightRects, MouseOutcome, ScrollPosition, SelectionStage};

#[test]
fn copy_and_keep_flags_apply_independently() {
    for (should_copy, should_keep) in [(false, true), (false, false), (true, false)] {
        let mut scroll = ScrollPosition::default();
        let mut harness =
            ControllerHarness::new(create_text_pane(TestTarget::Left, &["abc"], &mut scroll));
        harness.controller.settings_mut().should_copy_on_release = should_copy;
        harness
            .controller
            .settings_mut()
            .should_keep_selection_after_copy = should_keep;
        let _ = harness.mouse(Down(Left), 10, 5, KeyModifiers::NONE);
        let _ = harness.mouse(Drag(Left), 11, 5, KeyModifiers::NONE);
        let report = harness.mouse(Up(Left), 11, 5, KeyModifiers::NONE);
        assert_eq!(
            matches!(report.outcome, MouseOutcome::Copy { .. }),
            should_copy
        );
        assert_eq!(
            harness.controller.selection().is_some(),
            !should_copy || should_keep
        );
        if !should_copy {
            assert_eq!(selected_text(&mut harness).as_deref(), Some("ab"));
        }
    }
}

#[test]
fn blank_only_finished_selection_is_dropped() {
    let mut scroll = ScrollPosition::default();
    let mut harness =
        ControllerHarness::new(create_text_pane(TestTarget::Left, &["  \t  "], &mut scroll));
    let _ = harness.mouse(Down(Left), 10, 5, KeyModifiers::NONE);
    let _ = harness.mouse(Drag(Left), 11, 5, KeyModifiers::NONE);
    let report = harness.mouse(Up(Left), 11, 5, KeyModifiers::NONE);
    assert!(!matches!(report.outcome, MouseOutcome::Copy { .. }));
    assert!(harness.controller.selection().is_none());
}

#[test]
fn key_press_and_resize_clearing_obey_flags() {
    use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, ModifierKeyCode};
    for should_clear in [true, false] {
        let mut scroll = ScrollPosition::default();
        let mut harness =
            ControllerHarness::new(create_text_pane(TestTarget::Left, &["abc"], &mut scroll));
        harness.controller.settings_mut().should_clear_on_key_press = should_clear;
        harness.controller.settings_mut().should_clear_on_resize = should_clear;
        finish_cell_drag(&mut harness, 10, 11);
        for key in [
            KeyEvent::new_with_kind(
                KeyCode::Char('a'),
                KeyModifiers::NONE,
                KeyEventKind::Release,
            ),
            KeyEvent::new(
                KeyCode::Modifier(ModifierKeyCode::LeftShift),
                KeyModifiers::SHIFT,
            ),
        ] {
            let _ = harness.event(&Event::Key(key));
            assert_eq!(selected_text(&mut harness).as_deref(), Some("ab"));
        }
        let _ = harness.event(&Event::Key(KeyEvent::new(
            KeyCode::Char('a'),
            KeyModifiers::NONE,
        )));
        assert_eq!(harness.controller.selection().is_none(), should_clear);
        harness.now += std::time::Duration::from_secs(1);
        finish_cell_drag(&mut harness, 10, 11);
        let _ = harness.event(&Event::Resize(80, 24));
        assert_eq!(harness.controller.selection().is_none(), should_clear);
    }
}

#[test]
fn selection_cancellation_never_copies() {
    use crossterm::event::{Event, MouseButton::Right};
    for cancellation in 0..7 {
        let mut scroll = ScrollPosition::default();
        let mut harness =
            ControllerHarness::new(create_text_pane(TestTarget::Left, &["abcdef"], &mut scroll));
        let _ = harness.mouse(Down(Left), 10, 5, KeyModifiers::NONE);
        let _ = harness.mouse(Drag(Left), 12, 5, KeyModifiers::NONE);
        let report = match cancellation {
            0 => harness.event(&Event::FocusLost),
            1 => harness.event(&Event::Resize(80, 24)),
            2 => {
                assert!(harness.controller.cancel_gesture());
                harness.event(&Event::FocusGained)
            }
            3 => {
                harness.areas.clear();
                harness.event(&Event::FocusGained)
            }
            4 => harness.mouse(Down(Right), 30, 5, KeyModifiers::NONE),
            5 => {
                harness.surfaces.is_present = false;
                harness.event(&Event::FocusGained)
            }
            _ => {
                assert!(harness.controller.forget_target(&TestTarget::Left));
                harness.event(&Event::FocusGained)
            }
        };
        assert!(!matches!(report.outcome, MouseOutcome::Copy { .. }));
        assert!(
            harness.controller.selection().is_none(),
            "cancellation {cancellation}"
        );
        let orphan = harness.mouse(Up(Left), 12, 5, KeyModifiers::NONE);
        assert!(!matches!(orphan.outcome, MouseOutcome::Copy { .. }));
    }
}

#[test]
fn completed_selection_is_cleared_when_target_or_surface_disappears() {
    use crossterm::event::Event;
    for is_missing_area in [true, false] {
        let mut scroll = ScrollPosition::default();
        let mut harness =
            ControllerHarness::new(create_text_pane(TestTarget::Left, &["abc"], &mut scroll));
        finish_cell_drag(&mut harness, 10, 11);
        if is_missing_area {
            harness.areas.clear();
        } else {
            harness.surfaces.is_present = false;
        }
        let report = harness.event(&Event::FocusGained);
        assert!(!matches!(report.outcome, MouseOutcome::Copy { .. }));
        assert!(harness.controller.selection().is_none());
    }
}

#[test]
fn changed_owner_area_clamps_selection_and_ignores_unowned_events() {
    use crossterm::event::{MouseButton::Right, MouseEventKind::Moved};
    let mut scroll = ScrollPosition::default();
    let mut harness =
        ControllerHarness::new(create_text_pane(TestTarget::Left, &["abcdef"], &mut scroll));
    let _ = harness.mouse(Down(Left), 11, 5, KeyModifiers::NONE);
    for event in [Moved, Drag(Right), Up(Right)] {
        let report = harness.mouse(event, 35, 8, KeyModifiers::NONE);
        assert_eq!(report.outcome, MouseOutcome::Ignored);
        assert_eq!(
            harness.controller.selection().unwrap().stage(),
            SelectionStage::Pressed
        );
    }
    harness.areas.clear();
    harness.areas.push(Rect::new(2, 3, 3, 1), TestTarget::Left);
    harness
        .areas
        .push(Rect::new(30, 5, 10, 4), TestTarget::Right);
    let _ = harness.mouse(Drag(Left), 35, 8, KeyModifiers::NONE);
    assert_eq!(
        harness.controller.selection().unwrap().target(),
        &TestTarget::Left
    );
    assert_eq!(selected_text(&mut harness).as_deref(), Some("bc"));
    let rectangles = HighlightRects::from_range(
        harness.controller.selection().unwrap().range(),
        ContentPoint { line: 0, column: 0 },
        Rect::new(2, 3, 3, 1),
    );
    assert_eq!(rectangles.as_slice(), &[Rect::new(3, 3, 2, 1)]);
    let report = harness.mouse(Up(Left), 35, 8, KeyModifiers::NONE);
    assert!(
        matches!(report.outcome, MouseOutcome::Copy { target: TestTarget::Left, ref text } if text == "bc")
    );
}

#[test]
fn clearing_active_selection_cancels_its_pending_release() {
    let mut scroll = ScrollPosition::default();
    let mut harness =
        ControllerHarness::new(create_text_pane(TestTarget::Left, &["abc"], &mut scroll));
    let _ = harness.mouse(Down(Left), 10, 5, KeyModifiers::NONE);
    let _ = harness.mouse(Drag(Left), 11, 5, KeyModifiers::NONE);
    assert!(harness.controller.clear_selection());
    assert!(harness.controller.gesture_owner().is_none());
    let release = harness.mouse(Up(Left), 11, 5, KeyModifiers::NONE);
    assert_eq!(release.outcome, MouseOutcome::Ignored);
}
