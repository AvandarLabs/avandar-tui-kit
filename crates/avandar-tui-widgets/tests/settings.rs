//! Every settings type can be made and read from another crate, which cannot
//! write one as a literal.
//!
//! Each new settings type gets a test here.

use avandar_tui_widgets::layout::{SplitSettings, SplitSide, TabStripSettings};
use ratatui::layout::Direction;

#[test]
fn split_settings_have_defaults_and_take_every_value() {
    let defaults = SplitSettings::default();
    assert_eq!(defaults.direction, Direction::Horizontal);
    assert_eq!(defaults.primary_percent, 50);
    assert_eq!(defaults.gutter, 0);
    assert_eq!(defaults.primary_side, SplitSide::Start);

    let settings = defaults
        .with_direction(Direction::Vertical)
        .with_primary_percent(30)
        .with_gutter(1)
        .with_primary_side(SplitSide::End);
    assert_eq!(settings.direction, Direction::Vertical);
    assert_eq!(settings.primary_percent, 30);
    assert_eq!(settings.gutter, 1);
    assert_eq!(settings.primary_side, SplitSide::End);
}

#[test]
fn tab_strip_settings_have_defaults_and_take_every_value() {
    let defaults = TabStripSettings::default();
    assert!(defaults.is_numbered);
    assert_eq!(defaults.separator, "  ");
    assert_eq!(defaults.prefix, None);

    let settings = defaults
        .with_numbers(false)
        .with_separator(" · ")
        .with_prefix("view");
    assert!(!settings.is_numbered);
    assert_eq!(settings.separator, " · ");
    assert_eq!(settings.prefix.as_deref(), Some("view"));
}
