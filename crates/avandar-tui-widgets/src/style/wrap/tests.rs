//! Tests for the breaks, and for the way from cells back to the source.

use ratatui::style::{Color, Stylize};
use unicode_segmentation::UnicodeSegmentation;

use super::*;
use crate::style::corpus::{CLUSTERS, LINES};
use crate::style::testing::{reference_drawn, tag_text};
use crate::style::width::{cell_width, line_to_portable, text_to_portable};
use crate::style::{truncate_line, truncate_to_width};

mod differential;
mod limit;
mod spans;

fn wrap_text(text: &str, width: u16) -> Vec<WrappedRow> {
    wrap_line_to_rows(&Line::from(Span::raw(text)), width)
}

fn drawn_rows(text: &str, width: u16) -> Vec<String> {
    wrap_text(text, width)
        .iter()
        .map(|row| row.line().to_string())
        .collect()
}

/// Every corpus line, and every pair of clusters between two letters.
fn all_texts() -> Vec<String> {
    let pairs = CLUSTERS.iter().flat_map(|first| {
        CLUSTERS
            .iter()
            .flat_map(move |second| [format!("{first}{second}"), format!("ab {first}{second}cd")])
    });
    LINES
        .iter()
        .map(|&line| line.to_owned())
        .chain(pairs)
        .collect()
}

#[test]
fn rows_break_at_whitespace_which_neither_row_draws() {
    assert_eq!(drawn_rows("one two   three", 7), ["one two", "three"]);
    assert_eq!(drawn_rows("one two", 3), ["one", "two"]);
    assert_eq!(drawn_rows("one two three", 9), ["one two", "three"]);
}

#[test]
fn whitespace_stays_at_the_start_and_as_far_as_it_fits_at_the_end() {
    assert_eq!(drawn_rows("  one two", 5), ["  one", "two"]);
    assert_eq!(drawn_rows("   three", 6), ["   ", "three"]);
    assert_eq!(drawn_rows("      one", 4), ["    ", "one"]);
    assert_eq!(drawn_rows("one     ", 5), ["one  "]);
    assert_eq!(drawn_rows("one ", 3), ["one"]);
    assert_eq!(drawn_rows("     ", 3), ["   "]);
}

#[test]
fn a_long_word_starts_on_its_own_row_and_is_split() {
    assert_eq!(
        drawn_rows("an abcdefgh ij", 4),
        ["an", "abcd", "efgh", "ij"]
    );
    assert_eq!(drawn_rows("abcdef gh", 4), ["abcd", "ef", "gh"]);
    assert_eq!(
        drawn_rows("\u{6F22}\u{5B57}\u{6F22}", 3),
        ["\u{6F22}", "\u{5B57}", "\u{6F22}"]
    );
}

#[test]
fn a_no_break_space_holds_its_words_together() {
    for space in ['\u{A0}', '\u{2007}', '\u{202F}'] {
        let held = format!("10{space}km");
        assert_eq!(
            drawn_rows(&format!("at {held}"), 6),
            ["at".to_owned(), held]
        );
    }
}

#[test]
fn nothing_to_draw_is_one_empty_row_and_no_width_is_none() {
    for text in ["", "\u{200B}\u{200B}"] {
        let rows = wrap_text(text, 4);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].line(), &Line::default());
        assert_eq!(rows[0].source_range(), 0..text.len());
        assert_eq!(rows[0].next_start(), text.len());
        assert_eq!(rows[0].source_at(0), text.len()..text.len());
    }
    let too_wide = wrap_text("\u{6F22}\u{5B57}", 1);
    assert_eq!(too_wide.len(), 1);
    assert_eq!(too_wide[0].source_range(), 0..6);
    for text in LINES {
        assert_eq!(wrap_text(text, 0).len(), 0);
    }
}

/// What holds for every text at every width, however its spans are split.
fn check_rows(text: &str, rows: &[WrappedRow], width: u16) {
    assert_ne!(rows.len(), 0);
    let mut position = 0;
    for row in rows {
        let drawn = row.line().to_string();
        let source = row.source_range();
        assert!(cell_width(&drawn) <= usize::from(width), "{text:?} {width}");
        // Beside whitespace, only what is wider than the row is left out, by
        // itself or once it is joined to what else is left out.
        let left_out = reference_drawn(&text[position..source.start], usize::from(width));
        assert!(
            left_out.chars().all(char::is_whitespace),
            "{text:?} {width} left out {left_out:?}"
        );
        assert!(source.end <= row.next_start());
        position = source.end;
        check_cells(row, &drawn);
    }
    let last = rows.last().expect("a row");
    assert_eq!(last.next_start(), text.len());
}

/// The cells of a row cover its source without a gap, and lead back to
/// themselves.
fn check_cells(row: &WrappedRow, drawn: &str) {
    let width = u16::try_from(cell_width(drawn)).expect("a short row");
    let source = row.source_range();
    let mut position = source.start;
    let mut column = 0;
    while column < width {
        let cluster = row.source_at(column);
        assert_eq!(cluster.start, position);
        assert_eq!(row.column_of(cluster.start), column);
        assert_eq!(row.column_of(cluster.end - 1), column);
        position = cluster.end;
        column += 1;
        while column < width && row.source_at(column) == cluster {
            column += 1;
        }
    }
    if width > 0 {
        assert_eq!(position, source.end);
    }
    assert_eq!(row.source_at(width), source.end..source.end);
    assert_eq!(row.source_at(u16::MAX), source.end..source.end);
    assert_eq!(row.column_of(usize::MAX), width);
    if source.start > 0 {
        assert_eq!(row.column_of(0), 0);
    }
}

#[test]
fn rows_fit_and_cover_the_line_at_every_width() {
    for text in all_texts() {
        for width in 1..=30 {
            check_rows(&text, &wrap_text(&text, width), width);
        }
    }
}

#[test]
fn a_split_into_spans_changes_no_break_and_no_offset() {
    for text in LINES {
        for middle in (0..=text.len()).filter(|&offset| text.is_char_boundary(offset)) {
            let (left, right) = text.split_at(middle);
            let line = Line::from(vec![Span::raw(left), Span::raw(right).red()]);
            for width in 0..=30 {
                let rows = wrap_line_to_rows(&line, width);
                let whole = wrap_text(text, width);
                assert_eq!(rows.len(), whole.len());
                for (row, expected) in rows.iter().zip(&whole) {
                    assert_eq!(row.cells.len(), expected.cells.len());
                    assert!(row.cells == expected.cells, "{text:?} {middle} {width}");
                    assert_eq!(row.source_range(), expected.source_range());
                    assert_eq!(row.next_start(), expected.next_start());
                    assert_eq!(row.line().to_string(), expected.line().to_string());
                }
                assert_eq!(wrap_line(&line, width).len(), whole.len());
                assert_eq!(
                    wrapped_height(std::slice::from_ref(&line), width),
                    whole.len()
                );
            }
        }
    }
}

#[test]
fn every_function_has_the_same_breaks() {
    for text in LINES {
        let line = Line::from(Span::raw(*text));
        for width in 0..=30 {
            let rows = wrap_text(text, width);
            let lines: Vec<Line<'_>> = rows.iter().map(|row| row.line().clone()).collect();
            assert_eq!(wrap_line(&line, width), lines);
            let ranges: Vec<Range<usize>> = rows.iter().map(WrappedRow::source_range).collect();
            assert_eq!(wrap_ranges(text, width), ranges);
        }
    }
    let lines = [Line::from("one two"), Line::from(""), Line::from("three")];
    assert_eq!(wrapped_height(&lines, 3), 5);
    assert_eq!(wrapped_height(&lines, 0), 0);
}

#[test]
fn a_copy_between_two_cells_is_a_slice_of_the_source() {
    let source = "a\u{200B}b  \u{2764}\u{FE0F}\u{1F468}\u{200D}\u{1F467} e\u{301}\u{200B}z";
    let rows = wrap_text(source, 3);
    let drawn: Vec<String> = rows.iter().map(|row| row.line().to_string()).collect();
    assert_eq!(drawn, ["ab", "\u{2764}\u{1F468}", "\u{E9}z"]);

    let slice = |(first_row, first): (usize, u16), (last_row, last): (usize, u16)| {
        &source[rows[first_row].source_at(first).start..rows[last_row].source_at(last).end]
    };
    assert_eq!(slice((0, 0), (0, 0)), "a\u{200B}");
    assert_eq!(slice((0, 1), (1, 0)), "b  \u{2764}\u{FE0F}");
    assert_eq!(slice((1, 1), (1, 2)), "\u{1F468}\u{200D}\u{1F467}");
    assert_eq!(
        slice((1, 2), (2, 0)),
        "\u{1F468}\u{200D}\u{1F467} e\u{301}\u{200B}"
    );
    assert_eq!(slice((0, 0), (2, 1)), source);
}

#[test]
fn the_first_cluster_owns_what_draws_nothing_before_it() {
    let row = &wrap_text("\u{200B}\u{200B}ab", 5)[0];
    assert_eq!(row.source_at(0), 0..7);
    assert_eq!(row.column_of(0), 0);
    assert_eq!(row.column_of(7), 1);
}

#[test]
fn rows_keep_styles_and_alignment() {
    let line = Line::from(vec!["one tw".red(), "o three".bold()])
        .right_aligned()
        .on_blue();
    let rows = wrap_line(&line, 7);
    assert_eq!(
        rows,
        [
            Line::from(vec!["one tw".red(), "o".bold()])
                .right_aligned()
                .on_blue(),
            Line::from("three".bold()).right_aligned().on_blue(),
        ]
    );
}

#[test]
fn an_indent_counts_toward_the_width_of_later_rows() {
    let line = Line::from("one two three four".red());
    let drawn = |width, indent| -> Vec<String> {
        wrap_line_with_indent(&line, width, indent)
            .iter()
            .map(ToString::to_string)
            .collect()
    };
    assert_eq!(drawn(9, 2), ["one two", "  three", "  four"]);
    assert_eq!(drawn(9, 0), ["one two", "three", "four"]);
    assert_eq!(drawn(40, 2), ["one two three four"]);
    assert_eq!(drawn(4, 9), drawn(4, 3));
    assert_eq!(drawn(0, 2).len(), 0);
    assert_eq!(
        wrap_line_with_indent(&line, 9, 2)[1].spans,
        [Span::raw("  "), Span::raw("three").fg(Color::Red)]
    );
}

#[test]
fn indented_rows_keep_span_styles_line_style_and_alignment() {
    let line = Line::from(vec!["one ".red(), "two ".bold(), "three four".italic()])
        .right_aligned()
        .on_blue();
    let expected = [
        vec!["one ".red(), "two".bold()],
        vec![Span::raw("  "), "three".italic()],
        vec![Span::raw("  "), "four".italic()],
    ]
    .map(|spans| Line::from(spans).right_aligned().on_blue());
    assert_eq!(wrap_line_with_indent(&line, 9, 2), expected);
}

#[test]
fn no_indent_is_plain_wrapping_however_the_spans_are_split() {
    for text in LINES {
        for middle in (0..=text.len()).filter(|&offset| text.is_char_boundary(offset)) {
            let (left, right) = text.split_at(middle);
            let line = Line::from(vec![Span::raw(left).bold(), Span::raw(right).red()])
                .right_aligned()
                .on_blue();
            for width in 0..=30 {
                assert_eq!(
                    wrap_line_with_indent(&line, width, 0),
                    wrap_line(&line, width),
                    "{text:?} {middle} {width}"
                );
            }
        }
    }
}

#[test]
fn an_indented_row_is_never_too_wide() {
    for text in LINES {
        let line = Line::from(Span::raw(*text));
        for width in 0..=12 {
            for indent in 0..=14 {
                let lines = wrap_line_with_indent(&line, width, indent);
                assert_eq!(lines.is_empty(), width == 0);
                for row in &lines {
                    assert!(cell_width(&row.to_string()) <= usize::from(width));
                }
            }
        }
    }
}

#[test]
fn what_is_too_wide_beside_a_dropped_space_is_dropped_with_it() {
    // The text, what the first row owns, and where the second one starts.
    let cases = [
        ("a\u{6F22} b", 0..1, 5),
        ("a \u{6F22}b", 0..1, 5),
        ("a\u{6F22}\u{200B} b", 0..1, 8),
        ("a\u{200B}\u{6F22} b", 0..4, 8),
        // No whitespace is dropped here.
        ("a\u{6F22}b", 0..4, 4),
        ("a\u{200B} b", 0..4, 5),
    ];
    for (text, owned, next_start) in cases {
        let rows = wrap_text(text, 1);
        assert_eq!(rows.len(), 2, "{text:?}");
        assert_eq!(rows[0].source_range(), owned, "{text:?}");
        assert_eq!(rows[0].source_at(0), owned, "{text:?}");
        assert_eq!(rows[0].column_of(owned.end), 1, "{text:?}");
        assert_eq!(rows[0].next_start(), next_start, "{text:?}");
        let end = rows[1].source_at(0).end;
        assert_eq!(&text[rows[0].source_at(0).start..end], text);
    }
    // A space at the end of the line is dropped too.
    assert_eq!(wrap_text("a\u{6F22} ", 1)[0].source_range(), 0..1);
}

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

/// Were a cluster wider than the row to reach the rows, each would still take
/// one, so that wrapping ends.
#[test]
fn a_row_takes_at_least_one_cluster() {
    let clusters = crate::style::portable::portable_clusters("\u{6F22}a", usize::MAX);
    assert_eq!(find_overflow(&clusters, 0, 1), 1);
}
