//! A short cluster that behaves as a long one does for whatever is added to it.
//!
//! The invariant: for any text added to both, the cluster and its stand-in get
//! the same boundary, the same rewriting and the same change of width. Only the
//! change is the same, not the width itself. It holds for the rules of
//! `unicode-segmentation`, `unicode-width` and ratatui in the versions it was
//! read against, and tests compare against whole clusters. An app may lock
//! other versions, so the tests must be run again when those dependencies move.
//!
//! A stand-in is the first two characters, then the end with repeats left out:
//! the last [`NUM_EXACT`] characters as they are, and before them each mark at
//! most twice between two other characters. A mark takes no cell or extends
//! what is before it. Why that is enough:
//!
//! - The conjunct rule looks back over linkers and other marks to the first
//!   character that is neither, which may itself be a mark. The two of each
//!   mark nearest the end are kept, so what is met first, and whether a linker
//!   comes before it, stay the same.
//! - The pictograph rule does the same, and there one joiner differs from two.
//! - The rules for flags, prepended characters, Hangul and Kirat Rai look at
//!   the last characters. Within the end, only marks and Kirat Rai vowels are
//!   left out, so no flag half is lost, and the last character is kept.
//! - An emoji tag sequence has a width that counts its tags. The longest one is
//!   a flag, three tag digits, four tag letters, the end tag and a joiner. The
//!   nine after the flag are the exact end, and the flag is no mark, so it is
//!   never left out. The first mark before the exact end is always kept, so
//!   nothing missing can bring the flag next to it. Other sequences with a
//!   width of their own are shorter, or pass over marks for which one
//!   occurrence does as well as many.
//! - The Khmer width depends on which marks follow the last coeng, not on how
//!   often.
//! - A run of the Kirat Rai vowels U+16D67 and U+16D68 acts on what is before
//!   it as one sign E when it holds an odd number of them, and as one sign AI
//!   otherwise. So does any part of the run.
//! - Rewriting looks at the first two characters, which are kept, and at
//!   whether what is added joins, which is a boundary.
//! - A stand-in with text added answers as the cluster with that text does, so
//!   later joins get the same answers.

use std::collections::HashMap;

use unicode_segmentation::UnicodeSegmentation;

use super::super::width::cluster_width;
use super::count_bytes_read::count_bytes_read;

/// Up to this many bytes a cluster stands for itself.
const SHORT_BYTES: usize = 64;

/// How many characters are kept from the end as they are: as many as the marks
/// of the longest emoji tag sequence with a width of its own.
const NUM_EXACT: usize = 9;

/// How many characters that are no marks are gathered from the end before a
/// start is joined to it. A margin: the rules look back no further than the
/// first such character, or the two of a flag.
const NUM_LETTERS_KEPT: usize = 8;

#[cfg(test)]
mod tests;

/// `cluster` with its middle left out: its first two characters and its end,
/// as the module describes. The result is one cluster.
pub fn build_stand_in(cluster: &str) -> String {
    if cluster.len() <= SHORT_BYTES {
        return cluster.to_owned();
    }
    let head_len: usize = cluster.chars().take(2).map(char::len_utf8).sum();
    let (head, rest) = cluster.split_at(head_len);
    let mut tail = Tail::default();
    for character in rest.chars().rev() {
        count_bytes_read(character.len_utf8());
        // A start that does not join the head is not far enough back.
        if tail.push(character)
            && tail.num_letters >= NUM_LETTERS_KEPT
            && let Some(shorter) = join_ends(head, &tail.reversed)
        {
            return shorter;
        }
    }
    tail.end_vowels();
    join_ends(head, &tail.reversed).unwrap_or_else(|| cluster.to_owned())
}

/// The end of a cluster, gathered from its last character backwards.
#[derive(Default)]
struct Tail {
    reversed: Vec<char>,
    num_letters: usize,
    /// How often each mark was kept since the last other character.
    marks: HashMap<char, u8>,
    /// In a run of Kirat Rai vowels, whether the number of signs E is odd.
    is_odd_vowel_run: Option<bool>,
}

impl Tail {
    /// Takes the character before what is kept. True when it was added before
    /// the last [`NUM_EXACT`], so that joining the head is worth trying.
    fn push(&mut self, character: char) -> bool {
        if self.reversed.len() < NUM_EXACT {
            if !is_mark(character) {
                self.num_letters += 1;
            }
            self.reversed.push(character);
            return false;
        }
        if matches!(character, VOWEL_E | VOWEL_AI) {
            let is_odd = self.is_odd_vowel_run.get_or_insert(false);
            *is_odd ^= character == VOWEL_E;
            return false;
        }
        self.end_vowels();
        if is_mark(character) {
            let num_kept = self.marks.entry(character).or_default();
            if *num_kept == 2 {
                return false;
            }
            *num_kept += 1;
        } else {
            self.keep_letter();
        }
        self.reversed.push(character);
        true
    }

    /// Keeps the one vowel that stands for the run just passed, if any.
    fn end_vowels(&mut self) {
        if let Some(is_odd) = self.is_odd_vowel_run.take() {
            self.keep_letter();
            self.reversed.push(if is_odd { VOWEL_E } else { VOWEL_AI });
        }
    }

    /// Counts a character that is no mark, after which each mark may be kept
    /// twice again.
    fn keep_letter(&mut self) {
        self.marks.clear();
        self.num_letters += 1;
    }
}

/// The Kirat Rai vowel sign E.
const VOWEL_E: char = '\u{16D67}';
/// The Kirat Rai vowel sign AI.
const VOWEL_AI: char = '\u{16D68}';

/// Whether `character` takes no cell, or extends the cluster before it.
fn is_mark(character: char) -> bool {
    let mut after_letter = [b'x', 0, 0, 0, 0];
    let num_bytes = 1 + character.encode_utf8(&mut after_letter[1..]).len();
    let is_extending = std::str::from_utf8(&after_letter[..num_bytes])
        .is_ok_and(|pair| pair.graphemes(true).nth(1).is_none());
    is_extending || cluster_width(character.encode_utf8(&mut [0; 4])) == 0
}

/// `head` and `reversed_tail` the right way round, when they are one cluster.
fn join_ends(head: &str, reversed_tail: &[char]) -> Option<String> {
    let mut joined = head.to_owned();
    joined.extend(reversed_tail.iter().rev());
    count_bytes_read(joined.len());
    joined.graphemes(true).nth(1).is_none().then_some(joined)
}
