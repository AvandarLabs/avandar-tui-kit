//! Tests for cutting text and for sharing a width between columns.

use ratatui::style::{Color, Modifier, Stylize};

use super::*;
use crate::style::corpus::LINES;

fn drawn(line: &Line<'_>) -> String {
    line.to_string()
}

#[test]
fn text_that_fits_is_borrowed() {
    for text in ["", "report", "\u{6F22}\u{5B57}"] {
        assert!(matches!(truncate_to_width(text, 6), Cow::Borrowed(same) if same == text));
    }
}

#[test]
fn a_cut_text_ends_in_an_ellipsis_inside_the_width() {
    assert_eq!(truncate_to_width("report", 5), "repo…");
    assert_eq!(truncate_to_width("report", 1), "…");
    assert_eq!(truncate_to_width("report", 0), "");
    assert_eq!(
        truncate_to_width("\u{6F22}\u{5B57}\u{6F22}", 4),
        "\u{6F22}…"
    );
    assert_eq!(truncate_to_width("e\u{301}te\u{301}s", 3), "\u{E9}t…");
}

#[test]
fn a_line_is_cut_like_its_text() {
    for text in LINES {
        for middle in (0..=text.len()).filter(|&offset| text.is_char_boundary(offset)) {
            let (left, right) = text.split_at(middle);
            let line = Line::from(vec![Span::raw(left), Span::raw(right).red()]);
            for width in 0..=20 {
                let cut = drawn(&truncate_line(&line, width));
                assert_eq!(cut, truncate_to_width(text, width), "{text:?} {width}");
                assert!(cell_width(&cut) <= width);
            }
        }
    }
}

#[test]
fn a_rewritten_cluster_is_joined_before_the_cut() {
    // The tab becomes a space, which the prepended mark before it belongs to.
    let text = "\u{600}\ta";
    let cut = drawn(&truncate_line(&Line::from(text), 2));
    assert_eq!(cut, "…");
    assert_eq!(cut, truncate_to_width(text, 2));
}

#[test]
fn the_ellipsis_takes_the_style_of_the_text_before_it() {
    let line = Line::from(vec!["one".red(), " two".bold()]).centered();
    assert_eq!(
        truncate_line(&line, 6),
        Line::from(vec!["one".red(), " t…".bold()]).centered()
    );
    assert_eq!(truncate_line(&line, 4), Line::from("one…".red()).centered());
    assert_eq!(truncate_line(&line, 1), Line::from("…".red()).centered());
    assert_eq!(truncate_line(&line, 0).spans, []);
}

#[test]
fn a_lone_ellipsis_takes_the_style_of_the_first_drawn_cluster() {
    let line = Line::from(vec!["\u{200B}".red(), "blue".blue()]);
    assert_eq!(truncate_line(&line, 1), Line::from("…".blue()));
}

#[test]
fn the_right_side_is_against_the_edge() {
    let left = Line::from("name");
    let right = Line::from("3 of 12".dim());
    let join = |width| drawn(&join_to_width(&left, &right, width));
    assert_eq!(join(14), "name   3 of 12");
    assert_eq!(join(12), "name 3 of 12");
    assert_eq!(join(11), "na… 3 of 12");
    assert_eq!(join(9), "… 3 of 12");
    assert_eq!(join(8), "name");
    assert_eq!(join(3), "na…");
    assert_eq!(join(0), "");
}

#[test]
fn an_empty_side_leaves_the_row_to_the_other() {
    let empty = Line::default();
    let text = Line::from("text");
    assert_eq!(drawn(&join_to_width(&empty, &text, 6)), "  text");
    assert_eq!(drawn(&join_to_width(&empty, &text, 4)), "text");
    assert_eq!(drawn(&join_to_width(&empty, &text, 3)), "");
    assert_eq!(drawn(&join_to_width(&text, &empty, 6)), "text");
}

#[test]
fn both_sides_keep_the_style_of_their_line() {
    let left = Line::from("a").red();
    let right = Line::from("b".bold()).blue();
    let bold_blue = Style::new().fg(Color::Blue).add_modifier(Modifier::BOLD);
    assert_eq!(
        join_to_width(&left, &right, 4),
        Line::from(vec![
            "a".red(),
            Span::raw("  "),
            Span::styled("b", bold_blue)
        ])
    );
}

#[test]
fn the_left_side_looks_the_same_with_and_without_the_right_one() {
    let left = Line::from("status").on_blue().right_aligned();
    let alone = Line::from("status".on_blue());
    assert_eq!(join_to_width(&left, &Line::default(), 20), alone);
    assert_eq!(join_to_width(&left, &Line::from("3 of 12"), 8), alone);
}

#[test]
fn a_narrow_column_leaves_its_share_to_the_wide_ones() {
    assert_eq!(allocate_column_widths(&[4, 40, 9], 30), [4, 17, 9]);
    assert_eq!(allocate_column_widths(&[3, 5, 7], 40), [3, 5, 7]);
    assert_eq!(allocate_column_widths(&[10, 10, 10], 20), [6, 7, 7]);
    assert_eq!(allocate_column_widths(&[50], 20), [20]);
    assert_eq!(allocate_column_widths(&[], 20), [0_u16; 0]);
}

#[test]
fn every_column_keeps_one_cell() {
    assert_eq!(allocate_column_widths(&[5, 5, 5], 2), [1, 1, 1]);
    assert_eq!(allocate_column_widths(&[0, 9], 5), [1, 4]);
    assert_eq!(allocate_column_widths(&[9, 9], 0), [1, 1]);
}

#[test]
fn columns_never_take_more_than_there_is() {
    let samples = [0, 1, 2, 7, 30, u16::MAX];
    for first in samples {
        for second in samples {
            for third in samples {
                for available in [3, 4, 10, 61, 200, u16::MAX] {
                    let widths = allocate_column_widths(&[first, second, third], available);
                    let total: usize = widths.iter().copied().map(usize::from).sum();
                    assert!(total <= usize::from(available));
                    assert!(widths.iter().all(|&width| width > 0));
                }
            }
        }
    }
}
