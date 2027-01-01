//! The umbrella markdown feature turns on the document crate and its parser.
#![cfg(feature = "markdown")]

use avandar_tui_kit::document::{Document, MarkdownSettings};

#[test]
fn umbrella_markdown_reexport_is_usable() {
    let document = Document::from_markdown("a **b** c", MarkdownSettings::default());
    assert_eq!(document.line_text(0), Some("a b c"));
}
