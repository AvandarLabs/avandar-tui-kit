//! What each markdown element looks like.
#![cfg(feature = "markdown")]

#[path = "../common/mod.rs"]
mod common;

mod containers;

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
fn an_html_block_ends_the_line_before_it() {
    assert_eq!(rows("- a\n  <!-- c -->\n  b", 10), ["• a", "  b"]);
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
