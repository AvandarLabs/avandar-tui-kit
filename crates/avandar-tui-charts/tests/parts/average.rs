use avandar_tui_charts::ColumnChart;
use avandar_tui_widgets::style::theme::{Palette, Theme};
use ratatui::layout::Size;

fn draw(values: &[f64], average: f64, height: u16) -> Vec<String> {
    let theme = Theme::from_palette(Palette::NoColor);
    ColumnChart::new(values.iter().copied().map(Some))
        .with_average(Some(average))
        .to_lines(Size::new(24, height), &theme)
        .iter()
        .map(ToString::to_string)
        .collect()
}

#[test]
fn average_dots_follow_exact_boundaries() {
    let rows = draw(&[10.0, 8.0, 6.0, 8.0], 8.0, 5);
    assert!(rows[0].trim_start().starts_with("10.0\u{2502}"));
    assert!(!rows[0].contains('\u{b7}'));
    assert_eq!(
        rows[1].trim_start(),
        format!("8.0\u{2502}{}", "\u{b7}".repeat(16))
    );
    let chart = ColumnChart::new([10.0, 8.0, 6.0, 8.0].map(Some)).with_average(Some(8.0));
    crate::support::check_part(
        |size, theme| chart.to_lines(size, theme),
        |theme| chart.to_widget(theme),
    );
    for (peak, mean, height) in [(25, 7, 25), (10, 8, 5), (30, 21, 10), (49, 14, 7)] {
        for divisor in [1, 10, 100, 7] {
            for delta in [-1, 0, 1] {
                check_row(peak, mean * 1000 + delta, height, divisor);
            }
        }
    }
}

fn check_row(peak: i32, scaled: i32, height: u16, divisor: i32) {
    let denominator = peak * 1000;
    let expected = (denominator - scaled) * i32::from(height) / denominator;
    let average = (f64::from(scaled) / 1000.0) / f64::from(divisor);
    let maximum = f64::from(peak) / f64::from(divisor);
    let rows = draw(&[maximum, average], average, height);
    let actual = rows.iter().position(|row| row.contains('\u{b7}'));
    assert_eq!(
        actual,
        usize::try_from(expected).ok(),
        "{peak} {scaled} {height} {divisor}"
    );
}
