//! What each step does to the terminal.

use std::io::{self, Write};

use crossterm::cursor::{Hide, Show};
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use crossterm::{Command, ExecutableCommand};
#[cfg(feature = "mouse")]
use ratatui_mouse::MouseError;

use super::{TerminalSettings, TerminalStep};
use crate::error::TermError;
use crate::keyboard::{
    disable_focus_reporting, disable_paste_reporting, enable_focus_reporting,
    enable_paste_reporting, pop_keyboard_flags, push_keyboard_flags,
};

/// Takes and undoes one step. Tests record them instead.
pub(super) trait TerminalOperations: Send {
    fn take(&mut self, step: TerminalStep, settings: &TerminalSettings) -> io::Result<()>;
    fn undo(&mut self, step: TerminalStep, settings: &TerminalSettings) -> io::Result<()>;
}

/// The real terminal, through crossterm and one writer.
pub(super) struct CrosstermOperations<W> {
    writer: W,
}

impl<W: Write + Send> CrosstermOperations<W> {
    pub(super) const fn new(writer: W) -> Self {
        Self { writer }
    }
}

impl<W: Write + Send> TerminalOperations for CrosstermOperations<W> {
    fn take(&mut self, step: TerminalStep, settings: &TerminalSettings) -> io::Result<()> {
        let writer = &mut self.writer;
        match step {
            TerminalStep::RawMode => enable_raw_mode(),
            TerminalStep::AlternateScreen => execute(writer, EnterAlternateScreen),
            TerminalStep::HiddenCursor => execute(writer, Hide),
            TerminalStep::Paste => enable_paste_reporting(writer).map_err(into_cause),
            TerminalStep::Focus => enable_focus_reporting(writer).map_err(into_cause),
            TerminalStep::KeyboardFlags => {
                push_keyboard_flags(writer, settings.keyboard_flags).map_err(into_cause)
            }
            #[cfg(feature = "mouse")]
            TerminalStep::Mouse => {
                ratatui_mouse::enable_mouse_reporting(writer).map_err(into_mouse_cause)
            }
            TerminalStep::App => settings.app_step.map_or(Ok(()), |app| (app.enter)(writer)),
        }
    }

    fn undo(&mut self, step: TerminalStep, settings: &TerminalSettings) -> io::Result<()> {
        let writer = &mut self.writer;
        match step {
            TerminalStep::RawMode => disable_raw_mode(),
            TerminalStep::AlternateScreen => execute(writer, LeaveAlternateScreen),
            TerminalStep::HiddenCursor => execute(writer, Show),
            TerminalStep::Paste => disable_paste_reporting(writer).map_err(into_cause),
            TerminalStep::Focus => disable_focus_reporting(writer).map_err(into_cause),
            TerminalStep::KeyboardFlags => pop_keyboard_flags(writer).map_err(into_cause),
            #[cfg(feature = "mouse")]
            TerminalStep::Mouse => {
                ratatui_mouse::disable_mouse_reporting(writer).map_err(into_mouse_cause)
            }
            TerminalStep::App => settings.app_step.map_or(Ok(()), |app| (app.leave)(writer)),
        }
    }
}

fn execute(writer: &mut impl Write, command: impl Command) -> io::Result<()> {
    writer.execute(command).map(|_| ())
}

/// The cause inside an error of [`crate::keyboard`], so that
/// [`TermError::Enter`] does not name the failure twice.
fn into_cause(error: TermError) -> io::Error {
    match error {
        TermError::Write { source } => source,
        other => io::Error::other(other),
    }
}

/// The same for the mouse step.
#[cfg(feature = "mouse")]
fn into_mouse_cause(error: MouseError) -> io::Error {
    match error {
        MouseError::EnableReporting(source) | MouseError::DisableReporting(source) => source,
        other => io::Error::other(other),
    }
}
