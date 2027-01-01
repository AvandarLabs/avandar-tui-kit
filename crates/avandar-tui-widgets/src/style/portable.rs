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

use super::precompose::compose;
use super::width::cluster_width;

const JOINER: char = '\u{200D}';

/// One cluster as it is drawn, and the source it stands for.
pub(super) struct PortableCluster<'a> {
    /// What is drawn.
    pub text: Cow<'a, str>,
    /// The cells it takes, never 0.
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

    /// The style of the span that holds the byte at `offset`.
    pub fn style_at(&self, offset: usize) -> Style {
        let index = self.span_ends.partition_point(|(end, _)| *end <= offset);
        self.span_ends
            .get(index)
            .map_or_else(Style::new, |(_, style)| *style)
    }

    /// What is drawn of the line when no cluster may be wider than `max_width`.
    pub fn clusters(&self, max_width: usize) -> Vec<PortableCluster<'_>> {
        portable_clusters(&self.text, max_width)
    }

    /// `clusters` in the styles of their spans. Neighbors with equal styles
    /// are one span.
    pub fn to_spans(&self, clusters: &[PortableCluster<'_>]) -> Vec<Span<'static>> {
        clusters.iter().fold(Vec::new(), |mut spans, cluster| {
            let style = self.style_at(cluster.style_offset);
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

/// What is drawn of `text`, in order. A cluster that takes no cells, or more
/// than `max_width`, draws nothing.
pub(super) fn portable_clusters(text: &str, max_width: usize) -> Vec<PortableCluster<'_>> {
    let mut clusters = Vec::new();
    // Whether something was rewritten or left out just before. Its two sides
    // may now belong together, as may a rewritten cluster and the one before.
    let mut is_at_seam = false;
    for (start, cluster) in text.grapheme_indices(true) {
        let drawn = cluster_to_portable(cluster);
        let is_rewritten = drawn != cluster;
        let whole_cluster = PortableCluster {
            width: cluster_width(&drawn),
            text: drawn,
            source: start..start + cluster.len(),
            overwide_start: None,
            style_offset: start,
        };
        let whole_cluster = if is_at_seam || is_rewritten {
            join_to_last(&mut clusters, whole_cluster)
        } else {
            whole_cluster
        };
        let is_drawn = push_cluster(&mut clusters, whole_cluster, max_width);
        is_at_seam = is_rewritten || !is_drawn;
    }
    clusters
}

/// `cluster`, or the last of `clusters` and `cluster` as one when they are one
/// cluster now that nothing is between them.
fn join_to_last<'a>(
    clusters: &mut Vec<PortableCluster<'a>>,
    cluster: PortableCluster<'a>,
) -> PortableCluster<'a> {
    let Some(last) = clusters.last() else {
        return cluster;
    };
    let concatenated_text = format!("{}{}", last.text, cluster.text);
    if concatenated_text.graphemes(true).nth(1).is_some() {
        return cluster;
    }
    let text = cluster_to_portable(&concatenated_text).into_owned();
    // Nothing drawn was added, so what is too wide still follows the drawn text.
    let overwide_start = last.overwide_start.filter(|_| cluster.text.is_empty());
    let joined = PortableCluster {
        width: cluster_width(&text),
        text: Cow::Owned(text),
        source: last.source.start..cluster.source.end,
        overwide_start,
        style_offset: last.style_offset,
    };
    clusters.pop();
    joined
}

/// Adds `cluster`, or gives its source to the one before it when it draws
/// nothing. Returns whether it is drawn.
fn push_cluster<'a>(
    clusters: &mut Vec<PortableCluster<'a>>,
    mut cluster: PortableCluster<'a>,
    max_width: usize,
) -> bool {
    let is_drawn = (1..=max_width).contains(&cluster.width);
    match clusters.last_mut() {
        Some(last) if !is_drawn => {
            if cluster.width > max_width {
                last.overwide_start.get_or_insert(cluster.source.start);
            }
            last.source.end = cluster.source.end;
        }
        None if is_drawn => cluster.source.start = 0,
        _ => {}
    }
    if is_drawn {
        clusters.push(cluster);
    }
    is_drawn
}

/// One cluster rewritten so that terminals agree on its width. Empty when it
/// takes no cells.
pub(super) fn cluster_to_portable(cluster: &str) -> Cow<'_, str> {
    let cluster = cluster.trim_start_matches(is_variation_selector);
    let Some(first) = cluster.chars().next() else {
        return Cow::Borrowed("");
    };
    if cluster.contains(char::is_control) {
        return Cow::Borrowed(" ");
    }
    if is_emoji(first) && cluster.contains(JOINER) {
        let unjoined = cluster.replace(JOINER, "");
        // Still one cluster, so its joiners joined nothing.
        if unjoined.graphemes(true).nth(1).is_none() {
            return Cow::Owned(cluster_to_portable(&unjoined).into_owned());
        }
        return Cow::Borrowed(&cluster[..first.len_utf8()]);
    }
    let is_dropped = |character: char| {
        is_variation_selector(character)
            || (is_emoji(first) && !is_skin_tone(first) && is_skin_tone(character))
    };
    let text = if cluster.contains(is_dropped) {
        Cow::Owned(cluster.replace(is_dropped, ""))
    } else {
        Cow::Borrowed(cluster)
    };
    if cluster_width(&text) == 0 {
        return Cow::Borrowed("");
    }
    join_marks(&text).map_or(text, Cow::Owned)
}

/// `text` with its first letter and the marks after it as one character, as
/// far as there is one. `None` when there is none.
fn join_marks(text: &str) -> Option<String> {
    let mut rest = text.chars();
    let first = rest.next()?;
    let mut letter = first;
    while let Some(joined) = rest.clone().next().and_then(|mark| compose(letter, mark)) {
        letter = joined;
        rest.next();
    }
    (letter != first).then(|| format!("{letter}{}", rest.as_str()))
}

/// Whether a cluster that starts with this character is an emoji. Letters are
/// left out: Indic scripts use the same joiner to shape them.
const fn is_emoji(first: char) -> bool {
    matches!(
        first,
        '\u{A9}'
            | '\u{AE}'
            | '\u{2190}'..='\u{2BFF}'
            | '\u{3030}'
            | '\u{303D}'
            | '\u{3297}'
            | '\u{3299}'
            | '\u{1F000}'..='\u{1FAFF}'
    )
}

const fn is_variation_selector(character: char) -> bool {
    matches!(character, '\u{FE0E}' | '\u{FE0F}')
}

const fn is_skin_tone(character: char) -> bool {
    matches!(character, '\u{1F3FB}'..='\u{1F3FF}')
}
