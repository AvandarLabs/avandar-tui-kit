//! Rows of clusters that rewriting or leaving out brings together.

use ratatui::style::Stylize;

use super::*;
use crate::style::testing::tag_text;

const FLAG_TEXT: &str = "\u{1F1FA}\u{200B}\u{1F1F8}\u{1F1E8}x";
const FLAG: &str = "\u{1F1FA}\u{1F1F8}";

fn flag_lines() -> [Line<'static>; 2] {
    [
        Line::from(FLAG_TEXT),
        Line::from(vec![FLAG_TEXT[..7].red(), FLAG_TEXT[7..].blue()]),
    ]
}

#[test]
fn drawn_flag_owns_one_range() {
    for line in flag_lines() {
        let rows = wrap_line_to_rows(&line, 4);
        let row = &rows[0];
        assert_eq!(row.source_at(0), 0..11);
        assert_eq!(row.source_at(1), 0..11);
        assert_eq!(row.column_of(7), 0);
        assert_eq!(row.source_at(2), 11..15);
        assert_eq!(row.column_of(11), 2);
        assert_eq!(row.line().to_string(), format!("{FLAG}\u{1F1E8}x"));
    }
}

#[test]
fn the_drawn_flag_is_cut_whole() {
    for line in flag_lines() {
        assert_eq!(truncate_to_width(FLAG_TEXT, 3), format!("{FLAG}\u{2026}"));
        assert_eq!(
            truncate_line(&line, 3).to_string(),
            format!("{FLAG}\u{2026}")
        );
    }
}

#[test]
fn a_flag_stays_whole_and_keeps_its_first_style() {
    let [_, split] = flag_lines();
    let rows = wrap_line(&split, 2);
    assert_eq!(rows[0], Line::from(FLAG.red()));
    assert_eq!(
        wrap_line(&split, 4)[0].spans,
        [FLAG.red(), "\u{1F1E8}x".blue()]
    );
}

#[test]
fn arabic_letters_each_own_their_bytes() {
    let one = Line::from(vec!["\u{644}\u{627}".red(), "X".blue()]);
    let two = Line::from(vec!["\u{644}".red(), "\u{627}".red(), "X".blue()]);
    for line in [one, two] {
        let rows = wrap_line_to_rows(&line, 3);
        let row = &rows[0];
        for (column, source) in [(0, 0..2), (1, 2..4), (2, 4..5)] {
            assert_eq!(row.source_at(column), source);
            assert_eq!(row.column_of(source.start), column);
        }
    }
}

#[test]
fn a_long_tag_cluster_too_wide_for_a_row_is_left_out() {
    let tags = "\u{E0061}\u{E0062}\u{E0063}".repeat(3);
    assert_eq!(drawn_rows(&tag_text(&tags), 10), ["b"]);
}

#[test]
fn a_long_tag_cluster_that_fits_a_row_is_drawn() {
    let text = tag_text(&"\u{E0061}".repeat(4));
    // The x and its sound marks are too wide, so the man joins what is before.
    let too_wide = format!("x{}", "\u{FF9E}".repeat(20));
    let cluster = text.replace(&too_wide, "").replace('b', "");
    assert_eq!(drawn_rows(&text, 10), [cluster.as_str(), "b"]);
    assert_eq!(drawn_rows(&text, 11), [format!("{cluster}b")]);
}
