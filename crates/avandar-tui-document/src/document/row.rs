//! One drawn row, and what each of its cells says.

use std::fmt;
use std::ops::Range;

use avandar_tui_widgets::style::cell_width;
use ratatui::style::Style;
use ratatui::text::{Line, Span};

/// A cell in the laid-out rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct DocumentCell {
    /// The row, from 0 at the top of the document.
    pub row: usize,
    /// The column in cells, from 0 at the left edge of the document.
    pub column: u32,
}

/// One row of a laid-out document or log. `Debug` shows counts and no text.
///
/// Its line is for drawing only. What the row says is in the line's own text,
/// which [`DocumentRow::source_at`] points into.
#[derive(Clone, PartialEq)]
pub struct DocumentRow {
    line: Line<'static>,
    document_line: usize,
    is_wrapped: bool,
    /// Whether the row says nothing and a cursor passes over it, as over the
    /// border of a table.
    is_border: bool,
    /// Whether the row only frames or spaces a table: a border or the blank
    /// row between stacked records.
    is_frame: bool,
    runs: Vec<CellRun>,
    num_cells: u32,
    /// The column after the prefix.
    text_column: u32,
    source: Range<usize>,
    /// Where the text goes on after this row.
    next_start: usize,
}

/// Cells next to each other that stand for text in the same way.
#[derive(Clone, PartialEq)]
enum CellRun {
    /// The layout added them.
    Added(u32),
    /// Each cell is one byte of the text.
    Bytes(Range<usize>),
    /// All of them are one piece of the text.
    Whole {
        source: Range<usize>,
        num_cells: u32,
    },
}

/// A piece of text with the cells it is drawn in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawnText {
    /// The first cell.
    pub column: u32,
    /// The number of cells.
    pub num_cells: u32,
    /// The piece of the line's text.
    pub source: Range<usize>,
}

impl DrawnText {
    /// The last cell.
    pub const fn last_column(&self) -> u32 {
        self.column + self.num_cells - 1
    }
}

/// A count of cells as columns are counted.
pub fn num_cells_to_columns(num_cells: usize) -> u32 {
    u32::try_from(num_cells).unwrap_or(u32::MAX)
}

impl DocumentRow {
    /// The styled row, prefix included.
    #[must_use]
    pub const fn line(&self) -> &Line<'static> {
        &self.line
    }

    /// The styled row itself, for output that keeps nothing else.
    pub(crate) fn into_line(self) -> Line<'static> {
        self.line
    }

    /// The logical line this row belongs to, from 0.
    #[must_use]
    pub const fn document_line(&self) -> usize {
        self.document_line
    }

    /// Whether that line continues on the next row.
    #[must_use]
    pub const fn is_wrapped(&self) -> bool {
        self.is_wrapped
    }

    /// The part of the line's text this row draws.
    #[must_use]
    pub fn source_range(&self) -> Range<usize> {
        self.source.clone()
    }

    /// The whole character drawn at `column`, as a range of the line's text.
    /// `None` past the last cell, and on a cell the layout added.
    #[must_use]
    pub fn source_at(&self, column: u32) -> Option<Range<usize>> {
        self.text_from(column)
            .filter(|drawn| drawn.column <= column)
            .map(|drawn| drawn.source)
    }

    /// The column where the character holding `offset` is drawn. The column
    /// after the last cell when this row does not draw it.
    #[must_use]
    pub fn column_of(&self, offset: usize) -> u32 {
        self.drawn_text()
            .find(|drawn| drawn.source.contains(&offset))
            .map_or(self.num_cells, |drawn| drawn.column)
    }

    /// Says which line the row belongs to after earlier lines went.
    /// `RowWindow::drop_lines` calls this.
    pub(crate) const fn move_to_line(&mut self, document_line: usize) {
        self.document_line = document_line;
    }

    /// The number of cells, prefix included.
    pub(crate) const fn num_cells(&self) -> u32 {
        self.num_cells
    }

    /// Whether the row says nothing and a cursor passes over it.
    pub(crate) const fn is_border(&self) -> bool {
        self.is_border
    }

    /// Whether the row only frames or spaces a table.
    /// `DocumentState::covers_record` skips such rows.
    #[cfg(feature = "markdown")]
    pub(crate) const fn is_frame(&self) -> bool {
        self.is_frame
    }

    /// The column after the prefix: where a table's left border stands.
    /// `DocumentState::covers_record` starts a record there.
    #[cfg(feature = "markdown")]
    pub(crate) const fn text_column(&self) -> u32 {
        self.text_column
    }

    /// Where the text goes on after this row.
    pub(crate) const fn next_start(&self) -> usize {
        self.next_start
    }

    /// Every character with its cells, from left to right.
    pub(crate) fn drawn_text(&self) -> impl Iterator<Item = DrawnText> + '_ {
        let mut column = 0;
        self.runs.iter().flat_map(move |run| {
            let start = column;
            column += run.num_cells();
            run.drawn_text(start)
        })
    }

    /// The first character that ends at or after `column`.
    pub(crate) fn text_from(&self, column: u32) -> Option<DrawnText> {
        self.drawn_text()
            .find(|drawn| drawn.last_column() >= column)
    }

    /// The last character that starts at or before `column`.
    pub(crate) fn text_until(&self, column: u32) -> Option<DrawnText> {
        self.drawn_text()
            .take_while(|drawn| drawn.column <= column)
            .last()
    }

    /// Whether a cursor can stand after the last character, because no added
    /// cell is there.
    pub(crate) fn ends_with_text(&self) -> bool {
        self.runs
            .last()
            .is_some_and(|run| !matches!(run, CellRun::Added(_)))
    }

    /// Where a cursor at `offset` is drawn. A place this row does not draw is
    /// shown on the character after it, or at the end of the row.
    pub(crate) fn cursor_column(&self, offset: usize) -> u32 {
        let mut last = None;
        for drawn in self.drawn_text() {
            if drawn.source.end > offset {
                return drawn.column;
            }
            last = Some(drawn.column);
        }
        if self.ends_with_text() {
            self.num_cells
        } else {
            last.unwrap_or(self.text_column)
        }
    }
}

impl fmt::Debug for DocumentRow {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DocumentRow")
            .field("document_line", &self.document_line)
            .field("is_wrapped", &self.is_wrapped)
            .field("num_cells", &self.num_cells)
            .field("source_range", &self.source)
            .finish_non_exhaustive()
    }
}

impl CellRun {
    fn num_cells(&self) -> u32 {
        match self {
            Self::Added(num_cells) | Self::Whole { num_cells, .. } => *num_cells,
            Self::Bytes(source) => num_cells_to_columns(source.len()),
        }
    }

    /// The characters of a run that starts at `column`.
    fn drawn_text(&self, column: u32) -> impl Iterator<Item = DrawnText> + use<> {
        let (bytes, whole) = match self {
            Self::Added(_) => (0..0, None),
            Self::Bytes(source) => (source.clone(), None),
            Self::Whole { source, num_cells } => (
                0..0,
                Some(DrawnText {
                    column,
                    num_cells: *num_cells,
                    source: source.clone(),
                }),
            ),
        };
        bytes
            .zip(column..)
            .map(|(byte, column)| {
                let end = byte + 1;
                DrawnText {
                    column,
                    num_cells: 1,
                    source: byte..end,
                }
            })
            .chain(whole)
    }
}

/// Puts a row together from left to right.
#[derive(Default)]
pub struct RowBuilder {
    spans: Vec<Span<'static>>,
    runs: Vec<CellRun>,
    num_cells: u32,
    text_column: u32,
}

impl RowBuilder {
    /// Draws text the layout adds.
    pub fn push_added(&mut self, text: impl Into<String>, style: Style) {
        let text = text.into();
        self.push_added_cells(num_cells_to_columns(cell_width(&text)));
        self.push_drawn(text, style);
    }

    /// Draws `text` for the whole of `source`.
    pub fn push_whole(&mut self, text: impl Into<String>, source: Range<usize>, style: Style) {
        let text = text.into();
        self.push_whole_cells(source, num_cells_to_columns(cell_width(&text)));
        self.push_drawn(text, style);
    }

    /// Draws spans whose cells the next calls describe.
    pub fn push_spans(&mut self, spans: Vec<Span<'static>>) {
        self.spans.extend(spans);
    }

    /// Says that the next cells were added.
    pub fn push_added_cells(&mut self, num_cells: u32) {
        if num_cells == 0 {
            return;
        }
        self.num_cells += num_cells;
        if let Some(CellRun::Added(num_added)) = self.runs.last_mut() {
            *num_added += num_cells;
        } else {
            self.runs.push(CellRun::Added(num_cells));
        }
    }

    /// Says that each of the next cells is one byte of `source`.
    pub fn push_byte_cells(&mut self, source: Range<usize>) {
        if source.is_empty() {
            return;
        }
        self.num_cells += num_cells_to_columns(source.len());
        match self.runs.last_mut() {
            Some(CellRun::Bytes(last)) if last.end == source.start => last.end = source.end,
            _ => self.runs.push(CellRun::Bytes(source)),
        }
    }

    /// Says that the next cells are all of `source`.
    pub fn push_whole_cells(&mut self, source: Range<usize>, num_cells: u32) {
        if num_cells == 1 && source.len() == 1 {
            self.push_byte_cells(source);
        } else if num_cells > 0 {
            self.num_cells += num_cells;
            self.runs.push(CellRun::Whole { source, num_cells });
        }
    }

    fn push_drawn(&mut self, text: String, style: Style) {
        match self.spans.last_mut() {
            _ if text.is_empty() => {}
            Some(last) if last.style == style => last.content.to_mut().push_str(&text),
            _ => self.spans.push(Span::styled(text, style)),
        }
    }

    /// Says that the prefix ends here.
    pub const fn end_prefix(&mut self) {
        self.text_column = self.num_cells;
    }

    /// Whether a cell stands for text.
    pub fn has_text(&self) -> bool {
        self.runs
            .iter()
            .any(|run| !matches!(run, CellRun::Added(_)))
    }

    /// Whether cells were added after the prefix and none stands for text.
    pub fn is_signs_only(&self) -> bool {
        !self.has_text() && self.num_cells > self.text_column
    }

    /// The cells pushed so far.
    pub const fn num_cells(&self) -> u32 {
        self.num_cells
    }

    /// The finished row.
    pub fn build(self, place: RowPlace) -> DocumentRow {
        let mut line = Line::from(self.spans);
        line.style = place.style;
        DocumentRow {
            line,
            document_line: place.document_line,
            is_wrapped: place.is_wrapped,
            is_border: place.is_border,
            is_frame: place.is_frame,
            runs: self.runs,
            num_cells: self.num_cells,
            text_column: self.text_column,
            source: place.source,
            next_start: place.next_start,
        }
    }
}

/// Where a row stands in its line.
#[derive(Default)]
pub struct RowPlace {
    /// The logical line, from 0.
    pub document_line: usize,
    /// Whether the line continues on the next row.
    pub is_wrapped: bool,
    /// Whether the row says nothing and a cursor passes over it.
    pub is_border: bool,
    /// Whether the row only frames or spaces a table.
    pub is_frame: bool,
    /// The part of the line's text the row draws.
    pub source: Range<usize>,
    /// Where the text goes on after the row.
    pub next_start: usize,
    /// The style of the whole row.
    pub style: Style,
}
