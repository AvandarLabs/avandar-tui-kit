//! One guard's steps: which are in force, taking them and undoing them.

use std::any::Any;
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};

use super::operations::TerminalOperations;
use super::plan::{PlatformRules, STEP_ORDER, plan_steps};
use super::{GuardReport, SkipReason, SkippedStep, TerminalSettings, TerminalStep};
use crate::error::{StepFailure, TermError};

/// What a guard holds, and how to give it back.
pub(super) struct Session {
    operations: Box<dyn TerminalOperations>,
    settings: TerminalSettings,
    rules: PlatformRules,
    /// Steps in force, in the order they were taken.
    active_steps: Vec<TerminalStep>,
    skipped_steps: Vec<SkippedStep>,
    /// The terminal was entered, or something was taken, since the cursor was
    /// last shown. ratatui hides it while drawing, so it is shown whether or
    /// not hiding it was asked for.
    is_cursor_due: bool,
}

impl Session {
    pub(super) fn new(
        operations: Box<dyn TerminalOperations>,
        settings: TerminalSettings,
        rules: PlatformRules,
    ) -> Self {
        Self {
            operations,
            settings,
            rules,
            active_steps: Vec::new(),
            skipped_steps: Vec::new(),
            is_cursor_due: false,
        }
    }

    /// Whether any step is in force.
    pub(super) const fn has_active_steps(&self) -> bool {
        !self.active_steps.is_empty()
    }

    /// Whether the terminal was entered and not given back. It still is with no
    /// step in force, because there was none to take or pastes were the only
    /// one and were turned off: the cursor has yet to be shown.
    pub(super) const fn is_held(&self) -> bool {
        self.has_active_steps() || self.is_cursor_due
    }

    /// Whether every step the settings ask for is in force.
    pub(super) fn is_complete(&self) -> bool {
        let (planned_steps, _) = plan_steps(&self.settings, self.rules);
        self.is_held()
            && planned_steps
                .iter()
                .all(|&step| self.is_active(step) || self.was_refused(step))
    }

    pub(super) fn report(&self) -> GuardReport {
        GuardReport {
            active_steps: self.active_steps.clone(),
            skipped_steps: self.skipped_steps.clone(),
        }
    }

    /// Takes every step that is not in force. When one fails, everything is
    /// undone.
    pub(super) fn take_steps(&mut self) -> Result<(), TermError> {
        let (planned_steps, skipped_steps) = plan_steps(&self.settings, self.rules);
        self.skipped_steps = skipped_steps;
        for step in planned_steps {
            if self.is_active(step) {
                continue;
            }
            match self.take_step(step) {
                Ok(()) => {}
                Err(error) if step == TerminalStep::KeyboardFlags => {
                    self.skipped_steps.push(SkippedStep {
                        step,
                        reason: SkipReason::Refused {
                            message: error.to_string(),
                        },
                    });
                }
                Err(source) => {
                    return Err(TermError::Enter {
                        step,
                        source,
                        rollback_failures: self.undo_steps(),
                    });
                }
            }
        }
        // Held even when there was no step to take: pastes may be turned on.
        self.mark_cursor_due();
        Ok(())
    }

    /// Undoes every step in force, in the reverse of [`STEP_ORDER`]. One that
    /// fails is returned and the others are still undone. It stays in force,
    /// except keyboard flags once the alternate screen was left.
    pub(super) fn undo_steps(&mut self) -> Vec<StepFailure> {
        let mut failures = Vec::new();
        for &step in STEP_ORDER.iter().rev() {
            if self.is_due(step)
                && let Err(source) = self.undo_step(step)
            {
                failures.push(StepFailure { step, source });
            }
        }
        failures
    }

    /// The same for a drop, where nothing comes later: a step that panics does
    /// not keep the others from being undone. Returns the first panic.
    pub(super) fn undo_steps_for_drop(&mut self) -> Option<Box<dyn Any + Send>> {
        let mut first_panic = None;
        for &step in STEP_ORDER.iter().rev() {
            if self.is_due(step)
                && let Err(payload) = catch_unwind(AssertUnwindSafe(|| self.undo_step(step)))
            {
                first_panic.get_or_insert(payload);
            }
        }
        first_panic
    }

    fn is_due(&self, step: TerminalStep) -> bool {
        self.is_active(step) || (step == TerminalStep::HiddenCursor && self.is_cursor_due)
    }

    /// Remembers whether pastes are wanted, and changes it now if the guard
    /// holds the terminal.
    pub(super) fn set_paste_enabled(&mut self, is_enabled: bool) -> io::Result<()> {
        let step = TerminalStep::Paste;
        self.settings = if is_enabled {
            self.settings.with_step(step)
        } else {
            self.settings.without_step(step)
        };
        if let Some(reason) = self.rules.skip_reason(step) {
            self.skipped_steps.retain(|skipped| skipped.step != step);
            if is_enabled {
                self.skipped_steps.push(SkippedStep { step, reason });
            }
            return Ok(());
        }
        if !self.is_held() || self.is_active(step) == is_enabled {
            return Ok(());
        }
        if is_enabled {
            self.take_step(step)
        } else {
            self.undo_step(step)
        }
    }

    fn take_step(&mut self, step: TerminalStep) -> io::Result<()> {
        let is_armed_early = self.rules.is_armed_early(step);
        if is_armed_early {
            self.active_steps.push(step);
        }
        self.operations.take(step, &self.settings)?;
        if !is_armed_early {
            self.active_steps.push(step);
        }
        self.is_cursor_due = true;
        Ok(())
    }

    fn undo_step(&mut self, step: TerminalStep) -> io::Result<()> {
        self.rearm_raw_mode_before(step);
        let result = self.operations.undo(step, &self.settings);
        if result.is_ok() {
            self.active_steps.retain(|&active_step| active_step != step);
            if step == TerminalStep::HiddenCursor {
                self.is_cursor_due = false;
            }
            if step == TerminalStep::AlternateScreen {
                // Flags whose pop failed belong to the screen just left. A
                // later pop would take an entry from the main screen.
                self.active_steps
                    .retain(|&active_step| active_step != TerminalStep::KeyboardFlags);
            }
        } else if !self.is_active(step) {
            self.active_steps.push(step);
        }
        result
    }

    /// Marks raw mode as in force again before an undo that can put it back.
    ///
    /// When raw mode was already undone, undoing `step` may put it back,
    /// whether it succeeds, fails or panics, so this is marked beforehand. Raw
    /// mode comes last in the reverse order, so the same pass undoes it.
    fn rearm_raw_mode_before(&mut self, step: TerminalStep) {
        if self.rules.is_mode_restoring(step)
            && self.settings.has_step(TerminalStep::RawMode)
            && !self.is_active(TerminalStep::RawMode)
        {
            self.active_steps.push(TerminalStep::RawMode);
        }
    }

    /// For a resume that finds everything still in force: the app may hide the
    /// cursor again, even if a failed restore already showed it.
    pub(super) const fn mark_cursor_due(&mut self) {
        self.is_cursor_due = true;
    }

    fn is_active(&self, step: TerminalStep) -> bool {
        self.active_steps.contains(&step)
    }

    fn was_refused(&self, step: TerminalStep) -> bool {
        self.skipped_steps
            .iter()
            .any(|skipped| skipped.step == step)
    }
}
