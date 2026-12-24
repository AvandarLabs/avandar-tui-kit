//! Pane routing priorities, protocol bytes, and emulator-request detection.

mod encoding;
mod requests;
mod routing;

#[path = "../common/mod.rs"]
pub mod common;

use crossterm::event::{KeyModifiers, MouseEvent, MouseEventKind};

const fn create_event(kind: MouseEventKind, column: u16, row: u16) -> MouseEvent {
    MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    }
}
