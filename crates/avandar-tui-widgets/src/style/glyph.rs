//! The characters every supported terminal was measured to draw in one cell.
//!
//! A part draws nothing else on its own account, so its columns line up in
//! every terminal. A crate that draws runs [`find_unmeasured_glyph`] over its
//! constants in a test.

#[cfg(test)]
mod tests;

/// Every character but printable ASCII that took one cell in all thirteen
/// measured configurations. `tests/measured_glyphs.rs` compares this list with
/// the measurements, in both directions.
#[rustfmt::skip]
const MEASURED: &[char] = &[
    // Punctuation and markers.
    '…', '·', '›', '▸', '▾', '•', '\u{2014}',
    // Light and heavy box drawing.
    '─', '│', '┌', '┐', '└', '┘', '├', '┤', '┬', '┴', '┼',
    '━', '┃', '┏', '┓', '┗', '┛',
    // Horizontal eighths of a cell, then vertical ones, then the full block.
    '▏', '▎', '▍', '▌', '▋', '▊', '▉',
    '▁', '▂', '▃', '▄', '▅', '▆', '▇',
    '█',
    // One Braille dot, all eight, and a private-use icon.
    '\u{2801}', '\u{28FF}', '\u{E0B0}',
    // What portable text is made of: an accented letter, a heart, a flag.
    'é', '\u{2764}', '\u{1F3F3}',
];

/// The first character of `text` that no terminal measurement covers.
///
/// ```
/// use avandar_tui_widgets::style::glyph::find_unmeasured_glyph;
///
/// assert_eq!(find_unmeasured_glyph("▸ open"), None);
/// assert_eq!(find_unmeasured_glyph("✓ done"), Some('✓'));
/// ```
#[must_use]
pub fn find_unmeasured_glyph(text: &str) -> Option<char> {
    text.chars()
        .find(|character| !matches!(character, ' '..='~') && !MEASURED.contains(character))
}
