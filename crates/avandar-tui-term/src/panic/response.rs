//! What the hook does before it calls the one that was there.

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
pub(super) fn choose_response(owner: Option<ThreadId>, panicked: ThreadId) -> PanicResponse {
    match owner {
        None => PanicResponse::Nothing,
        Some(owner) if owner == panicked => PanicResponse::Restore,
        Some(_) => PanicResponse::Record,
    }
}

/// The hook without the previous hook. It writes nothing for a background
/// panic, and it never waits for a guard that is at work.
pub(super) fn respond_to_panic(info: &PanicHookInfo<'_>) {
    match choose_response(active::find_owner(), thread::current().id()) {
        PanicResponse::Restore => active::try_undo_active_steps(),
        PanicResponse::Record => {
            active::keep_background_panic(BackgroundPanic::from_hook_info(info));
        }
        PanicResponse::Nothing => {}
    }
}
