//! Characters that cover several cells.
//!
//! The emulator gives every code point its own cells, so one character of the
//! reader, a family for example, can lie in several of them and even on two
//! rows. Drawing and copying ask here which cells belong together.

use unicode_segmentation::UnicodeSegmentation as _;

use super::PaneCell;

const JOINER: char = '\u{200d}';

/// One row of cells, and whether it goes on in the next one.
pub struct CellRow<'a> {
    pub cells: Vec<PaneCell<'a>>,
    pub is_wrapped: bool,
}

/// A character over more than one cell of text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cluster {
    /// The whole character.
    pub text: String,
    /// Its cells with text, in order. Never fewer than two.
    pub places: Vec<CellPlace>,
}

/// Where one cell with text is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellPlace {
    /// Counted from the first row given.
    pub row: usize,
    pub column: u16,
    /// 1 or 2.
    pub columns: u16,
}

/// The characters in `rows` that cover several cells, in reading order.
pub fn find_clusters(rows: &[CellRow<'_>]) -> Vec<Cluster> {
    let mut clusters = Vec::new();
    let mut first_row = 0;
    for (index, row) in rows.iter().enumerate() {
        let is_continued = rows
            .get(index + 1)
            .is_some_and(|next_row| does_row_continue(row, next_row));
        if !is_continued {
            let lines = rows.get(first_row..=index).unwrap_or_default();
            find_in_line(lines, first_row, &mut clusters);
            first_row = index + 1;
        }
    }
    clusters
}

/// Whether the text of `row` goes on in `next_row`. A console may break a row
/// inside a character without saying so, and then a joiner stands at the end.
pub fn does_row_continue(row: &CellRow<'_>, next_row: &CellRow<'_>) -> bool {
    if row.is_wrapped {
        return true;
    }
    let mut from_the_end = row.cells.iter().rev().filter(|cell| cell.columns > 0);
    let is_joined = from_the_end
        .by_ref()
        .take(2)
        .find(|cell| !cell.text.is_empty())
        .is_some_and(|cell| cell.text.ends_with(JOINER));
    is_joined
        && next_row
            .cells
            .first()
            .and_then(|cell| cell.text.chars().next())
            .is_some_and(is_emoji)
}

fn find_in_line(rows: &[CellRow<'_>], first_row: usize, clusters: &mut Vec<Cluster>) {
    let is_simple = rows
        .iter()
        .all(|row| row.cells.iter().all(|cell| cell.text.is_ascii()));
    if is_simple {
        return;
    }
    let (text, starts) = join_cells(rows, first_row);
    let mut remaining_starts = starts.as_slice();
    for (offset, cluster) in text.grapheme_indices(true) {
        let end = offset + cluster.len();
        let num_cells = remaining_starts.partition_point(|(start, _)| *start < end);
        let (cells, later_starts) = remaining_starts.split_at(num_cells);
        remaining_starts = later_starts;
        if cells.len() > 1 {
            clusters.push(Cluster {
                text: cluster.to_owned(),
                places: cells.iter().map(|(_, place)| *place).collect(),
            });
        }
    }
}

/// The text of `rows` as one line, and where in it each cell starts.
fn join_cells(rows: &[CellRow<'_>], first_row: usize) -> (String, Vec<(usize, CellPlace)>) {
    let mut text = String::new();
    let mut starts = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let has_next_row = index + 1 < rows.len();
        for (column, cell) in (0..).zip(&row.cells) {
            let is_last_column = usize::from(column) + 1 == row.cells.len();
            // The column a wide character did not fit into is not text.
            let is_gap = has_next_row && is_last_column && cell.text.is_empty();
            if cell.columns == 0 || is_gap {
                continue;
            }
            let place = CellPlace {
                row: first_row + index,
                column,
                columns: cell.columns,
            };
            starts.push((text.len(), place));
            text.push_str(if cell.text.is_empty() { " " } else { cell.text });
        }
    }
    (text, starts)
}

/// Only an emoji is a picture that can be drawn without what is joined to it.
/// Other scripts use the same joiner to shape letters.
const fn is_emoji(character: char) -> bool {
    matches!(
        character,
        '\u{a9}' | '\u{ae}' | '\u{2190}'..='\u{2bff}' | '\u{3030}' | '\u{303d}' | '\u{3297}'
            | '\u{3299}' | '\u{1f000}'..='\u{1faff}'
    )
}

#[cfg(test)]
mod tests;
