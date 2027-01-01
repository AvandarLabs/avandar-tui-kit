//! A document being read.

use std::fmt;
use std::ops::Range;

use avandar_tui_widgets::style::Theme;
use crossterm::event::KeyEvent;
use ratatui::layout::{Position, Rect, Size};
use ratatui::text::Line;

use super::Document;
use super::layout::LayoutRules;
use super::motion::{
    Cursor, CursorSpace, DocumentMotion, DocumentOutcome, cursor_cell, half_page, motion_from_key,
};
use super::row::{DocumentCell, DocumentRow};
use super::settings::DocumentSettings;
use super::source::DocumentPosition;
use crate::row_window::{RowWindow, rows_moved};

mod selection;

#[cfg(test)]
mod tests;

/// A document being read: its content, cursor and scroll position. `Debug`
/// shows counts and positions and no text.
#[derive(Clone)]
pub struct DocumentState {
    document: Document,
    settings: DocumentSettings,
    window: RowWindow,
    cursor: Cursor,
    /// The width of the last view with cells. A chosen column is one of its
    /// layout.
    column_width: u16,
    /// The column sideways scrolling follows instead of the cursor's.
    followed_column: Option<u32>,
    /// The width and theme the rows were laid out for.
    layout_key: Option<(u16, Theme)>,
    /// Whether the scroll position has yet to follow a motion.
    is_reveal_due: bool,
    /// Whether the next reveal brings the borders next to the cursor's row
    /// along: after a cursor motion, or when the cursor is found outside the
    /// view.
    is_border_reveal_due: bool,
    #[cfg(test)]
    num_layouts: usize,
    /// Copies made to lay out without keeping the result.
    #[cfg(test)]
    num_copies: std::cell::Cell<usize>,
}

impl DocumentState {
    /// Starts at the top of `document`.
    #[must_use]
    pub fn new(document: Document, settings: DocumentSettings) -> Self {
        Self {
            document,
            settings,
            window: RowWindow::default(),
            cursor: Cursor::default(),
            column_width: 0,
            followed_column: None,
            layout_key: None,
            is_reveal_due: false,
            is_border_reveal_due: false,
            #[cfg(test)]
            num_layouts: 0,
            #[cfg(test)]
            num_copies: std::cell::Cell::new(0),
        }
    }

    /// What is being shown.
    #[must_use]
    pub const fn document(&self) -> &Document {
        &self.document
    }

    /// How the view behaves.
    #[must_use]
    pub const fn settings(&self) -> &DocumentSettings {
        &self.settings
    }

    /// Shows other content. The cursor and scroll position stay where they
    /// are, moved back only as far as the new content requires.
    pub fn replace_document(&mut self, document: Document) {
        self.document = document;
        self.cursor.position = self.document.clamp_position(self.cursor.position);
        self.window.replace_content();
        if let Some((_, theme)) = self.layout_key.take() {
            self.lay_out(self.window.size(), &theme);
        }
    }

    /// Lays the document out for a view of `size`, records its height as the
    /// page size, and brings the cursor into view. Drawing does this. A host
    /// that uses only lines calls it before it handles keys. The same
    /// arguments again cost nothing.
    pub fn lay_out(&mut self, size: Size, theme: &Theme) {
        let has_cells = size.width > 0 && size.height > 0;
        let key = has_cells.then_some((size.width, *theme));
        if self.layout_key != key {
            let rules = LayoutRules {
                width: if has_cells { size.width } else { 0 },
                theme,
                settings: &self.settings,
            };
            self.window.set_rows(self.document.lay_out(rules));
            self.layout_key = key;
            #[cfg(test)]
            {
                self.num_layouts += 1;
            }
        }
        if has_cells {
            self.settle(size, true);
        } else {
            self.window.resize(size);
            self.is_reveal_due = false;
        }
    }

    /// Puts the view of `size` where the cursor needs it. With
    /// `brings_borders`, a cursor found outside the view comes with the borders
    /// next to its row. A plain scroll has none.
    fn settle(&mut self, size: Size, brings_borders: bool) {
        if self.column_width != size.width {
            self.cursor.chosen_column = None;
            self.column_width = size.width;
        }
        self.window.resize(size);
        let is_left_out = brings_borders && self.is_cursor_outside();
        self.is_border_reveal_due |= is_left_out;
        self.reveal();
        self.is_reveal_due = false;
        self.is_border_reveal_due = false;
    }

    /// Whether the cursor's row is above or below the view.
    fn is_cursor_outside(&self) -> bool {
        let first = self.window.first().row;
        let end = first + usize::from(self.window.size().height);
        self.cursor_cell()
            .is_some_and(|cell| !(first..end).contains(&cell.row))
    }

    fn move_cursor(&mut self, motion: DocumentMotion) {
        // A count of 0 must not bring a scrolled view back to the cursor.
        if motion.is_by_zero() {
            return;
        }
        self.cursor = self.cursor_space().land(self.cursor, motion);
        self.is_reveal_due = true;
        self.is_border_reveal_due = true;
    }

    /// Scrolls by the smallest distance that shows the cursor. When a cursor
    /// motion or a resize asks for it, the borders next to its row come too,
    /// when there is room.
    fn reveal(&mut self) {
        let cell = self.cursor_cell();
        if let Some(cell) = cell {
            if self.is_border_reveal_due {
                self.window.reveal_row_with_borders(cell.row);
            } else {
                self.window.reveal_row(cell.row);
            }
        }
        if let Some(column) = self.followed_column {
            self.window.reveal_columns(column, 1);
        } else if let Some(cell) = cell {
            let drawn = self.window.rows()[cell.row].text_from(cell.column);
            let num_cells = drawn
                .filter(|drawn| drawn.column == cell.column)
                .map_or(1, |drawn| drawn.num_cells);
            self.window.reveal_columns(cell.column, num_cells);
        }
    }

    /// The rows inside a view of `size`, cut to it on both sides. Fewer rows
    /// than its height when the document ends first. This is exactly what
    /// [`DocumentView`](crate::DocumentView) draws.
    #[must_use]
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        if size.width == 0 || size.height == 0 {
            return Vec::new();
        }
        let is_current = self.layout_key == Some((size.width, *theme))
            && self.window.size() == size
            && !self.is_reveal_due;
        if is_current {
            return self.window.visible_lines();
        }
        #[cfg(test)]
        self.num_copies.set(self.num_copies.get() + 1);
        let mut state = self.clone();
        state.lay_out(size, theme);
        state.window.visible_lines()
    }

    /// Every row of the last layout.
    #[must_use]
    pub fn rows(&self) -> &[DocumentRow] {
        self.window.rows()
    }

    /// The cell shown at the top left of the view.
    #[must_use]
    pub const fn scroll_offset(&self) -> DocumentCell {
        self.window.first()
    }

    /// The text between two cells of the last layout, both included, as
    /// positions for [`Document::source_text`].
    #[must_use]
    pub fn positions_between(
        &self,
        first: DocumentCell,
        last: DocumentCell,
    ) -> Range<DocumentPosition> {
        let positions = self.window.positions_between(first, last);
        #[cfg(feature = "markdown")]
        if positions.start.offset > 0
            && self.covers_record(first.min(last), first.max(last), positions.start.line)
        {
            let start = DocumentPosition {
                line: positions.start.line,
                offset: 0,
            };
            return start..positions.end;
        }
        positions
    }

    /// Where the cursor is. `None` without a cursor.
    #[must_use]
    pub const fn cursor(&self) -> Option<DocumentPosition> {
        if self.settings.has_cursor {
            Some(self.cursor.position)
        } else {
            None
        }
    }

    /// The cell the cursor is on in the last layout. `None` without a cursor,
    /// before the first layout and in an empty document. Where a row fills the
    /// view, the place after its text is shown on its last character.
    #[must_use]
    pub fn cursor_cell(&self) -> Option<DocumentCell> {
        cursor_cell(self.window.rows(), self.cursor()?, self.window.size().width)
    }

    /// Where to put the terminal's cursor when the view is drawn in `area`.
    /// `None` without a cursor, or when its cell is not visible.
    #[must_use]
    pub fn cursor_screen_position(&self, area: Rect) -> Option<Position> {
        let cell = self.cursor_cell()?;
        let first = self.window.first();
        let row = u16::try_from(cell.row.checked_sub(first.row)?).ok()?;
        let column = u16::try_from(cell.column.checked_sub(first.column)?).ok()?;
        let position = Position::new(area.x.checked_add(column)?, area.y.checked_add(row)?);
        area.contains(position).then_some(position)
    }

    /// Lets sideways scrolling follow `column` instead of the cursor, for as
    /// long as it is `Some`. For a selection whose moving end is elsewhere.
    pub const fn follow_column(&mut self, column: Option<u32>) {
        self.followed_column = column;
        self.is_reveal_due = true;
    }

    /// Moves the cursor, or scrolls when there is none. Without a cursor,
    /// `Start` and `End` go by rows and keep the sideways offset.
    pub fn apply(&mut self, motion: DocumentMotion) -> DocumentOutcome {
        if !self.settings.has_cursor {
            return self.scroll_with(motion);
        }
        self.move_cursor(motion);
        DocumentOutcome::Consumed
    }

    /// Handles the arrows, Page Up, Page Down, Home and End, the last two with
    /// Ctrl too, and ignores every other key. Without a cursor Left and Right
    /// are ignored as well.
    pub fn handle_key(&mut self, key: &KeyEvent) -> DocumentOutcome {
        motion_from_key(key, self.settings.has_cursor)
            .map_or(DocumentOutcome::Ignored, |motion| self.apply(motion))
    }

    /// A motion in a view without a cursor.
    fn scroll_with(&mut self, motion: DocumentMotion) -> DocumentOutcome {
        let height = self.window.size().height;
        let rows = match motion {
            DocumentMotion::Up(num_rows) => -i32::from(num_rows),
            DocumentMotion::Down(num_rows) => i32::from(num_rows),
            DocumentMotion::HalfPageUp => -i32::from(half_page(height)),
            DocumentMotion::HalfPageDown => i32::from(half_page(height)),
            DocumentMotion::PageUp => -i32::from(height),
            DocumentMotion::PageDown => i32::from(height),
            DocumentMotion::Start => i32::MIN,
            DocumentMotion::End => i32::MAX,
            DocumentMotion::Left(num_columns) => {
                self.window.scroll_sideways(-i32::from(num_columns));
                0
            }
            DocumentMotion::Right(num_columns) => {
                self.window.scroll_sideways(i32::from(num_columns));
                0
            }
            DocumentMotion::WordForward(_)
            | DocumentMotion::WordBack(_)
            | DocumentMotion::RowStart
            | DocumentMotion::RowEnd => return DocumentOutcome::Ignored,
        };
        self.recheck_followed_column();
        self.window.scroll_by(rows);
        DocumentOutcome::Consumed
    }

    /// Scrolls by `rows`, negative toward the start, and returns the rows
    /// moved. A cursor that would leave the view moves to its nearest row.
    /// A motion that waits for a layout is shown first, and not counted.
    pub fn scroll_by(&mut self, rows: i32) -> i32 {
        let size = self.window.size();
        let has_cells = size.width > 0 && size.height > 0;
        if self.is_reveal_due && has_cells {
            self.settle(size, true);
        }
        let first_row_before = self.window.first().row;
        if self.window.scroll_by(rows) != 0 && self.settings.has_cursor {
            let first = self.window.first().row;
            let end = first + usize::from(size.height);
            self.cursor = self.cursor_space().carry_into(self.cursor, first, end);
            self.settle(size, false);
        }
        rows_moved(first_row_before, self.window.first().row)
    }

    /// Shows the first row, from its first column, with the cursor on it.
    /// Does nothing while the view has no cells.
    pub fn scroll_to_start(&mut self) {
        self.scroll_to_edge(DocumentMotion::Start, 0);
    }

    /// Shows the last row, from its first column, with the cursor on it.
    /// Does nothing while the view has no cells.
    pub fn scroll_to_end(&mut self) {
        self.scroll_to_edge(DocumentMotion::End, self.window.last_first_row());
    }

    fn scroll_to_edge(&mut self, motion: DocumentMotion, row: usize) {
        self.window.scroll_to_row(row);
        self.window.scroll_to_first_column();
        self.recheck_followed_column();
        if self.settings.has_cursor {
            self.move_cursor(motion);
        }
    }

    /// A sideways move leaves a followed column to be shown again.
    const fn recheck_followed_column(&mut self) {
        self.is_reveal_due |= self.followed_column.is_some();
    }

    /// The height given to the last layout. 0 before the first.
    #[must_use]
    pub const fn page_rows(&self) -> u16 {
        self.window.size().height
    }

    fn cursor_space(&self) -> CursorSpace<'_> {
        CursorSpace {
            document: &self.document,
            rows: self.window.rows(),
            size: self.window.size(),
        }
    }
}

impl fmt::Debug for DocumentState {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DocumentState")
            .field("document", &self.document)
            .field("settings", &self.settings)
            .field("num_rows", &self.rows().len())
            .field("cursor", &self.cursor())
            .field("scroll_offset", &self.scroll_offset())
            .finish_non_exhaustive()
    }
}
