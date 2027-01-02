//! What the guards, the panic hook and every thread share.
//!
//! There are two locks. Terminal writes and the app's own step run under the
//! first, so the hook only tries it. Nothing slow and no app code runs under
//! the second, so a thread that panics can always tell whose terminal it is.
//!
//! Of the sessions under the first, at most one is held: entered or resumed,
//! and not restored since.

use std::panic::resume_unwind;
use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};
use std::thread::{self, ThreadId};

use super::session::Session;
use crate::error::{StepFailure, TermError};
use crate::panic::{BackgroundPanic, MAX_BACKGROUND_PANICS};

/// Names one guard's session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct SessionId(u64);

struct Sessions {
    last_id: u64,
    /// One for each guard that was not dropped. At most one is held.
    entries: Vec<(SessionId, Session)>,
}

struct Ownership {
    /// The thread whose panic restores the terminal, while a guard holds it.
    owner: Option<ThreadId>,
    background_panics: Vec<BackgroundPanic>,
}

static SESSIONS: Mutex<Sessions> = Mutex::new(Sessions {
    last_id: 0,
    entries: Vec::new(),
});

static OWNERSHIP: Mutex<Ownership> = Mutex::new(Ownership {
    owner: None,
    background_panics: Vec::new(),
});

/// Held while raw mode changes. Nothing else runs under it, so it may be waited
/// for. It is taken after `SESSIONS`, never before.
static RAW_MODE_CHANGES: Mutex<()> = Mutex::new(());

/// Keeps every guard from turning raw mode on or off until dropped.
pub fn hold_raw_mode_changes() -> MutexGuard<'static, ()> {
    lock(&RAW_MODE_CHANGES)
}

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
    // A drop may leave a session with steps that failed. Nothing undoes them
    // later, so only the sessions that are left keep an owner.
    clear_owner_unless_any_held(&sessions);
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

/// Takes the session's steps and makes this thread the owner. Writes nothing
/// when they are in force.
pub(super) fn take_steps(session_id: SessionId) -> Result<(), TermError> {
    let mut sessions = lock(&SESSIONS);
    let is_held_elsewhere = sessions
        .entries
        .iter()
        .any(|(entry_id, session)| *entry_id != session_id && session.is_held());
    if is_held_elsewhere {
        return Err(TermError::AlreadyActive);
    }
    let result = sessions
        .entries
        .iter_mut()
        .find(|(entry_id, _)| *entry_id == session_id)
        .map_or(Ok(()), |(_, session)| take_session_steps(session));
    drop(sessions);
    result
}

fn take_session_steps(session: &mut Session) -> Result<(), TermError> {
    set_owner(Some(thread::current().id()));
    if session.is_complete() {
        session.mark_cursor_due();
        return Ok(());
    }
    let result = session.take_steps();
    clear_owner_unless_held(session);
    result
}

/// Undoes the session's steps and returns what could not be undone.
pub(super) fn undo_steps(session_id: SessionId) -> Vec<StepFailure> {
    let mut sessions = lock(&SESSIONS);
    let failures = sessions
        .entries
        .iter_mut()
        .find(|(entry_id, session)| *entry_id == session_id && session.is_held())
        .map(|(_, session)| session.undo_steps())
        .unwrap_or_default();
    // Also with nothing to undo: a resume that panicked can leave an owner.
    clear_owner_unless_any_held(&sessions);
    drop(sessions);
    failures
}

/// Undoes the steps of whichever guard holds them, for the panic hook. Does
/// nothing while the sessions are locked, because it must not wait. A guard at
/// work on the panicking thread is dropped as it unwinds, which undoes them.
/// A short call on another thread, such as `is_active`, `report` or
/// `set_paste_enabled`, locks them too: then they stay until `restore` or the
/// drop.
pub fn try_undo_active_steps() {
    let mut sessions = match SESSIONS.try_lock() {
        Ok(sessions) => sessions,
        Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
        Err(TryLockError::WouldBlock) => return,
    };
    for (_, session) in &mut sessions.entries {
        if session.is_held() {
            let _ = session.undo_steps();
        }
    }
    // Also with nothing held: a resume that panicked can leave an owner.
    clear_owner_unless_any_held(&sessions);
    drop(sessions);
}

/// The thread whose panic restores the terminal, or `None` with no guard
/// active.
pub fn find_owner() -> Option<ThreadId> {
    lock(&OWNERSHIP).owner
}

/// Makes `thread_id` the owner if a guard is active, and says whether one is.
pub fn claim_ownership(thread_id: ThreadId) -> bool {
    let mut ownership = lock(&OWNERSHIP);
    let is_guard_active = ownership.owner.is_some();
    if is_guard_active {
        ownership.owner = Some(thread_id);
    }
    is_guard_active
}

/// Keeps a background panic until it is taken, up to the limit.
pub fn keep_background_panic(background_panic: BackgroundPanic) {
    let mut ownership = lock(&OWNERSHIP);
    if ownership.background_panics.len() < MAX_BACKGROUND_PANICS {
        ownership.background_panics.push(background_panic);
    }
}

/// Takes the background panics kept so far, in the order they were queued.
pub fn take_background_panics() -> Vec<BackgroundPanic> {
    std::mem::take(&mut lock(&OWNERSHIP).background_panics)
}

fn set_owner(owner: Option<ThreadId>) {
    lock(&OWNERSHIP).owner = owner;
}

fn clear_owner_unless_any_held(sessions: &Sessions) {
    if !sessions
        .entries
        .iter()
        .any(|(_, session)| session.is_held())
    {
        set_owner(None);
    }
}

fn clear_owner_unless_held(session: &Session) {
    if !session.is_held() {
        set_owner(None);
    }
}
