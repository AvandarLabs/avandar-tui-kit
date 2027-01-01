//! The laboratory's own panic hook, which is there before the toolkit's.

use std::panic::PanicHookInfo;
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::thread;

use avandar_tui_term::guard::TerminalGuard;
use avandar_tui_term::panic::install_panic_hook;
use serde_json::json;

use super::log::record_if_open;

/// The guard of this process, which the hook looks at and does not keep alive.
static GUARD: Mutex<Weak<Mutex<TerminalGuard>>> = Mutex::new(Weak::new());

/// Installs a hook that logs, and then the toolkit's. Rust's own prints last.
pub fn install_hooks() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        record_panic(info);
        default_hook(info);
    }));
    install_panic_hook();
}

/// Tells the hook which guard to look at.
pub fn watch_guard(guard: &Arc<Mutex<TerminalGuard>>) {
    *GUARD.lock().unwrap_or_else(PoisonError::into_inner) = Arc::downgrade(guard);
}

fn record_panic(info: &PanicHookInfo<'_>) {
    let payload = info.payload();
    let message = payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied());
    record_if_open(&json!({
        "kind": "hook",
        "thread": thread::current().name(),
        "message": message,
        "is_guard_active": is_guard_active(),
    }));
}

/// Whether the terminal is borrowed now, or nothing when that cannot be told.
fn is_guard_active() -> Option<bool> {
    let guard = GUARD
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .upgrade()?;
    let guard = guard.try_lock().ok()?;
    Some(guard.is_active())
}
