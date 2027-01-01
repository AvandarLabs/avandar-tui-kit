//! Settings are made from their defaults, from outside the crate.

use avandar_tui_document::{DocumentSettings, LineOverflow, LogSettings, TailSettings};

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

#[test]
fn log_settings_can_be_changed_field_by_field() {
    let mut settings = LogSettings::default();
    assert_eq!(settings.max_lines, 10_000);
    assert_eq!(settings.overflow, LineOverflow::Wrap);
    settings.max_lines = 5;
    settings.overflow = LineOverflow::Scroll;
    assert_ne!(settings, LogSettings::default());
}

#[test]
fn tail_settings_can_be_changed_field_by_field() {
    let mut settings = TailSettings::default();
    assert_eq!((settings.max_bytes, settings.max_lines), (262_144, 2_000));
    settings.max_bytes = 100;
    settings.max_lines = 5;
    assert_ne!(settings, TailSettings::default());
}
