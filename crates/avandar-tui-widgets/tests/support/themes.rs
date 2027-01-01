//! The themes of an invented app that keeps a look of its own.

use avandar_tui_widgets::{Palette, Role, Theme};
use ratatui::style::{Color, Modifier, Style};

/// What a terminal may answer, whether color is disabled, and the palette that
/// follows.
pub const ANSWERS: [(Option<Color>, bool, Palette); 4] = [
    (None, false, Palette::Unknown),
    (Some(Color::Rgb(0x28, 0x2C, 0x34)), false, Palette::Dark),
    (Some(Color::Rgb(0xFA, 0xFA, 0xFA)), false, Palette::Light),
    (Some(Color::Rgb(0x28, 0x2C, 0x34)), true, Palette::NoColor),
];

/// The only place this app makes a theme: at start, and again when the
/// terminal answers later.
pub fn create_app_theme(background: Option<Color>, is_color_disabled: bool) -> Theme {
    let theme = Theme::from_background(background, is_color_disabled);
    if theme.palette() != Palette::Dark {
        return theme;
    }
    let bold = Style::new().add_modifier(Modifier::BOLD);
    theme
        .with_role(Role::Selected, bold.fg(Color::White))
        .with_role(Role::Warning, bold.fg(Color::LightYellow))
}
