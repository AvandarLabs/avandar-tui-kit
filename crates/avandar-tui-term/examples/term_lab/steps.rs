//! The guard's steps by name, for options and for the log.

use avandar_tui_term::guard::TerminalStep;

/// Each step, its name, and the last bytes that turn it on where a sequence
/// does.
const STEPS: [(TerminalStep, &str, &str); 8] = [
    (TerminalStep::RawMode, "raw-mode", ""),
    (
        TerminalStep::AlternateScreen,
        "alternate-screen",
        "\x1b[?1049h",
    ),
    (TerminalStep::HiddenCursor, "hidden-cursor", "\x1b[?25l"),
    (TerminalStep::Paste, "paste", "\x1b[?2004h"),
    (TerminalStep::Focus, "focus", "\x1b[?1004h"),
    (TerminalStep::KeyboardFlags, "keyboard-flags", "\x1b[>1u"),
    (TerminalStep::Mouse, "mouse", "\x1b[?1006h"),
    (TerminalStep::App, "app", "\x1b[?1003l"),
];

/// The step an option names.
pub fn parse_step(name: &str) -> Option<TerminalStep> {
    STEPS
        .iter()
        .find(|(_, step_name, _)| *step_name == name)
        .map(|(step, ..)| *step)
}

/// The name of a step in the log.
pub fn step_to_name(step: TerminalStep) -> &'static str {
    STEPS
        .iter()
        .find(|(known_step, ..)| *known_step == step)
        .map_or("unknown", |(_, name, _)| name)
}

/// The bytes after which a step is on. Empty for one that writes none.
pub fn step_to_last_bytes(step: TerminalStep) -> &'static [u8] {
    STEPS
        .iter()
        .find(|(known_step, ..)| *known_step == step)
        .map_or(b"", |(_, _, bytes)| bytes.as_bytes())
}

/// Every step name, for the help text and for errors.
pub fn list_step_names() -> String {
    STEPS.map(|(_, name, _)| name).join(", ")
}
