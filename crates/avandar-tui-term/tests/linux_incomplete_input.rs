//! Input that stops in the middle of an event must not hold a bounded call.
//!
//! The harness is in `support`. The rest of an event is withheld until the
//! child says that its call has returned, so a call that waits for the rest is
//! ended by the watchdog and fails.

#![cfg(target_os = "linux")]

mod support;

use std::os::unix::process::ExitStatusExt;
use std::time::{Duration, Instant};

use avandar_tui_term::error::TermError;
use avandar_tui_term::input::InputReader;
use crossterm::event::{Event, KeyCode, KeyModifiers, MouseButton, MouseEventKind};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::process::Signal;
use support::{
    DEADLINE, HANG_UP_MARK, Launch, ONE_READ, await_input, build_text, create_reader,
    enter_raw_mode, find_child_case, print_mark, request_input, run_child, terminal,
};

/// A wait that an app with its own deadlines might pass.
const SHORT_WAIT: Duration = Duration::from_millis(50);
/// How much longer than its wait a call may take and still count as prompt.
const SLACK: Duration = Duration::from_secs(1);
/// Ctrl+Q, as a terminal sends it.
const QUIT_KEY: u8 = 0x11;

/// An event cut in two.
struct Fragment {
    head: &'static [u8],
    tail: &'static [u8],
    is_completed_by: fn(&Event) -> bool,
}

/// `é`, one byte at a time.
const UTF8: Fragment = Fragment {
    head: b"\xc3",
    tail: b"\xa9",
    is_completed_by: |event| matches!(event, Event::Key(key) if key.code == KeyCode::Char('é')),
};

/// A press of the left button in the SGR encoding, cut after the button.
const ESCAPE: Fragment = Fragment {
    head: b"\x1b[<0;",
    tail: b"5;7M",
    is_completed_by: |event| {
        matches!(event, Event::Mouse(mouse)
            if mouse.kind == MouseEventKind::Down(MouseButton::Left)
                && (mouse.column, mouse.row) == (4, 6))
    },
};

fn find_fragment(name: &str) -> &'static Fragment {
    match name {
        "utf8" => &UTF8,
        "escape" => &ESCAPE,
        other => panic!("unknown fragment {other}"),
    }
}

/// `num_keys` complete keys and then the start of `fragment`.
fn run_event_case(fragment: &str, num_keys: usize, wait: &str, launch: Launch) {
    let parts = find_fragment(fragment);
    let mut first = build_text(num_keys).into_bytes();
    first.extend_from_slice(parts.head);
    let case = format!("event {fragment} {num_keys} {wait}");
    run_child(&case, launch, vec![first, parts.tail.to_vec()]).assert_passed(&case);
}

/// A quit key, `num_keys` complete keys and the start of `fragment`, and then
/// nothing more.
fn run_discard_case(fragment: &str, num_keys: usize, launch: Launch) {
    let mut input = vec![QUIT_KEY];
    input.extend_from_slice(build_text(num_keys).as_bytes());
    input.extend_from_slice(find_fragment(fragment).head);
    let case = format!("discard {fragment} {num_keys}");
    run_child(&case, launch, vec![input]).assert_passed(&case);
}

/// Runs a call that was asked to wait for at most `wait`, and holds it to that.
fn call_within<T>(wait: Duration, call: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let result = call();
    let elapsed = start.elapsed();
    assert!(
        elapsed < wait + SLACK,
        "a call with a wait of {wait:?} took {elapsed:?}"
    );
    result
}

fn next_event_within(reader: &mut InputReader, wait: Duration) -> Result<Option<Event>, TermError> {
    call_within(wait, || reader.next_event(wait))
}

fn expect_nothing(reader: &mut InputReader, wait: Duration) {
    assert_eq!(next_event_within(reader, wait).expect("read"), None);
}

fn check_incomplete_event(fragment: &Fragment, num_keys: usize, wait: Duration) {
    let mut reader = create_reader(None);
    expect_nothing(&mut reader, Duration::ZERO);
    await_input(num_keys + fragment.head.len());
    for expected in build_text(num_keys).chars() {
        let event = next_event_within(&mut reader, Duration::ZERO).expect("read");
        assert!(matches!(event, Some(Event::Key(key)) if key.code == KeyCode::Char(expected)));
    }
    expect_nothing(&mut reader, wait);
    println!("\n[diagnostic] returned with the rest of the event withheld");
    request_input();
    let event = next_event_within(&mut reader, DEADLINE).expect("read");
    let event = event.expect("the completed event");
    assert!((fragment.is_completed_by)(&event), "got {event:?}");
    expect_nothing(&mut reader, Duration::ZERO);
}

fn check_discard(fragment: &Fragment, num_keys: usize) {
    let mut reader = create_reader(None);
    expect_nothing(&mut reader, Duration::ZERO);
    await_input(1 + num_keys + fragment.head.len());
    let mut num_seen = 0;
    let has_quit = call_within(Duration::ZERO, || {
        reader.discard_pending(|key| {
            num_seen += 1;
            key.code == KeyCode::Char('q') && key.modifiers == KeyModifiers::CONTROL
        })
    })
    .expect("discard");
    assert!(has_quit, "the quit key was not visited");
    assert!(num_seen > num_keys, "{num_seen} keys were visited");
}

/// Closes the parent's end and returns once the terminal says so.
fn hang_up() {
    print_mark(HANG_UP_MARK);
    let mut descriptors = [PollFd::from_borrowed_fd(terminal(), PollFlags::empty())];
    let timeout = Timespec::try_from(DEADLINE).expect("a short wait");
    let num_ready = poll(&mut descriptors, Some(&timeout)).expect("wait for the hangup");
    assert_eq!(num_ready, 1, "the terminal never hung up");
}

fn expect_lost_input(reader: &mut InputReader) {
    for _ in 0..2 {
        let result = next_event_within(reader, Duration::ZERO);
        assert!(matches!(result, Err(TermError::Read { .. })), "{result:?}");
    }
    let result = call_within(Duration::ZERO, || reader.discard_pending(|_| false));
    assert!(matches!(result, Err(TermError::Read { .. })), "{result:?}");
}

/// A hangup, either of an empty terminal or after the start of an event.
fn check_hang_up(head: &[u8]) {
    let mut reader = create_reader(None);
    expect_nothing(&mut reader, Duration::ZERO);
    if !head.is_empty() {
        await_input(head.len());
        expect_nothing(&mut reader, Duration::ZERO);
    }
    hang_up();
    expect_lost_input(&mut reader);
}

/// The hangup signal ends this child while it waits.
fn check_ended_by_hang_up() {
    let mut reader = create_reader(None);
    expect_nothing(&mut reader, Duration::ZERO);
    print_mark(HANG_UP_MARK);
    let result = reader.next_event(DEADLINE);
    panic!("the hangup did not end the child: {result:?}");
}

/// The far side of every case. Does nothing unless a case started it.
#[test]
#[ignore = "started by the other tests, on a pseudoterminal"]
fn child_process() {
    let Some(case) = find_child_case() else {
        return;
    };
    enter_raw_mode();
    let words: Vec<&str> = case.split(' ').collect();
    let parse = |word: &str| word.parse::<usize>().expect("a number of keys");
    match words[..] {
        ["event", fragment, num_keys, wait] => {
            let wait = if wait == "zero" {
                Duration::ZERO
            } else {
                SHORT_WAIT
            };
            check_incomplete_event(find_fragment(fragment), parse(num_keys), wait);
        }
        ["discard", fragment, num_keys] => {
            check_discard(find_fragment(fragment), parse(num_keys));
        }
        ["hang_up"] => check_hang_up(b""),
        ["hang_up_after_fragment"] => check_hang_up(UTF8.head),
        ["ended_by_hang_up"] => check_ended_by_hang_up(),
        _ => panic!("unknown case {case}"),
    }
}

macro_rules! event_cases {
    ($($name:ident: $fragment:literal, $num_keys:expr, $wait:literal, $launch:ident;)+) => {$(
        #[test]
        fn $name() {
            run_event_case($fragment, $num_keys, $wait, Launch::$launch);
        }
    )+};
}

event_cases! {
    a_fresh_cut_character_keeps_a_zero_wait: "utf8", 0, "zero", Stdin;
    a_fresh_cut_character_keeps_a_short_wait: "utf8", 0, "short", Stdin;
    a_fresh_cut_sequence_keeps_a_zero_wait: "escape", 0, "zero", Stdin;
    a_fresh_cut_sequence_keeps_a_short_wait: "escape", 0, "short", Stdin;
    a_character_cut_after_one_read_keeps_a_zero_wait: "utf8", ONE_READ, "zero", Stdin;
    a_character_cut_after_one_read_keeps_a_short_wait: "utf8", ONE_READ, "short", Stdin;
    a_sequence_cut_after_one_read_keeps_a_zero_wait: "escape", ONE_READ, "zero", Stdin;
    a_sequence_cut_after_one_read_keeps_a_short_wait: "escape", ONE_READ, "short", Stdin;
    piped_a_fresh_cut_character_keeps_a_zero_wait: "utf8", 0, "zero", Piped;
    piped_a_fresh_cut_character_keeps_a_short_wait: "utf8", 0, "short", Piped;
    piped_a_fresh_cut_sequence_keeps_a_zero_wait: "escape", 0, "zero", Piped;
    piped_a_fresh_cut_sequence_keeps_a_short_wait: "escape", 0, "short", Piped;
    piped_a_character_cut_after_one_read_keeps_a_zero_wait: "utf8", ONE_READ, "zero", Piped;
    piped_a_character_cut_after_one_read_keeps_a_short_wait: "utf8", ONE_READ, "short", Piped;
    piped_a_sequence_cut_after_one_read_keeps_a_zero_wait: "escape", ONE_READ, "zero", Piped;
    piped_a_sequence_cut_after_one_read_keeps_a_short_wait: "escape", ONE_READ, "short", Piped;
}

// After one read: the quit key and the other keys fill exactly one read.

#[test]
fn discarding_returns_with_a_quit_key_before_a_cut_character() {
    run_discard_case("utf8", 0, Launch::Stdin);
}

#[test]
fn discarding_returns_with_a_quit_key_before_a_cut_sequence() {
    run_discard_case("escape", 0, Launch::Stdin);
}

#[test]
fn discarding_returns_when_the_cut_follows_one_read() {
    run_discard_case("utf8", ONE_READ - 1, Launch::Stdin);
}

#[test]
fn piped_discarding_returns_with_a_quit_key_before_a_cut_character() {
    run_discard_case("utf8", 0, Launch::Piped);
}

#[test]
fn piped_discarding_returns_when_the_cut_follows_one_read() {
    run_discard_case("escape", ONE_READ - 1, Launch::Piped);
}

#[test]
fn a_hung_up_terminal_is_a_read_error() {
    run_child("hang_up", Launch::Stdin, Vec::new()).assert_passed("hang_up");
}

#[test]
fn a_hangup_after_the_start_of_an_event_is_a_read_error() {
    let case = "hang_up_after_fragment";
    run_child(case, Launch::Stdin, vec![UTF8.head.to_vec()]).assert_passed(case);
}

#[test]
fn piped_a_hung_up_controlling_terminal_is_a_read_error() {
    let case = "hang_up";
    run_child(case, Launch::PipedIgnoringHangUp, Vec::new()).assert_passed(case);
}

#[test]
fn piped_a_hangup_signal_ends_the_app() {
    let outcome = run_child("ended_by_hang_up", Launch::Piped, Vec::new());
    assert!(
        outcome.watchdog_note.is_none(),
        "{:?}",
        outcome.watchdog_note
    );
    assert_eq!(
        outcome.status.signal(),
        Some(Signal::HUP.as_raw()),
        "{}",
        outcome.errors,
    );
}
