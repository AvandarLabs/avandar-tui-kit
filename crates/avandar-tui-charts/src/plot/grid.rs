//! Drawing lines and markers into the cells of a plot.

use super::{PlotPattern, PlotPoint, PlotSeries, scale::Scale};
use crate::cells::to_whole_cells;

/// What a cell of the plot shows, and which series it belongs to.
#[derive(Debug, Clone, Copy)]
pub struct Stroke {
    pub symbol: char,
    pub series_index: usize,
}

/// The cells of a plot, row by row.
#[derive(Debug)]
pub struct Grid {
    scale: Scale,
    cells: Vec<Option<Stroke>>,
}

impl Grid {
    /// Every line, series by series, and then every marker, so a marker is
    /// never under a line.
    pub fn draw(series: &[PlotSeries], scale: Scale) -> Self {
        let num_cells = usize::from(scale.num_columns) * usize::from(scale.num_rows);
        let mut grid = Self {
            scale,
            cells: vec![None; num_cells],
        };
        for (series_index, plot_series) in series.iter().enumerate() {
            for run in plot_series.find_runs() {
                grid.draw_run(&run, plot_series.pattern, series_index);
            }
        }
        for (series_index, plot_series) in series.iter().enumerate() {
            for marker in plot_series.find_markers() {
                let cell = scale.find_cell(marker.point);
                grid.put(cell, marker.symbol, series_index);
            }
        }
        grid
    }

    /// The cells of one row, from left to right.
    pub fn rows(&self) -> impl Iterator<Item = &[Option<Stroke>]> {
        self.cells
            .chunks(usize::from(self.scale.num_columns).max(1))
    }

    fn draw_run(&mut self, run: &[PlotPoint], pattern: PlotPattern, series_index: usize) {
        if let Some(first) = run.first() {
            // A dash gap over a point that stands alone would hide it whole.
            let first_pattern = match pattern {
                PlotPattern::Dashed if run.len() == 1 => PlotPattern::Solid,
                _ => pattern,
            };
            self.stroke(
                self.scale.find_cell(*first),
                '-',
                first_pattern,
                series_index,
            );
        }
        for pair in run.windows(2) {
            let (start, end) = (self.scale.find_cell(pair[0]), self.scale.find_cell(pair[1]));
            let symbol = choose_stroke(start, end);
            for cell in list_cells(start, end) {
                self.stroke(cell, symbol, pattern, series_index);
            }
        }
    }

    fn stroke(
        &mut self,
        cell: (u16, u16),
        symbol: char,
        pattern: PlotPattern,
        series_index: usize,
    ) {
        let is_left_out = (u32::from(cell.0) + u32::from(cell.1)) % 4 == 3;
        match pattern {
            PlotPattern::Dashed if is_left_out => {}
            PlotPattern::Solid | PlotPattern::Dashed => self.put(cell, symbol, series_index),
            PlotPattern::Dotted => self.put(cell, '.', series_index),
        }
    }

    fn put(&mut self, (column, row): (u16, u16), symbol: char, series_index: usize) {
        let index = usize::from(row) * usize::from(self.scale.num_columns) + usize::from(column);
        if let Some(cell) = self.cells.get_mut(index) {
            *cell = Some(Stroke {
                symbol,
                series_index,
            });
        }
    }
}

/// The stroke that shows the direction from `start` to `end`.
const fn choose_stroke(start: (u16, u16), end: (u16, u16)) -> char {
    if start.1 == end.1 {
        '-'
    } else if start.0 == end.0 {
        '|'
    } else if (start.1 > end.1) == (start.0 < end.0) {
        '/'
    } else {
        '\\'
    }
}

/// The cells from `start` to `end`, both included.
fn list_cells(start: (u16, u16), end: (u16, u16)) -> impl Iterator<Item = (u16, u16)> {
    let num_steps = start.0.abs_diff(end.0).max(start.1.abs_diff(end.1)).max(1);
    (0..=num_steps).map(move |step| {
        let fraction = f64::from(step) / f64::from(num_steps);
        let move_along = |from: u16, to: u16| {
            let moved = (f64::from(to) - f64::from(from)) * fraction;
            to_whole_cells((f64::from(from) + moved).round(), from.max(to))
        };
        (move_along(start.0, end.0), move_along(start.1, end.1))
    })
}
