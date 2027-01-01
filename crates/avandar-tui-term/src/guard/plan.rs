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
    skipped: &'static [(TerminalStep, SkipReason)],
    /// Steps that count as in force only once they were written. Every other
    /// one does from before, so that a write that failed halfway is undone.
    armed_late: &'static [TerminalStep],
    /// Steps whose undo writes back a console mode saved while raw mode was
    /// on, so that raw mode is undone again after any late try.
    mode_restoring: &'static [TerminalStep],
}

/// macOS, Linux and every other Unix.
pub const UNIX_RULES: PlatformRules = PlatformRules {
    skipped: &[],
    // One pop too many takes an entry that belongs to someone else.
    armed_late: &[TerminalStep::KeyboardFlags],
    mode_restoring: &[],
};

/// Windows, where the console reports input and not the terminal.
pub const WINDOWS_RULES: PlatformRules = PlatformRules {
    skipped: &[
        (TerminalStep::Paste, SkipReason::Unsupported),
        (TerminalStep::Focus, SkipReason::AlwaysOn),
        (TerminalStep::KeyboardFlags, SkipReason::Unsupported),
    ],
    // Turning the mouse off without having turned it on is an error there.
    armed_late: &[
        #[cfg(feature = "mouse")]
        TerminalStep::Mouse,
    ],
    mode_restoring: &[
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
        self.skipped
            .iter()
            .find(|(skipped_step, _)| *skipped_step == step)
            .map(|(_, reason)| reason.clone())
    }

    /// Whether undoing `step` can put raw mode back on.
    pub(super) fn is_mode_restoring(self, step: TerminalStep) -> bool {
        self.mode_restoring.contains(&step)
    }

    /// Whether `step` counts as in force from before it writes.
    pub(super) fn is_armed_early(self, step: TerminalStep) -> bool {
        !self.armed_late.contains(&step)
    }
}

/// The steps `settings` asks for on a platform, in order, and those it skips.
pub(super) fn plan_steps(
    settings: &TerminalSettings,
    rules: PlatformRules,
) -> (Vec<TerminalStep>, Vec<SkippedStep>) {
    let asked_steps = || {
        STEP_ORDER
            .iter()
            .copied()
            .filter(|&step| settings.has_step(step))
    };
    let taken_steps = asked_steps()
        .filter(|&step| rules.skip_reason(step).is_none())
        .collect();
    let skipped_steps = asked_steps()
        .filter_map(|step| {
            rules
                .skip_reason(step)
                .map(|reason| SkippedStep { step, reason })
        })
        .collect();
    (taken_steps, skipped_steps)
}
