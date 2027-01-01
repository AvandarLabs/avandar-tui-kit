//! From a part's lines to a buffer, and the few steps every part shares on the
//! way.

use ratatui::buffer::Buffer;
use ratatui::layout::{Rect, Size};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;

use crate::style::width::{cell_width, line_to_portable};

#[cfg(test)]
mod tests;

/// A widget that makes its lines once it knows its size, and draws those lines
/// and nothing else.
pub struct LinesWidget<F>(pub F);

impl<F> Widget for LinesWidget<F>
where
    F: FnOnce(Size) -> Vec<Line<'static>>,
{
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let area = area.intersection(buffer.area);
        for (row, line) in area.rows().zip((self.0)(area.as_size())) {
            if row.width > 0 && !line.spans.is_empty() {
                buffer.set_style(row, line.style);
                buffer.set_line(row.x, row.y, &line, row.width);
            }
        }
    }
}

/// Adds `text` to the end of `spans`. Neighbors with equal styles are one span.
pub fn push_text(spans: &mut Vec<Span<'static>>, text: &str, style: Style) {
    match spans.last_mut() {
        _ if text.is_empty() => {}
        Some(last) if last.style == style => last.content.to_mut().push_str(text),
        _ => spans.push(Span::styled(text.to_owned(), style)),
    }
}

/// The cells `spans` take together.
pub fn count_cells(spans: &[Span<'_>]) -> usize {
    spans.iter().map(|span| cell_width(&span.content)).sum()
}

/// The cells `spans` take together once they are portable text.
pub fn count_portable_cells(spans: &[Span<'_>]) -> usize {
    count_cells(&line_to_portable(&spans.to_vec().into()).spans)
}
