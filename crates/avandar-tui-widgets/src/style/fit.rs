//! Cutting text to a number of cells, and sharing a width between columns.
//!
//! Every function returns portable text, worked out over the whole text or
//! line, so it is for text that is drawn.

use std::borrow::Cow;

use ratatui::style::Style;
use ratatui::text::{Line, Span};
use unicode_segmentation::UnicodeSegmentation;

use super::portable::{JoinedLine, PortableCluster, create_line_like, push_text};
use super::width::{cell_width, cluster_width, line_to_portable, text_to_portable};

#[cfg(test)]
mod tests;

/// What stands for text that was cut.
pub(super) const ELLIPSIS: &str = "…";

/// `text` cut to `width` cells, ending in `…` when anything was cut.
///
/// ```
/// use avandar_tui_widgets::style::fit::truncate_to_width;
///
/// assert_eq!(truncate_to_width("quarterly report", 10), "quarterly…");
/// assert_eq!(truncate_to_width("report", 10), "report");
/// ```
#[must_use]
pub fn truncate_to_width(text: &str, width: usize) -> Cow<'_, str> {
    let portable = text_to_portable(text);
    if cell_width(&portable) <= width {
        return portable;
    }
    let Some(room) = width.checked_sub(1) else {
        return Cow::Borrowed("");
    };
    Cow::Owned(format!("{}{ELLIPSIS}", take_cells(&portable, room)))
}

/// `line` cut the same way. Every span keeps its style, and the `…` takes the
/// style of the text it follows. With no text before it, it takes the style of
/// the first cluster that is drawn.
#[must_use]
pub fn truncate_line(line: &Line<'_>, width: usize) -> Line<'static> {
    let joined = JoinedLine::from_line(line);
    let clusters = joined.clusters(usize::MAX);
    if count_cells(&clusters) <= width {
        return create_line_like(line, joined.to_spans(&clusters));
    }
    let Some(room) = width.checked_sub(1) else {
        return create_line_like(line, Vec::new());
    };
    let kept = &clusters[..count_fitting(clusters.iter().map(|cluster| cluster.width), room)];
    let mut spans = joined.to_spans(kept);
    // With nothing kept, the `…` stands for the first cluster that is drawn.
    let style = spans
        .last()
        .cloned()
        .or_else(|| joined.to_spans(&clusters[..1]).pop())
        .map_or_else(Style::new, |span| span.style);
    push_text(&mut spans, ELLIPSIS, style);
    create_line_like(line, spans)
}

/// `left` and `right` on one row, `right` against the edge. `left` is cut
/// first. When there is no room for both and a space, `right` is left out.
#[must_use]
pub fn join_to_width(left: &Line<'_>, right: &Line<'_>, width: u16) -> Line<'static> {
    let width = usize::from(width);
    let right = line_to_portable(right);
    let left_width = line_width(&line_to_portable(left));
    let right_width = line_width(&right);
    // The space between the two, and as much of the left text.
    let space = usize::from(left_width > 0);
    if right_width == 0 || right_width + space + space > width {
        let mut spans = Vec::new();
        push_line(&mut spans, &truncate_line(left, width));
        return Line::from(spans);
    }
    let room = width - right_width;
    let left = truncate_line(left, room - space);
    let gap = " ".repeat(room - line_width(&left));
    let mut spans = Vec::new();
    push_line(&mut spans, &left);
    push_text(&mut spans, &gap, Style::new());
    push_line(&mut spans, &right);
    Line::from(spans)
}

/// Widths for columns whose content needs `natural_widths`.
///
/// The narrowest column is served first. Each gets the smaller of what it
/// needs and an equal share of what is left, and at least 1, so what a narrow
/// column does not use goes to the wider ones. Subtract the gaps between the
/// columns from `available_width` first. With more columns than cells, each
/// column still gets one cell, so the sum passes `available_width`.
///
/// ```
/// use avandar_tui_widgets::style::fit::allocate_column_widths;
///
/// assert_eq!(allocate_column_widths(&[4, 40, 9], 30), [4, 17, 9]);
/// ```
#[must_use]
pub fn allocate_column_widths(natural_widths: &[u16], available_width: u16) -> Vec<u16> {
    let mut narrowest_first: Vec<usize> = (0..natural_widths.len()).collect();
    narrowest_first.sort_by_key(|&column| natural_widths[column]);
    let unserved = (vec![1; natural_widths.len()], usize::from(available_width));
    let (widths, _) = narrowest_first.into_iter().enumerate().fold(
        unserved,
        |(mut widths, cells_left), (num_served, column)| {
            let share = cells_left / (natural_widths.len() - num_served);
            let share = u16::try_from(share).unwrap_or(u16::MAX);
            let width = natural_widths[column].min(share).max(1);
            widths[column] = width;
            (widths, cells_left.saturating_sub(usize::from(width)))
        },
    );
    widths
}

/// The longest start of `text` that takes no more than `width` cells.
pub(super) fn take_cells(text: &str, width: usize) -> &str {
    let clusters = || text.graphemes(true);
    let num_kept = count_fitting(clusters().map(cluster_width), width);
    let num_bytes = clusters().take(num_kept).map(str::len).sum();
    &text[..num_bytes]
}

/// How many of the first `widths` fit in `room` cells together.
fn count_fitting(widths: impl Iterator<Item = usize>, room: usize) -> usize {
    let mut num_used_cells = 0;
    widths
        .take_while(|width| {
            num_used_cells += width;
            num_used_cells <= room
        })
        .count()
}

fn count_cells(clusters: &[PortableCluster<'_>]) -> usize {
    clusters.iter().map(|cluster| cluster.width).sum()
}

fn line_width(line: &Line<'_>) -> usize {
    line.spans
        .iter()
        .map(|span| cell_width(&span.content))
        .sum()
}

/// The spans of `line` at the end of `spans`, with the style of the line in
/// each of them.
fn push_line(spans: &mut Vec<Span<'static>>, line: &Line<'_>) {
    line.spans
        .iter()
        .for_each(|span| push_text(spans, &span.content, line.style.patch(span.style)));
}
