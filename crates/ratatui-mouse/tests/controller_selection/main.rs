//! Selection stages, expanded anchors, extension, copying, and cancellation.

mod extension;
mod lifecycle;
mod stages;

#[path = "../common/mod.rs"]
pub mod common;

use common::ControllerHarness;
use common::pane::TextPane;
use crossterm::event::KeyModifiers;
use crossterm::event::MouseButton::Left;
use crossterm::event::MouseEventKind::{Down, Drag, Up};

fn selected_text(harness: &mut ControllerHarness<TextPane<'_>>) -> Option<String> {
    harness.controller.selected_text(&mut harness.surfaces)
}

fn press_repeatedly(
    harness: &mut ControllerHarness<TextPane<'_>>,
    column: u16,
    row: u16,
    press_total: u8,
) {
    for _ in 1..press_total {
        let _ = harness.mouse(Down(Left), column, row, KeyModifiers::NONE);
        let _ = harness.mouse(Up(Left), column, row, KeyModifiers::NONE);
        harness.now += std::time::Duration::from_millis(10);
    }
    let _ = harness.mouse(Down(Left), column, row, KeyModifiers::NONE);
}

fn finish_cell_drag(harness: &mut ControllerHarness<TextPane<'_>>, start: u16, end: u16) {
    let _ = harness.mouse(Down(Left), start, 5, KeyModifiers::NONE);
    let _ = harness.mouse(Drag(Left), end, 5, KeyModifiers::NONE);
    let _ = harness.mouse(Up(Left), end, 5, KeyModifiers::NONE);
}
