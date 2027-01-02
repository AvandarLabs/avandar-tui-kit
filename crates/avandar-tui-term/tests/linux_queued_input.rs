//! Input that is already waiting has to arrive without anything more being typed.
//!
//! Each case runs in a process of its own, because crossterm keeps one reader
//! for a whole process. The child's standard input is the far end of a real
//! pseudoterminal. It acts only once the kernel reports every byte as queued,
//! and nothing more is written, so no later wakeup can complete a read.

#![cfg(target_os = "linux")]

use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use avandar_tui_term::input::{InputReader, InputSettings, KeyOrPaste, PasteBurstSettings};
use crossterm::event::{self, Event, KeyCode, KeyModifiers};
use crossterm::terminal::enable_raw_mode;
use rustix::fs::OFlags;
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};

const CASE_VARIABLE: &str = "QUEUED_INPUT_CASE";
/// The child asks for the next piece of input with a line that ends in this.
const READY_MARK: &str = "ready-for-input";
/// Only bounds a broken run. No case waits this long when it passes.
const DEADLINE: Duration = Duration::from_secs(10);

/// The text of a long paste: letters whose order shows a gap or a swap.
fn build_text(num_characters: usize) -> String {
    ('a'..='z').cycle().take(num_characters).collect()
}

/// What the parent writes each time the child asks.
fn build_inputs(case: &str) -> Vec<String> {
    match case {
        "fresh_key_direct" | "fresh_key_reader" => vec![String::new(), "a".into()],
        "discard_reader" => vec![
            format!("{}\u{11}{}", build_text(1_500), build_text(100)),
            "z".into(),
        ],
        _ => vec![build_text(4_079)],
    }
}

/// Runs `case` in a child on a new pseudoterminal and expects it to pass.
fn run_case(case: &str) {
    let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).expect("open a pty");
    grantpt(&master).expect("grant the pty");
    unlockpt(&master).expect("unlock the pty");
    let name = ptsname(&master, Vec::new()).expect("name the pty");
    let terminal = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(OFlags::NOCTTY.bits().cast_signed())
        .open(name.to_str().expect("a UTF-8 pty name"))
        .expect("open the terminal end");
    let mut child = Command::new(std::env::current_exe().expect("this test binary"))
        .args(["child_process", "--exact", "--ignored", "--nocapture"])
        .env(CASE_VARIABLE, case)
        .stdin(terminal)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start the child");
    let mut output = BufReader::new(child.stdout.take().expect("the child's output"));
    let mut master = File::from(master);
    let mut inputs = build_inputs(case).into_iter();
    let mut line = String::new();
    while output
        .read_line(&mut line)
        .expect("read the child's output")
        > 0
    {
        if line.trim_end().ends_with(READY_MARK) {
            let input = inputs.next().expect("the child asks once per input");
            master.write_all(input.as_bytes()).expect("type the input");
        }
        line.clear();
    }
    let mut errors = String::new();
    let mut error_pipe = child.stderr.take().expect("the child's errors");
    error_pipe.read_to_string(&mut errors).expect("read errors");
    let status = child.wait().expect("wait for the child");
    assert!(status.success(), "{case} failed:\n{errors}");
}

fn count_queued_bytes() -> u64 {
    rustix::io::ioctl_fionread(rustix::stdio::stdin()).expect("count the queued bytes")
}

/// Asks the parent for input and returns once all of it is queued.
fn await_input(num_bytes: usize) {
    println!("\n{READY_MARK}");
    std::io::stdout().flush().expect("flush the request");
    let start = Instant::now();
    while count_queued_bytes() < num_bytes as u64 {
        assert!(start.elapsed() < DEADLINE, "the input was never queued");
        thread::yield_now();
    }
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

fn create_reader(paste_burst: Option<PasteBurstSettings>) -> InputReader {
    let mut reader = InputReader::new();
    let mut settings = InputSettings::default();
    settings.paste_burst = paste_burst;
    *reader.settings_mut() = settings;
    reader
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

fn check_queued_direct() {
    let text = build_text(4_079);
    await_input(text.len());
    let mut seen = String::new();
    while event::poll(Duration::ZERO).expect("poll") {
        seen.extend(character_of(&event::read().expect("read")));
    }
    assert_eq!(
        seen.len(),
        text.len(),
        "{} bytes left",
        count_queued_bytes()
    );
    assert_eq!(seen, text);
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

/// The far side of every case. Does nothing unless a case started it.
#[test]
#[ignore = "started by the other tests, on a pseudoterminal"]
fn child_process() {
    let Ok(case) = std::env::var(CASE_VARIABLE) else {
        return;
    };
    enable_raw_mode().expect("raw mode");
    match case.as_str() {
        "fresh_key_direct" => check_fresh_key_direct(),
        "fresh_key_reader" => check_fresh_key_reader(),
        "queued_direct" => check_queued_direct(),
        "queued_reader" => check_queued_reader(),
        "paste_reader" => check_paste_reader(),
        "discard_reader" => check_discard_reader(),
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
fn queued_keys_beyond_one_read_arrive_from_crossterm() {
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
