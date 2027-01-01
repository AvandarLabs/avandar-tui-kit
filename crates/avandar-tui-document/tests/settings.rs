//! Settings are made from their defaults, from outside the crate.

use avandar_tui_document::{DocumentSettings, LineOverflow};

#[test]
fn document_settings_have_defaults_and_take_every_value() {
    let mut settings = DocumentSettings::default();
    assert!(settings.has_cursor);
    assert_eq!(settings.text_overflow, LineOverflow::Wrap);
    assert_eq!(settings.preformatted_overflow, LineOverflow::Scroll);
    settings.has_cursor = false;
    settings.text_overflow = LineOverflow::Scroll;
    settings.preformatted_overflow = LineOverflow::Wrap;
    assert_ne!(settings, DocumentSettings::default());
}

#[cfg(feature = "markdown")]
#[test]
fn markdown_settings_have_defaults_and_take_every_value() {
    let mut settings = avandar_tui_document::MarkdownSettings::default();
    assert!(!settings.has_link_addresses);
    settings.has_link_addresses = true;
    assert_ne!(settings, avandar_tui_document::MarkdownSettings::default());
}
