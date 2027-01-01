//! The rewriting rules for text that terminals measure differently, and the
//! clusters a line is drawn with.
//!
//! Text and lines are rewritten by the same rules, and [`portable_clusters`]
//! says what is drawn of them and which source it stands for.

use std::borrow::Cow;
use std::ops::Range;

use ratatui::style::Style;
use ratatui::text::{Line, Span};
use unicode_segmentation::UnicodeSegmentation;

use super::width::{MAX_COUNTED_CELLS, cluster_width, is_past_limit};
use count_span_ends_read::count_span_end_read;

mod count_bytes_read;
pub(super) mod count_span_ends_read;
mod rewrite;
mod rules;
mod settle;
mod stand_in;

pub(super) use rewrite::rewrite;
#[cfg(test)]
pub(super) use rules::cluster_to_portable;

/// One cluster as it is drawn, and the source it stands for.
pub(super) struct PortableCluster<'a> {
    /// What is drawn.
    pub text: Cow<'a, str>,
    /// The cells ratatui counts for it. Never 0 up to 65,535 cells; a longer
    /// cluster, drawn only without such a limit on the width, can count as 0.
    pub width: usize,
    /// Bytes of the source. Clusters that draw nothing are part of the one
    /// before them, or of the first one.
    pub source: Range<usize>,
    /// Where in `source` the first cluster too wide to draw starts, when one
    /// follows what is drawn.
    pub overwide_start: Option<usize>,
    /// The byte of its first character, whose span gives it its style.
    /// `source` may start earlier.
    style_offset: usize,
}

/// The spans of a line as one text, so a cluster split between spans is whole.
pub(super) struct JoinedLine<'a> {
    /// The text of every span, in order.
    pub text: Cow<'a, str>,
    /// Where each span ends in `text`, and its style.
    span_ends: Vec<(usize, Style)>,
}

impl<'a> JoinedLine<'a> {
    /// Joins the spans of `line`, keeping where each one ends.
    pub fn from_line(line: &'a Line<'_>) -> Self {
        let mut end = 0;
        let span_ends = line
            .spans
            .iter()
            .map(|span| {
                end += span.content.len();
                (end, span.style)
            })
            .collect();
        let text = match line.spans.as_slice() {
            [span] => Cow::Borrowed(span.content.as_ref()),
            spans => Cow::Owned(spans.iter().map(|span| span.content.as_ref()).collect()),
        };
        Self { text, span_ends }
    }

    /// What is drawn of the line when no cluster may be wider than `max_width`.
    pub fn clusters(&self, max_width: usize) -> Vec<PortableCluster<'_>> {
        portable_clusters(&self.text, max_width)
    }

    /// `clusters` in the styles of their spans. Neighbors with equal styles
    /// are one span.
    pub fn to_spans(&self, clusters: &[PortableCluster<'_>]) -> Vec<Span<'static>> {
        self.to_spans_from(&mut 0, clusters)
    }

    /// [`Self::to_spans`] for clusters that start in the span at `span_index`
    /// or after it. Leaves there the span of the last one, so rows styled in
    /// order pass each span once.
    pub fn to_spans_from(
        &self,
        span_index: &mut usize,
        clusters: &[PortableCluster<'_>],
    ) -> Vec<Span<'static>> {
        // The clusters are in order, so the span of each is found by walking
        // on from the span of the one before it.
        clusters.iter().fold(Vec::new(), |mut spans, cluster| {
            while self.span_ends.get(*span_index).is_some_and(|(end, _)| {
                count_span_end_read();
                *end <= cluster.style_offset
            }) {
                *span_index += 1;
            }
            let style = self
                .span_ends
                .get(*span_index)
                .map_or_else(Style::new, |(_, style)| *style);
            push_text(&mut spans, &cluster.text, style);
            spans
        })
    }
}

/// `text` at the end of `spans`, in the last span when its style is the same.
pub(super) fn push_text(spans: &mut Vec<Span<'static>>, text: &str, style: Style) {
    match spans.last_mut() {
        _ if text.is_empty() => {}
        Some(last) if last.style == style => last.content.to_mut().push_str(text),
        _ => spans.push(Span::styled(text.to_owned(), style)),
    }
}

/// `spans` as a line with the style and alignment of `source`.
pub(super) const fn create_line_like(
    source: &Line<'_>,
    spans: Vec<Span<'static>>,
) -> Line<'static> {
    Line {
        style: source.style,
        alignment: source.alignment,
        spans,
    }
}

/// What is drawn of `text`, in order: every grapheme of the drawn text as one
/// cluster. A cluster that takes more than `max_width` cells draws nothing,
/// and what it kept apart is joined as the drawn text has it.
pub(super) fn portable_clusters(text: &str, max_width: usize) -> Vec<PortableCluster<'_>> {
    let rewritten = rewrite(text);
    let drawn = rewritten.as_ref().map_or(text, |draft| &draft.text);
    // Only a width ratatui can count leaves a cluster past its count out.
    let is_counted = max_width <= MAX_COUNTED_CELLS;
    let is_too_wide = drawn.graphemes(true).any(|cluster| {
        cluster_width(cluster) > max_width || (is_counted && is_past_limit(cluster))
    });
    let mut clusters = match rewritten {
        _ if is_too_wide => {
            let draft = rewritten.unwrap_or_else(|| rewrite::Draft::from_text(text));
            settle::leave_out_overwide(draft, max_width)
        }
        Some(draft) => draft
            .first_origins()
            .map(|(cluster, origin)| create_cluster(cluster.to_owned(), origin))
            .collect(),
        None => text
            .grapheme_indices(true)
            .map(|(start, cluster)| PortableCluster {
                width: cluster_width(cluster),
                text: Cow::Borrowed(cluster),
                source: start..start,
                overwide_start: None,
                style_offset: start,
            })
            .collect(),
    };
    close_sources(&mut clusters, text.len());
    clusters
}

/// A rewritten cluster, its source still without an end.
fn create_cluster(text: String, origin: rewrite::Origin) -> PortableCluster<'static> {
    PortableCluster {
        width: cluster_width(&text),
        text: Cow::Owned(text),
        source: origin.source_start..origin.source_start,
        overwide_start: None,
        style_offset: origin.style_offset,
    }
}

/// Ends each source where the next one starts. So what draws nothing is part of
/// the cluster before it, and what stands at the start part of the first one.
fn close_sources(clusters: &mut [PortableCluster<'_>], text_len: usize) {
    let mut end = text_len;
    for cluster in clusters.iter_mut().rev() {
        cluster.source.end = end;
        end = cluster.source.start;
    }
    if let Some(first) = clusters.first_mut() {
        first.source.start = 0;
    }
}
