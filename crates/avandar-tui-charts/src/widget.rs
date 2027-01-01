//! The one widget every part draws itself with.

use avandar_tui_widgets::style::theme::Theme;
use ratatui::{buffer::Buffer, layout::Rect, text::Line};

#[cfg(test)]
mod tests;

/// A part and a copy of the theme to draw it with. Made by each part's
/// `to_widget`.
#[derive(Debug)]
pub struct ChartWidget<'a, Part> {
    pub(crate) part: &'a Part,
    pub(crate) theme: Theme,
}

impl<'a, Part> ChartWidget<'a, Part> {
    pub(crate) const fn new(part: &'a Part, theme: &Theme) -> Self {
        Self {
            part,
            theme: *theme,
        }
    }
}

/// Draws `lines` from the top left of `area`, one per row. Cells no line
/// reaches keep what they hold.
pub(crate) fn draw_lines(lines: &[Line<'_>], area: Rect, buffer: &mut Buffer) {
    let area = area.intersection(buffer.area);
    for (line, row) in lines.iter().zip(area.rows()) {
        if row.width > 0 && !line.spans.is_empty() {
            buffer.set_style(row, line.style);
            buffer.set_line(row.x, row.y, line, row.width);
        }
    }
}
