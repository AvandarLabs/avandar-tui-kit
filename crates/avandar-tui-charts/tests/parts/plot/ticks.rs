//! The labels under a plot.

use avandar_tui_charts::{ChartFit, LinePlot, PlotPattern};
use ratatui::layout::Size;

use super::{create_hourly_ticks, create_series, create_ticks, draw};

#[test]
fn labels_stagger_and_both_ends_stay_on_the_first_row() {
    let plot = LinePlot::new(
        vec![create_series(
            &[(0.0, 1.0), (12.0, 1.0)],
            PlotPattern::Solid,
        )],
        12.0,
    )
    .with_ticks(create_hourly_ticks());
    assert_eq!(
        draw(&plot, 31, 7)[4..],
        [
            "     +-------------------------",
            "      00 02  04  06  08  10  12",
            "       01  03  05  07  09  11  ",
        ]
    );
    assert_eq!(
        draw(&plot, 20, 9)[4..],
        [
            "     +--------------",
            "      00 04 06 09 12",
            "      01  05 07 10  ",
            "       02     08 11 ",
            "        03          ",
        ]
    );
    // Four rows of labels leave two for the lines, which is too few.
    assert_eq!(plot.fit(Size::new(20, 7)), ChartFit::TooSmall);
    assert_eq!(draw(&plot, 20, 7), [""; 7]);
}

#[test]
fn a_label_wider_than_the_plot_is_left_out() {
    let flat = vec![create_series(
        &[(0.0, 1.0), (10.0, 1.0)],
        PlotPattern::Solid,
    )];
    let labels = [
        (0.0, ""),
        (5.0, "in the afternoon"),
        (f64::NAN, "never"),
        (90.0, "end"),
    ];
    let plot = LinePlot::new(flat, 10.0).with_ticks(create_ticks(&labels));
    assert_eq!(
        draw(&plot, 17, 5)[3..],
        ["     +-----------", "              end"]
    );
}

#[test]
fn a_skipped_tick_never_displaces_the_last_label() {
    let series = create_series(&[(0.0, 1.0)], PlotPattern::Solid);
    let drawn = |labels: &[(f64, &str)]| {
        let plot = LinePlot::new(vec![series.clone()], 10.0).with_ticks(create_ticks(labels));
        draw(&plot, 17, 6)
    };
    let kept = [(0.0, "a"), (8.0, "mid"), (10.0, "end")];
    let skipped = [
        (10.0, ""),
        (10.0, "much too long"),
        (10.0, "\u{200B}"),
        (10.01, ""),
        (f64::NAN, "no"),
    ];
    for tick in skipped {
        let longer = [&kept[..], &[tick]].concat();
        assert_eq!(drawn(&longer), drawn(&kept), "{tick:?}");
        let earlier = [&[tick], &kept[..]].concat();
        assert_eq!(drawn(&earlier), drawn(&kept), "{tick:?} first");
    }
}

#[test]
fn the_last_label_wins_over_the_one_before_it() {
    let series = create_series(&[(0.0, 1.0)], PlotPattern::Solid);
    let labels = create_ticks(&[(0.0, "start"), (9.0, "late"), (10.0, "end")]);
    let plot = LinePlot::new(vec![series], 10.0).with_ticks(labels);
    assert_eq!(
        draw(&plot, 17, 6)[4..],
        ["      start   end", "             late"]
    );
}
