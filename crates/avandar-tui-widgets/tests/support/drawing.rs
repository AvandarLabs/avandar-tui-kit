//! What every part that draws lines is held to.

use avandar_tui_widgets::style::width::cell_width;
use avandar_tui_widgets::{Palette, Theme};
use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::{Rect, Size};
use ratatui::text::Line;
use ratatui::widgets::Widget;

use super::themes::{ANSWERS, create_app_theme};

/// Calls `check` for every size from 0 by 0 to 40 by 12, and for a few sizes
/// with every theme.
pub fn for_each_theme_and_size(mut check: impl FnMut(&Theme, Size)) {
    let themes = create_themes();
    for width in 0..=40 {
        for height in 0..=12 {
            check(&themes[0], Size::new(width, height));
        }
    }
    for theme in &themes {
        for (width, height) in [(0, 0), (1, 1), (7, 9), (23, 2), (40, 12)] {
            check(theme, Size::new(width, height));
        }
    }
}

/// The plain theme of every palette, and the ones of an app with a look of its
/// own.
fn create_themes() -> Vec<Theme> {
    let plain = [
        Palette::Dark,
        Palette::Light,
        Palette::Unknown,
        Palette::NoColor,
    ];
    let app_themes = ANSWERS
        .map(|(background, is_color_disabled, _)| create_app_theme(background, is_color_disabled));
    let plain = plain.map(Theme::from_palette);
    plain.into_iter().chain(app_themes).collect()
}

/// Checks that no line is wider than `size`, and that `widget` draws the first
/// rows of `lines`, cell by cell, and touches nothing outside its area.
pub fn assert_draws_lines(widget: impl Widget, lines: &[Line<'_>], size: Size) {
    let area = Rect::new(2, 1, size.width, size.height);
    let screen = Rect::new(0, 0, size.width + 4, size.height + 2);
    let mut expected = Buffer::filled(screen, Cell::new("~"));
    for line in lines {
        let text: String = line.spans.iter().map(|span| &*span.content).collect();
        assert!(
            cell_width(&text) <= usize::from(size.width),
            "{line:?} is wider than {size}"
        );
    }
    for (row, line) in area.rows().zip(lines) {
        assert_eq!(line.alignment, None, "{line:?}");
        // Not `Line::render`, which measures a span as one string.
        if !line.spans.is_empty() {
            expected.set_style(row, line.style);
            expected.set_line(row.x, row.y, line, row.width);
        }
    }
    let mut drawn = Buffer::filled(screen, Cell::new("~"));
    widget.render(area, &mut drawn);
    assert_eq!(drawn, expected);
}
