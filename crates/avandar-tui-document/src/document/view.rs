//! Drawing a document.

use avandar_tui_widgets::style::Theme;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

use super::state::DocumentState;
use crate::row_window::render_lines;

/// Draws a [`DocumentState`]. Made by [`DocumentState::to_widget_mut`].
/// `Debug` shows what the state's does.
#[derive(Debug)]
pub struct DocumentView<'a> {
    state: &'a mut DocumentState,
    theme: &'a Theme,
}

impl DocumentState {
    /// The view, drawn with `theme`. Drawing keeps the layout it made.
    pub const fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> DocumentView<'a> {
        DocumentView { state: self, theme }
    }
}

impl Widget for DocumentView<'_> {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let area = area.intersection(buffer.area);
        self.state.lay_out(area.as_size(), self.theme);
        let lines = self.state.to_lines(area.as_size(), self.theme);
        render_lines(&lines, area, buffer);
    }
}
