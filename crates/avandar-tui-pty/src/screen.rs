//! What a child has drawn.

mod app_text;
pub mod clusters;
pub mod emulator;
mod scanner;
mod view;

use std::fmt;

use ratatui::{
    layout::{Position, Size},
    style::Style,
};

/// What the child asked its terminal for.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PaneModes {
    /// Arrow keys, Home and End are sent as `SS3` (`DECCKM`).
    pub is_application_cursor: bool,
    /// Pastes are marked (mode 2004).
    pub is_bracketed_paste: bool,
}

/// What a child has drawn, as the user sees it now.
///
/// Rows and columns count from the top left of the view, which may be
/// scrolled back. Implement it to test code that reads a screen.
pub trait PaneScreen {
    /// The size, in cells.
    fn size(&self) -> Size;
    /// One cell. `None` outside the screen. After the screen was widened, a row
    /// of the history may give `None` inside it. After it was narrowed, a cell
    /// may report 2 columns in the last column.
    fn cell(&self, column: u16, row: u16) -> Option<PaneCell<'_>>;
    /// Where the cursor is. `None` when the child hid it, or when it is
    /// scrolled out of view.
    fn cursor(&self) -> Option<Position>;
    /// The visible rows as text, without trailing blank space.
    fn text(&self) -> String;
    /// Whether `row` continues on the next one.
    fn is_row_wrapped(&self, row: u16) -> bool;
    /// Whether the child is on the alternate screen, which has no history.
    fn is_alternate(&self) -> bool;
    /// How many rows the view is above the live screen.
    fn rows_above_end(&self) -> usize;
    /// What the child asked for.
    fn modes(&self) -> PaneModes;
}

/// One cell of a screen. `Debug` shows its style and its columns, never its
/// text.
#[non_exhaustive]
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct PaneCell<'a> {
    /// Its text. Empty for a blank cell.
    pub text: &'a str,
    /// Its colors and attributes.
    pub style: Style,
    /// The cells it covers: 1, or 2 for a wide character, or 0 for the second
    /// half of one.
    pub columns: u16,
}

impl fmt::Debug for PaneCell<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PaneCell")
            .field("style", &self.style)
            .field("columns", &self.columns)
            .finish_non_exhaustive()
    }
}

impl<'a> PaneCell<'a> {
    /// A cell with `text` in `style` over `columns` cells.
    #[must_use]
    pub const fn new(text: &'a str, style: Style, columns: u16) -> Self {
        Self {
            text,
            style,
            columns,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_shows_a_cell_without_its_text() {
        let cell = PaneCell::new("zebra-marker", Style::new().bold(), 1);

        let shown = format!("{cell:?} {cell:#?}");

        assert!(!shown.contains("zebra-marker"), "{shown}");
        assert!(shown.contains("columns: 1"), "{shown}");
    }
}
