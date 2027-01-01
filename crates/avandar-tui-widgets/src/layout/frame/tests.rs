//! Tests for the parts of a frame, and for the border of a panel.

use ratatui::buffer::{Buffer, Cell};
use ratatui::style::Modifier;
use ratatui::widgets::Widget;

use super::*;
use crate::style::Palette;
use crate::style::glyph::find_unmeasured_glyph;

const fn rows(height: u16) -> Rect {
    Rect::new(3, 5, 20, height)
}

fn frame_heights(height: u16) -> (u16, u16, u16) {
    let areas = split_frame(rows(height), 2, 1, 3);
    (areas.header.height, areas.body.height, areas.footer.height)
}

#[test]
fn a_short_frame_gives_up_the_footer_then_the_header_then_the_body() {
    assert_eq!(frame_heights(10), (2, 7, 1));
    assert_eq!(frame_heights(6), (2, 3, 1));
    assert_eq!(frame_heights(5), (2, 3, 0));
    assert_eq!(frame_heights(4), (1, 3, 0));
    assert_eq!(frame_heights(3), (0, 3, 0));
    assert_eq!(frame_heights(1), (0, 1, 0));
    assert_eq!(frame_heights(0), (0, 0, 0));
}

#[test]
fn the_parts_of_a_frame_follow_each_other() {
    for height in 0..12 {
        for min_body_rows in 0..6 {
            let area = rows(height);
            let areas = split_frame(area, 2, 3, min_body_rows);
            assert_eq!(areas.header.top(), area.top());
            assert_eq!(areas.header.bottom(), areas.body.top());
            assert_eq!(areas.body.bottom(), areas.footer.top());
            assert_eq!(areas.footer.bottom(), area.bottom());
        }
    }
}

#[test]
fn a_drawer_is_as_tall_as_it_wants_while_there_are_rows_to_give() {
    let drawer_heights: Vec<u16> = (0..=8)
        .map(|height| split_drawer(rows(height), 4, 3).drawer.height)
        .collect();
    assert_eq!(drawer_heights, [0, 0, 0, 0, 1, 2, 3, 4, 4]);

    let areas = split_drawer(rows(8), 4, 3);
    assert_eq!(areas.main, Rect::new(3, 5, 20, 4));
    assert_eq!(areas.drawer, Rect::new(3, 9, 20, 4));
}

#[test]
fn columns_are_equal_and_end_at_the_edge() {
    let area = Rect::new(3, 5, 81, 4);
    let (left, right) = split_columns(area, 80, 2);
    assert_eq!(left, Rect::new(3, 5, 39, 4));
    assert_eq!(right, Some(Rect::new(45, 5, 39, 4)));
}

#[test]
fn an_area_too_narrow_for_two_columns_is_one() {
    let area = Rect::new(3, 5, 79, 4);
    assert_eq!(split_columns(area, 80, 2), (area, None));
    for width in 0..4 {
        let area = Rect::new(3, 5, width, 4);
        assert_eq!(split_columns(area, 0, 2), (area, None));
    }
}

fn draw_panel(panel: &Panel, width: u16, theme: &Theme) -> Buffer {
    let area = Rect::new(0, 0, width, 3);
    let mut buffer = Buffer::empty(area);
    panel.to_block(width, theme).render(area, &mut buffer);
    buffer
}

fn drawn_rows(buffer: &Buffer) -> Vec<String> {
    let width = usize::from(buffer.area.width);
    let symbols: Vec<&str> = buffer.content().iter().map(Cell::symbol).collect();
    symbols.chunks(width).map(<[&str]>::concat).collect()
}

#[test]
fn the_focus_changes_the_weight_of_the_border_and_not_only_its_color() {
    let theme = Theme::from_palette(Palette::NoColor);
    let panel = Panel::new("Menu").with_hint("Alt+Left");
    assert_eq!(
        drawn_rows(&draw_panel(&panel, 14, &theme)),
        ["┌ Menu ──────┐", "│            │", "└ Alt+Left ──┘"]
    );
    assert_eq!(
        drawn_rows(&draw_panel(&panel.with_focus(true), 14, &theme)),
        ["┏ Menu ━━━━━━┓", "┃            ┃", "┗ Alt+Left ━━┛"]
    );
}

#[test]
fn title_and_hint_are_cut_to_the_border() {
    let theme = Theme::from_palette(Palette::NoColor);
    let panel = Panel::new("\u{6F22}\u{5B57}\u{1F44D}\u{1F3FD} long").with_hint("Alt+Left");
    let top_row = |width| drawn_rows(&draw_panel(&panel, width, &theme))[0].clone();
    let bottom_row = |width| drawn_rows(&draw_panel(&panel, width, &theme))[2].clone();
    // The second cell of a wide character is a cell without text of its own.
    assert_eq!(top_row(9).replace(' ', ""), "┌\u{6F22}\u{5B57}…┐");
    assert_eq!(top_row(5), "┌ … ┐");
    assert_eq!(top_row(4), "┌──┐");
    assert_eq!(top_row(2), "┌┐");
    assert_eq!(bottom_row(9), "└ Alt+… ┘");
    assert_eq!(bottom_row(5), "└ … ┘");
    assert_eq!(bottom_row(4), "└──┘");
    assert_eq!(bottom_row(2), "└┘");
}

#[test]
fn the_border_does_not_shine_through_the_title() {
    let border_style = Style::new().fg(Color::Blue).bg(Color::Red).dim();
    let own_style = Style::new().bg(Color::Green).bold();
    for (is_focused, border_role) in [(false, Role::Muted), (true, Role::Accent)] {
        for (title_style, title_bg) in [
            (Style::new().bold(), Color::Reset),
            (own_style, Color::Green),
        ] {
            let theme = Theme::from_palette(Palette::Unknown)
                .with_role(Role::Muted, Style::new())
                .with_role(border_role, border_style)
                .with_role(Role::Heading, title_style);
            let panel = Panel::new("Menu").with_focus(is_focused);
            let buffer = draw_panel(&panel, 14, &theme);
            let title = &buffer[(2, 0)];
            assert_eq!((title.fg, title.bg), (Color::Reset, title_bg));
            assert_eq!(title.modifier, Modifier::BOLD);
            let border = &buffer[(12, 0)];
            assert_eq!((border.fg, border.bg), (Color::Blue, Color::Red));
            assert_eq!(border.modifier, Modifier::DIM);
        }
        // The hint is `Muted`, which is also the border without the focus.
        if is_focused {
            let theme = Theme::from_palette(Palette::Unknown)
                .with_role(border_role, border_style)
                .with_role(Role::Muted, own_style);
            let panel = Panel::new("").with_hint("Esc").with_focus(true);
            assert_eq!(draw_panel(&panel, 14, &theme)[(2, 2)].bg, Color::Green);
            let theme = theme.with_role(Role::Muted, Style::new());
            let hint_bg = draw_panel(&panel, 14, &theme)[(2, 2)].bg;
            assert_eq!(hint_bg, Color::Reset);
        }
    }
}

#[test]
fn the_focus_picks_the_role_of_the_border_and_the_hint_stays_muted() {
    let theme = Theme::from_palette(Palette::Dark);
    for (is_focused, role) in [(true, Role::Accent), (false, Role::Muted)] {
        let panel = Panel::new("Menu")
            .with_hint("Alt+Left")
            .with_focus(is_focused);
        let buffer = draw_panel(&panel, 14, &theme);
        let border = theme.style(role);
        assert_eq!(Some(buffer[(0, 0)].fg), border.fg);
        let hint = &buffer[(2, 2)];
        let muted = theme.style(Role::Muted);
        assert_eq!(Some(hint.fg), muted.fg);
        assert_eq!(hint.modifier, muted.add_modifier);
    }
}

#[test]
fn an_area_of_the_least_width_has_two_columns() {
    let area = Rect::new(3, 5, 80, 4);
    let (left, right) = split_columns(area, 80, 2);
    assert_eq!(left, Rect::new(3, 5, 39, 4));
    assert_eq!(right, Some(Rect::new(44, 5, 39, 4)));
}

#[test]
fn borders_are_drawn_with_measured_glyphs() {
    let theme = Theme::from_palette(Palette::NoColor);
    for is_focused in [false, true] {
        let panel = Panel::new("a long title").with_focus(is_focused);
        for row in drawn_rows(&draw_panel(&panel, 8, &theme)) {
            assert_eq!(find_unmeasured_glyph(&row), None, "{row}");
        }
    }
}

/// The border of a panel without texts, with each cut text placed over it
/// cluster by cluster between its two spaces.
fn draw_expected_panel(text: &str, width: u16, is_focused: bool, theme: &Theme) -> Buffer {
    let bare = Panel::new("").with_focus(is_focused);
    let mut buffer = draw_panel(&bare, width, theme);
    let cut = truncate_to_width(text, usize::from(width.saturating_sub(4)));
    if cut.is_empty() {
        return buffer;
    }
    let border_role = if is_focused {
        Role::Accent
    } else {
        Role::Muted
    };
    let border_style = theme.style(border_role);
    assert_eq!(border_style.bg, None);
    let clean = Style::new()
        .fg(Color::Reset)
        .remove_modifier(border_style.add_modifier);
    for (y, role) in [(0, Role::Heading), (2, Role::Muted)] {
        let span = Span::styled(format!(" {cut} "), clean.patch(theme.style(role)));
        buffer.set_span(1, y, &span, width - 2);
    }
    buffer
}

#[test]
fn title_and_hint_are_drawn_cluster_by_cluster() {
    let theme = Theme::from_palette(Palette::Dark);
    let texts = [
        "Menu",
        "\u{6F22}\u{5B57}X",
        "\u{644}\u{627}\u{644}\u{627}X",
        "\u{627}\u{644}\u{633}\u{644}\u{627}\u{645} \u{644}\u{627} \u{644}\u{627} END",
        "\u{FF76}\u{FF9E}X",
        "\u{FF76}\u{FF9E}\u{644}\u{627}X",
        "\u{644}\u{627}\u{FF76}\u{FF9E}X",
    ];
    for text in texts {
        for is_focused in [false, true] {
            let panel = Panel::new(text).with_hint(text).with_focus(is_focused);
            for width in 2..=40 {
                assert_eq!(
                    draw_panel(&panel, width, &theme),
                    draw_expected_panel(text, width, is_focused, &theme),
                    "{text:?} at width {width}, focused: {is_focused}"
                );
            }
        }
    }
    let panel = Panel::new("\u{644}\u{627}\u{644}\u{627}X");
    assert_eq!(
        drawn_rows(&draw_panel(&panel, 14, &theme))[0],
        "┌ \u{644}\u{627}\u{644}\u{627}X ─────┐"
    );
}
