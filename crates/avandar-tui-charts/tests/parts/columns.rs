use avandar_tui_charts::{ChartFit, ColumnChart, ColumnChartSettings, ColumnLabel, Paint};
use avandar_tui_widgets::style::{
    theme::{Palette, Role, Theme},
    width::cell_width,
};
use ratatui::{
    layout::Size,
    style::{Color, Style},
    text::Line,
};

use crate::support::{assert_edge_untouched, TRICKY_TEXTS, check_part, create_themes, to_texts};

const fn theme() -> Theme {
    Theme::from_palette(Palette::Dark)
}

fn draw(chart: &ColumnChart, width: u16, height: u16) -> Vec<String> {
    to_texts(&chart.to_lines(Size::new(width, height), &theme()))
}

fn label(full: &str, short: &str) -> ColumnLabel {
    ColumnLabel {
        full: full.into(),
        short: short.into(),
    }
}

/// Five days of rain, one of them without a reading.
fn rainfall() -> ColumnChart {
    ColumnChart::new([Some(3.0), Some(7.5), None, Some(5.2), Some(0.2)])
}

/// Every cell of a line with its style.
fn to_cells(line: &Line<'_>) -> Vec<(char, Style)> {
    let cells = line.spans.iter();
    cells
        .flat_map(|span| span.content.chars().map(|symbol| (symbol, span.style)))
        .collect()
}

#[test]
fn bars_stand_on_zero_and_never_touch() {
    assert_eq!(
        draw(&rainfall(), 31, 6),
        [
            "    7.5│    ████               ",
            "       │    ████     ▁▁▁▁      ",
            "       │    ████     ████      ",
            "       │▃▃▃ ████     ████      ",
            "       │███ ████     ████      ",
            "      0│███ ████     ████ ▁▁▁▁ ",
        ]
    );
}

#[test]
fn the_average_crosses_every_column_with_its_number_on_the_scale() {
    assert_eq!(
        draw(&rainfall().with_average(Some(5.0)), 33, 5),
        [
            "    7.5│     ████                ",
            "    5.0│·························",
            "       │     ████      ████      ",
            "       │████ ████      ████      ",
            "      0│████ ████      ████ ▁▁▁▁ ",
        ]
    );
}

#[test]
fn an_average_at_the_edge_of_the_scale_keeps_its_number() {
    for (average, row, number) in [
        (0.0, 3, "0.0"),
        (8.0, 0, "8.0"),
        (99.0, 0, "99.0"),
        (-5.0, 3, "-5.0"),
    ] {
        let chart = ColumnChart::new([Some(8.0)]).with_average(Some(average));
        let lines = chart.to_lines(Size::new(18, 4), &theme());
        let info = theme().style(Role::Info);
        assert_eq!(to_texts(&lines)[row], format!("{number:>7}│··········"));
        assert_eq!(lines[row].spans[0].style, info, "{average}");
    }
    let missing = rainfall().with_average(Some(f64::NAN));
    assert_eq!(missing, rainfall());
}

#[test]
fn a_dot_over_a_bar_keeps_the_color_of_the_bar() {
    let (filled, average) = (
        Style::new().fg(Color::Green).bg(Color::Blue),
        Style::new().fg(Color::Red),
    );
    for (bar, expected) in [
        (filled, Color::Blue),
        (Style::new().fg(Color::Green), Color::Green),
    ] {
        let mut settings = ColumnChartSettings::default();
        settings.bar_paint = Paint::Style(bar);
        settings.average_paint = Paint::Style(average);
        // The average falls on the partial cell of the bar of 1.
        let chart = ColumnChart::new([Some(1.0), Some(9.0), None]).with_average(Some(1.0));
        let lines = chart
            .with_settings(settings)
            .to_lines(Size::new(23, 6), &theme());
        let cells = to_cells(&lines[5]);
        assert!(cells[8..].iter().all(|(symbol, _)| *symbol == '·'));
        assert_eq!(
            (cells[8].1, cells[14].1),
            (average.bg(expected), average.bg(expected))
        );
        assert_eq!((cells[12].1, cells[20].1), (average, average));
        assert_eq!(to_cells(&lines[4])[13], ('█', bar));
    }
}

#[test]
fn a_label_takes_the_longest_form_its_slot_has_room_for() {
    let labels = [
        label("Mar 01", "01"),
        label("Mar 02", "02"),
        label("Mar 03", "03"),
    ];
    let chart = ColumnChart::new([Some(1.0); 3]).with_labels(labels);
    assert_eq!(draw(&chart, 29, 3)[2], "        Mar 01 Mar 02 Mar 03 ");
    assert_eq!(draw(&chart, 26, 3)[2], "          01    02    03  ");
    assert_eq!(draw(&chart, 14, 3)[2], "        010203");
    let long = chart.with_labels([label("Monday", "Mon"), label("", "")]);
    assert_eq!(draw(&long, 14, 3)[2], "              ");
}

#[test]
fn a_chart_says_what_keeps_it_from_drawing() {
    let labelled = rainfall().with_labels([label("a", "a")]);
    assert_eq!(rainfall().minimum_size(), Size::new(18, 1));
    assert_eq!(labelled.minimum_size(), Size::new(18, 2));
    assert_eq!(labelled.fit(Size::new(18, 2)), ChartFit::Fits);
    assert_eq!(labelled.fit(Size::new(17, 2)), ChartFit::TooSmall);
    assert_eq!(labelled.fit(Size::new(18, 1)), ChartFit::TooSmall);
    for empty in [
        ColumnChart::new([]),
        ColumnChart::new([None, Some(f64::NAN)]),
    ] {
        assert_eq!(empty.fit(Size::new(80, 24)), ChartFit::NoData);
        assert_eq!(empty.fit(Size::ZERO), ChartFit::NoData);
        assert_eq!(draw(&empty, 80, 3), ["", "", ""]);
    }
}

#[test]
fn one_row_shows_the_maximum_and_zeros_still_have_a_scale() {
    assert_eq!(draw(&rainfall(), 18, 1), ["    7.5│▃ █   ▆   "]);
    assert_eq!(
        draw(&ColumnChart::new([Some(0.0), Some(-4.0)]), 12, 2),
        ["    0.1│    ", "      0│    "]
    );
}

#[test]
fn a_wide_number_widens_the_scale_instead_of_moving_its_line() {
    let chart = ColumnChart::new([Some(1_234_567.0), Some(0.0)]).with_average(Some(2.0));
    assert_eq!(chart.minimum_size(), Size::new(14, 1));
    assert_eq!(
        draw(&chart, 14, 3),
        ["1234567.0│█   ", "         │█   ", "      2.0│····"]
    );
    let mut settings = ColumnChartSettings::default();
    settings.num_scale_decimals = 0;
    settings.minimum_scale_width = 0;
    assert_eq!(
        draw(&chart.with_settings(settings), 12, 2),
        ["1234567│█   ", "      2│····"]
    );
}

#[test]
fn the_settings_start_from_the_documented_values() {
    let settings = ColumnChartSettings::default();
    assert_eq!(
        (settings.num_scale_decimals, settings.minimum_scale_width),
        (1, 7)
    );
    assert_eq!(settings.bar_paint, Role::Accent.into());
    assert_eq!(settings.average_paint, Role::Info.into());
    assert_eq!(settings.scale_paint, Role::Accent.into());
}

#[test]
fn slots_share_the_width_and_keep_their_last_cell_blank() {
    for num_values in 1..=12 {
        for width in (8 + 2 * num_values)..70 {
            let chart = ColumnChart::new(vec![Some(1.0); usize::from(num_values)]);
            let row = &draw(&chart, width, 1)[0];
            let bars: Vec<_> = row.chars().skip(8).collect();
            let num_bars = bars
                .split(|symbol| *symbol == ' ')
                .filter(|bar| !bar.is_empty())
                .count();
            assert_eq!(num_bars, usize::from(num_values), "{row:?}");
            assert_eq!(
                (bars.last(), cell_width(row)),
                (Some(&' '), usize::from(width))
            );
        }
    }
}

#[test]
fn the_widget_draws_the_lines() {
    let unusual = TRICKY_TEXTS.map(|text| label(text, text));
    let charts = [
        rainfall()
            .with_average(Some(5.0))
            .with_labels([label("Monday", "Mo")]),
        // One value per label, so every unusual text is drawn.
        ColumnChart::new(
            [Some(2.0), Some(f64::INFINITY), Some(1.0)]
                .into_iter()
                .chain([Some(1.0); 5]),
        )
        .with_labels(unusual),
        ColumnChart::new([]),
    ];
    for chart in charts {
        check_part(
            |size, theme| {
                let lines = chart.to_lines(size, theme);
                assert_eq!(lines.len(), usize::from(size.height));
                lines
            },
            |theme| chart.to_widget(theme),
        );
    }
}

#[test]
fn a_chart_wider_than_the_widest_size_never_fits() {
    let size = Size::new(u16::MAX, 1);
    let mut wide_scale = ColumnChartSettings::default();
    wide_scale.minimum_scale_width = u16::MAX;
    let mut endless_decimals = ColumnChartSettings::default();
    endless_decimals.num_scale_decimals = usize::MAX;
    let one_value = ColumnChart::new([Some(1.0)]);
    for chart in [
        ColumnChart::new(vec![Some(1.0); 32_764]),
        ColumnChart::new(vec![Some(1.0); 70_000]),
        one_value.clone().with_settings(wide_scale),
        one_value.with_settings(endless_decimals),
    ] {
        assert_eq!(chart.fit(size), ChartFit::TooSmall);
        assert_eq!(draw(&chart, u16::MAX, 1), [""]);
    }
    let widest = ColumnChart::new(vec![Some(1.0); 32_763]);
    assert_eq!(widest.fit(size), ChartFit::Fits);
    assert!(u16::try_from(cell_width(&draw(&widest, u16::MAX, 1)[0])).is_ok());
}

#[test]
fn only_the_text_of_a_label_is_styled() {
    let muted = Style::new().bg(Color::Blue);
    let theme = theme().with_role(Role::Muted, muted);
    let chart = ColumnChart::new([Some(1.0); 2]).with_labels([label("ab", "a"), label("c", "c")]);
    let lines = chart.to_lines(Size::new(16, 2), &theme);
    let spans: Vec<_> = lines[1]
        .spans
        .iter()
        .map(|span| (&*span.content, span.style))
        .collect();
    let blank = Style::new();
    assert_eq!(
        spans,
        [
            ("         ", blank),
            ("ab", muted),
            ("  ", blank),
            ("c", muted),
            ("  ", blank),
        ]
    );
}

#[test]
fn a_dot_over_a_bar_shows_in_every_palette() {
    let chart = ColumnChart::new([Some(9.0)]).with_average(Some(1.0));
    for theme in create_themes() {
        let lines = chart.to_lines(Size::new(18, 4), &theme);
        let dots: Vec<_> = to_cells(&lines[3])
            .into_iter()
            .filter(|(symbol, _)| *symbol == '·')
            .collect();
        assert_ne!(dots.len(), 0, "no dot was drawn");
        for (_, style) in dots {
            assert!(style.fg.is_none() || style.fg != style.bg, "{style:?}");
        }
    }
}

#[test]
fn a_wide_label_cut_at_the_edge_moves_no_space_into_its_place() {
    // The label starts in the last column the buffer keeps.
    let chart = ColumnChart::new([Some(1.0)]).with_labels([label("\u{6F22}", "\u{6F22}")]);
    assert_edge_untouched(chart.to_widget(&theme()), Size::new(12, 2), 10, (9, 1));
}

#[test]
fn each_piece_of_a_column_chart_has_its_own_paint() {
    let bar = Style::new().fg(Color::Green).bg(Color::Green);
    // The bar's color is the dot's text color, so the dot keeps its own
    // background over a bar.
    let average = Style::new().fg(Color::Green).bg(Color::Black);
    let scale = Style::new().fg(Color::Red);
    let mut settings = ColumnChartSettings::default();
    settings.bar_paint = Paint::Style(bar);
    settings.average_paint = Paint::Style(average);
    settings.scale_paint = Paint::Style(scale);
    let chart = ColumnChart::new([Some(8.0), None])
        .with_average(Some(2.0))
        .with_settings(settings);
    let lines = chart.to_lines(Size::new(14, 4), &theme());
    let pieces = |row: usize| -> Vec<(&str, Style)> {
        let spans = lines[row].spans.iter();
        spans.map(|span| (&*span.content, span.style)).collect()
    };
    assert_eq!(
        pieces(0),
        [("    8.0│", scale), ("██", bar), ("    ", Style::new())]
    );
    assert_eq!(
        pieces(3),
        [("    2.0", average), ("│", scale), ("······", average)]
    );
}
