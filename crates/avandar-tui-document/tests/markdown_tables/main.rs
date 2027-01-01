//! Tables in every width.
#![cfg(feature = "markdown")]

#[path = "../common/mod.rs"]
mod common;

mod cursor;

use avandar_tui_document::{
    Document, DocumentMotion, DocumentOutcome, DocumentRow, DocumentSettings, DocumentState,
    MarkdownSettings, markdown_to_lines,
};
use avandar_tui_widgets::style::{
    Role, WidthLimit, cell_width, text_to_portable, truncate_to_width,
};
use common::{cell, create_view, dark_theme, drawn_rows, line_to_text, lines_to_text, position};
use ratatui::layout::Size;

const FILES: &str = "| File | Status |\n| --- | --- |\n| a.rs | done |\n| b.rs | |";

fn create_table(markdown: &str, width: u16) -> DocumentState {
    let document = Document::from_markdown(markdown, MarkdownSettings::default());
    create_view(document, width, 20)
}

fn rows(markdown: &str, width: u16) -> Vec<String> {
    drawn_rows(&create_table(markdown, width))
}

#[test]
fn a_table_has_borders_and_a_line_under_its_header() {
    let expected = [
        "┌──────┬────────┐",
        "│ File │ Status │",
        "├──────┼────────┤",
        "│ a.rs │ done   │",
        "│ b.rs │        │",
        "└──────┴────────┘",
    ];
    assert_eq!(rows(FILES, 30), expected);
    assert_eq!(rows(FILES, 17), expected);
}

#[test]
fn borders_belong_to_the_rows_next_to_them() {
    let state = create_table(FILES, 30);
    let lines: Vec<_> = state
        .rows()
        .iter()
        .map(DocumentRow::document_line)
        .collect();
    assert_eq!(lines, [0, 0, 1, 1, 2, 2]);
    let wrapped: Vec<_> = state.rows().iter().map(DocumentRow::is_wrapped).collect();
    assert_eq!(wrapped, [true, false, true, false, true, false]);
    assert_eq!(state.document().line_text(1), Some("a.rs\tdone"));
}

#[test]
fn columns_are_aligned_and_center_puts_the_odd_cell_on_the_right() {
    let markdown =
        "| left | center | right |\n| :-- | :-: | --: |\n| a | b | c |\n| a | bcd | 界 |";
    let rows = rows(markdown, 40);
    assert_eq!(rows[3], "│ a    │   b    │     c │");
    assert_eq!(rows[4], "│ a    │  bcd   │    界 │");
}

#[test]
fn a_wide_table_cuts_its_widest_column_first() {
    let markdown = "| Id | Title |\n| --- | --- |\n| 12 | a very long title |";
    let expected = [
        "┌────┬─────────┐",
        "│ Id │ Title   │",
        "├────┼─────────┤",
        "│ 12 │ a very… │",
        "└────┴─────────┘",
    ];
    assert_eq!(rows(markdown, 16), expected);
}

#[test]
fn a_cut_cell_is_what_the_shared_function_cuts() {
    for text in [
        "src/version.rs",
        "界界界界",
        "e\u{301}e\u{301}e\u{301}",
        "a\u{200B}bcdef",
    ] {
        let markdown = format!("| x |\n| --- |\n| {text} |");
        for width in 5..14 {
            let row = &rows(&markdown, width)[3];
            let shown = row
                .trim_start_matches("│ ")
                .trim_end_matches('│')
                .trim_end();
            let expected = truncate_to_width(text, usize::from(width) - 4);
            assert_eq!(shown, expected, "{text:?} at {width}");
        }
    }
}

#[test]
fn a_table_without_room_becomes_one_line_per_cell() {
    let markdown = "| File | Status |\n| --- | --- |\n| a.rs | is done |\n| b.rs | |";
    let expected = [
        "File:", "a.rs", "Status:", "is done", "", "File:", "b.rs", "Status:",
    ];
    let rows = rows(markdown, 8);
    let shown: Vec<_> = rows.iter().map(|row| row.trim_end()).collect();
    assert_eq!(shown, expected);
}

#[test]
fn a_header_alone_is_shown_in_every_form() {
    let markdown = "| File | Status |\n| --- | --- |";
    assert_eq!(rows(markdown, 30).len(), 3);
    assert_eq!(rows(markdown, 30)[1], "│ File │ Status │");
    assert_eq!(rows(markdown, 8), ["File", "Status"]);
}

#[test]
fn a_row_with_missing_cells_gets_empty_ones() {
    let markdown = "| a | b |\n| --- | --- |\n| c |";
    assert_eq!(rows(markdown, 20)[3], "│ c │   │");
}

#[test]
fn no_row_is_wider_than_the_limit_at_any_width() {
    let markdown = "> | File | 界 | c |\n> | --- | --- | --- |\n> | src/version.rs | 界界界 | |";
    let settings = MarkdownSettings::default();
    for width in 1..40 {
        let limit = WidthLimit::Cells(width);
        for row in markdown_to_lines(markdown, limit, &dark_theme(), &settings) {
            let text = line_to_text(&row);
            assert!(
                cell_width(&text) <= usize::from(width),
                "{text:?} at {width}"
            );
        }
    }
}

#[test]
fn natural_tables_keep_every_character() {
    let markdown = "| a |\n| --- |\n| \u{2764}\u{FE0F} long enough |";
    let settings = MarkdownSettings::default();
    let lines = markdown_to_lines(markdown, WidthLimit::Natural, &dark_theme(), &settings);
    let rows = lines_to_text(&lines);
    assert_eq!(rows[3], "│ \u{2764}\u{FE0F} long enough │");
    assert_eq!(cell_width(&rows[0]), cell_width(&rows[3]));
}

#[test]
fn the_header_stands_out_and_the_border_recedes() {
    let theme = dark_theme();
    let state = create_table(FILES, 30);
    let spans = &state.rows()[1].line().spans;
    let style_of = |text: &str| {
        spans
            .iter()
            .find(|span| span.content == text)
            .unwrap()
            .style
    };
    assert_eq!(style_of("File"), theme.style(Role::Heading));
    assert_eq!(style_of("│"), theme.style(Role::Muted));
}

#[test]
fn inline_styles_in_a_cell_are_dropped() {
    let markdown = "| a |\n| --- |\n| **b** `c` [d](https://e.f) |";
    assert_eq!(rows(markdown, 30)[3], "│ b c d │");
    let mut settings = MarkdownSettings::default();
    settings.has_link_addresses = true;
    let limit = WidthLimit::Cells(40);
    let lines = markdown_to_lines(markdown, limit, &dark_theme(), &settings);
    assert_eq!(line_to_text(&lines[3]), "│ b c d (https://e.f) │");
}

#[test]
fn a_table_in_a_list_item_or_a_quote_keeps_its_cells() {
    let item = "- | a | b |\n  | --- | --- |\n  | c | d |";
    let state = create_table(item, 30);
    assert_eq!(rows(item, 30)[2], "  │ a │ b │");
    assert_eq!(state.document().line_text(1), Some("a\tb"));
    assert_eq!(rows("> | a |\n> | --- |\n> | c |", 30)[3], "│ │ c │");
}

#[test]
fn a_tab_or_a_break_in_a_cell_keeps_the_grid() {
    let markdown = "| a |\n| --- |\n| b&#9;c&#10;d |";
    let rows = rows(markdown, 30);
    let widths: Vec<_> = rows.iter().map(|row| cell_width(row)).collect();
    assert_eq!(rows.len(), 5, "{rows:?}");
    assert!(widths.iter().all(|width| *width == widths[0]), "{rows:?}");
}

#[test]
fn cells_a_row_does_not_have_take_no_lines() {
    let header = "|h".repeat(64);
    let rule = "|-".repeat(64);
    let markdown = format!("{header}|\n{rule}|\n{}", "|b\n".repeat(50));
    let state = create_table(&markdown, 20);
    assert!(state.rows().len() <= 200, "{}", state.rows().len());
    assert_eq!(state.document().line_text(1), Some("b"));
    // A written empty cell keeps its line.
    let written = "| a | b | c |\n|-|-|-|\n|y||\r\n| z |   |";
    assert_eq!(rows(written, 6), ["a: y", "b: ", "", "a: z", "b: "]);
    assert_eq!(rows(written, 20)[3], "│ y │   │   │");
}

#[test]
fn a_long_header_is_cut_in_each_label() {
    let name = "x".repeat(5000);
    let markdown = format!("| {name} | b |\n|-|-|\n| 1 | 2 |\n| 3 | 4 |");
    let state = create_table(&markdown, 6);
    assert!(state.rows().len() <= 20, "{}", state.rows().len());
    let shown = drawn_rows(&state).concat();
    let expected = format!("{}:", truncate_to_width(&name, 32));
    let num_labels = shown.replace(' ', "").matches(&expected).count();
    assert_eq!(num_labels, 2, "{shown}");

    // Marks that take no cells are bounded by bytes, at a whole cluster.
    let accent = "\u{301}";
    let one_cluster = format!("a{}", accent.repeat(5000));
    let many_clusters = format!("a{}", accent.repeat(50)).repeat(20);
    let kept = format!("a{}", accent.repeat(50)).repeat(2);
    for (name, label) in [
        (one_cluster, "…:".to_owned()),
        (many_clusters, format!("{}…:", text_to_portable(&kept))),
    ] {
        let markdown = format!("| {name} | b |\n|-|-|\n| 1 | 2 |");
        let shown = drawn_rows(&create_table(&markdown, 6)).concat();
        assert!(shown.len() <= 300, "{}", shown.len());
        assert!(shown.replace(' ', "").contains(&label), "{shown}");
    }
}

#[test]
fn stacked_cells_point_at_their_own_text() {
    let state = create_table("| Id | Name |\n|-|-|\n| 1 | alpha beta |", 6);
    assert_eq!(drawn_rows(&state), ["Id: 1", "Name:", "alpha", "beta"]);
    assert_eq!(state.document().line_text(1), Some("1\talpha beta"));
    let rows = state.rows();
    assert_eq!(rows[0].source_at(0), None);
    assert_eq!(rows[0].source_at(4), Some(0..1));
    assert!((0..5).all(|column| rows[1].source_at(column).is_none()));
    assert_eq!(rows[2].source_at(0), Some(2..3));
    assert_eq!(rows[3].source_at(0), Some(8..9));
}
