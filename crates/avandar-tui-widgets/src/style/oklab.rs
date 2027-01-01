//! Colors by how light they look, so that one step makes any color lighter or
//! darker by the same visible amount.

use ratatui::style::Color;

#[cfg(test)]
mod tests;

type Matrix = [[f64; 3]; 3];

/// Linear sRGB to the cone responses Oklab is built on.
const RGB_TO_CONES: Matrix = [
    [0.412_221_470_8, 0.536_332_536_3, 0.051_445_992_9],
    [0.211_903_498_2, 0.680_699_545_1, 0.107_396_956_6],
    [0.088_302_461_9, 0.281_718_837_6, 0.629_978_700_5],
];

/// The cube roots of the cone responses to Oklab.
const CONES_TO_LAB: Matrix = [
    [0.210_454_255_3, 0.793_617_785_0, -0.004_072_046_8],
    [1.977_998_495_1, -2.428_592_205_0, 0.450_593_709_9],
    [0.025_904_037_1, 0.782_771_766_2, -0.808_675_766_0],
];

/// Oklab to the cube roots of the cone responses.
const LAB_TO_CONES: Matrix = [
    [1.0, 0.396_337_777_4, 0.215_803_757_3],
    [1.0, -0.105_561_345_8, -0.063_854_172_8],
    [1.0, -0.089_484_177_5, -1.291_485_548_0],
];

/// The cone responses to linear sRGB.
const CONES_TO_RGB: Matrix = [
    [4.076_741_662_1, -3.307_711_591_3, 0.230_969_929_2],
    [-1.268_438_004_6, 2.609_757_401_1, -0.341_319_396_5],
    [-0.004_196_086_3, -0.703_418_614_7, 1.707_614_701_0],
];

/// A color by how light it looks, and two axes for its hue.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Oklab {
    /// 0.0 is black, 1.0 is white.
    pub lightness: f64,
    /// Negative is green, positive is red.
    pub green_red: f64,
    /// Negative is blue, positive is yellow.
    pub blue_yellow: f64,
}

impl Oklab {
    /// The Oklab form of `color`, for example to make it lighter. `None` when
    /// `color` is not `Color::Rgb`, since the terminal decides what a named
    /// color looks like.
    #[must_use]
    pub fn from_color(color: Color) -> Option<Self> {
        let Color::Rgb(red, green, blue) = color else {
            return None;
        };
        let cones = multiply(RGB_TO_CONES, [red, green, blue].map(channel_to_linear));
        let [lightness, green_red, blue_yellow] = multiply(CONES_TO_LAB, cones.map(f64::cbrt));
        Some(Self {
            lightness,
            green_red,
            blue_yellow,
        })
    }

    /// The nearest `Color::Rgb`, each channel clamped.
    #[must_use]
    pub fn to_color(self) -> Color {
        let lab = [self.lightness, self.green_red, self.blue_yellow];
        let cones = multiply(LAB_TO_CONES, lab).map(|root| root.powi(3));
        let [red, green, blue] = multiply(CONES_TO_RGB, cones).map(linear_to_channel);
        Color::Rgb(red, green, blue)
    }
}

/// `color` moved by `amount` of lightness: positive is lighter. Any color but
/// `Color::Rgb` is returned unchanged.
#[must_use]
pub fn shift_lightness(color: Color, amount: f64) -> Color {
    Oklab::from_color(color).map_or(color, |lab| {
        let lightness = (lab.lightness + amount).clamp(0.0, 1.0);
        Oklab { lightness, ..lab }.to_color()
    })
}

/// An sRGB channel as an amount of light, from 0.0 to 1.0.
pub(super) fn channel_to_linear(channel: u8) -> f64 {
    let encoded = f64::from(channel) / 255.0;
    if encoded <= 0.040_45 {
        encoded / 12.92
    } else {
        ((encoded + 0.055) / 1.055).powf(2.4)
    }
}

/// The channel nearest to an amount of light. Amounts no screen can show are
/// clamped.
fn linear_to_channel(linear: f64) -> u8 {
    let encoded = if linear <= 0.003_130_8 {
        linear * 12.92
    } else {
        linear.powf(1.0 / 2.4).mul_add(1.055, -0.055)
    };
    let target = encoded * 255.0;
    (0..u8::MAX)
        .find(|&channel| target < f64::from(channel) + 0.5)
        .unwrap_or(u8::MAX)
}

fn multiply(matrix: Matrix, vector: [f64; 3]) -> [f64; 3] {
    matrix.map(|row| {
        row.iter()
            .zip(vector)
            .map(|(weight, value)| weight * value)
            .sum()
    })
}
