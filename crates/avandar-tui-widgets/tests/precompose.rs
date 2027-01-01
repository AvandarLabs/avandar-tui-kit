//! The crate's table of letters and marks, compared with the Unicode data.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;

use avandar_tui_widgets::style::width::text_to_portable;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::compose;

/// Latin, Greek, Cyrillic and kana.
const BLOCKS: [RangeInclusive<char>; 4] = [
    '\u{C0}'..='\u{24F}',
    '\u{370}'..='\u{52F}',
    '\u{1E00}'..='\u{1FFF}',
    '\u{3040}'..='\u{30FF}',
];

/// Every letter and mark of the blocks that make one character together.
fn derive_pairs() -> BTreeMap<(char, char), char> {
    let mut pairs = BTreeMap::new();
    for character in BLOCKS.into_iter().flatten() {
        let mut parts: Vec<char> = character.nfd().collect();
        let mark = parts.pop().expect("at least one character");
        let letters: Vec<char> = parts.into_iter().nfc().collect();
        if let [letter] = letters[..]
            && compose(letter, mark) == Some(character)
        {
            pairs.insert((letter, mark), character);
        }
    }
    pairs
}

#[test]
fn every_pair_of_the_blocks_is_joined_and_no_other() {
    let pairs = derive_pairs();
    assert!(pairs.contains_key(&('e', '\u{301}')));
    let marks: BTreeSet<char> = pairs.keys().map(|(_, mark)| *mark).collect();
    let letters: BTreeSet<char> = ('A'..='z')
        .chain(BLOCKS.into_iter().flatten())
        .chain(pairs.keys().map(|(letter, _)| *letter))
        // A mark that stands alone draws nothing.
        .filter(|letter| !text_to_portable(&letter.to_string()).is_empty())
        .collect();
    for &letter in &letters {
        for &mark in &marks {
            let source = format!("{letter}{mark}");
            let joined = pairs.get(&(letter, mark)).map(char::to_string);
            let expected = joined.unwrap_or_else(|| source.clone());
            assert_eq!(text_to_portable(&source), expected, "{source:?}");
        }
    }
}

#[test]
fn separated_text_comes_out_as_one_character_each() {
    let text = "Ein \u{DC}bel, S\u{F8}ren \u{E9}t\u{E9}, \u{1EC7} \u{439} \u{1F87} \u{30AC}";
    let separated: String = text.nfd().collect();
    assert_ne!(separated, text);
    assert_eq!(text_to_portable(&separated), text);
}
