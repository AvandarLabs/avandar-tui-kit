//! The rules applied to a whole text until it no longer changes, with the way
//! from every character back to its source.
//!
//! One pass rewrites every cluster at once. Leaving something out can bring
//! characters together into a new cluster, which the next pass sees. The first
//! pass leaves out all that takes no cells and the joiners of every emoji, and
//! replaces control characters with a space. The second can only meet clusters
//! made of its results, and the one such change that moves a boundary is a
//! skin tone leaving an emoji, which lets two regional indicators pair. Pairs
//! of those are stable.
//!
//! ratatui's width is a `u16`, so it can wrap to 0 for a cluster of more
//! cells. A cluster whose characters take more than 65,535 cells is not left
//! out for measuring 0.

use unicode_segmentation::UnicodeSegmentation;

use super::rules::{cluster_to_portable, is_variation_selector};

/// Where a character of rewritten text comes from, in the original.
#[derive(Debug, Clone, Copy)]
pub struct Origin {
    /// The first byte of the source it stands for. The source ends where that
    /// of the next drawn cluster starts.
    pub source_start: usize,
    /// The byte of the character whose span gives it its style.
    pub style_offset: usize,
}

/// Rewritten text, and the origin of each of its characters.
pub struct Draft {
    /// The text as far as it is rewritten.
    pub text: String,
    /// One for each character of `text`, in order.
    pub origins: Vec<Origin>,
}

/// `text` rewritten until no rule changes it. `None` when none does.
pub fn rewrite(text: &str) -> Option<Draft> {
    (!is_stable(text)).then(|| Draft::from_text(text).into_stable())
}

/// Whether no rule changes any cluster of `text`.
fn is_stable(text: &str) -> bool {
    text.graphemes(true)
        .all(|cluster| cluster_to_portable(cluster) == cluster)
}

impl Draft {
    /// `text` as it is, every character its own origin.
    pub fn from_text(text: &str) -> Self {
        let origins = text
            .char_indices()
            .map(|(offset, _)| Origin {
                source_start: offset,
                style_offset: offset,
            })
            .collect();
        Self {
            text: text.to_owned(),
            origins,
        }
    }

    /// Passes over the text until one changes nothing.
    pub fn into_stable(mut self) -> Self {
        while !is_stable(&self.text) {
            self = self.rewritten();
        }
        self
    }

    /// `other` at the end of this text.
    pub fn append(&mut self, other: &Self) {
        self.text.push_str(&other.text);
        self.origins.extend_from_slice(&other.origins);
    }

    /// Splits off the text from byte `start` on, with its origins.
    pub fn split_off(&mut self, start: usize) -> Self {
        let text = self.text.split_off(start);
        let origins = self.origins.split_off(self.text.chars().count());
        Self { text, origins }
    }

    /// One draft for each grapheme of the text as a whole.
    pub fn into_clusters(self) -> impl DoubleEndedIterator<Item = Self> {
        let mut origins = self.origins.as_slice();
        let clusters: Vec<Self> = self
            .text
            .graphemes(true)
            .map(|cluster| {
                let (own_origins, remaining_origins) = origins.split_at(cluster.chars().count());
                origins = remaining_origins;
                Self {
                    text: cluster.to_owned(),
                    origins: own_origins.to_vec(),
                }
            })
            .collect();
        clusters.into_iter()
    }

    /// Each grapheme of the text as a whole, with the origin of its first
    /// character.
    pub fn first_origins(&self) -> impl Iterator<Item = (&str, Origin)> {
        let mut num_characters_before = 0;
        self.text.graphemes(true).map(move |cluster| {
            let origin = self.origins[num_characters_before];
            num_characters_before += cluster.chars().count();
            (cluster, origin)
        })
    }

    /// One pass: every cluster rewritten.
    fn rewritten(&self) -> Self {
        let mut rewritten_draft = Self {
            text: String::with_capacity(self.text.len()),
            origins: Vec::with_capacity(self.origins.len()),
        };
        let mut origins = self.origins.as_slice();
        for cluster in self.text.graphemes(true) {
            let (own_origins, remaining_origins) = origins.split_at(cluster.chars().count());
            origins = remaining_origins;
            rewritten_draft.push_rewritten(cluster, own_origins);
        }
        rewritten_draft
    }

    /// The portable form of `cluster`. A character that stays keeps its origin.
    /// The first drawn one stands for the start of the cluster, which is also
    /// where a replacement belongs.
    fn push_rewritten(&mut self, cluster: &str, origins: &[Origin]) {
        let drawn = cluster_to_portable(cluster);
        self.text.push_str(&drawn);
        if drawn == cluster {
            self.origins.extend_from_slice(origins);
            return;
        }
        let mut characters = drawn.chars();
        if characters.next().is_none() {
            return;
        }
        let style_offset = cluster
            .chars()
            .zip(origins)
            .find(|(character, _)| !is_variation_selector(*character))
            .map_or(origins[0].style_offset, |(_, origin)| origin.style_offset);
        self.origins.push(Origin {
            style_offset,
            ..origins[0]
        });
        // The rest stayed as they were: a replacement only ever comes first.
        // They are found from the end, each one once.
        let mut sources = cluster
            .chars()
            .rev()
            .zip(origins.iter().rev())
            .take(origins.len() - 1);
        let num_before = self.origins.len();
        self.origins
            .extend(characters.rev().filter_map(|character| {
                sources
                    .find(|(source, _)| *source == character)
                    .map(|(_, origin)| *origin)
            }));
        self.origins[num_before..].reverse();
    }
}
