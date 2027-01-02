//! Input that is already waiting has to arrive without anything more being typed.
//!
//! Each case runs in a process of its own, because crossterm keeps one reader
//! for a whole process. The child's standard input is the far end of a real
//! pseudoterminal, or a pipe where the case takes the terminal as its
//! controlling one. It acts only once the kernel reports every byte as queued,
//! and nothing more is written, so no later wakeup can complete a read.

#![cfg(target_os = "linux")]

use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use avandar_tui_term::guard::{TerminalGuard, TerminalSettings};
use avandar_tui_term::input::{InputReader, InputSettings, KeyOrPaste, PasteBurstSettings};
use crossterm::event::{self, Event, KeyCode, KeyModifiers};
use crossterm::terminal::enable_raw_mode;
use rustix::fs::OFlags;
use rustix::process::{Pid, Signal, setsid};
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use rustix::termios::{Winsize, tcgetattr, tcsetpgrp, tcsetwinsize};

const CASE_VARIABLE: &str = "QUEUED_INPUT_CASE";
/// Names the terminal of a case that makes it its controlling one.
const TERMINAL_VARIABLE: &str = "QUEUED_INPUT_TERMINAL";
/// Waits on standard input of those cases, which nothing may read or change.
const PIPED_INPUT: &str = "meant for the app";
/// What crossterm reads at once.
const ONE_READ: usize = 1_024;
/// The child asks for the next piece of input with a line that ends in this.
const READY_MARK: &str = "ready-for-input";
/// Only bounds a broken run. No case waits this long when it passes.
const DEADLINE: Duration = Duration::from_secs(10);

/// The text of a long paste: letters whose order shows a gap or a swap.
fn build_text(num_characters: usize) -> String {
    ('a'..='z').cycle().take(num_characters).collect()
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

/// A two-byte character that the first read cuts in half.
fn build_split_text() -> String {
    format!("{}é{}", build_text(ONE_READ - 1), build_text(2_000))
}

/// Opens a pseudoterminal: its master, its name and its terminal end.
fn open_terminal() -> (File, String, File) {
    let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).expect("open a pty");
    grantpt(&master).expect("grant the pty");
    unlockpt(&master).expect("unlock the pty");
    let name = ptsname(&master, Vec::new()).expect("name the pty");
    let name = name.into_string().expect("a UTF-8 pty name");
    let terminal = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(OFlags::NOCTTY.bits().cast_signed())
        .open(&name)
        .expect("open the terminal end");
    (File::from(master), name, terminal)
}

/// Writes the next input each time the child asks for one.
fn answer_child(case: &str, output: impl Read, mut master: File) {
    let mut output = BufReader::new(output);
    let mut inputs = build_inputs(case).into_iter();
    let mut line = String::new();
    while output
        .read_line(&mut line)
        .expect("read the child's output")
        > 0
    {
        if line.contains("[diagnostic]") {
            print!("{line}");
        }
        if line.trim_end().ends_with(READY_MARK) {
            let input = inputs.next().expect("the child asks once per input");
            master.write_all(&input).expect("type the input");
        }
        line.clear();
    }
}

/// Runs `case` in a child on a new pseudoterminal and expects it to pass. The
/// terminal is the child's standard input, or with `is_piped` one that the
/// child takes as its controlling terminal while a pipe is its standard input.
fn run_case_on(case: &str, is_piped: bool) {
    let (master, name, terminal) = open_terminal();
    let mut command = Command::new(std::env::current_exe().expect("this test binary"));
    command
        .args(["child_process", "--exact", "--ignored", "--nocapture"])
        .env(CASE_VARIABLE, case)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if is_piped {
        command.env(TERMINAL_VARIABLE, &name).stdin(Stdio::piped());
    } else {
        command.stdin(terminal);
    }
    let mut child = command.spawn().expect("start the child");
    // Bounds a child that hangs, from outside it.
    let pid = Pid::from_child(&child);
    let (done, is_done) = mpsc::channel::<()>();
    let watchdog = thread::spawn(move || {
        if is_done.recv_timeout(DEADLINE * 2) == Err(RecvTimeoutError::Timeout) {
            let _ = rustix::process::kill_process(pid, Signal::KILL);
        }
    });
    if let Some(mut pipe) = child.stdin.take() {
        pipe.write_all(PIPED_INPUT.as_bytes()).expect("fill the pipe");
    }
    answer_child(case, child.stdout.take().expect("the child's output"), master);
    let mut errors = String::new();
    let mut error_pipe = child.stderr.take().expect("the child's errors");
    error_pipe.read_to_string(&mut errors).expect("read errors");
    done.send(()).expect("stop the watchdog");
    watchdog.join().expect("join the watchdog");
    let status = child.wait().expect("wait for the child");
    assert!(status.success(), "{case} failed ({status}):\n{errors}");
}

fn run_case(case: &str) {
    run_case_on(case, false);
}

/// The terminal the child reads: its standard input, or the one it took.
static TERMINAL: OnceLock<File> = OnceLock::new();

fn terminal() -> BorrowedFd<'static> {
    TERMINAL
        .get()
        .map_or_else(rustix::stdio::stdin, File::as_fd)
}

/// Starts a session and opens `name`, which makes it the controlling terminal.
fn take_controlling_terminal(name: &str) {
    setsid().expect("start a session");
    let file = OpenOptions::new().read(true).write(true).open(name);
    TERMINAL
        .set(file.expect("open the terminal"))
        .expect("once per process");
}

fn describe_attributes() -> String {
    format!("{:?}", tcgetattr(terminal()).expect("read the line settings"))
}

fn count_queued_bytes() -> u64 {
    rustix::io::ioctl_fionread(terminal()).expect("count the queued bytes")
}

fn request_input() {
    println!("\n{READY_MARK}");
    std::io::stdout().flush().expect("flush the request");
}

/// Asks the parent for input and returns once all of it is queued.
fn await_input(num_bytes: usize) {
    request_input();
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
    let mut seen = String::new();
    while let Some(character) = read_character(&mut reader, Duration::ZERO) {
        seen.push(character);
        assert_eq!(describe_attributes(), raw);
    }
    assert_eq!(seen, text);
    guard.restore().expect("restore");
    assert_eq!(describe_attributes(), original);
    assert_eq!(read_character(&mut reader, Duration::ZERO), None);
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

/// A new window size is announced while input is queued, and both arrive.
fn check_resize_reader() {
    let text = build_text(4_079);
    let mut reader = create_reader(None);
    assert_eq!(read_character(&mut reader, Duration::ZERO), None);
    await_input(text.len());
    let size = Winsize {
        ws_row: 30,
        ws_col: 100,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    tcsetwinsize(terminal(), size).expect("resize the terminal");
    let mut seen = String::new();
    let mut resizes = Vec::new();
    while let Some(event) = reader.next_event(Duration::ZERO).expect("read") {
        match event {
            Event::Resize(columns, rows) => resizes.push((columns, rows)),
            other => seen.extend(character_of(&other)),
        }
    }
    assert_eq!(resizes, [(100, 30)]);
    assert_eq!(seen, text);
}

/// The far side of every case. Does nothing unless a case started it.
#[test]
#[ignore = "started by the other tests, on a pseudoterminal"]
fn child_process() {
    let Ok(case) = std::env::var(CASE_VARIABLE) else {
        return;
    };
    if let Ok(name) = std::env::var(TERMINAL_VARIABLE) {
        take_controlling_terminal(&name);
    }
    // This case has the guard take raw mode.
    if case != "attributes_reader" {
        enable_raw_mode().expect("raw mode");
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
    run_case_on("piped_reader", true);
}

#[test]
fn a_background_reader_does_not_touch_the_controlling_terminal() {
    run_case_on("background_reader", true);
}

#[test]
fn a_resize_and_queued_input_both_arrive() {
    run_case_on("resize_reader", true);
}
