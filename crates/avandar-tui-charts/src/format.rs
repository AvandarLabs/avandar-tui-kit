//! Missing values, numbers and padding.

use avandar_tui_widgets::style::width::cell_width;
use ratatui::layout::HorizontalAlignment;

/// What stands for a value nobody recorded: U+2014, one cell.
pub const MISSING: &str = crate::glyph::MISSING;

/// `text`, or [`MISSING`] when there is none.
#[must_use]
pub fn text_or_missing(text: Option<&str>) -> &str {
    text.unwrap_or(MISSING)
}

/// A number with a fixed count of decimals, or [`MISSING`] when it is absent
/// or not finite. Never writes a negative zero.
#[must_use]
pub fn number_to_text(value: Option<f64>, num_decimals: usize) -> String {
    let Some(value) = value.filter(|value| value.is_finite()) else {
        return MISSING.to_owned();
    };
    // `format!` panics on a longer precision.
    let num_decimals = num_decimals.min(usize::from(u16::MAX));
    let text = format!("{value:.num_decimals$}");
    match text.strip_prefix('-') {
        Some(digits) if digits.bytes().all(|byte| matches!(byte, b'0' | b'.')) => digits.to_owned(),
        _ => text,
    }
}

/// A short number for an axis: whole numbers without decimals, others with
/// one, and exponent form from 10,000 up. [`MISSING`] when not finite.
#[must_use]
pub fn quantity_to_text(value: f64) -> String {
    if !value.is_finite() {
        MISSING.to_owned()
    } else if value.abs() >= 10_000.0 {
        format!("{value:.1e}")
    } else if value.fract().abs() < 0.001 {
        format!("{value:.0}")
    } else {
        format!("{value:.1}")
    }
}

/// `text` padded with spaces to `width` cells.
///
/// Text at least that wide is returned as it is, and none is rewritten.
/// Centering puts an odd spare cell on the right. A width whose result cannot be represented or reserved in
/// memory also returns the text as it is.
#[must_use]
pub fn pad_to_width(text: &str, width: usize, alignment: HorizontalAlignment) -> String {
    let num_spare = width.saturating_sub(cell_width(text));
    let num_before = match alignment {
        HorizontalAlignment::Left => 0,
        HorizontalAlignment::Center => num_spare / 2,
        HorizontalAlignment::Right => num_spare,
    };
    let mut padded = String::new();
    let num_bytes = text.len().checked_add(num_spare);
    if num_bytes.is_none_or(|num_bytes| padded.try_reserve_exact(num_bytes).is_err()) {
        return text.to_owned();
    }
    padded.extend(std::iter::repeat_n(' ', num_before));
    padded.push_str(text);
    padded.extend(std::iter::repeat_n(' ', num_spare - num_before));
    padded
}
