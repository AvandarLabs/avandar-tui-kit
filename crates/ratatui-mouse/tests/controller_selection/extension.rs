//! Extending a finished selection with a modified press.

use crate::common::pane::create_text_pane;
use crate::common::{ControllerHarness, TestTarget};
use crate::{finish_cell_drag, press_repeatedly, selected_text};
use crossterm::event::KeyModifiers;
use crossterm::event::MouseButton::Left;
use crossterm::event::MouseEventKind::{Down, Drag, Up};
use ratatui_mouse::{MouseOutcome, ScrollPosition, SelectionStage};

#[test]
fn shift_or_alt_press_extends_selection_and_press_on_other_pane_clears_it() {
    for modifier in [KeyModifiers::SHIFT, KeyModifiers::ALT] {
        let mut scroll = ScrollPosition::default();
        let mut harness = ControllerHarness::new(create_text_pane(
            TestTarget::Left,
            &["abcdefghij"],
            &mut scroll,
        ));
        finish_cell_drag(&mut harness, 15, 12);
        let report = harness.mouse(Down(Left), 17, 5, modifier);
        assert_eq!(report.pressed_target, Some(TestTarget::Left));
        assert_eq!(
            harness.controller.selection().unwrap().stage(),
            SelectionStage::Pressed
        );
        assert_eq!(selected_text(&mut harness).as_deref(), Some("fgh"));
        let release = harness.mouse(Up(Left), 17, 5, modifier);
        assert!(matches!(release.outcome, MouseOutcome::Copy { ref text, .. } if text == "fgh"));
        let _ = harness.mouse(Down(Left), 11, 5, modifier);
        assert_eq!(selected_text(&mut harness).as_deref(), Some("bcdef"));
        let _ = harness.mouse(Up(Left), 11, 5, modifier);
        let _ = harness.mouse(Down(Left), 30, 5, modifier);
        assert!(harness.controller.selection().is_none());
    }
}

#[test]
fn modifier_extension_keeps_word_unit_and_original_anchor() {
    let mut scroll = ScrollPosition::default();
    let mut harness = ControllerHarness::new(create_text_pane(
        TestTarget::Left,
        &["one two"],
        &mut scroll,
    ));
    press_repeatedly(&mut harness, 15, 5, 2);
    let _ = harness.mouse(Up(Left), 15, 5, KeyModifiers::NONE);
    let _ = harness.mouse(Down(Left), 11, 5, KeyModifiers::ALT);
    assert_eq!(selected_text(&mut harness).as_deref(), Some("one two"));
    assert_eq!(
        harness.controller.selection().unwrap().unit(),
        ratatui_mouse::SelectionUnit::Word
    );
    let _ = harness.mouse(Drag(Left), 16, 5, KeyModifiers::NONE);
    assert_eq!(selected_text(&mut harness).as_deref(), Some("two"));
}
