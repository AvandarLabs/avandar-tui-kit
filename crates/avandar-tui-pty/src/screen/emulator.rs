//! The only code that feeds the emulator.
//!
//! It is fed whole characters and sequences only, so app text and a new size
//! never land inside one.

use ratatui::{
    layout::{Position, Size},
    text::Text,
};

use super::{
    PaneModes, PaneScreen as _,
    app_text::text_to_output,
    scanner::{FILLER, OutputScanner, Piece},
    view::ScreenView,
};
use crate::queries::Question;

/// A wide character needs two columns, and the emulator cannot scroll a single
/// row.
const SMALLEST_SIZE: Size = Size::new(2, 2);

/// Switches between the two screens and leaves what is on both.
const ENTER_ALTERNATE: &[u8] = b"\x1b[?47h";
const LEAVE_ALTERNATE: &[u8] = b"\x1b[?47l";

/// Empties the alternate screen with its origin mode, scroll region and saved
/// cursor, which the emulator keeps for each screen, and comes back.
const CLEAR_ALTERNATE: &[u8] = b"\x1b[?1049h\x1b[?1049l";

/// Turns off what a child may have asked for, without touching what it drew:
/// cursor keys, origin mode, a hidden cursor, the mouse, marked pastes, the
/// keypad, styles and the scroll region.
const RESET_MODES: &[u8] = b"\x1b[?1l\x1b[?6l\x1b[?25h\x1b[?9l\x1b[?1000l\x1b[?1002l\
\x1b[?1003l\x1b[?1005l\x1b[?1006l\x1b[?2004l\x1b>\x1b[0m\x1b[r";

/// A question, and where the cursor was when it came.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AskedQuestion {
    pub question: Question,
    pub cursor: Position,
}

/// A child's screen with its history, and the user's place in it.
pub struct Emulator {
    parser: vt100::Parser,
    scanner: OutputScanner,
}

impl Emulator {
    /// A blank screen that keeps up to `scrollback_rows` rows of history.
    pub fn new(size: Size, scrollback_rows: usize) -> Self {
        let size = limit_size(size);
        Self {
            parser: vt100::Parser::new(size.height, size.width, scrollback_rows),
            scanner: OutputScanner::default(),
        }
    }

    /// Applies a child's output and returns what it asked on the way.
    pub fn feed(&mut self, output: &[u8]) -> Vec<AskedQuestion> {
        let pieces = self.scanner.scan(output);
        self.apply(pieces)
    }

    /// Writes `text` below everything on the live screen, on rows of its own.
    ///
    /// The child's scroll region is lifted meanwhile: inside it, text would
    /// overwrite the rows below the region or drop the ones it scrolls. The
    /// cursor ends no lower than the region, or the child's line feeds would
    /// neither move it nor scroll.
    ///
    /// On the alternate screen the rows that scroll off the top are not kept in
    /// history, and [`start_child`](Self::start_child) later clears that screen.
    pub fn write_app_text(&mut self, text: &Text<'_>) {
        let child_style = self.parser.screen().attributes_formatted();
        let (top, bottom) = self.scroll_region();
        self.set_scroll_region(0, self.size().height - 1);
        self.start_fresh_row();
        let pieces = OutputScanner::default().scan(text_to_output(text).as_bytes());
        self.apply(pieces);
        self.scroll_cursor_up_to(bottom);
        // A region of one row, which only a shrinking resize can leave, comes
        // back as the whole screen.
        self.set_scroll_region(top, bottom);
        self.parser.process(&child_style);
    }

    /// Makes room for a new child: below the rows of the one before, with
    /// nothing left of its modes or of a sequence it did not finish.
    pub fn start_child(&mut self) {
        self.scanner = OutputScanner::default();
        self.parser.process(LEAVE_ALTERNATE);
        self.parser.process(CLEAR_ALTERNATE);
        // Resetting the scroll region moves the cursor.
        let cursor = self.cursor();
        self.parser.process(RESET_MODES);
        self.move_cursor(cursor);
        self.start_fresh_row();
        self.parser.process(b"\x1b7");
        self.scroll_to_end();
    }

    /// `false` when the size was already this one.
    ///
    /// When the screen gets shorter, rows leave at the top until the cursor's
    /// row fits, on both screens, and the rest are cut from the bottom. Rows
    /// that leave the main screen go into the history, those of the alternate
    /// screen are dropped. A user who has scrolled back keeps their place.
    pub fn resize(&mut self, size: Size) -> bool {
        let size = limit_size(size);
        let current_size = self.size();
        if size == current_size {
            return false;
        }
        if size.width < current_size.width || size.height < current_size.height {
            // Only the screen travels. Neither decoder state nor the scanner's
            // partial command may consume a byte of the repair.
            let mut scratch = Self::new(SMALLEST_SIZE, 0);
            std::mem::swap(self.parser.screen_mut(), scratch.parser.screen_mut());
            scratch.fit_screens(size);
            std::mem::swap(self.parser.screen_mut(), scratch.parser.screen_mut());
        }
        self.parser.screen_mut().set_size(size.height, size.width);
        true
    }

    /// The size of the screen, for drawing and for fitting sequences to it.
    pub fn size(&self) -> Size {
        self.view().size()
    }

    /// The modes the child has set, which decide the bytes of keys and pastes.
    pub fn modes(&self) -> PaneModes {
        self.view().modes()
    }

    /// The screen as the user sees it.
    pub fn view(&self) -> ScreenView<'_> {
        ScreenView::new(self.parser.screen())
    }

    /// The live screen as text, wherever the user has scrolled.
    pub fn live_text(&mut self) -> String {
        self.on_live_screen(|emulator| emulator.view().text())
    }

    /// Negative is toward the oldest row. Returns the rows moved.
    pub fn scroll_by(&mut self, rows: i32) -> i32 {
        let offset_before = self.parser.screen().scrollback();
        let distance = usize::try_from(rows.unsigned_abs()).unwrap_or(usize::MAX);
        let wanted_offset = if rows < 0 {
            offset_before.saturating_add(distance)
        } else {
            offset_before.saturating_sub(distance)
        };
        self.parser.screen_mut().set_scrollback(wanted_offset);
        let offset_after = self.parser.screen().scrollback();
        let num_rows_moved =
            i32::try_from(offset_before.abs_diff(offset_after)).unwrap_or(i32::MAX);
        if offset_after > offset_before {
            -num_rows_moved
        } else {
            num_rows_moved
        }
    }

    /// Takes the user to the oldest row of the history.
    pub fn scroll_to_start(&mut self) {
        self.parser.screen_mut().set_scrollback(usize::MAX);
    }

    /// Takes the user back to the live screen.
    pub fn scroll_to_end(&mut self) {
        self.parser.screen_mut().set_scrollback(0);
    }

    fn apply(&mut self, pieces: Vec<Piece>) -> Vec<AskedQuestion> {
        let mut asked = Vec::new();
        for piece in pieces {
            match piece {
                Piece::Output(bytes) => self.parser.process(&bytes),
                Piece::Counted { command, count } => {
                    let sequence = build_counted_sequence(command, count, self.size());
                    self.parser.process(&sequence);
                }
                Piece::WideCharacter(character) => self.write_wide(character),
                Piece::Question(question) => asked.push(AskedQuestion {
                    question,
                    cursor: self.cursor(),
                }),
            }
        }
        asked
    }

    /// The emulator marks a row as wrapped only when its last column is
    /// filled. A wide character that does not fit leaves it empty, and a copy
    /// would then break the line there.
    fn write_wide(&mut self, character: char) {
        if self.is_last_column_left_empty() {
            self.write_character(FILLER);
        }
        self.write_character(character);
    }

    fn write_character(&mut self, character: char) {
        self.parser
            .process(character.encode_utf8(&mut [0; 4]).as_bytes());
    }

    fn is_last_column_left_empty(&mut self) -> bool {
        let last_column = self.size().width - 1;
        let (row, column) = self.parser.screen().cursor_position();
        column == last_column
            && self.on_live_screen(|emulator| {
                emulator
                    .parser
                    .screen()
                    .cell(row, column)
                    .is_some_and(|cell| !cell.has_contents() && !cell.is_wide_continuation())
            })
    }

    /// The cursor on the live screen, never beyond the last column.
    fn cursor(&self) -> Position {
        let (row, column) = self.parser.screen().cursor_position();
        Position::new(column.min(self.size().width - 1), row)
    }

    /// Moves the cursor to the first row below everything drawn. Scrolls when
    /// there is none. A cursor that is already lower stays on its own row. Only
    /// cells with text count as drawn.
    fn start_fresh_row(&mut self) {
        let cursor = self.cursor();
        let last_row = self.last_row_with_text();
        let Some(last_row) = last_row.filter(|last_row| *last_row >= cursor.y) else {
            self.move_cursor(Position::new(0, cursor.y));
            return;
        };
        self.move_cursor(Position::new(0, last_row));
        self.parser.process(b"\r\n");
    }

    fn last_row_with_text(&mut self) -> Option<u16> {
        self.on_live_screen(|emulator| {
            let (rows, columns) = emulator.parser.screen().size();
            (0..rows).rev().find(|row| {
                (0..columns).any(|column| {
                    emulator
                        .parser
                        .screen()
                        .cell(*row, column)
                        .is_some_and(vt100::Cell::has_contents)
                })
            })
        })
    }

    /// With no scroll region set: scrolls the screen, into the history, until
    /// the cursor's row is `row` or above.
    fn scroll_cursor_up_to(&mut self, row: u16) {
        let cursor = self.cursor();
        let excess = cursor.y.saturating_sub(row);
        if excess > 0 {
            self.parser.process(format!("\x1b[{excess}S").as_bytes());
            self.move_cursor(Position::new(cursor.x, row));
        }
    }

    /// The first and last row of the scroll region. The emulator does not tell,
    /// so the cursor is sent up and down from each row until one is inside.
    fn scroll_region(&mut self) -> (u16, u16) {
        let full_region = (0, self.size().height - 1);
        let (cursor_row, _) = self.parser.screen().cursor_position();
        let region = (0..=full_region.1)
            .map(|row| self.edges_from(row))
            .find(|edges| *edges != full_region)
            .unwrap_or(full_region);
        self.move_to_row(cursor_row);
        region
    }

    /// Where the cursor stops going up and going down from `row`: at the edges
    /// of the region from inside it, at those of the screen from outside.
    fn edges_from(&mut self, row: u16) -> (u16, u16) {
        let mut edge_after = |motion: &[u8]| {
            self.move_to_row(row);
            self.parser.process(motion);
            self.parser.screen().cursor_position().0
        };
        (edge_after(b"\x1b[65535A"), edge_after(b"\x1b[65535B"))
    }

    /// Keeps the column, and pays no heed to origin mode.
    fn move_to_row(&mut self, row: u16) {
        let row = u32::from(row) + 1;
        self.parser.process(format!("\x1b[{row}d").as_bytes());
    }

    /// Leaves the cursor, the origin mode and the saved cursor as they were.
    fn set_scroll_region(&mut self, top: u16, bottom: u16) {
        let cursor = self.cursor();
        let (first_row_number, last_row_number) = (u32::from(top) + 1, u32::from(bottom) + 1);
        self.parser
            .process(format!("\x1b[{first_row_number};{last_row_number}r").as_bytes());
        self.move_cursor(cursor);
    }

    /// Row and column by themselves, because the usual sequence for both
    /// depends on a mode of the child.
    fn move_cursor(&mut self, cursor: Position) {
        let row = u32::from(cursor.y) + 1;
        let column = u32::from(cursor.x) + 1;
        self.parser
            .process(format!("\x1b[{row}d\x1b[{column}G").as_bytes());
    }

    /// On the temporary decoder, prepare both live grids for `new_size`: keep
    /// each cursor's row, and clear a wide lead that the new edge would cut.
    /// Mode 47 retains both grids and both saved cursors.
    fn fit_screens(&mut self, new_size: Size) {
        // Before the offset is read and before a switch: entering the alternate
        // screen takes the main one to its end, and rows that leave it then
        // would not move the user's place with them.
        self.keep_cursor_row(new_size.height);
        let offset = self.parser.screen().scrollback();
        let there_and_back = if self.view().is_alternate() {
            [LEAVE_ALTERNATE, ENTER_ALTERNATE]
        } else {
            [ENTER_ALTERNATE, LEAVE_ALTERNATE]
        };
        for switch in there_and_back {
            self.parser.process(switch);
            self.keep_cursor_row(new_size.height);
            if new_size.width < self.size().width {
                self.erase_wide_characters_at(new_size.width - 1);
            }
        }
        self.parser.screen_mut().set_scrollback(offset);
    }

    /// Scrolls rows off the top until the cursor's row is within `height`. The
    /// whole screen scrolls, so that the rows reach the history.
    fn keep_cursor_row(&mut self, height: u16) {
        let last_row = height - 1;
        if self.cursor().y <= last_row {
            return;
        }
        let (top, bottom) = self.scroll_region();
        self.set_scroll_region(0, self.size().height - 1);
        self.scroll_cursor_up_to(last_row);
        self.set_scroll_region(top, bottom);
    }

    fn erase_wide_characters_at(&mut self, column: u16) {
        self.scroll_to_end();
        let cursor = self.cursor();
        for row in 0..self.size().height {
            let is_wide = self
                .parser
                .screen()
                .cell(row, column)
                .is_some_and(vt100::Cell::is_wide);
            if is_wide {
                self.move_cursor(Position::new(column, row));
                self.parser.process(b"\x1b[X");
            }
        }
        self.move_cursor(cursor);
    }

    /// Runs `read` with the view at the live screen, then puts it back.
    fn on_live_screen<R>(&mut self, read: impl FnOnce(&Self) -> R) -> R {
        let offset = self.parser.screen().scrollback();
        self.parser.screen_mut().set_scrollback(0);
        let result = read(self);
        self.parser.screen_mut().set_scrollback(offset);
        result
    }
}

/// The sequence handed to the emulator for a counted command, with no more
/// steps than the screen has columns (`@`) or rows (`L`, `T`). Further ones
/// change nothing, and the emulator would take seconds over them.
fn build_counted_sequence(command: u8, count: u16, size: Size) -> Vec<u8> {
    let limit = if command == b'@' {
        size.width
    } else {
        size.height
    };
    let count = count.min(limit);
    format!("\x1b[{count}{}", char::from(command)).into_bytes()
}

fn limit_size(size: Size) -> Size {
    Size::new(
        size.width.max(SMALLEST_SIZE.width),
        size.height.max(SMALLEST_SIZE.height),
    )
}

#[cfg(test)]
mod tests;
