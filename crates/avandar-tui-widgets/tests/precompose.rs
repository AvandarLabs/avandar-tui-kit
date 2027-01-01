//! The crate's table of letters and marks, compared with the Unicode data.

use std::collections::BTreeSet;
use std::ops::RangeInclusive;

use avandar_tui_widgets::style::width::text_to_portable;
use avandar_tui_widgets::style::wrap::wrap_line_to_rows;
use ratatui::text::Line;
use unicode_normalization::UnicodeNormalization;

/// Latin, Greek, Cyrillic and kana.
const BLOCKS: [RangeInclusive<char>; 4] = [
    '\u{C0}'..='\u{24F}',
    '\u{370}'..='\u{52F}',
    '\u{1E00}'..='\u{1FFF}',
    '\u{3040}'..='\u{30FF}',
];

/// Every mark that a character of the blocks comes apart into.
fn derive_marks() -> BTreeSet<char> {
    BLOCKS
        .into_iter()
        .flatten()
        .flat_map(|character| character.nfd().skip(1))
        .collect()
}

/// The one character that `source` is in its composed form, when it is one.
fn derive_composed(source: &str) -> Option<String> {
    let composed: String = source.nfc().collect();
    (composed.chars().count() == 1).then_some(composed)
}

/// Whether the character is its own composed form.
fn is_composed(character: char) -> bool {
    std::iter::once(character).nfc().eq([character])
}

#[test]
fn every_pair_of_the_blocks_is_joined_and_no_other() {
    let marks = derive_marks();
    let letters: Vec<char> = ('A'..='z')
        .chain(BLOCKS.into_iter().flatten())
        // A mark that stands alone draws nothing.
        .filter(|letter| !text_to_portable(&letter.to_string()).is_empty())
        .collect();
    let pairs: Vec<(String, Option<String>)> = letters
        .iter()
        .flat_map(|&letter| {
            marks.iter().map(move |&mark| {
                let source = format!("{letter}{mark}");
                // A letter that is not in its composed form is left as it is.
                let joined = derive_composed(&source).filter(|_| is_composed(letter));
                (source, joined)
            })
        })
        .collect();
    let num_joined = pairs.iter().filter(|(_, joined)| joined.is_some()).count();
    let faults: Vec<(String, String)> = pairs
        .into_iter()
        .map(|(source, joined)| {
            let expected = joined.unwrap_or_else(|| source.clone());
            (source, expected)
        })
        .filter(|(source, expected)| text_to_portable(source) != *expected)
        .collect();
    assert!(num_joined > 0);
    assert!(faults.is_empty(), "{} wrong: {faults:?}", faults.len());
    assert_eq!(text_to_portable("q\u{301}"), "q\u{301}");
}

#[test]
fn a_row_selects_the_source_bytes_of_a_composed_letter() {
    for source in [
        "Vie\u{302}\u{323}t",
        "Vi\u{ea}\u{323}t",
        "Vie\u{323}\u{302}t",
    ] {
        let rows = wrap_line_to_rows(&Line::from(source), 10);
        assert_eq!(rows[0].line().to_string(), "Vi\u{1ec7}t");
        assert_eq!(rows[0].source_at(2), 2..source.len() - 1, "{source:?}");
    }
}

#[test]
fn separated_text_comes_out_as_one_character_each() {
    let text = "Ein \u{DC}bel, S\u{F8}ren \u{E9}t\u{E9}, \u{1EC7} \u{439} \u{1F87} \u{30AC}";
    let separated: String = text.nfd().collect();
    assert_ne!(separated, text);
    assert_eq!(text_to_portable(&separated), text);
}
