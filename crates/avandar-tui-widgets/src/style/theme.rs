//! Semantic roles and the theme that gives each of them a style.
//!
//! Parts ask for a [`Role`] and never name a color. The app makes one
//! [`Theme`] from what the terminal says about its background, and makes
//! another when a late answer arrives.
//!
//! ```
//! use avandar_tui_widgets::{Palette, Role, Theme};
//! use ratatui::style::Color;
//!
//! // Nothing is known yet, so the palette reads on any background.
//! let mut theme = Theme::from_background(None, false);
//! assert_eq!(theme.palette(), Palette::Unknown);
//!
//! // The terminal answered.
//! theme = Theme::from_background(Some(Color::Rgb(0x28, 0x2C, 0x34)), false);
//! assert_eq!(theme.palette(), Palette::Dark);
//! assert_eq!(theme.style(Role::Success).fg, Some(Color::LightGreen));
//! ```

use ratatui::style::{Color, Style};

use super::oklab::{Oklab, channel_to_linear, shift_lightness};
use super::palette::{RoleStyles, role_styles_from_palette};

#[cfg(test)]
mod tests;

/// Backgrounds with a relative luminance below this are dark: black and white
/// text read equally well on it.
const DARK_LUMINANCE_LIMIT: f64 = 0.179;

/// The step from the background to the band behind a selected row, in Oklab
/// lightness. [`DARK_BAND_LIGHTNESS_FLOOR`] can put a dark band further away.
const BAND_LIGHTNESS_STEP: f64 = 0.125;

/// The least Oklab lightness of a band on a dark background. A fixed step from
/// black cannot be seen.
const DARK_BAND_LIGHTNESS_FLOOR: f64 = 0.25;

/// What a piece of text is for. The theme decides how it looks.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    /// A section title.
    Heading,
    /// A key, a command name, a label, the focused border.
    Accent,
    /// Text that carries the answer.
    Value,
    /// The selected row, selected text.
    Selected,
    /// Secondary text, an unfocused border.
    Muted,
    /// Text meant to recede further than muted.
    Faint,
    /// Something went well.
    Success,
    /// Something needs attention.
    Warning,
    /// Something failed.
    Error,
    /// A neutral notice.
    Info,
    /// A question waiting on an answer.
    Prompt,
}

impl Role {
    /// Every role, in the order above.
    pub const ALL: &'static [Self] = &[
        Self::Heading,
        Self::Accent,
        Self::Value,
        Self::Selected,
        Self::Muted,
        Self::Faint,
        Self::Success,
        Self::Warning,
        Self::Error,
        Self::Info,
        Self::Prompt,
    ];
}

/// Which set of colors a theme uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Palette {
    /// For a dark background.
    Dark,
    /// For a light background.
    Light,
    /// The terminal did not say what its background is.
    Unknown,
    /// Modifiers only.
    NoColor,
}

/// A style for every role.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    palette: Palette,
    styles: RoleStyles,
}

impl Theme {
    /// A theme for a palette the app chose itself. Selected rows are
    /// reversed, since no background color is known.
    #[must_use]
    pub const fn from_palette(palette: Palette) -> Self {
        Self {
            palette,
            styles: role_styles_from_palette(palette),
        }
    }

    /// The theme for what the terminal answered. `None`, or a color that is
    /// not `Color::Rgb`, gives the unknown palette. `is_color_disabled` wins
    /// over any color.
    #[must_use]
    pub fn from_background(background: Option<Color>, is_color_disabled: bool) -> Self {
        if is_color_disabled {
            return Self::from_palette(Palette::NoColor);
        }
        let Some(color @ Color::Rgb(red, green, blue)) = background else {
            return Self::from_palette(Palette::Unknown);
        };
        let (palette, step) = if relative_luminance(red, green, blue) < DARK_LUMINANCE_LIMIT {
            (Palette::Dark, BAND_LIGHTNESS_STEP)
        } else {
            (Palette::Light, -BAND_LIGHTNESS_STEP)
        };
        let band_color = if palette == Palette::Dark {
            Oklab::from_color(color).map_or(color, |lab| {
                let lightness = (lab.lightness + step).clamp(DARK_BAND_LIGHTNESS_FLOOR, 1.0);
                Oklab { lightness, ..lab }.to_color()
            })
        } else {
            shift_lightness(color, step)
        };
        let band = Style::new().bg(band_color);
        Self::from_palette(palette).with_role(Role::Selected, band)
    }

    /// The palette the theme was made with.
    #[must_use]
    pub const fn palette(&self) -> Palette {
        self.palette
    }

    /// How text of this role looks.
    #[must_use]
    pub const fn style(&self, role: Role) -> Style {
        self.styles[role as usize]
    }

    /// `base` as it looks on a selected row, keeping its own text color
    /// unless the app gave `Role::Selected` one.
    #[must_use]
    pub fn selected_over(&self, base: Style) -> Style {
        base.patch(self.style(Role::Selected))
    }

    /// This theme with one role drawn differently. Every theme starts without
    /// such changes, so an app makes them again with each theme it builds.
    #[must_use]
    pub const fn with_role(mut self, role: Role, style: Style) -> Self {
        self.styles[role as usize] = style;
        self
    }
}

/// Where a piece of a part gets its style: a role of the theme, or a style
/// the app made, for apps with roles of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paint {
    /// The theme's style for this role.
    Role(Role),
    /// This style, whatever the theme is.
    Style(Style),
}

impl Paint {
    /// The style to draw with.
    #[must_use]
    pub const fn to_style(self, theme: &Theme) -> Style {
        match self {
            Self::Role(role) => theme.style(role),
            Self::Style(style) => style,
        }
    }
}

impl From<Role> for Paint {
    fn from(role: Role) -> Self {
        Self::Role(role)
    }
}

impl From<Style> for Paint {
    fn from(style: Style) -> Self {
        Self::Style(style)
    }
}

/// The relative luminance WCAG defines, from 0.0 to 1.0.
fn relative_luminance(red: u8, green: u8, blue: u8) -> f64 {
    let weights = [0.2126, 0.7152, 0.0722];
    [red, green, blue]
        .map(channel_to_linear)
        .iter()
        .zip(weights)
        .map(|(light, weight)| light * weight)
        .sum()
}
