//! What only the inside of the crate can see of a plot.

use avandar_tui_widgets::style::theme::Role;
use ratatui::layout::Size;

use super::{LinePlot, PlotPattern, PlotPoint, PlotSeries, PlotTick, axis::PLACED_LABELS};
use crate::fit::ChartFit;

/// A plot whose ticks all fall in the first column, so each takes a row.
fn create_dense_plot(num_ticks: u32) -> LinePlot {
    let point = PlotPoint { x: 0.0, y: 1.0 };
    let series = PlotSeries::new(vec![point], PlotPattern::Solid, Role::Accent);
    let ticks = (0..num_ticks).map(|x| PlotTick {
        x: f64::from(x),
        label: "one".to_owned(),
    });
    LinePlot::new(vec![series], 1e12).with_ticks(ticks.collect())
}

#[test]
fn ticks_stop_at_the_first_row_too_many() {
    // A height of 10 has room for the axis, 3 rows of grid and 6 of ticks.
    let size = Size::new(80, 10);
    assert_eq!(create_dense_plot(6).fit(size), ChartFit::Fits);
    assert_eq!(create_dense_plot(7).fit(size), ChartFit::TooSmall);
    PLACED_LABELS.set(0);
    assert_eq!(create_dense_plot(4_096).fit(size), ChartFit::TooSmall);
    assert_eq!(PLACED_LABELS.get(), 7);
}
