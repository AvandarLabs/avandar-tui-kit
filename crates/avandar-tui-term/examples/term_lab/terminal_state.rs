//! What the terminal and its line settings are, asked from inside.

use std::io;

use serde_json::{Value, json};

use super::log::Log;

#[cfg(unix)]
#[path = "terminal_state/unix.rs"]
mod platform;
#[cfg(windows)]
#[path = "terminal_state/windows.rs"]
mod platform;

/// Whether typed text is echoed and collected into lines.
pub struct LineSettings {
    pub is_echo: bool,
    pub is_line_mode: bool,
    /// All of them, to compare one time with another.
    pub every_setting: String,
}

/// Logs the line settings of the terminal.
pub fn record_line_settings(log: &Log, phase: &str) -> io::Result<()> {
    let settings = platform::read_line_settings()?;
    log.record(json!({
        "kind": "line_settings",
        "phase": phase,
        "is_echo": settings.is_echo,
        "is_line_mode": settings.is_line_mode,
        "every_setting": settings.every_setting,
    }))
}

/// How much was typed and not read yet, in the units of the platform.
pub fn count_typed_keys() -> io::Result<u64> {
    platform::count_typed_keys()
}

/// Asks the terminal for every mode the guard sets, and logs the answers. Only
/// while nothing is being typed, because the answers arrive as input. On
/// Windows nothing is asked: the console does not pass such questions on.
pub fn record_terminal_state(log: &Log, phase: &str) -> io::Result<()> {
    let answers = platform::ask_terminal()?;
    let modes: serde_json::Map<String, Value> = answers
        .modes
        .iter()
        .map(|(mode, state)| (mode.to_string(), json!(state)))
        .collect();
    log.record(json!({
        "kind": "terminal_state",
        "phase": phase,
        "modes": modes,
        "keyboard_flags": answers.keyboard_flags,
    }))
}

/// What a terminal answered. A question without an answer has no entry.
#[derive(Debug, Default)]
pub struct TerminalAnswers {
    /// Each mode with its state: 1 for on, 2 for off, 3 and 4 for one that
    /// never changes, 0 for one it does not know.
    pub modes: Vec<(u16, u8)>,
    pub keyboard_flags: Option<u8>,
}
