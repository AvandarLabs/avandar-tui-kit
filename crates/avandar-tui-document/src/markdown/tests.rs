//! The glyphs that markdown adds.

use avandar_tui_widgets::style::{cell_width, find_unmeasured_glyph};

use super::renderer::markdown_to_logical_lines;
use super::{HORIZONTAL_LINE, MarkdownSettings, containers, table};

#[test]
fn every_glyph_is_one_measured_cell() {
    let drawn = [containers::QUOTE_BAR, containers::BULLET, HORIZONTAL_LINE];
    let glyphs = drawn
        .into_iter()
        .chain(table::GLYPHS.into_iter().flatten().copied());
    for glyph in glyphs {
        assert_eq!(find_unmeasured_glyph(glyph), None, "{glyph}");
        assert_eq!(cell_width(glyph), glyph.chars().count(), "{glyph}");
    }
}

#[test]
fn levels_past_the_most_drawn_keep_text_and_bounded_prefixes() {
    let most = containers::MAX_DRAWN_LEVELS;
    for opening in ["- ", "> ", "> - "] {
        let markdown = format!("{}a\\\nb\n\nc", opening.repeat(200));
        let lines = markdown_to_logical_lines(&markdown, MarkdownSettings::default());
        assert!(
            lines.iter().any(|line| line.text.ends_with('a')),
            "{opening}"
        );
        for line in &lines {
            assert!(
                line.prefix.len() <= most + 1,
                "{opening}: {}",
                line.prefix.len()
            );
            assert!(
                line.text.len() <= 4 * most + 8,
                "{opening}: {}",
                line.text.len()
            );
        }
    }
}

#[test]
fn a_deep_item_keeps_its_marker() {
    let markdown = format!("{}a", "- ".repeat(containers::MAX_DRAWN_LEVELS + 3));
    let lines = markdown_to_logical_lines(&markdown, MarkdownSettings::default());
    let last = lines
        .last()
        .map(|line| line.text.as_str())
        .unwrap_or_default();
    let indent = containers::INDENT.repeat(containers::MAX_DRAWN_LEVELS - 1);
    assert_eq!(last, format!("{indent}{}a", containers::BULLET));
}
