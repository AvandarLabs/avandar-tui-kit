//! The glyphs that markdown adds.

use avandar_tui_widgets::style::{cell_width, find_unmeasured_glyph};

use super::{HORIZONTAL_LINE, containers};

#[test]
fn every_glyph_is_one_measured_cell() {
    let drawn = [containers::QUOTE_BAR, containers::BULLET, HORIZONTAL_LINE];
    for glyph in drawn {
        assert_eq!(find_unmeasured_glyph(glyph), None, "{glyph}");
        assert_eq!(cell_width(glyph), glyph.chars().count(), "{glyph}");
    }
}
