//! A child process on a real Linux pseudoterminal, driven by its parent.
//!
//! crossterm keeps one reader for a whole process, so every case runs in a
//! process of its own. The child's standard input is the far end of the
//! pseudoterminal, or a pipe where the case takes the terminal as its
//! controlling one. The parent types only when the child asks, and a watchdog
//! in the parent ends a child that does not finish.

use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::fs::OpenOptionsExt;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::OnceLock;
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use avandar_tui_term::input::{InputReader, InputSettings, PasteBurstSettings};
use crossterm::terminal::enable_raw_mode;
use rustix::fs::OFlags;
use rustix::process::{Pid, Signal, setsid};
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};

const CASE_VARIABLE: &str = "PTY_CASE";
/// Names the terminal of a case that makes it its controlling one.
const TERMINAL_VARIABLE: &str = "PTY_CASE_TERMINAL";
/// Waits on standard input of those cases, which nothing may read or change.
pub const PIPED_INPUT: &str = "meant for the app";
/// What crossterm reads at once.
pub const ONE_READ: usize = 1_024;
/// The child asks for the next piece of input with a line that ends in this.
const READY_MARK: &str = "ready-for-input";
/// The child asks the parent to close its end with a line that ends in this.
pub const HANG_UP_MARK: &str = "ready-for-hang-up";
/// Only bounds a broken run. No case waits this long when it passes.
pub const DEADLINE: Duration = Duration::from_secs(10);

/// How a child is started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Launch {
    /// The terminal is its standard input.
    Stdin,
    /// A pipe is its standard input and the terminal its controlling one.
    Piped,
    /// Like `Piped`, and a hangup signal does not end it.
    PipedIgnoringHangUp,
}

/// How a child ended.
pub struct Outcome {
    pub status: ExitStatus,
    /// What the watchdog saw, if it had to end the child.
    pub watchdog_note: Option<String>,
    pub errors: String,
    /// Whether the child's test binary found the test to run.
    has_run_child: bool,
    num_unrequested_inputs: usize,
}

impl Outcome {
    /// A child that the watchdog ended never passes.
    pub fn assert_passed(&self, case: &str) {
        assert!(
            self.watchdog_note.is_none() && self.status.success(),
            "{case} failed ({}): {}\n{}",
            self.status,
            self.watchdog_note
                .as_deref()
                .unwrap_or("it ended by itself"),
            self.errors,
        );
        assert!(self.has_run_child, "{case}: the child ran no test");
        assert_eq!(
            self.num_unrequested_inputs, 0,
            "{case}: the child never asked for some of its input"
        );
    }
}

/// The processor time a process has used, for telling a spin from a block.
fn describe_processor_time(process_id: u32) -> String {
    let stat = fs::read_to_string(format!("/proc/{process_id}/stat")).unwrap_or_default();
    // The fields after the command name, which may hold spaces.
    let fields = stat.rsplit(')').next().unwrap_or_default();
    let num_ticks: u64 = fields
        .split_whitespace()
        .skip(11)
        .take(2)
        .filter_map(|field| field.parse::<u64>().ok())
        .sum();
    format!("the watchdog ended it after it used {num_ticks} clock ticks of processor time")
}

/// Ends a child that outlives its bound, and also when the parent panics.
pub struct Watchdog {
    done: Option<Sender<()>>,
    thread: Option<JoinHandle<Option<String>>>,
}

impl Watchdog {
    pub fn start(child: &Child) -> Self {
        let process_id = child.id();
        let pid = Pid::from_child(child);
        let (done, is_done) = mpsc::channel::<()>();
        let thread = thread::spawn(move || {
            if is_done.recv_timeout(DEADLINE * 2).is_ok() {
                return None;
            }
            let note = describe_processor_time(process_id);
            let _ = rustix::process::kill_process(pid, Signal::KILL);
            Some(note)
        });
        Self {
            done: Some(done),
            thread: Some(thread),
        }
    }

    /// Stands down once the child has ended, and says what it did.
    pub fn finish(mut self) -> Option<String> {
        if let Some(done) = self.done.take() {
            let _ = done.send(());
        }
        let thread = self.thread.take().expect("the watchdog runs once");
        thread.join().expect("join the watchdog")
    }
}

impl Drop for Watchdog {
    fn drop(&mut self) {
        drop(self.done.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Opens a pseudoterminal: its master, its name and its terminal end. No child
/// inherits the master, so closing it hangs the terminal up.
fn open_terminal() -> (File, String, File) {
    let flags = OpenptFlags::RDWR | OpenptFlags::NOCTTY | OpenptFlags::CLOEXEC;
    let master = openpt(flags).expect("open a pty");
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

/// Writes the next input, or hangs up, each time the child asks. Returns whether
/// the child ran its test and how many inputs it never asked for.
fn answer_child(inputs: Vec<Vec<u8>>, output: impl Read, master: File) -> (bool, usize) {
    let mut has_run_child = false;
    let mut output = BufReader::new(output);
    let mut inputs = inputs.into_iter();
    let mut master = Some(master);
    let mut line = String::new();
    while output
        .read_line(&mut line)
        .expect("read the child's output")
        > 0
    {
        has_run_child |= line.trim_end() == "running 1 test";
        if line.contains("[diagnostic]") {
            print!("{line}");
        }
        if line.trim_end().ends_with(READY_MARK) {
            let input = inputs.next().expect("the child asks once per input");
            let master = master.as_mut().expect("the terminal is still up");
            master.write_all(&input).expect("type the input");
        }
        if line.trim_end().ends_with(HANG_UP_MARK) {
            drop(master.take());
        }
        line.clear();
    }
    (has_run_child, inputs.count())
}

fn build_command(launch: Launch) -> Command {
    let binary = std::env::current_exe().expect("this test binary");
    if launch != Launch::PipedIgnoringHangUp {
        return Command::new(binary);
    }
    // An ignored signal stays ignored in the program the shell becomes.
    let mut command = Command::new("sh");
    command.args(["-c", "trap '' HUP; exec \"$0\" \"$@\""]);
    command.arg(binary);
    command
}

/// Runs `case` in a child on a new pseudoterminal, which gets `inputs` one by
/// one as it asks for them.
pub fn run_child(case: &str, launch: Launch, inputs: Vec<Vec<u8>>) -> Outcome {
    let (master, name, terminal) = open_terminal();
    let mut command = build_command(launch);
    command
        .args(["child_process", "--exact", "--ignored", "--nocapture"])
        .env(CASE_VARIABLE, case)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if launch == Launch::Stdin {
        command.stdin(terminal);
    } else {
        command.env(TERMINAL_VARIABLE, &name).stdin(Stdio::piped());
    }
    let mut child = command.spawn().expect("start the child");
    // The command holds the terminal end, which a hangup must outlive.
    drop(command);
    // Bounds a child that hangs, from outside it.
    let watchdog = Watchdog::start(&child);
    if let Some(mut pipe) = child.stdin.take() {
        pipe.write_all(PIPED_INPUT.as_bytes())
            .expect("fill the pipe");
    }
    let output = child.stdout.take().expect("the child's output");
    let (has_run_child, num_unrequested_inputs) = answer_child(inputs, output, master);
    let mut errors = String::new();
    let mut error_pipe = child.stderr.take().expect("the child's errors");
    error_pipe.read_to_string(&mut errors).expect("read errors");
    let watchdog_note = watchdog.finish();
    let status = child.wait().expect("wait for the child");
    Outcome {
        status,
        watchdog_note,
        errors,
        has_run_child,
        num_unrequested_inputs,
    }
}

/// The terminal the child reads: its standard input, or the one it took.
static TERMINAL: OnceLock<File> = OnceLock::new();

pub fn terminal() -> BorrowedFd<'static> {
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

/// The case this child was started for, with its terminal taken, or `None` when
/// no parent started it.
pub fn find_child_case() -> Option<String> {
    let case = std::env::var(CASE_VARIABLE).ok()?;
    if let Ok(name) = std::env::var(TERMINAL_VARIABLE) {
        take_controlling_terminal(&name);
    }
    Some(case)
}

pub fn enter_raw_mode() {
    enable_raw_mode().expect("raw mode");
}

pub fn count_queued_bytes() -> u64 {
    rustix::io::ioctl_fionread(terminal()).expect("count the queued bytes")
}

/// Says a mark the parent acts on.
pub fn print_mark(mark: &str) {
    println!("\n{mark}");
    std::io::stdout().flush().expect("flush the request");
}

pub fn request_input() {
    print_mark(READY_MARK);
}

/// Asks the parent for input and returns once all of it is queued.
pub fn await_input(num_bytes: usize) {
    request_input();
    let start = Instant::now();
    while count_queued_bytes() < num_bytes as u64 {
        assert!(start.elapsed() < DEADLINE, "the input was never queued");
        thread::yield_now();
    }
}

/// The text of a long paste: letters whose order shows a gap or a swap.
pub fn build_text(num_characters: usize) -> String {
    ('a'..='z').cycle().take(num_characters).collect()
}

pub fn create_reader(paste_burst: Option<PasteBurstSettings>) -> InputReader {
    let mut reader = InputReader::new();
    let mut settings = InputSettings::default();
    settings.paste_burst = paste_burst;
    *reader.settings_mut() = settings;
    reader
}
