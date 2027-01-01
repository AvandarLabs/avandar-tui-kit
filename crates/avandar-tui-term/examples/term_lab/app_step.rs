//! An app's own mouse setup, as the app step of the guard.
//!
//! It shows the shape and does not recommend the sequence: the last two resets
//! switch all mouse reporting off in the terminals this was measured in.

use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};

use avandar_tui_term::guard::TerminalSettings;
use crossterm::ExecutableCommand;
use crossterm::event::{DisableMouseCapture, EnableMouseCapture};
use serde_json::json;

use super::args::AppStep;
use super::log::record_if_open;

static SHOULD_FAIL_LEAVE: AtomicBool = AtomicBool::new(false);

/// Adds the step to `settings`.
pub fn add_app_step(settings: TerminalSettings, app_step: AppStep) -> TerminalSettings {
    SHOULD_FAIL_LEAVE.store(app_step == AppStep::FirstLeaveFails, Ordering::SeqCst);
    let enter = if app_step == AppStep::EnterFails {
        enter_mouse_and_fail
    } else {
        enter_mouse
    };
    settings.with_app_step(enter, leave_mouse)
}

fn enter_mouse(writer: &mut dyn Write) -> io::Result<()> {
    record_half("enter");
    writer.execute(EnableMouseCapture)?;
    writer.write_all(b"\x1b[?1002l\x1b[?1003l")?;
    writer.flush()
}

fn enter_mouse_and_fail(writer: &mut dyn Write) -> io::Result<()> {
    enter_mouse(writer)?;
    Err(io::Error::other("the app step was told to fail"))
}

fn leave_mouse(writer: &mut dyn Write) -> io::Result<()> {
    record_half("leave");
    if SHOULD_FAIL_LEAVE.swap(false, Ordering::SeqCst) {
        return Err(io::Error::other("the app step was told to fail once"));
    }
    writer.execute(DisableMouseCapture).map(|_| ())
}

fn record_half(half: &str) {
    record_if_open(&json!({"kind": "app_step", "half": half}));
}
