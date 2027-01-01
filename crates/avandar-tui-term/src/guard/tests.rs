//! What a guard would take, and in which order.

use std::io::Write;

use super::plan::{UNIX_RULES, WINDOWS_RULES, plan_steps};
use super::*;

mod settings;

const EVERY_COMMON_STEP: [TerminalStep; 6] = [
    TerminalStep::RawMode,
    TerminalStep::AlternateScreen,
    TerminalStep::HiddenCursor,
    TerminalStep::Paste,
    TerminalStep::Focus,
    TerminalStep::KeyboardFlags,
];

#[test]
fn windows_leaves_out_what_the_console_lacks() {
    let settings = TerminalSettings::full_screen()
        .with_step(TerminalStep::Focus)
        .with_step(TerminalStep::KeyboardFlags);
    let (taken_steps, skipped_steps) = plan_steps(&settings, WINDOWS_RULES);
    assert_eq!(taken_steps, EVERY_COMMON_STEP[..3]);
    let reasons: Vec<_> = skipped_steps
        .into_iter()
        .map(|skipped| (skipped.step, skipped.reason))
        .collect();
    assert_eq!(
        reasons,
        [
            (TerminalStep::Paste, SkipReason::Unsupported),
            (TerminalStep::Focus, SkipReason::AlwaysOn),
            (TerminalStep::KeyboardFlags, SkipReason::Unsupported),
        ]
    );
}
