//! A panic hook that gives the terminal back before the message prints, and
//! only for the thread that has it.
//!
//! Rust runs the hook on the thread that panicked, before `catch_unwind` or a
//! `JoinHandle` turns the panic into a value. A hook that always restored would
//! take a live screen down for a background panic the app is about to handle.
//! So [`install_panic_hook`] restores only for the thread that entered the
//! guard, or claimed the terminal with [`claim_terminal_for_current_thread`].
//! What panicked elsewhere is kept for [`take_background_panics`].
//!
//! `ratatui::init` installs a hook of its own, which restores for every thread
//! and stays for good. A process that uses this one does not also call it.

use std::sync::Once;
use std::thread;

use crate::guard::active;

mod records;
mod response;
#[cfg(test)]
mod tests;

pub use records::{BackgroundPanic, MAX_BACKGROUND_PANICS};

/// Installs the hook. Later calls do nothing.
///
/// Call it after the app's own hooks and before the first
/// [`TerminalGuard::enter`](crate::guard::TerminalGuard::enter): it then
/// restores, and the app's hooks log and print on a normal screen. Each of them
/// still runs once for every panic, on every thread.
///
/// The app's own hooks must not call a guard's methods: for a panic from the
/// guard's own work, such a call would never return.
///
/// # Panics
///
/// On a thread that is panicking, where a hook cannot be changed.
pub fn install_panic_hook() {
    static INSTALLED: Once = Once::new();
    INSTALLED.call_once(|| {
        let previous_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            response::run_hook(info, &previous_hook);
        }));
    });
}

/// Makes the calling thread the one whose panic restores the terminal. Returns
/// whether a guard is active.
///
/// For an app that enters the guard on one thread and runs its interface on
/// another. It holds until another claim, `enter` or `resume`.
#[expect(
    clippy::must_use_candidate,
    reason = "it is called for what it does, often on every pass"
)]
pub fn claim_terminal_for_current_thread() -> bool {
    active::claim_ownership(thread::current().id())
}

/// Takes the background panics so far, in the order they were queued.
///
/// Each is queued once the previous hook has returned for it, so concurrent
/// panics may be queued in another order than they happened in. A slow hook
/// delays its own panic, and one that never returns leaves none.
///
/// When the result is not empty the frame has foreign text in it: repaint with
/// ratatui's `Terminal::resize`. Works after the guard is gone too.
#[must_use = "a background panic is lost once it is taken"]
pub fn take_background_panics() -> Vec<BackgroundPanic> {
    active::take_background_panics()
}
