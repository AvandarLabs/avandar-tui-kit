//! What a document keeps of the text it was given.

mod common;

use avandar_tui_document::Document;
use avandar_tui_widgets::style::WidthLimit;
use common::{FAMILY, dark_theme, lines_to_text, position};
use ratatui::layout::Alignment;
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};

/// Text with every kind of character that a screen draws differently.
fn awkward_text() -> String {
    format!("a\tb  \r\n\u{1B}[1mbold\r{FAMILY} \u{2764}\u{FE0F}\n\n\u{200B}e\u{301}\r\nend")
}

#[test]
fn every_line_ending_ends_a_line() {
    let document = Document::from_text("one\ntwo\r\nthree\rfour\n\nsix");
    let lines: Vec<_> = (0..document.num_lines())
        .map(|line| document.line_text(line).unwrap())
        .collect();
    assert_eq!(lines, ["one", "two", "three", "four", "", "six"]);
    assert_eq!(document.line_text(6), None);
}

#[test]
fn a_line_ending_at_the_end_starts_no_line() {
    assert_eq!(Document::from_text("one\n").num_lines(), 1);
    assert_eq!(Document::from_text("\n").num_lines(), 1);
    assert_eq!(Document::from_text("one\r\n\r\n").num_lines(), 2);
    assert!(Document::from_text("").is_empty());
    assert!(!Document::from_text("\n").is_empty());
}

#[test]
fn the_source_is_kept_and_styled_lines_have_none() {
    let text = awkward_text();
    assert_eq!(
        Document::from_text(text.clone()).source(),
        Some(text.as_str())
    );
    assert_eq!(Document::from_lines([Line::from("a")]).source(), None);
}

#[test]
fn natural_rows_are_the_lines_byte_for_byte() {
    let text = awkward_text();
    let rows = Document::from_text(text.clone()).to_lines(WidthLimit::Natural, &dark_theme());
    let endings = ["\r\n", "\r", "\n", "\n", "\r\n", ""];
    assert_eq!(rows.len(), endings.len());
    let mut joined = String::new();
    for (row, ending) in lines_to_text(&rows).iter().zip(endings) {
        joined.push_str(row);
        joined.push_str(ending);
    }
    assert_eq!(joined, text);
}

#[test]
fn natural_rows_of_styled_lines_are_those_lines() {
    let lines = vec![
        Line::from(vec![Span::raw("a\tb"), "c".red(), Span::raw("")]),
        Line::styled(FAMILY, Style::new().bold()).alignment(Alignment::Center),
        Line::default(),
    ];
    let document = Document::from_lines(lines.clone());
    assert_eq!(document.to_lines(WidthLimit::Natural, &dark_theme()), lines);
}

#[test]
fn text_between_positions_is_a_piece_of_the_source() {
    let document = Document::from_text("one  \r\n\r\ntwo");
    let whole = position(0, 0)..position(2, 3);
    assert_eq!(document.source_text(whole), "one  \r\n\r\ntwo");
    assert_eq!(document.source_text(position(0, 1)..position(0, 3)), "ne");
    assert_eq!(
        document.source_text(position(0, 5)..position(2, 1)),
        "\r\n\r\nt"
    );
}

#[test]
fn text_of_styled_lines_is_joined_with_line_feeds() {
    let document = Document::from_lines([Line::from("one"), Line::default(), Line::from("two")]);
    assert_eq!(
        document.source_text(position(0, 1)..position(2, 2)),
        "ne\n\ntw"
    );
}

#[test]
fn text_ends_at_whole_clusters_and_at_the_end() {
    let document = Document::from_text(format!("x{FAMILY}y"));
    let inside_family = position(0, 0)..position(0, 5);
    assert_eq!(document.source_text(inside_family), format!("x{FAMILY}"));
    let from_inside = position(0, 5)..position(9, 9);
    assert_eq!(document.source_text(from_inside), format!("{FAMILY}y"));
}

#[test]
fn an_empty_or_backward_range_is_empty_text() {
    let document = Document::from_text("one\ntwo");
    assert_eq!(document.source_text(position(0, 1)..position(0, 1)), "");
    assert_eq!(document.source_text(position(1, 0)..position(0, 0)), "");
    assert_eq!(
        Document::from_text("").source_text(position(0, 0)..position(1, 0)),
        ""
    );
}

#[test]
fn an_offset_inside_a_character_takes_the_cluster_around_it() {
    // "é" is bytes 1..3, then two flags of 8 bytes each at 3..11 and 11..19.
    let document = Document::from_text("a\u{E9}\u{1F1EB}\u{1F1F7}\u{1F1E9}\u{1F1EA}z");
    let text = |start, end| document.source_text(position(0, start)..position(0, end));
    assert_eq!(text(0, 2), "a\u{E9}");
    assert_eq!(text(2, 3), "\u{E9}");
    assert_eq!(text(0, 4), "a\u{E9}\u{1F1EB}\u{1F1F7}");
    assert_eq!(text(13, 19), "\u{1F1E9}\u{1F1EA}");
    assert_eq!(text(9, 12), "\u{1F1EB}\u{1F1F7}\u{1F1E9}\u{1F1EA}");
}
