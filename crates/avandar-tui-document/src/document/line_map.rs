//! A line's text as it goes into the wrapper, with tabs expanded and signs
//! added, and the way back to the text itself.

use std::ops::Range;

use avandar_tui_widgets::style::{Palette, Theme, cell_width, text_to_portable};
use ratatui::style::Style;
use ratatui::text::{Line, Span};

use super::logical_line::LogicalLine;

/// The distance between two tab stops, in cells.
const TAB_WIDTH: usize = 4;

/// A line ready for the wrapper.
#[derive(Default)]
pub struct PreparedLine {
    /// The spans to wrap.
    spans: Vec<Span<'static>>,
    /// Where each part of the prepared text comes from, without gaps.
    parts: Vec<PreparedPart>,
    /// The bytes pushed so far.
    length: usize,
}

/// A run of prepared text.
struct PreparedPart {
    prepared: Range<usize>,
    origin: Origin,
}

/// Where prepared text comes from.
enum Origin {
    /// The same bytes, starting here in the line's text.
    Copied(usize),
    /// All of it stands for this piece of text, as spaces do for a tab.
    Whole(Range<usize>),
    /// The layout added it.
    Added,
}

impl PreparedLine {
    /// The text of `line` after its prefix. Tab stops are counted from the
    /// start of the line's text.
    pub fn from_logical_line(line: &LogicalLine, theme: &Theme) -> Self {
        let mut prepared = Self::default();
        // Include the logical prefix, but never layout-only signs.
        let mut segment_start = 0;
        for piece in &line.pieces {
            let style = piece.style.to_style(theme);
            let is_marked = piece.style.is_code && theme.palette() == Palette::NoColor;
            if is_marked {
                prepared.push_added("`", style);
            }
            prepared.push_with_tabs(&line.text, piece.range.clone(), &mut segment_start, style);
            if is_marked {
                prepared.push_added("`", style);
            }
        }
        prepared
    }

    /// Adds text that is not in the line.
    pub fn push_added(&mut self, text: &str, style: Style) {
        self.push(text.to_owned(), Origin::Added, style);
    }

    /// Adds a piece of the line as it is.
    pub fn push_copied(&mut self, text: &str, source_start: usize, style: Style) {
        self.push(text.to_owned(), Origin::Copied(source_start), style);
    }

    /// Measures each run between tabs once, across style changes. The last
    /// tab ended on a multiple of TAB_WIDTH, so only this run counts.
    fn push_with_tabs(
        &mut self,
        text: &str,
        range: Range<usize>,
        segment_start: &mut usize,
        style: Style,
    ) {
        let mut start = range.start;
        for (tab, _) in text[range.clone()].match_indices('\t') {
            let tab = range.start + tab;
            let before = &text[start..tab];
            self.push_copied(before, start, style);
            let column = cell_width(&text_to_portable(&text[*segment_start..tab]));
            let num_spaces = TAB_WIDTH - column % TAB_WIDTH;
            start = tab + 1;
            self.push(" ".repeat(num_spaces), Origin::Whole(tab..start), style);
            *segment_start = start;
        }
        let rest = &text[start..range.end];
        self.push_copied(rest, start, style);
    }

    fn push(&mut self, text: String, origin: Origin, style: Style) {
        if text.is_empty() {
            return;
        }
        let start = self.length;
        self.length += text.len();
        self.parts.push(PreparedPart {
            prepared: start..self.length,
            origin,
        });
        self.spans.push(Span::styled(text, style));
    }

    /// The line to wrap. Offsets of its rows are what the other methods take.
    pub fn take_line(&mut self) -> Line<'static> {
        Line::from(std::mem::take(&mut self.spans))
    }

    /// The parts of the prepared text inside `prepared`, cut to it.
    pub fn sources_in(&self, prepared: Range<usize>) -> impl Iterator<Item = PreparedSource> + '_ {
        let first = self
            .parts
            .partition_point(|part| part.prepared.end <= prepared.start);
        self.parts[first..]
            .iter()
            .take_while(move |part| part.prepared.start < prepared.end)
            .map(move |part| {
                let start = part.prepared.start.max(prepared.start);
                let end = part.prepared.end.min(prepared.end);
                PreparedSource::from_part(part, start..end)
            })
    }

    /// The text a prepared range stands for. `None` when all of it was added.
    pub fn to_source(&self, prepared: Range<usize>) -> Option<Range<usize>> {
        let mut sources = self
            .sources_in(prepared)
            .filter_map(|source| source.to_range());
        let first = sources.next()?;
        let end = sources.last().map_or(first.end, |last| last.end);
        Some(first.start..end)
    }

    /// Where the first text at or after a prepared offset starts, or `None`
    /// when only added text follows.
    pub fn source_start_from(&self, prepared: usize) -> Option<usize> {
        self.sources_in(prepared..self.length)
            .find_map(|source| source.to_range())
            .map(|range| range.start)
    }
}

/// What a run of prepared text stands for.
pub enum PreparedSource {
    /// These bytes, one for one.
    Copied(Range<usize>),
    /// This piece as a whole, drawn as `num_bytes` spaces.
    Whole {
        /// The piece of text.
        source: Range<usize>,
        /// The length of what is drawn for it.
        num_bytes: usize,
    },
    /// Nothing, for this many bytes.
    Added(usize),
}

impl PreparedSource {
    fn from_part(part: &PreparedPart, prepared: Range<usize>) -> Self {
        let num_bytes = prepared.len();
        match &part.origin {
            Origin::Copied(source_start) => {
                let start = source_start + prepared.start - part.prepared.start;
                Self::Copied(start..start + num_bytes)
            }
            Origin::Whole(source) => Self::Whole {
                source: source.clone(),
                num_bytes,
            },
            Origin::Added => Self::Added(num_bytes),
        }
    }

    fn to_range(&self) -> Option<Range<usize>> {
        match self {
            Self::Copied(source) | Self::Whole { source, .. } => Some(source.clone()),
            Self::Added(_) => None,
        }
    }
}
