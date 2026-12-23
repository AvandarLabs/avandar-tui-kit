//! Keyboard selections and what they copy.

use crate::common::pane::create_text_pane;
use crate::common::{ControllerHarness, TestTarget};
use crate::{command, enter, key};
use crossterm::event::KeyCode;
use ratatui_mouse::{
    ContentPoint, MouseOutcome, ScrollPosition, SelectionCommand, SelectionMotion, SelectionUnit,
};

#[test]
fn keyboard_selection_holds_after_v_toggles_and_q_clears_then_exits() {
    let mut scroll = ScrollPosition::default();
    let mut harness = ControllerHarness::new(create_text_pane(
        TestTarget::Left,
        &["one two", "a界", "tail", "last row", "five", "six"],
        &mut scroll,
    ));
    harness.surfaces.surface = harness.surfaces.surface.with_wrapped_rows(&[false, true]);
    assert!(enter(&mut harness, None).is_redraw_due);
    assert_eq!(
        harness.controller.select_mode_cursor(),
        Some(ContentPoint { line: 3, column: 0 })
    );
    let _ = key(&mut harness, KeyCode::Char('v'));
    let _ = key(&mut harness, KeyCode::Char('l'));
    assert_eq!(
        harness
            .controller
            .selected_text(&mut harness.surfaces)
            .as_deref(),
        Some("la")
    );
    let _ = key(&mut harness, KeyCode::Char('v'));
    let _ = key(&mut harness, KeyCode::Char('l'));
    assert_eq!(
        harness
            .controller
            .selected_text(&mut harness.surfaces)
            .as_deref(),
        Some("la")
    );
    let _ = key(&mut harness, KeyCode::Char('q'));
    assert!(harness.controller.selection().is_none());
    assert!(harness.controller.select_mode_target().is_some());
    let _ = key(&mut harness, KeyCode::Char('q'));
    assert!(harness.controller.select_mode_target().is_none());
}

#[test]
fn keyboard_line_and_word_copy_preserve_original_wrapped_text() {
    let mut scroll = ScrollPosition::default();
    let mut harness = ControllerHarness::new(create_text_pane(
        TestTarget::Left,
        &["one two", "a界", "tail"],
        &mut scroll,
    ));
    harness.surfaces.surface = harness.surfaces.surface.with_wrapped_rows(&[false, true]);
    let _ = enter(&mut harness, Some(ContentPoint { line: 1, column: 2 }));
    assert_eq!(
        harness.controller.select_mode_cursor(),
        Some(ContentPoint { line: 1, column: 1 })
    );
    let _ = key(&mut harness, KeyCode::Char('V'));
    assert_eq!(
        harness.controller.selection().unwrap().unit(),
        SelectionUnit::Line
    );
    assert_eq!(
        harness
            .controller
            .selected_text(&mut harness.surfaces)
            .as_deref(),
        Some("a界tail")
    );
    let copy = key(&mut harness, KeyCode::Enter);
    assert!(matches!(copy.outcome, MouseOutcome::Copy { ref text, .. } if text == "a界tail"));
    assert!(harness.controller.select_mode_target().is_none());
    assert!(harness.controller.selection().is_none());
    let _ = enter(&mut harness, Some(ContentPoint { line: 0, column: 4 }));
    let _ = key(&mut harness, KeyCode::Char('W'));
    let copy = key(&mut harness, KeyCode::Char('y'));
    assert!(matches!(copy.outcome, MouseOutcome::Copy { ref text, .. } if text == "two"));
    assert!(harness.controller.select_mode_target().is_none());
}

#[test]
fn cell_selection_copies_wrapped_wide_endpoints_and_keeps_its_anchor() {
    let mut scroll = ScrollPosition::default();
    let mut harness = ControllerHarness::new(create_text_pane(
        TestTarget::Left,
        &["a界", "tail"],
        &mut scroll,
    ));
    harness.surfaces.surface = harness.surfaces.surface.with_wrapped_rows(&[true]);
    harness.areas.clear();
    harness
        .areas
        .push(ratatui::layout::Rect::new(10, 5, 3, 4), TestTarget::Left);
    let _ = enter(&mut harness, Some(ContentPoint { line: 0, column: 1 }));
    let _ = command(&mut harness, SelectionCommand::ToggleCellSelection);
    for (motion, text) in [
        (SelectionMotion::Right, "界t"),
        (SelectionMotion::Left, "界"),
        (SelectionMotion::Left, "a界"),
    ] {
        let _ = command(&mut harness, SelectionCommand::Move(motion));
        assert_eq!(
            harness
                .controller
                .selected_text(&mut harness.surfaces)
                .as_deref(),
            Some(text)
        );
    }
    let copied = command(&mut harness, SelectionCommand::Copy);
    assert!(matches!(copied.outcome, MouseOutcome::Copy { ref text, .. } if text == "a界"));
}

#[test]
fn clearing_selection_allows_a_new_keyboard_anchor() {
    let mut scroll = ScrollPosition::default();
    let mut harness =
        ControllerHarness::new(create_text_pane(TestTarget::Left, &["abc"], &mut scroll));
    let _ = enter(&mut harness, Some(ContentPoint { line: 0, column: 0 }));
    let _ = command(&mut harness, SelectionCommand::ToggleCellSelection);
    assert!(harness.controller.clear_selection());
    let _ = command(&mut harness, SelectionCommand::ToggleCellSelection);
    let _ = command(&mut harness, SelectionCommand::Move(SelectionMotion::Right));
    assert_eq!(
        harness
            .controller
            .selected_text(&mut harness.surfaces)
            .as_deref(),
        Some("ab")
    );
}

#[test]
fn blank_keyboard_copy_leaves_without_emitting_empty_clipboard_text() {
    let mut scroll = ScrollPosition::default();
    let mut harness =
        ControllerHarness::new(create_text_pane(TestTarget::Left, &["   "], &mut scroll));
    let _ = enter(&mut harness, None);
    let _ = command(&mut harness, SelectionCommand::SelectWord);
    assert_eq!(
        command(&mut harness, SelectionCommand::Copy).outcome,
        MouseOutcome::Consumed
    );
    assert!(harness.controller.select_mode_target().is_none());
    assert!(harness.controller.selection().is_none());
}
