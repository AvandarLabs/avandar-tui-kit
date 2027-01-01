//! Leaving out the clusters that are wider than a row.
//!
//! What stands on both sides of one is then adjacent, and may be one cluster,
//! which may be too wide in turn. Clusters are therefore kept on a stack, and
//! each one is compared with the last one kept, from left to right. Only
//! clusters that join are segmented and measured again.
//!
//! A kept cluster can grow without getting wider: a consonant under a Khmer
//! coeng takes no cell. It is not read again to join it: a short
//! [`stand_in`] answers for it. So a join costs what is added and the
//! stand-in, which grows with the number of different marks, of which there are
//! only so many.

use unicode_segmentation::{GraphemeCursor, GraphemeIncomplete, UnicodeSegmentation};

use super::super::width::{MAX_COUNTED_CELLS, cluster_width, sum_character_widths};
use super::count_bytes_read::count_bytes_read;
use super::rewrite::Draft;
use super::stand_in::stand_in;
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
                Some(short) => self.join(short, cluster, &mut pending),
                None => self.keep_apart(cluster),
            }
        }
    }

    /// Keeps `cluster` as one of its own, unless it is too wide to draw.
    fn keep_apart(&mut self, cluster: Draft) {
        let width = measure(&cluster.text);
        let num_character_cells = sum_character_widths(&cluster.text);
        if width > self.max_width || num_character_cells > MAX_COUNTED_CELLS {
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

    /// Notes that a cluster too wide to draw starts at `source_start`.
    fn leave_out(&mut self, source_start: usize) {
        if let Some(last) = self.kept.last_mut() {
            last.overwide_start.get_or_insert(source_start);
        }
    }

    /// The stand-in of the last kept cluster, taken from it, when that cluster
    /// and `right` are no longer two.
    fn find_joined_stand_in(&mut self, right: &str) -> Option<String> {
        let last = self.kept.last_mut()?;
        let left = last.stand_in.get_or_insert_with(|| {
            count_bytes_read(last.draft.text.len());
            stand_in(&last.draft.text)
        });
        if is_joined(left, right) {
            last.stand_in.take()
        } else {
            None
        }
    }

    /// Makes one of `added` and the last kept cluster, which `short` stands for
    /// and which it joins. What does not become part of that one is left in
    /// `pending`. When nothing of `added` does, it is kept apart, so that each
    /// call uses up some of what is waiting.
    ///
    /// No rule applies to what is made, so nothing is rewritten. Both sides are
    /// stable. A cluster starts with a character that would extend the one
    /// before it only at the start of a text, or after a character that breaks
    /// like a control but takes a cell, such as a line separator. Such a
    /// character always fits a row and is never left out, so what follows it is
    /// still after it and does not join. So an `added` that joins starts with no
    /// such character: nothing composes across the join, and no selector or
    /// control is left to drop. A stable emoji holds no joiner or added skin
    /// tone, and what joins one is a second flag half, which holds none either.
    /// A joined cluster is never narrower than one cell.
    fn join(&mut self, short: String, mut added: Draft, pending: &mut Vec<Draft>) {
        let Some(mut last) = self.kept.pop() else {
            return;
        };
        let short_len = short.len();
        let mut text = short;
        text.push_str(&added.text);
        count_bytes_read(text.len());
        let joined_len = text.graphemes(true).next().map_or(0, str::len);
        // A safeguard, so that placing always ends even if a version of
        // `unicode-segmentation` answers this boundary differently than it
        // answered `is_joined`.
        if joined_len <= short_len {
            text.truncate(short_len);
            last.stand_in = Some(text);
            self.kept.push(last);
            self.keep_apart(added);
            return;
        }
        let rest = added.split_off(joined_len - short_len);
        pending.extend(rest.into_clusters().rev());
        let joined = &text[..joined_len];
        let width = (last.width + measure(joined)).saturating_sub(measure(&text[..short_len]));
        let num_character_cells = last.num_character_cells + sum_character_widths(&added.text);
        if width > self.max_width || num_character_cells > MAX_COUNTED_CELLS {
            self.leave_out(last.draft.origins[0].source_start);
            return;
        }
        last.draft.append(&added);
        self.kept.push(Kept {
            draft: last.draft,
            width,
            num_character_cells,
            stand_in: Some(stand_in(joined)),
            overwide_start: None,
        });
    }
}

fn measure(cluster: &str) -> usize {
    count_bytes_read(cluster.len());
    cluster_width(cluster)
}

/// Whether no grapheme boundary lies between `left`, one whole cluster, and
/// `right`. Reads only as far back into `left` as the rules ask for.
fn is_joined(left: &str, right: &str) -> bool {
    // After a prepended character, the cursor does not look at whether `right`
    // breaks like a control.
    if right.chars().next().is_some_and(breaks_like_a_control) {
        return false;
    }
    let mut cursor = GraphemeCursor::new(left.len(), left.len() + right.len(), true);
    loop {
        match cursor.is_boundary(right, left.len()) {
            Ok(is_boundary) => return !is_boundary,
            // Looks back at most over the flag halves, or the marks since the
            // last character that is none. A long stand-in keeps each mark at
            // most twice there, besides its last nine characters.
            // `count_bytes_read` does not count this.
            Err(GraphemeIncomplete::PreContext(end)) => cursor.provide_context(&left[..end], 0),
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
