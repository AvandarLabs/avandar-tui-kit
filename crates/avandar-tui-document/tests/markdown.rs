//! What each markdown element looks like.
#![cfg(feature = "markdown")]

mod common;

use avandar_tui_document::{
    Document, DocumentSettings, DocumentState, MarkdownSettings, markdown_to_lines,
};
use avandar_tui_widgets::style::{Palette, Role, Theme, WidthLimit};
use common::{create_view, dark_theme, drawn_rows, line_to_text, lines_to_text};
use ratatui::layout::Size;
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;

const PALETTES: [Palette; 4] = [
    Palette::Dark,
    Palette::Light,
    Palette::Unknown,
    Palette::NoColor,
];

fn render(markdown: &str, width: u16, theme: &Theme) -> Vec<Line<'static>> {
    let settings = MarkdownSettings::default();
    markdown_to_lines(markdown, WidthLimit::Cells(width), theme, &settings)
}

fn rows(markdown: &str, width: u16) -> Vec<String> {
    lines_to_text(&render(markdown, width, &dark_theme()))
}

/// The style of the first span that contains `text`.
fn style_of(lines: &[Line<'_>], text: &str) -> Style {
    let mut spans = lines.iter().flat_map(|line| &line.spans);
    let span = spans.find(|span| span.content.contains(text));
    span.unwrap_or_else(|| panic!("{text} is not drawn")).style
}

#[test]
fn headings_have_blank_rows_around_them() {
    let markdown = "before\n\n# One\n## Two\ntext\n### Three\n";
    let expected = ["before", "", "One", "", "Two", "", "text", "", "Three"];
    assert_eq!(rows(markdown, 20), expected);
}

#[test]
fn headings_differ_without_colors() {
    let markdown = "# One\n\n## Two\n\n### Three\n\n###### Six";
    for palette in PALETTES {
        let theme = Theme::from_palette(palette);
        let lines = render(markdown, 20, &theme);
        let heading = theme.style(Role::Heading);
        let deeper = Modifier::BOLD | Modifier::ITALIC;
        let deeper = theme.style(Role::Accent).add_modifier(deeper);
        let underlined = heading.add_modifier(Modifier::UNDERLINED);
        assert_eq!(style_of(&lines, "One"), underlined);
        assert_eq!(style_of(&lines, "Two"), heading);
        assert_eq!(style_of(&lines, "Three"), deeper);
        assert_eq!(style_of(&lines, "Six"), deeper);
    }
}

#[test]
fn inline_styles_add_up_and_end() {
    let markdown = "a **b *c ~~d~~ e* f** g";
    for palette in PALETTES {
        let lines = render(markdown, 40, &Theme::from_palette(palette));
        let bold = Modifier::BOLD;
        let italic = bold | Modifier::ITALIC;
        let expected = [
            ("a ", Modifier::empty()),
            ("b ", bold),
            ("c ", italic),
            ("d", italic | Modifier::CROSSED_OUT),
            (" e", italic),
            (" f", bold),
            (" g", Modifier::empty()),
        ];
        let line = &lines[0];
        for (text, modifiers) in expected {
            let style = Style::new().add_modifier(modifiers);
            assert_eq!(style_of(std::slice::from_ref(line), text), style, "{text}");
        }
    }
}

#[test]
fn inline_code_has_backticks_only_without_colors() {
    let markdown = "use `a  b` now";
    for palette in PALETTES {
        let theme = Theme::from_palette(palette);
        let lines = render(markdown, 40, &theme);
        let is_marked = palette == Palette::NoColor;
        let expected = if is_marked {
            "use `a  b` now"
        } else {
            "use a  b now"
        };
        assert_eq!(lines_to_text(&lines), [expected]);
        assert_eq!(style_of(&lines, "a  b"), theme.style(Role::Info));
    }
}

#[test]
fn code_blocks_keep_their_blank_lines_and_indentation() {
    let markdown = "text\n\n```rust\nfn a() {\n\n    b();\n}\n```\nafter";
    let expected = [
        "text",
        "",
        "  fn a() {",
        "  ",
        "      b();",
        "  }",
        "",
        "after",
    ];
    assert_eq!(rows(markdown, 40), expected);
    let theme = dark_theme();
    let lines = render(markdown, 40, &theme);
    assert_eq!(style_of(&lines, "b();"), theme.style(Role::Info));
}

#[test]
fn every_kind_of_line_ending_ends_a_code_line() {
    for markdown in ["```\na\rb\n```", "```\r\na\r\nb\r\n```"] {
        assert_eq!(rows(markdown, 20), ["  a", "  b"], "{markdown:?}");
    }
}

#[test]
fn an_unclosed_fence_is_code_to_the_end() {
    assert_eq!(rows("```\na\n\nb", 20), ["  a", "  ", "  b"]);
}

#[test]
fn code_wraps_as_rows_and_scrolls_in_a_view() {
    let markdown = "```\nabcdefgh\n```";
    assert_eq!(rows(markdown, 6), ["  abcd", "  efgh"]);
    let document = Document::from_markdown(markdown, MarkdownSettings::default());
    assert_eq!(drawn_rows(&create_view(document, 6, 3)), ["  abcdefgh"]);
}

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
fn a_quote_in_a_list_and_a_list_in_a_quote() {
    assert_eq!(rows("- a\n  > b b b", 7), ["• a", "  │ b b", "  │ b"]);
    assert_eq!(rows("> - a a a\n> - b", 7), ["│ • a a", "│   a", "│ • b"]);
}

#[test]
fn a_link_is_underlined_and_can_show_its_address() {
    let markdown = "[text](https://a.b) <https://c.d>";
    let theme = dark_theme();
    let lines = render(markdown, 60, &theme);
    assert_eq!(lines_to_text(&lines), ["text https://c.d"]);
    let underlined = theme.style(Role::Accent).add_modifier(Modifier::UNDERLINED);
    assert_eq!(style_of(&lines, "text"), underlined);
    let mut settings = MarkdownSettings::default();
    settings.has_link_addresses = true;
    let lines = markdown_to_lines(markdown, WidthLimit::Cells(60), &theme, &settings);
    assert_eq!(lines_to_text(&lines), ["text (https://a.b) https://c.d"]);
}

#[test]
fn an_image_is_its_alternative_text() {
    let theme = dark_theme();
    let lines = render("![a *cat*](cat.png)", 20, &theme);
    assert_eq!(lines_to_text(&lines), ["a cat"]);
    assert_eq!(style_of(&lines, "a "), theme.style(Role::Muted));
}

#[test]
fn a_rule_is_as_wide_as_the_view() {
    assert_eq!(rows("a\n\n---\n\n> ---", 6), ["a", "", "──────", "│ ────"]);
    let settings = MarkdownSettings::default();
    let lines = markdown_to_lines("---", WidthLimit::Natural, &dark_theme(), &settings);
    assert_eq!(lines_to_text(&lines), ["───"]);
}

#[test]
fn breaks_are_a_space_or_a_new_row() {
    assert_eq!(rows("a\nb  \nc\\\nd", 20), ["a b", "c", "d"]);
}

#[test]
fn raw_html_is_not_drawn() {
    assert_eq!(
        rows("a <b>c</b>\n\n<div>\nd\n</div>\n\ne", 20),
        ["a c", "", "e"]
    );
}

#[test]
fn a_prefix_leaves_one_cell_for_the_text() {
    assert_eq!(rows("> - ab", 2), ["│a", "│b"]);
    assert_eq!(rows("> - ab", 1), ["a", "b"]);
    assert_eq!(rows("- ab", 2), ["•a", " b"]);
}

#[test]
fn natural_rows_neither_wrap_nor_rewrite() {
    let markdown = "- one two three four five \u{2764}\u{FE0F}\n\n```\n\tx\n```";
    let settings = MarkdownSettings::default();
    let lines = markdown_to_lines(markdown, WidthLimit::Natural, &dark_theme(), &settings);
    let expected = ["• one two three four five \u{2764}\u{FE0F}", "", "  \tx"];
    assert_eq!(lines_to_text(&lines), expected);
}

#[test]
fn a_document_keeps_the_markdown_it_was_made_from() {
    let markdown = "# *a*\r\n";
    let document = Document::from_markdown(markdown, MarkdownSettings::default());
    assert_eq!(document.source(), Some(markdown));
    assert_eq!(document.line_text(0), Some("a"));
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
fn an_html_block_ends_the_line_before_it() {
    assert_eq!(rows("- a\n  <!-- c -->\n  b", 10), ["• a", "  b"]);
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
fn a_decoded_line_break_is_a_space() {
    let settings = MarkdownSettings::default();
    for markdown in ["a&#10;b", "a&#13;b", "# a&#10;b"] {
        let lines = markdown_to_lines(markdown, WidthLimit::Natural, &dark_theme(), &settings);
        assert_eq!(lines_to_text(&lines), ["a b"], "{markdown}");
    }
}

#[test]
fn bounded_rows_have_no_control_characters() {
    for markdown in ["a&#27;[31mb", "a&#10;b", "`x`&#27;&#10;"] {
        for row in rows(markdown, 20) {
            assert!(!row.contains(char::is_control), "{markdown}: {row:?}");
        }
    }
}

#[test]
fn an_empty_link_address_is_not_written() {
    let mut settings = MarkdownSettings::default();
    settings.has_link_addresses = true;
    let lines = markdown_to_lines("[t]()", WidthLimit::Cells(20), &dark_theme(), &settings);
    assert_eq!(lines_to_text(&lines), ["t"]);
}

#[test]
fn cells_point_at_their_text_past_nested_markers() {
    let markdown = "> - - ab\n\n10. - [x] cd";
    let document = Document::from_markdown(markdown, MarkdownSettings::default());
    let view = create_view(document.clone(), 30, 10);
    for row in view.rows() {
        let text = document.line_text(row.document_line()).expect("a line");
        let drawn = line_to_text(row.line());
        for (column, character) in (0..).zip(drawn.chars()) {
            if let Some(source) = row.source_at(column) {
                assert_eq!(text[source], character.to_string(), "{drawn:?} {column}");
            }
        }
        assert!(row.source_range().end <= text.len(), "{drawn:?}");
    }
}

#[test]
fn a_row_of_added_signs_alone_never_holds_a_scroll() {
    let theme = Theme::from_palette(Palette::NoColor);
    let settings = MarkdownSettings::default();
    let document = Document::from_markdown("ab\\\n`c`\\\ngh", settings);
    let mut state = DocumentState::new(document, DocumentSettings::default());
    state.lay_out(Size::new(1, 1), &theme);
    assert_eq!(drawn_rows(&state), ["a", "b", "`", "c", "`", "g", "h"]);
    for (step, last_row) in [(1, 6), (-1, 0)] {
        while state.scroll_offset().row != last_row {
            assert_ne!(state.scroll_by(step), 0, "{:?}", state.scroll_offset());
        }
    }
}
