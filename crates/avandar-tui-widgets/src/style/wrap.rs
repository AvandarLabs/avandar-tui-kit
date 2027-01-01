//! Wrapping a line into rows that remember which text they came from.
//!
//! A drawn row is not the text it shows: whitespace at a break is gone and
//! some clusters are rewritten. [`WrappedRow`] knows the source of every cell,
//! so copying a selection is a slice of the source and never a reading of the
//! screen.
//!
//! ```
//! use avandar_tui_widgets::style::wrap::wrap_line_to_rows;
//! use ratatui::text::Line;
//!
//! let source = "one two  three";
//! let rows = wrap_line_to_rows(&Line::from(source), 7);
//! assert_eq!(rows[0].line().to_string(), "one two");
//! assert_eq!(rows[1].line().to_string(), "three");
//!
//! // From the second word to the first letter of the last one.
//! let start = rows[0].source_at(4).start;
//! let end = rows[1].source_at(0).end;
//! assert_eq!(&source[start..end], "two  t");
//! ```

use std::fmt;
use std::ops::Range;

use ratatui::style::Style;
use ratatui::text::{Line, Span};

use super::portable::{JoinedLine, PortableCluster, create_line_like, push_text};

#[cfg(test)]
mod tests;

/// One drawn row and where its cells come from. Offsets are bytes into the
/// line's spans joined together.
#[derive(Clone, PartialEq, Eq)]
pub struct WrappedRow {
    line: Line<'static>,
    source_range: Range<usize>,
    next_start: usize,
    /// The drawn clusters, from left to right.
    cells: Vec<RowCell>,
    width: u16,
}

/// One drawn cluster: the column it starts in, and its source.
#[derive(Clone, PartialEq, Eq)]
struct RowCell {
    column: u16,
    source: Range<usize>,
}

impl WrappedRow {
    /// The row as it is drawn.
    #[must_use]
    pub const fn line(&self) -> &Line<'static> {
        &self.line
    }

    /// The row as it is drawn, without the way back to its source.
    #[must_use]
    pub fn into_line(self) -> Line<'static> {
        self.line
    }

    /// The source this row draws. Clusters that draw nothing belong to the
    /// cluster before them, or to the first one of the row.
    #[must_use]
    pub fn source_range(&self) -> Range<usize> {
        self.source_range.clone()
    }

    /// Where the next row starts. What lies between is what the wrap dropped:
    /// whitespace, and characters that draw nothing beside it.
    #[must_use]
    pub const fn next_start(&self) -> usize {
        self.next_start
    }

    /// The source of the whole cluster drawn at `column`. Past the last cell:
    /// the empty range at the end of the row's source.
    #[must_use]
    pub fn source_at(&self, column: u16) -> Range<usize> {
        let end = self.source_range.end;
        if column >= self.width {
            return end..end;
        }
        let num_started = self.cells.partition_point(|cell| cell.column <= column);
        self.cells[..num_started]
            .last()
            .map_or(end..end, |cell| cell.source.clone())
    }

    /// The column where the cluster holding `offset` starts. An offset before
    /// the row gives 0, and one after it the column after its last cell.
    #[must_use]
    pub fn column_of(&self, offset: usize) -> u16 {
        let index = self.cells.partition_point(|cell| cell.source.end <= offset);
        self.cells.get(index).map_or(self.width, |cell| cell.column)
    }
}

/// Counts and offsets only: the text may be something a person typed.
impl fmt::Debug for WrappedRow {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("WrappedRow")
            .field("source_range", &self.source_range)
            .field("next_start", &self.next_start)
            .field("width", &self.width)
            .finish_non_exhaustive()
    }
}

/// `line` as rows no wider than `width`, in portable text, each with the way
/// back to the original.
///
/// A row breaks at whitespace, and that whitespace belongs to neither row. A
/// word longer than the width starts on its own row and is split. A width of 0
/// gives no rows, and an empty line is one empty row.
#[must_use]
pub fn wrap_line_to_rows(line: &Line<'_>, width: u16) -> Vec<WrappedRow> {
    let joined = JoinedLine::from_line(line);
    let clusters = joined.clusters(usize::from(width));
    let mut span_index = 0;
    split_into_rows(&clusters, width)
        .into_iter()
        .map(|row| create_row(line, &joined, &clusters, &row, &mut span_index))
        .collect()
}

/// The lines of [`wrap_line_to_rows`], keeping styles and alignment.
#[must_use]
pub fn wrap_line(line: &Line<'_>, width: u16) -> Vec<Line<'static>> {
    wrap_line_to_rows(line, width)
        .into_iter()
        .map(WrappedRow::into_line)
        .collect()
}

/// `line` wrapped with `indent` spaces before every row but the first.
///
/// The rows, indent included, are no wider than `width`. An indent of `width` or
/// more is one less than it. When the indent leaves one cell, characters two
/// cells wide are not drawn after the first row.
#[must_use]
pub fn wrap_line_with_indent(line: &Line<'_>, width: u16, indent: u16) -> Vec<Line<'static>> {
    let mut rows = wrap_line_to_rows(line, width).into_iter();
    let Some(first) = rows.next() else {
        return Vec::new();
    };
    let indent = indent.min(width - 1);
    let rest_start = first.next_start();
    let mut lines = vec![first.into_line()];
    if rows.next().is_some() {
        let rest = skip_source(line, rest_start);
        lines.extend(
            wrap_line(&rest, width - indent)
                .into_iter()
                .map(|row| indent_line(row, indent)),
        );
    }
    lines
}

/// The source ranges of [`wrap_line_to_rows`] for `text` as one span.
#[must_use]
pub fn wrap_ranges(text: &str, width: u16) -> Vec<Range<usize>> {
    let line = Line::from(Span::raw(text));
    wrap_line_to_rows(&line, width)
        .iter()
        .map(WrappedRow::source_range)
        .collect()
}

/// How many rows `lines` take.
#[must_use]
pub fn wrapped_height(lines: &[Line<'_>], width: u16) -> usize {
    lines
        .iter()
        .map(|line| {
            let joined = JoinedLine::from_line(line);
            split_into_rows(&joined.clusters(usize::from(width)), width).len()
        })
        .sum()
}

/// The clusters of one row, and the first one of the next row.
struct RowSplit {
    drawn: Range<usize>,
    next_row_cluster: usize,
}

/// Where the rows of `clusters` begin and end. None at a width of 0, and one
/// empty row when there is nothing to draw.
fn split_into_rows(clusters: &[PortableCluster<'_>], width: u16) -> Vec<RowSplit> {
    let mut rows = Vec::new();
    if width == 0 {
        return rows;
    }
    let mut start = 0;
    loop {
        let row = find_row(clusters, start, usize::from(width));
        start = row.next_row_cluster;
        rows.push(row);
        if start == clusters.len() {
            return rows;
        }
    }
}

/// The row that begins with the cluster at `start`.
fn find_row(clusters: &[PortableCluster<'_>], start: usize, width: usize) -> RowSplit {
    let overflow = find_overflow(clusters, start, width);
    let Some(first_left_out) = clusters.get(overflow) else {
        return RowSplit {
            drawn: start..overflow,
            next_row_cluster: overflow,
        };
    };
    if is_breakable(first_left_out) {
        let next_row_cluster = overflow + count_leading_spaces(&clusters[overflow..]);
        let end = overflow - count_trailing_spaces(&clusters[start..overflow]);
        // Whitespace is dropped at a break between two words, not at either
        // end of the line.
        let has_two_sides = end > start && next_row_cluster < clusters.len();
        return RowSplit {
            drawn: start..if has_two_sides { end } else { overflow },
            next_row_cluster,
        };
    }
    let last_space = clusters[start..overflow].iter().rposition(is_breakable);
    let Some(last_space) = last_space else {
        // One word fills the row, so it is split here.
        return RowSplit {
            drawn: start..overflow,
            next_row_cluster: overflow,
        };
    };
    let next_row_cluster = start + last_space + 1;
    let end = next_row_cluster - count_trailing_spaces(&clusters[start..next_row_cluster]);
    RowSplit {
        drawn: start..if end > start { end } else { next_row_cluster },
        next_row_cluster,
    }
}

/// The first cluster after the one at `start` that does not fit in `width`
/// cells. So a row takes at least one cluster, and wrapping always ends.
fn find_overflow(clusters: &[PortableCluster<'_>], start: usize, width: usize) -> usize {
    let mut num_used_cells = 0;
    clusters[start..]
        .iter()
        .position(|cluster| {
            num_used_cells += cluster.width;
            num_used_cells > width
        })
        .map_or(clusters.len(), |position| start + position.max(1))
}

fn count_leading_spaces(clusters: &[PortableCluster<'_>]) -> usize {
    clusters
        .iter()
        .take_while(|cluster| is_breakable(cluster))
        .count()
}

fn count_trailing_spaces(clusters: &[PortableCluster<'_>]) -> usize {
    clusters
        .iter()
        .rev()
        .take_while(|cluster| is_breakable(cluster))
        .count()
}

/// Whether a row may break here: any whitespace but the kinds that ask not to
/// be broken at.
fn is_breakable(cluster: &PortableCluster<'_>) -> bool {
    cluster.text.chars().all(|character| {
        character.is_whitespace() && !matches!(character, '\u{A0}' | '\u{2007}' | '\u{202F}')
    })
}

fn create_row(
    source: &Line<'_>,
    joined: &JoinedLine<'_>,
    clusters: &[PortableCluster<'_>],
    row: &RowSplit,
    span_index: &mut usize,
) -> WrappedRow {
    let drawn = &clusters[row.drawn.clone()];
    let mut width = 0;
    let mut cells: Vec<RowCell> = drawn
        .iter()
        .map(|cluster| {
            let column = width;
            width += u16::try_from(cluster.width).unwrap_or(u16::MAX);
            RowCell {
                column,
                source: cluster.source.clone(),
            }
        })
        .collect();
    // What is too wide and stands before dropped whitespace is dropped too.
    let is_space_dropped = row.next_row_cluster > row.drawn.end;
    let overwide_start = drawn.last().and_then(|cluster| cluster.overwide_start);
    if let (true, Some(end), Some(cell)) = (is_space_dropped, overwide_start, cells.last_mut()) {
        cell.source.end = end;
    }
    let text_end = joined.text.len();
    WrappedRow {
        line: create_line_like(source, joined.to_spans_from(span_index, drawn)),
        source_range: match cells.as_slice() {
            [first, .., last] => first.source.start..last.source.end,
            [only] => only.source.clone(),
            [] => 0..text_end,
        },
        next_start: clusters
            .get(row.next_row_cluster)
            .map_or(text_end, |next_cluster| next_cluster.source.start),
        cells,
        width,
    }
}

/// `line` without the first `num_bytes` bytes of its text.
fn skip_source<'a>(line: &'a Line<'_>, num_bytes: usize) -> Line<'a> {
    let mut num_left = num_bytes;
    let spans = line
        .spans
        .iter()
        .filter_map(|span| {
            let num_skipped = num_left.min(span.content.len());
            num_left -= num_skipped;
            let rest = &span.content[num_skipped..];
            (!rest.is_empty()).then(|| Span::styled(rest, span.style))
        })
        .collect();
    Line {
        style: line.style,
        alignment: line.alignment,
        spans,
    }
}

fn indent_line(line: Line<'static>, indent: u16) -> Line<'static> {
    let mut spans = Vec::new();
    push_text(&mut spans, &" ".repeat(usize::from(indent)), Style::new());
    let spans = line.spans.into_iter().fold(spans, |mut spans, span| {
        push_text(&mut spans, &span.content, span.style);
        spans
    });
    Line { spans, ..line }
}
