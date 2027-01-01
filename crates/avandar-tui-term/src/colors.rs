//! Whether the terminal is dark or light, from its own answer.
//!
//! A terminal answers a background query with bytes that crossterm reads as
//! typed keys. [`InputReader`](crate::input::InputReader) asks and catches the
//! answer. An app with its own event loop writes the query with
//! [`write_background_query`] and passes its events through a
//! [`BackgroundListener`].
//!
//! ```no_run
//! use avandar_tui_term::colors::BackgroundSettings;
//! use avandar_tui_term::input::InputReader;
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! // Raw mode is on, and nothing is drawn yet.
//! let mut reader = InputReader::new();
//! let background =
//!     reader.request_background(&mut std::io::stdout(), &BackgroundSettings::default())?;
//! // `None` is an app's palette for an unknown terminal.
//! let is_dark = background.map(|color| color.is_dark());
//! # Ok(())
//! # }
//! ```

use std::io::Write;
use std::time::Duration;

use ratatui::style::Color;

use crate::error::TermError;

mod listener;
mod reply;
#[cfg(test)]
mod tests;

pub use listener::BackgroundListener;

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

/// How long to wait for the answer to a background query.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct BackgroundSettings {
    /// How long `request_background` waits. 200 ms.
    pub wait: Duration,
    /// How long after the query an answer is still recognized. 2 s.
    pub listen_window: Duration,
    /// How long keys that might start an answer are held. 50 ms.
    pub max_hold: Duration,
}

impl Default for BackgroundSettings {
    fn default() -> Self {
        Self {
            wait: Duration::from_millis(200),
            listen_window: Duration::from_secs(2),
            max_hold: Duration::from_millis(50),
        }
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
