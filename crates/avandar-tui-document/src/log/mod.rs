//! A log that shows its newest lines until the reader scrolls away.

use std::borrow::Cow;
use std::fmt;
use std::ops::Range;

use avandar_tui_widgets::style::Theme;
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::Size;
use ratatui::text::Line;

mod lines;
pub mod tail;
pub mod view;

#[cfg(test)]
mod tests;

use crate::document::layout::{LayoutRules, lay_out_line};
use crate::document::logical_line::LogicalLine;
use crate::document::source::{join_lines, snap_range};
use crate::document::{
    DocumentCell, DocumentPosition, DocumentRow, DocumentSettings, LineOverflow,
};
use crate::row_window::RowWindow;
use lines::LineBuffer;

/// How a [`LogState`] behaves.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogSettings {
    /// The most lines kept. The oldest go first. Default: 10,000.
    pub max_lines: usize,
    /// What happens to a wide line. Default: `Wrap`.
    pub overflow: LineOverflow,
}

impl Default for LogSettings {
    fn default() -> Self {
        Self {
            max_lines: 10_000,
            overflow: LineOverflow::Wrap,
        }
    }
}

/// What a log did with a key.
#[non_exhaustive]
#[must_use]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogOutcome {
    /// Not for the log. The app handles it.
    Ignored,
    /// Handled. There is nothing for the app to do.
    Consumed,
}

/// A log that shows its newest lines until the reader scrolls away. `Debug`
/// shows counts and no text.
///
/// ```
/// use avandar_tui_document::{LogSettings, LogState};
/// use avandar_tui_widgets::Theme;
/// use ratatui::layout::Size;
///
/// let mut log = LogState::new(LogSettings::default());
/// let (size, theme) = (Size::new(20, 2), Theme::from_background(None, false));
/// for line in ["one", "two", "three"] {
///     log.push_line(line);
/// }
/// log.lay_out(size, &theme);
/// assert_eq!(log.to_lines(size, &theme)[1].to_string(), "three");
///
/// log.scroll_by(-1);
/// log.push_line("four");
/// assert!(!log.is_following());
/// assert_eq!(log.to_lines(size, &theme)[1].to_string(), "two");
/// ```
#[derive(Clone)]
pub struct LogState {
    settings: LogSettings,
    lines: LineBuffer,
    /// The oldest lines that went since the last layout.
    num_dropped: usize,
    /// How many lines the last layout had. Later ones have no rows yet.
    num_laid_out: usize,
    window: RowWindow,
    /// The width and theme the rows were laid out for.
    layout_key: Option<(u16, Theme)>,
    is_following: bool,
    /// Whether the start was asked for while nothing was laid out, so the
    /// next layout with cells says whether the log fits.
    is_start_pending: bool,
    /// How many rows went from the front since every line was laid out.
    num_rows_gone: i64,
    #[cfg(test)]
    num_lines_wrapped: usize,
    /// Copies made to lay out without keeping the result.
    #[cfg(test)]
    num_copies: std::cell::Cell<usize>,
}

impl LogState {
    /// An empty log that follows its end.
    #[must_use]
    pub fn new(settings: LogSettings) -> Self {
        Self {
            settings,
            lines: LineBuffer::default(),
            num_dropped: 0,
            num_laid_out: 0,
            window: RowWindow::default(),
            layout_key: None,
            is_following: true,
            is_start_pending: false,
            num_rows_gone: 0,
            #[cfg(test)]
            num_lines_wrapped: 0,
            #[cfg(test)]
            num_copies: std::cell::Cell::new(0),
        }
    }

    /// Adds a line at the end.
    pub fn push_line(&mut self, line: impl Into<Line<'static>>) {
        self.lines.push(LogicalLine::from_styled_line(&line.into()));
        self.num_dropped += self.lines.keep_last(self.settings.max_lines);
    }

    /// Shows these lines instead, for a log that was read again. Whether it
    /// follows, and otherwise the first line in view, stay as they were.
    pub fn replace_lines<L: Into<Line<'static>>>(&mut self, lines: impl IntoIterator<Item = L>) {
        self.forget_dropped_lines();
        self.hold_shown_row();
        self.window.replace_content();
        // Cut as they come, so a long input is never held whole. None of
        // them counts as a line that left the old layout.
        let mut kept = LineBuffer::default();
        for line in lines {
            kept.push(LogicalLine::from_styled_line(&line.into()));
            kept.keep_last(self.settings.max_lines);
        }
        self.lines = kept;
        if let Some((_, theme)) = self.layout_key.take() {
            self.lay_out(self.window.size(), &theme);
        }
    }

    /// Removes every line and follows again.
    pub fn clear(&mut self) {
        self.replace_lines([""; 0]);
        self.scroll_to_end();
    }

    /// How many lines are kept.
    #[must_use]
    pub const fn num_lines(&self) -> usize {
        self.lines.len()
    }

    /// Whether no line is kept.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.num_lines() == 0
    }

    /// Whether the view stays at the end as lines arrive.
    #[must_use]
    pub const fn is_following(&self) -> bool {
        self.is_following
    }

    /// Lays the log out for a view of `size` and records its height as the
    /// page size. Drawing does this, and a host that uses only lines calls it.
    /// Only lines that came since the last time are wrapped, unless the width
    /// or the theme is another.
    pub fn lay_out(&mut self, size: Size, theme: &Theme) {
        self.forget_dropped_lines();
        let has_cells = size.width > 0 && size.height > 0;
        let key = has_cells.then_some((size.width, *theme));
        let width = if has_cells { size.width } else { 0 };
        let is_new = key.is_none() || self.layout_key != key;
        let first = if is_new { 0 } else { self.num_laid_out };
        if self.num_laid_out < self.lines.len() {
            self.hold_shown_row();
        }
        let rows = self.wrap_lines_from(first, width, theme);
        #[cfg(test)]
        {
            self.num_lines_wrapped += self.num_lines() - first;
        }
        if is_new {
            self.window.set_rows(rows);
            self.num_rows_gone = 0;
            self.layout_key = key;
        } else {
            self.window.push_rows(rows);
        }
        self.num_laid_out = self.lines.len();
        self.window.resize(size);
        if has_cells && std::mem::take(&mut self.is_start_pending) {
            self.window.scroll_to_start();
            self.is_following = self.window.last_first_row() == 0;
        }
        if self.is_following && has_cells {
            self.window.scroll_to_row(self.window.last_first_row());
        }
    }

    /// Keeps a paused log on the row it shows now. A taller view shows an
    /// earlier row than the one a smaller view goes back to, and would move
    /// toward that one as rows come.
    fn hold_shown_row(&mut self) {
        if !self.is_following && self.layout_key.is_some() {
            self.window.scroll_to_row(self.window.first().row);
        }
    }

    /// Takes the rows of lines that went out of the layout.
    fn forget_dropped_lines(&mut self) {
        let num_rows = self.window.drop_lines(self.num_dropped);
        let num_rows = i64::try_from(num_rows).unwrap_or(i64::MAX);
        self.num_rows_gone = self.num_rows_gone.saturating_add(num_rows);
        self.num_laid_out = self.num_laid_out.saturating_sub(self.num_dropped);
        self.num_dropped = 0;
    }

    fn wrap_lines_from(&self, first: usize, width: u16, theme: &Theme) -> Vec<DocumentRow> {
        let settings = DocumentSettings {
            text_overflow: self.settings.overflow,
            ..DocumentSettings::default()
        };
        let rules = LayoutRules {
            width,
            theme,
            settings: &settings,
        };
        let lines = self.lines.as_slice().iter().enumerate();
        lines
            .skip(first)
            .flat_map(|(index, line)| lay_out_line(line, index, rules))
            .collect()
    }

    /// The rows inside a view of `size`: exactly what
    /// [`LogView`](crate::LogView) draws.
    #[must_use]
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        if size.width == 0 || size.height == 0 {
            return Vec::new();
        }
        let is_current = self.layout_key == Some((size.width, *theme))
            && self.window.size() == size
            && self.num_dropped == 0
            && self.num_laid_out == self.lines.len();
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
    /// positions for [`LogState::source_text`]. Lines are counted from the
    /// oldest one kept.
    #[must_use]
    pub fn positions_between(
        &self,
        first: DocumentCell,
        last: DocumentCell,
    ) -> Range<DocumentPosition> {
        let positions = self.window.positions_between(first, last);
        self.to_kept_position(positions.start)..self.to_kept_position(positions.end)
    }

    /// A position of the last layout, counted from the oldest line kept.
    fn to_kept_position(&self, position: DocumentPosition) -> DocumentPosition {
        position
            .line
            .checked_sub(self.num_dropped)
            .map_or_else(DocumentPosition::default, |line| DocumentPosition {
                line,
                offset: position.offset,
            })
    }

    /// The text from one position to another, its lines joined with `\n`. The
    /// same as [`Document::source_text`](crate::Document::source_text).
    #[must_use]
    pub fn source_text(&self, range: Range<DocumentPosition>) -> Cow<'_, str> {
        let lines = self.lines.as_slice();
        snap_range(lines, range).map_or(Cow::Borrowed(""), |range| join_lines(lines, range))
    }

    /// Up, Down, PageUp, PageDown, Home and End. Every other key is ignored.
    pub fn handle_key(&mut self, key: &KeyEvent) -> LogOutcome {
        if key.kind == KeyEventKind::Release || key.modifiers != KeyModifiers::NONE {
            return LogOutcome::Ignored;
        }
        let page_rows = i32::from(self.page_rows());
        match key.code {
            KeyCode::Up => self.scroll_by(-1),
            KeyCode::Down => self.scroll_by(1),
            KeyCode::PageUp => self.scroll_by(-page_rows),
            KeyCode::PageDown => self.scroll_by(page_rows),
            KeyCode::Home => {
                self.scroll_to_start();
                0
            }
            KeyCode::End => {
                self.scroll_to_end();
                0
            }
            _ => return LogOutcome::Ignored,
        };
        LogOutcome::Consumed
    }

    /// Scrolls by `rows` and returns the rows moved. Moving up stops
    /// following. Reaching the last row starts it again.
    pub fn scroll_by(&mut self, rows: i32) -> i32 {
        if rows == 0 {
            return 0;
        }
        let moved = self.window.scroll_by(rows);
        if self.layout_key.is_some() {
            self.is_following = self.window.first().row == self.window.last_first_row();
        }
        moved
    }

    /// Scrolls sideways by `columns` cells, up to the widest row. Lines are
    /// wider than the view only with [`LineOverflow::Scroll`].
    pub fn scroll_sideways(&mut self, columns: i32) {
        self.window.scroll_sideways(columns);
    }

    /// Shows the first row and stops following, unless the log fits the view.
    pub fn scroll_to_start(&mut self) {
        if let Some((_, theme)) = self.layout_key {
            self.lay_out(self.window.size(), &theme);
        }
        self.window.scroll_to_start();
        self.is_start_pending = self.layout_key.is_none();
        self.is_following = !self.is_start_pending && self.window.last_first_row() == 0;
    }

    /// Shows the last row and follows.
    pub fn scroll_to_end(&mut self) {
        self.window.scroll_to_row(self.window.last_first_row());
        self.is_following = true;
        self.is_start_pending = false;
    }

    /// The height given to the last layout. 0 before the first.
    #[must_use]
    pub const fn page_rows(&self) -> u16 {
        self.window.size().height
    }

    /// One line of the last layout. `None` when it is gone.
    #[cfg(feature = "mouse")]
    pub(crate) fn laid_out_line_text(&self, line: usize) -> Option<&str> {
        let line = line.checked_sub(self.num_dropped)?;
        self.lines
            .as_slice()
            .get(line)
            .map(|line| line.text.as_str())
    }

    /// The text between two cells, with lines counted as the last layout did.
    #[cfg(feature = "mouse")]
    pub(crate) fn laid_out_positions_between(
        &self,
        first: DocumentCell,
        last: DocumentCell,
    ) -> Range<DocumentPosition> {
        self.window.positions_between(first, last)
    }

    /// How many rows went from the front since every line was laid out.
    #[cfg(feature = "mouse")]
    pub(crate) const fn num_rows_gone(&self) -> i64 {
        self.num_rows_gone
    }
}

impl fmt::Debug for LogState {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LogState")
            .field("settings", &self.settings)
            .field("num_lines", &self.num_lines())
            .field("num_rows", &self.rows().len())
            .field("is_following", &self.is_following)
            .field("scroll_offset", &self.scroll_offset())
            .finish_non_exhaustive()
    }
}
