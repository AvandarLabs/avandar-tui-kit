//! Placing marks into the cells of a strip.

use std::ops::Range;

use crate::cells::to_whole_cells;

/// Where a mark falls, as fractions of the row's period from 0.0 to 1.0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StripeSpan {
    /// Every cell whose middle is in `from..to`. For backgrounds.
    Band {
        /// Where it starts.
        from: f64,
        /// Where it ends.
        to: f64,
    },
    /// Every cell `from..to` touches. For things that lasted.
    Block {
        /// Where it starts.
        from: f64,
        /// Where it ends.
        to: f64,
    },
    /// The one cell that holds `at`. For things that happened.
    Tick {
        /// Where it falls.
        at: f64,
    },
}

/// A span and what it is. `Kind` is the app's own type.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StripeMark<Kind> {
    /// Where it falls.
    pub span: StripeSpan,
    /// What it is.
    pub kind: Kind,
}

/// What one cell of a strip shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StripeCell<Kind> {
    /// No mark covers it.
    Empty,
    /// The last mark that covers it.
    Marked(Kind),
    /// Past `elapsed`: it has not happened yet.
    Pending,
}

/// Places marks into cells. A later mark covers an earlier one, and
/// everything past `elapsed` is pending.
#[must_use]
pub fn rasterize_stripe<Kind: Copy>(
    marks: &[StripeMark<Kind>],
    elapsed: Option<f64>,
    num_cells: u16,
) -> Vec<StripeCell<Kind>> {
    let mut cells = vec![StripeCell::Empty; usize::from(num_cells)];
    for mark in marks {
        if let Some(range) = find_cells(mark.span, num_cells) {
            cells[range].fill(StripeCell::Marked(mark.kind));
        }
    }
    if let Some(elapsed) = elapsed.filter(|elapsed| elapsed.is_finite()) {
        let num_elapsed = to_whole_cells((elapsed * f64::from(num_cells)).ceil(), num_cells);
        cells[usize::from(num_elapsed)..].fill(StripeCell::Pending);
    }
    cells
}

/// The cells `span` covers, or `None` when it covers none.
fn find_cells(span: StripeSpan, num_cells: u16) -> Option<Range<usize>> {
    let cell_count = f64::from(num_cells);
    let to_cell = |cell: f64| usize::from(to_whole_cells(cell, num_cells));
    let (first_cell, end_cell) = match span {
        StripeSpan::Band { from, to } => {
            let (from, to) = clamp_ends(from, to)?;
            (
                count_middles_before(from, num_cells),
                count_middles_before(to, num_cells),
            )
        }
        StripeSpan::Block { from, to } => {
            let (from, to) = clamp_ends(from, to)?;
            (
                to_cell(from * cell_count),
                to_cell((to * cell_count).ceil()),
            )
        }
        StripeSpan::Tick { at } => {
            let last_cell = usize::from(num_cells).checked_sub(1)?;
            let cell = to_cell(clamp_position(at)? * cell_count).min(last_cell);
            (cell, cell + 1)
        }
    };
    (first_cell < end_cell).then_some(first_cell..end_cell)
}

/// How many cells have their middle before `position`.
fn count_middles_before(position: f64, num_cells: u16) -> usize {
    (0..num_cells)
        .take_while(|cell| (f64::from(*cell) + 0.5) / f64::from(num_cells) < position)
        .count()
}

/// Both ends inside the period, or `None` when one is missing or they are the
/// wrong way around.
fn clamp_ends(from: f64, to: f64) -> Option<(f64, f64)> {
    let ends = (clamp_position(from)?, clamp_position(to)?);
    (from <= to).then_some(ends)
}

/// `position` inside the period, or `None` when it is missing.
pub fn clamp_position(position: f64) -> Option<f64> {
    position.is_finite().then(|| position.clamp(0.0, 1.0))
}
