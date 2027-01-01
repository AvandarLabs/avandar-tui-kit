use super::*;

const DARK_BLUE: BackgroundColor = create_color(0x12, 0x27, 0x38);

const fn create_color(red: u8, green: u8, blue: u8) -> BackgroundColor {
    BackgroundColor { red, green, blue }
}

#[test]
fn the_query_asks_for_the_background_and_ends_with_a_bell() {
    let mut output = Vec::new();
    write_background_query(&mut output).unwrap();
    assert_eq!(output, b"\x1b]11;?\x07");

    let mut full_output: &mut [u8] = &mut [];
    let error = write_background_query(&mut full_output).unwrap_err();
    assert!(matches!(error, TermError::Write { .. }));
}

#[test]
fn luminance_separates_dark_from_light() {
    assert!(create_color(0, 0, 0).luminance().abs() < 1e-12);
    assert!((create_color(255, 255, 255).luminance() - 1.0).abs() < 1e-12);
    assert!((create_color(0, 255, 0).luminance() - 0.7152).abs() < 1e-12);
    assert!(create_color(0x75, 0x75, 0x75).is_dark());
    assert!(!create_color(0x76, 0x76, 0x76).is_dark());
    assert!(DARK_BLUE.is_dark());
    assert!(!create_color(0xfa, 0xfa, 0xfa).is_dark());
}

#[test]
fn a_background_is_a_ratatui_color() {
    assert_eq!(Color::from(DARK_BLUE), Color::Rgb(0x12, 0x27, 0x38));
}
