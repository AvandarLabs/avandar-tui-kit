//! Whether the terminal is dark or light, from its own answer.

use std::io::Write;

use ratatui::style::Color;

use crate::error::TermError;

#[cfg(test)]
mod tests;

/// Black text reads as well as white text on a background of this luminance.
const DARK_LUMINANCE: f64 = 0.179;

/// `OSC 11 ; ?`, ended with BEL.
pub const BACKGROUND_QUERY: &[u8] = b"\x1b]11;?\x07";

/// The background color of a terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BackgroundColor {
    /// 0 to 255.
    pub red: u8,
    /// 0 to 255.
    pub green: u8,
    /// 0 to 255.
    pub blue: u8,
}

impl BackgroundColor {
    /// WCAG relative luminance, 0.0 to 1.0.
    #[must_use]
    pub fn luminance(self) -> f64 {
        0.2126_f64.mul_add(
            channel_to_linear(self.red),
            0.7152_f64.mul_add(
                channel_to_linear(self.green),
                0.0722 * channel_to_linear(self.blue),
            ),
        )
    }

    /// Whether the luminance is below 0.179.
    #[must_use]
    pub fn is_dark(self) -> bool {
        self.luminance() < DARK_LUMINANCE
    }
}

fn channel_to_linear(channel: u8) -> f64 {
    let share = f64::from(channel) / 255.0;
    if share <= 0.040_45 {
        share / 12.92
    } else {
        ((share + 0.055) / 1.055).powf(2.4)
    }
}

impl From<BackgroundColor> for Color {
    fn from(color: BackgroundColor) -> Self {
        Self::Rgb(color.red, color.green, color.blue)
    }
}

/// Writes the query and flushes.
///
/// # Errors
///
/// [`TermError::Write`] when writing fails.
pub fn write_background_query(writer: &mut impl Write) -> Result<(), TermError> {
    writer
        .write_all(BACKGROUND_QUERY)
        .and_then(|()| writer.flush())
        .map_err(|source| TermError::Write { source })
}
