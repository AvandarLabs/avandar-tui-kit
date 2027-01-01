//! Tests for drawing lines and joining spans.

use ratatui::style::Stylize;

use super::*;

#[test]
fn layout_cells_follow_graphemes() {
    use ratatui::style::Color;
    for line in [
        Line::from(vec!["\u{0644}\u{0627}".red(), "X".blue()]),
        Line::from(vec!["\u{0644}".red(), "\u{0627}".red(), "X".blue()]),
    ] {
        let area = Rect::new(0, 0, 3, 1);
        let mut buffer = Buffer::empty(area);
        LinesWidget(|_| vec![line]).render(area, &mut buffer);
        for (column, symbol) in [(0, "\u{0644}"), (1, "\u{0627}"), (2, "X")] {
            assert_eq!(buffer[(column, 0)].symbol(), symbol);
            let expected = if column == 2 { Color::Blue } else { Color::Red };
            assert_eq!(buffer[(column, 0)].fg, expected);
        }
    }
}

#[test]
fn a_widget_draws_one_line_per_row_and_stops_at_its_area() {
    let mut buffer = Buffer::filled(Rect::new(0, 0, 4, 3), ratatui::buffer::Cell::new("."));
    let widget = LinesWidget(|size: Size| {
        assert_eq!(size, Size::new(2, 2));
        vec![Line::from("ab"), Line::from("cd"), Line::from("ef")]
    });
    widget.render(Rect::new(1, 1, 2, 2), &mut buffer);
    assert_eq!(buffer, Buffer::with_lines(["....", ".ab.", ".cd."]));
}

#[test]
fn an_area_outside_the_buffer_draws_what_fits() {
    let mut buffer = Buffer::empty(Rect::new(0, 0, 2, 1));
    let widget = LinesWidget(|size: Size| vec![Line::from("x".repeat(size.width.into())); 9]);
    widget.render(Rect::new(1, 0, 50, 50), &mut buffer);
    assert_eq!(buffer, Buffer::with_lines([" x"]));
}

#[test]
fn neighbors_with_equal_styles_are_one_span() {
    let mut spans = Vec::new();
    for (text, style) in [
        ("a", Style::new().bold()),
        ("", Style::new().red()),
        ("b", Style::new().bold()),
        ("c", Style::new()),
    ] {
        push_text(&mut spans, text, style);
    }
    assert_eq!(spans, ["ab".bold(), "c".into()]);
}

#[test]
fn the_style_of_a_line_fills_its_row() {
    let area = Rect::new(0, 0, 4, 1);
    let mut buffer = Buffer::empty(area);
    LinesWidget(|_| vec![Line::from("a").on_red()]).render(area, &mut buffer);
    let mut expected = Buffer::with_lines(["a   "]);
    expected.set_style(area, Style::new().on_red());
    assert_eq!(buffer, expected);
}

#[test]
fn a_line_without_spans_leaves_its_row_alone() {
    let area = Rect::new(0, 0, 4, 1);
    let mut buffer = Buffer::filled(area, ratatui::buffer::Cell::new("."));
    LinesWidget(|_| vec![Line::default().on_red()]).render(area, &mut buffer);
    assert_eq!(buffer, Buffer::with_lines(["...."]));
}
