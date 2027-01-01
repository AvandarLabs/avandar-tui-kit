//! Every glyph the crate draws. The test below checks each of them against
//! the glyphs measured in every supported terminal.

/// Horizontal bars, from one eighth of a cell to a whole one.
pub const HORIZONTAL_EIGHTHS: [char; 8] = [
    '\u{258F}', '\u{258E}', '\u{258D}', '\u{258C}', '\u{258B}', '\u{258A}', '\u{2589}', '\u{2588}',
];

/// Vertical bars, from one eighth of a cell to a whole one.
pub const VERTICAL_EIGHTHS: [char; 8] = [
    '\u{2581}', '\u{2582}', '\u{2583}', '\u{2584}', '\u{2585}', '\u{2586}', '\u{2587}', '\u{2588}',
];

/// A vertical line: the sides of a strip and the edge of a scale.
pub const VERTICAL_LINE: char = '\u{2502}';

/// A horizontal line: the top, the bottom and the header rule of a box.
pub const HORIZONTAL_LINE: char = '\u{2500}';

/// The left end, the crossing and the right end of a box's top rule.
pub const BOX_TOP: [char; 3] = ['\u{250C}', '\u{252C}', '\u{2510}'];
/// The left end, the crossing and the right end of a box's header rule.
pub const BOX_MIDDLE: [char; 3] = ['\u{251C}', '\u{253C}', '\u{2524}'];
/// The left end, the crossing and the right end of a box's bottom rule.
pub const BOX_BOTTOM: [char; 3] = ['\u{2514}', '\u{2534}', '\u{2518}'];

/// The gap between two groups of a table, three cells wide.
pub const GROUP_EDGE: &str = " \u{2502} ";

/// The gap between two subgroups in a table's headings, two cells wide.
pub const SUBGROUP_EDGE: &str = " \u{2502}";

/// One cell of an average.
pub const AVERAGE_DOT: char = '\u{B7}';

/// What stands for a value nobody recorded.
pub const MISSING: &str = "\u{2014}";

/// Drawn for an app's symbol that is not one cell wide.
pub const UNFIT_SYMBOL: char = '?';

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
