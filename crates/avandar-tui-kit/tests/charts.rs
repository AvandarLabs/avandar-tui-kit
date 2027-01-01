//! The umbrella charts feature exposes the standalone charts crate.
#![cfg(feature = "charts")]

use avandar_tui_kit::{
    charts::{BarChart, BarRow, build_bar, plot::axis_maximum_for, table::split_table_and_chart},
    widgets::style::{
        theme::{Palette, Theme},
        width::WidthLimit,
    },
};

#[test]
fn umbrella_charts_reexport_is_usable() {
    assert_eq!(build_bar(1.0, 2.0, 4), "\u{2588}\u{2588}");
    assert!((axis_maximum_for(3.0) - 5.0).abs() < 1e-9);
    assert_eq!(split_table_and_chart(24, 4, 3).num_chart_rows, 16);
}

#[test]
fn a_chart_draws_with_the_umbrella_theme() {
    let theme = Theme::from_palette(Palette::NoColor);
    let chart = BarChart::new([BarRow::new("Mon", Some(1.0), "1")]);
    let lines = chart.to_lines(WidthLimit::Natural, &theme);
    assert!(lines[0].to_string().starts_with("Mon"));
}
