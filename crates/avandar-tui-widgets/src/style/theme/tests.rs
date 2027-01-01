//! Tests for the four palettes, the choice between them, and the selection.

use ratatui::style::Modifier;

use super::*;

const PALETTES: [Palette; 4] = [
    Palette::Dark,
    Palette::Light,
    Palette::Unknown,
    Palette::NoColor,
];

const PLAIN: Style = Style::new();
const BOLD: Style = PLAIN.add_modifier(Modifier::BOLD);
const DIM: Style = PLAIN.add_modifier(Modifier::DIM);
const REVERSED: Style = PLAIN.add_modifier(Modifier::REVERSED);

/// The table of `docs/widgets.md`: dark, light, unknown, no color.
const EXPECTED: [(Role, [Style; 4]); 11] = [
    (
        Role::Heading,
        [
            BOLD.fg(Color::LightMagenta),
            BOLD.fg(Color::Magenta),
            BOLD.fg(Color::Magenta),
            BOLD,
        ],
    ),
    (
        Role::Accent,
        [
            PLAIN.fg(Color::LightCyan),
            PLAIN.fg(Color::Blue),
            PLAIN.fg(Color::Cyan),
            PLAIN,
        ],
    ),
    (Role::Value, [PLAIN.fg(Color::White), BOLD, BOLD, BOLD]),
    (Role::Selected, [REVERSED; 4]),
    (
        Role::Muted,
        [
            PLAIN.fg(Color::DarkGray),
            PLAIN.fg(Color::DarkGray),
            DIM,
            DIM,
        ],
    ),
    (
        Role::Faint,
        [DIM.fg(Color::DarkGray), DIM.fg(Color::DarkGray), DIM, DIM],
    ),
    (
        Role::Success,
        [
            PLAIN.fg(Color::LightGreen),
            PLAIN.fg(Color::Green),
            PLAIN.fg(Color::Green),
            PLAIN,
        ],
    ),
    (
        Role::Warning,
        [
            PLAIN.fg(Color::LightYellow),
            PLAIN.fg(Color::Yellow),
            PLAIN.fg(Color::Yellow),
            BOLD,
        ],
    ),
    (
        Role::Error,
        [
            PLAIN.fg(Color::LightRed),
            PLAIN.fg(Color::Red),
            PLAIN.fg(Color::Red),
            BOLD,
        ],
    ),
    (
        Role::Info,
        [
            PLAIN.fg(Color::LightBlue),
            PLAIN.fg(Color::Cyan),
            PLAIN.fg(Color::Cyan),
            PLAIN,
        ],
    ),
    (
        Role::Prompt,
        [
            BOLD.fg(Color::LightCyan),
            BOLD.fg(Color::Blue),
            BOLD.fg(Color::Cyan),
            BOLD,
        ],
    ),
];

#[test]
fn every_role_has_its_style_in_every_palette() {
    let roles: Vec<Role> = EXPECTED.iter().map(|(role, _)| *role).collect();
    assert_eq!(roles, Role::ALL);
    for (role, styles) in EXPECTED {
        for (palette, style) in PALETTES.into_iter().zip(styles) {
            let theme = Theme::from_palette(palette);
            assert_eq!(theme.palette(), palette);
            assert_eq!(theme.style(role), style, "{role:?} in {palette:?}");
        }
    }
}

#[test]
fn the_unknown_palette_reads_on_any_background() {
    let theme = Theme::from_palette(Palette::Unknown);
    let readable = [
        Color::Red,
        Color::Green,
        Color::Yellow,
        Color::Magenta,
        Color::Cyan,
    ];
    for role in Role::ALL {
        let style = theme.style(*role);
        assert_eq!(style.bg, None);
        assert!(style.fg.is_none_or(|color| readable.contains(&color)));
    }
}

#[test]
fn no_role_has_a_color_when_color_is_disabled() {
    for background in [
        None,
        Some(Color::Rgb(0, 0, 0)),
        Some(Color::Rgb(9, 99, 255)),
    ] {
        let theme = Theme::from_background(background, true);
        assert_eq!(theme, Theme::from_palette(Palette::NoColor));
        for role in Role::ALL {
            let style = theme.selected_over(theme.style(*role));
            assert_eq!((style.fg, style.bg), (None, None));
        }
    }
}

#[test]
fn a_background_without_channels_gives_the_unknown_palette() {
    for background in [None, Some(Color::Reset), Some(Color::Black)] {
        assert_eq!(
            Theme::from_background(background, false),
            Theme::from_palette(Palette::Unknown)
        );
    }
}

#[test]
fn the_choice_turns_at_a_luminance_of_0_179() {
    let palette_of =
        |gray| Theme::from_background(Some(Color::Rgb(gray, gray, gray)), false).palette();
    assert!(relative_luminance(0x75, 0x75, 0x75) < DARK_LUMINANCE_LIMIT);
    assert!(relative_luminance(0x76, 0x76, 0x76) > DARK_LUMINANCE_LIMIT);
    assert_eq!(palette_of(0x75), Palette::Dark);
    assert_eq!(palette_of(0x76), Palette::Light);
    assert_eq!(palette_of(0), Palette::Dark);
    assert_eq!(palette_of(255), Palette::Light);
}

#[test]
fn the_band_is_a_background_moved_toward_the_text() {
    let brightness = |color| {
        let Color::Rgb(red, green, blue) = color else {
            panic!("{color:?} has no channels");
        };
        u32::from(red) + u32::from(green) + u32::from(blue)
    };
    for (background, is_dark) in [
        (Color::Rgb(0, 0, 0), true),
        (Color::Rgb(0x28, 0x2C, 0x34), true),
        (Color::Rgb(0xFA, 0xFA, 0xFA), false),
        (Color::Rgb(255, 255, 255), false),
    ] {
        let theme = Theme::from_background(Some(background), false);
        let selected = theme.style(Role::Selected);
        let band = selected.bg.expect("a band");
        assert_eq!(selected, Style::new().bg(band));
        assert_eq!(brightness(band) > brightness(background), is_dark);
        assert_ne!(band, background);
    }
}

#[test]
fn the_band_is_one_step_from_the_background_or_at_the_dark_floor() {
    for (background, band) in [
        (Color::Rgb(0, 0, 0), Color::Rgb(34, 34, 34)),
        (Color::Rgb(0x28, 0x2C, 0x34), Color::Rgb(72, 76, 85)),
        (Color::Rgb(255, 255, 255), Color::Rgb(214, 214, 214)),
    ] {
        let theme = Theme::from_background(Some(background), false);
        assert_eq!(theme.style(Role::Selected).bg, Some(band));
    }
}

#[test]
fn near_black_bands_meet_contrast() {
    for index in 0_u16..343 {
        let [red, green, blue] =
            [index / 49, index / 7 % 7, index % 7].map(|value| u8::try_from(value).unwrap());
        let background = Color::Rgb(red, green, blue);
        let theme = Theme::from_background(Some(background), false);
        let Some(Color::Rgb(band_red, band_green, band_blue)) = theme.style(Role::Selected).bg
        else {
            panic!("expected an RGB selection");
        };
        let ratio = (relative_luminance(band_red, band_green, band_blue) + 0.05)
            / (relative_luminance(red, green, blue) + 0.05);
        // The style spec asks more of pure black (index 0) than of the other
        // near-black backgrounds.
        let minimum = if index == 0 { 1.30 } else { 1.25 };
        assert!(ratio >= minimum, "{background:?} gave {ratio}");
    }
}

#[test]
fn a_selected_row_keeps_its_text_color() {
    let base = Style::new()
        .fg(Color::LightRed)
        .add_modifier(Modifier::BOLD);
    let band_theme = Theme::from_background(Some(Color::Rgb(0, 0, 0)), false);
    let on_band = band_theme.selected_over(base);
    assert_eq!(on_band.fg, base.fg);
    assert_eq!(on_band.bg, band_theme.style(Role::Selected).bg);
    assert_eq!(on_band.add_modifier, Modifier::BOLD);

    let reversed = Theme::from_palette(Palette::Dark).selected_over(base);
    assert_eq!(reversed, base.add_modifier(Modifier::REVERSED));
}

#[test]
fn a_replaced_role_is_the_only_one_that_changes() {
    let own = Style::new().fg(Color::White).add_modifier(Modifier::BOLD);
    for palette in PALETTES {
        let plain = Theme::from_palette(palette);
        let changed = plain.with_role(Role::Selected, own);
        for role in Role::ALL {
            let expected = if *role == Role::Selected {
                own
            } else {
                plain.style(*role)
            };
            assert_eq!(changed.style(*role), expected);
        }
        let row = Style::new().fg(Color::Green);
        assert_eq!(changed.selected_over(row), own);
    }
}

#[test]
fn a_paint_is_a_role_or_the_apps_own_style() {
    let theme = Theme::from_palette(Palette::Light);
    let own = Style::new().fg(Color::Indexed(208));
    assert_eq!(
        Paint::from(Role::Error).to_style(&theme),
        theme.style(Role::Error)
    );
    assert_eq!(Paint::from(own).to_style(&theme), own);
}
