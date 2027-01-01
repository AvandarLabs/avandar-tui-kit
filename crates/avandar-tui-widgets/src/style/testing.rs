//! What the tests of several modules share.

use unicode_segmentation::UnicodeSegmentation;

use super::portable::cluster_to_portable;
use super::width::{MAX_COUNTED_CELLS, cell_width, is_past_limit};

/// Seeded choices, so that a random case can be run again.
pub struct Choices(pub u64);

impl Choices {
    /// A number below `num_choices`.
    pub fn pick(&mut self, num_choices: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        usize::try_from(self.0 >> 32).expect("32 bits") % num_choices
    }

    /// From 1 to `max_pieces` of `pieces`, as one text.
    pub fn join_some(&mut self, pieces: &[&str], max_pieces: usize) -> String {
        let num_pieces = 1 + self.pick(max_pieces);
        (0..num_pieces)
            .map(|_| pieces[self.pick(pieces.len())])
            .collect()
    }
}

/// The rules applied to the whole text until it is stable. The first cluster
/// wider than `width` is then left out and the rules are applied again, until
/// none is too wide.
pub fn reference_drawn(text: &str, width: usize) -> String {
    let mut symbols = text.to_owned();
    loop {
        let rewritten: String = symbols.graphemes(true).map(cluster_to_portable).collect();
        if rewritten != symbols {
            symbols = rewritten;
            continue;
        }
        let too_wide = symbols.grapheme_indices(true).find(|(_, cluster)| {
            cell_width(cluster) > width || (width <= MAX_COUNTED_CELLS && is_past_limit(cluster))
        });
        let Some((start, cluster)) = too_wide else {
            return symbols;
        };
        symbols.replace_range(start..start + cluster.len(), "");
    }
}

/// A long cluster ending in an emoji tag sequence and a joiner, with what is
/// then added to it behind something too wide.
pub fn tag_text(tags: &str) -> String {
    format!(
        "{}\u{1F3F4}{tags}\u{E007F}\u{200D}x{}\u{1F468}b",
        "\u{2122}\u{200D}".repeat(8),
        "\u{FF9E}".repeat(20)
    )
}
