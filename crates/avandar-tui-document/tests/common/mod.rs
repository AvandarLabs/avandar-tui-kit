//! Helpers shared by the tests of this crate.
#![allow(dead_code, reason = "each test file uses its own part")]

use avandar_tui_document::{
    Document, DocumentCell, DocumentOutcome, DocumentPosition, DocumentSettings, DocumentState,
};
use avandar_tui_widgets::style::{Palette, Theme};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Size;
use ratatui::text::Line;

/// A man, a woman and a girl joined to one emoji.
pub const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
/// The first person of [`FAMILY`], which is what is drawn for it.
pub const FIRST_PERSON: &str = "\u{1F468}";

/// Ten rows, each with its own number.
pub const DIGITS: &str = "0\n1\n2\n3\n4\n5\n6\n7\n8\n9";

/// What `state` does with a key press.
pub fn press(state: &mut DocumentState, code: KeyCode, modifiers: KeyModifiers) -> DocumentOutcome {
    state.handle_key(&KeyEvent::new(code, modifiers))
}

/// The theme of a dark terminal.
pub const fn dark_theme() -> Theme {
    Theme::from_palette(Palette::Dark)
}

/// The text of a drawn line.
pub fn line_to_text(line: &Line<'_>) -> String {
    line.spans
        .iter()
        .map(|span| span.content.as_ref())
        .collect()
}

/// The text of each drawn line.
pub fn lines_to_text(lines: &[Line<'_>]) -> Vec<String> {
    lines.iter().map(line_to_text).collect()
}

/// A view of `document`, laid out for `width` and `height`.
pub fn create_view(document: Document, width: u16, height: u16) -> DocumentState {
    let mut state = DocumentState::new(document, DocumentSettings::default());
    state.lay_out(Size::new(width, height), &dark_theme());
    state
}

/// The same without a cursor.
pub fn create_view_without_cursor(document: Document, width: u16, height: u16) -> DocumentState {
    let mut settings = DocumentSettings::default();
    settings.has_cursor = false;
    let mut state = DocumentState::new(document, settings);
    state.lay_out(Size::new(width, height), &dark_theme());
    state
}

/// What the rows of the last layout show.
pub fn drawn_rows(state: &DocumentState) -> Vec<String> {
    state
        .rows()
        .iter()
        .map(|row| line_to_text(row.line()))
        .collect()
}

/// A place in a document.
pub const fn position(line: usize, offset: usize) -> DocumentPosition {
    DocumentPosition { line, offset }
}

/// A cell of a layout.
pub const fn cell(row: usize, column: u32) -> DocumentCell {
    DocumentCell { row, column }
}
