//! Helpers shared by the tests of this crate.
#![allow(dead_code, reason = "each test file uses its own part")]

use avandar_tui_document::DocumentPosition;
use avandar_tui_widgets::style::{Palette, Theme};
use ratatui::text::Line;

/// A man, a woman and a girl joined to one emoji.
pub const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
/// The first person of [`FAMILY`], which is what is drawn for it.
pub const FIRST_PERSON: &str = "\u{1F468}";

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

/// A place in a document.
pub const fn position(line: usize, offset: usize) -> DocumentPosition {
    DocumentPosition { line, offset }
}
