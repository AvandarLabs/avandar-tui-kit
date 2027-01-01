//! Leaving out the clusters that are wider than a row.
//!
//! What stands on both sides of one is then adjacent, and may be one cluster,
//! which may be too wide in turn. Clusters are therefore kept on a stack, and
//! each one is compared with the last one kept, from left to right. Only
//! clusters that join are segmented and measured again.
//!
//! A kept cluster can grow without getting wider: a consonant under a Khmer
//! coeng takes no cell. It is not read again to join it: a short
//! [`build_stand_in`] answers for it. So a join costs what is added and the
//! stand-in, which grows with the number of different marks, of which there are
//! only so many.

use unicode_segmentation::{GraphemeCursor, GraphemeIncomplete, UnicodeSegmentation};

use super::super::width::{MAX_COUNTED_CELLS, cluster_width, sum_character_widths};
use super::count_bytes_read::count_bytes_read;
use super::rewrite::Draft;
use super::stand_in::build_stand_in;
use super::{PortableCluster, create_cluster};

#[cfg(test)]
mod tests;

/// A cluster that is drawn, as far as the text has been read.
struct Kept {
    draft: Draft,
    width: usize,
    /// The cells of its characters, added up.
    num_character_cells: usize,
    /// What answers for the cluster, once something was compared with it.
    stand_in: Option<String>,
    /// Where the first cluster too wide to draw starts, when one follows.
    overwide_start: Option<usize>,
}

/// The clusters kept so far, none wider than `max_width`.
#[derive(Default)]
struct Settler {
    kept: Vec<Kept>,
    max_width: usize,
}

/// What is drawn of `draft`, which no rule changes, when no cluster may be
/// wider than `max_width`.
pub fn leave_out_overwide(draft: Draft, max_width: usize) -> Vec<PortableCluster<'static>> {
    let mut settler = Settler {
        max_width,
        ..Settler::default()
    };
    for cluster in draft.into_clusters() {
        settler.place(cluster);
    }
    settler
        .kept
        .into_iter()
        .map(|kept| PortableCluster {
            overwide_start: kept.overwide_start,
            ..create_cluster(kept.draft.text, kept.draft.origins[0])
        })
        .collect()
}

impl Settler {
    /// Adds `cluster`, with whatever it forms with the clusters before it.
    fn place(&mut self, cluster: Draft) {
        let mut pending = vec![cluster];
        while let Some(cluster) = pending.pop() {
            // Joining comes first: what is drawn with the cluster before it is
            // as wide as both are together.
            match self.find_joined_stand_in(&cluster.text) {
                Some(short_stand_in) => self.join(short_stand_in, cluster, &mut pending),
                None => self.keep_apart(cluster),
            }
        }
    }

    /// Keeps `cluster` as one of its own, unless it is too wide to draw.
    fn keep_apart(&mut self, cluster: Draft) {
        let width = measure(&cluster.text);
        let num_character_cells = sum_character_widths(&cluster.text);
        if self.is_too_wide(width, num_character_cells) {
            self.leave_out(cluster.origins[0].source_start);
        } else {
            self.kept.push(Kept {
                draft: cluster,
                width,
                num_character_cells,
                stand_in: None,
                overwide_start: None,
            });
        }
    }

    /// Whether a cluster of these measures is too wide to draw.
    const fn is_too_wide(&self, width: usize, num_character_cells: usize) -> bool {
        width > self.max_width || num_character_cells > MAX_COUNTED_CELLS
    }

    /// Notes that a cluster too wide to draw starts at `source_start`.
    fn leave_out(&mut self, source_start: usize) {
        if let Some(last_kept) = self.kept.last_mut() {
            last_kept.overwide_start.get_or_insert(source_start);
        }
    }

    /// The stand-in of the last kept cluster, taken from it, when that cluster
    /// and `next_cluster` are no longer two.
    fn find_joined_stand_in(&mut self, next_cluster: &str) -> Option<String> {
        let last_kept = self.kept.last_mut()?;
        let kept_stand_in = last_kept.stand_in.get_or_insert_with(|| {
            count_bytes_read(last_kept.draft.text.len());
            build_stand_in(&last_kept.draft.text)
        });
        if is_joined(kept_stand_in, next_cluster) {
            last_kept.stand_in.take()
        } else {
            None
        }
    }

    /// Makes one of `added_cluster` and the last kept cluster, which
    /// `short_stand_in` stands for and which it joins. What does not become
    /// part of that one is left in `pending`. When nothing of `added_cluster`
    /// does, it is kept apart, so that each call uses up some of what is
    /// waiting.
    ///
    /// No rule applies to what is made, so nothing is rewritten. Both sides are
    /// stable. A cluster starts with a character that would extend the one
    /// before it only at the start of a text, or after a character that breaks
    /// like a control but takes a cell, such as a line separator. Such a
    /// character always fits a row and is never left out, so what follows it is
    /// still after it and does not join. So an `added_cluster` that joins
    /// starts with no such character: nothing composes across the join, and no
    /// selector or control is left to drop. A stable emoji holds no joiner or
    /// added skin tone, and what joins one is a second flag half, which holds
    /// none either. A joined cluster is never narrower than one cell.
    fn join(&mut self, short_stand_in: String, mut added_cluster: Draft, pending: &mut Vec<Draft>) {
        let Some(mut last_kept) = self.kept.pop() else {
            return;
        };
        let short_len = short_stand_in.len();
        let mut text = short_stand_in;
        text.push_str(&added_cluster.text);
        count_bytes_read(text.len());
        let joined_len = text.graphemes(true).next().map_or(0, str::len);
        // A safeguard, so that placing always ends even if a version of
        // `unicode-segmentation` answers this boundary differently than it
        // answered `is_joined`.
        if joined_len <= short_len {
            text.truncate(short_len);
            last_kept.stand_in = Some(text);
            self.kept.push(last_kept);
            self.keep_apart(added_cluster);
            return;
        }
        let rest_of_cluster = added_cluster.split_off(joined_len - short_len);
        pending.extend(rest_of_cluster.into_clusters().rev());
        let joined = &text[..joined_len];
        let width = (last_kept.width + measure(joined)).saturating_sub(measure(&text[..short_len]));
        let num_character_cells =
            last_kept.num_character_cells + sum_character_widths(&added_cluster.text);
        if self.is_too_wide(width, num_character_cells) {
            self.leave_out(last_kept.draft.origins[0].source_start);
            return;
        }
        last_kept.draft.append(&added_cluster);
        self.kept.push(Kept {
            draft: last_kept.draft,
            width,
            num_character_cells,
            stand_in: Some(build_stand_in(joined)),
            overwide_start: None,
        });
    }
}

/// [`cluster_width`], counting the bytes read.
fn measure(cluster: &str) -> usize {
    count_bytes_read(cluster.len());
    cluster_width(cluster)
}

/// Whether no grapheme boundary lies between `left_cluster`, one whole cluster,
/// and `right_text`. Reads only as far back into `left_cluster` as the rules
/// ask for.
fn is_joined(left_cluster: &str, right_text: &str) -> bool {
    // After a prepended character, the cursor does not look at whether
    // `right_text` breaks like a control.
    if right_text.chars().next().is_some_and(breaks_like_a_control) {
        return false;
    }
    let mut cursor = GraphemeCursor::new(
        left_cluster.len(),
        left_cluster.len() + right_text.len(),
        true,
    );
    loop {
        match cursor.is_boundary(right_text, left_cluster.len()) {
            Ok(is_boundary) => return !is_boundary,
            // Looks back at most over the flag halves, or the marks since the
            // last character that is none. A long stand-in keeps each mark at
            // most twice there, besides its last nine characters.
            // `count_bytes_read` does not count this.
            Err(GraphemeIncomplete::PreContext(end)) => {
                cursor.provide_context(&left_cluster[..end], 0);
            }
            // The other errors are about offsets, which are right here.
            Err(_) => return false,
        }
    }
}

/// Whether there is a boundary before `character` even after a prepended one,
/// which joins whatever else follows it.
fn breaks_like_a_control(character: char) -> bool {
    // U+0600 is a prepended character.
    let mut pair = [0xD8, 0x80, 0, 0, 0, 0];
    let num_bytes = 2 + character.encode_utf8(&mut pair[2..]).len();
    count_bytes_read(num_bytes);
    std::str::from_utf8(&pair[..num_bytes]).is_ok_and(|text| text.graphemes(true).nth(1).is_some())
}
