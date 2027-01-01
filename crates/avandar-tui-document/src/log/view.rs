//! Drawing a log.

use avandar_tui_widgets::style::Theme;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

use super::LogState;
use crate::row_window::render_lines;

/// Draws a [`LogState`]. Made by [`LogState::to_widget_mut`]. `Debug` shows
/// what the state's does.
#[derive(Debug)]
pub struct LogView<'a> {
    state: &'a mut LogState,
    theme: &'a Theme,
}

impl LogState {
    /// The view, drawn with `theme`. Drawing keeps the layout it made.
    pub const fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> LogView<'a> {
        LogView { state: self, theme }
    }
}

impl Widget for LogView<'_> {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let area = area.intersection(buffer.area);
        self.state.lay_out(area.as_size(), self.theme);
        let lines = self.state.to_lines(area.as_size(), self.theme);
        render_lines(&lines, area, buffer);
    }
}
