//! Turning whole pastes on and off while the guard is held.

use super::*;

fn create_guard_without_paste(recording: &Recording, rules: PlatformRules) -> TerminalGuard {
    let settings = TerminalSettings::full_screen().without_step(TerminalStep::Paste);
    let guard = recording.enter_on(&settings, rules).unwrap();
    recording.take_events();
    guard
}

#[test]
fn turning_pastes_on_writes_at_once_and_is_undone_like_any_other_step() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let mut guard = create_guard_without_paste(&recording, UNIX_RULES);
    guard.set_paste_enabled(true).unwrap();
    guard.set_paste_enabled(true).unwrap();
    assert_eq!(recording.take_events(), ["+paste reporting"]);
    assert_eq!(
        guard.report().active_steps.last(),
        Some(&TerminalStep::Paste)
    );

    guard.restore().unwrap();
    assert_eq!(recording.take_events()[0], "-paste reporting");
    guard.resume().unwrap();
    assert!(
        recording
            .take_events()
            .contains(&"+paste reporting".to_owned())
    );

    guard.set_paste_enabled(false).unwrap();
    guard.set_paste_enabled(false).unwrap();
    assert_eq!(recording.take_events(), ["-paste reporting"]);
}

#[test]
fn a_restored_guard_remembers_it_for_resume_and_writes_nothing() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let mut guard = create_guard_without_paste(&recording, UNIX_RULES);
    guard.restore().unwrap();
    recording.take_events();
    guard.set_paste_enabled(true).unwrap();
    assert_eq!(recording.take_events(), Vec::<String>::new());
    guard.resume().unwrap();
    assert!(
        recording
            .take_events()
            .contains(&"+paste reporting".to_owned())
    );
}

#[test]
fn a_failed_write_is_an_error_and_restore_still_turns_pastes_off() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let mut guard = create_guard_without_paste(&recording, UNIX_RULES);
    recording.fail_takes(&[TerminalStep::Paste]);
    assert!(matches!(
        guard.set_paste_enabled(true),
        Err(TermError::Write { .. })
    ));
    assert!(guard.report().active_steps.contains(&TerminalStep::Paste));
    recording.take_events();
    guard.restore().unwrap();
    assert_eq!(recording.take_events()[0], "-paste reporting");
}

#[test]
fn windows_lists_it_as_skipped_while_it_is_wanted() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let mut guard = create_guard_without_paste(&recording, WINDOWS_RULES);
    assert_eq!(guard.report().skipped_steps, []);
    guard.set_paste_enabled(true).unwrap();
    guard.set_paste_enabled(true).unwrap();
    assert_eq!(recording.take_events(), Vec::<String>::new());
    assert_eq!(
        guard.report().skipped_steps,
        [SkippedStep {
            step: TerminalStep::Paste,
            reason: SkipReason::Unsupported,
        }]
    );
    guard.set_paste_enabled(false).unwrap();
    assert_eq!(guard.report().skipped_steps, []);
}

#[test]
fn a_guard_with_no_other_step_still_writes_and_still_shows_the_cursor() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let settings = TerminalSettings::inline_prompt().without_step(TerminalStep::RawMode);
    let mut guard = recording.enter_on(&settings, UNIX_RULES).unwrap();
    recording.take_events();
    guard.set_paste_enabled(false).unwrap();
    assert!(!guard.is_active());
    assert!(matches!(
        Recording::default().enter(&TerminalSettings::full_screen()),
        Err(TermError::AlreadyActive)
    ));
    guard.set_paste_enabled(true).unwrap();
    guard.set_paste_enabled(false).unwrap();
    guard.restore().unwrap();
    assert_eq!(
        recording.take_events(),
        [
            "-paste reporting",
            "+paste reporting",
            "-paste reporting",
            "-the hidden cursor",
        ]
    );
    drop(Recording::default().enter(&settings).unwrap());
}

#[test]
fn a_resume_with_no_step_to_take_still_lets_pastes_be_turned_on() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let settings = TerminalSettings::inline_prompt().without_step(TerminalStep::RawMode);
    let mut guard = recording.enter_on(&settings, UNIX_RULES).unwrap();
    guard.set_paste_enabled(false).unwrap();
    guard.restore().unwrap();
    guard.resume().unwrap();
    recording.take_events();
    guard.set_paste_enabled(true).unwrap();
    assert_eq!(recording.take_events(), ["+paste reporting"]);
    guard.restore().unwrap();
    assert_eq!(
        recording.take_events(),
        ["-paste reporting", "-the hidden cursor"]
    );
}

#[test]
fn a_guard_entered_with_no_steps_still_lets_pastes_be_turned_on() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let settings = TerminalSettings::inline_prompt()
        .without_step(TerminalStep::RawMode)
        .without_step(TerminalStep::Paste);
    let mut guard = recording.enter_on(&settings, UNIX_RULES).unwrap();
    guard.set_paste_enabled(true).unwrap();
    assert_eq!(recording.take_events(), ["+paste reporting"]);
    guard.restore().unwrap();
    assert_eq!(
        recording.take_events(),
        ["-paste reporting", "-the hidden cursor"]
    );
}

#[test]
fn a_failed_disable_leaves_the_step_in_force_for_a_later_call_restore_or_drop() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let mut guard = create_guard_without_paste(&recording, UNIX_RULES);
    guard.set_paste_enabled(true).unwrap();
    recording.fail_undos(&[TerminalStep::Paste]);
    for _ in 0..2 {
        recording.take_events();
        assert!(matches!(
            guard.set_paste_enabled(false),
            Err(TermError::Write { .. })
        ));
        assert_eq!(recording.take_events(), ["-paste reporting"]);
        assert!(guard.report().active_steps.contains(&TerminalStep::Paste));
    }
    assert!(matches!(guard.restore(), Err(TermError::Restore { .. })));
    assert_eq!(recording.take_events()[0], "-paste reporting");

    recording.fail_undos(&[]);
    drop(guard);
    assert_eq!(recording.take_events(), ["-paste reporting"]);
}
