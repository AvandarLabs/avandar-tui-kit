//! Keyboard-only selection and interception over borrowed real text surfaces.

mod copy;
mod interception;
mod keymap;
mod motions;
mod pointer;

#[path = "../common/mod.rs"]
pub mod common;

use common::pane::TextPane;
use common::{ControllerHarness, TestTarget};
use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use ratatui_mouse::{ContentPoint, MouseReport, SelectionCommand};

fn enter(
    harness: &mut ControllerHarness<TextPane<'_>>,
    start: Option<ContentPoint>,
) -> MouseReport<TestTarget> {
    harness.controller.enter_select_mode(
        TestTarget::Left,
        start,
        &harness.areas,
        &mut harness.surfaces,
    )
}

fn command(
    harness: &mut ControllerHarness<TextPane<'_>>,
    command: SelectionCommand,
) -> MouseReport<TestTarget> {
    harness
        .controller
        .apply_command(command, harness.now, &harness.areas, &mut harness.surfaces)
}

fn key(harness: &mut ControllerHarness<TextPane<'_>>, code: KeyCode) -> MouseReport<TestTarget> {
    harness.event(&Event::Key(KeyEvent::new(code, KeyModifiers::NONE)))
}
