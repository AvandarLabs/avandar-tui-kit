//! What each step does to the terminal.

use std::io::{self, Write};

use crossterm::cursor::{Hide, Show};
use crossterm::event::{PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags};
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use crossterm::{Command, ExecutableCommand, QueueableCommand};
#[cfg(feature = "mouse")]
use ratatui_mouse::MouseError;

use super::active::hold_raw_mode_changes;
use super::{TerminalSettings, TerminalStep};
use crate::error::TermError;
use crate::keyboard::{
    disable_focus_reporting, disable_paste_reporting, enable_focus_reporting,
    enable_paste_reporting,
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
            TerminalStep::RawMode => {
                let _hold = hold_raw_mode_changes();
                enable_raw_mode()
            }
            TerminalStep::AlternateScreen => execute(writer, EnterAlternateScreen),
            TerminalStep::HiddenCursor => execute(writer, Hide),
            TerminalStep::Paste => enable_paste_reporting(writer).map_err(term_error_to_cause),
            TerminalStep::Focus => enable_focus_reporting(writer).map_err(term_error_to_cause),
            TerminalStep::KeyboardFlags => write_flags(
                writer,
                PushKeyboardEnhancementFlags(settings.keyboard_flags),
            ),
            #[cfg(feature = "mouse")]
            TerminalStep::Mouse => {
                ratatui_mouse::enable_mouse_reporting(writer).map_err(mouse_error_to_cause)
            }
            TerminalStep::App => settings
                .app_step
                .map_or(Ok(()), |app_step| (app_step.enter)(writer)),
        }
    }

    fn undo(&mut self, step: TerminalStep, settings: &TerminalSettings) -> io::Result<()> {
        let writer = &mut self.writer;
        match step {
            TerminalStep::RawMode => {
                let _hold = hold_raw_mode_changes();
                disable_raw_mode()
            }
            TerminalStep::AlternateScreen => execute(writer, LeaveAlternateScreen),
            TerminalStep::HiddenCursor => execute(writer, Show),
            TerminalStep::Paste => disable_paste_reporting(writer).map_err(term_error_to_cause),
            TerminalStep::Focus => disable_focus_reporting(writer).map_err(term_error_to_cause),
            TerminalStep::KeyboardFlags => write_flags(writer, PopKeyboardEnhancementFlags),
            #[cfg(feature = "mouse")]
            TerminalStep::Mouse => {
                ratatui_mouse::disable_mouse_reporting(writer).map_err(mouse_error_to_cause)
            }
            TerminalStep::App => settings
                .app_step
                .map_or(Ok(()), |app_step| (app_step.leave)(writer)),
        }
    }
}

fn execute(writer: &mut impl Write, command: impl Command) -> io::Result<()> {
    writer.execute(command).map(|_| ())
}

/// A push or pop of the keyboard flags counts once the writer has accepted the
/// whole sequence. It is still flushed, but a failure of the flush alone is not
/// the step's: a buffered writer keeps the sequence, so taking it as not written
/// would leave the flags set, or pop an entry that belongs to someone else.
fn write_flags(writer: &mut impl Write, command: impl Command) -> io::Result<()> {
    writer.queue(command)?;
    let _ = writer.flush();
    Ok(())
}

/// The cause inside an error of [`crate::keyboard`], so that
/// [`TermError::Enter`] does not name the failure twice.
fn term_error_to_cause(error: TermError) -> io::Error {
    match error {
        TermError::Write { source } => source,
        other => io::Error::other(other),
    }
}

/// The same for the mouse step.
#[cfg(feature = "mouse")]
fn mouse_error_to_cause(error: MouseError) -> io::Error {
    match error {
        MouseError::EnableReporting(source) | MouseError::DisableReporting(source) => source,
        other => io::Error::other(other),
    }
}
