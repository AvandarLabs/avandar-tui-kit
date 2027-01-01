//! A terminal that only records, for the tests of the guard and the hook.

use std::io::{self, Write};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::operations::TerminalOperations;
use super::plan::{CURRENT_RULES, PlatformRules};
use super::{TerminalGuard, TerminalSettings, TerminalStep};
use crate::error::TermError;

/// Held by every test that uses a guard or the hook, because both belong to the
/// whole process.
pub fn lock_terminal() -> MutexGuard<'static, ()> {
    static TERMINAL_LOCK: Mutex<()> = Mutex::new(());
    TERMINAL_LOCK.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug, Default)]
struct State {
    events: Vec<String>,
    failing_takes: Vec<TerminalStep>,
    failing_undos: Vec<TerminalStep>,
    panicking_takes: Vec<TerminalStep>,
    panicking_undos: Vec<TerminalStep>,
}

/// What happened to the terminal: `+raw mode` when a step was taken, `-raw
/// mode` when it was undone, and the text the app's own step wrote. Clones
/// share it.
#[derive(Debug, Clone, Default)]
pub struct Recording(Arc<Mutex<State>>);

impl Recording {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Enters a guard over this recording, with the rules of this build.
    ///
    /// # Errors
    ///
    /// What [`TerminalGuard::enter`] gives when a step fails.
    pub fn enter(&self, settings: &TerminalSettings) -> Result<TerminalGuard, TermError> {
        self.enter_on(settings, CURRENT_RULES)
    }

    /// Enters with the rules of one platform, so that a test reads both.
    ///
    /// # Errors
    ///
    /// What [`TerminalGuard::enter`] gives when a step fails.
    pub fn enter_on(
        &self,
        settings: &TerminalSettings,
        rules: PlatformRules,
    ) -> Result<TerminalGuard, TermError> {
        TerminalGuard::enter_operations(self.clone(), settings, rules)
    }

    /// Takes what happened since the last call.
    pub fn take_events(&self) -> Vec<String> {
        std::mem::take(&mut self.state().events)
    }

    /// Adds `event` to what happened, among the steps.
    pub fn record(&self, event: &str) {
        self.state().events.push(event.to_owned());
    }

    /// Makes taking each of `steps` fail from now on.
    pub fn fail_takes(&self, steps: &[TerminalStep]) {
        self.state().failing_takes = steps.to_vec();
    }

    /// Makes undoing each of `steps` fail from now on.
    pub fn fail_undos(&self, steps: &[TerminalStep]) {
        self.state().failing_undos = steps.to_vec();
    }

    /// Makes taking each of `steps` panic from now on.
    pub fn panic_in_takes(&self, steps: &[TerminalStep]) {
        self.state().panicking_takes = steps.to_vec();
    }

    /// Makes undoing each of `steps` panic from now on.
    pub fn panic_in_undos(&self, steps: &[TerminalStep]) {
        self.state().panicking_undos = steps.to_vec();
    }

    fn fail_if_listed(steps: &[TerminalStep], step: TerminalStep) -> io::Result<()> {
        if steps.contains(&step) {
            return Err(io::Error::other(format!("no {}", step.name())));
        }
        Ok(())
    }
}

impl TerminalOperations for Recording {
    fn take(&mut self, step: TerminalStep, settings: &TerminalSettings) -> io::Result<()> {
        self.record(&format!("+{}", step.name()));
        assert!(
            !self.state().panicking_takes.contains(&step),
            "the writer panicked"
        );
        if let (TerminalStep::App, Some(app_step)) = (step, settings.app_step) {
            (app_step.enter)(self)?;
        }
        Self::fail_if_listed(&self.state().failing_takes, step)
    }

    fn undo(&mut self, step: TerminalStep, settings: &TerminalSettings) -> io::Result<()> {
        self.record(&format!("-{}", step.name()));
        assert!(
            !self.state().panicking_undos.contains(&step),
            "the writer panicked"
        );
        if let (TerminalStep::App, Some(app_step)) = (step, settings.app_step) {
            (app_step.leave)(self)?;
        }
        Self::fail_if_listed(&self.state().failing_undos, step)
    }
}

impl Write for Recording {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.record(&String::from_utf8_lossy(bytes));
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
