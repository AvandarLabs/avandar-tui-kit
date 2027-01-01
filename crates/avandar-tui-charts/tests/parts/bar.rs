use avandar_tui_charts::{BarChart, BarChartSettings, BarRow, build_bar};
use avandar_tui_widgets::style::{
    theme::{Palette, Role, Theme},
    width::{WidthLimit, text_to_portable},
};
use ratatui::{
    layout::Size,
    style::{Color, Style},
};

use crate::support::{TRICKY_TEXTS, assert_edge_untouched, check_part, to_text, to_texts};

const fn theme() -> Theme {
    Theme::from_palette(Palette::Dark)
}

fn pages_read() -> BarChart {
    BarChart::new([
        BarRow::new("Mon", Some(6.0), "6 p"),
        BarRow::new("Tuesday", Some(12.0), "12 p"),
        BarRow::new("Wed", Some(0.0), "0 p"),
        BarRow::new("Thu", None, "\u{2014}").with_note("  (away)"),
    ])
}

#[test]
fn a_bar_is_drawn_to_an_eighth_of_a_cell() {
    for (value, maximum, width, expected) in [
        (12.5, 12.5, 8, "████████"),
        (6.0, 12.0, 8, "████"),
        (1.0, 9.0, 8, "█"),
        (7.0, 12.0, 34, "███████████████████▉"),
        (11.9, 12.0, 34, "█████████████████████████████████▊"),
        (3.0, 7.0, 5, "██▎"),
    ] {
        assert_eq!(build_bar(value, maximum, width), expected, "{value}");
    }
}

#[test]
fn a_sliver_shows_and_a_bar_never_passes_its_width() {
    assert_eq!(build_bar(0.01, 12.0, 8), "▏");
    assert_eq!(build_bar(20.0, 12.0, 4), "████");
    assert_eq!(build_bar(0.1 + 0.2, 0.3, 10), "██████████");
    assert_eq!(build_bar(0.7, 1.0, 10), "███████");
}

#[test]
fn nothing_to_draw_is_an_empty_bar() {
    for (value, maximum, width) in [
        (0.0, 12.0, 8),
        (-1.0, 12.0, 8),
        (5.0, 0.0, 8),
        (5.0, 12.0, 0),
        (f64::NAN, 12.0, 8),
        (f64::INFINITY, 12.0, 8),
        (5.0, f64::INFINITY, 8),
    ] {
        assert_eq!(build_bar(value, maximum, width), "", "{value} of {maximum}");
    }
}

#[test]
fn printed_rows_line_up_on_one_scale() {
    let mut settings = BarChartSettings::default();
    settings.bar_width = 8;
    let lines = pages_read()
        .with_settings(settings)
        .to_lines(WidthLimit::Natural, &theme());
    assert_eq!(
        to_texts(&lines),
        [
            "Mon      6 p ████",
            "Tuesday 12 p ████████",
            "Wed      0 p ",
            "Thu        \u{2014}   (away)",
        ]
    );
}

#[test]
fn a_narrow_row_loses_its_bar_and_then_its_text() {
    let draw = |width| to_texts(&pages_read().to_lines(WidthLimit::Cells(width), &theme()));
    assert_eq!(draw(17)[1], "Tuesday 12 p ████");
    assert_eq!(draw(16)[1], "Tuesday 12 p ");
    assert_eq!(draw(16)[3], "Thu        \u{2014}   …");
    assert_eq!(draw(6), ["Mon  …", "Tuesd…", "Wed  …", "Thu  …"]);
    assert_eq!(draw(0), [""; 0]);
}

#[test]
fn the_peak_is_the_largest_value_above_zero() {
    assert_eq!(pages_read().peak(), Some(12.0));
    let nothing =
        [Some(0.0), None, Some(-3.0), Some(f64::NAN)].map(|value| BarRow::new("", value, ""));
    assert_eq!(BarChart::new(nothing).peak(), None);
    assert_eq!(BarChart::new([]).peak(), None);
}

#[test]
fn a_row_has_one_style_and_its_note_is_muted() {
    let green = Style::new().fg(Color::Green);
    let row = BarRow::new("Mon", Some(1.0), "1")
        .with_paint(green)
        .with_note(" so far");
    let lines = BarChart::new([row, BarRow::new("Tue", Some(1.0), "1")])
        .to_lines(WidthLimit::Natural, &theme());
    let styles: Vec<_> = lines[0].spans.iter().map(|span| span.style).collect();
    assert_eq!(styles, [green, theme().style(Role::Muted)]);
    assert_eq!(lines[1].spans[0].style, theme().style(Role::Value));
}

#[test]
fn the_settings_start_from_the_documented_values() {
    let settings = BarChartSettings::default();
    let widths = (
        settings.bar_width,
        settings.minimum_label_width,
        settings.minimum_figure_width,
    );
    assert_eq!(widths, (34, 0, 0));
}

#[test]
fn text_is_untouched_when_printed_and_portable_on_a_screen() {
    for text in TRICKY_TEXTS {
        let chart = BarChart::new([BarRow::new(text, Some(1.0), text).with_note(text)]);
        let printed = to_text(&chart.to_lines(WidthLimit::Natural, &theme())[0]);
        assert_eq!(printed.matches(text).count(), 3, "{printed:?}");
        let shown = to_text(&chart.to_lines(WidthLimit::Cells(80), &theme())[0]);
        assert_eq!(
            shown.matches(&*text_to_portable(text)).count(),
            3,
            "{shown:?}"
        );
    }
}

#[test]
fn the_widget_draws_the_lines() {
    let unusual = BarChart::new(TRICKY_TEXTS.map(|text| BarRow::new(text, Some(f64::NAN), text)));
    for chart in [pages_read(), unusual, BarChart::new([])] {
        check_part(
            |size, theme| {
                let mut lines = chart.to_lines(WidthLimit::Cells(size.width), theme);
                lines.truncate(usize::from(size.height));
                lines
            },
            |theme| chart.to_widget(theme),
        );
    }
}

#[test]
fn a_wide_label_cut_at_the_edge_moves_no_note_into_its_place() {
    let chart = BarChart::new([BarRow::new("\u{6F22}", None, "6").with_note("X")]);
    assert_edge_untouched(chart.to_widget(&theme()), Size::new(12, 1), 1, (0, 0));
}

#[test]
fn a_ratio_that_rounds_to_zero_still_shows() {
    assert_eq!(build_bar(1e-200, 1e200, 8), "▏");
    let chart = BarChart::new([
        BarRow::new("A", Some(1e-200), "lo"),
        BarRow::new("B", Some(1e200), "hi"),
    ]);
    let lines = chart.to_lines(WidthLimit::Cells(13), &theme());
    assert_eq!(to_texts(&lines), ["A lo ▏", "B hi ████████"]);
}

#[test]
fn bar_columns_are_at_least_as_wide_as_asked() {
    let mut settings = BarChartSettings::default();
    settings.bar_width = 4;
    settings.minimum_label_width = 5;
    settings.minimum_figure_width = 6;
    let chart = BarChart::new([BarRow::new("Mon", Some(1.0), "1")]).with_settings(settings);
    let lines = chart.to_lines(WidthLimit::Natural, &theme());
    assert_eq!(to_texts(&lines), ["Mon        1 ████"]);
}
