//! Which steps are taken, in which order, and which a platform leaves out.
//!
//! Undoing is the exact reverse. Two steps depend on it. On Windows crossterm
//! saves the console mode when mouse capture starts and puts it back when it
//! stops, and with raw mode already on, that saved mode is a raw one. And
//! keyboard flags have a stack for each screen, so they are taken off before
//! the alternate screen is left.

use super::{SkipReason, SkippedStep, TerminalSettings, TerminalStep};

/// Every step in the order it is taken.
pub(super) const STEP_ORDER: &[TerminalStep] = &[
    TerminalStep::RawMode,
    TerminalStep::AlternateScreen,
    TerminalStep::HiddenCursor,
    TerminalStep::Paste,
    TerminalStep::Focus,
    TerminalStep::KeyboardFlags,
    #[cfg(feature = "mouse")]
    TerminalStep::Mouse,
    TerminalStep::App,
];

/// How one platform differs. Tests read both tables on either.
#[derive(Debug, Clone, Copy)]
pub struct PlatformRules {
    /// Steps that are not taken, and why.
    skipped_steps: &'static [(TerminalStep, SkipReason)],
    /// Steps that count as in force only once they were written. Every other
    /// one does from before, so that a write that failed halfway is undone.
    late_steps: &'static [TerminalStep],
    /// Steps whose undo writes back a console mode saved while raw mode was
    /// on, so that raw mode is undone again after any late try.
    mode_restoring_steps: &'static [TerminalStep],
}

/// macOS, Linux and every other Unix.
pub(crate) const UNIX_RULES: PlatformRules = PlatformRules {
    skipped_steps: &[],
    // One pop too many takes an entry that belongs to someone else.
    late_steps: &[TerminalStep::KeyboardFlags],
    mode_restoring_steps: &[],
};

/// Windows, where the console reports input and not the terminal.
pub(crate) const WINDOWS_RULES: PlatformRules = PlatformRules {
    skipped_steps: &[
        (TerminalStep::Paste, SkipReason::Unsupported),
        (TerminalStep::Focus, SkipReason::AlwaysOn),
        (TerminalStep::KeyboardFlags, SkipReason::Unsupported),
    ],
    // Turning the mouse off without having turned it on is an error there.
    late_steps: &[
        #[cfg(feature = "mouse")]
        TerminalStep::Mouse,
    ],
    mode_restoring_steps: &[
        #[cfg(feature = "mouse")]
        TerminalStep::Mouse,
        TerminalStep::App,
    ],
};

/// The rules of this build.
pub(super) const CURRENT_RULES: PlatformRules = if cfg!(windows) {
    WINDOWS_RULES
} else {
    UNIX_RULES
};

impl PlatformRules {
    /// Why this platform does not take `step`, if it does not.
    pub(super) fn skip_reason(self, step: TerminalStep) -> Option<SkipReason> {
        self.skipped_steps
            .iter()
            .find(|(skipped_step, _)| *skipped_step == step)
            .map(|(_, reason)| reason.clone())
    }

    /// Whether undoing `step` can put raw mode back on.
    pub(super) fn is_mode_restoring(self, step: TerminalStep) -> bool {
        self.mode_restoring_steps.contains(&step)
    }

    /// Whether `step` counts as in force from before it writes.
    pub(super) fn is_armed_early(self, step: TerminalStep) -> bool {
        !self.late_steps.contains(&step)
    }
}

/// The steps `settings` asks for on a platform, in order, and those it skips.
pub(super) fn plan_steps(
    settings: &TerminalSettings,
    rules: PlatformRules,
) -> (Vec<TerminalStep>, Vec<SkippedStep>) {
    let mut taken_steps = Vec::new();
    let mut skipped_steps = Vec::new();
    for &step in STEP_ORDER.iter().filter(|&&step| settings.has_step(step)) {
        match rules.skip_reason(step) {
            Some(reason) => skipped_steps.push(SkippedStep { step, reason }),
            None => taken_steps.push(step),
        }
    }
    (taken_steps, skipped_steps)
}
