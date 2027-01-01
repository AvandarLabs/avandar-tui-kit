//! Tests for the work of styling rows from many spans.

use ratatui::style::Color;

use super::*;
use crate::style::portable::count_span_ends_read::NUM_SPAN_ENDS_READ;

/// The color of the span that holds the byte at `offset`.
fn color_at(offset: usize) -> Color {
    if offset.is_multiple_of(2) {
        Color::Red
    } else {
        Color::Blue
    }
}

/// `text`, which is ASCII, as one span for each byte with an empty one after
/// it.
fn alternating_line(text: &str) -> Line<'_> {
    let spans = (0..text.len()).flat_map(|offset| {
        [
            Span::styled(&text[offset..=offset], color_at(offset)),
            Span::styled("", Color::Green),
        ]
    });
    Line::from(spans.collect::<Vec<_>>())
}

/// Every drawn character has the color of the byte it comes from.
fn check_colors(row: &WrappedRow) {
    let mut column = 0;
    for span in &row.line().spans {
        for _ in span.content.chars() {
            let offset = row.source_at(column).start;
            assert_eq!(span.style.fg, Some(color_at(offset)), "byte {offset}");
            column += 1;
        }
    }
}

#[test]
fn span_ends_are_compared_once_across_all_rows() {
    let text = "ab cd ".repeat(50);
    let line = alternating_line(&text);
    for width in [1, 80] {
        NUM_SPAN_ENDS_READ.set(0);
        let rows = wrap_line_to_rows(&line, width);
        let num_read = NUM_SPAN_ENDS_READ.get();
        let num_drawn: usize = rows.iter().map(|row| row.cells.len()).sum();
        let limit = line.spans.len() + num_drawn;
        assert!(num_read > 0, "{width}: nothing counted");
        assert!(num_read <= limit, "{width}: {num_read} over {limit}");

        let whole = wrap_text(&text, width);
        assert!(rows.len() > 1 && num_drawn < text.len(), "a break drops");
        assert_eq!(rows.len(), whole.len());
        for (row, expected) in rows.iter().zip(&whole) {
            assert_eq!(row.source_range(), expected.source_range());
            assert_eq!(row.next_start(), expected.next_start());
            assert_eq!(row.line().to_string(), expected.line().to_string());
            check_colors(row);
        }
    }
}
