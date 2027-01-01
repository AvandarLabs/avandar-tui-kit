//! The guard over a terminal that records: order, failures, and one at a time.

use super::plan::{UNIX_RULES, WINDOWS_RULES, plan_steps};
use super::recording::{Recording, lock_terminal};
use super::*;

mod app_step;
#[cfg(unix)]
mod bytes;
#[cfg(unix)]
mod flags;
mod paste;
mod recovery;
mod settings;

const EVERY_COMMON_STEP: [TerminalStep; 6] = [
    TerminalStep::RawMode,
    TerminalStep::AlternateScreen,
    TerminalStep::HiddenCursor,
    TerminalStep::Paste,
    TerminalStep::Focus,
    TerminalStep::KeyboardFlags,
];

const FULL_SCREEN: [&str; 4] = [
    "+raw mode",
    "+the alternate screen",
    "+the hidden cursor",
    "+paste reporting",
];

const UNDONE_FULL_SCREEN: [&str; 4] = [
    "-paste reporting",
    "-the hidden cursor",
    "-the alternate screen",
    "-raw mode",
];

fn create_full_settings() -> TerminalSettings {
    TerminalSettings::full_screen()
        .with_step(TerminalStep::Focus)
        .with_step(TerminalStep::KeyboardFlags)
}

/// What the recording shows for undoing `events` in the exact reverse.
fn build_undo_events(events: &[String]) -> Vec<String> {
    events
        .iter()
        .rev()
        .map(|event| event.replacen('+', "-", 1))
        .collect()
}

#[test]
fn a_full_screen_is_taken_in_order_and_undone_in_the_exact_reverse() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let mut guard = recording
        .enter_on(&create_full_settings(), UNIX_RULES)
        .unwrap();
    assert!(guard.is_active());
    assert_eq!(guard.report().active_steps, EVERY_COMMON_STEP);
    assert_eq!(guard.report().skipped_steps, []);
    let taken = recording.take_events();
    assert_eq!(
        taken,
        [
            "+raw mode",
            "+the alternate screen",
            "+the hidden cursor",
            "+paste reporting",
            "+focus reporting",
            "+keyboard flags",
        ]
    );

    guard.restore().unwrap();
    assert_eq!(recording.take_events(), build_undo_events(&taken));
    assert!(!guard.is_active());
    assert_eq!(guard.report().active_steps, []);
    guard.restore().unwrap();
    drop(guard);
    assert_eq!(recording.take_events(), Vec::<String>::new());
}

#[test]
fn windows_skips_what_the_console_lacks_and_says_why() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let guard = recording
        .enter_on(&create_full_settings(), WINDOWS_RULES)
        .unwrap();
    assert_eq!(
        recording.take_events(),
        ["+raw mode", "+the alternate screen", "+the hidden cursor"]
    );
    let skipped = guard.report().skipped_steps;
    let skipped: Vec<_> = skipped
        .iter()
        .map(|skipped| (skipped.step, &skipped.reason))
        .collect();
    assert_eq!(
        skipped,
        [
            (TerminalStep::Paste, &SkipReason::Unsupported),
            (TerminalStep::Focus, &SkipReason::AlwaysOn),
            (TerminalStep::KeyboardFlags, &SkipReason::Unsupported),
        ]
    );
    drop(guard);
    assert_eq!(
        recording.take_events(),
        ["-the hidden cursor", "-the alternate screen", "-raw mode"]
    );
}

#[test]
fn an_inline_prompt_never_changes_the_screen_and_still_shows_the_cursor() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let guard = recording
        .enter_on(&TerminalSettings::inline_prompt(), UNIX_RULES)
        .unwrap();
    assert_eq!(recording.take_events(), ["+raw mode", "+paste reporting"]);
    drop(guard);
    assert_eq!(
        recording.take_events(),
        ["-paste reporting", "-the hidden cursor", "-raw mode"]
    );
}

#[test]
fn a_step_that_fails_is_undone_with_every_step_before_it() {
    let _terminal = lock_terminal();
    for (index, failing_step) in EVERY_COMMON_STEP.into_iter().enumerate() {
        if failing_step == TerminalStep::KeyboardFlags {
            continue;
        }
        let recording = Recording::default();
        recording.fail_takes(&[failing_step]);
        let error = recording
            .enter_on(&create_full_settings(), UNIX_RULES)
            .unwrap_err();
        let TermError::Enter {
            step,
            source,
            rollback_failures,
        } = error
        else {
            panic!("{error:?}");
        };
        assert_eq!(step, failing_step);
        assert_eq!(source.to_string(), format!("no {}", failing_step.name()));
        assert!(rollback_failures.is_empty());

        let events = recording.take_events();
        let (taken, undone) = events.split_at(index + 1);
        let mut expected = build_undo_events(taken);
        let cursor = "-the hidden cursor".to_owned();
        if index == 1 {
            // The cursor is always shown once anything was taken.
            expected.insert(0, cursor);
        }
        assert_eq!(undone, expected, "{failing_step:?}");
    }
}

#[test]
fn keyboard_flags_that_are_refused_are_reported_and_never_popped() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    recording.fail_takes(&[TerminalStep::KeyboardFlags]);
    let mut guard = recording
        .enter_on(&create_full_settings(), UNIX_RULES)
        .unwrap();
    assert_eq!(guard.report().active_steps, EVERY_COMMON_STEP[..5]);
    assert_eq!(
        guard.report().skipped_steps,
        [SkippedStep {
            step: TerminalStep::KeyboardFlags,
            reason: SkipReason::Refused {
                message: "no keyboard flags".to_owned()
            },
        }]
    );
    recording.take_events();
    guard.resume().unwrap();
    assert_eq!(recording.take_events(), Vec::<String>::new());
    guard.restore().unwrap();
    assert!(
        !recording
            .take_events()
            .contains(&"-keyboard flags".to_owned())
    );
}

#[test]
fn a_rollback_that_fails_is_part_of_the_error() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    recording.fail_takes(&[TerminalStep::Focus]);
    recording.fail_undos(&[TerminalStep::AlternateScreen]);
    let error = recording
        .enter_on(&create_full_settings(), UNIX_RULES)
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "Could not turn on focus reporting, and the alternate screen could not be undone"
    );
    assert!(recording.take_events().contains(&"-raw mode".to_owned()));
    // Nothing of it stays behind.
    drop(Recording::default().enter(&create_full_settings()).unwrap());
}

#[test]
fn a_restore_that_fails_goes_on_and_the_next_one_retries_only_that() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let mut guard = recording
        .enter_on(&create_full_settings(), UNIX_RULES)
        .unwrap();
    let taken = recording.take_events();
    let failing_steps = [TerminalStep::Focus, TerminalStep::AlternateScreen];
    recording.fail_undos(&failing_steps);

    let error = guard.restore().unwrap_err();
    assert_eq!(recording.take_events(), build_undo_events(&taken));
    assert_eq!(
        error.to_string(),
        "Could not undo focus reporting, the alternate screen"
    );
    assert!(guard.is_active());
    assert_eq!(
        guard.report().active_steps,
        [failing_steps[1], failing_steps[0]]
    );

    assert!(guard.restore().is_err());
    let retried = ["-focus reporting", "-the alternate screen"];
    assert_eq!(recording.take_events(), retried);

    recording.fail_undos(&[]);
    drop(guard);
    assert_eq!(recording.take_events(), retried);
}

#[test]
fn resume_takes_the_same_steps_and_none_of_them_twice() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let mut guard = recording
        .enter_on(&create_full_settings(), UNIX_RULES)
        .unwrap();
    let taken = recording.take_events();
    guard.resume().unwrap();
    assert_eq!(recording.take_events(), Vec::<String>::new());

    guard.restore().unwrap();
    recording.take_events();
    guard.resume().unwrap();
    assert_eq!(recording.take_events(), taken);

    recording.fail_undos(&[TerminalStep::Paste]);
    guard.restore().unwrap_err();
    recording.fail_undos(&[]);
    recording.take_events();
    guard.resume().unwrap();
    let missing: Vec<_> = taken
        .iter()
        .filter(|event| *event != "+paste reporting")
        .cloned()
        .collect();
    assert_eq!(recording.take_events(), missing);
}

#[test]
fn a_second_guard_is_refused_until_the_first_is_restored() {
    let _terminal = lock_terminal();
    let (session, prompt) = (Recording::default(), Recording::default());
    let mut session_guard = session.enter(&TerminalSettings::full_screen()).unwrap();
    assert!(matches!(
        prompt.enter(&TerminalSettings::inline_prompt()),
        Err(TermError::AlreadyActive)
    ));
    assert_eq!(prompt.take_events(), Vec::<String>::new());
    assert!(session_guard.is_active());

    session_guard.restore().unwrap();
    let prompt_guard = prompt.enter(&TerminalSettings::inline_prompt()).unwrap();
    assert!(matches!(
        session_guard.resume(),
        Err(TermError::AlreadyActive)
    ));
    drop(prompt_guard);
    session_guard.resume().unwrap();
    assert!(session_guard.is_active());
}

#[test]
fn an_inactive_guard_holds_nothing_and_never_will() {
    let _terminal = lock_terminal();
    let mut guard = TerminalGuard::inactive();
    guard.resume().unwrap();
    guard.set_paste_enabled(true).unwrap();
    assert!(!guard.is_active());
    assert_eq!(guard.report(), GuardReport::default());
    guard.restore().unwrap();
}

#[test]
fn a_writer_that_panics_during_a_restore_blocks_nothing_and_the_drop_finishes() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let mut guard = recording
        .enter_on(&TerminalSettings::full_screen(), UNIX_RULES)
        .unwrap();
    recording.take_events();
    recording.panic_in_undos(&[TerminalStep::HiddenCursor]);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| guard.restore()));
    assert!(result.is_err());
    assert!(guard.is_active());

    recording.panic_in_undos(&[]);
    recording.take_events();
    drop(guard);
    assert_eq!(
        recording.take_events(),
        ["-the hidden cursor", "-the alternate screen", "-raw mode"]
    );
}

#[test]
fn a_guard_can_move_to_another_thread() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let guard = recording.enter(&TerminalSettings::full_screen()).unwrap();
    std::thread::spawn(move || drop(guard)).join().unwrap();
    assert!(recording.take_events().contains(&"-raw mode".to_owned()));
}

#[test]
fn a_stream_that_is_not_a_terminal_is_refused_before_anything_is_written() {
    let _terminal = lock_terminal();
    if crate::environment::TerminalEnvironment::detect()
        .streams
        .is_stdout_terminal
    {
        // `cargo test -- --nocapture` in a terminal: there is nothing to refuse.
        return;
    }
    assert!(matches!(
        TerminalGuard::enter(ScreenChoice::Stdout, &TerminalSettings::full_screen()),
        Err(TermError::NoTerminal {
            choice: ScreenChoice::Stdout,
            source: None
        })
    ));
}
