# `m6-tasks-process` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** `avandar-tui-tasks` can run child processes that stay owned until they
are proved gone, and has async forms for apps on tokio. That completes the
crate, so it joins the umbrella and may be published.

**Architecture:** One thread, the keeper, owns a child and everything attached
to it. It alone looks, signals, asks who is left and collects, behind a private
trait with one implementation per platform. A pure state machine decides from
what is known when a run is over and what it came to. Both sides meet on a board
behind a lock, so the app never waits for the system. `AsyncProcess` is the same
`Process`, polled by one thread of tokio's blocking pool.

**Tech Stack:** Rust 1.88, edition 2024. `rustix` 1 on Unix and `process-wrap`
11.1 on Windows, both behind `process`. `tokio` 1 behind `tokio`.

**Repository:** `AvandarLabs/avandar-tui-kit`, from `main`.

**Specs:** [roadmap, M6](../specs/roadmap.md#m6-avandar-tui-tasks) and
[process life](../specs/roadmap.md#process-life), and the tasks spec:
[dependencies and features](../specs/avandar-tui-tasks.md#dependencies-and-features),
[`process`](../specs/avandar-tui-tasks.md#process),
[process life](../specs/avandar-tui-tasks.md#process-life),
[the async forms](../specs/avandar-tui-tasks.md#the-async-forms),
[detached processes](../specs/avandar-tui-tasks.md#detached-processes),
[test plan](../specs/avandar-tui-tasks.md#test-plan),
[pending proofs](../specs/avandar-tui-tasks.md#pending-proofs).

---

## Before you start

Use the [toolkit checks](README.md#toolkit-checks) in the prepared worktree.
Check the landed `m6-tasks-core` before adding either feature.

```sh
test ! -e docs/plans/m6-tasks-core.md
test -f crates/avandar-tui-tasks/src/jobs/tests/drop.rs
cargo test --locked -p avandar-tui-tasks
```

Expect 91 unit tests, 5 in `private_text`, 4 in `send_sync`, 3 in `settings`
and 9 doctests, all passing. Keep these groups separate when checking totals.

`m3-lab-files` can land during this slice. It moves the runner tests from
`rig/probe/tests` to `rig/checks/tests` and the Windows shim check to
`rig-checks`. The Linux runner and the process fixture stay in their own
directories. On a sync keep the new workspace member, the dependency rows
and both sets of lockfile entries. Keep the rig and background-work sections
of `docs/architecture.md`. Run these checks on the combined tree before
repeating the affected task checks and the final workspace checks.

```sh
if test -f rig/checks/Cargo.toml; then
  npm --prefix rig/xterm ci
  cargo test --locked -p rig-checks -p rig-probe
else
  cargo test --locked -p rig-probe
fi
cargo test --locked -p avandar-tui-tasks --all-features
```

Use the worktree's own `target` for both layouts. Run the shared Linux
container tests separately from other slices using its cache.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `worker.rs` has `Worker::start(name, work) -> io::Result<Worker>`, `run_caught`, `discard` and, in tests, `refusal::script` | `grep -n 'pub fn' crates/avandar-tui-tasks/src/worker.rs` | Use what does the same now. `streams.rs` and `asynchronous/` are the only callers. |
| `slot::Slot` has `new`, `put` and `take`, and `cancel::Flag` has `set` and `is_set` | `grep -n 'fn ' crates/avandar-tui-tasks/src/slot.rs crates/avandar-tui-tasks/src/cancel.rs` | The same. Their callers here are `asynchronous/task.rs` and the tests. |
| The crate's manifest has `publish = false` under a comment, and an empty `default` feature | `grep -n 'publish\|default' crates/avandar-tui-tasks/Cargo.toml` | Remove what keeps the crate unpublished in Task 9, however it is written |
| The lane tests are under `src/jobs/tests/`. The README, crate docs and `docs/tasks.md` distinguish the count of typed items, lengths of private text and values formatted by the app. The Tests section mentions the lane's clock. | Check each quoted block in its named file immediately before editing. Use the files as the preceding steps left them. | If a block moved, locate the same passage and preserve those distinctions. Add how the crate handles a child's input, output and command. Keep the lane and slot proofs. |
| The root manifest has a `rustix` row, and its features are only `fs` and `event` | `grep -n -B1 '^rustix' Cargo.toml` | Put the comment of Task 1 above the row by hand. The crate names the feature it needs itself, so other features do no harm. |
| The root `README.md` has a crate table with a row for `ratatui-mouse` | `grep -n 'crates/ratatui-mouse/README.md' README.md` | Put the row of Task 9 where the crates are listed |
| CI runs clippy with warnings as errors, and the tests with every feature on stable and on Rust 1.88, on all three platforms | `grep -n 'all-features' .github/workflows/ci.yml` | Report any missing proof before landing. This slice does not edit the workflow. |

## Interfaces

### Consumes

From the crate itself: `CancelToken`, `TaskError`, `TaskStart`, `TaskStatus`,
`LatestValue`, `WatchSettings`, `WatchStatus`, and inside the crate
`worker::{Worker, run_caught, discard, refusal}`, `slot::Slot` and
`cancel::Flag`.

From `rustix` 1: `process::{waitid, kill_process_group, Pid, Signal}`. From
`process-wrap` 11.1: `std::{CommandWrap, CreationFlags, JobObject, KillOnDrop}`.
From `tokio` 1: `runtime::Handle`, `task::JoinHandle`, `sync::{Notify,
oneshot}` and `time::sleep`.

### Produces

Every type is also re-exported from the crate root. `#[must_use]` attributes
are left out here.

With `process`:

```rust
#[non_exhaustive]
#[derive(Clone, Default, PartialEq, Eq)]
pub enum ProcessInput {
    #[default]
    Empty,
    Bytes(Vec<u8>),
}

impl Debug for ProcessInput; // the number of bytes

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StreamMode {
    #[default]
    Capture,
    Lines,
    Discard,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OutputOverflow {
    #[default]
    Truncate,
    Fail,
}

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessSettings {
    pub stdin: ProcessInput,
    pub stdout: StreamMode,
    pub stderr: StreamMode,
    pub output_limit: usize,
    pub overflow: OutputOverflow,
    pub line_limit: usize,
    pub num_lines_kept: usize,
    pub timeout: Option<Duration>,
    pub stream_grace: Duration,
    pub cleanup_budget: Duration,
}

impl Default for ProcessSettings { /* the defaults above */ }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProcessStream { Stdout, Stderr }

#[derive(Clone, PartialEq, Eq)]
pub struct ProcessLine { pub stream: ProcessStream, pub text: String }

impl Debug for ProcessLine; // the stream and the length

#[non_exhaustive]
#[derive(Clone, PartialEq, Eq)]
pub struct ProcessOutput {
    pub status: std::process::ExitStatus,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub is_stdout_truncated: bool,
    pub is_stderr_truncated: bool,
    pub has_stream_left_open: bool,
}

impl Debug for ProcessOutput; // the status, the lengths and the flags

#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessesLeft {
    Child,
    Descendants,
    Unknown,
}

#[non_exhaustive]
#[derive(Debug)]
pub enum ProcessError {
    Start { source: std::io::Error },
    Wait { source: std::io::Error },
    Read { stream: ProcessStream, source: std::io::Error },
    TimedOut { timeout: Duration },
    OutputLimitExceeded { stream: ProcessStream, limit: usize },
    Cancelled,
    Lost,
    CleanupIncomplete {
        left: ProcessesLeft,
        run: Option<Box<Result<ProcessOutput, ProcessError>>>,
    },
    NoRuntime,
}

impl Display for ProcessError;
impl std::error::Error for ProcessError; // source() is the io::Error, or the run's error

#[must_use]
#[non_exhaustive]
#[derive(Debug)]
pub enum ProcessStatus {
    Running,
    Unknown,
    Finished(ProcessOutput),
    Failed(ProcessError),
    CleanupPending,
    Settled,
}

#[must_use]
#[derive(Debug)]
pub struct ProcessReport {
    pub lines: Vec<ProcessLine>,
    pub num_dropped_lines: usize,
    pub status: ProcessStatus,
}

pub struct Process { /* private */ }

impl Process {
    pub fn spawn(
        command: std::process::Command,
        settings: ProcessSettings,
        now: Instant,
    ) -> Result<Self, ProcessError>;
    pub fn child_pid(&self) -> Option<u32>;
    pub fn poll(&mut self, now: Instant) -> ProcessReport;
    pub fn next_deadline(&self) -> Option<Instant>;
    pub fn kill(&mut self, now: Instant);
}

impl Drop for Process;  // asks for the end, waits at most the cleanup budget
impl Debug for Process; // the id and the state

pub fn run_process(
    command: std::process::Command,
    settings: ProcessSettings,
    cancel: &CancelToken,
) -> Result<ProcessOutput, ProcessError>;
```

With `tokio`, and `AsyncProcess` with both:

```rust
pub struct AsyncTask<T> { /* private */ }

impl<T: Send + 'static> AsyncTask<T> {
    pub const fn new() -> Self;
    pub fn start(&mut self, work: impl Future<Output = T> + Send + 'static) -> TaskStart;
    pub fn collect(&mut self) -> TaskStatus<T>;
    pub fn is_pending(&self) -> bool;
    pub fn cancel(&mut self);
}

impl<T> Drop for AsyncTask<T>;  // aborts without joining, drops a finished result here
impl<T> Debug for AsyncTask<T>; // whether work is pending

pub struct AsyncWatch<T> { /* private */ }

impl<T: Send + Sync + 'static> AsyncWatch<T> {
    pub fn start<Compute, Run>(
        settings: WatchSettings,
        initial: Option<T>,
        compute: Compute,
    ) -> Result<Self, TaskError>
    where
        Compute: FnMut() -> Run + Send + 'static,
        Run: Future<Output = Option<T>> + Send + 'static;
    pub fn latest(&self) -> Option<Arc<T>>;
    pub fn reader(&self) -> LatestValue<T>;
    pub fn status(&self) -> WatchStatus;
    pub fn stop(&mut self);
}

impl<T> Drop for AsyncWatch<T>;  // stop()
impl<T> Debug for AsyncWatch<T>; // its status

pub struct AsyncProcess { /* private */ }

impl AsyncProcess {
    pub fn spawn(
        command: std::process::Command,
        settings: ProcessSettings,
    ) -> Result<Self, ProcessError>;
    pub fn child_pid(&self) -> Option<u32>;
    pub async fn next_line(&mut self) -> Option<ProcessLine>;
    pub async fn finish(self) -> Result<ProcessOutput, ProcessError>;
}

impl Drop for AsyncProcess;  // cancels, never waits, claims nothing
impl Debug for AsyncProcess; // the id and the state
```

`AsyncTask::is_pending` is a `const fn` in the code, because the workspace's
lints ask for it. Nothing changes for a caller.

In the umbrella: `tasks`, `process` (which turns on `tasks`) and `tokio` (which
does too), all under `avandar_tui_kit::tasks`.

## Files

Paths are under `crates/avandar-tui-tasks/` unless they start with `crates/`,
`docs/` or say "root".

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| Root `Cargo.toml` | Change | The versions of `process-wrap` and `tokio`, and the path of this crate |
| Root `README.md` | Change | A row in the crate table |
| `Cargo.toml` | Change | The two features and their dependencies. `publish = false` goes. |
| `README.md`, `src/lib.rs` | Change | The new parts, features and re-exports |
| `src/process/mod.rs` | Create | `Process`, and the docs of child processes |
| `src/process/settings.rs`, `src/process/output.rs`, `src/process/error.rs` | Create | The public types around it |
| `src/process/decision.rs` | Create | Pure: when a run is over, what it came to, what the keeper has to do |
| `src/process/capture.rs` | Create | Pure: limits and line splitting |
| `src/process/board.rs` | Create | What the threads of a run know, behind one lock |
| `src/process/keeper.rs` | Create | The thread that owns the child, later its reaper |
| `src/process/streams.rs` | Create | The threads that read and write |
| `src/process/run.rs` | Create | `run_process`, and the loop it shares with `AsyncProcess` |
| `src/process/group/mod.rs` | Create | The private trait between the keeper and the system |
| `src/process/group/unix.rs`, `src/process/group/windows.rs` | Create | A process group, and a job object |
| `src/process/group/table.rs` | Create | Pure: reading a process table |
| `src/process/fake.rs`, `src/process/tests.rs`, `src/process/group/tests.rs` | Create | Tests, and the stand-ins they use |
| `src/asynchronous/mod.rs`, `src/asynchronous/task.rs`, `src/asynchronous/watch.rs`, `src/asynchronous/process.rs` | Create | The three async forms |
| `src/asynchronous/testing.rs` | Create | What their tests share |
| `src/task.rs`, `src/worker.rs` | Change in tests only | ATK-29, a drop waits for earlier cancelled work |
| `src/task/drop_tests.rs` | Create in tests only | Order the two runs around the earlier wait |
| `examples/process_fixture.rs` | Create | The child that the tests start |
| `tests/common/mod.rs` | Create | Starting it, and seeing who is alive |
| `tests/process_children.rs`, `tests/async_process.rs` | Create | Real children through the public API |
| `tests/private_text.rs`, `tests/settings.rs`, `tests/send_sync.rs` | Change | The new types |
| `crates/avandar-tui-kit/Cargo.toml`, `crates/avandar-tui-kit/src/lib.rs` | Change | The umbrella's `tasks`, `process` and `tokio` |
| `crates/avandar-tui-kit/tests/tasks.rs` | Create | The three features reach the crate |
| `docs/tasks.md`, `docs/architecture.md` | Change | Child processes, the async forms, where they stand |

`board.rs` lets the keeper and the readers share state without either having
to know `Process`.

## Rules for this slice

- The code style is in [the Rust rules](../rules/rust.md) and
  [the TUI rules](../rules/tui.md).
- **Only evidence says that something is gone.** The answer to a signal, a
  closed stream or a limit that ran out never does.
- **Only the keeper touches a child.** No other code signals or collects it,
  not even in a drop.
- **A test's name goes behind `--`.** Cargo builds the example that the tests
  start only when no name stands before it. A test that does not find it says
  how to build it.
- **No test sleeps.** A child is gone when its connection closes.
- **No test fails because a machine is slow.** On a starved one `ps`, or the
  start of a child, takes minutes. So every test that needs a result from a real
  child sets `stream_grace` and `cleanup_budget` to `LONG`, which only ever means
  that a test has failed. The defaults are for an app, and only tests with a fake
  child or a made-up clock use them. Where the system may answer "not
  conclusive", a test asks again.
- The compiler warns of unused code between Tasks 3 and 5. The two states that
  are pushed before the end, after Tasks 1 and 6, have no warnings.
- Other slices may add rows to the root manifest, the crate table and
  `docs/architecture.md` at the same time. Keep both sets.

## Tasks

In the lists of files, `src/`, `tests/` and `examples/` are those of
`crates/avandar-tui-tasks/`.

### Task 1: What the system says about real children, on every platform

This comes first because the whole design rests on it. Five things were left to
prove. The first two are about Windows, where nothing of this has run yet:

| Proof | Where it is shown | It has passed when |
| --- | --- | --- |
| Ending the job on the hosted Windows machine ends the child and a grandchild | Here, for the job and for the death of the app. In Task 6 for a timeout, a `kill` and a drop | Both connections close, and in all but the death of the app the job is seen to be empty |
| On Windows the child's own end is seen while a grandchild holds its stream | Here, and in Task 6 for a whole run | The child's end is reported, the job still says "somebody", and the output holds what the grandchild wrote afterwards |
| A cleanup that came back incomplete succeeds when it is asked for again | Tasks 5 and 6 | An error first, then `Settled`, with both connections closed, on all three platforms |
| A survivor that belongs to another user is not taken for an empty group on macOS | Here, and in Task 6 for a whole run | The list shows it, and the run is `CleanupIncomplete` with `Descendants` |
| The crate builds at Rust 1.88 with every feature on all three platforms | Here, and again at the end | CI's build at Rust 1.88 is green |

**When one does not pass:** change the design behind the trait in
`src/process/group/`, push, and read CI again. Nothing outside that directory
knows how a platform does it. If no design meets a criterion, stop there. The
requirement is held until the spec is changed openly, and nothing may claim the
behavior before that.

**Files:**

- Create: `examples/process_fixture.rs`, `tests/common/mod.rs`,
  `src/process/mod.rs`, `src/process/group/mod.rs`,
  `src/process/group/table.rs`, `src/process/group/unix.rs`,
  `src/process/group/windows.rs`, `src/process/group/tests.rs`
- Change: `Cargo.toml` in the root and in the crate, `src/lib.rs`
- Change: `Cargo.lock`, by the first build

- [ ] **Step 1: Write the fixture and the failing tests**

The fixture is one program for every platform, so no test needs a shell. A child
and its grandchild each hold a connection to the test. A connection closes when
its process is gone, however it ended.

In `Cargo.toml`, before:

```toml
rustix = { version = "1", features = ["fs", "event"] }
```

add:

```toml
# Also how avandar-tui-tasks watches and ends a child on Unix, behind `process`.
```

In `Cargo.toml`, before:

```toml
[workspace.lints.rust]
```

add:

```toml
# How avandar-tui-tasks starts a child inside a job object, ends the job and
# sees that it is empty. On Windows only, behind `process`.
process-wrap = { version = "11.1", default-features = false, features = ["std", "job-object", "kill-on-drop", "creation-flags"] }

```

In `crates/avandar-tui-tasks/Cargo.toml`, after:

```toml
default = []
```

add:

```toml
# Child processes that are owned until they are proved gone.
process = ["dep:rustix", "dep:process-wrap"]

[target.'cfg(unix)'.dependencies]
rustix = { workspace = true, features = ["process"], optional = true }

[target.'cfg(windows)'.dependencies]
process-wrap = { workspace = true, optional = true }
```

In `crates/avandar-tui-tasks/Cargo.toml`, after:

```toml
[lints]
workspace = true
```

add:

```toml

[[example]]
name = "process_fixture"
required-features = ["process"]
```

In `crates/avandar-tui-tasks/src/lib.rs`, after:

```rust
pub mod last_good;
```

add:

```rust
#[cfg(feature = "process")]
pub mod process;
```

Create `crates/avandar-tui-tasks/examples/process_fixture.rs`:

```rust
//! The child that the tests of child processes start, on every platform.
//!
//! Its first argument picks what it does:
//!
//! | Arguments | It |
//! | --- | --- |
//! | `write TEXT TEXT` | Writes the first text to its output and the second to its error output |
//! | `fill COUNT` | Writes that many bytes to both streams at the same time |
//! | `echo` | Copies its input to both streams |
//! | `exit CODE` | Ends at once, without reading its input |
//! | `hold ADDRESS NAME` | Connects, says its name, and then does what it is told |
//! | `parent ADDRESS KIND` | Starts itself as a grandchild that holds, then holds as "child" |
//!
//! One that holds answers every byte with the same byte, which shows that it is
//! alive. A `q` ends it normally and so does the end of the connection. A `w`
//! makes it write a line first.

use std::{
    env,
    error::Error,
    io::{self, Read, Write},
    net::TcpStream,
    process::{Command, Stdio, exit},
    thread,
};

type Outcome = Result<(), Box<dyn Error + Send + Sync>>;

fn main() -> Outcome {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match arguments[..] {
        ["write", output, error_output] => write(output, error_output),
        ["fill", count] => fill(count.parse()?),
        ["echo"] => echo(),
        ["exit", code] => exit(code.parse()?),
        ["hold", address, name] => hold(address, name),
        ["parent", address, kind] => {
            start_grandchild(address, kind)?;
            println!("child");
            hold(address, "child")
        }
        _ => Err("unknown arguments".into()),
    }
}

fn write(output: &str, error_output: &str) -> Outcome {
    print!("{output}");
    eprint!("{error_output}");
    Ok(io::stdout().flush()?)
}

/// Writes both streams at the same time, so a reader that takes one after the
/// other would hang.
fn fill(count: usize) -> Outcome {
    let writer = thread::spawn(move || io::stderr().write_all(&vec![b'e'; count]));
    io::stdout().write_all(&vec![b'o'; count])?;
    io::stdout().flush()?;
    writer.join().map_err(|_| "the writer died")??;
    Ok(())
}

fn echo() -> Outcome {
    let mut input = Vec::new();
    io::stdin().read_to_end(&mut input)?;
    io::stdout().write_all(&input)?;
    io::stderr().write_all(&input)?;
    Ok(io::stdout().flush()?)
}

/// Stays until it is told to go, or until it is killed.
fn hold(address: &str, name: &str) -> Outcome {
    let mut connection = TcpStream::connect(address)?;
    writeln!(connection, "{name}")?;
    let mut order = [0];
    while connection.read(&mut order)? == 1 && order != *b"q" {
        if order == *b"w" {
            println!("{name} was told to write");
        }
        connection.write_all(&order)?;
    }
    Ok(())
}

/// Starts this program again. It outlives this one unless something ends it.
///
/// | Kind | The grandchild |
/// | --- | --- |
/// | `quiet` | Has no streams |
/// | `loud` | Shares its parent's streams |
/// | `apart` | Shares them too, and makes a process group of its own (Unix) |
/// | `other-user` | Has no streams and belongs to another user (Unix) |
fn start_grandchild(address: &str, kind: &str) -> Outcome {
    let program = env::current_exe()?;
    let mut command = if kind == "other-user" {
        let mut command = Command::new("sudo");
        command.arg("-n").arg(program);
        command
    } else {
        Command::new(program)
    };
    command.args(["hold", address, "grandchild"]);
    if matches!(kind, "quiet" | "other-user") {
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
    }
    #[cfg(unix)]
    if kind == "apart" {
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
    }
    command.spawn()?;
    Ok(())
}
```

Create `crates/avandar-tui-tasks/tests/common/mod.rs`:

```rust
//! The child the tests start, and the connections that show who is alive.
//!
//! The child and its grandchild each hold a connection of their own to the
//! test. When a process is gone its connection closes, so no test needs a
//! process id or a clock to know.

#![allow(dead_code, reason = "each test program uses a part of this")]

use std::{
    env,
    io::{ErrorKind, Read, Write},
    net::{TcpListener, TcpStream},
    process::Command,
    sync::mpsc,
    thread,
    time::Duration,
};

/// Running into this only ever means that a test has failed. A machine that is
/// busy enough takes minutes to start a process.
pub const LONG: Duration = Duration::from_secs(600);

/// The program in `examples/process_fixture.rs`, with these arguments.
///
/// Cargo puts it into `examples` in the directory of the profile. How far below
/// that directory a test program is depends on the version of cargo, so this
/// looks upward from the test program.
pub fn fixture(arguments: &[&str]) -> Command {
    let name = format!("process_fixture{}", env::consts::EXE_SUFFIX);
    let test = env::current_exe().unwrap();
    let Some(program) = test
        .ancestors()
        .map(|directory| directory.join("examples").join(&name))
        .find(|program| program.is_file())
    else {
        panic!(
            "build the fixture first: cargo build -p avandar-tui-tasks --features process --example process_fixture"
        );
    };
    let mut command = Command::new(program);
    command.args(arguments);
    command
}

/// Where the processes of one test connect to.
pub struct Listener(TcpListener);

impl Listener {
    pub fn new() -> Self {
        Self(TcpListener::bind("127.0.0.1:0").unwrap())
    }

    pub fn address(&self) -> String {
        self.0.local_addr().unwrap().to_string()
    }

    /// The next process to connect.
    pub fn accept(&self) -> Connection {
        let (send, receive) = mpsc::channel();
        let listener = self.0.try_clone().unwrap();
        thread::spawn(move || send.send(listener.accept()));
        let (stream, _) = receive
            .recv_timeout(LONG)
            .expect("no process connected")
            .unwrap();
        stream.set_read_timeout(Some(LONG)).unwrap();
        let mut connection = Connection {
            name: String::new(),
            stream,
        };
        while let Some(byte) = connection.read().filter(|byte| *byte != b'\n') {
            connection.name.push(byte.into());
        }
        connection
    }
}

/// A process that holds. Dropping this ends it.
pub struct Connection {
    name: String,
    stream: TcpStream,
}

impl Connection {
    /// Whether the process still answers.
    pub fn is_alive(&mut self) -> bool {
        self.ask(b'?')
    }

    /// Tells the process to write a line. Returns once it has.
    pub fn write_line(&mut self) {
        assert!(self.ask(b'w'), "{} is gone", self.name);
    }

    /// Tells the process to end normally.
    pub fn end_normally(&mut self) {
        self.stream.write_all(b"q").unwrap();
    }

    /// Returns when the process is gone, however it ended.
    pub fn wait_until_closed(&mut self) {
        while self.read().is_some() {}
    }

    fn ask(&mut self, order: u8) -> bool {
        self.stream.write_all(&[order]).is_ok() && self.read() == Some(order)
    }

    /// The next byte, or `None` at the end of the connection.
    fn read(&mut self) -> Option<u8> {
        let mut byte = [0];
        match self.stream.read(&mut byte) {
            Ok(0) => None,
            Ok(_) => Some(byte[0]),
            Err(error)
                if matches!(
                    error.kind(),
                    ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted
                ) =>
            {
                None
            }
            Err(error) => panic!("{} neither answered nor ended: {error}", self.name),
        }
    }
}

/// A child and the grandchild it started.
pub struct Family {
    pub child: Connection,
    pub grandchild: Connection,
}

impl Family {
    /// Waits for both to connect, in either order.
    pub fn accept(listener: &Listener) -> Self {
        let (first, second) = (listener.accept(), listener.accept());
        let (child, grandchild) = if first.name == "child" {
            (first, second)
        } else {
            (second, first)
        };
        assert_eq!(
            (child.name.as_str(), grandchild.name.as_str()),
            ("child", "grandchild")
        );
        Self { child, grandchild }
    }

    /// Returns when both are gone.
    pub fn wait_until_gone(&mut self) {
        self.child.wait_until_closed();
        self.grandchild.wait_until_closed();
    }
}

/// Whether a test may start a process of another user.
///
/// Only in CI, and only where the user can become root without a password. The
/// hosted macOS machines allow it. The Linux container does not, and there the
/// same tests run by hand in a container that does.
#[cfg(unix)]
pub fn can_start_as_another_user() -> bool {
    if env::var_os("CI").is_none() {
        return false;
    }
    let is_allowed = Command::new("sudo")
        .args(["-n", "true"])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    assert!(
        is_allowed || !cfg!(target_os = "macos"),
        "the macOS machines in CI allow this"
    );
    is_allowed
}
```

Create `crates/avandar-tui-tasks/src/process/mod.rs`:

```rust
//! A child that belongs to the app: its output is read as it comes, it is
//! ended when it runs too long, and whatever it started is ended with it.

#[cfg(test)]
#[allow(
    dead_code,
    reason = "only tests use it so far, and Windows never loses a child"
)]
mod group;

#[cfg(test)]
#[path = "../../tests/common/mod.rs"]
mod common;
```

Create `crates/avandar-tui-tasks/src/process/group/mod.rs`:

```rust
//! A child and everything attached to it, as the system sees them.
//!
//! This is the only place with platform branches. On Unix the child leads a
//! process group, and the system's list of processes says who is in it. On
//! Windows the child is in a job object before it runs, and the job counts its
//! processes.

#[cfg(any(unix, test))]
mod table;

#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-tasks/src/process/group/table.rs`:

```rust
//! Reading the system's list of processes.
//!
//! The answer to a signal cannot say whether a group is empty: Linux reports
//! success while the ended child is uncollected, and macOS says "not permitted"
//! both for that child alone and for a survivor of another user.

#[cfg(test)]
mod tests {
    use super::*;

    const CHILD: i32 = 4242;

    fn left_in_ps(output: &str) -> Left {
        read_ps(output).map_or(Left::Unclear, |entries| who_is_left(&entries, CHILD))
    }

    fn left_in_stats(stats: &[&str]) -> Left {
        stats
            .iter()
            .map(|stat| read_stat(stat))
            .collect::<Option<Vec<_>>>()
            .map_or(Left::Unclear, |entries| who_is_left(&entries, CHILD))
    }

    /// A line of `/proc/<id>/stat` as Linux 6 writes it.
    fn build_stat(id: i32, name: &str, state: char, group: i32, num_threads: u32) -> String {
        format!(
            "{id} ({name}) {state} 1 {group} {group} 0 -1 4228108 141 0 0 0 0 0 0 0 20 0 \
             {num_threads} 0 8161 0 0 18446744073709551615 0 0 0 0 0 0 0 0 0 0 0 0 17 5 0 0 0 0 0\n"
        )
    }

    #[test]
    fn only_the_ended_child_is_nobody() {
        assert_eq!(
            left_in_ps("    1     1 Ss  \n 4242  4242 Z   \n  977   977 S+  \n"),
            Left::Nobody
        );
        assert_eq!(
            left_in_stats(&[
                &build_stat(1, "init", 'S', 1, 1),
                &build_stat(CHILD, "fixture", 'Z', CHILD, 1)
            ]),
            Left::Nobody
        );
    }

    #[test]
    fn a_living_member_is_somebody() {
        assert_eq!(
            left_in_ps(" 4242  4242 Z+  \n 4243  4242 S   \n"),
            Left::Somebody
        );
        assert_eq!(
            left_in_stats(&[
                &build_stat(CHILD, "fixture", 'Z', CHILD, 1),
                &build_stat(4243, "fixture", 'S', CHILD, 1)
            ]),
            Left::Somebody
        );
    }

    #[test]
    fn a_member_that_ended_too_is_nobody() {
        assert_eq!(
            left_in_ps(" 4242  4242 Z   \n 4243  4242 Z   \n"),
            Left::Nobody
        );
        assert_eq!(
            left_in_stats(&[
                &build_stat(CHILD, "fixture", 'Z', CHILD, 1),
                &build_stat(4243, "fixture", 'X', CHILD, 1)
            ]),
            Left::Nobody
        );
    }

    #[test]
    fn a_member_with_living_threads_is_somebody() {
        assert_eq!(
            left_in_stats(&[
                &build_stat(CHILD, "fixture", 'Z', CHILD, 1),
                &build_stat(4243, "fixture", 'Z', CHILD, 2)
            ]),
            Left::Somebody
        );
    }

    #[test]
    fn a_list_without_the_child_is_unclear() {
        assert_eq!(left_in_ps(""), Left::Unclear);
        assert_eq!(left_in_ps(" 4243  4242 S   \n"), Left::Unclear);
        assert_eq!(
            left_in_stats(&[&build_stat(4243, "fixture", 'S', CHILD, 1)]),
            Left::Unclear
        );
    }

    #[test]
    fn a_name_may_hold_spaces_and_brackets() {
        let stat = build_stat(4243, "a) Z 1 (b", 'S', CHILD, 3);

        assert_eq!(
            read_stat(&stat),
            Some(Entry {
                id: 4243,
                group: CHILD,
                has_ended: false
            })
        );
    }

    #[test]
    fn text_that_cannot_be_read_is_unclear() {
        assert_eq!(left_in_ps(" 4242  4242 Z   \n 4243\n"), Left::Unclear);
        assert_eq!(left_in_ps("ps: illegal option\n"), Left::Unclear);
        assert_eq!(read_stat("4243 (fixture"), None);
        assert_eq!(read_stat("4243 (fixture) S 1 4242"), None);
        assert_eq!(read_stat(""), None);
    }
}
```

Create `crates/avandar-tui-tasks/src/process/group/tests.rs`:

```rust
//! What the system says about real children and grandchildren.
//!
//! Everything the crate claims about an ended run rests on these answers. A
//! wait here is a loop that asks again until the system says so, and gives up
//! after `LONG`.

use std::{
    io::{Read, Write},
    process::{ExitStatus, Stdio},
    thread,
    time::Instant,
};

use super::*;
#[cfg(unix)]
use crate::process::common::can_start_as_another_user;
use crate::process::common::{Family, LONG, Listener, fixture};

/// Asks until there is an answer.
fn wait_for<T>(what: &str, mut ask: impl FnMut() -> Option<T>) -> T {
    let started = Instant::now();
    loop {
        if let Some(answer) = ask() {
            return answer;
        }
        assert!(started.elapsed() < LONG, "gave up on {what}");
        thread::yield_now();
    }
}

fn wait_for_end(group: &mut dyn Group) -> ExitStatus {
    wait_for("the end of the child", || match group.look() {
        Look::Alive => None,
        Look::Ended(status) => Some(status),
        Look::Unknown(error) => panic!("no clear answer about the child: {error}"),
        Look::Lost => panic!("something else collected the child"),
    })
}

/// Asks who is left until the answer is conclusive. Right after a signal it may
/// not be, because what was signaled can still be ending.
fn find_left(group: &mut dyn Group) -> Left {
    wait_for("a conclusive answer", || match group.who_is_left() {
        Left::Unclear => None,
        left => Some(left),
    })
}

/// Ends the group until nobody is left, as the keeper does, and collects.
fn end_and_collect(group: &mut dyn Group) -> ExitStatus {
    wait_for_end(group);
    let mut num_looks = 0;
    wait_for("the end of the group", || {
        if num_looks == 0 {
            group.end();
        }
        num_looks = match group.who_is_left() {
            Left::Nobody => num_looks + 1,
            Left::Somebody | Left::Unclear => 0,
        };
        (num_looks == group.num_looks_needed()).then_some(())
    });
    group.collect().unwrap()
}

/// Starts a child with a grandchild of this kind.
fn start_family(kind: &str) -> (Started, Family) {
    let listener = Listener::new();
    let mut command = fixture(&["parent", &listener.address(), kind]);
    command.stdin(Stdio::null()).stdout(Stdio::piped());
    let started = start(command).unwrap();
    let family = Family::accept(&listener);
    (started, family)
}

#[test]
fn a_child_has_the_streams_it_was_given() {
    let mut command = fixture(&["echo"]);
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut started = start(command).unwrap();
    assert_ne!(started.id, 0);

    started.stdin.take().unwrap().write_all(b"text").unwrap();

    for stream in [started.stdout.take(), started.stderr.take()] {
        let mut text = String::new();
        stream.unwrap().read_to_string(&mut text).unwrap();
        assert_eq!(text, "text");
    }
    assert!(end_and_collect(&mut *started.group).success());
}

#[test]
fn the_status_is_the_same_before_and_after_the_collection() {
    let mut started = start(fixture(&["exit", "7"])).unwrap();

    let status = wait_for_end(&mut *started.group);

    assert_eq!(status.code(), Some(7));
    assert_eq!(end_and_collect(&mut *started.group), status);
}

#[test]
fn the_childs_own_end_is_seen_while_a_grandchild_holds_its_stream() {
    let (mut started, mut family) = start_family("loud");
    let group = &mut *started.group;

    family.child.end_normally();
    let status = wait_for_end(group);

    assert!(status.success());
    assert_eq!(find_left(group), Left::Somebody);
    family.grandchild.write_line();

    group.end();
    family.wait_until_gone();
    assert!(end_and_collect(group).success());
    let mut output = String::new();
    started.stdout.unwrap().read_to_string(&mut output).unwrap();
    let lines: Vec<_> = output.lines().collect();
    assert_eq!(lines, ["child", "grandchild was told to write"]);
}

#[test]
fn ending_the_group_ends_the_child_and_the_grandchild() {
    let (mut started, mut family) = start_family("quiet");
    assert!(family.child.is_alive() && family.grandchild.is_alive());

    started.group.end();

    family.wait_until_gone();
    assert!(!end_and_collect(&mut *started.group).success());
}

#[cfg(unix)]
#[test]
fn a_child_that_something_else_collected_is_lost() {
    use rustix::process::{Pid, WaitOptions, waitpid};

    let (mut started, mut family) = start_family("quiet");
    family.child.end_normally();
    wait_for_end(&mut *started.group);

    let child = Pid::from_raw(started.id.try_into().unwrap());
    assert!(waitpid(child, WaitOptions::empty()).unwrap().is_some());

    assert!(matches!(started.group.look(), Look::Lost));
    assert_eq!(started.group.collect(), None);
    assert!(family.grandchild.is_alive());
}

#[cfg(unix)]
#[test]
fn a_survivor_of_another_user_is_not_an_empty_group() {
    if !can_start_as_another_user() {
        return;
    }
    let (mut started, mut family) = start_family("other-user");
    family.child.end_normally();
    wait_for_end(&mut *started.group);

    started.group.end();

    assert_eq!(find_left(&mut *started.group), Left::Somebody);
    assert!(family.grandchild.is_alive());
    family.grandchild.end_normally();
    assert!(end_and_collect(&mut *started.group).success());
}

/// The variable that turns the next test into an app.
#[cfg(windows)]
const APP_ADDRESS: &str = "AVANDAR_TUI_TASKS_TEST_APP";

/// Does nothing, unless the test after it started this program again.
#[cfg(windows)]
#[test]
fn run_as_the_app() {
    let Ok(address) = std::env::var(APP_ADDRESS) else {
        return;
    };
    let _started = start(fixture(&["parent", &address, "quiet"])).unwrap();
    loop {
        thread::park();
    }
}

#[cfg(windows)]
#[test]
fn a_killed_app_takes_its_job_with_it() {
    let listener = Listener::new();
    let mut app = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "process::group::tests::run_as_the_app"])
        .env(APP_ADDRESS, listener.address())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let mut family = Family::accept(&listener);
    assert!(family.child.is_alive() && family.grandchild.is_alive());

    app.kill().unwrap();
    app.wait().unwrap();

    family.wait_until_gone();
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-tasks --all-features -- process::`

Expected: FAIL, does not compile: "cannot find function `start` in this scope",
"cannot find trait `Group` in this scope" and "cannot find function `read_ps` in
this scope" are among the errors.

- [ ] **Step 3: Write the trait and both platforms**

On Unix the child is looked at with `waitid` and `WNOWAIT`, which leaves it
uncollected. Its id, and with it the id of its group, therefore stays taken
until `collect`.

The answer to a signal is thrown away on purpose. Linux reports success for a
group that only has its ended child left, and for one whose last member belongs
to another user. macOS reports "not permitted" for both. The process table
decides instead.

On Windows, `look` asks two layers below the outer wrapper. The job's wrapper
reports the end of the child only once the whole job is empty, which would hide
a grandchild that holds a stream.

In `crates/avandar-tui-tasks/src/process/group/mod.rs`, after:

```rust
mod table;
```

add:

```rust
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

use std::{
    io::{self, Read, Write},
    process::{ChildStderr, ChildStdin, ChildStdout, ExitStatus},
};

#[cfg(unix)]
pub use unix::start;
#[cfg(windows)]
pub use windows::start;

/// What a look at the child says.
#[derive(Debug)]
pub enum Look {
    /// It runs.
    Alive,
    /// It ended, and nobody has collected it. Its id is still taken.
    Ended(ExitStatus),
    /// The system gave no clear answer.
    Unknown(io::Error),
    /// Something else collected it. Its id may belong to another process now.
    Lost,
}

/// Who is left of a group whose child has ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Left {
    /// The system knows of nobody.
    Nobody,
    /// Something the child started is alive.
    Somebody,
    /// The system gave no conclusive answer.
    Unclear,
}

/// The child and everything attached to it. One thread owns this, so looking,
/// ending, asking and collecting never overlap.
pub trait Group: Send {
    /// Looks at the child without collecting it.
    fn look(&mut self) -> Look;

    /// Ends every process of the group. Call it right after a look that did
    /// not say [`Look::Lost`]. What the system answers proves nothing, so this
    /// returns nothing.
    fn end(&mut self);

    /// Asks who is left once the child has ended.
    fn who_is_left(&mut self) -> Left;

    /// How often in a row [`Left::Nobody`] has to be the answer.
    fn num_looks_needed(&self) -> u32;

    /// Collects the ended child. `None` when something else did.
    fn collect(&mut self) -> Option<ExitStatus>;
}

/// A child that was just started, with the streams that are connected.
pub struct Started {
    pub group: Box<dyn Group>,
    pub id: u32,
    pub stdin: Option<Box<dyn Write + Send>>,
    pub stdout: Option<Box<dyn Read + Send>>,
    pub stderr: Option<Box<dyn Read + Send>>,
}

impl Started {
    fn new(
        group: Box<dyn Group>,
        id: u32,
        stdin: Option<ChildStdin>,
        stdout: Option<ChildStdout>,
        stderr: Option<ChildStderr>,
    ) -> Self {
        Self {
            group,
            id,
            stdin: stdin.map(|stream| Box::new(stream) as _),
            stdout: stdout.map(|stream| Box::new(stream) as _),
            stderr: stderr.map(|stream| Box::new(stream) as _),
        }
    }
}
```

In `crates/avandar-tui-tasks/src/process/group/table.rs`, after:

```rust
//! both for that child alone and for a survivor of another user.
```

add:

```rust

use super::Left;

/// One process in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    /// Its id.
    id: i32,
    /// The id of its process group.
    group: i32,
    /// Whether it ended and waits for its parent to collect it.
    has_ended: bool,
}

/// Who is left of the group of `child`, which has ended and is uncollected.
///
/// A list without the child cannot be trusted. It is there until it is
/// collected, so the list hides something.
pub fn who_is_left(entries: &[Entry], child: i32) -> Left {
    let mut members = entries.iter().filter(|entry| entry.group == child);
    if !members.clone().any(|entry| entry.id == child) {
        Left::Unclear
    } else if members.any(|entry| !entry.has_ended) {
        Left::Somebody
    } else {
        Left::Nobody
    }
}

/// Reads the output of `ps -A -o pid=,pgid=,stat=`. `None` when a line is not
/// what it should be.
#[cfg(any(target_os = "macos", test))]
pub fn read_ps(output: &str) -> Option<Vec<Entry>> {
    output
        .lines()
        .map(|line| {
            let mut fields = line.split_whitespace();
            Some(Entry {
                id: fields.next()?.parse().ok()?,
                group: fields.next()?.parse().ok()?,
                has_ended: fields.next()?.starts_with('Z'),
            })
        })
        .collect()
}

/// Reads one `/proc/<id>/stat`. `None` when it is not what it should be.
///
/// The name stands in brackets and may itself hold spaces and brackets, so
/// the fields are counted from the last closing one.
#[cfg(any(not(target_os = "macos"), test))]
pub fn read_stat(stat: &str) -> Option<Entry> {
    /// Fields between the group and the number of threads.
    const NUM_FIELDS_BETWEEN: usize = 14;

    let id = stat.split_whitespace().next()?.parse().ok()?;
    let (_, fields) = stat.rsplit_once(')')?;
    let mut fields = fields.split_whitespace();
    let state = fields.next()?;
    let group = fields.nth(1)?.parse().ok()?;
    // A process whose first thread ended looks like one that ended, while its
    // other threads go on.
    let num_threads: u32 = fields.nth(NUM_FIELDS_BETWEEN)?.parse().ok()?;
    Some(Entry {
        id,
        group,
        has_ended: matches!(state, "Z" | "X") && num_threads <= 1,
    })
}
```

Create `crates/avandar-tui-tasks/src/process/group/unix.rs`:

```rust
//! A child that leads a process group of its own.

use std::{
    io,
    os::unix::process::{CommandExt, ExitStatusExt},
    process::{Child, Command, ExitStatus},
    sync::{Mutex, PoisonError},
};

use rustix::{
    io::Errno,
    process::{Pid, Signal, WaitId, WaitIdOptions, WaitIdStatus, kill_process_group, waitid},
};

use super::{Group, Left, Look, Started, table};

/// Starts `command` as the leader of a new process group.
pub fn start(mut command: Command) -> io::Result<Started> {
    let mut child = spawn_alone(command.process_group(0))?;
    let (stdin, stdout, stderr) = (child.stdin.take(), child.stdout.take(), child.stderr.take());
    let id = child.id();
    let group = UnixGroup {
        leader: Pid::from_child(&child),
        child,
        has_reached_somebody: false,
    };
    Ok(Started::new(Box::new(group), id, stdin, stdout, stderr))
}

/// Starts one child at a time.
///
/// On macOS a pipe exists for a moment before it is marked as not to be
/// inherited. A second child started in that moment would keep the first one's
/// stream open for as long as it lives.
fn spawn_alone(command: &mut Command) -> io::Result<Child> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    command.spawn()
}

struct UnixGroup {
    child: Child,
    /// The child's id, which is its group's id too.
    leader: Pid,
    /// Whether the last signal reached a living process. Only macOS says.
    has_reached_somebody: bool,
}

impl Group for UnixGroup {
    fn look(&mut self) -> Look {
        let options = WaitIdOptions::EXITED | WaitIdOptions::NOWAIT | WaitIdOptions::NOHANG;
        match waitid(WaitId::Pid(self.leader), options) {
            Ok(None) => Look::Alive,
            Ok(Some(status)) => to_exit_status(&status).map_or_else(
                || Look::Unknown(io::Error::other("the child changed, and did not end")),
                Look::Ended,
            ),
            Err(Errno::CHILD) => Look::Lost,
            Err(error) => Look::Unknown(error.into()),
        }
    }

    fn end(&mut self) {
        // To the system, group 1 is every process there is.
        if self.leader.is_init() {
            return;
        }
        self.has_reached_somebody = kill_process_group(self.leader, Signal::KILL).is_ok();
    }

    fn who_is_left(&mut self) -> Left {
        let left = list_processes().map_or(Left::Unclear, |entries| {
            table::who_is_left(&entries, self.leader.as_raw_nonzero().get())
        });
        // macOS reports success only for a signal that reached a living
        // process, so the list was read before that one was gone.
        if cfg!(target_os = "macos") && left == Left::Nobody && self.has_reached_somebody {
            return Left::Unclear;
        }
        left
    }

    /// The list is not read in one instant. A process can start another one
    /// behind the reader's back and end.
    fn num_looks_needed(&self) -> u32 {
        2
    }

    fn collect(&mut self) -> Option<ExitStatus> {
        self.child.try_wait().ok().flatten()
    }
}

/// The status as the standard library keeps it: the exit code in the second
/// byte, the signal and the mark for a memory dump in the first.
fn to_exit_status(status: &WaitIdStatus) -> Option<ExitStatus> {
    let code = status.exit_status().map(|code| (code & 0xff) << 8);
    let signal = status
        .terminating_signal()
        .map(|signal| signal | if status.dumped() { 0x80 } else { 0 });
    code.or(signal).map(ExitStatus::from_raw)
}

/// Every process of every user, or `None` when the system would not say.
///
/// The list counts however long `ps` took, which is seconds on a busy machine.
/// Only members of a group start new ones, so a group that was empty once stays
/// empty. The app does not wait for this, only the keeper does.
#[cfg(target_os = "macos")]
fn list_processes() -> Option<Vec<table::Entry>> {
    use std::process::Stdio;

    let ps = spawn_alone(
        Command::new("/bin/ps")
            .args(["-A", "-o", "pid=,pgid=,stat="])
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null()),
    )
    .ok()?;
    let output = ps.wait_with_output().ok()?;
    if !output.status.success() {
        return None;
    }
    table::read_ps(std::str::from_utf8(&output.stdout).ok()?)
}

/// Every process of every user, or `None` when the system would not say.
#[cfg(not(target_os = "macos"))]
fn list_processes() -> Option<Vec<table::Entry>> {
    use std::fs;

    // The first process belongs to root. When its entry is hidden, those of
    // other users are too, and a survivor could be one of them.
    fs::read_to_string("/proc/1/stat").ok()?;
    let mut entries = Vec::new();
    for directory in fs::read_dir("/proc").ok()? {
        let directory = directory.ok()?;
        let name = directory.file_name();
        if !name.as_encoded_bytes().iter().all(u8::is_ascii_digit) {
            continue;
        }
        match fs::read(directory.path().join("stat")) {
            Ok(stat) => entries.push(table::read_stat(&String::from_utf8_lossy(&stat))?),
            // It was collected while the list was being read.
            Err(error)
                if error.kind() == io::ErrorKind::NotFound
                    || error.raw_os_error() == Some(Errno::SRCH.raw_os_error()) => {}
            Err(_) => return None,
        }
    }
    Some(entries)
}
```

Create `crates/avandar-tui-tasks/src/process/group/windows.rs`:

```rust
//! A child in a job object of its own.

use std::{
    io,
    process::{Command, ExitStatus},
};

use process_wrap::std::{ChildWrapper, CommandWrap, CreationFlags, JobObject, KillOnDrop};

use super::{Group, Left, Look, Started};

/// `CREATE_NO_WINDOW`: a child of a terminal app opens no console window.
const NO_WINDOW: CreationFlags = CreationFlags(0x0800_0000);

/// Starts `command` suspended, puts it into a new job, and only then lets it
/// run, so nothing it starts can miss the job.
///
/// The job ends with everything in it when its last handle closes, which also
/// happens when the app itself is killed.
pub fn start(command: Command) -> io::Result<Started> {
    let mut command = CommandWrap::from(command);
    let mut child = command
        .wrap(NO_WINDOW)
        .wrap(JobObject)
        .wrap(KillOnDrop)
        .spawn()?;
    let (stdin, stdout, stderr) = (
        child.stdin().take(),
        child.stdout().take(),
        child.stderr().take(),
    );
    let id = child.id();
    Ok(Started::new(
        Box::new(JobGroup { child }),
        id,
        stdin,
        stdout,
        stderr,
    ))
}

/// Dropping this ends the job and waits until it is empty, so it is dropped
/// only once it is.
struct JobGroup {
    child: Box<dyn ChildWrapper>,
}

impl Group for JobGroup {
    /// Asks below the job. The wrapper around it reports the end of the child
    /// only once the whole job is empty, and would hide a grandchild that
    /// holds a stream.
    fn look(&mut self) -> Look {
        // The guard that ends the job, then the job, then the child.
        let child = self.child.inner_mut().inner_mut();
        match child.try_wait() {
            Ok(None) => Look::Alive,
            Ok(Some(status)) => Look::Ended(status),
            Err(error) => Look::Unknown(error),
        }
    }

    fn end(&mut self) {
        drop(self.child.start_kill());
    }

    /// The wrapper around the job gives a status once the child has ended and
    /// the job is empty.
    fn who_is_left(&mut self) -> Left {
        match self.child.try_wait() {
            Ok(Some(_)) => Left::Nobody,
            Ok(None) => Left::Somebody,
            Err(_) => Left::Unclear,
        }
    }

    /// The job counts its processes itself.
    fn num_looks_needed(&self) -> u32 {
        1
    }

    fn collect(&mut self) -> Option<ExitStatus> {
        self.child.try_wait().ok().flatten()
    }
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-tasks --all-features -- process::`

Expected: PASS, 13 tests in the crate and none in the other programs. The one
about another user does nothing outside CI. On Windows there are also 13: two
that are only there take the place of the two that are only on Unix.

- [ ] **Step 5: Look for races**

```sh
for run in $(seq 1 100); do
  cargo test -q -p avandar-tui-tasks --all-features -- process:: >/dev/null 2>&1 || echo "run $run failed"
done
```

Expected: no output. A failure here is a bug in the code or in the test. Never
run it again until it passes.

- [ ] **Step 6: Commit**

The build added `process-wrap` and what it needs to `Cargo.lock`. That includes
`nix`, which `process-wrap` uses on Unix. This crate takes `process-wrap` on
Windows only, so `nix` is never compiled for it.

```sh
git add Cargo.toml Cargo.lock crates/avandar-tui-tasks
git commit -m "feat(tasks): see and end a child with everything it started"
```

- [ ] **Step 7: Push the branch and read what the hosted machines say**

CI fails on a warning or a wrong format before it runs a test, so look at both
first:

```sh
cargo fmt --all --check
just lint-targets
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
gh run view "$run" --log | grep -E '^(macOS|Windows)' | grep -oE '^[A-Za-z]+|test process::group::tests::[a-z_]+ \.\.\. [A-Za-z]+' | sort | uniq -c
```

The run is looked up by its commit, because this branch is pushed three times and
an older run would say nothing about the new code.

Expected: every job succeeds. The last command shows each of these with "ok",
twice per machine, once on stable and once on Rust 1.88:

| Test | Machine | What it proves |
| --- | --- | --- |
| `ending_the_group_ends_the_child_and_the_grandchild` | Windows | Ending the job closes both connections, and the job is empty afterwards |
| `a_killed_app_takes_its_job_with_it` | Windows | So does the death of the app |
| `the_childs_own_end_is_seen_while_a_grandchild_holds_its_stream` | Windows | The child's end is seen, the job says "somebody", and what the grandchild writes later arrives |
| `a_survivor_of_another_user_is_not_an_empty_group` | macOS | `ps` shows the survivor. The test fails there when it cannot become root, so "ok" means that it ran. |

The build at Rust 1.88 with every feature is a step of each job. What to do when
one of them fails is above.

### Task 2: Settings, output and errors

**Files:**

- Create: `src/process/settings.rs`, `src/process/output.rs`,
  `src/process/error.rs`
- Change: `src/lib.rs`, `src/process/mod.rs`, `tests/settings.rs`,
  `tests/private_text.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-tasks/src/lib.rs`, after:

```rust
pub use last_good::LastGood;
```

add:

```rust
#[cfg(feature = "process")]
pub use process::{
    OutputOverflow, ProcessError, ProcessInput, ProcessLine, ProcessOutput, ProcessReport,
    ProcessSettings, ProcessStatus, ProcessStream, ProcessesLeft, StreamMode,
};
```

In `crates/avandar-tui-tasks/src/process/mod.rs`, after:

```rust
//! ended when it runs too long, and whatever it started is ended with it.

```

add:

```rust
mod error;
```

In `crates/avandar-tui-tasks/src/process/mod.rs`, after:

```rust
mod group;
```

add:

```rust
mod output;
mod settings;
```

In `crates/avandar-tui-tasks/src/process/mod.rs`, after:

```rust
mod common;
```

add:

```rust

pub use error::{ProcessError, ProcessesLeft};
pub use output::{ProcessLine, ProcessOutput, ProcessReport, ProcessStatus, ProcessStream};
pub use settings::{OutputOverflow, ProcessInput, ProcessSettings, StreamMode};
```

Create `crates/avandar-tui-tasks/src/process/error.rs`:

```rust
//! Why a run failed, and what could not be proved gone.

#[cfg(test)]
mod tests {
    use std::process::ExitStatus;

    use super::*;

    fn create_source() -> io::Error {
        io::Error::other("what the system said")
    }

    #[test]
    fn every_error_says_what_happened() {
        use ProcessError::{
            Cancelled, CleanupIncomplete, Lost, NoRuntime, OutputLimitExceeded, Read, Start,
            TimedOut, Wait,
        };

        let stream = ProcessStream::Stderr;
        let timeout = Duration::from_secs(5);
        let source = create_source;
        let incomplete = |left| CleanupIncomplete { left, run: None };
        #[rustfmt::skip]
        let errors = [
            (Start { source: source() }, "not start the child process: what the system said"),
            (Wait { source: source() }, "whether the child process still ran: what the system said"),
            (Read { stream, source: source() }, "child process's standard error: what the system said"),
            (TimedOut { timeout }, "ran longer than 5s"),
            (OutputLimitExceeded { stream, limit: 7 }, "wrote more than 7 bytes to its standard error"),
            (Cancelled, "was cancelled"),
            (Lost, "its result is lost"),
            (incomplete(ProcessesLeft::Child), "The child process could not be ended"),
            (incomplete(ProcessesLeft::Descendants), "something it started still runs"),
            (incomplete(ProcessesLeft::Unknown), "The system could not say"),
            (NoRuntime, "needs a running tokio runtime"),
        ];
        for (error, expected) in errors {
            assert!(error.to_string().contains(expected), "{error}");
        }
    }

    #[test]
    fn an_error_leads_to_the_one_that_caused_it() {
        let start = ProcessError::Start {
            source: create_source(),
        };
        assert_eq!(start.source().unwrap().to_string(), "what the system said");

        let incomplete = |run| ProcessError::CleanupIncomplete {
            left: ProcessesLeft::Unknown,
            run: Some(Box::new(run)),
        };
        let cause = incomplete(Err(ProcessError::Cancelled));
        assert_eq!(
            cause.source().unwrap().to_string(),
            ProcessError::Cancelled.to_string()
        );
        let output = ProcessOutput {
            status: ExitStatus::default(),
            stdout: Vec::new(),
            stderr: Vec::new(),
            is_stdout_truncated: false,
            is_stderr_truncated: false,
            has_stream_left_open: false,
        };
        assert!(incomplete(Ok(output)).source().is_none());
        assert!(ProcessError::Lost.source().is_none());
    }
}
```

Create `crates/avandar-tui-tasks/src/process/output.rs`:

```rust
//! What a run gives back: lines while it goes on, and its output at the end.
```

Create `crates/avandar-tui-tasks/src/process/settings.rs`:

```rust
//! What a child reads, what happens to its output, and how long it may take.
```

Append to `crates/avandar-tui-tasks/tests/settings.rs`:

```rust
#[cfg(feature = "process")]
#[test]
fn a_child_has_limits_unless_told_otherwise() {
    use avandar_tui_tasks::{OutputOverflow, ProcessInput, ProcessSettings, StreamMode};

    let mut settings = ProcessSettings::default();
    assert_eq!(settings.stdin, ProcessInput::Empty);
    assert_eq!(settings.stdout, StreamMode::Capture);
    assert_eq!(settings.stderr, StreamMode::Capture);
    assert_eq!(settings.output_limit, 65_536);
    assert_eq!(settings.overflow, OutputOverflow::Truncate);
    assert_eq!(settings.line_limit, 8_192);
    assert_eq!(settings.num_lines_kept, 1_000);
    assert_eq!(settings.timeout, None);
    assert_eq!(settings.stream_grace, Duration::from_secs(2));
    assert_eq!(settings.cleanup_budget, Duration::from_secs(1));

    settings.timeout = Some(SHORT);

    assert_ne!(settings, ProcessSettings::default());
}
```

Append to `crates/avandar-tui-tasks/tests/private_text.rs`:

```rust
#[cfg(feature = "process")]
mod process {
    use avandar_tui_tasks::{ProcessInput, ProcessLine, ProcessSettings, ProcessStream};

    use super::{MARKER, assert_silent};

    /// Settings that hold the marker as the child's input.
    fn create_settings() -> ProcessSettings {
        let mut settings = ProcessSettings::default();
        settings.stdin = ProcessInput::Bytes(MARKER.as_bytes().to_vec());
        settings
    }

    #[test]
    fn input_and_lines_do_not_show_their_text() {
        assert_silent(&create_settings());
        assert_silent(&ProcessLine {
            stream: ProcessStream::Stderr,
            text: MARKER.to_owned(),
        });
    }
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-tasks --all-features`

Expected: FAIL, does not compile: "unresolved imports `error::ProcessError`,
`error::ProcessesLeft`" is the first of the errors.

- [ ] **Step 3: Write the three modules**

Append to `crates/avandar-tui-tasks/src/process/settings.rs`:

```rust
use std::{fmt, time::Duration};

/// What the child reads.
#[non_exhaustive]
#[derive(Clone, Default, PartialEq, Eq)]
pub enum ProcessInput {
    /// Nothing: it sees the end of its input at once.
    #[default]
    Empty,
    /// These bytes, then the end of its input.
    Bytes(Vec<u8>),
}

impl fmt::Debug for ProcessInput {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => formatter.write_str("Empty"),
            Self::Bytes(bytes) => formatter
                .debug_struct("Bytes")
                .field("length", &bytes.len())
                .finish(),
        }
    }
}

/// What happens to one of the child's output streams.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StreamMode {
    /// Kept, up to the limit, for [`ProcessOutput`](super::ProcessOutput).
    #[default]
    Capture,
    /// Handed over line by line as it comes.
    Lines,
    /// Not connected.
    Discard,
}

/// What happens when captured output passes the limit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OutputOverflow {
    /// Keep the first bytes, read and drop the rest.
    #[default]
    Truncate,
    /// End the child and report
    /// [`ProcessError::OutputLimitExceeded`](super::ProcessError::OutputLimitExceeded).
    Fail,
}

/// How a child is run. Change the fields of a default value.
///
/// ```
/// use avandar_tui_tasks::{ProcessSettings, StreamMode};
///
/// let mut settings = ProcessSettings::default();
/// settings.stderr = StreamMode::Lines;
/// settings.timeout = Some(std::time::Duration::from_secs(30));
/// ```
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessSettings {
    /// Default: empty.
    pub stdin: ProcessInput,
    /// Default: captured.
    pub stdout: StreamMode,
    /// Default: captured.
    pub stderr: StreamMode,
    /// Bytes kept from each captured stream. Default 65,536.
    pub output_limit: usize,
    /// Default: truncate.
    pub overflow: OutputOverflow,
    /// Bytes kept of one line. The rest of that line is dropped. Default
    /// 8,192.
    pub line_limit: usize,
    /// Lines kept until the app collects them. Older ones are dropped first.
    /// Default 1,000.
    pub num_lines_kept: usize,
    /// Time for the whole run. Default none.
    pub timeout: Option<Duration>,
    /// How long a stream may stay open after the child itself ended, because
    /// something it started holds it. Default 2 s.
    pub stream_grace: Duration,
    /// How long ending a run may take, until nothing attached to it is left.
    /// Also the longest a drop waits. Default 1 s.
    pub cleanup_budget: Duration,
}

impl Default for ProcessSettings {
    fn default() -> Self {
        Self {
            stdin: ProcessInput::default(),
            stdout: StreamMode::default(),
            stderr: StreamMode::default(),
            output_limit: 65_536,
            overflow: OutputOverflow::default(),
            line_limit: 8_192,
            num_lines_kept: 1_000,
            timeout: None,
            stream_grace: Duration::from_secs(2),
            cleanup_budget: Duration::from_secs(1),
        }
    }
}
```

Append to `crates/avandar-tui-tasks/src/process/output.rs`:

```rust
use std::{fmt, process::ExitStatus};

use super::error::ProcessError;

/// One of the child's output streams.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProcessStream {
    /// Its standard output.
    Stdout,
    /// Its standard error.
    Stderr,
}

/// One line, without its line ending. Bytes that are not UTF-8 are replaced.
#[derive(Clone, PartialEq, Eq)]
pub struct ProcessLine {
    /// Where the child wrote it.
    pub stream: ProcessStream,
    /// The child's own text, escape codes included. Clean it before drawing.
    pub text: String,
}

impl fmt::Debug for ProcessLine {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ProcessLine")
            .field("stream", &self.stream)
            .field("text_length", &self.text.len())
            .finish()
    }
}

/// What a finished child left.
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq)]
pub struct ProcessOutput {
    /// How the child ended. A failing status is a result, not an error.
    pub status: ExitStatus,
    /// What was captured of its standard output.
    pub stdout: Vec<u8>,
    /// What was captured of its standard error.
    pub stderr: Vec<u8>,
    /// Whether it wrote more to its standard output than was kept.
    pub is_stdout_truncated: bool,
    /// Whether it wrote more to its standard error than was kept.
    pub is_stderr_truncated: bool,
    /// Something that left the child's group still held a stream when reading
    /// was given up. That stream is marked truncated too.
    ///
    /// In the run of an incomplete cleanup it may also be something that is
    /// still attached.
    pub has_stream_left_open: bool,
}

impl fmt::Debug for ProcessOutput {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ProcessOutput")
            .field("status", &self.status)
            .field("stdout_length", &self.stdout.len())
            .field("stderr_length", &self.stderr.len())
            .field("is_stdout_truncated", &self.is_stdout_truncated)
            .field("is_stderr_truncated", &self.is_stderr_truncated)
            .field("has_stream_left_open", &self.has_stream_left_open)
            .finish()
    }
}

/// How a run stands.
#[must_use]
#[non_exhaustive]
#[derive(Debug)]
pub enum ProcessStatus {
    /// The child runs, or what is left of the run is being read and ended.
    Running,
    /// The system gave no clear answer about the child. It is still owned and
    /// may still be running. A later poll may know more.
    Unknown,
    /// The child ended, its output is complete, and nothing attached to it is
    /// left. Returned once.
    Finished(ProcessOutput),
    /// The run failed. Returned once. Nothing attached is left, except after
    /// `Lost` and `CleanupIncomplete`.
    Failed(ProcessError),
    /// The run came back as [`ProcessError::CleanupIncomplete`], and there is
    /// still no evidence that everything is gone.
    CleanupPending,
    /// The result was returned, and there is nothing more to do. Unless that
    /// result was [`ProcessError::Lost`], nothing attached is left.
    Settled,
}

/// What one [`Process::poll`](super::Process::poll) found.
#[must_use]
#[derive(Debug)]
pub struct ProcessReport {
    /// Lines since the last poll, in the order they were read.
    pub lines: Vec<ProcessLine>,
    /// Lines dropped since the last poll because nobody collected them.
    pub num_dropped_lines: usize,
    /// How the run stands.
    pub status: ProcessStatus,
}
```

In `crates/avandar-tui-tasks/src/process/error.rs`, after:

```rust
//! Why a run failed, and what could not be proved gone.
```

add:

```rust

use std::{error::Error, fmt, io, time::Duration};

use super::output::{ProcessOutput, ProcessStream};

/// What could not be proved gone.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessesLeft {
    /// The child itself is still alive.
    Child,
    /// The child ended, and something attached to it is still alive.
    Descendants,
    /// The system gave no conclusive answer.
    Unknown,
}

/// Why a run failed. No variant names the command, its arguments, its
/// environment or its output.
#[non_exhaustive]
#[derive(Debug)]
pub enum ProcessError {
    /// The child, or a thread for it, could not be started. No child is
    /// running.
    Start {
        /// What the system said.
        source: io::Error,
    },
    /// The system could not say for a whole cleanup budget whether the child
    /// still runs, so the run was ended.
    Wait {
        /// What the system said last.
        source: io::Error,
    },
    /// Reading the child's output failed, so the run was ended.
    Read {
        /// The stream that could not be read.
        stream: ProcessStream,
        /// What the system said.
        source: io::Error,
    },
    /// The child ran longer than this and was ended.
    TimedOut {
        /// The time it had.
        timeout: Duration,
    },
    /// The child wrote more than this and was ended.
    OutputLimitExceeded {
        /// The stream it wrote to.
        stream: ProcessStream,
        /// The bytes it was allowed.
        limit: usize,
    },
    /// The app ended the child.
    Cancelled,
    /// Something else in the app collected the child. How it ended is not
    /// known. Its id was not signaled after that, and what it started may
    /// still run.
    Lost,
    /// The cleanup budget ended without evidence that everything is gone. The
    /// processes are still owned.
    CleanupIncomplete {
        /// What is left.
        left: ProcessesLeft,
        /// What the run itself came to. `None` when an earlier error of this
        /// kind carried it.
        run: Option<Box<Result<ProcessOutput, Self>>>,
    },
    /// The async form was used outside a tokio runtime.
    NoRuntime,
}

const fn stream_name(stream: ProcessStream) -> &'static str {
    match stream {
        ProcessStream::Stdout => "standard output",
        ProcessStream::Stderr => "standard error",
    }
}

impl fmt::Display for ProcessError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Start { source } => {
                write!(formatter, "Could not start the child process: {source}")
            }
            Self::Wait { source } => write!(
                formatter,
                "The system could not say whether the child process still ran: {source}"
            ),
            Self::Read { stream, source } => write!(
                formatter,
                "Could not read the child process's {}: {source}",
                stream_name(*stream)
            ),
            Self::TimedOut { timeout } => {
                write!(formatter, "The child process ran longer than {timeout:?}")
            }
            Self::OutputLimitExceeded { stream, limit } => write!(
                formatter,
                "The child process wrote more than {limit} bytes to its {}",
                stream_name(*stream)
            ),
            Self::Cancelled => formatter.write_str("The child process was cancelled"),
            Self::Lost => formatter
                .write_str("Something else collected the child process, so its result is lost"),
            Self::CleanupIncomplete { left, .. } => formatter.write_str(match left {
                ProcessesLeft::Child => "The child process could not be ended",
                ProcessesLeft::Descendants => {
                    "The child process ended, but something it started still runs"
                }
                ProcessesLeft::Unknown => {
                    "The system could not say whether the child process and what it started are gone"
                }
            }),
            Self::NoRuntime => {
                formatter.write_str("An async child process needs a running tokio runtime")
            }
        }
    }
}

impl Error for ProcessError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Start { source } | Self::Wait { source } | Self::Read { source, .. } => {
                Some(source)
            }
            Self::CleanupIncomplete { run, .. } => match run.as_deref() {
                Some(Err(error)) => Some(error),
                _ => None,
            },
            _ => None,
        }
    }
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-tasks --all-features`

Expected: PASS, 106 tests in the crate, 6 in `private_text`, 4 in `send_sync`, 4
in `settings`, 10 in the docs.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-tasks
git commit -m "feat(tasks): describe how a child is run and what it came to"
```

### Task 3: When a run is over, and what is kept of its output

**Files:**

- Create: `src/process/decision.rs`, `src/process/capture.rs`
- Change: `src/process/mod.rs`

- [ ] **Step 1: Write the failing tests**

Nothing here looks at a process, a thread or a clock, so every combination is a
row in a table.

In `crates/avandar-tui-tasks/src/process/mod.rs`, before:

```rust
mod error;
```

add:

```rust
mod capture;
mod decision;
```

Create `crates/avandar-tui-tasks/src/process/decision.rs`:

```rust
//! What a run does next, decided from what is known about it and the time.
//!
//! Nothing here looks at a process, a thread or a clock.

#[cfg(test)]
mod tests {
    use super::*;

    const TIMEOUT: Duration = Duration::from_secs(60);
    const GRACE: Duration = Duration::from_secs(2);
    const BUDGET: Duration = Duration::from_secs(1);
    const ALMOST_TIMEOUT: Duration = Duration::from_millis(59_999);
    const ALMOST_GRACE: Duration = Duration::from_millis(1_999);
    const ALMOST_BUDGET: Duration = Duration::from_millis(999);
    const ALMOST_DRAIN_TIME: Duration = Duration::from_millis(999);

    const ALIVE: Known = Known {
        child: ChildState::Alive,
        are_streams_open: true,
        trouble: None,
        cleanup: Cleanup::Left(ProcessesLeft::Child),
    };
    const UNKNOWN: Known = Known {
        child: ChildState::Unknown,
        cleanup: Cleanup::Left(ProcessesLeft::Unknown),
        ..ALIVE
    };
    const LOST: Known = Known {
        child: ChildState::Lost,
        ..ALIVE
    };
    const TOO_MUCH: Outcome = Outcome::LimitExceeded(ProcessStream::Stdout);

    /// A normal end, as an outcome and as what is known of the child.
    fn ended() -> (Outcome, ChildState) {
        let status = ExitStatus::default();
        (Outcome::Ended(status), ChildState::Ended(status))
    }

    /// The child ended, and something it started holds a stream.
    fn held() -> Known {
        Known {
            child: ended().1,
            cleanup: Cleanup::Left(ProcessesLeft::Descendants),
            ..ALIVE
        }
    }

    /// The child ended and so did its streams.
    fn done() -> Known {
        Known {
            are_streams_open: false,
            ..held()
        }
    }

    /// Everything is gone and collected.
    fn gone() -> Known {
        Known {
            cleanup: Cleanup::Gone,
            ..done()
        }
    }

    fn start() -> (Decision, Instant) {
        let now = Instant::now();
        let settings = ProcessSettings {
            timeout: Some(TIMEOUT),
            stream_grace: GRACE,
            cleanup_budget: BUDGET,
            ..ProcessSettings::default()
        };
        (Decision::new(&settings, now), now)
    }

    /// A run that comes to `outcome` right after its start and is being
    /// ended.
    fn start_ending(outcome: Outcome) -> (Decision, Instant) {
        let (mut decision, now) = start();
        decision.stage = Stage::Ending {
            outcome,
            budget: Deadline::after(now, BUDGET),
        };
        (decision, now)
    }

    #[test]
    fn what_is_known_decides_when_a_run_is_over() {
        let trouble = Known {
            trouble: Some(TOO_MUCH),
            ..ALIVE
        };
        let ended = ended().0;
        // What is known all the time, how long, and what the run came to.
        for (known, duration, expected) in [
            (ALIVE, ALMOST_TIMEOUT, None),
            (ALIVE, TIMEOUT, Some(Outcome::TimedOut(TIMEOUT))),
            (UNKNOWN, ALMOST_BUDGET, None),
            (UNKNOWN, BUDGET, Some(Outcome::NoAnswer)),
            (held(), ALMOST_GRACE, None),
            (held(), GRACE, Some(ended)),
            (done(), Duration::ZERO, Some(ended)),
            (trouble, Duration::ZERO, Some(TOO_MUCH)),
        ] {
            let (mut decision, now) = start();
            let _ = decision.advance(known, now);
            let step = decision.advance(known, now + duration);

            let outcome = match decision.stage {
                Stage::Ending { outcome, .. } => Some(outcome),
                _ => None,
            };
            assert_eq!(outcome, expected, "{known:?} for {duration:?}");
            let order = expected.map_or(Order::Watch, |_| Order::End);
            assert_eq!(decision.order(), order);
            let is_unknown = known.child == ChildState::Unknown;
            assert_eq!(step == Step::Unknown, is_unknown);
            assert_eq!(step == Step::Running, !is_unknown);
        }
    }

    #[test]
    fn of_two_reasons_the_more_telling_one_counts() {
        let late = TIMEOUT + GRACE;
        let trouble = Some(TOO_MUCH);
        for (known, expected) in [
            (Known { trouble, ..done() }, TOO_MUCH),
            (done(), ended().0),
            (UNKNOWN, Outcome::TimedOut(TIMEOUT)),
        ] {
            let (mut decision, now) = start();
            let _ = decision.advance(known, now + late);
            let step = decision.advance(gone(), now + late);

            assert_eq!(step, Step::Finished(expected), "{known:?}");
        }
    }

    #[test]
    fn the_grace_begins_at_the_childs_end() {
        let (mut decision, now) = start();
        let _ = decision.advance(ALIVE, now + GRACE);
        assert_eq!(decision.next_deadline(), Some(now + TIMEOUT));

        let _ = decision.advance(held(), now + GRACE);

        assert_eq!(decision.next_deadline(), Some(now + GRACE + GRACE));
        let _ = decision.advance(held(), now + GRACE + GRACE);
        assert_eq!(decision.order(), Order::End);
    }

    #[test]
    fn a_clear_answer_in_between_starts_the_wait_for_one_again() {
        let (mut decision, now) = start();
        let _ = decision.advance(UNKNOWN, now);
        assert_eq!(decision.next_deadline(), Some(now + BUDGET));
        let _ = decision.advance(ALIVE, now + ALMOST_BUDGET);
        assert_eq!(decision.next_deadline(), Some(now + TIMEOUT));

        let _ = decision.advance(UNKNOWN, now + BUDGET);

        assert_eq!(decision.order(), Order::Watch);
        assert_eq!(decision.next_deadline(), Some(now + BUDGET + BUDGET));
    }

    #[test]
    fn a_run_is_finished_once_and_only_on_evidence() {
        for outcome in [ended().0, Outcome::Cancelled, Outcome::TimedOut(TIMEOUT)] {
            let (mut decision, now) = start_ending(outcome);
            assert_eq!(decision.advance(done(), now), Step::Running);

            assert_eq!(decision.advance(gone(), now), Step::Finished(outcome));
            assert_eq!(decision.advance(gone(), now), Step::Settled);
            assert_eq!(decision.next_deadline(), None);
        }
    }

    #[test]
    fn evidence_counts_even_when_the_budget_is_over() {
        let (mut decision, now) = start_ending(ended().0);

        let step = decision.advance(gone(), now + BUDGET);

        assert_eq!(step, Step::Finished(ended().0));
    }

    #[test]
    fn a_stream_held_by_something_that_left_gets_one_more_second() {
        let left_open = Known {
            are_streams_open: true,
            ..gone()
        };
        let (mut decision, now) = start_ending(ended().0);
        assert_eq!(decision.advance(left_open, now), Step::Running);
        assert_eq!(decision.next_deadline(), Some(now + DRAIN_TIME));
        let step = decision.advance(left_open, now + ALMOST_DRAIN_TIME);
        assert_eq!(step, Step::Running);

        let step = decision.advance(left_open, now + DRAIN_TIME);

        assert_eq!(step, Step::Finished(ended().0));
    }

    #[test]
    fn trouble_and_a_kill_replace_a_normal_end_and_nothing_else() {
        for (before, expected) in [
            (ended().0, TOO_MUCH),
            (Outcome::Cancelled, Outcome::Cancelled),
            (Outcome::NoAnswer, Outcome::NoAnswer),
        ] {
            let (mut decision, now) = start_ending(before);
            let trouble = Some(TOO_MUCH);
            let _ = decision.advance(Known { trouble, ..done() }, now);
            decision.kill(now);

            assert_eq!(decision.advance(gone(), now), Step::Finished(expected));
        }
        let (mut decision, now) = start_ending(ended().0);
        decision.kill(now);
        let step = decision.advance(gone(), now);
        assert_eq!(step, Step::Finished(Outcome::Cancelled));
    }

    #[test]
    fn a_kill_starts_the_budget_once() {
        let (mut decision, now) = start();
        decision.kill(now);
        assert_eq!(decision.order(), Order::End);

        decision.kill(now + ALMOST_BUDGET);

        assert_eq!(decision.next_deadline(), Some(now + BUDGET));
        let step = decision.advance(ALIVE, now + BUDGET);
        let expected = Step::Incomplete(ProcessesLeft::Child, Some(Outcome::Cancelled));
        assert_eq!(step, expected);
    }

    #[test]
    fn a_spent_budget_is_an_error_until_there_is_evidence() {
        for (known, left) in [
            (ALIVE, ProcessesLeft::Child),
            (UNKNOWN, ProcessesLeft::Unknown),
            (done(), ProcessesLeft::Descendants),
        ] {
            let (mut decision, now) = start_ending(ended().0);
            let step = decision.advance(known, now + BUDGET);
            assert_eq!(step, Step::Incomplete(left, Some(ended().0)));

            let later = now + BUDGET + BUDGET;
            assert_eq!(decision.advance(known, later), Step::CleanupPending);
            assert_eq!(decision.order(), Order::EndSlowly);
            assert_eq!(decision.next_deadline(), None);
            assert_eq!(decision.advance(gone(), later), Step::Settled);
        }
    }

    #[test]
    fn another_kill_tries_again_with_a_whole_budget() {
        let (mut decision, now) = start_ending(Outcome::Cancelled);
        let _ = decision.advance(done(), now + BUDGET);
        let later = now + TIMEOUT;

        decision.kill(later);

        assert_eq!(decision.order(), Order::End);
        assert_eq!(decision.next_deadline(), Some(later + BUDGET));
        let step = decision.advance(done(), later + ALMOST_BUDGET);
        assert_eq!(step, Step::CleanupPending);
        let step = decision.advance(done(), later + BUDGET);
        assert_eq!(step, Step::Incomplete(ProcessesLeft::Descendants, None));
        assert_eq!(
            decision.advance(done(), later + BUDGET),
            Step::CleanupPending
        );
        assert_eq!(decision.order(), Order::EndSlowly);
    }

    #[test]
    fn a_lost_child_ends_every_stage_at_once() {
        let (watching, now) = start();
        let (ending, _) = start_ending(ended().0);
        let (mut incomplete, _) = start_ending(ended().0);
        let _ = incomplete.advance(done(), now + TIMEOUT);
        for mut decision in [watching, ending, incomplete] {
            assert_eq!(decision.advance(LOST, now), Step::Lost);
            assert_eq!(decision.advance(LOST, now), Step::Settled);
            decision.kill(now);
            assert_eq!(decision.order(), Order::EndSlowly);
            assert_eq!(decision.next_deadline(), None);
        }
    }

    #[test]
    fn a_time_the_clock_cannot_say_never_comes() {
        let now = Instant::now();
        let settings = ProcessSettings {
            timeout: Some(Duration::MAX),
            ..ProcessSettings::default()
        };
        let mut decision = Decision::new(&settings, now);

        assert_eq!(decision.advance(ALIVE, now + TIMEOUT), Step::Running);
        assert_eq!(decision.order(), Order::Watch);
        assert_eq!(decision.next_deadline(), None);
    }
}
```

Create `crates/avandar-tui-tasks/src/process/capture.rs`:

```rust
//! What is kept of a stream: its first bytes, or its lines.

#[cfg(test)]
mod tests {
    use super::*;

    /// The lines of `text`, read in chunks of `chunk_length` bytes.
    fn split(text: &[u8], chunk_length: usize, limit: usize) -> Vec<String> {
        let mut splitter = LineSplitter::new(limit);
        let mut lines: Vec<_> = text
            .chunks(chunk_length)
            .flat_map(|chunk| splitter.push(chunk))
            .collect();
        lines.extend(splitter.finish());
        lines
    }

    #[test]
    fn the_first_bytes_are_kept_up_to_the_limit() {
        for (chunks, kept, is_truncated) in [
            (&["abc"][..], "abc", false),
            (&["ab", "cd"], "abcd", false),
            (&["abcde"], "abcd", true),
            (&["abcd", "e"], "abcd", true),
            (&["abc", "def", "ghi"], "abcd", true),
        ] {
            let mut capture = Capture::new(4);
            for chunk in chunks {
                capture.push(chunk.as_bytes());
            }

            assert_eq!(capture.is_truncated(), is_truncated, "{chunks:?}");
            assert_eq!(capture.into_bytes(), kept.as_bytes());
        }
    }

    #[test]
    fn lines_do_not_depend_on_where_chunks_end() {
        let text = "one\r\n\ntwo ü\nthree".as_bytes();
        for chunk_length in 1..=text.len() {
            let lines = split(text, chunk_length, 100);

            assert_eq!(lines, ["one", "", "two ü", "three"], "{chunk_length}");
        }
    }

    #[test]
    fn a_final_line_ending_starts_no_line() {
        assert_eq!(split(b"one\n", 100, 100), ["one"]);
        assert_eq!(split(b"one\n\n", 100, 100), ["one", ""]);
        assert_eq!(split(b"", 100, 100), [""; 0]);
    }

    #[test]
    fn the_rest_of_a_long_line_is_dropped() {
        for chunk_length in 1..=8 {
            assert_eq!(split(b"abcdef\r\ngh\n", chunk_length, 4), ["abcd", "gh"]);
            assert_eq!(split(b"abcdef", chunk_length, 4), ["abcd"]);
            assert_eq!(split(b"abc\r\ngh", chunk_length, 4), ["abc", "gh"]);
        }
        assert_eq!(split(b"ab\ncd", 100, 0), ["", ""]);
    }

    #[test]
    fn only_the_carriage_return_before_the_line_ending_is_dropped() {
        assert_eq!(split(b"10%\r20%\r\r\n", 100, 100), ["10%\r20%\r"]);
        assert_eq!(split(b"abc\rdef\n", 100, 4), ["abc\r"]);
    }

    #[test]
    fn bytes_that_are_not_text_are_replaced() {
        assert_eq!(split(b"a\xffb\n", 1, 100), ["a\u{fffd}b"]);
    }
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-tasks --all-features`

Expected: FAIL, does not compile: "use of undeclared type `Capture`" and "cannot
find type `Decision` in this scope" are among the errors.

- [ ] **Step 3: Write both modules**

Of two reasons for an end the more telling one counts: a stream that failed or
passed its limit, then the child's own end, then the timeout, then a system that
says nothing. A budget that runs is never started again by a second `kill`.

In `crates/avandar-tui-tasks/src/process/decision.rs`, after:

```rust
//! Nothing here looks at a process, a thread or a clock.
```

add:

```rust

use std::{
    process::ExitStatus,
    time::{Duration, Instant},
};

use super::{error::ProcessesLeft, output::ProcessStream, settings::ProcessSettings};

/// How long a stream that nothing attached holds is still read.
const DRAIN_TIME: Duration = Duration::from_secs(1);

/// What the last look at the child said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChildState {
    Alive,
    /// It ended and is still ours.
    Ended(ExitStatus),
    /// The system gave no clear answer.
    Unknown,
    /// Something else collected it.
    Lost,
}

/// Whether anything of the run is left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cleanup {
    /// This, by the last look.
    Left(ProcessesLeft),
    /// Nothing, on evidence, and the child is collected.
    Gone,
}

/// What ended the run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The child itself, with this status.
    Ended(ExitStatus),
    Cancelled,
    ReadFailed(ProcessStream),
    LimitExceeded(ProcessStream),
    /// It took longer than this.
    TimedOut(Duration),
    /// The system said nothing clear for a whole cleanup budget.
    NoAnswer,
}

/// What is known about a run at one moment.
#[derive(Debug, Clone, Copy)]
pub struct Known {
    pub child: ChildState,
    pub are_streams_open: bool,
    /// What went wrong with a stream.
    pub trouble: Option<Outcome>,
    pub cleanup: Cleanup,
}

/// What the keeper has to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// Look at the child, and leave it alone.
    Watch,
    /// End everything attached, and prove it.
    End,
    /// The same, less and less often.
    EndSlowly,
}

/// How the run stands after a look at it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Running,
    Unknown,
    /// Nothing attached is left, and this is what the run came to.
    Finished(Outcome),
    Lost,
    /// A cleanup budget ended without evidence. The outcome is there the first
    /// time.
    Incomplete(ProcessesLeft, Option<Outcome>),
    CleanupPending,
    Settled,
}

#[derive(Debug, Clone, Copy)]
enum Stage {
    /// The child runs, or a stream is open after its end.
    Watching {
        grace: Option<Deadline>,
        no_answer: Option<Deadline>,
    },
    /// The run is over, and what is attached is being ended.
    Ending {
        outcome: Outcome,
        budget: Deadline,
    },
    /// Nothing attached is left. A stream that is open is held by something
    /// that left the group.
    Draining {
        outcome: Outcome,
        end: Deadline,
    },
    /// The run's outcome was returned with an incomplete cleanup.
    Incomplete {
        retry: Option<Deadline>,
    },
    Settled,
}

/// A moment that never comes when the clock cannot say it.
#[derive(Debug, Clone, Copy)]
struct Deadline(Option<Instant>);

impl Deadline {
    fn after(now: Instant, duration: Duration) -> Self {
        Self(now.checked_add(duration))
    }

    fn has_passed(self, now: Instant) -> bool {
        self.0.is_some_and(|deadline| deadline <= now)
    }
}

/// Where one run stands.
#[derive(Debug)]
pub struct Decision {
    /// The time the run has, and when that is over.
    timeout: Option<(Duration, Deadline)>,
    stream_grace: Duration,
    cleanup_budget: Duration,
    stage: Stage,
}

impl Decision {
    /// A run that starts at `now`.
    pub fn new(settings: &ProcessSettings, now: Instant) -> Self {
        Self {
            timeout: settings
                .timeout
                .map(|timeout| (timeout, Deadline::after(now, timeout))),
            stream_grace: settings.stream_grace,
            cleanup_budget: settings.cleanup_budget,
            stage: Stage::Watching {
                grace: None,
                no_answer: None,
            },
        }
    }

    /// Takes in what is known at `now`.
    pub fn advance(&mut self, known: Known, now: Instant) -> Step {
        if matches!(self.stage, Stage::Settled) {
            return Step::Settled;
        }
        if known.child == ChildState::Lost {
            self.stage = Stage::Settled;
            return Step::Lost;
        }
        self.watch(known, now);
        self.notice_trouble(known);
        self.end(known, now)
    }

    /// The app wants the run to end.
    pub fn kill(&mut self, now: Instant) {
        let budget = Deadline::after(now, self.cleanup_budget);
        match &mut self.stage {
            Stage::Watching { .. } => {
                self.stage = Stage::Ending {
                    outcome: Outcome::Cancelled,
                    budget,
                };
            }
            Stage::Ending { outcome, .. } | Stage::Draining { outcome, .. } => {
                replace_a_normal_end(outcome, Outcome::Cancelled);
            }
            Stage::Incomplete { retry } => {
                retry.get_or_insert(budget);
            }
            Stage::Settled => {}
        }
    }

    pub const fn order(&self) -> Order {
        match self.stage {
            Stage::Watching { .. } => Order::Watch,
            Stage::Ending { .. } | Stage::Incomplete { retry: Some(_) } => Order::End,
            Stage::Draining { .. } | Stage::Incomplete { retry: None } | Stage::Settled => {
                Order::EndSlowly
            }
        }
    }

    /// The nearest moment at which time alone changes something.
    pub fn next_deadline(&self) -> Option<Instant> {
        let deadlines = match self.stage {
            Stage::Watching { grace, no_answer } => {
                [self.timeout.map(|(_, deadline)| deadline), grace, no_answer]
            }
            Stage::Ending { budget, .. } => [Some(budget), None, None],
            Stage::Draining { end, .. } => [Some(end), None, None],
            Stage::Incomplete { retry } => [retry, None, None],
            Stage::Settled => [None; 3],
        };
        deadlines
            .into_iter()
            .flatten()
            .filter_map(|deadline| deadline.0)
            .min()
    }

    /// Decides whether the run is over, while it is not.
    fn watch(&mut self, known: Known, now: Instant) {
        let Stage::Watching { grace, no_answer } = &mut self.stage else {
            return;
        };
        if known.child == ChildState::Unknown {
            no_answer.get_or_insert_with(|| Deadline::after(now, self.cleanup_budget));
        } else {
            *no_answer = None;
        }
        let ended = match known.child {
            ChildState::Ended(status) => {
                let grace = grace.get_or_insert_with(|| Deadline::after(now, self.stream_grace));
                let is_over = !known.are_streams_open || grace.has_passed(now);
                is_over.then_some(Outcome::Ended(status))
            }
            _ => None,
        };
        let timed_out = self
            .timeout
            .filter(|(_, deadline)| deadline.has_passed(now))
            .map(|(timeout, _)| Outcome::TimedOut(timeout));
        let gave_no_answer = no_answer
            .filter(|deadline| deadline.has_passed(now))
            .map(|_| Outcome::NoAnswer);
        let outcome = known.trouble.or(ended).or(timed_out).or(gave_no_answer);
        if let Some(outcome) = outcome {
            self.stage = Stage::Ending {
                outcome,
                budget: Deadline::after(now, self.cleanup_budget),
            };
        }
    }

    /// A stream can fail or pass its limit after the child ended normally.
    const fn notice_trouble(&mut self, known: Known) {
        if let (Stage::Ending { outcome, .. } | Stage::Draining { outcome, .. }, Some(trouble)) =
            (&mut self.stage, known.trouble)
        {
            replace_a_normal_end(outcome, trouble);
        }
    }

    /// Follows the cleanup to its end, once the run is over.
    fn end(&mut self, known: Known, now: Instant) -> Step {
        if let (Stage::Ending { outcome, .. }, Cleanup::Gone) = (self.stage, known.cleanup) {
            self.stage = Stage::Draining {
                outcome,
                end: Deadline::after(now, DRAIN_TIME),
            };
        }
        match (self.stage, known.cleanup) {
            (Stage::Draining { outcome, end }, _)
                if !known.are_streams_open || end.has_passed(now) =>
            {
                self.stage = Stage::Settled;
                Step::Finished(outcome)
            }
            (Stage::Ending { outcome, budget }, Cleanup::Left(left)) if budget.has_passed(now) => {
                self.stage = Stage::Incomplete { retry: None };
                Step::Incomplete(left, Some(outcome))
            }
            (Stage::Incomplete { .. }, Cleanup::Gone) => {
                self.stage = Stage::Settled;
                Step::Settled
            }
            (Stage::Incomplete { retry: Some(retry) }, Cleanup::Left(left))
                if retry.has_passed(now) =>
            {
                self.stage = Stage::Incomplete { retry: None };
                Step::Incomplete(left, None)
            }
            (Stage::Incomplete { .. }, _) => Step::CleanupPending,
            _ if known.child == ChildState::Unknown => Step::Unknown,
            _ => Step::Running,
        }
    }
}

/// What went wrong counts more than a child that ended by itself. Of two
/// things that went wrong the first counts.
const fn replace_a_normal_end(outcome: &mut Outcome, other: Outcome) {
    if matches!(outcome, Outcome::Ended(_)) {
        *outcome = other;
    }
}
```

In `crates/avandar-tui-tasks/src/process/capture.rs`, after:

```rust
//! What is kept of a stream: its first bytes, or its lines.
```

add:

```rust

/// The first bytes of a stream, up to a limit.
#[derive(Default)]
pub struct Capture {
    bytes: Vec<u8>,
    limit: usize,
    is_truncated: bool,
}

impl Capture {
    pub const fn new(limit: usize) -> Self {
        Self {
            bytes: Vec::new(),
            limit,
            is_truncated: false,
        }
    }

    /// Keeps what fits of `chunk`.
    pub fn push(&mut self, chunk: &[u8]) {
        let kept = chunk.len().min(self.limit - self.bytes.len());
        self.bytes.extend_from_slice(&chunk[..kept]);
        self.is_truncated |= kept < chunk.len();
    }

    /// Whether anything was dropped.
    pub const fn is_truncated(&self) -> bool {
        self.is_truncated
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }
}

/// Splits a stream into lines, wherever its chunks happen to end.
pub struct LineSplitter {
    line: Vec<u8>,
    limit: usize,
    /// Whether the line in progress is longer than the limit.
    is_cut: bool,
}

impl LineSplitter {
    pub const fn new(limit: usize) -> Self {
        Self {
            line: Vec::new(),
            limit,
            is_cut: false,
        }
    }

    /// The lines that end in `chunk`.
    pub fn push(&mut self, chunk: &[u8]) -> Vec<String> {
        let mut lines = Vec::new();
        let mut parts = chunk.split(|byte| *byte == b'\n');
        // What stands behind the last line ending starts the next line.
        let start_of_next = parts.next_back().unwrap_or_default();
        for part in parts {
            self.extend(part);
            lines.push(self.take_line());
        }
        self.extend(start_of_next);
        lines
    }

    /// The last line, when the stream ended without a line ending.
    pub fn finish(&mut self) -> Option<String> {
        let is_empty = self.line.is_empty() && !self.is_cut;
        (!is_empty).then(|| to_text(&std::mem::take(&mut self.line)))
    }

    fn extend(&mut self, part: &[u8]) {
        let kept = part.len().min(self.limit - self.line.len());
        self.line.extend_from_slice(&part[..kept]);
        self.is_cut |= kept < part.len();
    }

    fn take_line(&mut self) -> String {
        // In a line that was cut, the last byte is not the one before its end.
        if !self.is_cut && self.line.last() == Some(&b'\r') {
            self.line.pop();
        }
        self.is_cut = false;
        to_text(&std::mem::take(&mut self.line))
    }
}

fn to_text(line: &[u8]) -> String {
    String::from_utf8_lossy(line).into_owned()
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-tasks --all-features`

Expected: PASS, 125 tests in the crate and the others as before. The compiler
says that nothing uses the two modules yet.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-tasks
git commit -m "feat(tasks): decide when a run is over from what is known"
```

### Task 4: The keeper

**Files:**

- Create: `src/process/board.rs`, `src/process/keeper.rs`,
  `src/process/fake.rs`
- Change: `src/process/mod.rs`

- [ ] **Step 1: Write the failing tests**

`FakeGroup` plays answers and writes down the calls, so a test can check their
order. `GatedGroup` stands in front of a real child and is for Task 5.

In `crates/avandar-tui-tasks/src/process/mod.rs`, before:

```rust
mod capture;
```

add:

```rust
mod board;
```

In `crates/avandar-tui-tasks/src/process/mod.rs`, replace:

```rust
#[allow(
    dead_code,
    reason = "only tests use it so far, and Windows never loses a child"
)]
mod group;
```

with:

```rust
mod fake;
mod group;
mod keeper;
```

Create `crates/avandar-tui-tasks/src/process/board.rs`:

```rust
//! What is known about a run, in one place.
//!
//! The keeper and the readers write here and the app reads, so nobody waits
//! for anybody longer than it takes to move a value. The order for the keeper
//! goes the other way.

#[cfg(test)]
mod tests {
    use super::*;

    fn create_board(num_lines_kept: usize) -> Board {
        let settings = ProcessSettings {
            stdout: StreamMode::Lines,
            stderr: StreamMode::Discard,
            num_lines_kept,
            ..ProcessSettings::default()
        };
        Board::new(&settings, 42)
    }

    fn write_lines(board: &Board, lines: &[&str]) {
        let lines = lines.iter().map(|line| (*line).to_owned()).collect();
        board.keep_lines(ProcessStream::Stdout, lines);
    }

    fn take_text(board: &Board) -> (Vec<String>, usize) {
        let (lines, num_dropped_lines) = board.take_lines();
        let text = lines.into_iter().map(|line| line.text).collect();
        (text, num_dropped_lines)
    }

    #[test]
    fn the_oldest_lines_are_dropped_and_counted() {
        let board = create_board(2);
        write_lines(&board, &["1", "2", "3"]);
        write_lines(&board, &["4"]);

        assert_eq!(take_text(&board), (vec!["3".into(), "4".into()], 2));
        assert_eq!(take_text(&board), (vec![], 0));
    }

    #[test]
    fn a_closed_board_keeps_the_lines_it_has_and_takes_no_more() {
        let board = create_board(10);
        write_lines(&board, &["before"]);

        board.close();
        write_lines(&board, &["after"]);

        assert_eq!(take_text(&board), (vec!["before".into()], 0));
    }

    #[test]
    fn the_same_answer_again_is_no_news() {
        let board = create_board(10);
        let num_news = board.num_news();

        board.record_look(Look::Alive);
        assert_eq!(board.num_news(), num_news);

        board.record_look(Look::Unknown(io::Error::other("first")));
        board.record_look(Look::Unknown(io::Error::other("second")));
        assert_eq!(board.num_news(), num_news + 1);
        assert_eq!(board.take_no_answer().to_string(), "second");
    }
}
```

Create `crates/avandar-tui-tasks/src/process/keeper.rs`:

```rust
//! The thread that owns the child, from its start until nothing attached to it
//! is left.
//!
//! It alone looks at the child, signals it and collects it, so the three never
//! overlap and no signal follows the collection. When the app has let go of
//! the run, the same thread goes on as the reaper.

#[cfg(test)]
mod tests {
    use std::{process::ExitStatus, sync::Arc, time::Instant};

    use super::*;
    use crate::process::{
        common::LONG,
        decision::Cleanup,
        fake::FakeGroup,
        settings::{ProcessSettings, StreamMode},
    };

    const ALIVE: ChildState = ChildState::Alive;
    const UNKNOWN: ChildState = ChildState::Unknown;
    const LOST: ChildState = ChildState::Lost;

    /// What the keeper does for a pass that has to signal, for the second
    /// clean look, and at the end.
    const SIGNAL: [&str; 3] = ["look", "end", "ask"];
    const LOOK_AGAIN: [&str; 2] = ["look", "ask"];
    const COLLECT: [&str; 1] = ["collect"];

    fn ended() -> ChildState {
        ChildState::Ended(ExitStatus::default())
    }

    fn create_board(order: Order) -> Board {
        let settings = ProcessSettings {
            stdout: StreamMode::Discard,
            stderr: StreamMode::Discard,
            ..ProcessSettings::default()
        };
        let board = Board::new(&settings, 42);
        board.give_order(order);
        board
    }

    /// Keeps `fake` with the order to end it, until the keeper is done.
    fn keep_to_the_end(fake: &FakeGroup) -> Board {
        let board = create_board(Order::End);
        keep(Box::new(fake.clone()), &board);
        board
    }

    #[test]
    fn a_signal_two_looks_and_the_collection_come_in_that_order() {
        let fake = FakeGroup::new(&[ended()], &[Left::Nobody]);

        let started = Instant::now();
        let board = keep_to_the_end(&fake);

        assert!(started.elapsed() >= SHORT_PAUSE);
        let calls = [&SIGNAL[..], &LOOK_AGAIN, &COLLECT].concat();
        assert_eq!(fake.calls(), calls);
        assert_eq!(board.known().cleanup, Cleanup::Gone);
        assert_eq!(board.child_id(), None);
    }

    #[test]
    fn one_clean_look_is_not_enough() {
        for in_between in [Left::Somebody, Left::Unclear] {
            let answers = [Left::Nobody, in_between, Left::Nobody];
            let fake = FakeGroup::new(&[ended()], &answers);

            keep_to_the_end(&fake);

            let calls = [&SIGNAL[..], &LOOK_AGAIN, &SIGNAL, &LOOK_AGAIN, &COLLECT];
            assert_eq!(fake.calls(), calls.concat());
        }
    }

    #[test]
    fn a_group_that_counts_its_processes_needs_one_look() {
        let fake = FakeGroup::new(&[ended()], &[Left::Nobody]);
        fake.need_one_look();

        keep_to_the_end(&fake);

        assert_eq!(fake.calls(), [&SIGNAL[..], &COLLECT].concat());
    }

    #[test]
    fn a_child_is_left_alone_until_the_run_is_over() {
        let fake = FakeGroup::new(&[ALIVE, ALIVE, UNKNOWN, ended()], &[Left::Nobody]);
        let board = Arc::new(create_board(Order::Watch));
        let keeper_board = Arc::clone(&board);
        let group = Box::new(fake.clone());
        let keeper = thread::spawn(move || keep(group, &keeper_board));

        let started = Instant::now();
        while board.known().child != ended() {
            assert!(started.elapsed() < LONG);
            board.wait_for_news(board.num_news(), WATCH_PAUSE);
        }
        assert_eq!(fake.calls(), ["look"]);

        board.give_order(Order::End);
        keeper.join().unwrap();
        assert_eq!(fake.calls().last(), Some(&"collect"));
    }

    #[test]
    fn a_child_nobody_can_say_anything_about_is_signaled_and_kept() {
        let fake = FakeGroup::new(&[UNKNOWN, UNKNOWN, ended()], &[Left::Nobody]);

        keep_to_the_end(&fake);

        let calls = [&["look", "end", "look", "end"], &SIGNAL[..], &LOOK_AGAIN];
        let calls = [&calls.concat()[..], &COLLECT].concat();
        assert_eq!(fake.calls(), calls);
    }

    #[test]
    fn a_lost_child_is_never_signaled_again() {
        for (looks, calls) in [
            (&[LOST][..], &["look"][..]),
            (&[ALIVE, LOST], &["look", "end", "look"]),
        ] {
            let fake = FakeGroup::new(looks, &[Left::Somebody]);

            let board = keep_to_the_end(&fake);

            assert_eq!(fake.calls(), calls);
            assert_eq!(board.known().child, LOST);
            assert_eq!(board.child_id(), None);
        }
    }

    #[test]
    fn a_child_that_is_lost_at_the_last_moment_is_not_a_clean_end() {
        let fake = FakeGroup::new(&[ended()], &[Left::Nobody]);
        fake.lose_before_the_collection();

        let board = keep_to_the_end(&fake);

        assert_eq!(board.known().child, LOST);
        assert_ne!(board.known().cleanup, Cleanup::Gone);
    }

    #[test]
    fn what_is_left_is_told_by_the_last_look() {
        for (child, group, expected) in [
            (ALIVE, Left::Nobody, Some(ProcessesLeft::Child)),
            (UNKNOWN, Left::Nobody, Some(ProcessesLeft::Unknown)),
            (ended(), Left::Somebody, Some(ProcessesLeft::Descendants)),
            (ended(), Left::Unclear, Some(ProcessesLeft::Unknown)),
            (ended(), Left::Nobody, None),
        ] {
            let mut fake = FakeGroup::new(&[child], &[group]);

            assert_eq!(find_left(child, &mut fake), expected);
        }
    }

    #[test]
    fn pauses_grow_to_a_second_once_nobody_waits() {
        let mut pause = SHORT_PAUSE;
        assert_eq!(next_pause(pause, Order::End), SHORT_PAUSE);
        for _ in 0..10 {
            pause = next_pause(pause, Order::EndSlowly);
        }

        assert_eq!(pause, LONG_PAUSE);
        assert_eq!(next_pause(pause, Order::End), SHORT_PAUSE);
    }
}
```

Create `crates/avandar-tui-tasks/src/process/fake.rs`:

```rust
//! Stand-ins for a child: one that plays answers, and a gate in front of a
//! real one.

use std::{
    collections::VecDeque,
    io,
    process::ExitStatus,
    sync::{Arc, Mutex},
};

use super::{
    common::LONG,
    decision::ChildState,
    group::{Group, Left, Look, Started},
};
use crate::cancel::Flag;

/// A child that plays answers and writes down what is asked of it. Clones
/// share the script.
#[derive(Clone)]
pub struct FakeGroup(Arc<Mutex<Script>>);

struct Script {
    looks: VecDeque<ChildState>,
    left: VecDeque<Left>,
    calls: Vec<&'static str>,
    /// Nobody is told who is left before this is open.
    gate: Option<Arc<Flag>>,
    is_ours: bool,
    num_looks_needed: u32,
}

/// Takes the next answer. The last one is given again and again.
fn play<T: Copy>(answers: &mut VecDeque<T>) -> T {
    if answers.len() > 1 {
        answers.pop_front().unwrap()
    } else {
        answers[0]
    }
}

impl FakeGroup {
    pub fn new(looks: &[ChildState], left: &[Left]) -> Self {
        Self(Arc::new(Mutex::new(Script {
            looks: looks.iter().copied().collect(),
            left: left.iter().copied().collect(),
            calls: Vec::new(),
            gate: None,
            is_ours: true,
            num_looks_needed: 2,
        })))
    }

    /// Answers like this from now on.
    pub fn answer(&self, look: ChildState, left: Left) {
        let mut script = self.0.lock().unwrap();
        script.looks = [look].into();
        script.left = [left].into();
    }

    /// Takes its time to say who is left: until `gate` is open.
    pub fn answer_late(&self, gate: &Arc<Flag>) {
        self.0.lock().unwrap().gate = Some(Arc::clone(gate));
    }

    /// Something else collects the child before the keeper does.
    pub fn lose_before_the_collection(&self) {
        self.0.lock().unwrap().is_ours = false;
    }

    pub fn need_one_look(&self) {
        self.0.lock().unwrap().num_looks_needed = 1;
    }

    /// What was asked so far. Looks that follow each other count as one.
    pub fn calls(&self) -> Vec<&'static str> {
        self.0.lock().unwrap().calls.clone()
    }

    /// A child without streams that this stands for.
    pub fn to_started(&self) -> Started {
        Started {
            group: Box::new(self.clone()),
            id: 42,
            stdin: None,
            stdout: None,
            stderr: None,
        }
    }
}

impl Group for FakeGroup {
    fn look(&mut self) -> Look {
        let mut script = self.0.lock().unwrap();
        if script.calls.last() != Some(&"look") {
            script.calls.push("look");
        }
        match play(&mut script.looks) {
            ChildState::Alive => Look::Alive,
            ChildState::Ended(status) => Look::Ended(status),
            ChildState::Unknown => Look::Unknown(io::Error::other("no clear answer")),
            ChildState::Lost => Look::Lost,
        }
    }

    fn end(&mut self) {
        self.0.lock().unwrap().calls.push("end");
    }

    fn who_is_left(&mut self) -> Left {
        let mut script = self.0.lock().unwrap();
        script.calls.push("ask");
        let gate = script.gate.clone();
        drop(script);
        if let Some(gate) = gate {
            assert!(gate.wait_timeout(LONG), "nobody opened the gate");
        }
        play(&mut self.0.lock().unwrap().left)
    }

    fn num_looks_needed(&self) -> u32 {
        self.0.lock().unwrap().num_looks_needed
    }

    fn collect(&mut self) -> Option<ExitStatus> {
        let mut script = self.0.lock().unwrap();
        script.calls.push("collect");
        script.is_ours.then(ExitStatus::default)
    }
}

/// A real child whose cleanup cannot be proved until the gate is open.
pub struct GatedGroup {
    pub group: Box<dyn Group>,
    pub is_open: Arc<Flag>,
}

impl Group for GatedGroup {
    fn look(&mut self) -> Look {
        self.group.look()
    }

    fn end(&mut self) {
        self.group.end();
    }

    fn who_is_left(&mut self) -> Left {
        if self.is_open.is_set() {
            self.group.who_is_left()
        } else {
            Left::Unclear
        }
    }

    fn num_looks_needed(&self) -> u32 {
        self.group.num_looks_needed()
    }

    fn collect(&mut self) -> Option<ExitStatus> {
        self.group.collect()
    }
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-tasks --all-features`

Expected: FAIL, does not compile: "cannot find type `Board` in this scope" is
among the errors.

- [ ] **Step 3: Write the board and the keeper**

Every pass begins with a look, so a signal never follows a child that was lost.
After one clean look the keeper waits 15 ms without listening for orders, because
the second look proves something only when time has passed.

In `crates/avandar-tui-tasks/src/process/board.rs`, after:

```rust
//! goes the other way.
```

add:

```rust

use std::{
    collections::VecDeque,
    io, mem,
    process::ExitStatus,
    sync::{Condvar, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use super::{
    capture::Capture,
    decision::{ChildState, Cleanup, Known, Order, Outcome},
    error::ProcessesLeft,
    group::Look,
    output::{ProcessLine, ProcessOutput, ProcessStream},
    settings::{OutputOverflow, ProcessSettings, StreamMode},
};

/// Shared by the threads of a run and its owner.
pub struct Board {
    state: Mutex<State>,
    has_news: Condvar,
    has_new_order: Condvar,
    is_overflow_a_failure: bool,
    num_lines_kept: usize,
}

struct State {
    order: Order,
    child: ChildState,
    /// Until the child is collected or lost.
    child_id: Option<u32>,
    /// What the system said when it last gave no clear answer.
    no_answer: Option<io::Error>,
    cleanup: Cleanup,
    stdout: Stream,
    stderr: Stream,
    lines: VecDeque<ProcessLine>,
    num_dropped_lines: usize,
    /// Whether lines that come now are for nobody.
    is_closed: bool,
    /// Counts what the threads have said.
    num_news: u64,
}

struct Stream {
    is_open: bool,
    capture: Capture,
    error: Option<io::Error>,
}

impl State {
    const fn stream(&mut self, stream: ProcessStream) -> &mut Stream {
        match stream {
            ProcessStream::Stdout => &mut self.stdout,
            ProcessStream::Stderr => &mut self.stderr,
        }
    }

    const fn are_streams_open(&self) -> bool {
        self.stdout.is_open || self.stderr.is_open
    }
}

/// The app's side.
impl Board {
    pub fn new(settings: &ProcessSettings, child_id: u32) -> Self {
        let create_stream = |mode| Stream {
            is_open: mode != StreamMode::Discard,
            capture: Capture::new(settings.output_limit),
            error: None,
        };
        Self {
            state: Mutex::new(State {
                order: Order::Watch,
                child: ChildState::Alive,
                child_id: Some(child_id),
                no_answer: None,
                cleanup: Cleanup::Left(ProcessesLeft::Unknown),
                stdout: create_stream(settings.stdout),
                stderr: create_stream(settings.stderr),
                lines: VecDeque::new(),
                num_dropped_lines: 0,
                is_closed: false,
                num_news: 0,
            }),
            has_news: Condvar::new(),
            has_new_order: Condvar::new(),
            is_overflow_a_failure: settings.overflow == OutputOverflow::Fail,
            num_lines_kept: settings.num_lines_kept,
        }
    }

    pub fn known(&self) -> Known {
        let state = self.lock();
        let trouble = [
            (ProcessStream::Stdout, &state.stdout),
            (ProcessStream::Stderr, &state.stderr),
        ]
        .into_iter()
        .find_map(|(name, stream)| {
            let is_too_much = self.is_overflow_a_failure && stream.capture.is_truncated();
            (stream.error.is_some().then_some(Outcome::ReadFailed(name)))
                .or_else(|| is_too_much.then_some(Outcome::LimitExceeded(name)))
        });
        Known {
            child: state.child,
            are_streams_open: state.are_streams_open(),
            trouble,
            cleanup: state.cleanup,
        }
    }

    pub fn child_id(&self) -> Option<u32> {
        self.lock().child_id
    }

    /// Tells the keeper what to do, and wakes it when that is new.
    pub fn give_order(&self, order: Order) {
        let mut state = self.lock();
        if state.order != order {
            state.order = order;
            drop(state);
            self.has_new_order.notify_all();
        }
    }

    /// The lines that wait, and how many were dropped.
    pub fn take_lines(&self) -> (Vec<ProcessLine>, usize) {
        let mut state = self.lock();
        let lines = mem::take(&mut state.lines);
        let num_dropped_lines = mem::take(&mut state.num_dropped_lines);
        drop(state);
        (lines.into(), num_dropped_lines)
    }

    /// Drops the lines that come from now on.
    pub fn close(&self) {
        self.change(|state| state.is_closed = true);
    }

    /// What was captured, for a child that ended with `status`.
    pub fn take_output(&self, status: ExitStatus) -> ProcessOutput {
        let mut state = self.lock();
        let stdout = mem::take(&mut state.stdout.capture);
        let stderr = mem::take(&mut state.stderr.capture);
        ProcessOutput {
            status,
            is_stdout_truncated: stdout.is_truncated() || state.stdout.is_open,
            is_stderr_truncated: stderr.is_truncated() || state.stderr.is_open,
            has_stream_left_open: state.are_streams_open(),
            stdout: stdout.into_bytes(),
            stderr: stderr.into_bytes(),
        }
    }

    /// Why reading this stream failed.
    pub fn take_read_error(&self, stream: ProcessStream) -> io::Error {
        let error = self.lock().stream(stream).error.take();
        error.unwrap_or_else(|| io::ErrorKind::Other.into())
    }

    /// What the system said when it last gave no clear answer.
    pub fn take_no_answer(&self) -> io::Error {
        let error = self.lock().no_answer.take();
        error.unwrap_or_else(|| io::ErrorKind::Other.into())
    }

    pub fn num_news(&self) -> u64 {
        self.lock().num_news
    }

    /// Waits until there is more than `num_known` news, for at most `limit`.
    pub fn wait_for_news(&self, num_known: u64, limit: Duration) {
        drop(
            self.has_news
                .wait_timeout_while(self.lock(), limit, |state| state.num_news == num_known),
        );
    }

    /// Waits until nothing is left or the child is lost, for at most `limit`.
    pub fn wait_for_cleanup(&self, limit: Duration) {
        drop(
            self.has_news
                .wait_timeout_while(self.lock(), limit, |state| {
                    state.cleanup != Cleanup::Gone && state.child != ChildState::Lost
                }),
        );
    }
}

/// The keeper's side.
impl Board {
    pub fn order(&self) -> Order {
        self.lock().order
    }

    /// Waits until the order is another one, for at most `limit`.
    pub fn wait_for_new_order(&self, order: Order, limit: Duration) {
        drop(
            self.has_new_order
                .wait_timeout_while(self.lock(), limit, |state| state.order == order),
        );
    }

    pub fn record_look(&self, look: Look) -> ChildState {
        let (child, error) = match look {
            Look::Alive => (ChildState::Alive, None),
            Look::Ended(status) => (ChildState::Ended(status), None),
            Look::Unknown(error) => (ChildState::Unknown, Some(error)),
            Look::Lost => (ChildState::Lost, None),
        };
        if error.is_some() {
            self.lock().no_answer = error;
        }
        // The same answer again is no news.
        if self.lock().child != child {
            self.change(|state| {
                state.child = child;
                if child == ChildState::Lost {
                    state.child_id = None;
                }
            });
        }
        child
    }

    pub fn record_left(&self, left: ProcessesLeft) {
        self.change(|state| state.cleanup = Cleanup::Left(left));
    }

    /// Nothing is left, and the child is collected.
    pub fn record_gone(&self) {
        self.change(|state| {
            state.cleanup = Cleanup::Gone;
            state.child_id = None;
        });
    }
}

/// The readers' side.
impl Board {
    pub fn keep_bytes(&self, stream: ProcessStream, chunk: &[u8]) {
        self.change(|state| state.stream(stream).capture.push(chunk));
    }

    pub fn keep_lines(&self, stream: ProcessStream, lines: Vec<String>) {
        self.change(|state| {
            if state.is_closed {
                return;
            }
            let lines = lines.into_iter().map(|text| ProcessLine { stream, text });
            state.lines.extend(lines);
            let num_too_many = state.lines.len().saturating_sub(self.num_lines_kept);
            state.lines.drain(..num_too_many);
            state.num_dropped_lines += num_too_many;
        });
    }

    /// Nothing more comes from this stream, by itself or because of `error`.
    pub fn end_stream(&self, stream: ProcessStream, error: Option<io::Error>) {
        self.change(|state| {
            let stream = state.stream(stream);
            stream.is_open = false;
            stream.error = error;
        });
    }
}

impl Board {
    fn change(&self, change: impl FnOnce(&mut State)) {
        let mut state = self.lock();
        change(&mut state);
        state.num_news += 1;
        drop(state);
        self.has_news.notify_all();
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
```

In `crates/avandar-tui-tasks/src/process/keeper.rs`, after:

```rust
//! the run, the same thread goes on as the reaper.
```

add:

```rust

use std::{thread, time::Duration};

use super::{
    board::Board,
    decision::{ChildState, Order},
    error::ProcessesLeft,
    group::{Group, Left, Look},
};

/// Between two looks at a child that is left alone.
const WATCH_PAUSE: Duration = Duration::from_millis(25);

/// Between two attempts to end what is left, and between the two looks that
/// have to find nobody.
const SHORT_PAUSE: Duration = Duration::from_millis(15);

/// Between two attempts in the long run, when nobody waits for them.
const LONG_PAUSE: Duration = Duration::from_secs(1);

/// Follows the orders on `board` until nothing is left or the child is lost.
pub fn keep(mut group: Box<dyn Group>, board: &Board) {
    let mut num_clean_looks = 0;
    let mut pause = SHORT_PAUSE;
    loop {
        let child = board.record_look(group.look());
        let order = board.order();
        if child == ChildState::Lost {
            return;
        }
        if order == Order::Watch {
            board.wait_for_new_order(order, WATCH_PAUSE);
            continue;
        }
        if num_clean_looks == 0 {
            group.end();
        }
        if let Some(left) = find_left(child, &mut *group) {
            num_clean_looks = 0;
            board.record_left(left);
            pause = next_pause(pause, order);
            board.wait_for_new_order(order, pause);
            continue;
        }
        num_clean_looks += 1;
        if num_clean_looks >= group.num_looks_needed() {
            return collect(&mut *group, board);
        }
        thread::sleep(SHORT_PAUSE);
    }
}

/// Who is left after a signal, by the last look at the child and a new one at
/// its group.
fn find_left(child: ChildState, group: &mut dyn Group) -> Option<ProcessesLeft> {
    match child {
        ChildState::Alive => Some(ProcessesLeft::Child),
        ChildState::Unknown | ChildState::Lost => Some(ProcessesLeft::Unknown),
        ChildState::Ended(_) => match group.who_is_left() {
            Left::Nobody => None,
            Left::Somebody => Some(ProcessesLeft::Descendants),
            Left::Unclear => Some(ProcessesLeft::Unknown),
        },
    }
}

fn collect(group: &mut dyn Group, board: &Board) {
    if group.collect().is_some() {
        board.record_gone();
    } else {
        board.record_look(Look::Lost);
    }
}

/// Short while somebody waits, and longer each time once nobody does.
fn next_pause(pause: Duration, order: Order) -> Duration {
    if order == Order::EndSlowly {
        (pause * 2).min(LONG_PAUSE)
    } else {
        SHORT_PAUSE
    }
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-tasks --all-features`

Expected: PASS, 137 tests in the crate and the others as before.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-tasks
git commit -m "feat(tasks): let one thread own a child until it is proved gone"
```

### Task 5: `Process`

**Files:**

- Create: `src/process/streams.rs`, `src/process/tests.rs`,
  `tests/process_children.rs`
- Change: `src/lib.rs`, `src/process/mod.rs`, `tests/send_sync.rs`

- [ ] **Step 1: Write the failing tests**

The tests inside the crate start a `Process` with a fake child or with a gate in
front of a real one. Those outside it only use what an app can. Time is an
argument, so a timeout of an hour costs nothing.

In `crates/avandar-tui-tasks/src/lib.rs`, replace:

```rust
    OutputOverflow, ProcessError, ProcessInput, ProcessLine, ProcessOutput, ProcessReport,
```

with:

```rust
    OutputOverflow, Process, ProcessError, ProcessInput, ProcessLine, ProcessOutput, ProcessReport,
```

In `crates/avandar-tui-tasks/src/process/mod.rs`, after:

```rust
mod settings;
```

add:

```rust
mod streams;
```

In `crates/avandar-tui-tasks/src/process/mod.rs`, after:

```rust
pub use settings::{OutputOverflow, ProcessInput, ProcessSettings, StreamMode};
```

add:

```rust

#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-tasks/src/process/streams.rs`:

```rust
//! The threads that read what a child writes, and the one that writes what it
//! reads.
```

Create `crates/avandar-tui-tasks/src/process/tests.rs`:

```rust
//! What a run comes to when the system does not play along, and when real
//! processes cannot be proved gone at first.

use std::{process::ExitStatus, thread};

use super::*;
use crate::{
    cancel::Flag,
    process::{
        common::{Family, LONG, Listener, fixture},
        decision::{ChildState, Cleanup},
        fake::{FakeGroup, GatedGroup},
        group::Left,
    },
    worker::refusal,
};

const BUDGET: Duration = Duration::from_secs(1);

/// Settings without any stream.
fn silent() -> ProcessSettings {
    ProcessSettings {
        stdout: StreamMode::Discard,
        stderr: StreamMode::Discard,
        cleanup_budget: BUDGET,
        ..ProcessSettings::default()
    }
}

fn start_fake(fake: &FakeGroup, now: Instant) -> Process {
    Process::start(silent(), now, || Ok(fake.to_started())).unwrap()
}

fn ended() -> ChildState {
    ChildState::Ended(ExitStatus::default())
}

/// Polls at `now` until the status is one that `is_wanted`.
fn poll_until(
    process: &mut Process,
    now: Instant,
    is_wanted: impl Fn(&ProcessStatus) -> bool,
) -> ProcessStatus {
    let started = Instant::now();
    loop {
        let status = process.poll(now).status;
        if is_wanted(&status) {
            return status;
        }
        assert!(started.elapsed() < LONG, "still {status:?}");
        thread::yield_now();
    }
}

/// Waits until the keeper has said this about what is left.
fn wait_for_left(process: &Process, left: ProcessesLeft) {
    let started = Instant::now();
    while process.board.known().cleanup != Cleanup::Left(left) {
        assert!(started.elapsed() < LONG, "the keeper never said {left:?}");
        thread::yield_now();
    }
}

#[test]
fn a_run_without_a_clear_answer_ends_as_one_and_keeps_its_child() {
    let now = Instant::now();
    let fake = FakeGroup::new(&[ChildState::Unknown], &[Left::Nobody]);
    let mut process = start_fake(&fake, now);
    let _ = poll_until(&mut process, now, |status| {
        matches!(status, ProcessStatus::Unknown)
    });
    assert_eq!(process.next_deadline(), Some(now + BUDGET));

    let over = now + BUDGET;
    assert!(matches!(process.poll(over).status, ProcessStatus::Unknown));

    let status = process.poll(over + BUDGET).status;
    let ProcessStatus::Failed(ProcessError::CleanupIncomplete { left, run }) = status else {
        panic!("a cleanup without evidence is an error, not {status:?}");
    };
    assert_eq!(left, ProcessesLeft::Unknown);
    assert!(
        matches!(run.as_deref(), Some(Err(ProcessError::Wait { source }))
        if source.to_string() == "no clear answer")
    );
    assert_eq!(process.child_pid(), Some(42));

    fake.answer(ended(), Left::Nobody);
    let _ = poll_until(&mut process, over + BUDGET, |status| {
        matches!(status, ProcessStatus::Settled)
    });
    assert_eq!(process.child_pid(), None);
}

#[test]
fn a_lost_child_is_reported_once() {
    let now = Instant::now();
    let fake = FakeGroup::new(&[ChildState::Lost], &[Left::Nobody]);
    let mut process = start_fake(&fake, now);

    let status = poll_until(&mut process, now, |status| {
        !matches!(status, ProcessStatus::Running)
    });

    assert!(matches!(status, ProcessStatus::Failed(ProcessError::Lost)));
    assert_eq!(process.child_pid(), None);
    process.kill(now);
    assert!(matches!(process.poll(now).status, ProcessStatus::Settled));
    drop(process);
    assert_eq!(fake.calls(), ["look"]);
}

#[test]
fn a_survivor_is_an_error_until_another_kill_ends_it() {
    let now = Instant::now();
    let fake = FakeGroup::new(&[ended()], &[Left::Somebody]);
    let mut process = start_fake(&fake, now);
    process.kill(now);
    wait_for_left(&process, ProcessesLeft::Descendants);

    let status = process.poll(now + BUDGET).status;
    let ProcessStatus::Failed(ProcessError::CleanupIncomplete { left, run }) = status else {
        panic!("a survivor is an error, not {status:?}");
    };
    assert_eq!(left, ProcessesLeft::Descendants);
    assert!(matches!(run.as_deref(), Some(Err(ProcessError::Cancelled))));
    assert!(matches!(
        process.poll(now + BUDGET).status,
        ProcessStatus::CleanupPending
    ));

    let later = now + LONG;
    process.kill(later);
    assert_eq!(process.next_deadline(), Some(later + BUDGET));
    assert!(matches!(
        process.poll(later + BUDGET).status,
        ProcessStatus::Failed(ProcessError::CleanupIncomplete { run: None, .. })
    ));
    assert!(!fake.calls().contains(&"collect"));

    fake.answer(ended(), Left::Nobody);
    process.kill(later);
    let _ = poll_until(&mut process, later, |status| {
        matches!(status, ProcessStatus::Settled)
    });
    assert_eq!(fake.calls().last(), Some(&"collect"));
}

#[test]
fn a_drop_gives_up_and_the_reaper_goes_on() {
    let fake = FakeGroup::new(&[ended()], &[Left::Somebody]);
    let mut process = start_fake(&fake, Instant::now());
    process.cleanup_budget = Duration::from_millis(1);
    let board = Arc::clone(&process.board);

    drop(process);

    assert_ne!(board.known().cleanup, Cleanup::Gone);
    fake.answer(ended(), Left::Nobody);
    board.wait_for_cleanup(LONG);
    assert_eq!(board.known().cleanup, Cleanup::Gone);
}

#[test]
fn an_answer_counts_however_late_it_comes() {
    let fake = FakeGroup::new(&[ended()], &[Left::Nobody]);
    let gate = Arc::new(Flag::default());
    fake.answer_late(&gate);
    let mut process = start_fake(&fake, Instant::now());
    process.cleanup_budget = Duration::from_millis(1);
    let board = Arc::clone(&process.board);

    // Returns while the first answer is still to come.
    drop(process);

    assert_ne!(board.known().cleanup, Cleanup::Gone);
    gate.set();
    board.wait_for_cleanup(LONG);
    assert_eq!(board.known().cleanup, Cleanup::Gone);
    // That answer was the first of the two clean looks: nothing began again.
    let calls = ["look", "end", "ask", "look", "ask", "collect"];
    assert_eq!(fake.calls(), calls);
}

#[test]
fn a_thread_that_would_not_start_leaves_no_child() {
    for num_started in 0..4 {
        let mut script = vec![false; num_started];
        script.push(true);
        refusal::script(&script);
        let settings = ProcessSettings {
            stdin: ProcessInput::Bytes(Vec::new()),
            ..ProcessSettings::default()
        };

        let result = Process::start(settings, Instant::now(), || {
            panic!("{num_started} threads are not enough for a child")
        });

        assert!(result.is_err());
    }
}

/// Starts a child with a grandchild, behind a gate that hides the end of both.
/// What the child writes to its output is captured.
fn start_gated(cleanup_budget: Duration, now: Instant) -> (Process, Family, Arc<Flag>) {
    let settings = ProcessSettings {
        stderr: StreamMode::Discard,
        cleanup_budget,
        ..ProcessSettings::default()
    };
    let listener = Listener::new();
    let mut command = fixture(&["parent", &listener.address(), "quiet"]);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let gate = Arc::new(Flag::default());
    let is_open = Arc::clone(&gate);
    let process = Process::start(settings, now, || {
        let started = group::start(command)?;
        let group = Box::new(GatedGroup {
            group: started.group,
            is_open,
        });
        Ok(Started { group, ..started })
    });
    let process = process.unwrap();
    let family = Family::accept(&listener);
    (process, family, gate)
}

#[test]
fn a_cleanup_that_came_back_incomplete_succeeds_when_asked_again() {
    let now = Instant::now();
    let (mut process, mut family, gate) = start_gated(BUDGET, now);
    family.child.end_normally();
    // The run is over once the budget runs.
    let started = Instant::now();
    while process.next_deadline().is_none() || process.board.known().are_streams_open {
        let status = process.poll(now).status;
        assert!(matches!(status, ProcessStatus::Running));
        assert!(started.elapsed() < LONG, "the child never ended");
    }
    let _ = process.poll(now);
    family.wait_until_gone();

    let status = process.poll(now + BUDGET).status;
    let ProcessStatus::Failed(ProcessError::CleanupIncomplete { left, run }) = status else {
        panic!("a cleanup without evidence is an error, not {status:?}");
    };
    assert_eq!(left, ProcessesLeft::Unknown);
    let output = run.unwrap().unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"child\n");
    assert!(matches!(
        process.poll(now + BUDGET).status,
        ProcessStatus::CleanupPending
    ));

    gate.set();
    process.kill(now + BUDGET);
    let _ = poll_until(&mut process, now + BUDGET, |status| {
        matches!(status, ProcessStatus::Settled)
    });
    assert_eq!(process.child_pid(), None);
}

#[test]
fn a_drop_waits_for_the_evidence() {
    let (process, mut family, gate) = start_gated(LONG, Instant::now());
    gate.set();
    let board = Arc::clone(&process.board);

    drop(process);

    assert_eq!(board.known().cleanup, Cleanup::Gone);
    family.wait_until_gone();
}

#[test]
fn what_a_drop_could_not_prove_the_reaper_does() {
    let budget = Duration::from_millis(1);
    let (process, mut family, gate) = start_gated(budget, Instant::now());
    let board = Arc::clone(&process.board);

    drop(process);

    family.wait_until_gone();
    assert_ne!(board.known().cleanup, Cleanup::Gone);
    gate.set();
    board.wait_for_cleanup(LONG);
    assert_eq!(board.known().cleanup, Cleanup::Gone);
}
```

Create `crates/avandar-tui-tasks/tests/process_children.rs`:

```rust
//! Real children and grandchildren, through the public API.

#![cfg(feature = "process")]

mod common;

use std::{
    io::ErrorKind,
    process::Command,
    thread,
    time::{Duration, Instant},
};

use avandar_tui_tasks::{
    OutputOverflow, Process, ProcessError, ProcessInput, ProcessLine, ProcessOutput,
    ProcessSettings, ProcessStatus, ProcessStream, StreamMode,
};
#[cfg(unix)]
use common::can_start_as_another_user;
use common::{Family, LONG, Listener, fixture};

/// Settings whose waits a test only runs into when it has failed.
fn patient() -> ProcessSettings {
    let mut settings = ProcessSettings::default();
    settings.stream_grace = LONG;
    settings.cleanup_budget = LONG;
    settings
}

/// Polls until the run has a result. Adds the lines to `lines` and counts
/// what was dropped.
fn follow(
    process: &mut Process,
    lines: &mut Vec<ProcessLine>,
) -> (Result<ProcessOutput, ProcessError>, usize) {
    let mut num_dropped_lines = 0;
    loop {
        let report = process.poll(Instant::now());
        lines.extend(report.lines);
        num_dropped_lines += report.num_dropped_lines;
        match report.status {
            ProcessStatus::Finished(output) => return (Ok(output), num_dropped_lines),
            ProcessStatus::Failed(error) => return (Err(error), num_dropped_lines),
            ProcessStatus::Running | ProcessStatus::Unknown => thread::yield_now(),
            status => panic!("no result, but {status:?}"),
        }
    }
}

fn finish(process: &mut Process) -> Result<ProcessOutput, ProcessError> {
    follow(process, &mut Vec::new()).0
}

/// Runs the fixture with these arguments to its result.
fn run(arguments: &[&str], settings: ProcessSettings) -> Result<ProcessOutput, ProcessError> {
    let mut process = Process::spawn(fixture(arguments), settings, Instant::now())?;
    finish(&mut process)
}

/// Starts a child with a grandchild of this kind.
fn start_family(kind: &str, settings: ProcessSettings) -> (Process, Family) {
    let listener = Listener::new();
    let command = fixture(&["parent", &listener.address(), kind]);
    let process = Process::spawn(command, settings, Instant::now()).unwrap();
    let mut family = Family::accept(&listener);
    assert!(family.child.is_alive() && family.grandchild.is_alive());
    (process, family)
}

#[test]
fn a_finished_child_leaves_its_status_and_its_output() {
    let command = fixture(&["write", "to output", "to error"]);
    let mut process = Process::spawn(command, patient(), Instant::now()).unwrap();
    assert!(process.child_pid().is_some());

    let output = finish(&mut process).unwrap();

    assert!(output.status.success());
    assert_eq!(output.stdout, b"to output");
    assert_eq!(output.stderr, b"to error");
    assert!(!output.is_stdout_truncated && !output.is_stderr_truncated);
    assert!(!output.has_stream_left_open);
    assert_eq!(process.child_pid(), None);
    let status = process.poll(Instant::now()).status;
    assert!(matches!(status, ProcessStatus::Settled));
}

#[test]
fn a_failing_status_is_a_result() {
    let output = run(&["exit", "3"], patient()).unwrap();

    assert_eq!(output.status.code(), Some(3));
}

#[test]
fn a_program_that_does_not_exist_does_not_start() {
    let command = Command::new("avandar-tui-tasks-no-such-program");

    let error = Process::spawn(command, patient(), Instant::now()).unwrap_err();

    assert!(matches!(error, ProcessError::Start { source }
        if source.kind() == ErrorKind::NotFound));
}

#[test]
fn both_streams_are_read_past_their_limit() {
    let mut settings = patient();
    settings.output_limit = 1_000;

    let output = run(&["fill", "1000000"], settings).unwrap();

    assert!(output.status.success());
    assert_eq!(output.stdout, [b'o'; 1_000]);
    assert_eq!(output.stderr, [b'e'; 1_000]);
    assert!(output.is_stdout_truncated && output.is_stderr_truncated);
    assert!(!output.has_stream_left_open);
}

#[test]
fn output_past_the_limit_can_fail_the_run() {
    let mut settings = patient();
    settings.output_limit = 1_000;
    settings.stderr = StreamMode::Discard;
    settings.overflow = OutputOverflow::Fail;

    let exact = run(&["fill", "1000"], settings.clone()).unwrap();
    let error = run(&["fill", "1001"], settings).unwrap_err();

    assert_eq!(exact.stdout.len(), 1_000);
    assert!(matches!(
        error,
        ProcessError::OutputLimitExceeded {
            stream: ProcessStream::Stdout,
            limit: 1_000,
        }
    ));
}

#[test]
fn input_larger_than_a_pipe_arrives_whole() {
    let input: Vec<u8> = (0..=u8::MAX).cycle().take(300_000).collect();
    let mut settings = patient();
    settings.stdin = ProcessInput::Bytes(input.clone());
    settings.output_limit = input.len();

    let output = run(&["echo"], settings).unwrap();

    assert!(output.stdout == input && output.stderr == input);
    assert!(!output.is_stdout_truncated && !output.is_stderr_truncated);
}

#[test]
fn a_child_may_ignore_its_input() {
    let mut settings = patient();
    settings.stdin = ProcessInput::Bytes(vec![0; 1_000_000]);

    let output = run(&["exit", "0"], settings).unwrap();

    assert!(output.status.success());
}

#[test]
fn lines_of_both_streams_come_as_they_are_read() {
    let mut settings = patient();
    settings.stdout = StreamMode::Lines;
    settings.stderr = StreamMode::Lines;
    let command = fixture(&["write", "one\r\n\ntwo", "three\n"]);
    let mut process = Process::spawn(command, settings, Instant::now()).unwrap();

    let mut lines = Vec::new();
    let (output, num_dropped_lines) = follow(&mut process, &mut lines);

    let of = |stream| -> Vec<&str> {
        let lines = lines.iter().filter(|line| line.stream == stream);
        lines.map(|line| line.text.as_str()).collect()
    };
    assert_eq!(of(ProcessStream::Stdout), ["one", "", "two"]);
    assert_eq!(of(ProcessStream::Stderr), ["three"]);
    assert_eq!(num_dropped_lines, 0);
    assert_eq!(output.unwrap().stdout, b"");
}

#[test]
fn lines_nobody_has_room_for_are_counted() {
    let mut settings = patient();
    settings.stdout = StreamMode::Lines;
    settings.num_lines_kept = 0;
    let command = fixture(&["write", "1\n2\n3\n4\n5", ""]);
    let mut process = Process::spawn(command, settings, Instant::now()).unwrap();

    let mut lines = Vec::new();
    let (output, num_dropped_lines) = follow(&mut process, &mut lines);

    assert!(output.is_ok());
    assert_eq!((lines.len(), num_dropped_lines), (0, 5));
}

#[test]
fn a_normal_end_ends_what_the_child_started() {
    let (mut process, mut family) = start_family("quiet", patient());

    family.child.end_normally();
    let output = finish(&mut process).unwrap();

    assert!(output.status.success());
    assert_eq!(output.stdout, b"child\n");
    family.wait_until_gone();
}

#[test]
fn a_child_out_of_time_is_ended_with_what_it_started() {
    let timeout = Duration::from_secs(3_600);
    let mut settings = patient();
    settings.timeout = Some(timeout);
    let (mut process, mut family) = start_family("loud", settings);
    let deadline = process.next_deadline().unwrap();
    let almost = deadline.checked_sub(Duration::from_millis(1)).unwrap();
    assert!(matches!(
        process.poll(almost).status,
        ProcessStatus::Running
    ));
    assert_eq!(process.next_deadline(), Some(deadline));

    let _ = process.poll(deadline);
    let error = finish(&mut process).unwrap_err();

    assert!(matches!(error, ProcessError::TimedOut { timeout: time } if time == timeout));
    family.wait_until_gone();
}

#[test]
fn a_kill_ends_the_child_and_what_it_started() {
    let (mut process, mut family) = start_family("loud", patient());

    process.kill(Instant::now());
    let error = finish(&mut process).unwrap_err();

    assert!(matches!(error, ProcessError::Cancelled));
    assert_eq!(process.child_pid(), None);
    family.wait_until_gone();
}

#[test]
fn a_drop_ends_the_child_and_what_it_started() {
    let (process, mut family) = start_family("loud", patient());

    drop(process);

    family.wait_until_gone();
}

#[test]
fn a_stream_held_by_a_grandchild_is_read_until_the_grace_is_over() {
    let (mut process, mut family) = start_family("loud", patient());
    let now = Instant::now();
    family.child.end_normally();
    // The grace starts once the child's own end is seen.
    let deadline = loop {
        assert!(matches!(process.poll(now).status, ProcessStatus::Running));
        if let Some(deadline) = process.next_deadline() {
            break deadline;
        }
        assert!(now.elapsed() < LONG, "the child's end was not seen");
        thread::yield_now();
    };
    assert_eq!(deadline, now + LONG);
    family.grandchild.write_line();

    let _ = process.poll(deadline);
    let output = finish(&mut process).unwrap();

    assert!(output.status.success());
    assert_eq!(output.stdout, b"child\ngrandchild was told to write\n");
    assert!(!output.is_stdout_truncated && !output.has_stream_left_open);
    family.wait_until_gone();
}

/// Polls until the child is collected, which is once nothing attached to it is
/// left.
#[cfg(unix)]
fn wait_for_collection(process: &mut Process, now: Instant) {
    while process.child_pid().is_some() {
        assert!(matches!(process.poll(now).status, ProcessStatus::Running));
        assert!(now.elapsed() < LONG, "the child was not collected");
        thread::yield_now();
    }
}

#[cfg(unix)]
#[test]
fn a_child_that_something_else_collected_is_lost() {
    use rustix::process::{Pid, WaitOptions, waitpid};

    let (mut process, mut family) = start_family("quiet", patient());
    let child = Pid::from_raw(process.child_pid().unwrap().try_into().unwrap());
    family.child.end_normally();
    assert!(waitpid(child, WaitOptions::empty()).unwrap().is_some());

    let error = finish(&mut process).unwrap_err();

    assert!(matches!(error, ProcessError::Lost));
    assert_eq!(process.child_pid(), None);
    drop(process);
    assert!(family.grandchild.is_alive());
}

#[cfg(unix)]
#[test]
fn a_grandchild_that_left_the_group_is_not_ended() {
    let mut settings = patient();
    settings.stderr = StreamMode::Discard;
    let (mut process, mut family) = start_family("apart", settings);
    let now = Instant::now();
    process.kill(now);
    family.child.wait_until_closed();
    family.grandchild.write_line();

    // Nothing attached is left, and the stream is still open. It is given up
    // a second later.
    wait_for_collection(&mut process, now);
    assert!(matches!(process.poll(now).status, ProcessStatus::Running));
    let deadline = process.next_deadline().unwrap();
    assert_eq!(deadline, now + Duration::from_secs(1));
    let status = process.poll(deadline).status;

    assert!(matches!(
        status,
        ProcessStatus::Failed(ProcessError::Cancelled)
    ));
    assert!(family.grandchild.is_alive());
}

#[cfg(unix)]
#[test]
fn a_survivor_of_another_user_is_an_incomplete_cleanup() {
    use avandar_tui_tasks::ProcessesLeft;

    if !can_start_as_another_user() {
        return;
    }
    let mut settings = patient();
    settings.stdout = StreamMode::Discard;
    let (mut process, mut family) = start_family("other-user", settings);
    let mut now = Instant::now();
    let started = now;

    // Each time the whole budget is over at once. The first answers may come
    // from before the child itself was gone.
    loop {
        assert!(started.elapsed() < LONG, "the survivor was not noticed");
        process.kill(now);
        now += LONG;
        if let ProcessStatus::Failed(ProcessError::CleanupIncomplete { left, .. }) =
            process.poll(now).status
            && left == ProcessesLeft::Descendants
        {
            break;
        }
        thread::yield_now();
    }

    assert!(family.grandchild.is_alive());
    assert!(process.child_pid().is_some());
    family.grandchild.end_normally();
    while !matches!(process.poll(now).status, ProcessStatus::Settled) {
        assert!(started.elapsed() < LONG, "the end was not noticed");
        thread::yield_now();
    }
}
```

Append to `crates/avandar-tui-tasks/tests/send_sync.rs`:

```rust
#[cfg(feature = "process")]
#[test]
fn a_process_can_move_to_another_thread() {
    assert_send::<avandar_tui_tasks::Process>();
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-tasks --all-features`

Expected: FAIL, does not compile: "unresolved import `process::Process`" is the
first of the errors.

- [ ] **Step 3: Write the threads and `Process`**

Every thread is started before the child and waits for its work. When one would
not start, there is no child to leave behind.

`poll` reads what is known before it takes the lines. When it finds every stream
closed, the last lines are therefore in the same report.

Append to `crates/avandar-tui-tasks/src/process/streams.rs`:

```rust
use std::{
    io::{self, ErrorKind, Read, Write},
    sync::{Arc, mpsc},
};

use super::{
    board::Board,
    capture::LineSplitter,
    output::ProcessStream,
    settings::{ProcessSettings, StreamMode},
};
use crate::worker::Worker;

/// How much is read at once.
const CHUNK_LENGTH: usize = 8_192;

type Work = Box<dyn FnOnce() + Send>;

/// A thread that waits for its work. When it gets none, it ends.
///
/// Every thread of a run is started like this before the child is, so a child
/// is never left without one.
pub struct IdleThread(mpsc::Sender<Work>);

impl IdleThread {
    pub fn start(name: &str) -> io::Result<Self> {
        let (sender, receiver) = mpsc::channel::<Work>();
        Worker::start(name, move |_| {
            if let Ok(work) = receiver.recv() {
                work();
            }
        })?;
        Ok(Self(sender))
    }

    pub fn give(self, work: impl FnOnce() + Send + 'static) {
        drop(self.0.send(Box::new(work)));
    }
}

/// The thread that will read one output of a child.
pub struct Reader {
    thread: IdleThread,
    stream: ProcessStream,
    /// `None` for a captured stream, which is not split into lines.
    line_limit: Option<usize>,
}

impl Reader {
    /// `None` for an output that is not connected.
    pub fn start(stream: ProcessStream, settings: &ProcessSettings) -> io::Result<Option<Self>> {
        let (name, mode) = match stream {
            ProcessStream::Stdout => ("tasks-stdout", settings.stdout),
            ProcessStream::Stderr => ("tasks-stderr", settings.stderr),
        };
        let line_limit = match mode {
            StreamMode::Capture => None,
            StreamMode::Lines => Some(settings.line_limit),
            StreamMode::Discard => return Ok(None),
        };
        let thread = IdleThread::start(name)?;
        Ok(Some(Self {
            thread,
            stream,
            line_limit,
        }))
    }

    /// Reads `source` to its end, all the time and whatever is kept of it, so
    /// the child never waits for the app.
    pub fn read(self, source: Box<dyn Read + Send>, board: Arc<Board>) {
        let Self {
            thread,
            stream,
            line_limit,
        } = self;
        thread.give(move || {
            let result = match line_limit {
                Some(line_limit) => read_lines(source, stream, line_limit, &board),
                None => read_chunks(source, |chunk| board.keep_bytes(stream, chunk)),
            };
            board.end_stream(stream, result.err());
        });
    }
}

fn read_lines(
    source: Box<dyn Read + Send>,
    stream: ProcessStream,
    line_limit: usize,
    board: &Board,
) -> io::Result<()> {
    let mut splitter = LineSplitter::new(line_limit);
    let result = read_chunks(source, |chunk| {
        board.keep_lines(stream, splitter.push(chunk));
    });
    board.keep_lines(stream, splitter.finish().into_iter().collect());
    result
}

/// Writes the child's input and closes it. A child may close it early, and
/// that is no error.
pub fn write_input(mut input: Box<dyn Write + Send>, bytes: &[u8]) {
    drop(input.write_all(bytes));
}

fn read_chunks(mut source: Box<dyn Read + Send>, mut take: impl FnMut(&[u8])) -> io::Result<()> {
    let mut chunk = [0; CHUNK_LENGTH];
    loop {
        match source.read(&mut chunk) {
            Ok(0) => return Ok(()),
            Ok(length) => take(&chunk[..length]),
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
}
```

In `crates/avandar-tui-tasks/src/process/mod.rs`, before:

```rust
pub use error::{ProcessError, ProcessesLeft};
```

add:

```rust
use std::{
    fmt, io,
    process::{Command, Stdio},
    sync::Arc,
    time::{Duration, Instant},
};

```

In `crates/avandar-tui-tasks/src/process/mod.rs`, after:

```rust
pub use settings::{OutputOverflow, ProcessInput, ProcessSettings, StreamMode};

```

add:

```rust
use board::Board;
use decision::{Decision, Order, Outcome, Step};
use group::Started;
use streams::{IdleThread, Reader};

/// A child process and everything attached to it, owned by this value.
///
/// Dropping it asks for the end of all of it, waits at most the
/// `cleanup_budget`, and claims nothing. What is left is followed by a reaper,
/// under the same rules, until nothing is left or the app exits.
///
/// The [module](self) says what that covers.
pub struct Process {
    board: Arc<Board>,
    decision: Decision,
    output_limit: usize,
    cleanup_budget: Duration,
}

impl Process {
    /// Starts `command` in a group of its own.
    ///
    /// The program, arguments, directory and environment are the command's.
    /// Its three streams, its process group and its creation flags are set
    /// here. `now` starts the timeout.
    ///
    /// Starts one thread that owns the child, one for each output that is not
    /// discarded, and one while there is input to write.
    ///
    /// # Errors
    ///
    /// [`ProcessError::Start`]. Every thread is started before the child, so
    /// no child is left running then.
    pub fn spawn(
        mut command: Command,
        settings: ProcessSettings,
        now: Instant,
    ) -> Result<Self, ProcessError> {
        let has_input = matches!(settings.stdin, ProcessInput::Bytes(_));
        command
            .stdin(if has_input {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(to_stdio(settings.stdout))
            .stderr(to_stdio(settings.stderr));
        Self::start(settings, now, || group::start(command))
            .map_err(|source| ProcessError::Start { source })
    }

    /// Starts the threads, then the child, and hands it to them.
    fn start(
        settings: ProcessSettings,
        now: Instant,
        start_child: impl FnOnce() -> io::Result<Started>,
    ) -> io::Result<Self> {
        let keeper = IdleThread::start("tasks-keeper")?;
        let stdout = Reader::start(ProcessStream::Stdout, &settings)?;
        let stderr = Reader::start(ProcessStream::Stderr, &settings)?;
        let writer = match settings.stdin {
            ProcessInput::Empty => None,
            ProcessInput::Bytes(_) => Some(IdleThread::start("tasks-stdin")?),
        };
        let child = start_child()?;

        let board = Arc::new(Board::new(&settings, child.id));
        let keeper_board = Arc::clone(&board);
        keeper.give(move || keeper::keep(child.group, &keeper_board));
        for (reader, source) in [(stdout, child.stdout), (stderr, child.stderr)] {
            if let (Some(reader), Some(source)) = (reader, source) {
                reader.read(source, Arc::clone(&board));
            }
        }
        let decision = Decision::new(&settings, now);
        if let (Some(writer), Some(input), ProcessInput::Bytes(bytes)) =
            (writer, child.stdin, settings.stdin)
        {
            writer.give(move || streams::write_input(input, &bytes));
        }
        Ok(Self {
            board,
            decision,
            output_limit: settings.output_limit,
            cleanup_budget: settings.cleanup_budget,
        })
    }

    /// The child's process id, until it has ended and been collected, or was
    /// lost. For showing and logging: only this value may signal it.
    #[must_use]
    pub fn child_pid(&self) -> Option<u32> {
        self.board.child_id()
    }

    /// New lines, and how the run stands. Never waits. The timeout, the grace
    /// and the budget are acted on here, so an app that stops polling has
    /// none of them.
    pub fn poll(&mut self, now: Instant) -> ProcessReport {
        // The status is read first. When it says that every stream has ended,
        // their last lines are among the ones taken after it.
        let status = self.advance(now);
        let (lines, num_dropped_lines) = self.board.take_lines();
        ProcessReport {
            lines,
            num_dropped_lines,
            status,
        }
    }

    /// When the timeout, the stream grace or the cleanup budget ends. Also
    /// when a system that gives no clear answer, or a stream that something
    /// outside the group holds, is given up.
    #[must_use]
    pub fn next_deadline(&self) -> Option<Instant> {
        self.decision.next_deadline()
    }

    /// Asks for the end of the child and of everything attached to it. `now`
    /// starts the cleanup budget. A run that had no result yet comes back as
    /// [`ProcessError::Cancelled`].
    ///
    /// After [`ProcessError::CleanupIncomplete`] this tries again, with the
    /// whole budget. Otherwise it does nothing once a result was returned.
    pub fn kill(&mut self, now: Instant) {
        self.decision.kill(now);
        self.board.give_order(self.decision.order());
    }

    /// Decides what comes next and tells the keeper.
    fn advance(&mut self, now: Instant) -> ProcessStatus {
        let step = self.decision.advance(self.board.known(), now);
        self.board.give_order(self.decision.order());
        if matches!(step, Step::Finished(_) | Step::Lost) {
            self.board.close();
        }
        match step {
            Step::Running => ProcessStatus::Running,
            Step::Unknown => ProcessStatus::Unknown,
            Step::Finished(outcome) => match self.build_result(outcome) {
                Ok(output) => ProcessStatus::Finished(output),
                Err(error) => ProcessStatus::Failed(error),
            },
            Step::Lost => ProcessStatus::Failed(ProcessError::Lost),
            Step::Incomplete(left, outcome) => {
                let run = outcome.map(|outcome| Box::new(self.build_result(outcome)));
                ProcessStatus::Failed(ProcessError::CleanupIncomplete { left, run })
            }
            Step::CleanupPending => ProcessStatus::CleanupPending,
            Step::Settled => ProcessStatus::Settled,
        }
    }

    fn build_result(&self, outcome: Outcome) -> Result<ProcessOutput, ProcessError> {
        Err(match outcome {
            Outcome::Ended(status) => return Ok(self.board.take_output(status)),
            Outcome::Cancelled => ProcessError::Cancelled,
            Outcome::ReadFailed(stream) => ProcessError::Read {
                stream,
                source: self.board.take_read_error(stream),
            },
            Outcome::LimitExceeded(stream) => ProcessError::OutputLimitExceeded {
                stream,
                limit: self.output_limit,
            },
            Outcome::TimedOut(timeout) => ProcessError::TimedOut { timeout },
            Outcome::NoAnswer => ProcessError::Wait {
                source: self.board.take_no_answer(),
            },
        })
    }
}

impl Drop for Process {
    /// Asks for the end and waits at most the cleanup budget, unless an
    /// earlier wait already took one. The keeper goes on with what is left.
    fn drop(&mut self) {
        self.board.close();
        if self.decision.order() != Order::EndSlowly {
            self.board.give_order(Order::End);
            self.board.wait_for_cleanup(self.cleanup_budget);
        }
        self.board.give_order(Order::EndSlowly);
    }
}

impl fmt::Debug for Process {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Process")
            .field("child_pid", &self.child_pid())
            .field("state", &self.board.known().child)
            .finish_non_exhaustive()
    }
}

fn to_stdio(mode: StreamMode) -> Stdio {
    if mode == StreamMode::Discard {
        Stdio::null()
    } else {
        Stdio::piped()
    }
}

```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-tasks --all-features`

Expected: PASS, 146 tests in the crate, 6 in `private_text`, 17 in
`process_children`, 5 in `send_sync`, 4 in `settings`, 10 in the docs.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-tasks
git commit -m "feat(tasks): run a child and follow it from the app's loop"
```

### Task 6: `run_process`, and the proofs for whole runs

**Files:**

- Create: `src/process/run.rs`
- Change: `src/lib.rs`, `src/process/mod.rs`, `tests/process_children.rs`,
  `tests/private_text.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-tasks/tests/process_children.rs`, replace:

```rust
    OutputOverflow, Process, ProcessError, ProcessInput, ProcessLine, ProcessOutput,
    ProcessSettings, ProcessStatus, ProcessStream, StreamMode,
```

with:

```rust
    CancelToken, OutputOverflow, Process, ProcessError, ProcessInput, ProcessLine, ProcessOutput,
    ProcessSettings, ProcessStatus, ProcessStream, StreamMode, run_process,
```

In `crates/avandar-tui-tasks/tests/process_children.rs`, after:

```rust
        assert!(started.elapsed() < LONG, "the end was not noticed");
        thread::yield_now();
    }
}
```

add:

```rust

#[test]
fn a_run_on_this_thread_returns_its_result() {
    let command = fixture(&["write", "to output", "to error"]);

    let output = run_process(command, patient(), &CancelToken::new()).unwrap();

    assert!(output.status.success());
    assert_eq!(output.stdout, b"to output");
    assert_eq!(output.stderr, b"to error");
}

#[test]
fn a_run_on_this_thread_can_be_cancelled_from_another() {
    let listener = Listener::new();
    let command = fixture(&["parent", &listener.address(), "loud"]);
    let cancel = CancelToken::new();
    let run_cancel = cancel.clone();
    let run = thread::spawn(move || run_process(command, patient(), &run_cancel));
    let mut family = Family::accept(&listener);

    cancel.cancel();

    let error = run.join().unwrap().unwrap_err();
    assert!(matches!(error, ProcessError::Cancelled));
    family.wait_until_gone();
}

#[test]
fn a_run_cancelled_before_its_start_starts_nothing() {
    let cancel = CancelToken::new();
    cancel.cancel();
    let command = Command::new("avandar-tui-tasks-no-such-program");

    let error = run_process(command, patient(), &cancel).unwrap_err();

    assert!(matches!(error, ProcessError::Cancelled));
}

#[test]
fn a_run_on_this_thread_reads_the_clock_itself() {
    let listener = Listener::new();
    let command = fixture(&["hold", &listener.address(), "child"]);
    let mut settings = patient();
    settings.timeout = Some(Duration::from_millis(1));

    let error = run_process(command, settings, &CancelToken::new()).unwrap_err();

    assert!(matches!(error, ProcessError::TimedOut { .. }));
}
```

In `crates/avandar-tui-tasks/tests/private_text.rs`, after:

```rust
//! Nothing this crate prints holds text that came from somewhere else.
```

add:

```rust

#[cfg(feature = "process")]
mod common;
```

In `crates/avandar-tui-tasks/tests/private_text.rs`, replace:

```rust
    use avandar_tui_tasks::{ProcessInput, ProcessLine, ProcessSettings, ProcessStream};

    use super::{MARKER, assert_silent};

    /// Settings that hold the marker as the child's input.
    fn create_settings() -> ProcessSettings {
        let mut settings = ProcessSettings::default();
```

with:

```rust
    use std::{error::Error, process::Command, time::Instant};

    use avandar_tui_tasks::{
        CancelToken, Process, ProcessError, ProcessInput, ProcessLine, ProcessSettings,
        ProcessStream, ProcessesLeft, StreamMode, run_process,
    };

    use super::{
        MARKER, assert_silent,
        common::{LONG, fixture},
    };

    /// Settings that hold the marker as the child's input. A test only runs
    /// into their waits when it has failed.
    fn create_settings() -> ProcessSettings {
        let mut settings = ProcessSettings::default();
        settings.stream_grace = LONG;
        settings.cleanup_budget = LONG;
```

In `crates/avandar-tui-tasks/tests/private_text.rs`, after:

```rust
        });
    }
```

add:

```rust

    fn assert_silent_error(error: &ProcessError) {
        assert_silent(error);
        assert!(!error.to_string().contains(MARKER), "{error}");
        if let Some(source) = error.source() {
            assert!(!source.to_string().contains(MARKER), "{source}");
        }
    }

    #[test]
    fn processes_do_not_show_their_command_their_input_or_their_lines() {
        let mut settings = create_settings();
        settings.stdout = StreamMode::Lines;
        let mut command = fixture(&["write", MARKER, MARKER]);
        command.env("PRIVATE", MARKER);
        let mut process = Process::spawn(command, settings, Instant::now()).unwrap();

        assert_silent(&process);
        let report = loop {
            let report = process.poll(Instant::now());
            assert_silent(&report);
            if !report.lines.is_empty() {
                break report;
            }
            std::thread::yield_now();
        };

        let text = MARKER.to_owned();
        let stream = ProcessStream::Stdout;
        assert_eq!(report.lines, [ProcessLine { stream, text }]);
    }

    #[test]
    fn results_do_not_show_output() {
        let command = fixture(&["echo"]);
        let output = run_process(command, create_settings(), &CancelToken::new()).unwrap();
        assert_eq!(output.stdout, MARKER.as_bytes());

        assert_silent(&output);
        assert_silent_error(&ProcessError::CleanupIncomplete {
            left: ProcessesLeft::Unknown,
            run: Some(Box::new(Ok(output))),
        });
    }

    #[test]
    fn a_command_that_does_not_start_is_not_named() {
        let mut command = Command::new(MARKER);
        command.arg(MARKER).env("PRIVATE", MARKER);
        let mut elsewhere = fixture(&["exit", "0"]);
        elsewhere.current_dir(MARKER);

        for command in [command, elsewhere] {
            let error = Process::spawn(command, create_settings(), Instant::now()).unwrap_err();
            assert!(matches!(error, ProcessError::Start { .. }));
            assert_silent_error(&error);
        }
    }
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-tasks --all-features`

Expected: FAIL, two test programs do not compile: "unresolved import
`avandar_tui_tasks::run_process`".

- [ ] **Step 3: Write the loop**

`drive` is a function of its own because `AsyncProcess` uses it too.

In `crates/avandar-tui-tasks/src/lib.rs`, replace:

```rust
    ProcessSettings, ProcessStatus, ProcessStream, ProcessesLeft, StreamMode,
```

with:

```rust
    ProcessSettings, ProcessStatus, ProcessStream, ProcessesLeft, StreamMode, run_process,
```

In `crates/avandar-tui-tasks/src/process/mod.rs`, after:

```rust
mod output;
```

add:

```rust
mod run;
```

In `crates/avandar-tui-tasks/src/process/mod.rs`, after:

```rust
pub use output::{ProcessLine, ProcessOutput, ProcessReport, ProcessStatus, ProcessStream};
```

add:

```rust
pub use run::run_process;
```

Create `crates/avandar-tui-tasks/src/process/run.rs`:

```rust
//! A run from its start to its result, on a thread that may wait for it.

use std::{
    process::Command,
    time::{Duration, Instant},
};

use super::{Process, ProcessError, ProcessOutput, ProcessSettings, ProcessStatus};
use crate::cancel::CancelToken;

/// How long a cancel may go unnoticed.
const TICK: Duration = Duration::from_millis(25);

/// Runs `command` to its end on the calling thread, which it blocks. For use
/// inside a [`Task`](crate::Task), a job or a watcher.
///
/// Reads the clock itself. A cancelled `cancel` starts the cleanup within
/// 25 ms. Streams set to `Lines` are read and dropped: use [`Process`] to
/// follow them.
///
/// ```
/// use avandar_tui_tasks::{ProcessSettings, Task, TaskStart, run_process};
///
/// let mut settings = ProcessSettings::default();
/// settings.timeout = Some(std::time::Duration::from_secs(10));
///
/// let mut version = Task::new();
/// let start = version.start(|token| {
///     let mut command = std::process::Command::new("rustc");
///     command.arg("--version");
///     run_process(command, settings, token)
/// });
/// assert_eq!(start, TaskStart::Started);
/// ```
///
/// # Errors
///
/// Every [`ProcessError`] except `NoRuntime`. After `CleanupIncomplete` a
/// reaper goes on with what is left.
pub fn run_process(
    command: Command,
    settings: ProcessSettings,
    cancel: &CancelToken,
) -> Result<ProcessOutput, ProcessError> {
    if cancel.is_cancelled() {
        return Err(ProcessError::Cancelled);
    }
    let mut process = Process::spawn(command, settings, Instant::now())?;
    drive(&mut process, cancel, || {})
}

/// Follows `process` to its result. Calls `on_news` after every look at it.
pub fn drive(
    process: &mut Process,
    cancel: &CancelToken,
    on_news: impl Fn(),
) -> Result<ProcessOutput, ProcessError> {
    loop {
        // Counted before the look, so nothing that comes after it is missed.
        let num_news = process.board.num_news();
        if cancel.is_cancelled() {
            process.kill(Instant::now());
        }
        let status = process.advance(Instant::now());
        on_news();
        match status {
            ProcessStatus::Finished(output) => return Ok(output),
            ProcessStatus::Failed(error) => return Err(error),
            _ => process.board.wait_for_news(num_news, TICK),
        }
    }
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-tasks --all-features`

Expected: PASS, 146 tests in the crate, 9 in `private_text`, 21 in
`process_children`, 5 in `send_sync`, 4 in `settings`, 11 in the docs.

- [ ] **Step 5: Look for races**

These tests start real children and grandchildren. Run them many times, and once
more while the machine is busy:

```sh
run_often() {
  for run in $(seq 1 "$1"); do
    cargo test -q -p avandar-tui-tasks --all-features -- "$2" >/dev/null 2>&1 || echo "run $run failed"
  done
}
run_often 100 ''
run_often 30 '' & run_often 30 '' & run_often 30 '' & wait
ps -A | grep '[p]rocess_fixture'
```

Expected: no output at all. The last command finds no child that was left
behind.

On macOS run them once more as the least important work of the machine, beside a
build. There `ps` takes seconds or minutes, which is what a loaded CI machine
does on a bad day:

```sh
cargo build --workspace --all-features --target-dir target/beside &
taskpolicy -b nice -n 20 cargo test -p avandar-tui-tasks --all-features
wait
cargo clean --target-dir target/beside
```

Expected: PASS. It may take several minutes. A `CleanupIncomplete` here means
that a test waits with the default budget, or that an answer was refused because
it came late.

- [ ] **Step 6: Run them on Linux**

The container of the test rig has Rust 1.88 and no second user:

Run: `./rig/linux/run.sh cargo test -p avandar-tui-tasks --all-features`

Expected: PASS, with the counts of Step 4.

The two tests with a survivor of another user need one. This runs them where the
user may become root, and stops before them when it may not:

```sh
docker run --rm --init -v "$PWD":/source:ro -w /source \
  -e CI=1 -e CARGO_HOME=/tmp/cargo -e CARGO_TARGET_DIR=/tmp/target \
  rust:1.88-bookworm sh -c '
    apt-get update -q && apt-get install -qy sudo && useradd tester &&
    echo "tester ALL=(ALL) NOPASSWD: ALL" > /etc/sudoers.d/tester &&
    su tester -c "export PATH=$PATH; sudo -n true &&
      cargo test --locked -p avandar-tui-tasks --all-features -- another_user"'
```

Expected: PASS, one test in the crate and one in `process_children`. The second
one starts its survivor through the public API and gets `CleanupIncomplete` with
`Descendants`.

- [ ] **Step 7: Commit**

```sh
git add crates/avandar-tui-tasks
git commit -m "feat(tasks): run a child to its end on a thread that may wait"
```

- [ ] **Step 8: Push the branch and read the proofs for whole runs**

```sh
cargo fmt --all --check
just lint-targets
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
gh run view "$run" --log | grep -E '^(macOS|Windows)' | grep -oE '^[A-Za-z]+|test (process::tests::)?(a|both|what)_[a-z_]+ \.\.\. [A-Za-z]+' | sort | uniq -c
```

Expected: every job succeeds, and these are among the lines with "ok":

| Test | Machine | What it proves |
| --- | --- | --- |
| `a_child_out_of_time_is_ended_with_what_it_started`, `a_kill_ends_the_child_and_what_it_started` | Windows | Both connections close, and the result came only once the job was empty |
| `a_drop_ends_the_child_and_what_it_started`, `process::tests::a_drop_waits_for_the_evidence` | Windows | Both connections close, and the drop returned once the job was empty |
| `a_stream_held_by_a_grandchild_is_read_until_the_grace_is_over` | Windows | The grace starts at the child's own end, and the run is finished with the whole output |
| `process::tests::a_cleanup_that_came_back_incomplete_succeeds_when_asked_again`, `process::tests::what_a_drop_could_not_prove_the_reaper_does` | Both | An error first, then evidence |
| `a_survivor_of_another_user_is_an_incomplete_cleanup` | macOS | `CleanupIncomplete` with `Descendants` |

When one fails, do what Task 1 says.

### Task 6a. Prove that drop waits for a cancelled run (ATK-29)

Note: the snippets below let the earlier run end only after the pending one,
so a drop that skipped the pending run still passed. The committed test ends
each run only after a wait for its own worker has begun.

**Files.** Only test code in `src/task.rs`, `src/task/drop_tests.rs` and
`src/worker.rs`. Leave the non-test build and the public API unchanged.
Replace the existing test
`task::tests::a_drop_waits_for_all_work_that_notices`. Its count stays one.

- [ ] **Step 1. Observe the earlier wait in test builds only**

In `src/worker.rs` put each of these additions behind `#[cfg(test)]`.
Give `Worker` a `pub(crate) wait_started: Option<std::sync::mpsc::Sender<()>>`
field, initialized to `None` in `spawn`. At entry to `Worker::wait` add
this before the existing `self.ended.wait_timeout(limit)` call.

```rust
#[cfg(test)]
if let Some(started) = &self.wait_started {
    let _ = started.send(());
}
```

In the test-only `impl<T> Run<T>` expose the actual completion flag,
set after the work ends.

```rust
/// Set once this run has let go of everything its work held.
pub(crate) fn end_flag(&self) -> Arc<Flag> {
    Arc::clone(&self.worker.as_ref().expect("worker started").ended)
}
```

- [ ] **Step 2. Check the test against a missing earlier worker**

In `src/task.rs` remove the old test, `count_when_cancelled` and the unused
atomic and `Arc` imports. Declare `mod drop_tests;` under its own `#[cfg(test)]`
beside the existing `tests` module. For the negative control only, insert
`task.earlier.clear()` immediately before `drop(task)` in the test. Dropping
the sender cannot count as entering a wait.

Create `crates/avandar-tui-tasks/src/task/drop_tests.rs`:

```rust
use std::sync::mpsc;

use super::*;

const LONG: Duration = Duration::from_secs(60);

#[test]
fn a_drop_waits_for_all_work_that_notices() {
    let (signal_wait, waiting) = mpsc::channel();
    let (send_flag, later) = mpsc::channel::<std::sync::Arc<crate::cancel::Flag>>();
    let (send_result, result) = mpsc::channel();
    let mut task = Task::new().with_drop_wait(LONG);
    let first = move |token: &CancelToken| {
        let finished = token.wait_timeout(LONG)
            && waiting.recv_timeout(LONG).is_ok()
            && later.recv_timeout(LONG).is_ok_and(|flag| flag.wait_timeout(LONG));
        let _ = send_result.send(finished);
    };
    assert_eq!(task.start(first), TaskStart::Started);
    task.cancel();
    task.earlier.first_mut().expect("cancelled worker").wait_started = Some(signal_wait);
    let (send_cancel, cancelled) = mpsc::channel();
    let last = move |token: &CancelToken| {
        let _ = send_cancel.send(token.wait_timeout(LONG));
    };
    assert_eq!(task.start(last), TaskStart::Started);
    send_flag.send(task.pending.as_ref().unwrap().end_flag()).unwrap();

    drop(task);

    assert_eq!(cancelled.try_recv(), Ok(true));
    assert_eq!(result.try_recv(), Ok(true));
}
```

```sh
cargo test -p avandar-tui-tasks --lib -- task::drop_tests::a_drop_waits_for_all_work_that_notices --exact
```

Expect one failed test at the last assertion. The earlier run cannot
succeed until its own wait starts and the later closure has finished.

- [ ] **Step 3. Remove only the negative control and run the same command**

Expect one pass. Repeat both cases against the built test binary for 300
runs apiece, recording the result of each run. Require 300 failures at the
last assertion with the control and 300 passes without it. Build each
version once with `cargo test -p avandar-tui-tasks --lib --no-run` and use
the executable Cargo prints with the same filter and `--exact`. End with
the control removed. Check the diff for test-only changes.

```sh
cargo fmt -p avandar-tui-tasks
cargo test -p avandar-tui-tasks --all-features
git add crates/avandar-tui-tasks/src/task.rs crates/avandar-tui-tasks/src/task/drop_tests.rs crates/avandar-tui-tasks/src/worker.rs
git commit -m "test(tasks): order the earlier and later runs in the drop check"
```

Expect the counts of Task 6. A sleep or a deadline used as evidence of
completion would make the test depend on scheduling.

### Task 7: `AsyncTask` and `AsyncWatch`

**Files:**

- Create: `src/asynchronous/mod.rs`, `src/asynchronous/task.rs`,
  `src/asynchronous/watch.rs`, `src/asynchronous/testing.rs`
- Change: `Cargo.toml` in the root and in the crate, `src/lib.rs`,
  `tests/private_text.rs`, `tests/send_sync.rs`
- Change: `Cargo.lock`, by the first build

- [ ] **Step 1: Write the failing tests**

Each case runs on a runtime with one thread and on one with several.

In `Cargo.toml`, after:

```toml
process-wrap = { version = "11.1", default-features = false, features = ["std", "job-object", "kill-on-drop", "creation-flags"] }
```

add:

```toml
# The runtime an async app already has. avandar-tui-tasks uses it behind
# `tokio`, and names the parts it needs itself.
tokio = { version = "1", default-features = false }
```

In `crates/avandar-tui-tasks/Cargo.toml`, after:

```toml
process = ["dep:rustix", "dep:process-wrap"]
```

add:

```toml
# The async forms, on the runtime the app already has.
tokio = ["dep:tokio"]

[dependencies]
tokio = { workspace = true, features = ["rt", "sync", "time"], optional = true }
```

In `crates/avandar-tui-tasks/Cargo.toml`, before:

```toml
[lints]
```

add:

```toml
[dev-dependencies]
tokio = { workspace = true, features = ["rt-multi-thread"] }

```

In `crates/avandar-tui-tasks/src/lib.rs`, before:

```rust
pub mod cancel;
```

add:

```rust
#[cfg(feature = "tokio")]
pub mod asynchronous;
```

In `crates/avandar-tui-tasks/src/lib.rs`, before:

```rust
pub use cancel::CancelToken;
```

add:

```rust
#[cfg(feature = "tokio")]
pub use asynchronous::{AsyncTask, AsyncWatch};
```

Create `crates/avandar-tui-tasks/src/asynchronous/mod.rs`:

```rust
//! [`Task`](crate::Task), [`Watch`](crate::Watch) and, with the `process`
//! feature, `Process` for apps that run on tokio.
//!
//! They run on the runtime the app already has, and are types of their own, so
//! the forms on threads know nothing of a runtime.
//!
//! An aborted future is dropped at its next pause. One that never pauses
//! cannot be aborted.

mod task;
#[cfg(test)]
mod testing;
mod watch;

pub use task::AsyncTask;
pub use watch::AsyncWatch;
```

Create `crates/avandar-tui-tasks/src/asynchronous/testing.rs`:

```rust
//! What the tests of the async forms share.

use std::time::{Duration, Instant};

use tokio::{
    runtime::Builder,
    sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
    task::yield_now,
};

/// Runs a test on a runtime with one thread and on one with several.
pub fn on_both_runtimes<Test: Future<Output = ()>>(test: impl Fn() -> Test) {
    for mut builder in [Builder::new_current_thread(), Builder::new_multi_thread()] {
        builder.enable_time().build().unwrap().block_on(test());
    }
}

/// Lets the runtime work until this is true.
pub async fn wait_until(is_true: impl Fn() -> bool) {
    let started = Instant::now();
    while !is_true() {
        assert!(started.elapsed() < Duration::from_secs(600), "gave up");
        yield_now().await;
    }
}

/// Says that the future it was moved into is gone.
pub struct DropSignal(UnboundedSender<()>);

impl DropSignal {
    pub fn new() -> (Self, UnboundedReceiver<()>) {
        let (sender, receiver) = unbounded_channel();
        (Self(sender), receiver)
    }
}

impl Drop for DropSignal {
    fn drop(&mut self) {
        let _ = self.0.send(());
    }
}
```

Create `crates/avandar-tui-tasks/src/asynchronous/task.rs`:

```rust
//! At most one future at a time, for a check or a read the app starts now and
//! collects later.

#[cfg(test)]
mod tests {
    use tokio::{runtime::Builder, sync::oneshot, task::yield_now};

    use super::*;
    use crate::asynchronous::testing::{DropSignal, on_both_runtimes, wait_until};

    /// Collects until there is something other than pending work.
    async fn wait_for_answer<T: Send + 'static>(task: &mut AsyncTask<T>) -> TaskStatus<T> {
        loop {
            match task.collect() {
                TaskStatus::Pending => yield_now().await,
                status => return status,
            }
        }
    }

    #[test]
    fn work_starts_once_and_its_result_is_returned_once() {
        on_both_runtimes(|| async {
            let (send, receive) = oneshot::channel();
            let mut task = AsyncTask::new();
            assert!(matches!(task.collect(), TaskStatus::Idle));

            assert_eq!(
                task.start(async { receive.await.unwrap() }),
                TaskStart::Started
            );
            assert!(matches!(task.collect(), TaskStatus::Pending));
            assert!(task.is_pending());
            assert_eq!(task.start(async { 0 }), TaskStart::AlreadyPending);

            send.send(7).unwrap();
            assert!(matches!(
                wait_for_answer(&mut task).await,
                TaskStatus::Finished(7)
            ));
            assert!(matches!(task.collect(), TaskStatus::Idle));
            assert!(!task.is_pending());
        });
    }

    #[test]
    fn a_cancelled_answer_is_never_taken_for_a_new_one() {
        on_both_runtimes(|| async {
            let mut task = AsyncTask::new();
            for _ in 0..100 {
                assert_eq!(task.start(async { "old" }), TaskStart::Started);
                yield_now().await;
                task.cancel();
                assert!(matches!(task.collect(), TaskStatus::Idle));

                assert_eq!(task.start(async { "new" }), TaskStart::Started);
                assert!(matches!(
                    wait_for_answer(&mut task).await,
                    TaskStatus::Finished("new")
                ));
            }
        });
    }

    #[test]
    fn a_panic_is_a_failure_with_its_message() {
        on_both_runtimes(|| async {
            let mut task = AsyncTask::<()>::new();
            let work = async {
                yield_now().await;
                panic!("text");
            };
            assert_eq!(task.start(work), TaskStart::Started);

            let status = wait_for_answer(&mut task).await;

            assert!(
                matches!(status, TaskStatus::Failed(TaskError::Panicked { message })
                if message.as_deref() == Some("text"))
            );
            assert!(!task.is_pending());
        });
    }

    #[test]
    fn a_cancel_and_a_drop_abort_the_future() {
        on_both_runtimes(|| async {
            for is_dropped in [false, true] {
                let (signal, mut was_dropped) = DropSignal::new();
                let mut task = AsyncTask::<()>::new();
                let work = async move {
                    let _signal = signal;
                    std::future::pending::<()>().await;
                };
                assert_eq!(task.start(work), TaskStart::Started);
                yield_now().await;

                if is_dropped {
                    drop(task);
                } else {
                    task.cancel();
                    assert!(!task.is_pending());
                }

                was_dropped.recv().await;
            }
        });
    }

    /// The panic hook is process-wide. Install it only in the isolated run.
    #[test]
    fn cancelling_a_finished_result_runs_its_panic_hook_here() {
        use std::{env, panic, process::Command, sync::mpsc, thread};

        const CHILD: &str = "TASKS_TEST_CANCEL_HOOK";
        struct Bomb;
        impl Drop for Bomb {
            fn drop(&mut self) {
                panic!("uncollected result");
            }
        }

        if env::var_os(CHILD).is_none() {
            let output = Command::new(env::current_exe().unwrap())
                .args(["--exact", "asynchronous::task::tests::cancelling_a_finished_result_runs_its_panic_hook_here"])
                .env(CHILD, "1")
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
            return;
        }

        on_both_runtimes(|| async {
            let mut task = AsyncTask::new();
            assert_eq!(task.start(async { Bomb }), TaskStart::Started);
            let future = task.pending.as_ref().unwrap().future.as_ref().unwrap();
            wait_until(|| future.is_finished()).await;
            let (send, receive) = mpsc::channel();
            let previous = panic::take_hook();
            panic::set_hook(Box::new(move |_| {
                let _ = send.send(thread::current().id());
            }));
            task.cancel();
            panic::set_hook(previous);
            assert_eq!(receive.try_recv(), Ok(thread::current().id()));
            assert!(matches!(task.collect(), TaskStatus::Idle));
        });
    }

    #[test]
    fn work_without_a_runtime_is_a_failure() {
        let mut task = AsyncTask::new();
        assert_eq!(task.start(async { 1 }), TaskStart::Started);
        assert!(matches!(
            task.collect(),
            TaskStatus::Failed(TaskError::NoRuntime)
        ));
        assert!(matches!(task.collect(), TaskStatus::Idle));

        let runtime = Builder::new_current_thread().build().unwrap();
        runtime.block_on(async {
            assert_eq!(task.start(std::future::pending()), TaskStart::Started);
        });
        assert!(matches!(task.collect(), TaskStatus::Pending));
        drop(runtime);
        assert!(matches!(
            task.collect(),
            TaskStatus::Failed(TaskError::Cancelled)
        ));
    }

    /// An app's loop may run for as long as the app does without a pause.
    /// Tokio's own handles stop answering such a future after 128 results.
    #[test]
    fn a_future_that_never_pauses_can_collect_forever() {
        let runtime = Builder::new_multi_thread()
            .worker_threads(1)
            .build()
            .unwrap();
        runtime.block_on(async {
            let mut task = AsyncTask::new();
            for number in 0..1_000 {
                assert_eq!(task.start(async move { number }), TaskStart::Started);
                let answer = loop {
                    match task.collect() {
                        TaskStatus::Pending => std::thread::yield_now(),
                        TaskStatus::Finished(answer) => break answer,
                        status => panic!("no answer, but {status:?}"),
                    }
                };
                assert_eq!(answer, number);
            }
        });
    }
}
```

Create `crates/avandar-tui-tasks/src/asynchronous/watch.rs`:

```rust
//! A value computed again and again by a future, with the latest one there to
//! read.

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::{runtime::Builder, sync::mpsc};

    use super::*;
    use crate::asynchronous::testing::{DropSignal, on_both_runtimes, wait_until};

    fn settings(interval: Duration) -> WatchSettings {
        WatchSettings {
            interval,
            ..WatchSettings::default()
        }
    }

    #[test]
    fn readers_see_the_initial_value_and_then_each_new_one() {
        on_both_runtimes(|| async {
            let (say_begun, mut has_begun) = mpsc::unbounded_channel();
            let (answers, answer) = mpsc::unbounded_channel::<Option<i32>>();
            let answer = Arc::new(tokio::sync::Mutex::new(answer));
            let watch = AsyncWatch::start(settings(Duration::ZERO), Some(1), move || {
                let (say_begun, answer) = (say_begun.clone(), Arc::clone(&answer));
                async move {
                    say_begun.send(()).unwrap();
                    answer.lock().await.recv().await.flatten()
                }
            })
            .unwrap();
            has_begun.recv().await.unwrap();
            let reader = watch.reader();
            assert_eq!(reader.latest().as_deref(), Some(&1));

            for (value, expected) in [(Some(2), 2), (None, 2), (Some(3), 3)] {
                answers.send(value).unwrap();
                has_begun.recv().await.unwrap();
                assert_eq!(watch.latest().as_deref(), Some(&expected));
                assert_eq!(watch.status(), WatchStatus::Running);
            }

            drop(watch);
            assert_eq!(reader.latest().as_deref(), Some(&3));
        });
    }

    #[test]
    fn a_stop_ends_a_run_and_the_wait_between_runs() {
        on_both_runtimes(|| async {
            for is_waiting in [true, false] {
                let (signal, mut was_dropped) = DropSignal::new();
                let (say_begun, mut has_begun) = mpsc::unbounded_channel();
                let mut watch = AsyncWatch::start(settings(Duration::MAX), None::<()>, move || {
                    let _ = &signal;
                    say_begun.send(()).unwrap();
                    async move {
                        if !is_waiting {
                            std::future::pending::<()>().await;
                        }
                        None
                    }
                })
                .unwrap();
                has_begun.recv().await.unwrap();

                watch.stop();
                watch.stop();

                was_dropped.recv().await;
                assert_eq!(watch.status(), WatchStatus::Stopped);
            }
        });
    }

    #[test]
    fn a_panic_keeps_the_value_and_shows_in_the_status() {
        on_both_runtimes(|| async {
            let mut num_runs = 0;
            let watch = AsyncWatch::start(settings(Duration::ZERO), None, move || {
                num_runs += 1;
                let number = num_runs;
                async move {
                    assert!(number < 3, "run {number}");
                    Some(number)
                }
            })
            .unwrap();

            wait_until(|| watch.status() != WatchStatus::Running).await;

            let message = Some("run 3".to_owned());
            assert_eq!(watch.status(), WatchStatus::Panicked { message });
            assert_eq!(watch.latest().as_deref(), Some(&2));
        });
    }

    #[test]
    fn a_runtime_without_a_timer_shows_in_the_status() {
        let runtime = Builder::new_current_thread().build().unwrap();
        runtime.block_on(async {
            let watch =
                AsyncWatch::start(settings(Duration::ZERO), None, || async { Some(1) }).unwrap();

            wait_until(|| watch.status() != WatchStatus::Running).await;

            assert!(matches!(watch.status(), WatchStatus::Panicked { .. }));
            assert_eq!(watch.latest().as_deref(), Some(&1));
        });
    }

    #[test]
    fn a_watcher_needs_a_runtime_and_stops_with_it() {
        let start = || AsyncWatch::start(settings(Duration::MAX), Some(1), || async { None });
        assert!(matches!(start(), Err(TaskError::NoRuntime)));

        let runtime = Builder::new_current_thread().enable_time().build().unwrap();
        let watch = runtime.block_on(async { start().unwrap() });
        assert_eq!(watch.status(), WatchStatus::Running);
        drop(runtime);

        assert_eq!(watch.status(), WatchStatus::Stopped);
        assert_eq!(watch.latest().as_deref(), Some(&1));
    }
}
```

Append to `crates/avandar-tui-tasks/tests/private_text.rs`:

```rust
#[cfg(feature = "tokio")]
#[test]
fn async_forms_do_not_show_values_or_panics() {
    use avandar_tui_tasks::{AsyncTask, AsyncWatch, WatchSettings};

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    runtime.block_on(async {
        let mut task = AsyncTask::new();
        assert_eq!(task.start(async { MARKER }), TaskStart::Started);
        assert_silent(&task);

        let settings = WatchSettings::default();
        let watch = AsyncWatch::start(settings, Some(MARKER), || async { panic!("{MARKER}") });
        let watch = watch.unwrap();
        assert_silent(&watch);
        while watch.status() == WatchStatus::Running {
            tokio::task::yield_now().await;
        }
        assert_silent(&watch);
    });
}
```

Append to `crates/avandar-tui-tasks/tests/send_sync.rs`:

```rust
#[cfg(feature = "tokio")]
#[test]
fn async_forms_can_be_held_by_a_future_that_moves() {
    use avandar_tui_tasks::{AsyncTask, AsyncWatch};

    assert_send::<AsyncTask<OneThreadAtATime>>();
    assert_send::<AsyncWatch<u8>>();
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-tasks --all-features`

Expected: FAIL, does not compile: "unresolved import `task::AsyncTask`" and
"unresolved import `watch::AsyncWatch`".

- [ ] **Step 3: Write both forms**

The answer travels through the crate's own slot and not through tokio's
`JoinHandle`. A future that never pauses, such as an app's whole loop, gets 128
answers from tokio's handles and then none. `is_finished` has no such limit and
says when the runtime dropped the work.

In `crates/avandar-tui-tasks/src/asynchronous/mod.rs`, replace:

```rust
pub use task::AsyncTask;
pub use watch::AsyncWatch;
```

with:

```rust
use std::{future::poll_fn, task::Poll};

pub use task::AsyncTask;
pub use watch::AsyncWatch;

use crate::{
    error::TaskError,
    worker::{discard, run_caught},
};

/// Runs the app's future. A panic in it becomes a value.
async fn run_future_caught<T>(work: impl Future<Output = T>) -> Result<T, TaskError> {
    let mut work = Box::pin(work);
    let result = poll_fn(|context| {
        run_caught(|| work.as_mut().poll(context))
            .map_or_else(|error| Poll::Ready(Err(error)), |poll| poll.map(Ok))
    })
    .await;
    discard(work);
    result
}
```

In `crates/avandar-tui-tasks/src/asynchronous/task.rs`, after:

```rust
//! collects later.
```

add:

```rust

use std::{fmt, sync::Arc};

use tokio::{runtime::Handle, task::JoinHandle};

use super::run_future_caught;
use crate::{
    error::TaskError,
    slot::Slot,
    task::{TaskStart, TaskStatus},
    worker::discard,
};

/// [`Task`](crate::Task) for a future. Runs it on the current runtime.
///
/// ```
/// use avandar_tui_tasks::{AsyncTask, TaskStart, TaskStatus};
///
/// # tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(async {
/// let mut task = AsyncTask::new();
/// assert_eq!(task.start(async { 6 * 7 }), TaskStart::Started);
///
/// // In an app this is one pass of its loop.
/// let answer = loop {
///     match task.collect() {
///         TaskStatus::Pending => tokio::task::yield_now().await,
///         TaskStatus::Finished(answer) => break answer,
///         other => panic!("no answer: {other:?}"),
///     }
/// };
/// assert_eq!(answer, 42);
/// # });
/// ```
pub struct AsyncTask<T> {
    pending: Option<Run<T>>,
}

struct Run<T> {
    answer: Arc<Slot<Result<T, TaskError>>>,
    /// Missing outside a runtime. The answer says so.
    future: Option<JoinHandle<()>>,
}

impl<T: Send + 'static> AsyncTask<T> {
    /// A task with nothing started.
    #[must_use]
    pub const fn new() -> Self {
        Self { pending: None }
    }

    /// Spawns `work`, unless earlier work is pending. Outside a runtime the
    /// next [`Self::collect`] reports [`TaskError::NoRuntime`].
    pub fn start(&mut self, work: impl Future<Output = T> + Send + 'static) -> TaskStart {
        if self.pending.is_some() {
            return TaskStart::AlreadyPending;
        }
        let runtime = Handle::try_current();
        let no_runtime = runtime.is_err().then_some(Err(TaskError::NoRuntime));
        let answer = Arc::new(Slot::new(no_runtime));
        let future_answer = Arc::clone(&answer);
        let future = runtime.ok().map(|runtime| {
            runtime.spawn(async move {
                drop(future_answer.put(run_future_caught(work).await));
            })
        });
        self.pending = Some(Run { answer, future });
        TaskStart::Started
    }

    /// The result, if there is one. Not async, and never waits.
    pub fn collect(&mut self) -> TaskStatus<T> {
        let Some(run) = &self.pending else {
            return TaskStatus::Idle;
        };
        // Asked first: the answer is there before the future has ended.
        let has_ended = run.future.as_ref().is_none_or(JoinHandle::is_finished);
        let answer = match run.answer.take() {
            Some(answer) => answer,
            None if has_ended => Err(TaskError::Cancelled),
            None => return TaskStatus::Pending,
        };
        self.abort();
        match answer {
            Ok(result) => TaskStatus::Finished(result),
            Err(error) => TaskStatus::Failed(error),
        }
    }

    /// Whether work is running or its result is waiting.
    #[must_use]
    pub const fn is_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// Aborts the future and forgets its result.
    ///
    /// A finished future's ready, uncollected result is dropped on the calling
    /// thread, as in [`Task::cancel`](crate::Task::cancel). Its destructor must
    /// not block. If it panics, the hook runs there before the panic is caught.
    /// If the future is still running, the last owner drops the result.
    pub fn cancel(&mut self) {
        self.abort();
    }
}

impl<T> AsyncTask<T> {
    fn abort(&mut self) {
        if let Some(run) = self.pending.take() {
            if let Some(future) = run.future {
                future.abort();
            }
            discard(run.answer);
        }
    }
}

impl<T: Send + 'static> Default for AsyncTask<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Drop for AsyncTask<T> {
    /// Aborts without joining. The same destructor rules apply as on cancel.
    fn drop(&mut self) {
        self.abort();
    }
}

impl<T> fmt::Debug for AsyncTask<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AsyncTask")
            .field("is_pending", &self.pending.is_some())
            .finish()
    }
}
```

In `crates/avandar-tui-tasks/src/asynchronous/watch.rs`, after:

```rust
//! read.
```

add:

```rust

use std::{
    fmt,
    sync::{Arc, OnceLock},
};

use tokio::{runtime::Handle, task::JoinHandle};

use super::run_future_caught;
use crate::{
    error::TaskError,
    watch::{LatestValue, WatchSettings, WatchStatus},
};

/// [`Watch`](crate::Watch) for an async computation.
///
/// Needs the runtime's timer. Without it the computation panics, and
/// [`Self::status`] says so.
pub struct AsyncWatch<T> {
    latest: LatestValue<T>,
    /// Set by the future when the computation panicked.
    panic: Arc<OnceLock<Option<String>>>,
    future: JoinHandle<()>,
    is_stopped: bool,
}

impl<T: Send + Sync + 'static> AsyncWatch<T> {
    /// Runs `compute` at once and then every interval, on the current runtime.
    ///
    /// `initial` is what readers see before the first run ends. `None` from
    /// `compute` keeps the value there is.
    ///
    /// # Errors
    ///
    /// [`TaskError::NoRuntime`] outside a runtime.
    pub fn start<Compute, Run>(
        settings: WatchSettings,
        initial: Option<T>,
        compute: Compute,
    ) -> Result<Self, TaskError>
    where
        Compute: FnMut() -> Run + Send + 'static,
        Run: Future<Output = Option<T>> + Send + 'static,
    {
        let runtime = Handle::try_current().map_err(|_| TaskError::NoRuntime)?;
        let latest = LatestValue::new(initial);
        let panic = Arc::new(OnceLock::new());
        let runs = compute_forever(settings, latest.clone(), compute);
        let future_panic = Arc::clone(&panic);
        let future = runtime.spawn(async move {
            if let Err(TaskError::Panicked { message }) = run_future_caught(runs).await {
                let _ = future_panic.set(message);
            }
        });
        Ok(Self {
            latest,
            panic,
            future,
            is_stopped: false,
        })
    }

    /// The latest value.
    #[must_use]
    pub fn latest(&self) -> Option<Arc<T>> {
        self.latest.latest()
    }

    /// A handle to the latest value, for another thread or future.
    #[must_use]
    pub fn reader(&self) -> LatestValue<T> {
        self.latest.clone()
    }

    /// Whether the computation still runs. It is stopped as well when its
    /// runtime is gone.
    #[must_use]
    pub fn status(&self) -> WatchStatus {
        self.current_status()
    }

    /// Aborts the computation. `stop_wait` is not used.
    pub fn stop(&mut self) {
        self.abort();
    }
}

/// Runs never overlap: the next one starts an interval after this one ended.
async fn compute_forever<T, Run>(
    settings: WatchSettings,
    values: LatestValue<T>,
    mut compute: impl FnMut() -> Run + Send,
) where
    T: Send + Sync,
    Run: Future<Output = Option<T>> + Send,
{
    loop {
        if let Some(value) = compute().await {
            values.publish(value);
        }
        tokio::time::sleep(settings.interval).await;
    }
}

impl<T> AsyncWatch<T> {
    fn current_status(&self) -> WatchStatus {
        // Asked first: the message is there before the future has ended.
        let has_ended = self.is_stopped || self.future.is_finished();
        match self.panic.get() {
            Some(message) => WatchStatus::Panicked {
                message: message.clone(),
            },
            None if has_ended => WatchStatus::Stopped,
            None => WatchStatus::Running,
        }
    }

    fn abort(&mut self) {
        self.is_stopped = true;
        self.future.abort();
    }
}

impl<T> Drop for AsyncWatch<T> {
    fn drop(&mut self) {
        self.abort();
    }
}

impl<T> fmt::Debug for AsyncWatch<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AsyncWatch")
            .field("status", &self.current_status())
            .finish()
    }
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-tasks --all-features`

Expected: PASS, 158 tests in the crate, 10 in `private_text`, 21 in
`process_children`, 6 in `send_sync`, 4 in `settings`, 12 in the docs.

- [ ] **Step 5: Commit**

```sh
cargo fmt -p avandar-tui-tasks
git add Cargo.toml Cargo.lock crates/avandar-tui-tasks
git commit -m "feat(tasks): add a task and a watcher for apps on tokio"
```

### Task 8: `AsyncProcess`

**Files:**

- Create: `src/asynchronous/process.rs`, `tests/async_process.rs`
- Change: `src/lib.rs`, `src/asynchronous/mod.rs`, `src/process/mod.rs`,
  `src/process/board.rs`, `tests/private_text.rs`, `tests/send_sync.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/avandar-tui-tasks/tests/async_process.rs`:

```rust
//! Real children of an app that runs on tokio.

#![cfg(all(feature = "process", feature = "tokio"))]

mod common;

use std::{thread, time::Duration};

use avandar_tui_tasks::{AsyncProcess, ProcessError, ProcessSettings, ProcessStream, StreamMode};
use common::{Family, LONG, Listener, fixture};
use tokio::runtime::{Builder, Runtime};

fn create_runtimes() -> [Runtime; 2] {
    [Builder::new_current_thread(), Builder::new_multi_thread()]
        .map(|mut builder| builder.build().unwrap())
}

/// Settings whose waits a test only runs into when it has failed.
fn patient() -> ProcessSettings {
    let mut settings = ProcessSettings::default();
    settings.stream_grace = LONG;
    settings.cleanup_budget = LONG;
    settings
}

fn lines_from_stdout() -> ProcessSettings {
    let mut settings = patient();
    settings.stdout = StreamMode::Lines;
    settings
}

/// Accepts a child and its grandchild on a thread, so the runtime goes on.
async fn accept_family(listener: Listener) -> Family {
    let family = thread::spawn(move || Family::accept(&listener));
    while !family.is_finished() {
        tokio::task::yield_now().await;
    }
    family.join().unwrap()
}

#[test]
fn lines_come_first_and_the_result_after_them() {
    for runtime in create_runtimes() {
        runtime.block_on(async {
            let command = fixture(&["write", "one\ntwo", "error"]);
            let mut process = AsyncProcess::spawn(command, lines_from_stdout()).unwrap();

            let mut lines = Vec::new();
            while let Some(line) = process.next_line().await {
                assert_eq!(line.stream, ProcessStream::Stdout);
                lines.push(line.text);
            }
            let output = process.finish().await.unwrap();

            assert_eq!(lines, ["one", "two"]);
            assert!(output.status.success());
            assert_eq!(output.stderr, b"error");
        });
    }
}

#[test]
fn a_reader_that_was_dropped_loses_no_line() {
    for runtime in create_runtimes() {
        runtime.block_on(async {
            let listener = Listener::new();
            let address = listener.address();
            let command = fixture(&["parent", &address, "quiet"]);
            let mut process = AsyncProcess::spawn(command, lines_from_stdout()).unwrap();
            assert!(process.child_pid().is_some());
            let mut family = Family::accept(&listener);
            assert_eq!(process.next_line().await.unwrap().text, "child");

            // Nothing was written yet, so this reader gives up.
            {
                let reader = std::pin::pin!(process.next_line());
                assert!(poll_once(reader).await.is_none());
            }
            family.child.write_line();

            let line = process.next_line().await.unwrap();
            assert_eq!(line.text, "child was told to write");
            family.child.end_normally();
            assert_eq!(process.next_line().await, None);
            assert!(process.finish().await.is_ok());
            family.wait_until_gone();
        });
    }
}

/// The future's answer, if it has one right now.
async fn poll_once<Answer>(mut future: impl Future<Output = Answer> + Unpin) -> Option<Answer> {
    use std::{future::poll_fn, pin::Pin, task::Poll};

    poll_fn(|context| {
        Poll::Ready(match Pin::new(&mut future).poll(context) {
            Poll::Ready(answer) => Some(answer),
            Poll::Pending => None,
        })
    })
    .await
}

#[test]
fn a_timeout_ends_an_async_run() {
    for runtime in create_runtimes() {
        runtime.block_on(async {
            let listener = Listener::new();
            let mut settings = patient();
            settings.timeout = Some(Duration::from_millis(1));
            let command = fixture(&["hold", &listener.address(), "child"]);

            let error = AsyncProcess::spawn(command, settings)
                .unwrap()
                .finish()
                .await;

            assert!(matches!(error, Err(ProcessError::TimedOut { .. })));
        });
    }
}

#[test]
fn a_drop_ends_the_child_and_what_it_started() {
    for runtime in create_runtimes() {
        let listener = Listener::new();
        let command = fixture(&["parent", &listener.address(), "loud"]);
        let _guard = runtime.enter();
        let process = AsyncProcess::spawn(command, patient()).unwrap();
        let mut family = Family::accept(&listener);
        assert!(family.child.is_alive() && family.grandchild.is_alive());

        drop(process);

        family.wait_until_gone();
    }
}

#[test]
fn an_aborted_future_ends_the_process_it_holds() {
    for runtime in create_runtimes() {
        runtime.block_on(async {
            let listener = Listener::new();
            let command = fixture(&["parent", &listener.address(), "loud"]);
            let run = tokio::spawn(async {
                AsyncProcess::spawn(command, patient())
                    .unwrap()
                    .finish()
                    .await
            });
            let mut family = accept_family(listener).await;

            run.abort();

            assert!(run.await.unwrap_err().is_cancelled());
            family.wait_until_gone();
        });
    }
}

#[test]
fn a_dropped_runtime_ends_the_processes_its_futures_hold() {
    for runtime in create_runtimes() {
        let listener = Listener::new();
        let command = fixture(&["parent", &listener.address(), "loud"]);
        let _run = runtime.spawn(async {
            AsyncProcess::spawn(command, patient())
                .unwrap()
                .finish()
                .await
        });
        let mut family = runtime.block_on(accept_family(listener));

        drop(runtime);

        family.wait_until_gone();
    }
}

#[test]
fn an_async_process_needs_a_runtime() {
    let error = AsyncProcess::spawn(fixture(&["exit", "0"]), patient()).unwrap_err();

    assert!(matches!(error, ProcessError::NoRuntime));
}
```

In `crates/avandar-tui-tasks/tests/private_text.rs`, after:

```rust
            assert_silent_error(&error);
        }
    }
```

add:

```rust

    #[cfg(feature = "tokio")]
    #[test]
    fn async_processes_do_not_show_their_command() {
        use avandar_tui_tasks::AsyncProcess;

        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        runtime.block_on(async {
            let command = fixture(&["write", MARKER, MARKER]);
            assert_silent(&AsyncProcess::spawn(command, create_settings()).unwrap());
        });
    }
```

In `crates/avandar-tui-tasks/tests/send_sync.rs`, after:

```rust
    assert_send::<AsyncWatch<u8>>();
```

add:

```rust
    #[cfg(feature = "process")]
    assert_send::<avandar_tui_tasks::AsyncProcess>();
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-tasks --all-features`

Expected: FAIL, three test programs do not compile: "unresolved import
`avandar_tui_tasks::AsyncProcess`" and "cannot find type `AsyncProcess` in crate
`avandar_tui_tasks`".

- [ ] **Step 3: Write it on top of `Process`**

A reader takes lines straight from the board, so a dropped `next_line` has taken
nothing. `Notify` keeps one wake-up for a reader that comes late.

In `crates/avandar-tui-tasks/src/lib.rs`, after:

```rust
mod worker;

```

add:

```rust
#[cfg(all(feature = "tokio", feature = "process"))]
pub use asynchronous::AsyncProcess;
```

In `crates/avandar-tui-tasks/src/asynchronous/mod.rs`, before:

```rust
mod task;
```

add:

```rust
#[cfg(feature = "process")]
mod process;
```

In `crates/avandar-tui-tasks/src/asynchronous/mod.rs`, before:

```rust
pub use task::AsyncTask;
```

add:

```rust
#[cfg(feature = "process")]
pub use process::AsyncProcess;
```

Create `crates/avandar-tui-tasks/src/asynchronous/process.rs`:

```rust
//! A child that belongs to an async app.

use std::{fmt, process::Command, sync::Arc, time::Instant};

use tokio::{
    runtime::Handle,
    sync::{Notify, oneshot},
};

use crate::{
    cancel::CancelToken,
    process::{
        Process, ProcessError, ProcessLine, ProcessOutput, ProcessSettings,
        board::{Board, NextLine},
        run::drive,
    },
};

/// [`Process`] for async code.
///
/// It is a [`Process`], driven on one thread of tokio's blocking pool: limits,
/// timeouts, cleanup and errors are the same. Dropping it, or a future that
/// holds it, cancels the run. The thread starts the cleanup within 25 ms and
/// waits at most the cleanup budget, and a reaper goes on with what is left.
///
/// A runtime that is dropped waits for its blocking threads, so drop this
/// before the runtime. `shutdown_background` does not wait: an app that uses
/// it finishes its processes first.
pub struct AsyncProcess {
    board: Arc<Board>,
    cancel: CancelToken,
    has_news: Arc<Notify>,
    result: oneshot::Receiver<Result<ProcessOutput, ProcessError>>,
}

impl AsyncProcess {
    /// Starts `command` as [`Process::spawn`] does. The timeout starts now.
    ///
    /// # Errors
    ///
    /// [`ProcessError::NoRuntime`] outside a runtime, or
    /// [`ProcessError::Start`].
    pub fn spawn(command: Command, settings: ProcessSettings) -> Result<Self, ProcessError> {
        let runtime = Handle::try_current().map_err(|_| ProcessError::NoRuntime)?;
        let process = Process::spawn(command, settings, Instant::now())?;
        let board = Arc::clone(process.board());
        let cancel = CancelToken::new();
        let has_news = Arc::new(Notify::new());
        let (sender, result) = oneshot::channel();
        let driver = Driver {
            process,
            cancel: cancel.clone(),
            sender,
            has_news: NotifyOnDrop(Arc::clone(&has_news)),
        };
        runtime.spawn_blocking(move || driver.run());
        Ok(Self {
            board,
            cancel,
            has_news,
            result,
        })
    }

    /// As [`Process::child_pid`].
    #[must_use]
    pub fn child_pid(&self) -> Option<u32> {
        self.board.child_id()
    }

    /// The next line, or `None` once every stream has ended. Dropping this
    /// future loses no line.
    pub async fn next_line(&mut self) -> Option<ProcessLine> {
        loop {
            match self.board.next_line() {
                NextLine::Line(line) => return Some(line),
                NextLine::Over => return None,
                // News that came since the look above ends this at once.
                NextLine::NotYet => self.has_news.notified().await,
            }
        }
    }

    /// Waits for the end of the run. Lines nobody read are dropped.
    ///
    /// # Errors
    ///
    /// As [`run_process`](crate::run_process): after `CleanupIncomplete` a
    /// reaper goes on. [`ProcessError::Cancelled`] when the runtime went away
    /// first.
    pub async fn finish(mut self) -> Result<ProcessOutput, ProcessError> {
        let result = (&mut self.result).await;
        result.unwrap_or(Err(ProcessError::Cancelled))
    }
}

impl Drop for AsyncProcess {
    /// Cancels, never waits, and claims nothing.
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

impl fmt::Debug for AsyncProcess {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AsyncProcess")
            .field("child_pid", &self.child_pid())
            .field("state", &self.board.known().child)
            .finish_non_exhaustive()
    }
}

/// What the blocking thread works on. The fields are dropped in this order,
/// so whoever waits for a line hears of every way out, also of a runtime that
/// never ran this.
struct Driver {
    process: Process,
    cancel: CancelToken,
    sender: oneshot::Sender<Result<ProcessOutput, ProcessError>>,
    has_news: NotifyOnDrop,
}

impl Driver {
    fn run(mut self) {
        let result = drive(&mut self.process, &self.cancel, || {
            self.has_news.0.notify_one();
        });
        drop(self.sender.send(result));
    }
}

struct NotifyOnDrop(Arc<Notify>);

impl Drop for NotifyOnDrop {
    fn drop(&mut self) {
        self.0.notify_one();
    }
}
```

In `crates/avandar-tui-tasks/src/process/board.rs`, after:

```rust
        self.stdout.is_open || self.stderr.is_open
    }
```

add:

```rust
}

/// What a reader that waits for lines finds.
#[cfg(feature = "tokio")]
pub enum NextLine {
    Line(ProcessLine),
    NotYet,
    /// Every stream has ended, or nobody reads them any more.
    Over,
```

In `crates/avandar-tui-tasks/src/process/board.rs`, after:

```rust
        (lines.into(), num_dropped_lines)
```

add:

```rust
    }

    /// The oldest line that waits.
    #[cfg(feature = "tokio")]
    pub fn next_line(&self) -> NextLine {
        let mut state = self.lock();
        match state.lines.pop_front() {
            Some(line) => NextLine::Line(line),
            None if state.is_closed || !state.are_streams_open() => NextLine::Over,
            None => NextLine::NotYet,
        }
```

In `crates/avandar-tui-tasks/src/process/mod.rs`, replace:

```rust
mod board;
```

with:

```rust
pub(crate) mod board;
```

In `crates/avandar-tui-tasks/src/process/mod.rs`, replace:

```rust
mod run;
```

with:

```rust
pub(crate) mod run;
```

In `crates/avandar-tui-tasks/src/process/mod.rs`, before:

```rust
    /// Decides what comes next and tells the keeper.
```

add:

```rust
    /// What the threads of this run know.
    #[cfg(feature = "tokio")]
    pub(crate) const fn board(&self) -> &Arc<Board> {
        &self.board
    }

```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-tasks --all-features`

Expected: PASS, 158 tests in the crate, 7 in `async_process`, 11 in
`private_text`, 21 in `process_children`, 6 in `send_sync`, 4 in `settings`, 12
in the docs.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-tasks
git commit -m "feat(tasks): follow a child from async code"
```

### Task 9: The umbrella

**Files:**

- Create: `crates/avandar-tui-kit/tests/tasks.rs`
- Change: `crates/avandar-tui-kit/Cargo.toml`,
  `crates/avandar-tui-kit/src/lib.rs`, `crates/avandar-tui-tasks/Cargo.toml`,
  and `Cargo.toml` and `README.md` in the root
- Change: `Cargo.lock`, by the first build

- [ ] **Step 1: Write the failing test**

Create `crates/avandar-tui-kit/tests/tasks.rs`:

```rust
//! The umbrella's features for background work reach the tasks crate.
#![cfg(feature = "tasks")]

use avandar_tui_kit::tasks::{Task, TaskStart};

#[test]
fn umbrella_tasks_reexport_is_usable() {
    let mut task = Task::new();
    assert_eq!(task.start(|_token| 1), TaskStart::Started);
    assert!(task.is_pending());
}

#[cfg(feature = "process")]
#[test]
fn the_process_feature_brings_child_processes() {
    use avandar_tui_kit::tasks::{Process, ProcessSettings};

    let command = std::process::Command::new("avandar-tui-kit-no-such-program");
    let now = std::time::Instant::now();
    assert!(Process::spawn(command, ProcessSettings::default(), now).is_err());
}

#[cfg(feature = "tokio")]
#[test]
fn the_tokio_feature_brings_the_async_forms() {
    use avandar_tui_kit::tasks::{AsyncTask, TaskError, TaskStatus};

    let mut task = AsyncTask::new();
    assert_eq!(task.start(async { 1 }), TaskStart::Started);
    assert!(matches!(
        task.collect(),
        TaskStatus::Failed(TaskError::NoRuntime)
    ));
}
```

- [ ] **Step 2: Run it**

Run: `cargo test -p avandar-tui-kit --features tasks,process,tokio`

Expected: FAIL: "the package 'avandar-tui-kit' does not contain these features:
process, tasks, tokio".

- [ ] **Step 3: Add the features**

The umbrella depends on the crate, so the crate can no longer be
`publish = false`: CI packages both together.

In `Cargo.toml`, before:

```toml
# The rendering library every crate here builds on.
```

add:

```toml
avandar-tui-tasks = { path = "crates/avandar-tui-tasks", version = "0.1.0" }
```

In `crates/avandar-tui-kit/Cargo.toml`, after:

```toml
mouse = ["dep:ratatui-mouse"]
```

add:

```toml
tasks = ["dep:avandar-tui-tasks"]
# Parts of `tasks` that bring a dependency of their own.
process = ["tasks", "avandar-tui-tasks/process"]
tokio = ["tasks", "avandar-tui-tasks/tokio"]
```

In `crates/avandar-tui-kit/Cargo.toml`, after:

```toml
[dependencies]
```

add:

```toml
avandar-tui-tasks = { workspace = true, optional = true }
```

In `crates/avandar-tui-kit/src/lib.rs`, before:

```rust
/// Mouse reporting, selection, and pane routing.
```

add:

```rust
/// Background work: tasks, watchers, debouncers and job lanes. Child processes
/// with the `process` feature, and async forms with `tokio`.
#[cfg(feature = "tasks")]
pub use avandar_tui_tasks as tasks;

```

In `crates/avandar-tui-tasks/Cargo.toml`, replace:

```toml
description = "Background work for terminal apps: cancellable tasks, watchers, debouncers and job lanes."
```

with:

```toml
description = "Background work for terminal apps: cancellable tasks, watchers, debouncers, job lanes and child processes."
```

In `crates/avandar-tui-tasks/Cargo.toml`, delete:

```toml
# Not a complete capability yet: child processes and the async forms are
# missing. Nothing takes this crate from a registry until they are here.
publish = false
```

In `README.md`, after:

```markdown
| [`ratatui-mouse`](crates/ratatui-mouse/README.md) | `mouse` | Mouse reporting, hit areas, text selection, and mouse input for embedded panes |
```

add:

```markdown
| [`avandar-tui-tasks`](crates/avandar-tui-tasks/README.md) | `tasks`, with `process` and `tokio` for more | Background work: tasks, watchers, debouncers, job lanes, child processes, and forms of them for tokio |
```

- [ ] **Step 4: Run it again**

Run: `cargo test -p avandar-tui-kit --features tasks,process,tokio`

Expected: PASS, 3 tests in `tasks`.

- [ ] **Step 5: Commit**

```sh
git add Cargo.toml Cargo.lock README.md crates/avandar-tui-kit crates/avandar-tui-tasks
git commit -m "feat(kit): bring background work into the umbrella"
```

### Task 10: Finish

**Files:**

- Change: `crates/avandar-tui-tasks/README.md`,
  `crates/avandar-tui-tasks/src/lib.rs`,
  `crates/avandar-tui-tasks/src/process/mod.rs`, `docs/tasks.md`,
  `docs/architecture.md`
- Delete: `docs/plans/m6-tasks-process.md`

- [ ] **Step 1: Write the docs**

The pattern for a child that outlives the app is an example in the docs of the
`process` module, compiled and not run. No code of the crate stands behind it.

In `crates/avandar-tui-tasks/README.md`, replace:

```markdown
Background work for terminal apps, on plain threads. The app owns its event
loop: it starts work, goes on drawing, and collects what is there on each pass.
Nothing it calls on that path waits for background work.

It has no dependencies, draws nothing, and is of use to any program with a
loop. If your app already runs on an async runtime and never blocks its
drawing, you may not need it.
```

with:

```markdown
Background work for terminal apps on plain threads, on tokio, and in child
processes. The app owns its event loop. It starts work, goes on drawing, and
collects what is there on each pass without waiting for background work.

Without features it has no dependencies. It draws nothing and is of use to any
program with a loop.
```

In `crates/avandar-tui-tasks/README.md`, after:

```markdown
| Keep what was typed before its question is ready | `InputQueue` |
```

add:

```markdown
| Run a program, read what it writes, and end it with all it started | `Process`, `run_process` |
| Do the same for a future | `AsyncTask`, `AsyncWatch`, `AsyncProcess` |
```

In `crates/avandar-tui-tasks/README.md`, before:

```markdown
## What holds everywhere
```

add:

```markdown
## Features

None is on by default.

| Feature | Adds | Brings |
| --- | --- | --- |
| `process` | `Process`, `run_process` and their types | `rustix` on Unix, `process-wrap` on Windows |
| `tokio` | `AsyncTask` and `AsyncWatch`, and with `process` also `AsyncProcess` | `tokio`, on the runtime your app already has |

## Child processes

A `Process` owns its child and everything the child starts. It reads both
outputs all the time, whole or line by line, with a limit on what it keeps. A
timeout, a `kill` or a drop ends the child and what it started, and so does the
child's own end.

- **Finished means gone.** The result comes only on evidence: the system's list
  of processes on Unix, a job object's count on Windows. When the cleanup
  budget ends without it, the error says what is left and carries the run's
  output, and `kill` tries again.
- **A failing exit status is a result**, not an error.
- **No shell, and no terminal to ask on.** Give a program that may prompt its
  "never prompt" option, or a timeout.
- **On Unix a program can leave**, by making a process group of its own. It is
  then not ended.
- **A child that should outlive the app** is started with
  `std::process::Command`. The docs of the `process` module show how.

Your app must not collect children it did not start, and must not ignore
`SIGCHLD`.

```

In `crates/avandar-tui-tasks/README.md`, replace:

```markdown
- **Private text stays out of print.** This covers input in an `InputQueue`,
  failure notes and panic messages. `Debug` shows typed input as a count, and
  `Debug` and errors show notes and panic messages as lengths. Values you hand
  over, such as a job's request, a task's result or a debounced value, print
  through their own `Debug`, and a `String` prints in full.
```

with:

```markdown
- **Private text stays out of print.** `Debug` shows typed input in an
  `InputQueue` as a count. For failure notes, panic messages and a child's
  input, output and lines, `Debug` and errors show at most the lengths.
  They omit the command, its arguments, directory and environment. Values you
  hand over, such as a job's request, a task's result or a debounced value,
  print through their own `Debug`, and a `String` prints in full.
```

In `crates/avandar-tui-tasks/src/lib.rs`, replace:

```rust
//! Background work for terminal apps, on plain threads.
```

with:

```rust
//! Background work for terminal apps: on plain threads, on tokio, and in child
//! processes.
```

In `crates/avandar-tui-tasks/src/lib.rs`, after:

```rust
//! | Keep what was typed before its question is ready | [`InputQueue`] |
```

add:

```rust
//! | Run a program, read what it writes, and end it with all it started | `Process`, `run_process` |
//! | Do the first, the third or the last on tokio | `AsyncTask`, `AsyncWatch`, `AsyncProcess` |
//!
//! # Features
//!
//! None is on by default, and the crate then uses the standard library alone.
//!
//! | Feature | Adds |
//! | --- | --- |
//! | `process` | `Process`, `run_process` and their types |
//! | `tokio` | `AsyncTask` and `AsyncWatch`, and with `process` also `AsyncProcess` |
```

In `crates/avandar-tui-tasks/src/lib.rs`, replace:

```rust
//!   one per start, [`Watch`] one, [`JobLanes`] one per running job.
```

with:

```rust
//!   one per start, [`Watch`] one, [`JobLanes`] one per running job, and
//!   `Process` one that owns the child, one for each output it reads and one
//!   while it writes input.
```

In `crates/avandar-tui-tasks/src/lib.rs`, replace:

```rust
//! - `Debug` and `Display` never show input in an [`InputQueue`], failure
//!   notes or panic messages. Typed input appears as a count, notes and panic
//!   messages as lengths. Values you hand over, such as a job's request, a
//!   task's result or a debounced value, print through their own `Debug`, and a
//!   `String` prints in full.
```

with:

```rust
//! - `Debug` shows typed input in an [`InputQueue`] as a count. `Debug`,
//!   `Display` and errors show at most the lengths of failure notes, panic
//!   messages and a child's input, output and lines. They omit the command,
//!   its arguments, directory and environment. Values you hand over, such as
//!   a job's request, a task's result or a debounced value, print through
//!   their own `Debug`, and a `String` prints in full.
```

In `crates/avandar-tui-tasks/src/process/mod.rs`, after:

```rust
//! ended when it runs too long, and whatever it started is ended with it.
```

add:

```rust
//!
//! [`Process`] is polled on each pass of the app's loop. [`run_process`] waits
//! for the result, for work that already has a thread. With the `tokio`
//! feature there is `AsyncProcess` as well.
//!
//! ```
//! use std::{process::Command, thread, time::Instant};
//!
//! use avandar_tui_tasks::{Process, ProcessSettings, ProcessStatus, StreamMode};
//!
//! # fn main() -> Result<(), avandar_tui_tasks::ProcessError> {
//! let mut command = Command::new("rustc");
//! command.arg("--version");
//! let mut settings = ProcessSettings::default();
//! settings.stderr = StreamMode::Lines;
//! # // This example is also a test, which has to pass on a machine that is busy.
//! # settings.cleanup_budget = std::time::Duration::from_secs(600);
//!
//! let mut process = Process::spawn(command, settings, Instant::now())?;
//! // In an app this is one pass of its loop.
//! let output = loop {
//!     let report = process.poll(Instant::now());
//!     for line in report.lines {
//!         println!("{}", line.text); // the child's own text: clean it before drawing
//!     }
//!     match report.status {
//!         ProcessStatus::Finished(output) => break output,
//!         ProcessStatus::Failed(error) => return Err(error),
//!         _ => thread::yield_now(), // draw, and wait for input
//!     }
//! };
//! assert!(output.status.success());
//! # Ok(())
//! # }
//! ```
//!
//! # What ends with the child
//!
//! Everything attached to it: its process group on Unix, and its job object on
//! Windows. What the child starts is attached, unless it makes a group or a
//! session of its own, which only Unix allows. That is then not counted and
//! never signaled.
//!
//! A run is over when the child has ended and its streams are closed or were
//! open for the `stream_grace`, or because of a timeout, a [`Process::kill`]
//! or a drop. Then everything attached is ended, also after a normal end.
//!
//! # What counts as gone
//!
//! Only evidence does: the system's own list of processes on Unix, and the
//! job's count on Windows. A result other than [`ProcessError::Lost`] and
//! [`ProcessError::CleanupIncomplete`] means that nothing attached is left.
//! The second says that the budget ran out without evidence. It carries what
//! the run came to, the processes stay owned, and [`Process::kill`] tries
//! again.
//!
//! An app must not collect children it did not start and must not ignore
//! `SIGCHLD`. Either loses the child.
//!
//! When the app itself is killed, Windows ends the job with everything in it.
//! On Unix children go on until they write to a closed stream.
//!
//! # Children that may ask something
//!
//! No shell is involved, and the child has no terminal to ask on. On Unix it is
//! stopped by the system when it tries. Give such a program its "never prompt"
//! option, or a timeout.
//!
//! # Children that outlive the app
//!
//! They are not for this module. Start them with [`std::process::Command`]
//! alone, from the app itself: what an owned child starts is attached to it.
//!
//! ```no_run
//! use std::{fs::File, process::{Command, Stdio}, thread};
//!
//! # fn main() -> std::io::Result<()> {
//! let log = File::create("update.log")?;
//! let mut command = Command::new("updater");
//! command.stdin(Stdio::null()).stdout(log.try_clone()?).stderr(log);
//! #[cfg(unix)]
//! std::os::unix::process::CommandExt::process_group(&mut command, 0);
//! // DETACHED_PROCESS and CREATE_NEW_PROCESS_GROUP.
//! #[cfg(windows)]
//! std::os::windows::process::CommandExt::creation_flags(&mut command, 0x8 | 0x200);
//! let mut child = command.spawn()?;
//!
//! // Collects the status for as long as the app runs. Without this an ended
//! // child stays in the process table until the app exits.
//! thread::spawn(move || child.wait());
//! # Ok(())
//! # }
//! ```
//!
//! Let the child write its progress to a file, with its process id and the time
//! it started. The next run of the app reads that file, and trusts a "running"
//! in it only while that process exists.
```

In `docs/tasks.md`, replace:

```markdown
`avandar-tui-tasks` runs what a terminal app must not wait for. The app keeps
its loop. It starts work, goes on drawing, and on each pass collects what is
there. The crate's types and their contracts are in its rustdoc. This page says
```

with:

```markdown
`avandar-tui-tasks` runs what a terminal app must not wait for: on threads, on
tokio, and in child processes. The app keeps its loop. It starts work, goes on
drawing, and on each pass collects what is there. The crate's types and their contracts are in its rustdoc. This page says
```

In `docs/tasks.md`, after:

```markdown
| Let people type ahead of the next question | `InputQueue` | The question and its frame |
```

add:

```markdown
| Run a program and follow it from the loop | `Process` | The command, and what its output means |
| Run a program inside work that has a thread already | `run_process` | The same |
| Do one of these on the runtime it already has | `AsyncTask`, `AsyncWatch`, `AsyncProcess` | The runtime |
```

In `docs/tasks.md`, replace:

```markdown
   `Watch::latest`.
```

with:

```markdown
   `Watch::latest`, `Process::poll`.
```

In `docs/tasks.md`, replace:

```markdown
- **Private text stays private.** Input in an `InputQueue` appears in `Debug`
  as a count, and failure notes and panic messages appear in `Debug`, `Display`
  and errors as lengths. Values the app hands over print through the app's own
  `Debug`.
```

with:

```markdown
- **Private text stays private.** Input in an `InputQueue` appears in `Debug`
  as a count. `Debug`, `Display` and errors show at most the lengths of failure
  notes, panic messages and a child's input, output and lines. They omit the
  command, its arguments, directory and environment. Values the app hands
  over print through the app's own `Debug`.
```

In `docs/tasks.md`, before:

```markdown
## Panic hooks
```

add:

```markdown
## Child processes

A `Process` owns its child and everything attached to it. Attached means in the
child's process group on Unix and in its job object on Windows. A program can
leave the group on Unix by making its own. It is then neither counted nor
signaled.

**One thread owns the child**, the keeper. Looking, signaling, asking who is
left and collecting happen there and nowhere else, so none of them overlap and
no signal can follow the collection, after which the id may belong to somebody
else. `poll` and `kill` only leave an order and read what the keeper found.

| The last look says | The run |
| --- | --- |
| The child is alive | Goes on, or signals once it has to end |
| It ended and is still ours | Ends what is attached, then collects the child |
| Nothing clear | Asks again. For a whole cleanup budget, that ends the run |
| Something else collected it | Is lost. Nothing is signaled any more |

**From the child's end to the result:**

1. The child is left uncollected, which keeps its id and its group's id taken.
2. Streams that are still open get the `stream_grace`.
3. Everything attached is ended, after a normal end too.
4. The system is asked who is left. While somebody is, or the answer is not
   conclusive, step 3 is done again every 15 ms.
5. On evidence that nobody is left the child is collected and the result is
   there. A stream that is open even now is held by something that left the
   group. It gets one more second.

**The evidence is a list, not the answer to a signal.** Linux reports success
for a signal to a group that has only its ended child left, and also when the
one survivor belongs to another user. macOS says "not permitted" in both cases.
So on Unix the system's list of processes is read, with `ps` on macOS and from
`/proc` on Linux, and has to show nobody twice, because a list is not read in
one instant. A job object counts its processes itself, so on Windows one look
is enough. A late list counts like any other. On a busy machine `ps` takes
seconds, but only members of a group start new ones, so a group that was empty
once stays empty.

**A budget that runs out is an error**, `CleanupIncomplete`, never a finished
run. It says what is left and carries what the run came to. The keeper goes on,
down to once a second, and `kill` starts over with a whole budget. After a drop
the keeper goes on in the same way, as a reaper nobody waits for.

A child that should outlive the app is not for this crate. The docs of the
`process` module show how to start one.

## On tokio

The async forms are types of their own. `AsyncTask` and `AsyncWatch` spawn on
the current runtime and are read without waiting, like the thread forms.
Cancelling or dropping a finished `AsyncTask` drops its uncollected result
on the calling thread. As for `Task`, the destructor must not block. If it
panics, the hook runs on that thread before the panic is caught.
`AsyncProcess` is a `Process` that one thread of tokio's blocking pool polls, so
limits, cleanup and errors are the same code. An app drops it before the
runtime: a runtime that is dropped waits for its blocking threads.

```

In `docs/tasks.md`, replace:

```markdown
Layers 1 and 2 of [testing.md](testing.md): the crate neither reads nor writes
a terminal. No test sleeps. Threads meet through channels and tokens, and time
is an `Instant` the test makes up. One lane test uses the real clock, to check
that a drop waits at least its limit. The slot's test has two producers and a
taker at full speed, and checks that no request is lost, doubled or split.
```

with:

````markdown
Layers 1, 2 and 7 of [testing.md](testing.md): the crate neither reads nor
writes a terminal. No test sleeps. Threads meet through channels and tokens,
and pure tests supply their own `Instant`. One lane test uses the real clock
to check that a drop waits at least its limit. The slot's test has two
producers and a taker at full speed, and checks that no request is lost,
doubled or split.

The child in the tests is `examples/process_fixture.rs` on every platform, so
none needs a shell. The child and the grandchild it starts each hold a
connection to the test, and a process is gone when its connection closes. Cargo
builds examples for `cargo test`, but not when a test's name stands before the
`--`. Put it behind:

```sh
cargo test -p avandar-tui-tasks --all-features -- process::
```

The keeper talks to the system through a private trait. A fake behind it plays
answers and writes down the order of calls, and a gate in front of a real child
makes an incomplete cleanup repeatable. Two tests need a second user, for a
survivor that a signal does not reach. They run in CI on macOS, where the user
can become root. On Linux they run by hand, in a container that allows it:

```sh
docker run --rm --init -v "$PWD":/source:ro -w /source \
  -e CI=1 -e CARGO_HOME=/tmp/cargo -e CARGO_TARGET_DIR=/tmp/target \
  rust:1.88-bookworm sh -c '
    apt-get update -q && apt-get install -qy sudo && useradd tester &&
    echo "tester ALL=(ALL) NOPASSWD: ALL" > /etc/sudoers.d/tester &&
    su tester -c "export PATH=$PATH; sudo -n true &&
      cargo test --locked -p avandar-tui-tasks --all-features -- another_user"'
```
````

In `docs/architecture.md`, replace:

```markdown
├── avandar-tui-tasks/  background work on threads: tasks, watchers, debouncers, jobs
```

with:

```markdown
├── avandar-tui-tasks/  background work: tasks, watchers, debouncers, jobs, child processes
```

In `docs/architecture.md`, replace:

```markdown
The crate uses the standard library alone. It is not published and not in the
umbrella until it can also run child processes.
```

with:

```markdown
Without features the crate uses the standard library alone. `process` adds
[child processes](tasks.md#child-processes), and `tokio` adds async forms, which
are the same parts on the app's own runtime. The umbrella passes both on under
the same names.

A child belongs to one thread, the keeper. It alone looks at the child, signals
it and collects it, and follows orders that are left on a board for it. Two
pure files hold the judgment: `decision.rs` says when a run is over and what it
came to, and `group/table.rs` reads the system's list of processes. The files
under `group/` are the only ones with platform branches. On Unix they use
`rustix`, and on Windows `process-wrap`, so neither is compiled where the other
is, and no type of them is public.
```

- [ ] **Step 2: Run the mechanical checks**

Run:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps
just lint-targets
./scripts/ci/check-features.sh
```

Expected: all succeed. `avandar-tui-tasks` has 158 tests in the crate, 49 from
outside it and 14 in its docs. `check-features.sh` checks it with no feature,
with `process`, with `tokio` and with both, and the umbrella with `tasks`,
`process` and `tokio`. If one fails, fix what it reports, then run all of them
again.

- [ ] **Step 3: Check what comes along**

```sh
cargo tree -p avandar-tui-tasks -e normal
cargo tree -p avandar-tui-tasks -e normal --all-features --prefix none --format '{p}' | cut -d ' ' -f 1 | sort -u
cargo tree -p avandar-tui-tasks -e normal --all-features --prefix none --format '{p}' --target x86_64-pc-windows-msvc | cut -d ' ' -f 1 | sort -u
```

Expected:

- The first prints one line, the crate itself.
- The second, on Unix, has `rustix` and `tokio` and none of `process-wrap`,
  `nix`, `ratatui` and `crossterm`.
- The third has `process-wrap` and `tokio` and none of `rustix`, `nix`,
  `ratatui` and `crossterm`.

- [ ] **Step 4: Look for races once more**

```sh
for run in $(seq 1 100); do
  cargo test -q -p avandar-tui-tasks --all-features >/dev/null 2>&1 || echo "run $run failed"
done
ps -A | grep '[p]rocess_fixture'
```

Expected: no output.

This slice reads and writes no terminal, so layers 3 to 6 do not apply. Layer 7
is CI in Step 6.

- [ ] **Step 5: Delete this plan**

Run: `git rm docs/plans/m6-tasks-process.md`

- [ ] **Step 6: Commit, push and read CI**

```sh
git add crates/avandar-tui-tasks docs/tasks.md docs/architecture.md
git commit -m "docs(tasks): describe child processes and the async forms"
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: every job succeeds. The tests of Tasks 1 and 6 pass on Windows and
macOS again, the build at Rust 1.88 with every feature is green on all three
platforms, and "Package every publishable crate together" packs
`avandar-tui-tasks` before the umbrella.

Landing completes `avandar-tui-tasks`: the next release may publish it, and the
slices that adopt it can start.
