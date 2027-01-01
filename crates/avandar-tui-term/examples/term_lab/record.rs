//! Records that more than one part of the laboratory writes.

use std::error::Error;

use avandar_tui_term::colors::BackgroundColor;
use avandar_tui_term::guard::{GuardReport, SkipReason};
use avandar_tui_term::panic::BackgroundPanic;
use crossterm::event::{Event, KeyModifiers};
use serde_json::{Value, json};

use super::steps::step_to_name;

/// What the guard holds, and what just happened to it.
pub fn create_guard_record(phase: &str, is_active: bool, report: &GuardReport) -> Value {
    let active_steps: Vec<_> = report
        .active_steps
        .iter()
        .map(|step| step_to_name(*step))
        .collect();
    let skipped_steps: Vec<_> = report
        .skipped_steps
        .iter()
        .map(|skipped| {
            let reason = match &skipped.reason {
                SkipReason::Unsupported => "unsupported",
                SkipReason::AlwaysOn => "always-on",
                SkipReason::Refused { .. } => "refused",
                _ => "unknown",
            };
            json!({"step": step_to_name(skipped.step), "reason": reason})
        })
        .collect();
    json!({
        "kind": "guard",
        "phase": phase,
        "is_active": is_active,
        "active_steps": active_steps,
        "skipped_steps": skipped_steps,
    })
}

/// An event as crossterm gave it.
pub fn create_event_record(event: &Event) -> Value {
    let fields = match event {
        Event::Key(key) => json!({
            "kind": "Key",
            "code": format!("{:?}", key.code),
            "key_kind": format!("{:?}", key.kind),
            "is_shift": key.modifiers.contains(KeyModifiers::SHIFT),
        }),
        Event::Mouse(mouse) => json!({
            "kind": "Mouse",
            "mouse_kind": format!("{:?}", mouse.kind),
            "column": mouse.column,
            "row": mouse.row,
        }),
        Event::Paste(text) => json!({"kind": "Paste", "text": text}),
        Event::Resize(columns, rows) => json!({"kind": "Resize", "columns": columns, "rows": rows}),
        Event::FocusGained => json!({"kind": "FocusGained"}),
        Event::FocusLost => json!({"kind": "FocusLost"}),
    };
    json!({"kind": "event", "event": fields})
}

/// The background a question of `phase` brought, or a late answer.
pub fn create_background_record(phase: &str, color: Option<BackgroundColor>) -> Value {
    json!({
        "kind": "background",
        "phase": phase,
        "color": color.map(|color| {
            format!("#{:02x}{:02x}{:02x}", color.red, color.green, color.blue)
        }),
        "is_dark": color.map(BackgroundColor::is_dark),
    })
}

/// A panic that the toolkit kept for the app.
pub fn create_background_panic_record(background_panic: &BackgroundPanic) -> Value {
    json!({
        "kind": "background_panic",
        "thread": background_panic.thread_name,
        "location": background_panic.location,
        "message": background_panic.message,
    })
}

/// An error with everything that caused it, for example what `main` returns.
pub fn create_error_record(error: &(dyn Error + 'static)) -> Value {
    json!({"kind": "error", "message": error_to_sentence(error)})
}

/// An error and its causes in one sentence.
pub fn error_to_sentence(error: &(dyn Error + 'static)) -> String {
    error.source().map_or_else(
        || error.to_string(),
        |source| format!("{error}: {}", error_to_sentence(source)),
    )
}
