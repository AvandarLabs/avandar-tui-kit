//! The real hook over a recorded terminal, one test at a time, because the hook
//! belongs to the whole process.

use std::panic::{self, AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;

use super::response::{PanicResponse, choose_response, run_hook};
use super::*;
use crate::guard::plan::{PlatformRules, UNIX_RULES, WINDOWS_RULES};
use crate::guard::recording::{Recording, lock_terminal};
use crate::guard::{TerminalGuard, TerminalSettings, TerminalStep};

const PREVIOUS_HOOK: &str = "previous hook";

/// Runs `test` with the hook installed over one that records its calls, and
/// puts back the hook that was there.
fn with_hook(test: impl FnOnce(&Recording)) {
    with_hook_over(|| {}, test);
}

/// The same, with a previous hook that also does `work` before it returns.
fn with_hook_over(work: impl Fn() + Send + Sync + 'static, test: impl FnOnce(&Recording)) {
    let _terminal = lock_terminal();
    drop(take_background_panics());
    let recording = Recording::default();
    let calls = recording.clone();
    // The hook in place prints nothing, so what fails the test is kept here:
    // the last panic of this thread, with its place.
    let failure = Arc::new(Mutex::new(String::new()));
    let last_panic = Arc::clone(&failure);
    let test_thread = thread::current().id();
    let outer_hook = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        run_hook(info, &|info| {
            calls.record(PREVIOUS_HOOK);
            if thread::current().id() == test_thread {
                *last_panic.lock().unwrap() = info.to_string();
            }
            work();
        });
    }));
    let outcome = catch_unwind(AssertUnwindSafe(|| test(&recording)));
    drop(panic::take_hook());
    panic::set_hook(outer_hook);
    if let Err(payload) = outcome {
        eprintln!("{}", failure.lock().unwrap());
        panic::resume_unwind(payload);
    }
}

fn enter(recording: &Recording) -> TerminalGuard {
    let settings = TerminalSettings::full_screen().without_step(TerminalStep::Paste);
    let guard = recording.enter(&settings).unwrap();
    recording.take_events();
    guard
}

fn panic_here(message: &str) {
    let result = catch_unwind(AssertUnwindSafe(|| panic!("{message}")));
    assert!(result.is_err());
}

fn panic_on_a_thread(name: &str, message: &'static str) {
    let result = thread::Builder::new()
        .name(name.to_owned())
        .spawn(move || panic!("{message}"))
        .unwrap()
        .join();
    assert!(result.is_err());
}

const UNDONE: [&str; 3] = ["-the hidden cursor", "-the alternate screen", "-raw mode"];

fn undone_then_previous_hook() -> Vec<&'static str> {
    [&UNDONE[..], &[PREVIOUS_HOOK]].concat()
}

#[test]
fn the_response_follows_the_owner() {
    let owner = thread::current().id();
    let other = thread::spawn(|| thread::current().id()).join().unwrap();
    assert_eq!(choose_response(None, owner), PanicResponse::Nothing);
    assert_eq!(choose_response(Some(owner), owner), PanicResponse::Restore);
    assert_eq!(choose_response(Some(owner), other), PanicResponse::Record);
}

#[test]
fn the_owner_restores_before_the_previous_hook_and_can_resume() {
    with_hook(|recording| {
        let mut guard = enter(recording);
        panic_here("on the owner");
        assert_eq!(recording.take_events(), undone_then_previous_hook());
        assert!(!guard.is_active());
        assert_eq!(take_background_panics(), []);

        guard.resume().unwrap();
        assert!(guard.is_active());
        recording.take_events();
        drop(guard);
        assert_eq!(recording.take_events(), UNDONE);
    });
}

#[test]
fn a_background_panic_is_recorded_and_undoes_nothing() {
    with_hook(|recording| {
        let guard = enter(recording);
        panic_on_a_thread("worker", "from a thread");
        thread::Builder::new()
            .name("catcher".to_owned())
            .spawn(|| panic_here("caught there"))
            .unwrap()
            .join()
            .unwrap();
        assert_eq!(recording.take_events(), [PREVIOUS_HOOK, PREVIOUS_HOOK]);
        assert!(guard.is_active());

        let panics = take_background_panics();
        let names: Vec<_> = panics
            .iter()
            .map(|panic| panic.thread_name.as_deref().unwrap())
            .collect();
        let messages: Vec<_> = panics
            .iter()
            .map(|panic| panic.message.as_deref().unwrap())
            .collect();
        assert_eq!(names, ["worker", "catcher"]);
        assert_eq!(messages, ["from a thread", "caught there"]);
        assert!(panics[0].location.as_ref().unwrap().contains("tests.rs:"));
        assert_eq!(take_background_panics(), []);
    });
}

/// Holds the previous hook of the thread called `slow` until it is released.
/// Returns the work for the hook, a receiver that hears it has begun, and the
/// sender that lets it return.
fn hold_the_previous_hook() -> (
    impl Fn() + Send + Sync,
    mpsc::Receiver<()>,
    mpsc::Sender<()>,
) {
    let (began, has_begun) = mpsc::channel();
    let (release, is_released) = mpsc::channel::<()>();
    let is_released = Mutex::new(is_released);
    let work = move || {
        if thread::current().name() == Some("slow") {
            began.send(()).unwrap();
            is_released.lock().unwrap().recv().unwrap();
        }
    };
    (work, has_begun, release)
}

#[test]
fn an_app_that_looks_while_the_previous_hook_prints_is_told_after_it() {
    let (work, has_begun, release) = hold_the_previous_hook();
    with_hook_over(work, |recording| {
        let guard = enter(recording);
        let slow = thread::Builder::new().name("slow".to_owned());
        let worker = slow.spawn(|| panic!("printed slowly")).unwrap();
        has_begun.recv().unwrap();
        let told_early = take_background_panics();
        release.send(()).unwrap();
        assert!(worker.join().is_err());
        assert_eq!(told_early, []);
        assert_eq!(take_background_panics().len(), 1);
        drop(guard);
    });
}

#[test]
fn a_panic_is_kept_when_the_guard_is_restored_while_the_previous_hook_runs() {
    let (work, has_begun, release) = hold_the_previous_hook();
    with_hook_over(work, |recording| {
        let mut guard = enter(recording);
        let slow = thread::Builder::new().name("slow".to_owned());
        let worker = slow.spawn(|| panic!("printed slowly")).unwrap();
        has_begun.recv().unwrap();
        guard.restore().unwrap();
        release.send(()).unwrap();
        assert!(worker.join().is_err());
        assert_eq!(take_background_panics().len(), 1);
    });
}

#[test]
fn a_payload_that_is_not_text_is_recorded_without_a_message() {
    with_hook(|recording| {
        let _guard = enter(recording);
        let result = thread::spawn(|| panic::panic_any(7_i32)).join();
        assert!(result.is_err());
        assert_eq!(take_background_panics()[0].message, None);
    });
}

#[test]
fn sixteen_panics_are_kept_and_every_one_reaches_the_previous_hook() {
    with_hook(|recording| {
        let _guard = enter(recording);
        for _ in 0..=MAX_BACKGROUND_PANICS {
            panic_on_a_thread("worker", "again");
        }
        assert_eq!(recording.take_events().len(), MAX_BACKGROUND_PANICS + 1);
        assert_eq!(take_background_panics().len(), MAX_BACKGROUND_PANICS);
    });
}

#[test]
fn an_interface_on_another_thread_restores_only_with_a_claim() {
    with_hook(|recording| {
        let guard = enter(recording);
        panic_on_a_thread("interface", "without a claim");
        assert_eq!(recording.take_events(), [PREVIOUS_HOOK]);
        assert_eq!(take_background_panics().len(), 1);
        drop(guard);
        assert_eq!(recording.take_events(), UNDONE);

        let guard = enter(recording);
        let result = thread::spawn(|| {
            assert!(claim_terminal_for_current_thread());
            panic!("with a claim");
        })
        .join();
        assert!(result.is_err());
        assert_eq!(recording.take_events(), undone_then_previous_hook());
        assert!(!guard.is_active());
        assert_eq!(take_background_panics(), []);
    });
}

#[test]
fn only_the_latest_claim_counts() {
    with_hook(|recording| {
        let _guard = enter(recording);
        thread::spawn(|| assert!(claim_terminal_for_current_thread()))
            .join()
            .unwrap();
        // A thread that is still alive claims it as well.
        let (sender, receiver) = mpsc::channel::<()>();
        let (claimed, is_claimed) = mpsc::channel();
        let interface = thread::spawn(move || {
            claimed.send(claim_terminal_for_current_thread()).unwrap();
            receiver.recv().unwrap();
            panic!("on the interface's thread");
        });
        assert!(is_claimed.recv().unwrap());
        panic_here("on the first thread");
        assert_eq!(recording.take_events(), [PREVIOUS_HOOK]);
        assert_eq!(take_background_panics().len(), 1);

        sender.send(()).unwrap();
        assert!(interface.join().is_err());
        assert_eq!(recording.take_events(), undone_then_previous_hook());
    });
}

#[test]
fn without_a_guard_the_previous_hook_is_all_that_runs() {
    with_hook(|recording| {
        assert!(!claim_terminal_for_current_thread());
        panic_here("no guard");
        panic_on_a_thread("worker", "no guard");
        assert_eq!(recording.take_events(), [PREVIOUS_HOOK, PREVIOUS_HOOK]);
        assert_eq!(take_background_panics(), []);
    });
}

#[test]
fn a_panic_while_the_guard_is_working_does_not_wait_and_the_drop_restores() {
    with_hook(|recording| {
        let mut guard = enter(recording);
        recording.panic_in_undos(&[TerminalStep::AlternateScreen]);
        let result = catch_unwind(AssertUnwindSafe(|| guard.restore()));
        assert!(result.is_err());
        assert_eq!(
            recording.take_events(),
            ["-the hidden cursor", "-the alternate screen", PREVIOUS_HOOK]
        );
        recording.panic_in_undos(&[]);
        drop(guard);
        assert_eq!(
            recording.take_events(),
            ["-the alternate screen", "-raw mode"]
        );
    });
}

const APP_LEFT: [&str; 2] = ["-the app's own step", "leave"];

/// Panics with an app step whose `leave` fails in the hook, and returns what
/// the drop that follows does.
fn drop_after_a_leave_that_failed_in_the_hook(
    recording: &Recording,
    rules: PlatformRules,
) -> Vec<String> {
    let settings = TerminalSettings::full_screen()
        .without_step(TerminalStep::Paste)
        .with_app_step(
            |writer| writer.write_all(b"enter"),
            |writer| writer.write_all(b"leave"),
        );
    let guard = recording.enter_on(&settings, rules).unwrap();
    recording.take_events();
    recording.fail_undos(&[TerminalStep::App]);
    panic_here("with an app step");
    let expected = [&APP_LEFT[..], &UNDONE[..], &[PREVIOUS_HOOK]].concat();
    assert_eq!(recording.take_events(), expected);

    recording.fail_undos(&[]);
    drop(guard);
    recording.take_events()
}

#[test]
fn the_app_step_is_left_first_and_again_when_it_failed_in_the_hook() {
    with_hook(|recording| {
        let dropped = drop_after_a_leave_that_failed_in_the_hook(recording, UNIX_RULES);
        assert_eq!(dropped, APP_LEFT);
    });
}

#[test]
fn on_windows_a_leave_that_failed_in_the_hook_is_followed_by_raw_mode() {
    with_hook(|recording| {
        let dropped = drop_after_a_leave_that_failed_in_the_hook(recording, WINDOWS_RULES);
        assert_eq!(dropped, [&APP_LEFT[..], &["-raw mode"]].concat());
    });
}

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
        drop(enter(recording));
        assert_nobody_owns_the_terminal(recording);
    });
}

#[test]
fn a_drop_whose_undo_panicked_leaves_no_owner() {
    with_hook(|recording| {
        let guard = enter(recording);
        recording.panic_in_undos(&[TerminalStep::AlternateScreen]);
        let result = catch_unwind(AssertUnwindSafe(|| drop(guard)));
        assert!(result.is_err());
        assert_nobody_owns_the_terminal(recording);
    });
}

#[test]
fn dropping_a_restored_guard_keeps_the_owner_of_the_active_one() {
    with_hook(|recording| {
        let mut restored = enter(recording);
        restored.restore().unwrap();
        let active = enter(recording);
        drop(restored);
        assert_eq!(recording.take_events(), Vec::<String>::new());
        panic_here("on the owner");
        assert_eq!(recording.take_events(), undone_then_previous_hook());
        assert!(!active.is_active());
    });
}

#[test]
fn a_resume_of_a_guard_in_force_takes_the_claim_back() {
    with_hook(|recording| {
        let mut guard = enter(recording);
        thread::spawn(|| assert!(claim_terminal_for_current_thread()))
            .join()
            .unwrap();
        guard.resume().unwrap();
        assert_eq!(recording.take_events(), Vec::<String>::new());
        panic_here("on the resuming thread");
        assert_eq!(recording.take_events(), undone_then_previous_hook());
    });
}

/// Keyboard flags count only once written, so a resume that panics in them
/// holds nothing, and the next restore has to let go of the terminal.
#[test]
fn a_restore_after_a_resume_that_panicked_with_nothing_held_leaves_no_owner() {
    with_hook(|recording| {
        let settings = TerminalSettings::inline_prompt()
            .without_step(TerminalStep::RawMode)
            .without_step(TerminalStep::Paste)
            .with_step(TerminalStep::KeyboardFlags);
        let mut guard = recording.enter_on(&settings, UNIX_RULES).unwrap();
        guard.restore().unwrap();
        recording.panic_in_takes(&[TerminalStep::KeyboardFlags]);
        let result = catch_unwind(AssertUnwindSafe(|| guard.resume()));
        assert!(result.is_err());
        guard.restore().unwrap();
        assert_nobody_owns_the_terminal(recording);
    });
}

/// The first panic finds the sessions locked and leaves the owner behind. The
/// next one finds nothing held and has to let go of the terminal.
#[test]
fn a_panic_after_a_resume_that_panicked_with_nothing_held_leaves_no_owner() {
    with_hook(|recording| {
        let settings = TerminalSettings::inline_prompt()
            .without_step(TerminalStep::RawMode)
            .without_step(TerminalStep::Paste)
            .with_step(TerminalStep::KeyboardFlags);
        let mut guard = recording.enter_on(&settings, UNIX_RULES).unwrap();
        guard.restore().unwrap();
        recording.panic_in_takes(&[TerminalStep::KeyboardFlags]);
        let result = catch_unwind(AssertUnwindSafe(|| guard.resume()));
        assert!(result.is_err());
        panic_here("on the owner");
        assert!(!claim_terminal_for_current_thread());
    });
}

#[test]
fn installing_twice_calls_the_previous_hook_once() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let calls = recording.clone();
    let outer_hook = panic::take_hook();
    panic::set_hook(Box::new(move |_| calls.record(PREVIOUS_HOOK)));
    install_panic_hook();
    install_panic_hook();
    let guard = enter(&recording);
    panic_here("once");
    drop(panic::take_hook());
    panic::set_hook(outer_hook);
    assert_eq!(recording.take_events(), undone_then_previous_hook());
    assert!(!guard.is_active());
}
