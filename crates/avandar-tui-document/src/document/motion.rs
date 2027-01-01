//! Moving in a document: the motions, the default keys, and where a motion
//! puts the cursor.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::Size;

use super::Document;
use super::row::{DocumentCell, DocumentRow};
use super::source::{DocumentPosition, last_character_start, snap_offset, word_starts};
use crate::row_window::rows_of_line;

/// A movement in a document. Counts of 0 move nothing.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DocumentMotion {
    /// Toward the start by rows.
    Up(u16),
    /// Toward the end by rows.
    Down(u16),
    /// Left by characters, or by cells when there is no cursor.
    Left(u16),
    /// Right by characters, or by cells when there is no cursor.
    Right(u16),
    /// To the start of a later word.
    WordForward(u16),
    /// To the start of an earlier word.
    WordBack(u16),
    /// Up by half the view, at least one row.
    HalfPageUp,
    /// Down by half the view, at least one row.
    HalfPageDown,
    /// Up by the view's height.
    PageUp,
    /// Down by the view's height.
    PageDown,
    /// To the first character of the first row. Without a cursor it scrolls
    /// there by rows and keeps the sideways offset.
    Start,
    /// To the first character of the last row. Without a cursor it scrolls
    /// there by rows and keeps the sideways offset.
    End,
    /// To the first character of the row.
    RowStart,
    /// To the last character of the row.
    RowEnd,
}

/// What a document did with a key, a motion or a paste.
#[non_exhaustive]
#[must_use]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocumentOutcome {
    /// Not for this view. The app handles it.
    Ignored,
    /// Handled. There is nothing for the app to do.
    Consumed,
}

/// The motion of a key by default. Letters are left to the app.
pub fn motion_from_key(key: &KeyEvent, has_cursor: bool) -> Option<DocumentMotion> {
    if key.kind == KeyEventKind::Release {
        return None;
    }
    let motion = match (key.modifiers, key.code) {
        (KeyModifiers::NONE, KeyCode::Up) => DocumentMotion::Up(1),
        (KeyModifiers::NONE, KeyCode::Down) => DocumentMotion::Down(1),
        (KeyModifiers::NONE, KeyCode::Left) if has_cursor => DocumentMotion::Left(1),
        (KeyModifiers::NONE, KeyCode::Right) if has_cursor => DocumentMotion::Right(1),
        (KeyModifiers::NONE, KeyCode::PageUp) => DocumentMotion::PageUp,
        (KeyModifiers::NONE, KeyCode::PageDown) => DocumentMotion::PageDown,
        (KeyModifiers::NONE, KeyCode::Home) if has_cursor => DocumentMotion::RowStart,
        (KeyModifiers::NONE, KeyCode::End) if has_cursor => DocumentMotion::RowEnd,
        (KeyModifiers::NONE | KeyModifiers::CONTROL, KeyCode::Home) => DocumentMotion::Start,
        (KeyModifiers::NONE | KeyModifiers::CONTROL, KeyCode::End) => DocumentMotion::End,
        _ => return None,
    };
    Some(motion)
}

/// Half a page of `height` rows, at least one.
pub const fn half_page(height: u16) -> u16 {
    if height < 2 { 1 } else { height / 2 }
}

/// A cursor, and the column it goes back to after a shorter row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Cursor {
    /// Its place in the text.
    pub position: DocumentPosition,
    /// The column the reader chose. `None` while it is the cursor's own.
    pub chosen_column: Option<u32>,
}

/// What a cursor moves in: a document and its rows in a view.
#[derive(Clone, Copy)]
pub struct CursorSpace<'a> {
    /// The document.
    pub document: &'a Document,
    /// All of its rows.
    pub rows: &'a [DocumentRow],
    /// The size of the view.
    pub size: Size,
}

/// Which way to look for a row.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Direction {
    Up,
    Down,
}

impl CursorSpace<'_> {
    /// Where `motion` puts the cursor.
    pub fn land(self, cursor: Cursor, motion: DocumentMotion) -> Cursor {
        let Some(cell) = cursor_cell(self.rows, cursor.position, self.size.width) else {
            return cursor;
        };
        let height = self.size.height;
        let page = |rows, direction| self.land_on_page(cursor, cell, rows, direction);
        match motion {
            DocumentMotion::Up(0)
            | DocumentMotion::Down(0)
            | DocumentMotion::Left(0)
            | DocumentMotion::Right(0) => cursor,
            DocumentMotion::Up(count) => self.land_on_row(cursor, cell, count, Direction::Up),
            DocumentMotion::Down(count) => self.land_on_row(cursor, cell, count, Direction::Down),
            DocumentMotion::HalfPageUp => page(half_page(height), Direction::Up),
            DocumentMotion::HalfPageDown => page(half_page(height), Direction::Down),
            DocumentMotion::PageUp => page(height, Direction::Up),
            DocumentMotion::PageDown => page(height, Direction::Down),
            DocumentMotion::Left(count) => self.land_left(cursor, cell, count),
            DocumentMotion::Right(count) => self.land_right(cursor, cell, count),
            DocumentMotion::WordForward(count) => self.land_on_later_word(cursor, count),
            DocumentMotion::WordBack(count) => self.land_on_earlier_word(cursor, count),
            DocumentMotion::Start => self.land_near(0, Direction::Down, 0),
            DocumentMotion::End => self.land_near(self.rows.len() - 1, Direction::Up, 0),
            DocumentMotion::RowStart => self.land_in_row(cell.row, 0, Direction::Down),
            DocumentMotion::RowEnd => self.land_in_row(cell.row, u32::MAX, Direction::Down),
        }
    }

    /// The cursor on the row nearest to its own among `first..end`, in the
    /// column the reader chose.
    pub fn carry_into(self, cursor: Cursor, first: usize, end: usize) -> Cursor {
        let Some(cell) = cursor_cell(self.rows, cursor.position, self.size.width) else {
            return cursor;
        };
        let (row, direction) = if cell.row < first {
            (first, Direction::Down)
        } else if cell.row >= end {
            (end.saturating_sub(1), Direction::Up)
        } else {
            return cursor;
        };
        let column = cursor.chosen_column.unwrap_or(cell.column);
        keep_column(self.land_near(row, direction, column), column)
    }

    /// `count` rows on, not counting borders.
    fn land_on_row(
        self,
        cursor: Cursor,
        cell: DocumentCell,
        count: u16,
        direction: Direction,
    ) -> Cursor {
        let is_text_row = |row: &usize| !self.rows[*row].is_border();
        let count = usize::from(count);
        let row = match direction {
            Direction::Up => (0..cell.row).rev().filter(is_text_row).take(count).last(),
            Direction::Down => (cell.row + 1..self.rows.len())
                .filter(is_text_row)
                .take(count)
                .last(),
        };
        let column = cursor.chosen_column.unwrap_or(cell.column);
        let landed = row.map_or(cursor, |row| self.land_in_row(row, column, direction));
        keep_column(landed, column)
    }

    /// `num_rows` rows on, borders included.
    fn land_on_page(
        self,
        cursor: Cursor,
        cell: DocumentCell,
        num_rows: u16,
        direction: Direction,
    ) -> Cursor {
        let num_rows = usize::from(num_rows);
        let row = match direction {
            Direction::Up => cell.row.saturating_sub(num_rows),
            Direction::Down => (cell.row + num_rows).min(self.rows.len() - 1),
        };
        let column = cursor.chosen_column.unwrap_or(cell.column);
        let row = find_text_row(self.rows, row, direction).unwrap_or(cell.row);
        if row == cell.row {
            return keep_column(cursor, column);
        }
        keep_column(self.land_in_row(row, column, direction), column)
    }

    /// The row with text nearest to `row`, looking in `direction` first.
    fn land_near(self, row: usize, direction: Direction, column: u32) -> Cursor {
        let row = find_text_row(self.rows, row, direction).unwrap_or(row);
        self.land_in_row(row, column, direction)
    }

    /// Cell ranges can end inside an original grapheme. Only the reader's
    /// position is rounded here. The row's source map stays exact.
    fn at_source(self, row: &DocumentRow, offset: usize, forward: bool) -> Cursor {
        create_cursor(row, self.round(row, offset, forward))
    }

    fn round(self, row: &DocumentRow, offset: usize, forward: bool) -> usize {
        let text = self
            .document
            .line_text(row.document_line())
            .unwrap_or_default();
        snap_offset(text, offset, forward)
    }

    /// The place for a drawn `offset` of `row`: rounded back, or forward when
    /// that would leave the row. A row that holds no start of a cluster is
    /// passed in `direction`.
    fn within_row(self, row: &DocumentRow, offset: usize, direction: Direction) -> Cursor {
        let source = row.source_range();
        let back = self.round(row, offset, false);
        if back >= source.start {
            return create_cursor(row, back);
        }
        let ahead = self.round(row, offset, true);
        let is_passed_upward = ahead >= source.end && direction == Direction::Up;
        create_cursor(row, if is_passed_upward { back } else { ahead })
    }

    /// The character of `row` at `column`, or the nearest one.
    fn land_in_row(self, row: usize, column: u32, direction: Direction) -> Cursor {
        let row = &self.rows[row];
        let drawn = row.text_until(column).or_else(|| row.text_from(column));
        let offset = drawn.map_or_else(|| row.source_range().start, |drawn| drawn.source.start);
        self.within_row(row, offset, direction)
    }

    fn land_left(self, cursor: Cursor, cell: DocumentCell, count: u16) -> Cursor {
        let row = &self.rows[cell.row];
        let starts: Vec<usize> = row
            .drawn_text()
            .take_while(|drawn| drawn.column < cell.column)
            .map(|drawn| drawn.source.start)
            .collect();
        let index = starts.len().saturating_sub(usize::from(count));
        starts
            .get(index)
            .map_or_else(|| stay(cursor), |start| self.at_source(row, *start, false))
    }

    fn land_right(self, cursor: Cursor, cell: DocumentCell, count: u16) -> Cursor {
        let row = &self.rows[cell.row];
        let mut num_left = count;
        let mut landed = None;
        for drawn in row.drawn_text().filter(|drawn| drawn.column > cell.column) {
            landed = Some(drawn.source.start);
            num_left -= 1;
            if num_left == 0 {
                break;
            }
        }
        if num_left > 0 && self.has_place_after(row) {
            landed = Some(row.next_start());
        }
        landed.map_or_else(|| stay(cursor), |offset| self.at_source(row, offset, true))
    }

    /// Whether a cursor can stand after the last character of `row`: the line
    /// ends there, and the view has a cell for it.
    fn has_place_after(self, row: &DocumentRow) -> bool {
        !row.is_wrapped() && row.ends_with_text() && row.num_cells() != u32::from(self.size.width)
    }

    fn land_on_later_word(self, cursor: Cursor, count: u16) -> Cursor {
        let Some(index) = usize::from(count).checked_sub(1) else {
            return cursor;
        };
        let from = self.shown_place(cursor.position);
        let word = (from.line..self.document.num_lines())
            .flat_map(|line| self.words_of(line))
            .filter(|word| *word > from)
            .nth(index);
        // The cursor may already stand after the last character.
        let end = || self.last_character().map_or(from, |last| last.max(from));
        move_to(cursor, word.unwrap_or_else(end))
    }

    fn land_on_earlier_word(self, cursor: Cursor, count: u16) -> Cursor {
        let Some(index) = usize::from(count).checked_sub(1) else {
            return cursor;
        };
        let from = cursor.position;
        let word = (0..=from.line)
            .rev()
            .flat_map(|line| self.words_of(line).rev())
            .filter(|word| *word < from)
            .nth(index);
        let start = || {
            self.first_place_from(0)
                .map_or(from, |first| first.min(from))
        };
        move_to(cursor, word.unwrap_or_else(start))
    }

    /// `position`, or where it is shown when its line draws no row.
    fn shown_place(self, position: DocumentPosition) -> DocumentPosition {
        if self.has_text_row(position.line) {
            return position;
        }
        let line_start = rows_of_line(self.rows, position.line).start;
        self.first_place_from(line_start).unwrap_or(position)
    }

    /// Whether a cursor can stand on a row of `line`.
    fn has_text_row(self, line: usize) -> bool {
        rows_of_line(self.rows, line).any(|row| !self.rows[row].is_border())
    }

    /// Where the words of one line start. The line is read once. A line with
    /// no row that holds text, such as a stacked table's header, has none.
    fn words_of(self, line: usize) -> impl DoubleEndedIterator<Item = DocumentPosition> {
        let text = if self.has_text_row(line) {
            self.document.line_text(line).unwrap_or_default()
        } else {
            ""
        };
        word_starts(text)
            .into_iter()
            .map(move |offset| DocumentPosition { line, offset })
    }

    /// The first place drawn on the first row with text from `row` on, or
    /// else before it.
    fn first_place_from(self, row: usize) -> Option<DocumentPosition> {
        let row = &self.rows[find_text_row(self.rows, row, Direction::Down)?];
        let start = row.source_range().start;
        let offset = row.text_from(0).map_or(start, |drawn| drawn.source.start);
        Some(create_cursor(row, offset).position)
    }

    /// The last character of the last row with text: of its line where the
    /// line ends in that row, or else the last one drawn. For a cut cell that
    /// is the last one the `…` stands for.
    fn last_character(self) -> Option<DocumentPosition> {
        let last_row = self.rows.len().saturating_sub(1);
        let row = &self.rows[find_text_row(self.rows, last_row, Direction::Up)?];
        let text = self.document.line_text(row.document_line())?;
        // A wrap may drop blanks at a line's end. They are still its text.
        let end = if row.ends_with_text() && !row.is_wrapped() {
            Some(text.len())
        } else {
            row.drawn_text().last().map(|drawn| drawn.source.end)
        };
        let start = row.source_range().start;
        let offset = end.map_or(start, |end| last_character_start(&text[..end]));
        Some(create_cursor(row, offset).position)
    }
}

/// The cell a cursor at `position` is drawn on. A place on whitespace that a
/// wrap dropped is shown on the row after it. A place on a line without rows
/// is shown at the start of a line that has some. Where a row fills the view of
/// `width` cells, the place after its text is shown on its last character.
pub fn cursor_cell(
    rows: &[DocumentRow],
    position: DocumentPosition,
    width: u16,
) -> Option<DocumentCell> {
    let line_rows = rows_of_line(rows, position.line);
    let mut found = None;
    for index in line_rows.clone() {
        if rows[index].is_border() {
            continue;
        }
        found = Some(index);
        if position.offset < rows[index].source_range().end {
            break;
        }
    }
    // Another line's row stands in, where an offset of this line says nothing.
    let (row, offset) = match found {
        Some(row) => (row, position.offset),
        None => (find_text_row(rows, line_rows.start, Direction::Down)?, 0),
    };
    let drawn_row = &rows[row];
    let mut column = drawn_row.cursor_column(offset);
    if column == drawn_row.num_cells() && column == u32::from(width) {
        column = drawn_row
            .drawn_text()
            .last()
            .map_or(column, |drawn| drawn.column);
    }
    Some(DocumentCell { row, column })
}

/// The nearest row that is no border, from `row` on in `direction`, or else
/// the other way.
fn find_text_row(rows: &[DocumentRow], row: usize, direction: Direction) -> Option<usize> {
    let is_text_row = |row: &usize| !rows[*row].is_border();
    let above = || (0..rows.len().min(row + 1)).rev().find(is_text_row);
    let below = || (row..rows.len()).find(is_text_row);
    match direction {
        Direction::Up => above().or_else(below),
        Direction::Down => below().or_else(above),
    }
}

const fn create_cursor(row: &DocumentRow, offset: usize) -> Cursor {
    Cursor {
        position: DocumentPosition {
            line: row.document_line(),
            offset,
        },
        chosen_column: None,
    }
}

const fn keep_column(cursor: Cursor, column: u32) -> Cursor {
    Cursor {
        chosen_column: Some(column),
        ..cursor
    }
}

/// `cursor` where it is, its column its own again.
const fn stay(cursor: Cursor) -> Cursor {
    Cursor {
        chosen_column: None,
        ..cursor
    }
}

/// `cursor` at `position`, with its column kept when it did not move.
fn move_to(cursor: Cursor, position: DocumentPosition) -> Cursor {
    if position == cursor.position {
        return cursor;
    }
    Cursor {
        position,
        chosen_column: None,
    }
}
