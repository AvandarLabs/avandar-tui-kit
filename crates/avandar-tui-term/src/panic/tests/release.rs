//! When a guard lets go of the terminal, and who owns it afterwards.

use super::*;

/// A dropped guard leaves no owner: nothing to claim, and nothing is kept of a
/// panic elsewhere.
fn assert_nobody_owns_the_terminal(recording: &Recording) {
    recording.take_events();
    assert!(!claim_terminal_for_current_thread());
    panic_on_a_thread("worker", "after the drop");
    assert_eq!(recording.take_events(), [PREVIOUS_HOOK]);
    assert_eq!(take_background_panics(), []);
}

#[test]
fn a_guard_that_is_dropped_leaves_no_owner() {
    with_hook(|recording| {
        drop(create_entered_guard(recording));
        assert_nobody_owns_the_terminal(recording);
    });
}

#[test]
fn a_drop_whose_undo_panicked_leaves_no_owner() {
    with_hook(|recording| {
        let guard = create_entered_guard(recording);
        recording.panic_in_undos(&[TerminalStep::AlternateScreen]);
        let result = catch_unwind(AssertUnwindSafe(|| drop(guard)));
        assert!(result.is_err());
        assert_nobody_owns_the_terminal(recording);
    });
}

#[test]
fn dropping_a_restored_guard_keeps_the_owner_of_the_active_one() {
    with_hook(|recording| {
        let mut restored = create_entered_guard(recording);
        restored.restore().unwrap();
        let active = create_entered_guard(recording);
        drop(restored);
        assert_eq!(recording.take_events(), Vec::<String>::new());
        panic_here("on the owner");
        assert_eq!(
            recording.take_events(),
            build_undone_then_previous_hook_events()
        );
        assert!(!active.is_active());
    });
}

#[test]
fn a_resume_of_a_guard_in_force_takes_the_claim_back() {
    with_hook(|recording| {
        let mut guard = create_entered_guard(recording);
        thread::spawn(|| assert!(claim_terminal_for_current_thread()))
            .join()
            .unwrap();
        guard.resume().unwrap();
        assert_eq!(recording.take_events(), Vec::<String>::new());
        panic_here("on the resuming thread");
        assert_eq!(
            recording.take_events(),
            build_undone_then_previous_hook_events()
        );
    });
}

/// A guard whose only step is the keyboard flags, restored and then resumed by
/// a take that panicked.
fn create_guard_whose_resume_panicked(recording: &Recording) -> TerminalGuard {
    let settings = TerminalSettings::inline_prompt()
        .without_step(TerminalStep::RawMode)
        .without_step(TerminalStep::Paste)
        .with_step(TerminalStep::KeyboardFlags);
    let mut guard = recording.enter_on(&settings, UNIX_RULES).unwrap();
    guard.restore().unwrap();
    recording.panic_in_takes(&[TerminalStep::KeyboardFlags]);
    let result = catch_unwind(AssertUnwindSafe(|| guard.resume()));
    assert!(result.is_err());
    guard
}

/// Keyboard flags count only once written, so a resume that panics in them
/// holds nothing, and the next restore has to let go of the terminal.
#[test]
fn a_restore_after_a_resume_that_panicked_with_nothing_held_leaves_no_owner() {
    with_hook(|recording| {
        let mut guard = create_guard_whose_resume_panicked(recording);
        guard.restore().unwrap();
        assert_nobody_owns_the_terminal(recording);
    });
}

/// The first panic finds the sessions locked and leaves the owner behind. The
/// next one finds nothing held and has to let go of the terminal.
#[test]
fn a_panic_after_a_resume_that_panicked_with_nothing_held_leaves_no_owner() {
    with_hook(|recording| {
        let _guard = create_guard_whose_resume_panicked(recording);
        panic_here("on the owner");
        assert!(!claim_terminal_for_current_thread());
    });
}
