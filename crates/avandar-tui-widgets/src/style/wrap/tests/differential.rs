//! The pipeline against a small, slow form of the same rules, and what holds
//! for every drawn grapheme.

use std::borrow::Cow;

use ratatui::buffer::CellWidth;
use ratatui::style::Stylize;

use super::*;
use crate::style::testing::Choices;

const NUM_LINES: usize = 4096;

fn pieces() -> Vec<&'static str> {
    let mut pieces = CLUSTERS.to_vec();
    pieces.extend([
        "\u{600}",
        "\u{FF9E}",
        "\u{1112}",
        "\u{1F1E8}",
        "\u{1F1F8}",
        "\u{200B}",
        "\u{200D}",
        "\u{644}",
        "\u{627}",
        "\u{2028}",
        "\u{FFF9}",
        "\u{13430}",
    ]);
    pieces
}

/// `text` as one span, and as one span for each character in alternating
/// colors.
pub(super) fn layouts(text: &str) -> [Line<'static>; 2] {
    let alternating = text
        .chars()
        .enumerate()
        .map(|(index, character)| {
            let span = Span::raw(character.to_string());
            if index % 2 == 0 {
                span.red()
            } else {
                span.blue()
            }
        })
        .collect::<Vec<_>>();
    [
        Line::from(Span::raw(text.to_owned())),
        Line::from(alternating),
    ]
}

fn symbols_of(line: &Line<'_>) -> String {
    line.spans.iter().map(|span| &*span.content).collect()
}

fn check_rewriting(text: &str, context: &str) {
    let expected = reference_drawn(text, usize::MAX);
    let plain = text_to_portable(text);
    assert_eq!(plain, expected, "{context}");
    assert!(
        matches!(text_to_portable(&plain), Cow::Borrowed(_)),
        "{context}"
    );
    if expected == text {
        assert!(matches!(plain, Cow::Borrowed(_)), "{context}");
    }
    for line in layouts(text) {
        assert_eq!(symbols_of(&line_to_portable(&line)), expected, "{context}");
    }
}

/// Every grapheme of the drawn row, as the row is segmented as a whole, has one
/// source range of its own.
fn check_graphemes(text: &str, row: &WrappedRow, context: &str) {
    let drawn = symbols_of(row.line());
    let mut column = 0;
    let mut previous_end = row.source_range().start;
    for grapheme in drawn.graphemes(true) {
        let source = row.source_at(column);
        assert!(source.start < source.end, "{context}");
        assert_eq!(source.start, previous_end, "{context}");
        assert!(text.is_char_boundary(source.start), "{context}");
        assert!(text.is_char_boundary(source.end), "{context}");
        previous_end = source.end;
        let cells = grapheme.cell_width();
        assert!(cells > 0, "{context}");
        for cell in column..column + cells {
            assert_eq!(row.source_at(cell), source, "{context}");
        }
        assert_eq!(row.column_of(source.start), column, "{context}");
        column += cells;
    }
}

fn check_wrapping(text: &str, width: u16, context: &str) {
    let [whole, split] = layouts(text);
    let rows = wrap_line_to_rows(&whole, width);
    let split_rows = wrap_line_to_rows(&split, width);
    assert_eq!(rows.len(), split_rows.len(), "{context}");
    for (row, split_row) in rows.iter().zip(&split_rows) {
        assert!(row.cells == split_row.cells, "{context}");
        assert_eq!(row.source_range(), split_row.source_range(), "{context}");
        assert_eq!(row.next_start(), split_row.next_start(), "{context}");
        assert_eq!(
            symbols_of(row.line()),
            symbols_of(split_row.line()),
            "{context}"
        );
        check_graphemes(text, row, context);
    }
    check_rows(text, &rows, width);
    let drawn: String = rows.iter().map(|row| symbols_of(row.line())).collect();
    let expected = reference_drawn(text, usize::from(width));
    assert_eq!(visible(&drawn), visible(&expected), "{context}");
    let cut = truncate_to_width(text, usize::from(width));
    for line in layouts(text) {
        let cut_line = truncate_line(&line, usize::from(width));
        assert_eq!(symbols_of(&cut_line), cut, "{context}");
    }
}

/// `symbols` without the whitespace a break may drop.
fn visible(symbols: &str) -> String {
    symbols
        .chars()
        .filter(|character| !character.is_whitespace())
        .collect()
}

fn check_contract(text: &str, context: &str) {
    check_rewriting(text, context);
    for line in layouts(text) {
        assert_eq!(wrap_line_to_rows(&line, 0).len(), 0, "{context}");
        assert_eq!(symbols_of(&truncate_line(&line, 0)), "", "{context}");
    }
    for width in 1..=7 {
        check_wrapping(text, width, &format!("{context} at width {width}"));
    }
}

#[test]
fn portable_rows_match_the_seeded_reference() {
    let pieces = pieces();
    let seed = 0x37_u64;
    let mut choices = Choices(seed);
    for case in 0..NUM_LINES {
        let text = choices.join_some(&pieces, 16);
        check_contract(&text, &format!("seed {seed:#x} case {case} {text:?}"));
    }
}

/// Texts whose clusters come together only after something between them is
/// left out, some of them after more than one pass.
#[test]
fn clusters_made_by_leaving_something_out_keep_one_source_each() {
    let texts = [
        "\u{600}\u{200B}a",
        "\u{600}\u{6F22}a",
        "a\u{600}\u{200B}\u{200B}\u{6F22}\u{200B}b",
        "e\u{200B}\u{301}\u{FF9E}",
        "\u{1F1FA}\u{200B}\u{1F3FD}\u{1F1F8}",
        "\u{1F1FA}\u{200D}\u{200B}\u{1F1F8}\u{1F1E8}\u{1F1FA}",
        "\u{1F1FA}\u{6F22}\u{1F1F8}\u{1F1E8}\u{1F1FA}\u{6F22}\u{1F1F8}",
        "\u{2122}\u{200D}\u{915}\u{94D}\u{6F22}\u{915}\u{2122}",
        "\u{1100}\u{200B}\u{AC00}\u{6F22}\u{1161}",
    ];
    for text in texts {
        check_contract(text, &format!("{text:?}"));
    }
}

#[test]
fn every_drawn_grapheme_of_the_corpus_has_one_source() {
    for text in all_texts() {
        for width in 1..=7 {
            for row in wrap_text(&text, width) {
                check_graphemes(&text, &row, &format!("{text:?} at width {width}"));
            }
        }
    }
}

/// At one cell, each pair around the middle is too wide once it is joined, and
/// leaving it out brings the next pair together.
#[test]
fn clusters_left_out_one_pair_after_another_leave_nothing_drawn() {
    let opening = "\u{2122}\u{200D}\u{915}\u{94D}".repeat(200);
    let closing = "\u{915}\u{2122}".repeat(200);
    let text = format!("{opening}\u{6F22}{closing}");
    let rows = wrap_text(&text, 1);
    assert_eq!(rows.len(), 1);
    assert_eq!(symbols_of(rows[0].line()), "");
    assert_eq!(rows[0].source_range(), 0..text.len());
}

/// Which of two clusters too wide to draw goes first decides what the other
/// one joins. They go from left to right.
#[test]
fn what_is_too_wide_is_left_out_from_left_to_right() {
    let syllable = "\u{915}\u{94D}";
    let conjunct = format!("{syllable}\u{6F22}{syllable}\u{6F22}{syllable}");
    let jamo = "\u{1100}\u{600}\u{6F22}\u{1100}\u{600}\u{6F22}\u{1100}".to_owned();
    for (text, width, drawn) in [(conjunct, 1, syllable), (jamo, 2, "\u{1100}")] {
        check_contract(&text, &format!("{text:?}"));
        let rows = wrap_text(&text, width);
        let symbols: String = rows.iter().map(|row| symbols_of(row.line())).collect();
        assert_eq!(symbols, drawn, "{text:?}");
    }
}
