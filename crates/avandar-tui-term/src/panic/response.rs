//! What the hook does around the one that was there.

use std::panic::PanicHookInfo;
use std::thread::{self, ThreadId};

use super::records::BackgroundPanic;
use crate::guard::active;

/// What a panic asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PanicResponse {
    /// The thread that has the terminal panicked: give it back.
    Restore,
    /// Another one did: keep a record, and leave the screen alone.
    Record,
    /// No guard is active: nothing of ours is at stake.
    Nothing,
}

/// Decides by the thread that owns the terminal, which is `None` with no guard
/// active, and the one that panicked.
pub(super) fn choose_response(owner: Option<ThreadId>, panicked_thread: ThreadId) -> PanicResponse {
    match owner {
        None => PanicResponse::Nothing,
        Some(owner) if owner == panicked_thread => PanicResponse::Restore,
        Some(_) => PanicResponse::Record,
    }
}

/// The whole hook, over the one that was there. It writes nothing for a
/// background panic, and it never waits for a guard that is at work. Who has the
/// terminal is decided first. A background panic is kept only after
/// `previous_hook` has returned, with no lock held while it runs, so that the
/// repaint it asks for covers what that hook printed.
pub(super) fn run_hook(info: &PanicHookInfo<'_>, previous_hook: &dyn Fn(&PanicHookInfo<'_>)) {
    match choose_response(active::find_owner(), thread::current().id()) {
        PanicResponse::Restore => {
            active::try_undo_active_steps();
            previous_hook(info);
        }
        PanicResponse::Record => {
            previous_hook(info);
            active::keep_background_panic(BackgroundPanic::from_hook_info(info));
        }
        PanicResponse::Nothing => previous_hook(info),
    }
}
