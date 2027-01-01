use avandar_tui_charts::{
    MISSING, number_to_text, pad_to_width, quantity_to_text, text_or_missing,
};
use ratatui::layout::HorizontalAlignment;

#[test]
fn a_missing_value_is_a_dash_and_never_a_zero() {
    assert_eq!(MISSING, "\u{2014}");
    assert_eq!(text_or_missing(None), MISSING);
    assert_eq!(text_or_missing(Some("")), "");
    for value in [
        None,
        Some(f64::NAN),
        Some(f64::INFINITY),
        Some(f64::NEG_INFINITY),
    ] {
        assert_eq!(number_to_text(value, 1), MISSING, "{value:?}");
    }
    assert_eq!(quantity_to_text(f64::NAN), MISSING);
    assert_eq!(quantity_to_text(f64::INFINITY), MISSING);
}

#[test]
fn a_number_has_the_decimals_asked_for_and_no_negative_zero() {
    for (value, num_decimals, expected) in [
        (2.0, 0, "2"),
        (2.5, 2, "2.50"),
        (-2.5, 1, "-2.5"),
        (-0.0, 0, "0"),
        (-0.04, 1, "0.0"),
        (-0.06, 1, "-0.1"),
    ] {
        assert_eq!(number_to_text(Some(value), num_decimals), expected);
    }
    assert!(number_to_text(Some(1.0), usize::MAX).starts_with("1.000"));
}

#[test]
fn a_quantity_is_short_enough_for_an_axis() {
    for (value, expected) in [
        (0.0, "0"),
        (0.05, "0.1"),
        (1.0, "1"),
        (2.0004, "2"),
        (2407.4, "2407.4"),
        (5000.0, "5000"),
        (9999.0, "9999"),
        (10_000.0, "1.0e4"),
        (1e300, "1.0e300"),
    ] {
        assert_eq!(quantity_to_text(value), expected);
    }
}

#[test]
fn padding_counts_cells_and_rewrites_nothing() {
    use HorizontalAlignment::{Center, Left, Right};
    for (text, width, alignment, expected) in [
        ("ab", 5, Left, "ab   "),
        ("ab", 5, Right, "   ab"),
        ("ab", 5, Center, " ab  "),
        ("abcdef", 5, Right, "abcdef"),
        ("", 2, Center, "  "),
        ("\u{6F22}\u{5B57}", 6, Right, "  \u{6F22}\u{5B57}"),
        ("a\tb", 4, Left, "a\tb  "),
        ("e\u{301}", 3, Left, "e\u{301}  "),
    ] {
        assert_eq!(pad_to_width(text, width, alignment), expected, "{text:?}");
    }
}

#[test]
fn a_width_too_large_to_pad_to_keeps_the_text() {
    use HorizontalAlignment::{Center, Left, Right};
    for alignment in [Left, Center, Right] {
        assert_eq!(pad_to_width("ab", usize::MAX, alignment), "ab");
    }
}
