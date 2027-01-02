//! Input that is already waiting has to arrive without anything more being typed.
//!
//! The harness is in `support`. A child acts only once the kernel reports every
//! byte as queued, and nothing more is written, so no later wakeup can complete
//! a read.

#![cfg(target_os = "linux")]

mod support;

use std::io::Read;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use avandar_tui_term::guard::{TerminalGuard, TerminalSettings};
use avandar_tui_term::input::{InputReader, KeyOrPaste, PasteBurstSettings};
use crossterm::event::{self, Event, KeyCode, KeyModifiers};
use rustix::process::{Pid, Signal};
use rustix::termios::{Winsize, tcgetattr, tcsetpgrp, tcsetwinsize};
use support::{
    DEADLINE, Launch, ONE_READ, PIPED_INPUT, Watchdog, await_input, build_text, count_queued_bytes,
    create_reader, enter_raw_mode, find_child_case, request_input, run_child, terminal,
};

/// A two-byte character that the first read cuts in half.
fn build_split_text() -> String {
    format!("{}é{}", build_text(ONE_READ - 1), build_text(2_000))
}

/// What the parent writes each time the child asks.
fn build_inputs(case: &str) -> Vec<Vec<u8>> {
    let long = build_text(4_079).into_bytes();
    match case {
        "fresh_key_direct" | "fresh_key_reader" => vec![Vec::new(), b"a".to_vec()],
        "buffered_direct" | "buffered_reader" => vec![b"abc".to_vec()],
        "discard_reader" => vec![
            format!("{}\u{11}{}", build_text(1_500), build_text(100)).into_bytes(),
            b"z".to_vec(),
        ],
        "split_reader" => vec![build_split_text().into_bytes()],
        // The first byte of a two-byte character ends the queue.
        "split_arrival_reader" => {
            let mut first = build_text(ONE_READ).into_bytes();
            first.push(0xc3);
            vec![first, vec![0xa9]]
        }
        _ => vec![long],
    }
}

fn run_case(case: &str) {
    run_child(case, Launch::Stdin, build_inputs(case)).assert_passed(case);
}

/// On a controlling terminal, with a pipe as standard input.
fn run_piped_case(case: &str) {
    run_child(case, Launch::Piped, build_inputs(case)).assert_passed(case);
}

fn describe_attributes() -> String {
    format!(
        "{:?}",
        tcgetattr(terminal()).expect("read the line settings")
    )
}

const fn character_of(event: &Event) -> Option<char> {
    match event {
        Event::Key(key) if key.modifiers.is_empty() => match key.code {
            KeyCode::Char(character) => Some(character),
            _ => None,
        },
        _ => None,
    }
}

fn check_empty_poll_is_prompt(poll: impl FnOnce() -> bool) {
    await_input(0);
    let start = Instant::now();
    assert!(!poll(), "an empty terminal has no event");
    assert!(start.elapsed() < DEADLINE, "an empty poll returns at once");
}

fn check_fresh_key_direct() {
    check_empty_poll_is_prompt(|| event::poll(Duration::ZERO).expect("poll"));
    await_input(1);
    assert!(
        event::poll(Duration::ZERO).expect("poll"),
        "the key is seen"
    );
    assert_eq!(character_of(&event::read().expect("read")), Some('a'));
}

fn check_fresh_key_reader() {
    let mut reader = create_reader(None);
    check_empty_poll_is_prompt(|| reader.next_event(Duration::ZERO).expect("poll").is_some());
    await_input(1);
    let event = reader.next_event(Duration::ZERO).expect("read");
    assert_eq!(event.as_ref().and_then(character_of), Some('a'));
}

/// A caller of crossterm itself may still be cut short. It then has an ordered
/// prefix, and everything else is still queued.
fn check_queued_direct() {
    let text = build_text(4_079);
    await_input(text.len());
    let mut seen = String::new();
    while event::poll(Duration::ZERO).expect("poll") {
        seen.extend(character_of(&event::read().expect("read")));
    }
    let num_queued = count_queued_bytes();
    println!(
        "\n[diagnostic] direct crossterm read {} of {} bytes, {num_queued} left queued",
        seen.len(),
        text.len(),
    );
    assert!(text.starts_with(&seen), "not an ordered prefix");
    assert_eq!(seen.len() as u64 + num_queued, text.len() as u64);
}

fn check_buffered_direct() {
    await_input(3);
    for expected in "abc".chars() {
        assert!(event::poll(Duration::ZERO).expect("poll"));
        assert_eq!(character_of(&event::read().expect("read")), Some(expected));
    }
    assert!(!event::poll(Duration::ZERO).expect("poll"));
}

fn read_character(reader: &mut InputReader, wait: Duration) -> Option<char> {
    let event = reader.next_event(wait).expect("read");
    event.as_ref().and_then(character_of)
}

fn check_buffered_reader() {
    let mut reader = create_reader(None);
    await_input(3);
    for expected in "abc".chars() {
        assert_eq!(read_character(&mut reader, Duration::ZERO), Some(expected));
    }
    assert_eq!(read_character(&mut reader, Duration::ZERO), None);
}

/// Reads what the first read of crossterm brought, and no further.
fn read_one_read(reader: &mut InputReader, text: &str) {
    for expected in text.chars().take(ONE_READ) {
        assert_eq!(read_character(reader, Duration::ZERO), Some(expected));
    }
}

fn read_all(reader: &mut InputReader, wait: Duration) -> String {
    std::iter::from_fn(|| read_character(reader, wait)).collect()
}

fn check_wait_reader() {
    let text = build_text(4_079);
    let mut reader = create_reader(None);
    await_input(text.len());
    read_one_read(&mut reader, &text);
    let start = Instant::now();
    assert!(read_character(&mut reader, DEADLINE).is_some());
    assert!(start.elapsed() < DEADLINE, "queued input was waited for");
    assert_eq!(read_all(&mut reader, Duration::ZERO), text[ONE_READ + 1..]);
}

fn check_split_reader() {
    let text = build_split_text();
    let mut reader = create_reader(None);
    await_input(text.len());
    assert_eq!(read_all(&mut reader, Duration::ZERO), text);
}

fn check_split_arrival_reader() {
    let text = build_text(ONE_READ);
    let mut reader = create_reader(None);
    await_input(ONE_READ + 1);
    read_one_read(&mut reader, &text);
    request_input();
    assert_eq!(read_character(&mut reader, DEADLINE), Some('é'));
}

fn check_attributes_reader() {
    let original = describe_attributes();
    let settings = TerminalSettings::full_screen();
    let mut guard = TerminalGuard::enter_with(std::io::sink(), &settings).expect("enter");
    let raw = describe_attributes();
    assert_ne!(raw, original);
    let text = build_text(4_079);
    let mut reader = create_reader(None);
    await_input(text.len());
    // Past one recovery, and with more still queued.
    let num_read = 2 * ONE_READ;
    for expected in text.chars().take(num_read) {
        assert_eq!(read_character(&mut reader, Duration::ZERO), Some(expected));
        assert_eq!(describe_attributes(), raw);
    }
    assert_eq!(count_queued_bytes(), (text.len() - num_read) as u64);
    guard.restore().expect("restore");
    assert_eq!(describe_attributes(), original);
    // Whatever a later call takes of the rest, it takes it in order.
    let next_character = read_character(&mut reader, Duration::ZERO);
    assert!(next_character.is_none_or(|character| text.chars().nth(num_read) == Some(character)));
    assert_eq!(describe_attributes(), original);
}

/// The terminal is read through `/dev/tty`, and the pipe is left alone.
fn check_piped_reader() {
    let text = build_text(4_079);
    let mut reader = create_reader(None);
    await_input(text.len());
    assert_eq!(read_all(&mut reader, Duration::ZERO), text);
    let mut piped = String::new();
    std::io::stdin()
        .read_to_string(&mut piped)
        .expect("read the pipe");
    assert_eq!(piped, PIPED_INPUT);
}

/// With another process group in front, the terminal is not touched.
fn check_background_reader() {
    let text = build_text(4_079);
    let mut reader = create_reader(None);
    await_input(text.len());
    read_one_read(&mut reader, &text);
    let mut sleeper = Command::new("sleep")
        .arg("60")
        .process_group(0)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("start another group");
    tcsetpgrp(terminal(), Pid::from_child(&sleeper)).expect("give up the foreground");
    let attributes = describe_attributes();
    let event = reader.next_event(Duration::ZERO);
    sleeper.kill().expect("end the other group");
    sleeper.wait().expect("reap it");
    assert_eq!(event.expect("no read error"), None);
    assert_eq!(count_queued_bytes(), (text.len() - ONE_READ) as u64);
    assert_eq!(describe_attributes(), attributes);
}

fn check_queued_reader() {
    let text = build_text(4_079);
    let mut reader = create_reader(None);
    await_input(text.len());
    let mut seen = String::new();
    while let Some(event) = reader.next_event(Duration::ZERO).expect("read") {
        seen.extend(character_of(&event));
    }
    assert_eq!(
        seen.len(),
        text.len(),
        "{} bytes left",
        count_queued_bytes()
    );
    assert_eq!(seen, text);
}

fn check_paste_reader() {
    let text = build_text(4_079);
    let mut reader = create_reader(Some(PasteBurstSettings::default()));
    await_input(text.len());
    let input = reader.next_input(Duration::ZERO).expect("read");
    let Some(KeyOrPaste::Paste(pasted)) = input else {
        panic!("expected one paste, got {input:?}");
    };
    assert_eq!(
        pasted.len(),
        text.len(),
        "{} bytes left",
        count_queued_bytes()
    );
    assert_eq!(pasted, text);
}

fn check_discard_reader() {
    let mut reader = create_reader(None);
    let num_keys = 1_601;
    await_input(num_keys);
    let mut num_seen = 0;
    let has_quit = reader
        .discard_pending(|key| {
            num_seen += 1;
            key.code == KeyCode::Char('q') && key.modifiers == KeyModifiers::CONTROL
        })
        .expect("discard");
    assert!(has_quit, "the quit key was not visited");
    assert_eq!(num_seen, num_keys, "{} bytes left", count_queued_bytes());
    assert_eq!(count_queued_bytes(), 0);
    await_input(1);
    let event = reader.next_event(Duration::ZERO).expect("read");
    assert_eq!(event.as_ref().and_then(character_of), Some('z'));
}

/// A new window size is announced between two reads, while input is queued,
/// and both arrive. A size announced in the same wait as a key is not covered.
///
/// crossterm returns from a poll on the first key and then forgets a resize it
/// learned of in the same wait. The first read is consumed before the resize,
/// and the resize taken before any more is read, so the two never share a wait.
fn check_resize_reader() {
    let text = build_text(4_079);
    let mut reader = create_reader(None);
    assert_eq!(read_character(&mut reader, Duration::ZERO), None);
    await_input(text.len());
    read_one_read(&mut reader, &text);
    let size = Winsize {
        ws_row: 30,
        ws_col: 100,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    tcsetwinsize(terminal(), size).expect("resize the terminal");
    assert!(event::poll(DEADLINE).expect("poll"), "no resize");
    assert_eq!(event::read().expect("read"), Event::Resize(100, 30));
    assert_eq!(read_all(&mut reader, Duration::ZERO), text[ONE_READ..]);
}

/// The far side of every case. Does nothing unless a case started it.
#[test]
#[ignore = "started by the other tests, on a pseudoterminal"]
fn child_process() {
    let Some(case) = find_child_case() else {
        return;
    };
    // This case has the guard take raw mode.
    if case != "attributes_reader" {
        enter_raw_mode();
    }
    run_child_check(&case);
}

fn run_child_check(case: &str) {
    match case {
        "fresh_key_direct" => check_fresh_key_direct(),
        "fresh_key_reader" => check_fresh_key_reader(),
        "buffered_direct" => check_buffered_direct(),
        "buffered_reader" => check_buffered_reader(),
        "queued_direct" => check_queued_direct(),
        "queued_reader" => check_queued_reader(),
        "paste_reader" => check_paste_reader(),
        "discard_reader" => check_discard_reader(),
        "wait_reader" => check_wait_reader(),
        "split_reader" => check_split_reader(),
        "split_arrival_reader" => check_split_arrival_reader(),
        "attributes_reader" => check_attributes_reader(),
        "piped_reader" => check_piped_reader(),
        "background_reader" => check_background_reader(),
        "resize_reader" => check_resize_reader(),
        other => panic!("unknown case {other}"),
    }
}

#[test]
fn a_zero_wait_poll_sees_a_fresh_key_in_crossterm() {
    run_case("fresh_key_direct");
}

#[test]
fn a_zero_wait_read_sees_a_fresh_key_through_the_reader() {
    run_case("fresh_key_reader");
}

#[test]
fn a_direct_crossterm_caller_gets_all_or_an_ordered_prefix() {
    run_case("queued_direct");
}

#[test]
fn queued_keys_beyond_one_read_arrive_through_the_reader() {
    run_case("queued_reader");
}

#[test]
fn queued_keys_beyond_one_read_are_one_paste() {
    run_case("paste_reader");
}

#[test]
fn discarding_visits_a_quit_key_beyond_one_read() {
    run_case("discard_reader");
}

#[test]
fn buffered_keys_are_seen_by_zero_wait_polls_of_crossterm() {
    run_case("buffered_direct");
}

#[test]
fn buffered_keys_are_seen_by_zero_wait_reads_of_the_reader() {
    run_case("buffered_reader");
}

#[test]
fn queued_input_does_not_wait_out_a_positive_wait() {
    run_case("wait_reader");
}

#[test]
fn a_character_cut_by_the_first_read_arrives_whole() {
    run_case("split_reader");
}

#[test]
fn a_character_that_arrives_in_two_pieces_arrives_whole() {
    run_case("split_arrival_reader");
}

#[test]
fn recovery_and_restore_leave_the_line_settings_as_they_were() {
    run_case("attributes_reader");
}

#[test]
fn with_standard_input_piped_the_controlling_terminal_is_recovered() {
    run_piped_case("piped_reader");
}

#[test]
fn a_background_reader_does_not_touch_the_controlling_terminal() {
    run_piped_case("background_reader");
}

#[test]
fn a_resize_between_reads_and_the_queued_input_both_arrive() {
    run_piped_case("resize_reader");
}

#[test]
fn the_watchdog_ends_the_child_when_the_parent_panics() {
    let mut child = Command::new("sleep")
        .arg("30")
        .stdout(Stdio::null())
        .spawn()
        .expect("start a child that does not end by itself");
    let watchdog = Watchdog::start(&child);
    let parent = std::thread::spawn(move || {
        let _watchdog = watchdog;
        panic!("the parent fails while the child runs");
    });
    assert!(parent.join().is_err());
    let status = child.wait().expect("wait for the child");
    assert_eq!(
        std::os::unix::process::ExitStatusExt::signal(&status),
        Some(Signal::KILL.as_raw()),
    );
}
