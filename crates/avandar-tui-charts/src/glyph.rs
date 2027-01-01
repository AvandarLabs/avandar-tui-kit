//! Every glyph the crate draws. The test below checks each of them against
//! the glyphs measured in every supported terminal.

/// What stands for a value nobody recorded.
pub const MISSING: &str = "\u{2014}";

#[cfg(test)]
mod tests {
    use avandar_tui_widgets::style::glyph::find_unmeasured_glyph;

    /// The characters this file writes as escapes, tests left out.
    fn find_escaped_characters() -> String {
        let source = include_str!("glyph.rs");
        let constants = source.split("#[cfg(test)]").next().unwrap_or_default();
        assert!(constants.is_ascii(), "a glyph is written as an escape");
        constants
            .split("\\u{")
            .skip(1)
            .filter_map(|rest| rest.split_once('}'))
            .filter_map(|(digits, _)| u32::from_str_radix(digits, 16).ok())
            .filter_map(char::from_u32)
            .collect()
    }

    #[test]
    fn every_glyph_is_measured_in_every_terminal() {
        let glyphs = find_escaped_characters();
        assert!(glyphs.contains('\u{2014}'));
        assert_eq!(find_unmeasured_glyph(&glyphs), None);
    }
}
