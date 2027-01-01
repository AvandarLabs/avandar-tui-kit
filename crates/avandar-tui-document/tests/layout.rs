//! How lines become rows.

mod common;

use avandar_tui_document::{Document, DocumentSettings, DocumentState, LineOverflow};
use avandar_tui_widgets::style::{WidthLimit, cell_width};
use common::{
    FAMILY, FIRST_PERSON, create_view, dark_theme, drawn_rows, line_to_text, lines_to_text,
};
use ratatui::layout::{Alignment, Size};
use ratatui::text::Line;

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

#[test]
fn an_aligned_line_is_placed_in_the_view() {
    let document = Document::from_lines([
        Line::from("ab").alignment(Alignment::Center),
        Line::from("ab").alignment(Alignment::Right),
        Line::from("ab").alignment(Alignment::Left),
    ]);
    let state = create_view(document, 7, 3);
    assert_eq!(drawn_rows(&state), ["  ab", "     ab", "ab"]);
    assert_eq!(state.rows()[0].source_at(1), None);
    assert_eq!(state.rows()[0].source_at(2), Some(0..1));
    assert_eq!(state.rows()[0].line().alignment, None);
}

#[test]
fn a_line_that_scrolls_keeps_one_row() {
    let mut settings = DocumentSettings::default();
    settings.text_overflow = LineOverflow::Scroll;
    let mut state = DocumentState::new(Document::from_text("one two three\nfour"), settings);
    state.lay_out(Size::new(5, 4), &dark_theme());
    assert_eq!(drawn_rows(&state), ["one two three", "four"]);
    assert!(!state.rows()[0].is_wrapped());
}

#[test]
fn a_row_knows_its_line_and_where_its_text_is() {
    let state = create_view(Document::from_text("x\none two  three"), 8, 4);
    let [_, first, second] = state.rows() else {
        panic!("three rows expected")
    };
    assert_eq!((first.document_line(), second.document_line()), (1, 1));
    assert_eq!((first.is_wrapped(), second.is_wrapped()), (true, false));
    assert_eq!((first.source_range(), second.source_range()), (0..7, 9..14));
    assert_eq!(second.source_at(4), Some(13..14));
    assert_eq!(second.source_at(5), None);
    assert_eq!((second.column_of(11), second.column_of(3)), (2, 5));
}

#[test]
fn every_cell_of_a_character_stands_for_all_of_it() {
    let state = create_view(Document::from_text(format!("a\t界{FAMILY}")), 20, 4);
    let row = &state.rows()[0];
    let cells: Vec<_> = (0..9).map(|column| row.source_at(column)).collect();
    let (tab, wide, family) = (Some(1..2), Some(2..5), Some(5..5 + FAMILY.len()));
    let expected = [
        Some(0..1),
        tab.clone(),
        tab.clone(),
        tab,
        wide.clone(),
        wide,
        family.clone(),
        family,
        None,
    ];
    assert_eq!(cells, expected);
}
