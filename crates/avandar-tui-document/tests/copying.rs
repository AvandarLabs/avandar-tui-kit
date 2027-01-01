//! What a copy between two cells returns: the text, never the drawing.
#![cfg(all(feature = "markdown", feature = "mouse"))]

mod common;

use avandar_tui_document::{Document, DocumentSettings, DocumentState, MarkdownSettings};
use avandar_tui_widgets::style::{Palette, Theme};
use common::{FAMILY, FIRST_PERSON, cell, create_view, drawn_rows};
use ratatui::layout::Size;
use ratatui::style::Stylize;
use ratatui::text::{Line, Span};
use ratatui_mouse::{ContentPoint, ContentRange, SelectableSurface, WordCharacters};

/// A row and a column.
type Cell = (usize, u32);

const END: Cell = (usize::MAX, u32::MAX);

fn text(text: impl Into<String>, width: u16) -> DocumentState {
    create_view(Document::from_text(text), width, 20)
}

fn markdown(markdown: &str, width: u16) -> DocumentState {
    let document = Document::from_markdown(markdown, MarkdownSettings::default());
    create_view(document, width, 20)
}

fn to_point((row, column): Cell) -> ContentPoint {
    ContentPoint {
        line: i64::try_from(row).unwrap(),
        column,
    }
}

/// `to`, or the last cell of all when it is [`END`].
fn last_cell(state: &DocumentState, to: Cell) -> Cell {
    if to == END {
        (state.rows().len() - 1, u32::MAX)
    } else {
        to
    }
}

/// What a selection from one cell to the other copies.
fn copy(state: &mut DocumentState, from: Cell, to: Cell) -> String {
    let to = last_cell(state, to);
    let range = ContentRange::new(to_point(from), to_point(to));
    state.to_surface_mut().text(range)
}

/// The same without a mouse, which drops nothing.
fn text_between(state: &DocumentState, from: Cell, to: Cell) -> String {
    let to = last_cell(state, to);
    let positions = state.positions_between(cell(from.0, from.1), cell(to.0, to.1));
    state.document().source_text(positions).into_owned()
}

/// Checks both ways to copy, and that the order of the cells does not matter.
#[track_caller]
fn assert_copies(state: &mut DocumentState, from: Cell, to: Cell, expected: &str) {
    assert_eq!(copy(state, from, to), expected);
    assert_eq!(text_between(state, from, to), expected);
    let to = last_cell(state, to);
    assert_eq!(text_between(state, to, from), expected, "backward");
}

#[test]
fn the_document_widens_only_the_final_copy() {
    let source = "\u{1F1FA}\u{200B}\u{1F1F8}\u{1F1E8}x";
    for line in [
        Line::from(source),
        Line::from(vec![source[..7].red(), source[7..].blue()]),
    ] {
        let mut state = create_view(Document::from_lines([line.clone()]), 4, 2);
        let row = &state.rows()[0];
        assert_eq!(row.source_at(0), Some(0..11));
        assert_eq!(row.source_at(1), Some(0..11));
        assert_eq!(row.source_at(2), Some(11..15));
        assert_eq!(row.column_of(11), 2);
        let flag = state.positions_between(cell(0, 0), cell(0, 1));
        let last = state.positions_between(cell(0, 2), cell(0, 2));
        assert_eq!((flag.start.offset, flag.end.offset), (0, 11));
        assert_eq!((last.start.offset, last.end.offset), (11, 15));
        assert_copies(&mut state, (0, 1), (0, 1), &source[..15]);
        assert_copies(&mut state, (0, 2), (0, 2), &source[7..15]);
        assert_copies(&mut state, (0, 0), (0, 2), &source[..15]);
        let mut wrapped = create_view(Document::from_lines([line]), 2, 3);
        assert_copies(&mut wrapped, (0, 1), (1, 0), &source[..15]);
    }
}

#[test]
fn whitespace_a_wrap_dropped_comes_back() {
    let mut state = text("one two  three", 8);
    assert_eq!(drawn_rows(&state), ["one two", "three"]);
    assert_copies(&mut state, (0, 0), (1, 4), "one two  three");
    assert_copies(&mut state, (0, 7), (1, 4), "three");
}

#[test]
fn a_cluster_that_draws_nothing_goes_with_its_neighbour() {
    let mut state = text("a\u{200B}b", 10);
    assert_eq!(drawn_rows(&state), ["ab"]);
    assert_copies(&mut state, (0, 0), (0, 0), "a\u{200B}");
    let mut state = text("\u{200B}a", 10);
    assert_eq!(drawn_rows(&state), ["a"]);
    assert_copies(&mut state, (0, 0), (0, 0), "\u{200B}a");
}

#[test]
fn a_cluster_split_between_two_styles_is_whole() {
    let accent = Line::from(vec!["e".red(), "\u{301}x".blue()]);
    let mut state = create_view(Document::from_lines([accent]), 10, 5);
    assert_eq!(drawn_rows(&state), ["\u{E9}x"]);
    assert_eq!(state.rows()[0].line().spans[0], Span::from("\u{E9}").red());
    assert_copies(&mut state, (0, 0), (0, 0), "e\u{301}");
    let pair = Line::from(vec!["\u{1F468}\u{200D}".red(), "\u{1F469}".blue()]);
    let mut state = create_view(Document::from_lines([pair]), 10, 5);
    assert_eq!(state.rows()[0].line().spans, [FIRST_PERSON.red()]);
    assert_copies(&mut state, (0, 1), (0, 1), "\u{1F468}\u{200D}\u{1F469}");
}

#[test]
fn a_tab_is_whole_from_each_of_its_cells() {
    let split = Line::from(vec!["\u{1F468}\u{200D}".red(), "\u{1F469}\tx".blue()]);
    let mut state = create_view(Document::from_lines([split]), 10, 5);
    assert_eq!(drawn_rows(&state), [format!("{FIRST_PERSON}  x")]);
    assert_copies(&mut state, (0, 2), (0, 4), "\tx");
    let mut state = text("a\tb", 10);
    assert_eq!(drawn_rows(&state), ["a   b"]);
    assert_copies(&mut state, (0, 2), (0, 4), "\tb");
    let mut state = text("ab\tcd", 4);
    assert_eq!(drawn_rows(&state), ["ab", "cd"]);
    assert_copies(&mut state, (0, 1), (1, 0), "b\tc");
}

#[test]
fn a_family_is_whole_from_either_half() {
    let mut state = text(format!("x{FAMILY}y"), 10);
    assert_eq!(drawn_rows(&state), [format!("x{FIRST_PERSON}y")]);
    assert_copies(&mut state, (0, 0), (0, 1), &format!("x{FAMILY}"));
    assert_copies(&mut state, (0, 2), (0, 3), &format!("{FAMILY}y"));
    let mut state = text(format!("ab {FAMILY} cd"), 4);
    assert_eq!(drawn_rows(&state), ["ab", FIRST_PERSON, "cd"]);
    assert_copies(&mut state, (0, 1), (1, 0), &format!("b {FAMILY}"));
}

#[test]
fn rewritten_characters_come_back() {
    let source = "\u{2764}\u{FE0F}a\u{1B}b";
    let mut state = text(source, 10);
    assert_eq!(drawn_rows(&state), ["\u{2764}a b"]);
    assert_copies(&mut state, (0, 0), END, source);
}

#[test]
fn a_selection_drops_blanks_at_line_ends_and_a_range_does_not() {
    let source = "a  \r\n\r\nb";
    let mut state = text(source, 10);
    assert_eq!(copy(&mut state, (0, 0), (2, 0)), "a\n\nb");
    assert_eq!(text_between(&state, (0, 0), (2, 0)), source);
}

#[test]
fn a_word_is_whole_over_a_soft_wrap() {
    let mut state = text("see https://example.com/a/b now", 12);
    let expected = ["see", "https://exam", "ple.com/a/b", "now"];
    assert_eq!(drawn_rows(&state), expected);
    let mut surface = state.to_surface_mut();
    let point = to_point((2, 3));
    let word = surface.word_at(point, &WordCharacters::default()).unwrap();
    assert_eq!(surface.text(word), "https://example.com/a/b");
}

#[test]
fn list_markers_are_text() {
    let mut state = markdown("- alpha\n- beta", 20);
    assert_copies(&mut state, (0, 0), END, "• alpha\n• beta");
    assert_copies(&mut state, (0, 2), (1, 5), "alpha\n• beta");
    let mut state = markdown("- a\n  - b", 20);
    assert_copies(&mut state, (0, 0), END, "• a\n  • b");
    let mut state = markdown("- [x] done", 20);
    assert_copies(&mut state, (0, 0), END, "• [x] done");
}

#[test]
fn the_indent_of_a_later_row_is_not_text() {
    let mut state = markdown("3. one two three", 10);
    assert_eq!(drawn_rows(&state), ["3. one two", "   three"]);
    assert_copies(&mut state, (0, 0), END, "3. one two three");
    assert_copies(&mut state, (1, 0), (1, 7), "three");
}

#[test]
fn the_bar_of_a_quote_is_not_text() {
    let mut state = markdown("> one two three", 9);
    assert_eq!(drawn_rows(&state), ["│ one two", "│ three"]);
    assert_copies(&mut state, (0, 0), END, "one two three");
    assert_copies(&mut state, (0, 0), (0, 0), "");
}

#[test]
fn code_copies_with_its_own_indentation_and_blank_lines() {
    let mut state = markdown("```\nfn a() {\n\n}\n```", 20);
    assert_eq!(drawn_rows(&state), ["  fn a() {", "  ", "  }"]);
    assert_copies(&mut state, (0, 0), END, "fn a() {\n\n}");
    let mut state = markdown("```\nif a {\n    b\n}\n```", 20);
    assert_copies(&mut state, (1, 0), (1, 9), "    b");
}

#[test]
fn inline_markup_is_not_text() {
    let mut state = markdown("a **b** c\n\nd", 20);
    assert_eq!(drawn_rows(&state), ["a b c", "", "d"]);
    assert_copies(&mut state, (0, 0), END, "a b c\n\nd");
}

#[test]
fn backticks_that_replace_a_color_are_not_text() {
    let document = Document::from_markdown("use `x y` now", MarkdownSettings::default());
    let mut state = DocumentState::new(document, DocumentSettings::default());
    state.lay_out(Size::new(20, 5), &Theme::from_palette(Palette::NoColor));
    assert_eq!(drawn_rows(&state), ["use `x y` now"]);
    assert_copies(&mut state, (0, 0), END, "use x y now");
}

#[test]
fn table_cells_copy_with_a_tab_between_them() {
    let table = "| File | Status |\n| --- | --- |\n| a.rs | done |";
    let mut state = markdown(table, 30);
    assert_copies(&mut state, (0, 0), END, "File\tStatus\na.rs\tdone");
    assert_copies(&mut state, (2, 0), (4, 16), "a.rs\tdone");
    assert_copies(&mut state, (3, 0), (3, 7), "a.rs");
    assert_copies(&mut state, (3, 7), (3, 16), "done");
    assert_copies(&mut state, (0, 0), (0, 16), "");
}

#[test]
fn a_cut_table_cell_copies_whole() {
    let mut state = markdown("| File |\n| --- |\n| src/version.rs |", 12);
    assert_eq!(drawn_rows(&state)[3], "│ src/ver… │");
    assert_copies(&mut state, (3, 0), (3, 11), "src/version.rs");
    assert_copies(&mut state, (3, 2), (3, 4), "src");
    assert_copies(&mut state, (3, 9), (3, 9), "sion.rs");
}

#[test]
fn a_grid_table_copies_the_same_at_every_width() {
    let table = "| File | Status |\n| --- | --- |\n| a.rs | is done |\n| b.rs | |";
    for width in 9..40 {
        let mut state = markdown(table, width);
        let expected = "File\tStatus\na.rs\tis done\nb.rs";
        assert_eq!(copy(&mut state, (0, 0), END), expected, "at {width}");
    }
}

/// A table whose first body row has no cell in its second column.
const SHORT_ROW: &str = "| File | Status |\n| --- | --- |\n| a.rs |\n| b.rs | done |";

#[test]
fn a_cell_a_row_never_had_adds_nothing_to_a_copy() {
    let mut state = markdown(SHORT_ROW, 30);
    assert_copies(&mut state, (0, 0), END, "File\tStatus\na.rs\nb.rs\tdone");
    assert_copies(&mut state, (3, 2), (4, 12), "a.rs\nb.rs\tdone");
    assert_copies(&mut state, (3, 9), (4, 12), "\nb.rs\tdone");
    assert_copies(&mut state, (3, 9), (3, 14), "");
}

#[test]
fn a_stacked_table_copies_its_cells_and_no_label() {
    let mut state = markdown(SHORT_ROW, 8);
    assert!(
        drawn_rows(&state)
            .iter()
            .all(|row| !row.contains('\u{2502}'))
    );
    assert_copies(&mut state, (0, 0), END, "a.rs\nb.rs\tdone");
    let labels: Vec<_> = (0..state.rows().len())
        .filter(|&row| drawn_rows(&state)[row] == "File:")
        .collect();
    assert_eq!(labels.len(), 2, "{:?}", drawn_rows(&state));
    for row in labels {
        assert_copies(&mut state, (row, 0), (row, 7), "");
    }
}

#[test]
fn a_tab_takes_the_combining_character_after_it() {
    let mut state = text("a\t\u{301}x", 10);
    assert_eq!(drawn_rows(&state), ["a   \u{301}x"]);
    assert_copies(&mut state, (0, 0), (0, 0), "a");
    for column in 1..4 {
        assert_copies(&mut state, (0, column), (0, column), "\t\u{301}");
    }
    assert_copies(&mut state, (0, 4), (0, 4), "x");
    assert_copies(&mut state, (0, 0), END, "a\t\u{301}x");
}

/// The next number below `limit` of a fixed sequence.
fn next_number(seed: &mut u64, limit: usize) -> usize {
    *seed = seed
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    usize::try_from(*seed >> 33).unwrap() % limit
}

#[test]
fn every_text_comes_back_at_every_width() {
    let pieces = [
        "a",
        " ",
        "  ",
        "\t",
        "one",
        "界字",
        "e\u{301}",
        "\u{200B}",
        "\u{2764}\u{FE0F}",
        FAMILY,
        "longerword",
        "\n",
        "\r\n",
        "-",
    ];
    let is_edge = |character: char| character.is_whitespace() || character == '\u{200B}';
    let mut seed = 7;
    for _ in 0..1000 {
        let num_pieces = next_number(&mut seed, 14) + 1;
        let source: String = (0..num_pieces)
            .map(|_| pieces[next_number(&mut seed, pieces.len())])
            .collect();
        for width in 2..=30 {
            let state = text(source.clone(), width);
            let copied = text_between(&state, (0, 0), END);
            let expected = source.trim_matches(is_edge);
            assert_eq!(
                copied.trim_matches(is_edge),
                expected,
                "{source:?} at {width}"
            );
        }
    }
}

#[track_caller]
fn assert_drag(state: &mut DocumentState, start: Cell, end: Cell, expected: &str) {
    let end = last_cell(state, end);
    assert_copies(state, start, end, expected);
    assert_eq!(copy(state, end, start), expected);
}

#[test]
fn whole_records_keep_an_empty_first_column() {
    let table = "| File | Why |\n|-|-|\n| | one |\n| | two |\n| | end |";
    for width in [8, 14, 60] {
        let mut state = markdown(table, width);
        for (index, expected) in ["\tone", "\ttwo", "\tend"].into_iter().enumerate() {
            let row = state
                .rows()
                .iter()
                .position(|row| row.document_line() == index + 1)
                .unwrap();
            let mut surface = state.to_surface_mut();
            let range = surface.line_at(i64::try_from(row).unwrap());
            assert_eq!(surface.text(range), expected, "at {width}, record {index}");
            let backward = ContentRange::new(range.end, range.start);
            assert_eq!(surface.text(backward), expected);
            let cell_of =
                |point: ContentPoint| (usize::try_from(point.line).unwrap(), point.column);
            assert_drag(
                &mut state,
                cell_of(range.start),
                cell_of(range.end),
                expected,
            );
        }
    }
    let mut grid = markdown(table, 60);
    assert_drag(&mut grid, (4, 1), (4, 10), "tw");
    let mut stack = markdown(table, 8);
    assert_drag(&mut stack, (0, 0), END, "\tone\n\ttwo\n\tend");
}

#[test]
fn only_a_selected_source_header_is_copied() {
    let header = "| File | Status |\n|-|-|";
    let one = format!("{header}\n| a.rs | done |");
    let many = format!("{one}\n| b.rs | next |");
    for (table, records) in [(&one, "a.rs\tdone"), (&many, "a.rs\tdone\nb.rs\tnext")] {
        let mut grid = markdown(table, 30);
        assert_drag(&mut grid, (0, 0), END, &format!("File\tStatus\n{records}"));
        assert_drag(&mut grid, (2, 0), END, records);
        assert_drag(&mut grid, (0, 0), (0, 16), "");
        let mut stack = markdown(table, 8);
        assert_drag(&mut stack, (0, 0), END, records);
        assert_drag(&mut stack, (0, 0), (0, 4), "");
        assert_drag(&mut stack, (1, 0), (1, 1), "a.");
        let mut surface = stack.to_surface_mut();
        let first = surface.line_at(1);
        assert_eq!(surface.text(first), "a.rs\tdone");
        for width in [8, 30] {
            let mut crossed = markdown(&format!("intro\n\n{table}"), width);
            assert_drag(
                &mut crossed,
                (0, 0),
                END,
                &format!("intro\n\nFile\tStatus\n{records}"),
            );
        }
    }
    for width in [8, 30] {
        assert_drag(&mut markdown(header, width), (0, 0), END, "File\tStatus");
    }
    assert_drag(&mut markdown(SHORT_ROW, 8), (0, 0), END, "a.rs\nb.rs\tdone");
    let mut trailing = markdown("| A | B |\n|-|-|\n| x | |", 8);
    assert_eq!(copy(&mut trailing, (0, 0), END), "x");
}

#[test]
fn borders_and_spacers_are_no_part_of_a_whole_record() {
    let table = "| File | Why |\n|-|-|\n| | one |\n| | two |\n| | end |";
    let mut grid = markdown(table, 60);
    for (row, expected) in [(3, "\tone"), (4, "\ttwo"), (5, "\tend")] {
        assert_copies(&mut grid, (row, 0), (row, u32::MAX), expected);
    }
    assert_copies(&mut grid, (3, 0), END, "\tone\n\ttwo\n\tend");
    let mut stack = markdown(table, 8);
    assert_copies(&mut stack, (3, 0), (4, u32::MAX), "\ttwo");
    assert_copies(&mut stack, (6, 0), (7, u32::MAX), "\tend");
    let mut header = markdown("| | A | B |\n|-|-|-|\n| x | y | z |", 60);
    assert_copies(&mut header, (1, 0), (1, u32::MAX), "\tA\tB");
}

#[test]
fn a_nested_record_keeps_its_first_tab_from_its_own_border() {
    let quoted = "> | File | Why |\n> |-|-|\n> | | one |\n> | | two |";
    let listed = "- | File | Why |\n  |-|-|\n  | | one |\n  | | two |";
    // The list's marker has a row of its own.
    for (table, row) in [(quoted, 3), (listed, 4)] {
        let mut grid = markdown(table, 60);
        for column in 0..=2 {
            assert_drag(&mut grid, (row, column), (row, u32::MAX), "\tone");
        }
        assert_drag(&mut grid, (row, 3), (row, u32::MAX), "one");
    }
    let mut stack = markdown(quoted, 10);
    assert_drag(&mut stack, (0, 2), (1, u32::MAX), "\tone");
    assert_drag(&mut stack, (0, 3), (1, u32::MAX), "one");
}
