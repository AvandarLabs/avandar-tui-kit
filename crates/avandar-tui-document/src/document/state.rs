//! A document being read.

use std::fmt;
use std::ops::Range;

use avandar_tui_widgets::style::Theme;
use crossterm::event::KeyEvent;
use ratatui::layout::Size;
use ratatui::text::Line;

use super::Document;
use super::layout::LayoutRules;
use super::motion::{DocumentMotion, DocumentOutcome, half_page, motion_from_key};
use super::row::{DocumentCell, DocumentRow};
use super::settings::DocumentSettings;
use super::source::DocumentPosition;
use crate::row_window::RowWindow;

#[cfg(test)]
mod tests;

/// A document being read: its content and scroll position. `Debug` shows
/// counts and positions and no text.
#[derive(Clone)]
pub struct DocumentState {
    document: Document,
    settings: DocumentSettings,
    window: RowWindow,
    /// The width and theme the rows were laid out for.
    layout_key: Option<(u16, Theme)>,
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
            layout_key: None,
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

    /// Shows other content. The scroll position stays where it is, moved back
    /// only as far as the new content requires.
    pub fn replace_document(&mut self, document: Document) {
        self.document = document;
        self.window.replace_content();
        if let Some((_, theme)) = self.layout_key.take() {
            self.lay_out(self.window.size(), &theme);
        }
    }

    /// Lays the document out for a view of `size`, records its height as the
    /// page size, and keeps the last page full. Drawing does this. A host that
    /// uses only lines calls it before it handles keys. The same arguments
    /// again cost nothing.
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
        self.window.resize(size);
    }

    /// The rows inside a view of `size`, cut to it on both sides. Fewer rows
    /// than its height when the document ends first. This is exactly what
    /// [`DocumentView`](crate::DocumentView) draws.
    #[must_use]
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        if size.width == 0 || size.height == 0 {
            return Vec::new();
        }
        let is_current =
            self.layout_key == Some((size.width, *theme)) && self.window.size() == size;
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
        self.window.positions_between(first, last)
    }

    /// Scrolls. `Start` and `End` go by rows and keep the sideways offset.
    pub fn apply(&mut self, motion: DocumentMotion) -> DocumentOutcome {
        self.scroll_with(motion)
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
            DocumentMotion::Up(count) => -i32::from(count),
            DocumentMotion::Down(count) => i32::from(count),
            DocumentMotion::HalfPageUp => -i32::from(half_page(height)),
            DocumentMotion::HalfPageDown => i32::from(half_page(height)),
            DocumentMotion::PageUp => -i32::from(height),
            DocumentMotion::PageDown => i32::from(height),
            DocumentMotion::Start => i32::MIN,
            DocumentMotion::End => i32::MAX,
            DocumentMotion::Left(count) => {
                self.window.scroll_sideways(-i32::from(count));
                0
            }
            DocumentMotion::Right(count) => {
                self.window.scroll_sideways(i32::from(count));
                0
            }
            DocumentMotion::WordForward(_)
            | DocumentMotion::WordBack(_)
            | DocumentMotion::RowStart
            | DocumentMotion::RowEnd => return DocumentOutcome::Ignored,
        };
        self.window.scroll_by(rows);
        DocumentOutcome::Consumed
    }

    /// Scrolls by `rows`, negative toward the start, and returns the rows
    /// moved.
    pub fn scroll_by(&mut self, rows: i32) -> i32 {
        self.window.scroll_by(rows)
    }

    /// Shows the first row, from its first column. Does nothing while the
    /// view has no cells.
    pub fn scroll_to_start(&mut self) {
        self.scroll_to_edge(0);
    }

    /// Shows the last row, from its first column. Does nothing while the
    /// view has no cells.
    pub fn scroll_to_end(&mut self) {
        self.scroll_to_edge(self.window.last_first_row());
    }

    fn scroll_to_edge(&mut self, row: usize) {
        self.window.scroll_to_row(row);
        self.window.scroll_to_first_column();
    }

    /// The height given to the last layout. 0 before the first.
    #[must_use]
    pub const fn page_rows(&self) -> u16 {
        self.window.size().height
    }
}

impl fmt::Debug for DocumentState {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DocumentState")
            .field("document", &self.document)
            .field("settings", &self.settings)
            .field("num_rows", &self.rows().len())
            .field("scroll_offset", &self.scroll_offset())
            .finish_non_exhaustive()
    }
}
