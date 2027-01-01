use avandar_tui_charts::build_sparkline;
use avandar_tui_widgets::style::width::WidthLimit;

fn build(values: &[f64]) -> String {
    let values: Vec<_> = values.iter().copied().map(Some).collect();
    build_sparkline(&values, WidthLimit::Natural)
}

#[test]
fn the_scale_starts_at_zero_and_not_at_the_smallest_value() {
    assert_eq!(build(&[11.0, 12.0, 13.0]), "▇▇█");
    assert_eq!(build(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]), "▂▃▄▅▅▆▇█");
    assert_eq!(build(&[0.0, 0.4, 5.0, 2.5]), "▁▂█▅");
}

#[test]
fn a_series_of_zeros_is_a_floor_and_not_nothing() {
    assert_eq!(build(&[0.0, 0.0, -2.0]), "▁▁▁");
    assert_eq!(build(&[]), "");
}

#[test]
fn a_missing_value_leaves_a_blank_cell() {
    let values = [
        Some(4.0),
        None,
        Some(f64::NAN),
        Some(f64::INFINITY),
        Some(2.0),
    ];
    assert_eq!(build_sparkline(&values, WidthLimit::Natural), "█   ▅");
    assert_eq!(build_sparkline(&[None, None], WidthLimit::Natural), "  ");
}

#[test]
fn a_narrow_row_keeps_the_last_values_on_their_own_scale() {
    let values = [Some(100.0), Some(1.0), Some(2.0)];
    assert_eq!(build_sparkline(&values, WidthLimit::Cells(2)), "▅█");
    assert_eq!(build_sparkline(&values, WidthLimit::Cells(9)), "█▁▁");
    assert_eq!(build_sparkline(&values, WidthLimit::Cells(0)), "");
}
