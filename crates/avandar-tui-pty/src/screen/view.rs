//! The emulator's screen, read as a [`PaneScreen`].

use ratatui::{
    layout::{Position, Size},
    style::{Color, Modifier, Style},
};

use super::{
    PaneCell, PaneModes, PaneScreen,
    scanner::{FILLER, REPLACEMENT},
};

/// The text a reader sees in a cell that holds `text`: nothing for the filler
/// left where a wide character did not fit, U+FFFD for the stand-in of a
/// replacement character, and otherwise `text` itself.
fn to_visible_text(text: &str) -> &str {
    if text.starts_with(FILLER) {
        ""
    } else if text.starts_with(REPLACEMENT) {
        "\u{fffd}"
    } else {
        text
    }
}

/// The visible part of an emulator's screen.
pub struct ScreenView<'a> {
    screen: &'a vt100::Screen,
}

impl<'a> ScreenView<'a> {
    pub(super) const fn new(screen: &'a vt100::Screen) -> Self {
        Self { screen }
    }

    fn row_text(&self, row: u16) -> String {
        let text: String = (0..self.size().width)
            .filter_map(|column| self.cell(column, row))
            .filter(|cell| cell.columns > 0)
            .map(|cell| if cell.text.is_empty() { " " } else { cell.text })
            .collect();
        text.trim_end().to_owned()
    }
}

impl PaneScreen for ScreenView<'_> {
    fn size(&self) -> Size {
        let (rows, columns) = self.screen.size();
        Size::new(columns, rows)
    }

    fn cell(&self, column: u16, row: u16) -> Option<PaneCell<'_>> {
        // Rows of the history keep the width they were written with.
        if column >= self.size().width {
            return None;
        }
        let cell = self.screen.cell(row, column)?;
        let columns = if cell.is_wide_continuation() {
            0
        } else if cell.is_wide() {
            2
        } else {
            1
        };
        let text = to_visible_text(cell.contents());
        Some(PaneCell::new(text, to_cell_style(cell), columns))
    }

    fn cursor(&self) -> Option<Position> {
        if self.screen.hide_cursor() {
            return None;
        }
        let size = self.size();
        let (row, column) = self.screen.cursor_position();
        let row = u16::try_from(usize::from(row) + self.screen.scrollback()).ok()?;
        // After the last column is written the cursor waits beyond it.
        let column = column.min(size.width.saturating_sub(1));
        (row < size.height).then_some(Position::new(column, row))
    }

    fn text(&self) -> String {
        let rows: Vec<String> = (0..self.size().height)
            .map(|row| self.row_text(row))
            .collect();
        rows.join("\n").trim_end_matches('\n').to_owned()
    }

    fn is_row_wrapped(&self, row: u16) -> bool {
        self.screen.row_wrapped(row)
    }

    fn is_alternate(&self) -> bool {
        self.screen.alternate_screen()
    }

    fn rows_above_end(&self) -> usize {
        self.screen.scrollback()
    }

    fn modes(&self) -> PaneModes {
        PaneModes {
            is_application_cursor: self.screen.application_cursor(),
            is_bracketed_paste: self.screen.bracketed_paste(),
        }
    }
}

fn to_cell_style(cell: &vt100::Cell) -> Style {
    let modifiers = [
        (cell.bold(), Modifier::BOLD),
        (cell.dim(), Modifier::DIM),
        (cell.italic(), Modifier::ITALIC),
        (cell.underline(), Modifier::UNDERLINED),
        (cell.inverse(), Modifier::REVERSED),
    ];
    let mut style = Style::new();
    style.fg = to_color(cell.fgcolor());
    style.bg = to_color(cell.bgcolor());
    modifiers
        .into_iter()
        .filter(|(is_on, _)| *is_on)
        .fold(style, |style, (_, modifier)| style.add_modifier(modifier))
}

const fn to_color(color: vt100::Color) -> Option<Color> {
    match color {
        vt100::Color::Default => None,
        vt100::Color::Idx(index) => Some(Color::Indexed(index)),
        vt100::Color::Rgb(red, green, blue) => Some(Color::Rgb(red, green, blue)),
    }
}
