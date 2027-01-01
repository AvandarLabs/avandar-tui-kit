//! The one widget every part draws itself with.

use avandar_tui_widgets::style::{theme::Theme, width::cell_width};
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
            draw_spans(line, row, buffer);
        }
    }
}

/// `Buffer::set_line`, except that the row ends at the first span that does
/// not fit whole. ratatui would move the spans after a wide character it left
/// out into that character's cells.
fn draw_spans(line: &Line<'_>, row: Rect, buffer: &mut Buffer) {
    let mut column = row.x;
    for span in line {
        let num_free = usize::from(row.right() - column);
        let style = line.style.patch(span.style);
        let (end, _) = buffer.set_stringn(column, row.y, &span.content, num_free, style);
        if usize::from(end - column) < cell_width(&span.content) {
            return;
        }
        column = end;
    }
}
