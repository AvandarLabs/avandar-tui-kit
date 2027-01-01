//! Lists, quotes and the markers they draw.

use super::*;

#[test]
fn lists_have_markers_and_indent_what_follows() {
    let markdown = "- one two three\n- b\n  - c\n    1. d\n\nafter";
    let expected = [
        "• one two",
        "  three",
        "• b",
        "  • c",
        "    1. d",
        "",
        "after",
    ];
    assert_eq!(rows(markdown, 10), expected);
}

#[test]
fn ordered_lists_count_from_their_start() {
    assert_eq!(
        rows("9. a\n1. b b b", 6),
        ["9. a", "10. b", "    b", "    b"]
    );
}

#[test]
fn a_loose_item_indents_its_second_paragraph() {
    assert_eq!(rows("- a\n\n  b\n- c", 10), ["• a", "  b", "• c"]);
}

#[test]
fn tasks_show_what_is_done() {
    assert_eq!(rows("- [x] a\n- [ ] b", 20), ["• [x] a", "• [ ] b"]);
    let theme = dark_theme();
    let lines = render("- [x] a", 20, &theme);
    assert_eq!(style_of(&lines, "• [x] "), theme.style(Role::Muted));
}

#[test]
fn items_without_text_keep_their_marker() {
    assert_eq!(rows("-\n- a", 10), ["• ", "• a"]);
    assert_eq!(rows("- - a", 10), ["• ", "  • a"]);
    assert_eq!(rows("- ```\n  a\n  ```", 10), ["•   a"]);
}

#[test]
fn quotes_have_a_bar_for_every_level() {
    let markdown = "> one two three\n>\n> b\n> > c\n\nafter";
    let expected = [
        "│ one two",
        "│ three",
        "│ ",
        "│ b",
        "│ ",
        "│ │ c",
        "",
        "after",
    ];
    assert_eq!(rows(markdown, 9), expected);
    let theme = dark_theme();
    let lines = render("> a", 9, &theme);
    assert_eq!(style_of(&lines, "│"), theme.style(Role::Muted));
}

#[test]
fn quotes_in_lists_and_lists_in_quotes_keep_both_prefixes() {
    assert_eq!(rows("- a\n  > b b b", 7), ["• a", "  │ b b", "  │ b"]);
    assert_eq!(rows("> - a a a\n> - b", 7), ["│ • a a", "│   a", "│ • b"]);
}

#[test]
fn a_row_covers_the_marker_it_draws() {
    // An item without text, and a marker that wraps.
    for (markdown, width) in [("-", 10), ("- [x] ab", 3)] {
        let document = Document::from_markdown(markdown, MarkdownSettings::default());
        let view = create_view(document, width, 5);
        let row = &view.rows()[0];
        let drawn = row.source_at(0).expect("the marker is text");
        assert!(row.source_range().end >= drawn.end, "{markdown}: {row:?}");
    }
}

#[test]
fn a_blank_row_in_a_quote_leaves_the_marker_for_the_item() {
    for (marker, drawn) in [("- ", "• "), ("1. ", "1. "), ("- [x] ", "• [x] ")] {
        let item = format!("│ {drawn}b");
        for (before, first) in [("a", "│ a"), ("# a", "│ a"), ("```\n> a\n> ```", "│   a")] {
            let markdown = format!("> {before}\n>\n> {marker}b");
            assert_eq!(rows(&markdown, 20), [first, "│ ", &item], "{markdown}");
        }
    }
}

#[test]
fn a_quoted_item_after_a_code_block_keeps_its_marker() {
    let bullets = "> - ```\n>   x\n>   ```\n> - c";
    assert_eq!(rows(bullets, 20), ["│ •   x", "│ ", "│ • c"]);
    let numbers = "> 1. ```\n>    x\n>    ```\n> 2. c";
    assert_eq!(rows(numbers, 20), ["│ 1.   x", "│ ", "│ 2. c"]);
}

#[test]
fn a_blank_row_in_a_list_says_nothing() {
    let markdown = "- a\n  > - x\n  > ```\n  > y\n  > ```\n  > - z";
    let expected = ["• a", "  │ • x", "  │   y", "  │ ", "  │ • z"];
    assert_eq!(rows(markdown, 20), expected);
    let document = Document::from_markdown(markdown, MarkdownSettings::default());
    assert_eq!(document.line_text(3), Some(""));
}

#[test]
fn a_heading_in_a_quoted_item_has_the_marker() {
    assert_eq!(rows("a\n\n- > # H", 20), ["a", "", "• │ H"]);
}

#[test]
fn a_heading_that_starts_a_container_has_no_blank_row_of_its_own() {
    assert_eq!(rows("a\n\n> ## Note", 20), ["a", "", "│ Note"]);
    assert_eq!(rows("- a\n- ## H", 20), ["• a", "• H"]);
    assert_eq!(rows("> a\n>\n> # H", 20), ["│ a", "│ ", "│ H"]);
}

#[test]
fn a_quote_bar_keeps_its_column_on_blank_rows() {
    let numbered = ["10. a", "    │ H", "    │ ", "    │ b"];
    assert_eq!(rows("10. a\n    > # H\n    > b", 20), numbered);
    let task = ["• [x] a", "      │ H", "      │ ", "      │ b"];
    assert_eq!(rows("- [x] a\n  > # H\n  > b", 20), task);
    let code = ["1. a", "   │   x", "   │ ", "   │ b"];
    let markdown = "1. a\n   > ```\n   > x\n   > ```\n   > b";
    assert_eq!(rows(markdown, 20), code);
    let tight = ["1. a", "   │ q", "   │ • b"];
    assert_eq!(rows("1. a\n   > q\n   > - b", 20), tight);
}

#[test]
fn cells_point_at_their_text_past_nested_markers() {
    let markdown = "> - - ab\n\n10. - [x] cd";
    let document = Document::from_markdown(markdown, MarkdownSettings::default());
    let view = create_view(document.clone(), 30, 10);
    let mut pointed_at = String::new();
    for row in view.rows() {
        let text = document.line_text(row.document_line()).expect("a line");
        let drawn = line_to_text(row.line());
        for (column, character) in (0..).zip(drawn.chars()) {
            if let Some(source) = row.source_at(column) {
                assert_eq!(text[source], character.to_string(), "{drawn:?} {column}");
                pointed_at.push(character);
            }
        }
        assert!(row.source_range().end <= text.len(), "{drawn:?}");
    }
    for word in ["ab", "cd"] {
        assert!(pointed_at.contains(word), "{pointed_at:?}");
    }
}
