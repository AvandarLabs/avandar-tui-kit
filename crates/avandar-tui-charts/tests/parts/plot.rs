use avandar_tui_charts::{
    ChartFit, LinePlot, PlotMarker, PlotPattern, PlotPoint, PlotSeries, PlotTick,
};
use avandar_tui_widgets::style::{
    theme::{Palette, Role, Theme},
    width::text_to_portable,
};
use ratatui::{
    layout::Size,
    style::{Color, Style},
};

use crate::support::{TRICKY_TEXTS, check_part, to_texts};

const fn theme() -> Theme {
    Theme::from_palette(Palette::Dark)
}

fn points(points: &[(f64, f64)]) -> Vec<PlotPoint> {
    points.iter().map(|&(x, y)| PlotPoint { x, y }).collect()
}

fn line(at: &[(f64, f64)], pattern: PlotPattern) -> PlotSeries {
    PlotSeries::new(points(at), pattern, Role::Accent)
}

const fn marker(x: f64, y: f64, symbol: char) -> PlotMarker {
    PlotMarker {
        point: PlotPoint { x, y },
        symbol,
    }
}

fn ticks(labels: &[(f64, &str)]) -> Vec<PlotTick> {
    labels
        .iter()
        .map(|&(x, label)| PlotTick {
            x,
            label: label.into(),
        })
        .collect()
}

fn draw(plot: &LinePlot, width: u16, height: u16) -> Vec<String> {
    to_texts(&plot.to_lines(Size::new(width, height), &theme()))
}

/// Pages read over a day: usually, on another day, and today until 14:00.
fn pages_read() -> LinePlot {
    let usual = [
        (0.0, 0.0),
        (6.0, 1.5),
        (12.0, 5.0),
        (18.0, 7.0),
        (24.0, 7.5),
    ];
    let other = [
        (0.0, 0.0),
        (5.0, 0.0),
        (5.0, 4.0),
        (15.0, 4.0),
        (20.0, 9.0),
        (24.0, 9.0),
    ];
    let today = [
        (0.0, 0.0),
        (3.0, 0.0),
        (3.0, 2.0),
        (8.0, 2.0),
        (10.0, 6.0),
        (14.0, 6.0),
    ];
    let marks = vec![
        marker(3.0, 2.0, 'o'),
        marker(8.0, 2.0, 'o'),
        marker(10.0, 6.0, 'x'),
    ];
    let series = vec![
        line(&usual, PlotPattern::Dotted),
        line(&other, PlotPattern::Dashed).with_markers(vec![marker(5.0, 4.0, 'o')]),
        line(&today, PlotPattern::Solid)
            .with_cutoff(14.0)
            .with_markers(marks),
    ];
    LinePlot::new(series, 24.0).with_end_label(0, "7.5")
}

#[test]
fn every_series_keeps_its_own_pattern() {
    let plot = pages_read().with_ticks(ticks(&[(0.0, "06:00"), (12.0, "18:00"), (24.0, "06:00")]));
    assert_eq!(
        draw(&plot, 40, 9),
        [
            "   10|                                  ",
            "     |                        -- ---    ",
            "     |            x----- ...//...... 7.5",
            "    5|           /  .....  /            ",
            "     |      o ---/--- --/               ",
            "     |    o-----o                       ",
            "    0|----| |                           ",
            "     +------------------------------",
            "      06:00        18:00       06:00",
        ]
    );
}

#[test]
fn a_line_stops_exactly_at_its_cutoff() {
    let rising = [(0.0, 0.0), (20.0, 20.0)];
    let marks = vec![marker(10.0, 10.0, 'o'), marker(11.0, 11.0, 'x')];
    let cut = line(&rising, PlotPattern::Solid)
        .with_cutoff(10.0)
        .with_markers(marks);
    let plot = LinePlot::new(vec![cut], 20.0);
    // The maximum is 10, where the line was cut, and not 20.
    assert_eq!(
        draw(&plot, 17, 6),
        [
            "   10|     o     ",
            "     |    /      ",
            "    5|  //       ",
            "     | /         ",
            "    0|/          ",
            "     +-----------"
        ]
    );
    let starts_later = line(&rising, PlotPattern::Solid).with_cutoff(-1.0);
    assert_eq!(
        LinePlot::new(vec![starts_later], 20.0).fit(Size::new(80, 24)),
        ChartFit::NoData
    );
    let missing = line(&rising, PlotPattern::Solid).with_cutoff(f64::NAN);
    assert_eq!(missing, line(&rising, PlotPattern::Solid));
}

#[test]
fn strokes_follow_the_direction_of_the_line() {
    let steps = [(0.0, 0.0), (2.0, 0.0), (2.0, 4.0), (6.0, 4.0), (10.0, 0.0)];
    let plot = LinePlot::new(vec![line(&steps, PlotPattern::Solid)], 10.0);
    assert_eq!(
        draw(&plot, 17, 6),
        [
            "    5|           ",
            "     |  ----\\    ",
            "  2.5|  |    \\   ",
            "     |  |     \\\\ ",
            "    0|--|       \\",
            "     +-----------"
        ]
    );
}

#[test]
fn a_missing_point_breaks_the_line_and_a_single_one_shows() {
    let broken = [
        (0.0, 1.0),
        (3.0, 1.0),
        (f64::NAN, 1.0),
        (6.0, 1.0),
        (8.0, f64::INFINITY),
        (10.0, 1.0),
    ];
    let plot = LinePlot::new(vec![line(&broken, PlotPattern::Solid)], 10.0);
    assert_eq!(draw(&plot, 17, 4)[0], "    1|----  -   -");
}

#[test]
fn a_marker_is_never_under_a_line() {
    let flat = [(0.0, 1.0), (10.0, 1.0)];
    let marked = line(&flat, PlotPattern::Dotted)
        .with_markers(vec![marker(5.0, 1.0, 'o'), marker(7.0, 1.0, '\u{6F22}')]);
    let plot = LinePlot::new(vec![marked, line(&flat, PlotPattern::Solid)], 10.0);
    assert_eq!(draw(&plot, 17, 4)[0], "    1|-----o-?---");
}

#[test]
fn the_end_label_stays_readable_where_lines_meet() {
    let flat = [(0.0, 2.0), (10.0, 2.0)];
    let green = Style::new().fg(Color::Green);
    let series = vec![
        PlotSeries::new(points(&flat), PlotPattern::Dotted, green),
        line(&flat, PlotPattern::Solid),
    ];
    let lines = LinePlot::new(series, 10.0)
        .with_end_label(0, "2 usual")
        .to_lines(Size::new(25, 4), &theme());
    assert_eq!(
        to_texts(&lines)[..2],
        ["    2|----------- 2 usual", "    1|                   "]
    );
    assert_eq!(lines[0].spans.last().map(|span| span.style), Some(green));
    let nowhere =
        LinePlot::new(vec![line(&flat, PlotPattern::Solid)], 10.0).with_end_label(9, "2 usual");
    assert_eq!(draw(&nowhere, 25, 4)[0], "    2|-----------        ");
}

fn create_hourly_ticks() -> Vec<PlotTick> {
    (0..=12)
        .map(|hour| PlotTick {
            x: f64::from(hour),
            label: format!("{hour:02}"),
        })
        .collect()
}

#[test]
fn labels_stagger_and_both_ends_stay_on_the_first_row() {
    let plot = LinePlot::new(
        vec![line(&[(0.0, 1.0), (12.0, 1.0)], PlotPattern::Solid)],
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
    let flat = vec![line(&[(0.0, 1.0), (10.0, 1.0)], PlotPattern::Solid)];
    let labels = [
        (0.0, ""),
        (5.0, "in the afternoon"),
        (f64::NAN, "never"),
        (90.0, "end"),
    ];
    let plot = LinePlot::new(flat, 10.0).with_ticks(ticks(&labels));
    assert_eq!(
        draw(&plot, 17, 5)[3..],
        ["     +-----------", "              end"]
    );
}

#[test]
fn a_plot_says_why_it_cannot_draw() {
    let plot = pages_read();
    assert_eq!(plot.fit(Size::new(18, 4)), ChartFit::Fits);
    assert_eq!(plot.fit(Size::new(17, 4)), ChartFit::TooSmall);
    assert_eq!(plot.fit(Size::new(18, 3)), ChartFit::TooSmall);
    assert_eq!(plot.plot_width(18), 8);
    assert_eq!(plot.plot_width(3), 0);
    let empty = [(f64::NAN, 1.0), (1.0, f64::INFINITY)];
    for series in [
        vec![],
        vec![line(&[], PlotPattern::Solid)],
        vec![line(&empty, PlotPattern::Solid)],
    ] {
        assert_eq!(
            LinePlot::new(series, 24.0).fit(Size::new(0, 0)),
            ChartFit::NoData
        );
    }
    let point = LinePlot::new(vec![line(&[(0.5, 0.0)], PlotPattern::Solid)], f64::NAN);
    assert_eq!(
        draw(&point, 14, 4)[..3],
        ["  0.1|        ", "  0.1|        ", "    0|    -   "]
    );
}

#[test]
fn the_plot_keeps_every_promise() {
    let hourly = pages_read().with_ticks(create_hourly_ticks());
    check_part(
        |size, theme| hourly.to_lines(size, theme),
        |theme| hourly.to_widget(theme),
    );
    for text in TRICKY_TEXTS {
        let plot = pages_read()
            .with_end_label(2, text)
            .with_ticks(ticks(&[(12.0, text)]));
        check_part(
            |size, theme| plot.to_lines(size, theme),
            |theme| plot.to_widget(theme),
        );
        let lines = draw(&plot, 40, 9);
        let shown = text_to_portable(text);
        assert!(
            lines[..7].iter().any(|line| line.ends_with(&*shown)),
            "{lines:?}"
        );
        assert!(lines[8].contains(&*shown), "{lines:?}");
    }
}
