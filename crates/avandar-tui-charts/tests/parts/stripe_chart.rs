use avandar_tui_charts::{
    Paint, StripeChart, StripeGlyph, StripeMark, StripeRow, StripeSettings, StripeSpan, StripeTick,
};
use avandar_tui_widgets::style::{
    theme::{Palette, Role, Theme},
    width::{WidthLimit, text_to_portable},
};
use ratatui::{
    layout::Size,
    style::{Color, Style},
};

use crate::support::{assert_edge_untouched, TRICKY_TEXTS, check_part, to_text, to_texts};

const fn theme() -> Theme {
    Theme::from_palette(Palette::Dark)
}

const fn block(from: f64, to: f64, symbol: char) -> StripeMark<StripeGlyph> {
    let paint = Paint::Role(Role::Info);
    StripeMark {
        span: StripeSpan::Block { from, to },
        kind: StripeGlyph { symbol, paint },
    }
}

fn ruler(opening_hour: f64) -> [StripeTick; 4] {
    [0.0, 6.0, 12.0, 18.0].map(|hour: f64| StripeTick {
        position: (hour - opening_hour).rem_euclid(24.0) / 24.0,
        label: format!("{hour:02.0}"),
    })
}

fn settings(num_cells: u16, cell_multiple: u16) -> StripeSettings {
    let mut settings = StripeSettings::default();
    settings.num_cells = num_cells;
    settings.cell_multiple = cell_multiple;
    settings
}

/// Two days a machine was busy, eight cells each.
fn busy_days() -> StripeChart {
    StripeChart::new([
        StripeRow::new("Mon", vec![block(0.0, 0.5, '#')]).with_figure("12h"),
        StripeRow::new("Tuesday", vec![block(0.25, 0.5, '#')])
            .with_figure("6h")
            .with_elapsed(0.5),
    ])
    .with_settings(settings(8, 4))
}

#[test]
fn printed_rows_line_up_under_the_ruler() {
    let lines = busy_days()
        .with_ruler(ruler(0.0))
        .to_lines(WidthLimit::Natural, &theme());
    assert_eq!(
        to_texts(&lines),
        [
            "        00061218",
            "Mon    │####    │12h",
            "Tuesday│  ##    │ 6h",
        ]
    );
    assert_eq!(busy_days().to_lines(WidthLimit::Natural, &theme()).len(), 2);
}

#[test]
fn a_ruler_label_starts_at_the_nearest_cell_boundary() {
    for (opening_hour, expected) in [
        (0.0, "00          06          12          18          "),
        (20.0, "        00          06          12          18  "),
        (19.25, "          00          06          12          18"),
        (23.5, " 00          06          12          18         "),
    ] {
        let chart = StripeChart::new([]).with_ruler(ruler(opening_hour));
        let line = to_text(&chart.to_lines(WidthLimit::Natural, &theme())[0]);
        assert_eq!(line.strip_prefix(' '), Some(expected), "{opening_hour}");
    }
}

#[test]
fn a_ruler_label_ends_with_its_strip_and_covers_an_earlier_one() {
    let draw = |ticks: &[(f64, &str)]| {
        let ticks = ticks.iter().map(|&(position, label)| StripeTick {
            position,
            label: label.into(),
        });
        let chart = StripeChart::new([])
            .with_ruler(ticks)
            .with_settings(settings(8, 4));
        to_text(&chart.to_lines(WidthLimit::Natural, &theme())[0]).split_off(1)
    };
    assert_eq!(
        draw(&[(0.75, "noon"), (1.0, "end"), (f64::NAN, "?")]),
        "      no"
    );
    assert_eq!(draw(&[(0.0, "abcdef"), (0.25, "XY")]), "abXYef  ");
    // Half of a wide character is not a character.
    assert_eq!(
        draw(&[(0.0, "\u{6F22}\u{5B57}"), (0.125, "X")]),
        " X\u{5B57}    "
    );
    assert_eq!(draw(&[(0.25, "\u{6F22}"), (0.125, "XY")]), " XY     ");
    assert_eq!(draw(&[(0.875, "\u{6F22}")]), "        ");
}

#[test]
fn a_printed_ruler_keeps_a_leading_character_that_takes_no_cell() {
    for (label, expected) in [
        ("\tab", " \tab  "),
        ("\u{200B}ab", " \u{200B}ab  "),
        ("\u{301}ab", " \u{301}ab  "),
        ("\t", " \t    "),
    ] {
        let tick = StripeTick {
            position: 0.0,
            label: label.into(),
        };
        let chart = StripeChart::new([])
            .with_ruler([tick])
            .with_settings(settings(4, 4));
        let line = to_text(&chart.to_lines(WidthLimit::Natural, &theme())[0]);
        assert_eq!(line, expected, "{label:?}");
    }
}

#[test]
fn a_narrow_strip_keeps_whole_steps_and_then_gives_up_its_figures() {
    let draw = |width| to_texts(&busy_days().to_lines(WidthLimit::Cells(width), &theme()));
    assert_eq!(draw(20)[0], "Mon    │####    │12h");
    assert_eq!(draw(19)[0], "Mon    │##  │12h");
    assert_eq!(draw(16)[0], "Mon    │##  │12h");
    assert_eq!(draw(15)[0], "Mon    │##  │");
    assert_eq!(draw(13)[0], "Mon    │##  │");
    assert_eq!(draw(12)[0], "Mon    │## …");
    assert_eq!(draw(3)[0], "Mo…");
    assert_eq!(draw(0), [""; 0]);
}

#[test]
fn a_step_of_zero_cells_counts_as_one() {
    let chart = busy_days().with_settings(settings(8, 0));
    assert_eq!(
        to_texts(&chart.to_lines(WidthLimit::Cells(19), &theme()))[0],
        "Mon    │####   │12h"
    );
    let empty = busy_days().with_settings(settings(0, 0));
    assert_eq!(
        to_texts(&empty.to_lines(WidthLimit::Cells(40), &theme()))[0],
        "Mon    ││12h"
    );
}

#[test]
fn each_piece_has_its_style_unless_the_row_has_one() {
    let green = Style::new().fg(Color::Green);
    let rows = [
        StripeRow::new("Mon", vec![block(0.0, 0.5, '#')]).with_figure("12h"),
        StripeRow::new("Tue", vec![block(0.0, 0.5, '#')])
            .with_figure("12h")
            .with_paint(green),
    ];
    let lines = StripeChart::new(rows)
        .with_ruler(ruler(0.0))
        .to_lines(WidthLimit::Natural, &theme());
    let styles: Vec<_> = lines[1].spans.iter().map(|span| span.style).collect();
    let expected = [
        Role::Accent,
        Role::Muted,
        Role::Info,
        Role::Muted,
        Role::Value,
    ];
    assert_eq!(styles, expected.map(|role| theme().style(role)));
    assert_eq!(lines[0].spans[0].style, theme().style(Role::Muted));
    assert_eq!((lines[2].spans.len(), lines[2].spans[0].style), (1, green));
}

#[test]
fn a_symbol_that_is_not_one_cell_wide_does_not_move_the_strip() {
    let mut wide_border = settings(4, 4);
    wide_border.border = '\u{6F22}';
    let marks = vec![
        block(0.0, 0.25, '\u{6F22}'),
        block(0.25, 0.5, '\t'),
        block(0.5, 0.75, '\u{301}'),
    ];
    let chart = StripeChart::new([StripeRow::new("a", marks)]).with_settings(wide_border);
    assert_eq!(
        to_texts(&chart.to_lines(WidthLimit::Cells(9), &theme())),
        ["a???? ?"]
    );
    let printed = to_text(&chart.to_lines(WidthLimit::Natural, &theme())[0]);
    assert_eq!(printed, "a\u{6F22}\u{6F22}\t\u{301} \u{6F22}");
}

#[test]
fn the_settings_start_from_the_documented_values() {
    let settings = StripeSettings::default();
    assert_eq!((settings.num_cells, settings.cell_multiple), (48, 12));
    assert_eq!(
        (settings.minimum_label_width, settings.minimum_figure_width),
        (0, 0)
    );
    assert_eq!(settings.border, '\u{2502}');
}

#[test]
fn text_is_untouched_when_printed_and_portable_on_a_screen() {
    for text in TRICKY_TEXTS {
        let tick = StripeTick {
            position: 0.25,
            label: text.into(),
        };
        let chart = StripeChart::new([StripeRow::new(text, Vec::new()).with_figure(text)])
            .with_ruler([tick]);
        let printed = to_texts(&chart.to_lines(WidthLimit::Natural, &theme()));
        assert_eq!(printed[0].matches(text).count(), 1, "{printed:?}");
        assert_eq!(printed[1].matches(text).count(), 2, "{printed:?}");
        let shown = to_texts(&chart.to_lines(WidthLimit::Cells(80), &theme()));
        let portable = text_to_portable(text);
        assert_eq!(shown[0].matches(&*portable).count(), 1, "{shown:?}");
        assert_eq!(shown[1].matches(&*portable).count(), 2, "{shown:?}");
    }
}

#[test]
fn the_widget_draws_the_lines() {
    let unusual = TRICKY_TEXTS.map(|text| {
        StripeRow::new(text, vec![block(0.0, 1.0, '\u{1F468}')])
            .with_figure(text)
            .with_elapsed(f64::NAN)
    });
    let charts = [
        busy_days().with_ruler(ruler(20.0)),
        StripeChart::new(unusual),
        StripeChart::new([]),
    ];
    for chart in charts {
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
fn a_wide_label_cut_at_the_edge_moves_no_border_into_its_place() {
    let chart =
        StripeChart::new([StripeRow::new("\u{6F22}", Vec::new())]).with_settings(settings(4, 4));
    assert_edge_untouched(chart.to_widget(&theme()), Size::new(12, 1), 1, (0, 0));
}

#[test]
fn a_printed_ruler_keeps_each_labels_characters_that_take_no_cell() {
    let draw = |ticks: &[(f64, String)]| {
        let ticks = ticks.iter().map(|(position, label)| StripeTick {
            position: *position,
            label: label.clone(),
        });
        let chart = StripeChart::new([])
            .with_ruler(ticks)
            .with_settings(settings(4, 4));
        to_text(&chart.to_lines(WidthLimit::Natural, &theme())[0])
    };
    for zero in ["\t", "\u{200B}", "\u{301}", "\n", "\r\n"] {
        for word in ["AB", "\u{6F22}"] {
            let first = (0.0, word.to_owned());
            for (second, expected) in [
                ((0.5, format!("{zero}X")), format!(" {word}{zero}X ")),
                ((0.5, zero.to_owned()), format!(" {word}{zero}  ")),
                ((1.0, format!("{zero}X")), format!(" {word}  ")),
                ((1.0, zero.to_owned()), format!(" {word}  ")),
            ] {
                let ticks = [first.clone(), second];
                assert_eq!(draw(&ticks), expected, "{ticks:?}");
                let [first, second] = ticks;
                assert_eq!(draw(&[second, first]), expected);
            }
            let trailing = [(0.0, format!("{word}{zero}")), (0.5, "X".to_owned())];
            assert_eq!(draw(&trailing), format!(" {word}{zero}X "));
        }
    }
}

#[test]
fn a_figure_that_does_not_fit_is_dropped_whole() {
    let chart = StripeChart::new([StripeRow::new("A", Vec::new()).with_figure("total")])
        .with_settings(settings(0, 12));
    for (width, expected) in [(3, "A││"), (5, "A││"), (7, "A││"), (8, "A││total")] {
        let lines = chart.to_lines(WidthLimit::Cells(width), &theme());
        assert_eq!(to_texts(&lines), [expected], "{width}");
    }
}

#[test]
fn stripe_columns_are_at_least_as_wide_as_asked() {
    let mut asked = settings(2, 2);
    asked.minimum_label_width = 5;
    asked.minimum_figure_width = 6;
    let chart = StripeChart::new([StripeRow::new("Mon", Vec::new()).with_figure("1h")])
        .with_settings(asked);
    let lines = chart.to_lines(WidthLimit::Natural, &theme());
    assert_eq!(to_texts(&lines), ["Mon  │  │    1h"]);
}
