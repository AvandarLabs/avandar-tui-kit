//! An app with a look of its own keeps it when the terminal answers late, in
//! the palette it was made for and in no other.

mod support {
    pub mod themes;
}

use std::collections::HashSet;

use avandar_tui_widgets::style::theme::Paint;
use avandar_tui_widgets::{Palette, Role, Theme};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;

use support::themes::{ANSWERS, create_app_theme};

/// The look the app asked for, or the shared one.
const fn expected_style(plain: &Theme, role: Role) -> Style {
    let bold = Style::new().add_modifier(Modifier::BOLD);
    match (plain.palette(), role) {
        (Palette::Dark, Role::Selected) => bold.fg(Color::White),
        (Palette::Dark, Role::Warning) => bold.fg(Color::LightYellow),
        _ => plain.style(role),
    }
}

/// One letter in each way a part can use a role.
fn create_role_line(theme: &Theme, role: Role) -> Line<'static> {
    let style = theme.style(role);
    Line::from(vec![
        Span::styled("s", style),
        Span::styled("p", Paint::from(role).to_style(theme)),
        Span::styled("o", theme.selected_over(style)),
        Span::styled("a", Paint::from(style).to_style(theme)),
    ])
}

#[test]
fn every_role_keeps_its_look_through_every_answer() {
    let mut palettes = HashSet::new();
    for (background, is_color_disabled, palette) in ANSWERS {
        let theme = create_app_theme(background, is_color_disabled);
        let plain = Theme::from_background(background, is_color_disabled);
        assert_eq!(theme.palette(), palette);
        palettes.insert(palette);
        for &role in Role::ALL {
            let style = expected_style(&plain, role);
            let selected = style.patch(expected_style(&plain, Role::Selected));
            let line = create_role_line(&theme, role);
            let styles: Vec<Style> = line.iter().map(|span| span.style).collect();
            assert_eq!(styles, [style, style, selected, style], "{role:?}");
            assert_cells_have_styles(line, &styles);
        }
    }
    assert_eq!(palettes.len(), 4);
}

/// Draws `line` and compares each cell with the style of its letter.
fn assert_cells_have_styles(line: Line<'_>, styles: &[Style]) {
    let area = Rect::new(0, 0, 4, 1);
    let mut buffer = Buffer::empty(area);
    line.render(area, &mut buffer);
    for (cell, style) in buffer.content().iter().zip(styles) {
        assert_eq!(cell.fg, style.fg.unwrap_or(Color::Reset));
        assert_eq!(cell.bg, style.bg.unwrap_or(Color::Reset));
        assert_eq!(cell.modifier, style.add_modifier);
    }
}
