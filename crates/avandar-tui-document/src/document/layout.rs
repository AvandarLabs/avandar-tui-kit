//! Logical lines to rows.

use std::ops::Range;

#[cfg(feature = "markdown")]
use avandar_tui_widgets::style::WidthLimit;
use avandar_tui_widgets::style::{Role, Theme, WrappedRow, cell_width, wrap_line_to_rows};
use ratatui::layout::Alignment;
use ratatui::text::{Line, Span};
use unicode_segmentation::UnicodeSegmentation;

use super::line_map::{PreparedLine, PreparedSource};
use super::logical_line::{LineKind, LogicalLine};
use super::row::{DocumentRow, RowBuilder, RowPlace, num_cells_to_columns};
use super::settings::{DocumentSettings, LineOverflow};
#[cfg(feature = "markdown")]
use crate::markdown::HORIZONTAL_LINE;

/// What decides how lines become rows, besides the lines.
#[derive(Clone, Copy)]
pub struct LayoutRules<'a> {
    /// The width of the view.
    pub width: u16,
    /// The styles.
    pub theme: &'a Theme,
    /// Which lines wrap.
    pub settings: &'a DocumentSettings,
}

/// The rows of `line`, which is number `document_line`. None without a width.
pub fn lay_out_line(
    line: &LogicalLine,
    document_line: usize,
    rules: LayoutRules<'_>,
) -> Vec<DocumentRow> {
    if rules.width == 0 {
        return Vec::new();
    }
    let overflow = match &line.kind {
        LineKind::Text => rules.settings.text_overflow,
        #[cfg(feature = "markdown")]
        LineKind::Preformatted => rules.settings.preformatted_overflow,
        #[cfg(feature = "markdown")]
        LineKind::Rule => return vec![lay_out_rule(line, document_line, rules)],
        #[cfg(feature = "markdown")]
        LineKind::TableRow(row) => {
            let width = WidthLimit::Cells(rules.width);
            return row.lay_out(line, document_line, width, rules.theme);
        }
    };
    let prepared = PreparedLine::from_logical_line(line, rules.theme);
    let row_width = match overflow {
        LineOverflow::Wrap => rules.width,
        LineOverflow::Scroll => u16::MAX,
    };
    let end = line.text.len();
    let part = LinePart {
        range: 0..end,
        next_start: end,
        is_last: true,
        is_border: false,
    };
    WrappedLine {
        line,
        document_line,
        row_width,
        view_width: rules.width,
        theme: rules.theme,
    }
    .to_rows(prepared, &part)
}

/// `line` as it is, for output that is not a screen.
pub fn logical_line_to_natural_lines(line: &LogicalLine, theme: &Theme) -> Vec<Line<'static>> {
    #[cfg(feature = "markdown")]
    if let LineKind::TableRow(row) = &line.kind {
        let rows = row.lay_out(line, 0, WidthLimit::Natural, theme);
        return rows.iter().map(|row| row.line().clone()).collect();
    }
    let mut spans: Vec<Span<'static>> = line
        .prefix
        .iter()
        .map(|part| Span::styled(part.text.clone(), theme.style(Role::Muted)))
        .collect();
    #[cfg(feature = "markdown")]
    if line.kind == LineKind::Rule {
        spans.push(Span::styled(
            HORIZONTAL_LINE.repeat(3),
            theme.style(Role::Muted),
        ));
    }
    for piece in &line.pieces {
        let text = &line.text[piece.range.clone()];
        let text = if piece.style.has_backticks(theme) {
            format!("`{text}`")
        } else {
            text.to_owned()
        };
        spans.push(Span::styled(text, piece.style.to_style(theme)));
    }
    let mut natural_line = Line::from(spans);
    natural_line.style = line.style;
    natural_line.alignment = line.alignment;
    vec![natural_line]
}

/// Draws the prefix of `line`, cut so that one cell is left for its text.
/// Returns where the part of the line's text it drew ends.
pub fn push_prefix(
    builder: &mut RowBuilder,
    line: &LogicalLine,
    is_first_row: bool,
    row_width: u16,
    theme: &Theme,
) -> usize {
    let style = theme.style(Role::Muted);
    let mut text_end = 0;
    let limit = u32::from(row_width.saturating_sub(1));
    let mut offset = 0;
    'prefix: for part in &line.prefix {
        for (start, cluster) in part.text.grapheme_indices(true) {
            let num_cells = cell_width(cluster);
            if builder.num_cells() + num_cells_to_columns(num_cells) > limit {
                break 'prefix;
            }
            let source = offset + start..offset + start + cluster.len();
            match (is_first_row, part) {
                (true, part) if part.is_text => {
                    text_end = source.end;
                    builder.push_whole(cluster, source, style);
                }
                (false, part) if !part.is_repeated => {
                    builder.push_added(" ".repeat(num_cells), style);
                }
                _ => builder.push_added(cluster, style),
            }
        }
        if part.is_text {
            offset += part.text.len();
        }
    }
    builder.end_prefix();
    text_end
}

#[cfg(feature = "markdown")]
fn lay_out_rule(line: &LogicalLine, document_line: usize, rules: LayoutRules<'_>) -> DocumentRow {
    let mut builder = RowBuilder::default();
    push_prefix(&mut builder, line, true, rules.width, rules.theme);
    let num_cells = u32::from(rules.width) - builder.num_cells();
    let rule = HORIZONTAL_LINE.repeat(usize::try_from(num_cells).unwrap_or_default());
    builder.push_added(rule, rules.theme.style(Role::Muted));
    builder.build(RowPlace {
        document_line,
        style: line.style,
        ..RowPlace::default()
    })
}

/// A line on its way through the wrapper.
pub struct WrappedLine<'a> {
    /// The line, for its prefix.
    pub line: &'a LogicalLine,
    /// Its number.
    pub document_line: usize,
    /// The most cells of a row.
    pub row_width: u16,
    /// The width of the view, which an aligned row is placed in.
    pub view_width: u16,
    /// The styles.
    pub theme: &'a Theme,
}

/// The part of a line's text that is wrapped by itself, such as a table cell.
pub struct LinePart {
    /// Its bytes.
    pub range: Range<usize>,
    /// Where the line's text goes on after it.
    pub next_start: usize,
    /// Whether the line ends with it.
    pub is_last: bool,
    /// Whether its rows say nothing, as an empty cell's do.
    pub is_border: bool,
}

impl WrappedLine<'_> {
    /// The rows of `part`, which `prepared` holds, each after the line's
    /// prefix.
    pub fn to_rows(&self, mut prepared: PreparedLine, part: &LinePart) -> Vec<DocumentRow> {
        let prepared_line = prepared.take_line();
        let mut prefix = RowBuilder::default();
        let marker_end = push_prefix(&mut prefix, self.line, true, self.row_width, self.theme);
        let prefix_cells = u16::try_from(prefix.num_cells()).unwrap_or(u16::MAX);
        let wrapped_rows = wrap_line_to_rows(&prepared_line, self.row_width - prefix_cells);
        let num_rows = wrapped_rows.len();
        let mut rows = Vec::with_capacity(num_rows);
        let mut start = part.range.start;
        for (index, wrapped) in wrapped_rows.into_iter().enumerate() {
            let is_last = index + 1 == num_rows;
            let next_start = if is_last {
                None
            } else {
                prepared.source_start_from(wrapped.next_start())
            };
            let end = prepared
                .to_source(wrapped.source_range())
                .map_or(start, |source| source.end);
            let is_first_row = index == 0 && start == 0;
            // The first row also draws the marker, which may be all it has.
            let end = if is_first_row {
                end.max(marker_end)
            } else {
                end
            };
            // A break inside a tab finds the tab again on the next row.
            let next_start = next_start.unwrap_or(part.next_start).max(end);
            let builder = self.create_row_builder(&prepared, wrapped, start, is_first_row);
            // A row of a text that draws added signs alone, such as a wrapped
            // label or a lone backtick, says nothing: a cursor passes over it.
            let says_nothing = !part.range.is_empty() && builder.is_signs_only();
            rows.push(builder.build(RowPlace {
                document_line: self.document_line,
                is_wrapped: !(is_last && part.is_last),
                is_border: part.is_border || says_nothing,
                is_frame: false,
                source: start..end,
                next_start,
                style: self.line.style,
            }));
            start = next_start;
        }
        rows
    }

    fn create_row_builder(
        &self,
        prepared: &PreparedLine,
        wrapped: WrappedRow,
        start: usize,
        is_first_row: bool,
    ) -> RowBuilder {
        let mut builder = RowBuilder::default();
        let text_cells = line_cells(wrapped.line());
        self.push_alignment(&mut builder, text_cells);
        push_prefix(
            &mut builder,
            self.line,
            is_first_row,
            self.row_width,
            self.theme,
        );
        push_wrapped_cells(&mut builder, prepared, &wrapped, text_cells, start);
        builder.push_spans(wrapped.into_line().spans);
        builder
    }

    /// The blanks before a centered or right-aligned row of `text_cells`.
    fn push_alignment(&self, builder: &mut RowBuilder, text_cells: u32) {
        // Blanks with no text would fill the view and scroll it to its end.
        if text_cells == 0 {
            return;
        }
        let room = u32::from(self.view_width).saturating_sub(text_cells);
        let num_blanks = match self.line.alignment {
            Some(Alignment::Center) => room / 2,
            Some(Alignment::Right) => room,
            Some(Alignment::Left) | None => 0,
        };
        let num_blanks = usize::try_from(num_blanks).unwrap_or_default();
        builder.push_added(" ".repeat(num_blanks), self.line.style);
    }
}

/// The cells of a line's spans.
fn line_cells(line: &Line<'_>) -> u32 {
    let num_cells = line.spans.iter().map(|span| cell_width(&span.content));
    num_cells_to_columns(num_cells.sum())
}

/// Says what each cell of a wrapped row stands for. Nothing before `start` is
/// left for this row, and pieces never overlap.
fn push_wrapped_cells(
    builder: &mut RowBuilder,
    prepared: &PreparedLine,
    wrapped: &WrappedRow,
    num_cells: u32,
    start: usize,
) {
    let range = wrapped.source_range();
    if is_one_cell_per_byte(wrapped, &range, num_cells) {
        push_byte_cells(builder, prepared, range);
        return;
    }
    let num_cells = u16::try_from(num_cells).unwrap_or(u16::MAX);
    // The piece being gathered and its cells. `None` stands for added cells.
    let mut piece: Option<Range<usize>> = None;
    let mut piece_cells = 0;
    for column in 0..num_cells {
        // Compare what the cells stand for, not where the wrapper saw them:
        // each space of an expanded tab has its own prepared range.
        let source = prepared
            .to_source(wrapped.source_at(column))
            .map(|source| source.start.max(start)..source.end)
            .filter(|source| !source.is_empty());
        match (&mut piece, source) {
            // A tab's last space takes a character that draws nothing with
            // it, so the tab's cells are one piece with that character.
            (Some(last), Some(source)) if source.start < last.end => {
                last.end = last.end.max(source.end);
            }
            (None, None) => {}
            (_, source) => {
                push_piece(builder, piece.take(), piece_cells);
                piece = source;
                piece_cells = 0;
            }
        }
        piece_cells += 1;
    }
    push_piece(builder, piece, piece_cells);
}

/// Draws cells for one piece of text, or added ones without it.
fn push_piece(builder: &mut RowBuilder, source: Option<Range<usize>>, num_cells: u32) {
    match source {
        Some(source) => builder.push_whole_cells(source, num_cells),
        None => builder.push_added_cells(num_cells),
    }
}

/// Whether a row is printable ASCII, which needs no look at single cells.
fn is_one_cell_per_byte(wrapped: &WrappedRow, range: &Range<usize>, num_cells: u32) -> bool {
    num_cells_to_columns(range.len()) == num_cells
        && wrapped
            .line()
            .spans
            .iter()
            .all(|span| span.content.bytes().all(|byte| matches!(byte, b' '..=b'~')))
}

fn push_byte_cells(builder: &mut RowBuilder, prepared: &PreparedLine, range: Range<usize>) {
    for source in prepared.sources_in(range) {
        match source {
            PreparedSource::Copied(source) => builder.push_byte_cells(source),
            PreparedSource::Whole { source, num_bytes } => {
                builder.push_whole_cells(source, num_cells_to_columns(num_bytes));
            }
            PreparedSource::Added(num_bytes) => {
                builder.push_added_cells(num_cells_to_columns(num_bytes));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use avandar_tui_widgets::style::Palette;

    use super::*;
    use crate::document::row::DrawnText;

    #[test]
    fn a_tab_in_a_row_that_is_not_ascii_is_one_piece() {
        let theme = Theme::from_palette(Palette::Dark);
        let settings = DocumentSettings::default();
        let rules = LayoutRules {
            width: 20,
            theme: &theme,
            settings: &settings,
        };
        let rows = lay_out_line(&LogicalLine::from_plain_text("界\tx"), 0, rules);
        let tabs: Vec<_> = rows[0]
            .drawn_text()
            .filter(|drawn| drawn.source == (3..4))
            .collect();
        let tab = DrawnText {
            column: 2,
            num_cells: 2,
            source: 3..4,
        };
        assert_eq!(tabs, [tab]);
    }

    #[test]
    fn no_pieces_overlap_when_a_tab_takes_the_character_after_it() {
        let theme = Theme::from_palette(Palette::Dark);
        let settings = DocumentSettings::default();
        for text in ["\t\u{200B}x", "\t\u{FEFF}x", "\t\u{301}x"] {
            for width in [20, 2] {
                let rules = LayoutRules {
                    width,
                    theme: &theme,
                    settings: &settings,
                };
                let rows = lay_out_line(&LogicalLine::from_plain_text(text), 0, rules);
                let mut end = 0;
                for row in &rows {
                    for drawn in row.drawn_text() {
                        assert!(drawn.source.start >= end, "{text:?} at {width}: {drawn:?}");
                        end = drawn.source.end;
                    }
                    let source = row.source_range();
                    assert!(
                        row.next_start() >= source.end,
                        "{text:?} at {width}: {row:?}"
                    );
                }
            }
        }
    }
}
