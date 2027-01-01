//! Settings are made from their defaults, from outside the crate.

use avandar_tui_document::{DocumentSettings, LineOverflow};

#[test]
fn document_settings_can_be_changed_field_by_field() {
    let mut settings = DocumentSettings::default();
    assert!(settings.has_cursor);
    assert_eq!(settings.text_overflow, LineOverflow::Wrap);
    assert_eq!(settings.preformatted_overflow, LineOverflow::Scroll);
    settings.has_cursor = false;
    settings.text_overflow = LineOverflow::Scroll;
    settings.preformatted_overflow = LineOverflow::Wrap;
    assert_ne!(settings, DocumentSettings::default());
}
