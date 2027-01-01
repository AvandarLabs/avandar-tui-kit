//! Places in a document's own text, and the text between them.

use std::borrow::Cow;
use std::ops::Range;

use avandar_tui_widgets::style::text_to_portable;
use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

use super::Document;
use super::logical_line::LogicalLine;

/// A place in a document that does not depend on the width.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct DocumentPosition {
    /// The logical line, from 0.
    pub line: usize,
    /// Byte offset in [`Document::line_text`]. Cell selections can end at
    /// any UTF-8 character boundary. Cursors use original grapheme boundaries.
    /// The text's length means after its last character.
    pub offset: usize,
}

impl Document {
    /// How many logical lines there are.
    #[must_use]
    pub const fn num_lines(&self) -> usize {
        self.lines.len()
    }

    /// What one logical line says, without its line ending.
    #[must_use]
    pub fn line_text(&self, line: usize) -> Option<&str> {
        self.lines.get(line).map(|line| line.text.as_str())
    }

    /// The text from one position to another, in the app's own characters.
    ///
    /// For [`Document::from_text`] this is a piece of the source, line
    /// endings included. Otherwise lines are joined with `\n`. An end inside
    /// a grapheme cluster takes the whole cluster, and one past the end of
    /// the document stops there. A range that is empty or runs backward is
    /// empty text.
    ///
    /// No range reaches a line ending at the very end of the text, so use
    /// [`Document::source`] for the whole of it.
    #[must_use]
    pub fn source_text(&self, range: Range<DocumentPosition>) -> Cow<'_, str> {
        let lines = self.lines.as_slice();
        let Some(range) = snap_range(lines, range) else {
            return Cow::Borrowed("");
        };
        if let (Some(source), Some(starts)) = (&self.source, &self.line_starts) {
            let start = starts[range.start.line] + range.start.offset;
            let end = starts[range.end.line] + range.end.offset;
            return Cow::Borrowed(&source[start..end]);
        }
        join_lines(lines, range)
    }

    /// The nearest place that exists: not past the end, and at the start of a
    /// cluster.
    pub(crate) fn clamp_position(&self, position: DocumentPosition) -> DocumentPosition {
        clamp_position(&self.lines, position, false)
    }
}

/// Each line of `text` without its ending, with the byte it starts at. Line
/// feeds, carriage returns with a line feed, and lone carriage returns all end
/// a line. Plain text and markdown code blocks are split with it.
pub fn split_lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut start = 0;
    std::iter::from_fn(move || {
        if start >= text.len() {
            return None;
        }
        let rest = &text[start..];
        let length = rest.find(['\n', '\r']).unwrap_or(rest.len());
        let ending = &rest[length..];
        let ending_length = if ending.starts_with("\r\n") {
            2
        } else {
            ending.len().min(1)
        };
        let line_start = start;
        start += length + ending_length;
        Some((line_start, &rest[..length]))
    })
}

/// `range` with whole clusters at both ends. `None` when nothing is in it.
pub fn snap_range(
    lines: &[LogicalLine],
    range: Range<DocumentPosition>,
) -> Option<Range<DocumentPosition>> {
    if lines.is_empty() || range.start >= range.end {
        return None;
    }
    let start = clamp_position(lines, range.start, false);
    let end = clamp_position(lines, range.end, true);
    (start < end).then_some(start..end)
}

/// The text of a snapped range, its lines joined with `\n`.
pub fn join_lines(lines: &[LogicalLine], range: Range<DocumentPosition>) -> Cow<'_, str> {
    let (start, end) = (range.start, range.end);
    if start.line == end.line {
        return Cow::Borrowed(&lines[start.line].text[start.offset..end.offset]);
    }
    let mut text = lines[start.line].text[start.offset..].to_owned();
    for line in &lines[start.line + 1..end.line] {
        text.push('\n');
        text.push_str(&line.text);
    }
    text.push('\n');
    text.push_str(&lines[end.line].text[..end.offset]);
    Cow::Owned(text)
}

/// The nearest place that exists. An offset inside a cluster becomes its end
/// when `is_end`, and its start otherwise.
pub fn clamp_position(
    lines: &[LogicalLine],
    position: DocumentPosition,
    is_end: bool,
) -> DocumentPosition {
    let Some(last_line) = lines.len().checked_sub(1) else {
        return DocumentPosition::default();
    };
    if position.line > last_line {
        return DocumentPosition {
            line: last_line,
            offset: lines[last_line].text.len(),
        };
    }
    let text = &lines[position.line].text;
    DocumentPosition {
        line: position.line,
        offset: snap_offset(text, position.offset, is_end),
    }
}

/// Rounds an offset of a line to a grapheme boundary, for a cursor or a
/// selection end: forward to the cluster's end when `is_end`, back to its
/// start otherwise. It looks only around the offset, so a long line costs no
/// more than a short one.
pub fn snap_offset(text: &str, offset: usize, is_end: bool) -> usize {
    if offset >= text.len() {
        return text.len();
    }
    // A cursor must start on a character, and byte 0 always does.
    let boundary = (0..=offset)
        .rev()
        .find(|&index| text.is_char_boundary(index))
        .unwrap_or(0);
    let cursor_at = |index| GraphemeCursor::new(index, text.len(), true);
    // The whole line is the one chunk, so no cursor asks for more context.
    let start = if cursor_at(boundary).is_boundary(text, 0) == Ok(true) {
        boundary
    } else {
        let previous_boundary = cursor_at(boundary).prev_boundary(text, 0);
        previous_boundary.ok().flatten().unwrap_or(0)
    };
    if !is_end || offset == start {
        return start;
    }
    let following_boundary = cursor_at(start).next_boundary(text, 0);
    following_boundary.ok().flatten().unwrap_or(text.len())
}

/// Where each word of `text` starts: at a character that follows whitespace
/// or starts the line.
pub fn word_starts(text: &str) -> Vec<usize> {
    let mut starts = Vec::new();
    let mut is_after_blank = true;
    for (offset, cluster) in text.grapheme_indices(true) {
        let drawn = text_to_portable(cluster);
        if drawn.is_empty() {
            continue;
        }
        let is_blank = drawn.trim().is_empty();
        if is_after_blank && !is_blank {
            starts.push(offset);
        }
        is_after_blank = is_blank;
    }
    starts
}

/// Where the last character of `text` starts, with what draws nothing after
/// it. 0 for an empty text.
pub fn last_character_start(text: &str) -> usize {
    text.grapheme_indices(true)
        .rev()
        .find(|(_, cluster)| !text_to_portable(cluster).is_empty())
        .map_or(0, |(start, _)| start)
}
