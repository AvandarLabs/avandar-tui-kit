//! The sessions of every guard in the process, of which at most one holds steps.

use std::panic::resume_unwind;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;

use super::session::Session;
use crate::error::{StepFailure, TermError};

/// Names one guard's session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct SessionId(u64);

struct Sessions {
    last_id: u64,
    /// One for each guard that was not dropped. At most one holds steps.
    entries: Vec<(SessionId, Session)>,
}

static SESSIONS: Mutex<Sessions> = Mutex::new(Sessions {
    last_id: 0,
    entries: Vec::new(),
});

/// A writer that panicked poisons the lock, and the drop that follows still has
/// steps to undo.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Adds a session that holds nothing yet.
pub(super) fn register_session(session: Session) -> SessionId {
    let mut sessions = lock(&SESSIONS);
    sessions.last_id += 1;
    let session_id = SessionId(sessions.last_id);
    sessions.entries.push((session_id, session));
    session_id
}

/// Undoes what the session still holds and forgets it. A panic on the way is
/// passed on at the end, unless the thread is already panicking.
pub(super) fn remove_session(session_id: SessionId) {
    let first_panic = with_session(session_id, Session::undo_steps_for_drop).flatten();
    let mut sessions = lock(&SESSIONS);
    let position = sessions
        .entries
        .iter()
        .position(|(entry_id, _)| *entry_id == session_id);
    let removed_session = position.map(|index| sessions.entries.swap_remove(index));
    // The app's writer is dropped after the lock is free.
    drop(sessions);
    drop(removed_session);
    if let Some(payload) = first_panic
        && !thread::panicking()
    {
        resume_unwind(payload);
    }
}

/// Calls `use_session` with one session, unless its guard was dropped.
pub(super) fn with_session<T>(
    session_id: SessionId,
    use_session: impl FnOnce(&mut Session) -> T,
) -> Option<T> {
    lock(&SESSIONS)
        .entries
        .iter_mut()
        .find(|(entry_id, _)| *entry_id == session_id)
        .map(|(_, session)| use_session(session))
}

/// Takes the session's steps. Does nothing when they are in force.
pub(super) fn take_steps(session_id: SessionId) -> Result<(), TermError> {
    let mut sessions = lock(&SESSIONS);
    let is_held_elsewhere = sessions
        .entries
        .iter()
        .any(|(entry_id, session)| *entry_id != session_id && session.is_held());
    if is_held_elsewhere {
        return Err(TermError::AlreadyActive);
    }
    sessions
        .entries
        .iter_mut()
        .find(|(entry_id, _)| *entry_id == session_id)
        .map_or(Ok(()), |(_, session)| take_session_steps(session))
}

fn take_session_steps(session: &mut Session) -> Result<(), TermError> {
    if session.is_complete() {
        session.mark_cursor_due();
        return Ok(());
    }
    session.take_steps()
}

/// Undoes the session's steps and returns what could not be undone.
pub(super) fn undo_steps(session_id: SessionId) -> Vec<StepFailure> {
    with_session(session_id, |session| {
        if session.is_held() {
            session.undo_steps()
        } else {
            Vec::new()
        }
    })
    .unwrap_or_default()
}
