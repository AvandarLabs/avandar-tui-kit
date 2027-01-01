use avandar_tui_charts::{
    ChartFit, LinePlot, PlotPattern, PlotPoint, PlotSeries, PlotTick, axis_maximum_for,
    quantity_to_text,
};
use avandar_tui_widgets::style::theme::{Palette, Role, Theme};
use ratatui::layout::Size;

use crate::support::to_texts;

#[test]
fn an_axis_ends_at_a_round_number() {
    let maxima = [
        (0.0, 0.1),
        (-3.0, 0.1),
        (0.1, 0.1),
        (0.11, 0.2),
        (1.0, 1.0),
        (1.01, 2.0),
        (2.0, 2.0),
        (2.01, 5.0),
        (5.0, 5.0),
        (5.01, 10.0),
        (10.0, 10.0),
        (10.1, 20.0),
        (4_999.0, 5_000.0),
        (1e300, 1e300),
        (f64::MAX, 1e300),
        (f64::NAN, 0.1),
        (f64::INFINITY, 0.1),
    ];
    for (largest, maximum) in maxima {
        let drawn = axis_maximum_for(largest);
        assert!((drawn / maximum - 1.0).abs() < 1e-9, "{largest}: {drawn}");
    }
}

/// Largest values just under and at every maximum the width rule names.
fn list_largest_values() -> Vec<f64> {
    let maxima = [
        1.0, 2.0, 5.0, 10.0, 200.0, 500.0, 2_000.0, 5_000.0, 10_000.0, 20_000.0, 50_000.0,
    ];
    let near = maxima
        .into_iter()
        .flat_map(|maximum| [maximum * 0.99, maximum]);
    near.chain([0.0, 0.1, 1e300]).collect()
}

fn create_plot(largest: f64, num_ticks: u8) -> LinePlot {
    let ticks = (0..num_ticks).map(|tick| PlotTick {
        x: f64::from(tick),
        label: format!("{tick:02}"),
    });
    let points = vec![
        PlotPoint { x: 0.0, y: 0.0 },
        PlotPoint {
            x: 24.0,
            y: largest,
        },
    ];
    let series = PlotSeries::new(points, PlotPattern::Solid, Role::Accent);
    LinePlot::new(vec![series], 24.0).with_ticks(ticks.collect())
}

/// Sizes up to 120 by 60.
fn list_sizes(width_step: usize, height_step: usize) -> impl Iterator<Item = Size> {
    let widths = (0..=120).step_by(width_step);
    widths.flat_map(move |width| {
        (0..=60)
            .step_by(height_step)
            .map(move |height| Size::new(width, height))
    })
}

#[test]
fn the_plot_is_as_wide_as_it_says() {
    for largest in list_largest_values() {
        for num_ticks in [0, 2, 5, 25] {
            let plot = create_plot(largest, num_ticks);
            let labelled = plot.clone().with_end_label(0, "7.5 h");
            for size in list_sizes(13, 9) {
                check_plot_width(&plot, 0, size);
                check_plot_width(&labelled, 6, size);
            }
        }
    }
    // Every size at 5,000, whose middle numbers are the widest for their
    // column.
    let widest = create_plot(5_000.0, 5).with_end_label(0, "7.5 h");
    for size in list_sizes(1, 1) {
        check_plot_width(&widest, 6, size);
    }
}

fn check_plot_width(plot: &LinePlot, end_column: usize, size: Size) {
    if plot.fit(size) != ChartFit::Fits {
        return;
    }
    let columns = usize::from(plot.plot_width(size.width));
    let lines = to_texts(&plot.to_lines(size, &Theme::from_palette(Palette::Dark)));
    assert_eq!(lines.len(), usize::from(size.height));
    for line in lines.iter().take_while(|line| !line.contains('+')) {
        assert_eq!(line.len(), usize::from(size.width));
        let axis = line.len() - end_column - columns - 1;
        assert_eq!(&line[axis..=axis], "|", "{size:?}: {line:?}");
    }
}

#[test]
fn a_number_in_the_middle_never_widens_its_column() {
    for largest in list_largest_values() {
        let plot = create_plot(largest, 0);
        let value_column = 99 - usize::from(plot.plot_width(100));
        let maximum = axis_maximum_for(largest);
        for num_rows in 3..=20_000_u16 {
            let last = num_rows - 1;
            let middle = maximum * f64::from(last - num_rows / 2) / f64::from(last);
            assert!(
                quantity_to_text(middle).len() <= value_column,
                "{maximum} over {num_rows}"
            );
        }
    }
}
