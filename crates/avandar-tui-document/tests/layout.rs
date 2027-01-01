//! How lines become rows.

mod common;

use avandar_tui_document::Document;
use avandar_tui_widgets::style::{WidthLimit, cell_width};
use common::{FAMILY, FIRST_PERSON, dark_theme, line_to_text, lines_to_text};

fn rows_at(text: &str, width: u16) -> Vec<String> {
    let document = Document::from_text(text);
    lines_to_text(&document.to_lines(WidthLimit::Cells(width), &dark_theme()))
}

#[test]
fn rows_break_at_whitespace_and_inside_a_long_word() {
    assert_eq!(rows_at("one two  three", 8), ["one two", "three"]);
    assert_eq!(
        rows_at("ab internationalize", 6),
        ["ab", "intern", "ationa", "lize"]
    );
}

#[test]
fn an_empty_line_is_one_row_and_no_width_gives_none() {
    assert_eq!(rows_at("a\n\nb", 5), ["a", "", "b"]);
    assert_eq!(rows_at("a\n\nb", 0).len(), 0);
}

#[test]
fn a_tab_reaches_the_next_multiple_of_four() {
    assert_eq!(rows_at("\tx", 20), ["    x"]);
    assert_eq!(rows_at("a\tx", 20), ["a   x"]);
    assert_eq!(rows_at("abc\tx", 20), ["abc x"]);
    assert_eq!(rows_at("abcd\tx", 20), ["abcd    x"]);
    assert_eq!(rows_at("界\tx\ty", 20), ["界  x   y"]);
}

#[test]
fn a_wide_character_never_hangs_over_the_edge() {
    assert_eq!(rows_at("a界界", 4), ["a界", "界"]);
    assert_eq!(rows_at("ab界", 4), ["ab界"]);
}

#[test]
fn a_family_is_drawn_as_its_first_person_and_kept_whole() {
    let document = Document::from_text(format!("a{FAMILY}b"));
    let rows = document.to_lines(WidthLimit::Cells(10), &dark_theme());
    assert_eq!(lines_to_text(&rows), [format!("a{FIRST_PERSON}b")]);
    assert_eq!(document.source(), Some(format!("a{FAMILY}b").as_str()));
}

#[test]
fn no_row_is_wider_than_the_limit() {
    let text =
        format!("one\ttwo 界界界 {FAMILY}{FAMILY} internationalization\n\n\u{1B}[0m e\u{301}");
    let document = Document::from_text(text);
    for width in 0..40 {
        for row in document.to_lines(WidthLimit::Cells(width), &dark_theme()) {
            assert!(cell_width(&line_to_text(&row)) <= usize::from(width));
        }
    }
}
