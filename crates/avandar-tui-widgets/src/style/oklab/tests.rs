//! Tests for the conversions and for moving a color's lightness.

use super::*;

fn lightness_of(color: Color) -> f64 {
    Oklab::from_color(color).expect("an RGB color").lightness
}

fn assert_near(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 0.001,
        "{actual} is not {expected}"
    );
}

#[test]
fn published_values_come_out() {
    let red = Oklab::from_color(Color::Rgb(255, 0, 0)).expect("an RGB color");
    assert_near(red.lightness, 0.628);
    assert_near(red.green_red, 0.225);
    assert_near(red.blue_yellow, 0.126);
    assert_near(lightness_of(Color::Rgb(0, 0, 0)), 0.0);
    assert_near(lightness_of(Color::Rgb(255, 255, 255)), 1.0);
}

#[test]
fn white_gives_each_cone_a_whole_response() {
    for row in RGB_TO_CONES {
        let sum: f64 = row.iter().sum();
        assert!((sum - 1.0).abs() < 5e-10, "{row:?} sums to {sum}");
    }
}

#[test]
fn every_channel_value_survives_the_round_trip() {
    for channel in 0..=u8::MAX {
        for color in [
            Color::Rgb(channel, channel, channel),
            Color::Rgb(channel, 40, 200),
            Color::Rgb(250, channel, 3),
        ] {
            let lab = Oklab::from_color(color).expect("an RGB color");
            assert_eq!(lab.to_color(), color);
        }
    }
}

#[test]
fn colors_outside_the_screen_are_clamped() {
    let too_light = Oklab {
        lightness: 4.0,
        green_red: 0.0,
        blue_yellow: 0.0,
    };
    assert_eq!(too_light.to_color(), Color::Rgb(255, 255, 255));
    let too_dark = Oklab {
        lightness: -4.0,
        ..too_light
    };
    assert_eq!(too_dark.to_color(), Color::Rgb(0, 0, 0));
}

#[test]
fn a_shift_moves_the_lightness_by_the_amount() {
    let gray = Color::Rgb(0x28, 0x2C, 0x34);
    let lighter = shift_lightness(gray, 0.125);
    assert!((lightness_of(lighter) - lightness_of(gray) - 0.125).abs() < 0.005);
    let light = Color::Rgb(0xFA, 0xFA, 0xFA);
    let darker = shift_lightness(light, -0.125);
    assert!((lightness_of(light) - lightness_of(darker) - 0.125).abs() < 0.005);
}

#[test]
fn a_shift_changes_black_and_leaves_white() {
    assert_ne!(
        shift_lightness(Color::Rgb(0, 0, 0), 0.125),
        Color::Rgb(0, 0, 0)
    );
    let white = Color::Rgb(255, 255, 255);
    assert_eq!(shift_lightness(white, 0.125), white);
}

#[test]
fn named_colors_have_no_oklab_and_are_not_shifted() {
    for color in [Color::Reset, Color::Blue, Color::Indexed(17)] {
        assert_eq!(Oklab::from_color(color), None);
        assert_eq!(shift_lightness(color, 0.5), color);
    }
}
