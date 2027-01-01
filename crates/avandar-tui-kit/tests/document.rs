//! The umbrella document feature exposes the standalone document crate.
#![cfg(feature = "document")]

use avandar_tui_kit::{
    document::{Document, DocumentSettings, DocumentState, PathStyle, Target},
    widgets::style::{Palette, Theme, WidthLimit},
};

#[test]
fn a_document_draws_with_the_umbrella_theme() {
    let theme = Theme::from_palette(Palette::NoColor);
    let document = Document::from_text("read");
    let lines = document.to_lines(WidthLimit::Cells(4), &theme);
    assert_eq!(lines[0].to_string(), "read");
}

#[test]
fn umbrella_document_reexport_is_usable() {
    let document = Document::from_text("src/main.rs:12");
    let state = DocumentState::new(document, DocumentSettings::default());
    assert_eq!(state.token_under_cursor(), Some("src/main.rs:12"));
    assert!(matches!(
        state.target_under_cursor(PathStyle::Posix),
        Some(Target::Path(target)) if target.line == Some(12)
    ));
}
