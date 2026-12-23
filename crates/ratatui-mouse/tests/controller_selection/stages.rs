//! Selection stages, multi-click units, and their anchors.

use crate::common::pane::create_text_pane;
use crate::common::{ControllerHarness, TestTarget};
use crate::{press_repeatedly, selected_text};
use crossterm::event::KeyModifiers;
use crossterm::event::MouseButton::Left;
use crossterm::event::MouseEventKind::{Down, Drag, Up};
use ratatui::layout::Rect;
use ratatui_mouse::{
    ContentPoint, ContentRange, HighlightRects, MouseOutcome, ScrollPosition, SelectionStage,
};

#[test]
fn selection_stages_distinguish_click_from_returning_drag() {
    let mut scroll = ScrollPosition::default();
    let mut harness =
        ControllerHarness::new(create_text_pane(TestTarget::Left, &["abc"], &mut scroll));
    let press = harness.mouse(Down(Left), 10, 5, KeyModifiers::NONE);
    assert_eq!(press.pressed_target, Some(TestTarget::Left));
    assert!(matches!(press.outcome, MouseOutcome::Pressed { .. }));
    assert_eq!(
        harness
            .controller
            .selection()
            .map(ratatui_mouse::Selection::stage),
        Some(SelectionStage::Pressed)
    );
    assert_eq!(selected_text(&mut harness), None);
    let release = harness.mouse(Up(Left), 10, 5, KeyModifiers::NONE);
    assert!(matches!(release.outcome, MouseOutcome::Clicked { .. }));
    assert!(harness.controller.selection().is_none());
    harness.now += std::time::Duration::from_secs(1);
    let _ = harness.mouse(Down(Left), 10, 5, KeyModifiers::NONE);
    let _ = harness.mouse(Drag(Left), 12, 5, KeyModifiers::NONE);
    let _ = harness.mouse(Drag(Left), 10, 5, KeyModifiers::NONE);
    assert_eq!(
        harness.controller.selection().unwrap().stage(),
        SelectionStage::Dragging
    );
    let release = harness.mouse(Up(Left), 10, 5, KeyModifiers::NONE);
    assert!(matches!(release.outcome, MouseOutcome::Copy { ref text, .. } if text == "a"));
    assert_eq!(
        harness.controller.selection().unwrap().stage(),
        SelectionStage::Done
    );
}

#[test]
fn wide_endpoints_are_snapped_before_highlight_and_copy() {
    let mut scroll = ScrollPosition::default();
    let mut harness =
        ControllerHarness::new(create_text_pane(TestTarget::Left, &["a界b"], &mut scroll));
    let _ = harness.mouse(Down(Left), 12, 5, KeyModifiers::NONE);
    let _ = harness.mouse(Drag(Left), 11, 5, KeyModifiers::NONE);
    assert!(harness.controller.selection().is_some());
    let selection = harness.controller.selection().unwrap();
    assert_eq!(
        selection.range(),
        ContentRange::new(
            ContentPoint { line: 0, column: 1 },
            ContentPoint { line: 0, column: 2 }
        )
    );
    let rectangles: Vec<_> = HighlightRects::from_range(
        selection.range(),
        ContentPoint { line: 0, column: 0 },
        Rect::new(10, 5, 10, 4),
    )
    .as_slice()
    .to_vec();
    assert_eq!(rectangles, vec![Rect::new(11, 5, 2, 1)]);
    let release = harness.mouse(Up(Left), 12, 5, KeyModifiers::NONE);
    assert!(matches!(release.outcome, MouseOutcome::Copy { ref text, .. } if text == "界"));
}

#[test]
fn multi_click_drag_preserves_anchor_unit() {
    let mut scroll = ScrollPosition::default();
    let mut harness = ControllerHarness::new(create_text_pane(
        TestTarget::Left,
        &["one /a.rs tail"],
        &mut scroll,
    ));
    harness.areas.clear();
    harness
        .areas
        .push(Rect::new(10, 5, 30, 4), TestTarget::Left);
    press_repeatedly(&mut harness, 16, 5, 2);
    assert_eq!(selected_text(&mut harness).as_deref(), Some("/a.rs"));
    assert_eq!(
        harness.controller.selection().unwrap().unit(),
        ratatui_mouse::SelectionUnit::Word
    );
    for (column, expected) in [(11, "one /a.rs"), (22, "/a.rs tail"), (16, "/a.rs")] {
        let _ = harness.mouse(Drag(Left), column, 5, KeyModifiers::NONE);
        assert_eq!(selected_text(&mut harness).as_deref(), Some(expected));
    }
    let report = harness.mouse(Up(Left), 16, 5, KeyModifiers::NONE);
    assert!(matches!(report.outcome, MouseOutcome::Copy { ref text, .. } if text == "/a.rs"));
    let report = harness.mouse(Down(Left), 16, 5, KeyModifiers::NONE);
    assert!(matches!(report.outcome, MouseOutcome::Pressed { press, .. } if press.clicks == 1));
}

#[test]
fn triple_click_drag_preserves_wrapped_logical_anchor() {
    for (anchor_row, endpoint_row, expected) in [
        (6, 8, "start middle\nlast\nend"),
        (7, 5, "start middle\nlast"),
    ] {
        let mut scroll = ScrollPosition::default();
        let mut surfaces = create_text_pane(
            TestTarget::Left,
            &["start ", "middle ", "last", "end"],
            &mut scroll,
        );
        surfaces.surface = surfaces
            .surface
            .with_wrapped_rows(&[true, false, false, false]);
        let mut harness = ControllerHarness::new(surfaces);
        press_repeatedly(&mut harness, 11, anchor_row, 3);
        assert_eq!(
            harness.controller.selection().unwrap().unit(),
            ratatui_mouse::SelectionUnit::Line
        );
        let _ = harness.mouse(Drag(Left), 11, endpoint_row, KeyModifiers::NONE);
        assert_eq!(selected_text(&mut harness).as_deref(), Some(expected));
        let report = harness.mouse(Up(Left), 11, endpoint_row, KeyModifiers::NONE);
        assert!(matches!(report.outcome, MouseOutcome::Copy { ref text, .. } if text == expected));
    }
}

#[test]
fn double_click_one_cell_off_copies_the_single_non_word_character() {
    let mut scroll = ScrollPosition::default();
    let mut harness =
        ControllerHarness::new(create_text_pane(TestTarget::Left, &["ab! cd"], &mut scroll));
    let _ = harness.mouse(Down(Left), 11, 5, KeyModifiers::NONE);
    let _ = harness.mouse(Up(Left), 11, 5, KeyModifiers::NONE);
    let press = harness.mouse(Down(Left), 12, 5, KeyModifiers::NONE);
    assert!(matches!(press.outcome, MouseOutcome::Pressed { press, .. } if press.clicks == 2));
    assert_eq!(selected_text(&mut harness).as_deref(), Some("!"));
    let report = harness.mouse(Up(Left), 12, 5, KeyModifiers::NONE);
    assert!(matches!(report.outcome, MouseOutcome::Copy { ref text, .. } if text == "!"));
}
