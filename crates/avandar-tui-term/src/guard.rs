//! One guard for every mode an app sets.
//!
//! ```no_run
//! use avandar_tui_term::guard::{TerminalGuard, TerminalSettings};
//! use avandar_tui_term::panic::install_panic_hook;
//! use avandar_tui_term::screen::ScreenChoice;
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! install_panic_hook();
//! let mut guard = TerminalGuard::enter(ScreenChoice::Stdout, &TerminalSettings::full_screen())?;
//! // The app draws and reads keys here.
//! guard.restore()?;
//! println!("done");
//! # Ok(())
//! # }
//! ```
//!
//! Dropping the guard restores too, and so does the panic hook. Calling
//! `restore` is how an app learns that something could not be undone. An app
//! that ends with [`std::process::exit`] has to call it, because nothing is
//! dropped then.
//!
//! **Around a child program:** `restore`, run it, `resume`, then ratatui's
//! `Terminal::resize` with the current size, which repaints everything.
//! `Terminal::clear` would ask the terminal where its cursor is, and that answer
//! can take the app's next key with it.

use std::io::Write;

use crate::error::TermError;
use crate::screen::{ScreenChoice, TerminalOutput};

pub(crate) mod active;
#[cfg(target_os = "linux")]
pub(crate) use active::hold_raw_mode_changes;
mod operations;
pub(crate) mod plan;
#[cfg(test)]
pub(crate) mod recording;
mod session;
mod settings;
#[cfg(test)]
mod tests;

use active::SessionId;
use operations::{CrosstermOperations, TerminalOperations};
use plan::{CURRENT_RULES, PlatformRules};
use session::Session;

pub use settings::{AppStepFunction, TerminalSettings, TerminalStep};

/// Why a step the app asked for was not taken.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SkipReason {
    /// This platform has no such mode.
    Unsupported,
    /// The platform always behaves this way.
    AlwaysOn,
    /// The keyboard flags could not be pushed. Never fatal.
    Refused {
        /// Why, in the words of the error the writer returned.
        message: String,
    },
}

/// A step that was asked for and skipped.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SkippedStep {
    /// The step.
    pub step: TerminalStep,
    /// Why it was not taken.
    pub reason: SkipReason,
}

/// What a guard is holding.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct GuardReport {
    /// Steps in force now, in the order they were taken.
    pub active_steps: Vec<TerminalStep>,
    /// Steps that were asked for and are not in force on this platform.
    pub skipped_steps: Vec<SkippedStep>,
}

/// Holds the terminal, and gives it back on [`restore`](Self::restore), on
/// drop, and from the panic hook. `Send`, so an app may hold it on any thread.
///
/// One guard is held in a process at a time: entered or resumed, and not
/// restored since. A restored one does not count, so a prompt may enter its own
/// while a session is restored.
#[must_use = "dropping the guard gives the terminal back"]
#[derive(Debug)]
pub struct TerminalGuard {
    /// `None` for a guard that never holds anything.
    session_id: Option<SessionId>,
}

impl TerminalGuard {
    /// Opens `choice` and takes every step in `settings`. The calling thread
    /// becomes the one whose panic restores the terminal.
    ///
    /// # Errors
    ///
    /// - [`TermError::NoTerminal`] when `choice` is not a terminal.
    /// - [`TermError::AlreadyActive`] while another guard is held (entered or
    ///   resumed, and not restored since).
    /// - [`TermError::Enter`] when a step fails. The steps before it were
    ///   undone.
    pub fn enter(choice: ScreenChoice, settings: &TerminalSettings) -> Result<Self, TermError> {
        let output = TerminalOutput::open(choice)?;
        if !output.is_terminal() {
            return Err(TermError::NoTerminal {
                choice,
                source: None,
            });
        }
        Self::enter_with(output, settings)
    }

    /// The same over a writer the app made. It is not checked for being a
    /// terminal. The panic hook writes to it too, so it must not panic or wait
    /// for a lock the app may hold while drawing. Its errors are kept as it
    /// made them and can be shown, so it keeps private text out of them.
    ///
    /// # Errors
    ///
    /// - [`TermError::AlreadyActive`] while another guard is held (entered or
    ///   resumed, and not restored since).
    /// - [`TermError::Enter`] when a step fails. The steps before it were
    ///   undone.
    pub fn enter_with(
        writer: impl Write + Send + 'static,
        settings: &TerminalSettings,
    ) -> Result<Self, TermError> {
        Self::enter_operations(CrosstermOperations::new(writer), settings, CURRENT_RULES)
    }

    /// A guard that holds nothing and never will, for an app's own tests.
    pub const fn inactive() -> Self {
        Self { session_id: None }
    }

    fn enter_operations(
        operations: impl TerminalOperations + 'static,
        settings: &TerminalSettings,
        rules: PlatformRules,
    ) -> Result<Self, TermError> {
        let session = Session::new(Box::new(operations), *settings, rules);
        // The guard exists before the first step, so its drop undoes what a
        // panicking writer left.
        let mut guard = Self {
            session_id: Some(active::register_session(session)),
        };
        guard.resume()?;
        Ok(guard)
    }

    /// Undoes every step in reverse. Every step is tried. Calling it again
    /// tries only what is still in force, which is what failed, and does
    /// nothing when nothing is. On Windows, a retry of the mouse step or the
    /// app's `leave` also turns raw mode off again, even when that retry
    /// fails, because either may write back a console mode saved while raw.
    ///
    /// # Errors
    ///
    /// [`TermError::Restore`] with every step that could not be undone. They
    /// stay in force, and the drop tries them again. The exception is keyboard
    /// flags once the alternate screen was left: they are not popped again.
    pub fn restore(&mut self) -> Result<(), TermError> {
        let failures = self.session_id.map(active::undo_steps).unwrap_or_default();
        if failures.is_empty() {
            Ok(())
        } else {
            Err(TermError::Restore { failures })
        }
    }

    /// Takes the same steps again after `restore`, or after the panic hook
    /// restored for a panic the app caught. Does nothing while they are in
    /// force. The calling thread becomes the owner, as in `enter`.
    ///
    /// # Errors
    ///
    /// - [`TermError::AlreadyActive`] while another guard is held (entered or
    ///   resumed, and not restored since).
    /// - [`TermError::Enter`] when a step fails. The steps before it were
    ///   undone.
    pub fn resume(&mut self) -> Result<(), TermError> {
        self.session_id.map_or(Ok(()), active::take_steps)
    }

    /// Turns [`TerminalStep::Paste`] on or off while the guard is held, and
    /// remembers it for `resume`. The guard undoes it like any other step.
    /// Asking for what is already so writes nothing.
    ///
    /// # Errors
    ///
    /// [`TermError::Write`]. Turning it on counts as in force even then, so
    /// that `restore` still turns it off. A failed disable leaves the step in
    /// force for a later call, `restore` or the drop.
    pub fn set_paste_enabled(&mut self, is_enabled: bool) -> Result<(), TermError> {
        self.session_id
            .and_then(|session_id| {
                active::with_session(session_id, |session| session.set_paste_enabled(is_enabled))
            })
            .unwrap_or(Ok(()))
            .map_err(|source| TermError::Write { source })
    }

    /// Whether any step is in force.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.session_id
            .and_then(|session_id| {
                active::with_session(session_id, |session| session.has_active_steps())
            })
            .unwrap_or(false)
    }

    /// Which steps are in force, and which were asked for and skipped.
    #[must_use]
    pub fn report(&self) -> GuardReport {
        self.session_id
            .and_then(|session_id| active::with_session(session_id, |session| session.report()))
            .unwrap_or_default()
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        if let Some(session_id) = self.session_id {
            active::remove_session(session_id);
        }
    }
}
