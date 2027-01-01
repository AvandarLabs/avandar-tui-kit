//! A series in one row of text.

use avandar_tui_widgets::style::width::WidthLimit;

use crate::{
    cells::{find_peak, to_drawn_value, to_whole_cells},
    glyph::VERTICAL_EIGHTHS,
};

/// One cell per value, scaled from zero to the largest. A missing value is a
/// blank cell. With `Cells(width)`, only the last `width` values are drawn,
/// and the scale is that of the values drawn.
#[must_use]
pub fn build_sparkline(values: &[Option<f64>], width: WidthLimit) -> String {
    let num_skipped = match width {
        WidthLimit::Natural => 0,
        WidthLimit::Cells(width) => values.len().saturating_sub(usize::from(width)),
    };
    let drawn = &values[num_skipped..];
    // With no value above zero, every recorded one is on the floor.
    let maximum = find_peak(drawn.iter().copied()).unwrap_or(1.0);
    drawn
        .iter()
        .map(|value| to_drawn_value(*value).map_or(' ', |value| value_to_block(value, maximum)))
        .collect()
}

fn value_to_block(value: f64, maximum: f64) -> char {
    let step = to_whole_cells((value / maximum * 7.0).round(), 7);
    VERTICAL_EIGHTHS[usize::from(step)]
}
