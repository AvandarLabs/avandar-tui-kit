//! How many cells text takes, and text every terminal gives the same cells.
//!
//! [`cell_width`] counts what ratatui does when it places text in a buffer,
//! cluster by cluster, so a width that was measured and a width that is drawn
//! never differ. A crate of this workspace that does not depend on this one
//! sums the same itself.
//!
//! Terminals disagree on some clusters: a joined family takes 2 cells in one
//! and 8 in another. [`text_to_portable`] rewrites those for drawing. Text that
//! is stored, edited or copied keeps its original clusters.

use std::borrow::Cow;

use ratatui::buffer::CellWidth;
use ratatui::text::Line;
use unicode_segmentation::UnicodeSegmentation;

use super::portable::{JoinedLine, create_line_like, rewrite};

#[cfg(test)]
mod tests;

/// The cells `text` takes, grapheme cluster by grapheme cluster, as ratatui
/// places them.
#[must_use]
pub fn cell_width(text: &str) -> usize {
    text.graphemes(true).map(cluster_width).sum()
}

/// `text` with the clusters terminals disagree on rewritten. Borrows when
/// there is nothing to rewrite.
///
/// ```
/// use avandar_tui_widgets::style::width::text_to_portable;
///
/// // A family is drawn as its first person, a heart without its selector.
/// assert_eq!(
///     text_to_portable("\u{1F468}\u{200D}\u{1F467} \u{2764}\u{FE0F}"),
///     "\u{1F468} \u{2764}"
/// );
/// ```
#[must_use]
pub fn text_to_portable(text: &str) -> Cow<'_, str> {
    let is_plain = text.bytes().all(|byte| matches!(byte, b' '..=b'~'));
    if is_plain {
        return Cow::Borrowed(text);
    }
    rewrite(text).map_or(Cow::Borrowed(text), |draft| Cow::Owned(draft.text))
}

/// `line` made portable as one text. A cluster split between spans is one
/// cluster, in the style of the span that holds its first character. Spans
/// left without text are dropped.
#[must_use]
pub fn line_to_portable(line: &Line<'_>) -> Line<'static> {
    let joined = JoinedLine::from_line(line);
    create_line_like(line, joined.to_spans(&joined.clusters(usize::MAX)))
}

/// How wide a part may lay its rows out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidthLimit {
    /// As wide as the content needs, for output that is not a screen. The
    /// app's text is written as it was given.
    Natural,
    /// At most this many cells, with the text made portable.
    Cells(u16),
}

/// The most cells ratatui counts. Its width of a longer cluster wraps around.
pub(super) const MAX_COUNTED_CELLS: usize = u16::MAX as usize;

/// The cells of each character of `cluster`, added up. Most clusters take no
/// more than this, but not all: a quotation mark and a variation selector,
/// U+2018 U+FE01, take one cell more.
pub(super) fn sum_character_widths(cluster: &str) -> usize {
    cluster
        .chars()
        .map(|character| cluster_width(character.encode_utf8(&mut [0; 4])))
        .sum()
}

/// Whether `cluster` may take more cells than ratatui counts.
pub(super) fn is_past_limit(cluster: &str) -> bool {
    // No character takes more cells than bytes.
    cluster.len() > MAX_COUNTED_CELLS && sum_character_widths(cluster) > MAX_COUNTED_CELLS
}

/// The cells ratatui gives one cluster. It leaves out a cluster with a control
/// character, and its own measure asserts on one.
pub(super) fn cluster_width(cluster: &str) -> usize {
    if cluster.contains(char::is_control) {
        0
    } else {
        usize::from(cluster.cell_width())
    }
}
