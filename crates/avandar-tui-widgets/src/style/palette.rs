//! The style of every role in the four palettes. Data only: `theme` decides
//! which palette is used.

use ratatui::style::{Color, Modifier, Style};

use super::theme::Palette;

/// One style per role, in the order of `Role::ALL`.
pub(super) type RoleStyles = [Style; 11];

const PLAIN: Style = Style::new();
const BOLD: Style = PLAIN.add_modifier(Modifier::BOLD);
const DIM: Style = PLAIN.add_modifier(Modifier::DIM);
const REVERSED: Style = PLAIN.add_modifier(Modifier::REVERSED);

const DARK: RoleStyles = [
    BOLD.fg(Color::LightMagenta),
    PLAIN.fg(Color::LightCyan),
    PLAIN.fg(Color::White),
    REVERSED,
    PLAIN.fg(Color::DarkGray),
    DIM.fg(Color::DarkGray),
    PLAIN.fg(Color::LightGreen),
    PLAIN.fg(Color::LightYellow),
    PLAIN.fg(Color::LightRed),
    PLAIN.fg(Color::LightBlue),
    BOLD.fg(Color::LightCyan),
];

const LIGHT: RoleStyles = [
    BOLD.fg(Color::Magenta),
    PLAIN.fg(Color::Blue),
    BOLD,
    REVERSED,
    PLAIN.fg(Color::DarkGray),
    DIM.fg(Color::DarkGray),
    PLAIN.fg(Color::Green),
    PLAIN.fg(Color::Yellow),
    PLAIN.fg(Color::Red),
    PLAIN.fg(Color::Cyan),
    BOLD.fg(Color::Blue),
];

/// Reads on a dark and on a light background, so it has no black, no white, no
/// bright color and no blue.
const UNKNOWN: RoleStyles = [
    BOLD.fg(Color::Magenta),
    PLAIN.fg(Color::Cyan),
    BOLD,
    REVERSED,
    DIM,
    DIM,
    PLAIN.fg(Color::Green),
    PLAIN.fg(Color::Yellow),
    PLAIN.fg(Color::Red),
    PLAIN.fg(Color::Cyan),
    BOLD.fg(Color::Cyan),
];

const NO_COLOR: RoleStyles = [
    BOLD, PLAIN, BOLD, REVERSED, DIM, DIM, PLAIN, BOLD, BOLD, PLAIN, BOLD,
];

/// The styles of `palette`, without the selection band that
/// `Theme::from_background` adds.
pub(super) const fn role_styles_from_palette(palette: Palette) -> RoleStyles {
    match palette {
        Palette::Dark => DARK,
        Palette::Light => LIGHT,
        Palette::Unknown => UNKNOWN,
        Palette::NoColor => NO_COLOR,
    }
}
