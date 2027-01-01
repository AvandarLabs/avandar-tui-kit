//! What the laboratory draws on: a frame that fills the screen, or one line.

use std::io::{self, Write};

use avandar_tui_term::screen::TerminalOutput;
use ratatui::backend::CrosstermBackend;
use ratatui::buffer::{Buffer, CellWidth};
use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use ratatui::{Frame, Terminal};

use super::args::Profile;
use super::writers::{InterruptedWriter, LoggedWriter};

/// The writer frames go through.
pub type FrameWriter = InterruptedWriter<LoggedWriter<TerminalOutput>>;

/// Fills every row, with characters of one and two cells outside ASCII.
const FILLER: &str = "é界 ─ü🦀 ";

/// Where frames go.
pub enum Canvas {
    Screen(Box<Terminal<CrosstermBackend<FrameWriter>>>),
    Prompt(FrameWriter),
}

impl Canvas {
    /// A screen for the full profile, and one line for the inline one.
    pub fn new(profile: Profile, writer: FrameWriter) -> io::Result<Self> {
        Ok(match profile {
            Profile::Full => Self::Screen(Box::new(Terminal::new(CrosstermBackend::new(writer))?)),
            Profile::Inline => Self::Prompt(writer),
        })
    }

    /// Draws `lines` and returns the text of every row that is now drawn.
    pub fn draw(&mut self, lines: &[String]) -> io::Result<Vec<String>> {
        match self {
            Self::Screen(terminal) => {
                let completed = terminal.draw(|frame| draw_lines(frame, lines))?;
                Ok(list_rows(completed.buffer))
            }
            Self::Prompt(writer) => {
                let line = lines.concat();
                writer.write_all(format!("\r\x1b[K{line}").as_bytes())?;
                writer.flush()?;
                Ok(vec![line])
            }
        }
    }

    /// Makes the next `draw` write every cell again. Nothing is asked of the
    /// terminal, unlike with `Terminal::clear`.
    pub fn forget_screen(&mut self) -> io::Result<()> {
        if let Self::Screen(terminal) = self {
            let size = terminal.size()?;
            terminal.resize(Rect::from((ratatui::layout::Position::ORIGIN, size)))?;
        }
        Ok(())
    }

    /// Leaves the shell's next line free. A full screen has nothing to leave.
    pub fn finish(&mut self) -> io::Result<()> {
        if let Self::Prompt(writer) = self {
            writer.write_all(b"\r\n")?;
            writer.flush()?;
        }
        Ok(())
    }
}

fn draw_lines(frame: &mut Frame, lines: &[String]) {
    let area = frame.area();
    let rows: Vec<Line> = (0..area.height)
        .map(|row| {
            let text = lines.get(usize::from(row)).map_or("", String::as_str);
            let filler = FILLER.repeat(usize::from(area.width) / 8);
            Line::from(format!("{row:02} {text} {filler}"))
        })
        .collect();
    frame.render_widget(Paragraph::new(rows), area);
}

/// The text of each row, without the second cell of a wide character and
/// without blanks at the end, which is how terminals report it.
fn list_rows(buffer: &Buffer) -> Vec<String> {
    let area = buffer.area;
    (area.top()..area.bottom())
        .map(|row| {
            let mut text = String::new();
            let mut column = area.left();
            while column < area.right() {
                let symbol = buffer[(column, row)].symbol();
                text.push_str(symbol);
                column += symbol.cell_width().max(1);
            }
            text.trim_end().to_owned()
        })
        .collect()
}
