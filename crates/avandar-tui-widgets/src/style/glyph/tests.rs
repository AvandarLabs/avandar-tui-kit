//! Tests for finding a character no measurement covers.

use super::*;

#[test]
fn printable_ascii_is_covered() {
    let ascii: String = (' '..='~').collect();
    assert_eq!(find_unmeasured_glyph(&ascii), None);
    assert_eq!(find_unmeasured_glyph(""), None);
}

#[test]
fn the_first_uncovered_character_is_the_answer() {
    assert_eq!(find_unmeasured_glyph("▸ Up/Down ↑↓"), Some('↑'));
    assert_eq!(find_unmeasured_glyph("a\tb"), Some('\t'));
    assert_eq!(find_unmeasured_glyph("▎│…"), None);
}
