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
    let mut ruler = Ruler::new(num_cells, limit == WidthLimit::Natural);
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
    /// Characters that take no cell and have no cell before them. They wait
    /// for the first cell.
    leading: String,
    /// Printed text keeps `leading`; a screen leaves it out.
    keeps_leading: bool,
}

impl Ruler {
    fn new(num_cells: u16, keeps_leading: bool) -> Self {
        Self {
            cells: vec![Some(" ".to_owned()); usize::from(num_cells)],
            leading: String::new(),
            keeps_leading,
        }
    }

    fn write(&mut self, start: usize, label: &str) {
        let mut column = start;
        for cluster in split_clusters(label) {
            let width = cell_width(&cluster);
            if column + width > self.cells.len() {
                return;
            }
            if width == 0 {
                self.attach(column, &cluster);
                continue;
            }
            self.clear(column..column + width);
            let mut text = cluster;
            if column == 0 {
                text.insert_str(0, &std::mem::take(&mut self.leading));
            }
            self.cells[column] = Some(text);
            self.cells[column + 1..column + width].fill(None);
            column += width;
        }
    }

    /// Puts a cluster that takes no cell after the one before `column`.
    fn attach(&mut self, column: usize, cluster: &str) {
        let before = self.cells[..column].iter_mut().rev().flatten().next();
        if let Some(text) = before {
            text.push_str(cluster);
        } else if self.keeps_leading {
            self.leading.push_str(cluster);
        }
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
        self.leading + &self.cells.into_iter().flatten().collect::<String>()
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
