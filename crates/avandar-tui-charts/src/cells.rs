//! From numbers to whole cells, in one place.

/// `value` rounded down to a whole number of cells from 0 to `limit`. A value
/// that is not a number is 0.
pub fn to_whole_cells(value: f64, limit: u16) -> u16 {
    // The standard library has no checked conversion from a float, so this
    // searches for the answer among the numbers it can be.
    let (mut low, mut high) = (0, limit);
    while low < high {
        let middle = high - (high - low) / 2;
        if f64::from(middle) <= value {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    low
}

/// `length` as a `u16`, or the largest one when it is longer.
pub fn to_u16(length: usize) -> u16 {
    u16::try_from(length).unwrap_or(u16::MAX)
}

/// The value to draw: `None` when it is missing, and zero when it is negative.
pub fn to_drawn_value(value: Option<f64>) -> Option<f64> {
    value
        .filter(|value| value.is_finite())
        .map(|value| value.max(0.0))
}

/// The largest value above zero, among those that are not missing.
pub fn find_peak(values: impl IntoIterator<Item = Option<f64>>) -> Option<f64> {
    values
        .into_iter()
        .filter_map(to_drawn_value)
        .filter(|value| *value > 0.0)
        .reduce(f64::max)
}

#[cfg(test)]
mod tests {
    use super::{find_peak, to_drawn_value, to_u16, to_whole_cells};

    #[test]
    fn a_value_is_rounded_down_and_kept_in_range() {
        for (value, expected) in [
            (-1.0, 0),
            (0.0, 0),
            (0.99, 0),
            (1.0, 1),
            (47.999, 47),
            (48.0, 48),
            (48.5, 48),
            (f64::INFINITY, 48),
            (f64::NEG_INFINITY, 0),
            (f64::NAN, 0),
        ] {
            assert_eq!(to_whole_cells(value, 48), expected, "{value}");
        }
        assert_eq!(to_whole_cells(f64::MAX, u16::MAX), u16::MAX);
        assert_eq!(to_whole_cells(5.0, 0), 0);
        assert_eq!(to_u16(70_000), u16::MAX);
    }

    #[test]
    fn a_missing_value_is_not_a_zero_and_a_negative_one_is() {
        assert_eq!(to_drawn_value(Some(f64::NAN)), None);
        assert_eq!(to_drawn_value(Some(f64::INFINITY)), None);
        assert_eq!(to_drawn_value(Some(-3.0)), Some(0.0));
        assert_eq!(find_peak([None, Some(-1.0), Some(0.0)]), None);
        assert_eq!(find_peak([Some(2.0), Some(f64::NAN), Some(7.5)]), Some(7.5));
    }
}
