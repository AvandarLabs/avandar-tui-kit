//! Cutting a row to the view, and drawing the rows of one.

use std::ops::Range;

use avandar_tui_widgets::style::cell_width;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use unicode_segmentation::UnicodeSegmentation;

use crate::document::DocumentRow;
use crate::document::row::num_cells_to_columns;

/// The part of a row from `first_column` that fits `width`. A wide character
/// that the edge cuts in half is drawn as a space.
pub fn cut_row(row: &DocumentRow, first_column: u32, width: u16) -> Line<'static> {
    let end_column = first_column.saturating_add(u32::from(width));
    if first_column == 0 && row.num_cells() <= end_column {
        return row.line().clone();
    }
    let mut column = 0;
    let mut spans = Vec::new();
    for span in &row.line().spans {
        let clusters = span.content.graphemes(true);
        let content = cut_span(clusters, &mut column, &(first_column..end_column));
        if !content.is_empty() {
            spans.push(Span::styled(content, span.style));
        }
        if column >= end_column {
            break;
        }
    }
    // `Line::render` paints nothing for a line without cells, so a row that
    // was scrolled past its text keeps a blank to carry its style.
    let style = row.line().style;
    // A row without cells paints nothing at any column, so it gets none.
    if spans.is_empty() && row.num_cells() > 0 && style != Style::default() {
        spans.push(Span::raw(" "));
    }
    Line::from(spans).style(style)
}

/// What the clusters of one span show in the columns of `view`. `column` is
/// where the span starts, and is moved past what was read.
fn cut_span<'a>(
    clusters: impl Iterator<Item = &'a str>,
    column: &mut u32,
    view: &Range<u32>,
) -> String {
    let mut content = String::new();
    for cluster in clusters {
        let start = *column;
        *column += num_cells_to_columns(cell_width(cluster));
        if start >= view.start && *column <= view.end {
            content.push_str(cluster);
        } else {
            let num_visible = (*column)
                .min(view.end)
                .saturating_sub(start.max(view.start));
            content.extend((0..num_visible).map(|_| ' '));
        }
        // A row may be very long: nothing past the edge is worth measuring.
        if *column >= view.end {
            break;
        }
    }
    content
}

/// Draws one line per row from the top of `area`.
pub fn render_lines(lines: &[Line<'static>], area: Rect, buffer: &mut Buffer) {
    let area = area.intersection(buffer.area);
    for (line, row) in lines.iter().zip(area.rows()) {
        if row.width > 0 && !line.spans.is_empty() {
            buffer.set_style(row, line.style);
            buffer.set_line(row.x, row.y, line, row.width);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_past_the_right_edge_is_read() {
        let mut num_read = 0;
        let clusters = ["a", "b", "c", "d", "e", "f"]
            .into_iter()
            .inspect(|_| num_read += 1);
        let mut column = 0;
        assert_eq!(cut_span(clusters, &mut column, &(1..3)), "bc");
        assert_eq!((num_read, column), (3, 3));
    }
}
