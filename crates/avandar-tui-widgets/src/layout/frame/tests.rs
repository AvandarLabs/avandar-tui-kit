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
    let panel = Panel::new("\u{6F22}\u{5B57}\u{1F44D}\u{1F3FD} long").with_hint("");
    let top_row = |width| drawn_rows(&draw_panel(&panel, width, &theme))[0].clone();
    // The second cell of a wide character is a cell without text of its own.
    assert_eq!(top_row(9).replace(' ', ""), "┌\u{6F22}\u{5B57}…┐");
    assert_eq!(top_row(5), "┌ … ┐");
    assert_eq!(top_row(4), "┌──┐");
    assert_eq!(top_row(2), "┌┐");
}

#[test]
fn the_border_does_not_shine_through_the_title() {
    let theme = Theme::from_palette(Palette::Unknown)
        .with_role(Role::Muted, Style::new().fg(Color::Blue).dim())
        .with_role(Role::Heading, Style::new().bold());
    let buffer = draw_panel(&Panel::new("Menu"), 14, &theme);
    let title = &buffer[(2, 0)];
    assert_eq!((title.fg, title.modifier), (Color::Reset, Modifier::BOLD));
    let border = &buffer[(12, 0)];
    assert_eq!((border.fg, border.modifier), (Color::Blue, Modifier::DIM));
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
