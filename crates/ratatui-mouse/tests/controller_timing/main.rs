//! Wheel routing, injected-time scrolling, and redraw deadlines.

mod edge_scroll;
mod redraw;
mod wheel;

#[path = "../common/mod.rs"]
pub mod common;

use common::pane::TextPane;
use common::{ControllerHarness, TestTarget};
use crossterm::event::MouseEventKind::{Down, Drag};
use crossterm::event::{KeyModifiers, MouseButton::Left};
use ratatui_mouse::{MouseReport, SurfaceSet};

fn tick<S: SurfaceSet<TestTarget>>(harness: &mut ControllerHarness<S>) -> MouseReport<TestTarget> {
    harness
        .controller
        .tick(harness.now, &harness.areas, &mut harness.surfaces)
}

fn drag_outside(harness: &mut ControllerHarness<TextPane<'_>>) {
    let _ = harness.mouse(Down(Left), 31, 6, KeyModifiers::NONE);
    let _ = harness.mouse(Drag(Left), 31, 28, KeyModifiers::NONE);
}
