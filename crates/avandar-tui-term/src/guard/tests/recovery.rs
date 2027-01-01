//! A drop that panics halfway, and keyboard flags that could not be popped.

use std::panic::{AssertUnwindSafe, catch_unwind};

use super::*;

const UNDONE_FULL_SCREEN: [&str; 4] = [
    "-paste reporting",
    "-the hidden cursor",
    "-the alternate screen",
    "-raw mode",
];

/// The next guard of the process must not find the terminal taken.
fn assert_next_guard_is_accepted() {
    drop(
        Recording::default()
            .enter(&TerminalSettings::full_screen())
            .unwrap(),
    );
}

fn create_guard_that_panics_in_an_undo(recording: &Recording) -> TerminalGuard {
    let guard = recording
        .enter_on(&TerminalSettings::full_screen(), UNIX_RULES)
        .unwrap();
    recording.take_events();
    recording.panic_in_undos(&[TerminalStep::HiddenCursor]);
    guard
}

#[test]
fn a_drop_that_panics_in_one_step_still_undoes_the_others_and_lets_go() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let guard = create_guard_that_panics_in_an_undo(&recording);

    let payload = catch_unwind(AssertUnwindSafe(|| drop(guard))).unwrap_err();
    assert_eq!(payload.downcast_ref(), Some(&"the writer panicked"));
    assert_eq!(recording.take_events(), UNDONE_FULL_SCREEN);
    assert_next_guard_is_accepted();
}

#[test]
fn a_drop_during_unwinding_keeps_the_first_panic_and_undoes_every_step() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let guard = create_guard_that_panics_in_an_undo(&recording);

    let payload = catch_unwind(AssertUnwindSafe(move || {
        let _guard = guard;
        panic!("the app panicked");
    }))
    .map(|()| ())
    .unwrap_err();
    assert_eq!(payload.downcast_ref(), Some(&"the app panicked"));
    assert_eq!(recording.take_events(), UNDONE_FULL_SCREEN);
    assert_next_guard_is_accepted();
}

#[test]
fn a_failed_pop_is_not_tried_again_once_the_alternate_screen_was_left() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let mut guard = recording
        .enter_on(&create_full_settings(), UNIX_RULES)
        .unwrap();
    recording.take_events();
    recording.fail_undos(&[TerminalStep::KeyboardFlags]);

    let error = guard.restore().unwrap_err();
    assert_eq!(error.to_string(), "Could not undo keyboard flags");
    assert!(!guard.is_active());
    recording.take_events();
    guard.restore().unwrap();
    drop(guard);
    assert_eq!(recording.take_events(), Vec::<String>::new());
}

#[test]
fn a_failed_pop_is_tried_again_while_the_alternate_screen_is_still_on() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let mut guard = recording
        .enter_on(&create_full_settings(), UNIX_RULES)
        .unwrap();
    recording.take_events();
    recording.fail_undos(&[TerminalStep::KeyboardFlags, TerminalStep::AlternateScreen]);
    guard.restore().unwrap_err();
    recording.take_events();

    recording.fail_undos(&[]);
    drop(guard);
    assert_eq!(
        recording.take_events(),
        ["-keyboard flags", "-the alternate screen"]
    );
}
