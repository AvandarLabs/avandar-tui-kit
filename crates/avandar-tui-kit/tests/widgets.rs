//! The umbrella widgets feature exposes the standalone style module.
#![cfg(feature = "widgets")]

use avandar_tui_kit::widgets::style::width::{cell_width, text_to_portable};
use avandar_tui_kit::widgets::{Palette, Theme};

#[test]
fn umbrella_widgets_reexport_is_usable() {
    let theme = Theme::from_background(None, false);
    assert_eq!(theme.palette(), Palette::Unknown);
    assert_eq!(cell_width(&text_to_portable("e\u{301}t\u{E9}")), 3);
}
