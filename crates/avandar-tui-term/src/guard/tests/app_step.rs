//! The app's own step: last in, first out, and safe to undo twice.

use std::io;

use super::*;

fn enter_app(writer: &mut dyn Write) -> io::Result<()> {
    writer.write_all(b"enter")
}

fn leave_app(writer: &mut dyn Write) -> io::Result<()> {
    writer.write_all(b"leave")
}

fn fail_to_enter(writer: &mut dyn Write) -> io::Result<()> {
    writer.write_all(b"half")?;
    Err(io::Error::other("the app failed"))
}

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

/// Everything else is in force when `enter` runs, and still when `leave` runs.
#[test]
fn enter_comes_after_every_other_step_and_leave_before_them() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let settings = TerminalSettings::full_screen().with_app_step(enter_app, leave_app);
    let mut guard = recording.enter_on(&settings, UNIX_RULES).unwrap();
    let taken = [&FULL_SCREEN[..], &["+the app's own step", "enter"]].concat();
    let undone = [&["-the app's own step", "leave"], &UNDONE_FULL_SCREEN[..]].concat();
    assert_eq!(recording.take_events(), taken);
    guard.restore().unwrap();
    assert_eq!(recording.take_events(), undone);

    // Around a child program both run again.
    guard.resume().unwrap();
    assert_eq!(recording.take_events(), taken);
    drop(guard);
    assert_eq!(recording.take_events(), undone);
}

#[test]
fn an_enter_that_fails_is_left_and_everything_is_undone() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let settings = TerminalSettings::full_screen().with_app_step(fail_to_enter, leave_app);
    let error = recording.enter_on(&settings, UNIX_RULES).unwrap_err();
    assert!(matches!(
        error,
        TermError::Enter {
            step: TerminalStep::App,
            ..
        }
    ));
    let expected = [
        &FULL_SCREEN[..],
        &[
            "+the app's own step",
            "half",
            "-the app's own step",
            "leave",
        ],
        &UNDONE_FULL_SCREEN[..],
    ]
    .concat();
    assert_eq!(recording.take_events(), expected);
}

#[test]
fn a_leave_that_fails_stops_nothing_and_runs_again() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let settings = TerminalSettings::full_screen().with_app_step(enter_app, leave_app);
    let mut guard = recording.enter_on(&settings, UNIX_RULES).unwrap();
    recording.take_events();
    recording.fail_undos(&[TerminalStep::App]);
    let error = guard.restore().unwrap_err();
    assert_eq!(error.to_string(), "Could not undo the app's own step");
    let undone = [&["-the app's own step", "leave"], &UNDONE_FULL_SCREEN[..]].concat();
    assert_eq!(recording.take_events(), undone);

    recording.fail_undos(&[]);
    drop(guard);
    assert_eq!(recording.take_events(), ["-the app's own step", "leave"]);
}

/// On Windows a `leave` may write back the console mode it saved while the
/// terminal was raw, so one that runs late is followed by raw mode again.
#[test]
fn on_windows_a_leave_that_runs_again_is_followed_by_raw_mode() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let settings = TerminalSettings::full_screen().with_app_step(enter_app, leave_app);
    let mut guard = recording.enter_on(&settings, WINDOWS_RULES).unwrap();
    recording.take_events();
    recording.fail_undos(&[TerminalStep::App]);
    let error = guard.restore().unwrap_err();
    assert_eq!(error.to_string(), "Could not undo the app's own step");
    // Raw mode is undone once, after the step.
    let undone = [
        &["-the app's own step", "leave"],
        &UNDONE_FULL_SCREEN[1..],
    ]
    .concat();
    assert_eq!(recording.take_events(), undone);

    recording.fail_undos(&[]);
    drop(guard);
    assert_eq!(
        recording.take_events(),
        ["-the app's own step", "leave", "-raw mode"]
    );
}

#[test]
fn on_windows_without_raw_mode_a_leave_is_never_followed_by_it() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let settings = TerminalSettings::full_screen()
        .without_step(TerminalStep::RawMode)
        .with_app_step(enter_app, leave_app);
    let mut guard = recording.enter_on(&settings, WINDOWS_RULES).unwrap();
    recording.take_events();
    guard.restore().unwrap();
    assert_eq!(
        recording.take_events(),
        [
            "-the app's own step",
            "leave",
            "-the hidden cursor",
            "-the alternate screen",
        ]
    );
}

/// A guard whose `leave` already failed once, with raw mode undone after it.
fn create_windows_guard_with_a_failed_leave(recording: &Recording) -> TerminalGuard {
    let settings = TerminalSettings::full_screen().with_app_step(enter_app, leave_app);
    let mut guard = recording.enter_on(&settings, WINDOWS_RULES).unwrap();
    recording.fail_undos(&[TerminalStep::App]);
    guard.restore().unwrap_err();
    recording.take_events();
    guard
}

#[test]
fn on_windows_a_leave_that_fails_again_is_still_followed_by_raw_mode() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    drop(create_windows_guard_with_a_failed_leave(&recording));
    assert_eq!(
        recording.take_events(),
        ["-the app's own step", "leave", "-raw mode"]
    );
}

#[test]
fn on_windows_a_leave_that_then_panics_is_still_followed_by_raw_mode() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let guard = create_windows_guard_with_a_failed_leave(&recording);
    recording.panic_in_undos(&[TerminalStep::App]);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(guard)));
    assert!(result.is_err());
    // The recording panics where `leave` would have run.
    assert_eq!(
        recording.take_events(),
        ["-the app's own step", "-raw mode"]
    );
}
