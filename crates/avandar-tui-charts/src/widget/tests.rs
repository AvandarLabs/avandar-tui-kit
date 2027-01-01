//! Column placement across styled spans.

use super::*;

#[test]
fn chart_cells_follow_graphemes() {
    use ratatui::style::{Color, Stylize};
    for line in [
        Line::from(vec!["\u{0644}\u{0627}".red(), "X".blue()]),
        Line::from(vec!["\u{0644}".red(), "\u{0627}".red(), "X".blue()]),
    ] {
        let area = Rect::new(0, 0, 3, 1);
        let mut buffer = Buffer::empty(area);
        draw_lines(&[line], area, &mut buffer);
        for (column, symbol) in [(0, "\u{0644}"), (1, "\u{0627}"), (2, "X")] {
            assert_eq!(buffer[(column, 0)].symbol(), symbol);
            let expected = if column == 2 { Color::Blue } else { Color::Red };
            assert_eq!(buffer[(column, 0)].fg, expected);
        }
    }
}
