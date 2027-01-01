//! The row of labels above the strips.

use avandar_tui_widgets::style::width::{WidthLimit, cell_width};
use ratatui::{style::Style, text::Span};

use super::{StripeTick, raster::clamp_position};
use crate::{cells::to_whole_cells, row::to_drawn_text};

/// The labels of `ticks` over a strip of `num_cells` cells, each starting at
/// the cell boundary nearest `position`; one that rounds to the end of the
/// strip is not drawn. A later label covers an earlier one, and what passes the
/// end of the strip is dropped.
pub fn build_ruler(ticks: &[StripeTick], num_cells: u16, limit: WidthLimit) -> String {
    let mut ruler = Ruler::new(num_cells);
    for tick in ticks {
        if let Some(position) = clamp_position(tick.position) {
            let start = to_whole_cells((position * f64::from(num_cells)).round(), num_cells);
            ruler.write(usize::from(start), &to_drawn_text(&tick.label, limit));
        }
    }
    ruler.into_text()
}

/// The text of every cell. `None` is the second cell of a wide character.
struct Ruler {
    cells: Vec<Option<String>>,
    /// Text of labels that filled no cell, by start. The one past the last
    /// cell is never printed.
    unplaced: Vec<String>,
}

impl Ruler {
    fn new(num_cells: u16) -> Self {
        Self {
            cells: vec![Some(" ".to_owned()); usize::from(num_cells)],
            unplaced: vec![String::new(); usize::from(num_cells) + 1],
        }
    }

    fn write(&mut self, start: usize, label: &str) {
        let mut column = start;
        let mut held_text = String::new();
        for cluster in split_clusters(label) {
            let width = cell_width(&cluster);
            if column + width > self.cells.len() {
                break;
            }
            if width == 0 {
                let written = self.cells[start..column].iter_mut().rev().flatten().next();
                written.unwrap_or(&mut held_text).push_str(&cluster);
                continue;
            }
            self.clear(column..column + width);
            self.cells[column] = Some(std::mem::take(&mut held_text) + &cluster);
            self.cells[column + 1..column + width].fill(None);
            column += width;
        }
        self.unplaced[start].push_str(&held_text);
    }

    /// Blanks `range`, and the other half of a wide character it cuts.
    fn clear(&mut self, range: std::ops::Range<usize>) {
        let is_covered = |cell: Option<&Option<String>>| matches!(cell, Some(None));
        let mut start = range.start;
        while is_covered(self.cells.get(start)) {
            start -= 1;
        }
        let mut end = range.end;
        while is_covered(self.cells.get(end)) {
            end += 1;
        }
        self.cells[start..end].fill(Some(" ".to_owned()));
    }

    fn into_text(self) -> String {
        let cells = self.cells.into_iter().map(Option::unwrap_or_default);
        let texts = self.unplaced.into_iter().zip(cells);
        texts.map(|(unplaced, cell)| unplaced + &cell).collect()
    }
}

/// The grapheme clusters of `text`. ratatui leaves control characters out of
/// a span's clusters, so each one is split off first.
fn split_clusters(text: &str) -> Vec<String> {
    let mut clusters = Vec::new();
    for piece in text.split_inclusive(char::is_control) {
        let printable = piece.strip_suffix(char::is_control).unwrap_or(piece);
        clusters.extend(
            Span::raw(printable)
                .styled_graphemes(Style::new())
                .map(|grapheme| grapheme.symbol.to_owned()),
        );
        let control = &piece[printable.len()..];
        if !control.is_empty() {
            clusters.push(control.to_owned());
        }
    }
    clusters
}
