# `m7-pty-pane` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** A child program runs in a pane on macOS, Linux and Windows: it gets
keys, pastes, answers and sizes in order, and when a shutdown says it worked,
nothing the child started is alive.

**Architecture:** Three threads per child read, write and wait for its end. All
input goes through one queue that decides from times and modes and does nothing
itself. One lock decides who may touch the child's process id, so a signal can
never reach a stranger. The platforms differ behind one small trait: sessions and
signals on macOS and Linux, two jobs and the console on Windows.

**Tech Stack:** Rust 1.88, edition 2024, portable-pty 0.9, rustix 1 with
`process`, win32job 2.1, ratatui 0.30, crossterm 0.29. The labs: Node 22 and
Python 3.10 or later.

**Repository:** `AvandarLabs/avandar-tui-kit`, from `main`.

**Specs:** [roadmap, M7](../specs/roadmap.md#m7-avandar-tui-pty) and the pty
spec: [the pane](../specs/avandar-tui-pty.md#the-pane),
[launching](../specs/avandar-tui-pty.md#launching-in-two-phases),
[threads](../specs/avandar-tui-pty.md#threads),
[input](../specs/avandar-tui-pty.md#input),
[process life](../specs/avandar-tui-pty.md#process-life),
[a `.cmd` or `.bat` on Windows](../specs/avandar-tui-pty.md#a-cmd-or-bat-on-windows),
[example programs](../specs/avandar-tui-pty.md#example-programs),
[test plan](../specs/avandar-tui-pty.md#test-plan),
[Windows proofs](../specs/avandar-tui-pty.md#windows-proofs).

---

## Before you start

Follow the [toolkit checks](README.md#toolkit-checks), including the lab setup and Python check.

This slice needs `m7-pty-encoding` and `m3-term-labs`. These commands show that
both have landed:

```sh
test ! -e docs/plans/m7-pty-encoding.md && test ! -e docs/plans/m3-term-labs.md || exit 1
cargo test --locked -p avandar-tui-pty
cargo test --locked -p avandar-tui-pty -- --list
grep -n 'pub fn build_command_line' crates/avandar-tui-pty/src/lookup/cmd_shim.rs     # one line
ls crates/avandar-tui-term/examples/term_lab/main.rs            # the file
```

Record passing tests by suite and platform. Keep the encoding tests,
including the `PaneExit::new` example and the cursor-row checks on
both grids. Compare each subsequent run with its own baseline.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `crossterm_winapi` and `avandar-tui-term` are rows of `[workspace.dependencies]` | `grep -n '^crossterm_winapi\|^avandar-tui-term' Cargo.toml` prints two lines | Add `crossterm_winapi = "0.9"` or `avandar-tui-term = { path = "crates/avandar-tui-term", version = "0.1.0" }`, with the version the other rows of the toolkit's crates have |
| `rustix` and `vt100` are rows of `[workspace.dependencies]`, and `portable-pty` and `win32job` are not | `grep -n '^rustix\|^vt100\|^portable-pty\|^win32job' Cargo.toml` prints two lines | Leave out the row that is there already |
| `avandar_tui_term` has `TerminalGuard::enter(ScreenChoice, &TerminalSettings)`, `TerminalGuard::restore`, `TerminalSettings::full_screen()`, `TerminalOutput::open(ScreenChoice)`, `install_panic_hook()`, and `InputReader::new()` with `next_event(Duration) -> Result<Option<Event>, TermError>` | `grep -rnE 'pub (const )?fn (enter\|restore\|full_screen\|open\|install_panic_hook\|next_event)\(' crates/avandar-tui-term/src` names each of the six | Only `run` in `crates/avandar-tui-pty/examples/pane_lab.rs` calls them. Adapt it there. |
| A lab is one file per rig, and `rig/xterm/src/run_labs.mjs` runs every `ci` entry | `ls rig/xterm/src/labs rig/orca/labs rig/iterm2/driver/labs` | Put the three files of Task 9 where the others are |
| The Windows job of CI uploads the reports of the labs as `windows-event-logs` | `grep -n 'windows-event-logs' .github/workflows/ci.yml` prints one line | Take the two values Task 9 needs from the job's log |
| `docs/architecture.md` has the row for `vt100` and the section `avandar-tui-pty` as `m7-pty-encoding` wrote them, and `docs/terminals.md` has the heading "The capability probe" | `grep -n 'The emulator behind a terminal pane\|^## avandar-tui-pty' docs/architecture.md; grep -n '^## The capability probe' docs/terminals.md` prints three lines | Put the rows and sections of Task 10 in the same places by hand |
| The introduction and formatting paragraphs in `src/lib.rs` and the paste and test paragraphs of `docs/pty.md` match Tasks 8 and 10 | `grep -Ec 'it starts with, its screen\|PaneEnding::RelaunchFresh' crates/avandar-tui-pty/src/lib.rs` and `grep -Ec '^  them, so a marker\|^Most rules that differ' docs/pty.md` each print 2 | Apply those edits by meaning and retain newer wording. Preserve the supervisor's ID, the sandbox qualification and the alternate screen's history rule. |

## Interfaces

### Consumes

```rust
// this crate, from m7-pty-encoding
impl PaneEnvironment {
    pub fn resolve(
        &self,
        app: impl IntoIterator<Item = (OsString, OsString)>,
    ) -> Vec<(OsString, OsString)>;
}
impl ProgramSearch<'_> {
    pub fn find(&self, program: &OsStr, kind_of: impl Fn(&Path) -> FileKind) -> Option<PathBuf>;
}
pub fn build_command_line(script: &Path, arguments: &[OsString]) -> Result<String, PtyError>;
pub fn key_to_bytes(key: &KeyEvent, modes: PaneModes) -> Option<Vec<u8>>;
pub fn paste_to_bytes(text: &str, modes: PaneModes) -> Vec<u8>;
impl Question {
    pub fn to_reply(self, cursor: Position, colors: PaneColors) -> Option<Vec<u8>>;
}
impl Emulator { /* feed, start_child, write_app_text, resize, scroll_by, view */ }

// avandar_tui_term, in pane_lab only
impl TerminalGuard {
    pub fn enter(choice: ScreenChoice, settings: &TerminalSettings) -> Result<Self, TermError>;
    pub fn restore(&mut self) -> Result<(), TermError>;
}
impl InputReader {
    pub fn next_event(&mut self, wait: Duration) -> Result<Option<Event>, TermError>;
}
```

### Produces

Every item is re-exported from the crate root. `#[must_use]` attributes and docs
are left out here. `PaneColors`, `PaneStatus`, `PaneExit`, `PaneScreen` and
`PaneCell` are there already.

```rust
pub struct Pane { /* private */ }

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaneSettings {
    pub size: Size,
    pub scrollback_rows: usize,
    pub colors: PaneColors,
    pub bracketed_paste_wait: Duration,
    pub shutdown: ShutdownSettings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PaneColors {
    pub foreground: Option<Color>,
    pub background: Option<Color>,
}

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaneExit {
    pub code: Option<u32>,
    pub signal: Option<i32>,
}

impl fmt::Debug for Pane { /* ... */ }

impl Default for PaneSettings { /* the defaults above */ }

impl Pane {
    pub fn new(settings: PaneSettings) -> Self;
    pub fn spawn(&mut self, command: &PaneCommand) -> Result<(), PtyError>;
    pub fn status(&self) -> Option<PaneStatus>;
    pub fn child_pid(&self) -> Option<u32>;
    pub fn take_error(&mut self) -> Option<PtyError>;
    pub fn shutdown(&mut self) -> Result<ShutdownReport, PtyError>;
    pub fn close(self) -> Vec<WriteResult>;
}

impl PaneExit {
    pub const fn is_success(&self) -> bool;
}

#[derive(Clone, PartialEq, Eq)]
pub struct PaneCommand { /* private */ }

impl fmt::Debug for PaneCommand { /* ... */ }

impl PaneCommand {
    pub fn new(program: impl Into<OsString>) -> Self;
    pub fn with_arguments<I>(self, arguments: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<OsString>;
    pub fn with_directory(self, directory: impl Into<PathBuf>) -> Self;
    pub fn with_environment(self, environment: PaneEnvironment) -> Self;
}
```

The screen of a pane:

```rust
impl Pane {
    pub fn with_screen<R>(&self, read: impl FnOnce(&dyn PaneScreen) -> R) -> R;
    pub fn live_text(&self) -> String;
    pub fn modes(&self) -> PaneModes;
    pub fn output_count(&self) -> u64;
    pub fn write_to_screen(&mut self, text: &Text<'_>);
    pub fn set_colors(&mut self, colors: PaneColors);
    pub fn size(&self) -> Size;
    pub fn resize(&mut self, size: Size) -> Result<bool, PtyError>;
    pub fn scroll_by(&mut self, rows: i32) -> i32;
    pub fn scroll_to_start(&mut self);
    pub fn scroll_to_end(&mut self);
    pub fn page_rows(&self) -> u16;
}
```

Its input:

```rust
#[derive(Clone, PartialEq, Eq)]
pub struct PaneWrite {
    pub settle: Duration,
    pub bytes: Vec<u8>,
}

impl fmt::Debug for PaneWrite { /* ... */ }

impl PaneWrite {
    pub fn new(bytes: impl Into<Vec<u8>>) -> Self;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WriteId(/* private */);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum WriteOutcome {
    Written,
    NotSent,
    PartlySent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WriteResult {
    pub id: WriteId,
    pub outcome: WriteOutcome,
}

#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaneWriteRecord {
    pub id: Option<WriteId>,
    pub at: Instant,
    pub byte_count: usize,
}

impl Pane {
    pub fn write(&mut self, writes: &[PaneWrite]) -> Result<(), PtyError>;
    pub fn write_tracked(&mut self, writes: &[PaneWrite]) -> Result<WriteId, PtyError>;
    pub fn take_write_results(&mut self) -> Vec<WriteResult>;
    pub fn write_key(&mut self, key: &KeyEvent) -> Result<bool, PtyError>;
    pub fn write_paste(&mut self, text: &str) -> Result<(), PtyError>;
    pub fn bracketed_paste_deadline(&self, now: Instant) -> Option<Instant>;
    pub fn recent_writes(&self) -> Vec<PaneWriteRecord>;
}
```

Its end:

```rust
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShutdownSettings {
    pub hang_up: Duration,
    pub terminate: Duration,
    pub kill: Duration,
}

impl Default for ShutdownSettings { /* the defaults above */ }

impl ShutdownSettings {
    pub const fn budget(&self) -> Duration;
}

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShutdownReport {
    pub exit: Option<PaneExit>,
    pub stage: Option<ShutdownStage>,
}

#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ShutdownStage {
    HangUp,
    Terminate,
    Kill,
}
```

Inside the crate, for `m7-pty-render`:

```rust
// pane.rs
pub struct Pane {
    settings: PaneSettings,
    screen: SharedScreen,             // lock() gives a ScreenState with the Emulator
    current: Option<CurrentChild>,
    // ...
}
```

## Files

Under `crates/avandar-tui-pty/` unless the row says otherwise. A module with
longer tests has them in `<module>/tests.rs`.

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `Cargo.toml`, root `Cargo.toml` | Change | `portable-pty`, `rustix` with `process`, `win32job`, and what the labs use |
| `examples/echo_input.rs`, `examples/echo_input/*.rs` | Create | The child that writes down what reaches it |
| `examples/support/json_log.rs` | Create | The log of both labs |
| `tests/support/*.rs` | Create | Reads a child's log, sees a process end by its connection, a `Pane` for tests |
| `src/lib.rs`, `README.md` | Change | The new exports and the first page |
| `src/pane.rs` | Create | `Pane`: start, status, errors, shutdown, drop |
| `src/pane/command.rs`, `src/pane/settings.rs`, `src/pane/writes.rs` | Create | The types an app fills in and reads |
| `src/env.rs`, `src/env/tests.rs` | Change | Parent names, explicit values and platform case rules |
| `src/pane/launch.rs` | Create | From a command to exactly what the system is asked to start |
| `src/pane/child.rs`, `src/pane/child/windows.rs`, `src/pane/terminal.rs` | Create | The start of a child, and the app's end of its terminal |
| `src/pane/queue.rs` | Create | The order of all input, its waits and its results |
| `src/pane/shared.rs`, `src/pane/reader.rs`, `src/pane/writer.rs`, `src/pane/threads.rs` | Create | What the threads share, and what each does |
| `src/pane/view.rs`, `src/pane/input.rs` | Create | The methods of `Pane` for the screen and for input |
| `src/shutdown.rs`, `src/shutdown/system.rs` | Create | The stages and their settings, and what a platform must be able to do |
| `src/shutdown/ownership.rs`, `src/shutdown/ownership/stages.rs` | Create | Who may touch the child, and who drives it to its end |
| `src/shutdown/unix.rs`, `src/shutdown/unix/process_list.rs`, `src/shutdown/unix/process_list/*.rs` | Create | Sessions, signals and the process list |
| `src/shutdown/windows.rs` | Create | Two jobs and the console |
| `src/error.rs`, `src/lookup/cmd_shim/tests.rs` | Change | Error formatting and marker checks before Task 3 (ATK-50) |
| `docs/specs/avandar-tui-pty.md` | Verify | Launch rules, Linux visibility, resize retries and P6 |
| `src/lookup.rs`, `src/screen.rs` | Change | One mark each for what a platform or this slice does not use |
| `tests/lifecycle.rs`, `tests/input.rs`, `tests/shutdown.rs`, `tests/unix.rs` | Create | Real children in a pane, through the public API |
| `examples/pane_lab.rs`, `examples/pane_lab/*.rs` | Create | A pane and a status line |
| `rig/xterm/src/labs/pane_lab.mjs`, `rig/xterm/src/labs/pane_lab/*.mjs` | Create | P1 to P13 in xterm.js |
| `rig/xterm/src/labs/support/connections.mjs`, `rig/xterm/src/labs/support/resizable_session.mjs` | Create | Processes whose end a scenario sees by itself, and a window that changes its size |
| `rig/orca/labs/pane_lab.mjs`, `rig/orca/labs/pane_lab/scenarios.mjs` | Create | P1, P3, P4 and P10 in Orca |
| `rig/iterm2/driver/labs/pane_lab.py`, `rig/iterm2/driver/labs/support/guest_connections.py` | Create | P1 to P4, P6 and P10 in iTerm2 |
| `rig/xterm/test/unit/connections.test.mjs`, `rig/orca/test/pane_lab.test.mjs`, `rig/iterm2/tests/test_pane_lab_unit.py` | Create | The checks of the scenarios themselves |
| `docs/pty.md`, `docs/architecture.md`, `docs/terminals.md` | Change | How a pane works, its dependencies, and what was measured |

## Rules for this slice

- **The Windows proofs come first.** Task 4 pushes the branch and reads CI. No
  later task starts before its five proofs have passed. The other routes are
  written out as Tasks 11 to 14, behind the last task. Each is done only when
  Task 4 sends you there.
- **The branch stays clean for clippy at each commit.** CI's Windows job runs
  clippy before the tests, so a warning would hide the proofs. Items that a later
  task uses are marked `expect(dead_code)` until then, and the compiler says when
  a mark has to go.
- **Tests with real children need the example.** `cargo test -p avandar-tui-pty`
  builds `echo_input`, also with a filter behind it. `--lib` and `--test` do not.
- **A wait in a test is for a log line, a status or the end of a connection.** A
  time limit there only ever means failure. The same goes for a shutdown that has
  to succeed: its last stage gets `TIME_LIMIT`, which costs nothing, because
  success returns at once. A stage that the child ignores is waited for until it
  is over, so the others keep their defaults.
- **Never signal a process that no pane started**, in tests either. A test that
  must end something ends it through the crate, or ends its own child.
- `pane/child.rs` is the only file that asks `portable-pty` for a child, and
  `shutdown/` the only place that ends one.
- The crate keeps `publish = false` and stays out of the umbrella. `README.md`
  at the root gets its row with `m7-pty-render`.

---

### Task 1: The child that writes everything down

**Files:**

- Create: `crates/avandar-tui-pty/examples/echo_input.rs`, `crates/avandar-tui-pty/examples/echo_input/program.rs`, `crates/avandar-tui-pty/examples/echo_input/args.rs`, `crates/avandar-tui-pty/examples/echo_input/family.rs`, `crates/avandar-tui-pty/examples/echo_input/input.rs`, `crates/avandar-tui-pty/examples/echo_input/terminal.rs`, `crates/avandar-tui-pty/examples/support/json_log.rs`
- Change: `crates/avandar-tui-pty/Cargo.toml`

- [ ] **Step 1: Write the program**

This is a tool of the tests, so it has none of its own. Each part of it is used
by a test of Task 3, 4 or 8, which fails when it is wrong.

`echo_input` starts its second process as its very first act, because that is
what the first Windows proof is about. Each process holds a connection open, so
a test sees it end without asking the crate.

In `crates/avandar-tui-pty/Cargo.toml`, replace:

```toml

[lints]
```

with:

```toml

[dev-dependencies]
serde_json.workspace = true

[target.'cfg(windows)'.dev-dependencies]
crossterm_winapi.workspace = true

[lints]
```

Create `crates/avandar-tui-pty/examples/support/json_log.rs`:

```rust
//! A log with one numbered JSON object per line, for the examples here.

use std::{
    fmt::Write as _,
    fs::File,
    io::{self, Write as _},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

use serde_json::{Value, json};

/// The log of one run. Shared by the threads of a program.
#[derive(Clone)]
pub struct JsonLog {
    /// `None` when nobody asked for a log.
    path: Option<PathBuf>,
    state: Arc<Mutex<State>>,
}

struct State {
    file: Option<File>,
    sequence: u64,
}

impl JsonLog {
    /// A new log at `path`. Removes the marker of an earlier run.
    ///
    /// # Errors
    ///
    /// The system's, when the file cannot be made.
    pub fn create(path: Option<&Path>) -> io::Result<Self> {
        if let Some(path) = path
            && let Err(error) = std::fs::remove_file(build_marker_path(path))
            && error.kind() != io::ErrorKind::NotFound
        {
            return Err(error);
        }
        Ok(Self {
            path: path.map(Path::to_owned),
            state: Arc::new(Mutex::new(State {
                file: path.map(File::create).transpose()?,
                sequence: 0,
            })),
        })
    }

    /// Adds one record. Its line is one write, so a reader never sees half of
    /// it for long.
    ///
    /// # Errors
    ///
    /// The system's, when the file cannot be written.
    pub fn record(&self, mut record: Value) -> io::Result<()> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.sequence += 1;
        record["sequence"] = json!(state.sequence);
        let mut line = serde_json::to_vec(&record)?;
        line.push(b'\n');
        let result = state
            .file
            .as_mut()
            .map_or(Ok(()), |file| file.write_all(&line));
        drop(state);
        result
    }

    /// Says that every mode is set: in the log, and with the file `<log>.ready`.
    ///
    /// # Errors
    ///
    /// Those of [`JsonLog::record`].
    pub fn note_ready(&self) -> io::Result<()> {
        self.record(json!({"kind": "ready"}))?;
        self.path.as_deref().map_or(Ok(()), |path| {
            std::fs::write(build_marker_path(path), b"ready\n")
        })
    }
}

fn build_marker_path(log_path: &Path) -> PathBuf {
    let mut name = log_path.as_os_str().to_owned();
    name.push(".ready");
    name.into()
}

/// Two digits per byte.
#[must_use]
pub fn bytes_to_hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        // Writing to a string cannot fail.
        let _ = write!(text, "{byte:02x}");
        text
    })
}
```

Create `crates/avandar-tui-pty/examples/echo_input.rs`:

```rust
//! A program for a pane that writes down everything that reaches it.

#[path = "echo_input/program.rs"]
mod program;

fn main() -> std::process::ExitCode {
    program::start(std::env::args_os().skip(1))
}
```

Create `crates/avandar-tui-pty/examples/echo_input/program.rs`:

```rust
//! The program itself, apart from its `main`, because `pane_lab` has it inside.

#[path = "args.rs"]
mod args;
#[path = "family.rs"]
mod family;
#[path = "input.rs"]
mod input;
#[path = "../support/json_log.rs"]
pub mod json_log;
#[path = "terminal.rs"]
mod terminal;

use std::{
    env,
    ffi::OsString,
    io::{self, Write as _},
    net::TcpStream,
    process::ExitCode,
    time::Duration,
};

use args::{Args, Command};
use json_log::JsonLog;
use serde_json::json;
use terminal::TerminalModes;

/// Between two looks at the size of the terminal.
const SIZE_INTERVAL: Duration = Duration::from_millis(20);

/// The option of the second process.
pub const GRANDCHILD_OPTION: &str = "--as-grandchild";

/// Runs with these options.
pub fn start(arguments: impl Iterator<Item = OsString>) -> ExitCode {
    let result = match args::parse_args(arguments) {
        Ok(Command::Help) => {
            print!("{}", args::HELP);
            return ExitCode::SUCCESS;
        }
        Ok(Command::Grandchild { address }) => family::live_as_grandchild(&address).map(|()| 0),
        Ok(Command::Child(args)) => run(&args),
        Err(message) => Err(io::Error::other(message)),
    };
    match result {
        // An `ExitCode` holds one byte, and Windows has codes of four.
        Ok(code) => std::process::exit(code),
        Err(error) => {
            eprintln!("echo_input: {error}\nRun echo_input --help.");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &Args) -> io::Result<i32> {
    // Before anything else: a pane must hold even what starts this early.
    if let (Some(address), Some(kinship)) = (&args.address, args.spawn_child) {
        family::spawn_grandchild(address, kinship)?;
    }
    // Held until the process ends, and closed by the system then.
    let _connection: Option<TcpStream> = args
        .address
        .as_deref()
        .map(|address| family::connect(address, "child"))
        .transpose()?;
    let log = JsonLog::create(args.log_path.as_deref())?;
    log.record(json!({
        "kind": "start",
        "process_id": std::process::id(),
        "arguments": to_texts(args.rest.iter().cloned()),
        "variables": to_texts(env::vars_os().map(|(name, _)| name)),
    }))?;
    let should_wait = args.exit_code.is_none() || args.should_exit_on_input;
    let modes = should_wait
        .then(|| TerminalModes::set(args.modes, args.should_ask))
        .transpose()?;
    if let Some(path) = &args.print_path {
        write_to_terminal(&std::fs::read(path)?)?;
    }
    if args.should_ask {
        terminal::ask()?;
    }
    watch_size(&log)?;
    log.note_ready()?;
    if should_wait {
        input::echo(args, &log)?;
    }
    log.record(json!({"kind": "end"}))?;
    drop(modes);
    Ok(args.exit_code.unwrap_or(0))
}

/// Text that is not valid Unicode is shown as Rust would show it.
fn to_texts(values: impl Iterator<Item = OsString>) -> Vec<String> {
    values
        .map(|value| value.to_string_lossy().into_owned())
        .collect()
}

fn write_to_terminal(bytes: &[u8]) -> io::Result<()> {
    let mut stdout = io::stdout().lock();
    stdout.write_all(bytes)?;
    stdout.flush()
}

/// Logs the size now, and on a thread of its own each other size later. Asking
/// again and again works the same everywhere, without signals or key events.
fn watch_size(log: &JsonLog) -> io::Result<()> {
    let mut size = crossterm::terminal::size()?;
    let record = |(columns, rows)| json!({"kind": "size", "columns": columns, "rows": rows});
    log.record(record(size))?;
    let log = log.clone();
    std::thread::Builder::new().spawn(move || {
        loop {
            std::thread::sleep(SIZE_INTERVAL);
            match crossterm::terminal::size() {
                Ok(new_size) if new_size != size => {
                    size = new_size;
                    if log.record(record(size)).is_err() {
                        return;
                    }
                }
                Ok(_) => {}
                Err(_) => return,
            }
        }
    })?;
    Ok(())
}
```

Create `crates/avandar-tui-pty/examples/echo_input/args.rs`:

```rust
//! The options of `echo_input`.

use std::{ffi::OsString, path::PathBuf};

/// The `--help` text.
pub const HELP: &str = "\
Write down everything that reaches a program in a pane.

Usage: echo_input [options] [-- <arguments>]

Options:
  -h, --help            Show this help and exit
  --log <path>          One JSON object per line. <path>.ready appears when the
                        modes are set. (default: no log)
  --modes <list>        Ask for any of bracketed-paste, application-cursor,
                        mouse and alternate, with commas between them
  --ask                 Ask the terminal for the cursor's position, its kind and
                        its two colors. The answers are logged as input.
  --print <path>        Write a file to the terminal
  --connect <address>   Hold a connection open for as long as this process
                        lives. It starts with a line: the role and the id.
  --spawn-child <how>   First of all, start a second process with a connection
                        of its own: attached, own-group, or detached (Windows)
  --deaf                Never read
  --exit <code>         End at once with this code
  --exit-on-input       End after the first read instead
  -- <arguments>        Logged as they arrive

Keys: Ctrl+D ends it. Ctrl+\\ panics.

On Windows it reads bytes with --modes or --ask, and key events otherwise.
";

/// What the terminal is asked for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Modes {
    pub is_bracketed_paste: bool,
    pub is_application_cursor: bool,
    pub is_mouse: bool,
    pub is_alternate: bool,
}

/// How the second process is related to the first one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kinship {
    Attached,
    OwnGroup,
    #[cfg(windows)]
    Detached,
}

/// What a child does.
#[derive(Debug, Default)]
pub struct Args {
    pub log_path: Option<PathBuf>,
    pub modes: Modes,
    pub should_ask: bool,
    pub print_path: Option<PathBuf>,
    pub address: Option<String>,
    pub spawn_child: Option<Kinship>,
    pub is_deaf: bool,
    pub exit_code: Option<i32>,
    pub should_exit_on_input: bool,
    pub rest: Vec<OsString>,
}

impl Args {
    /// Whether keys arrive as the bytes a terminal sends. Always, but on
    /// Windows, where a program has to ask for that.
    pub fn is_reading_bytes(&self) -> bool {
        cfg!(unix) || self.should_ask || self.modes != Modes::default()
    }
}

/// What to do.
#[derive(Debug)]
pub enum Command {
    Help,
    Child(Args),
    /// Hold a connection and nothing else. How the second process is started.
    Grandchild {
        address: String,
    },
}

/// Reads the command line. The error is a sentence for the user.
pub fn parse_args(arguments: impl Iterator<Item = OsString>) -> Result<Command, String> {
    let mut arguments = arguments;
    let mut args = Args::default();
    while let Some(argument) = arguments.next() {
        let name = argument.to_str().unwrap_or_default();
        let mut take_value = || {
            arguments
                .next()
                .ok_or_else(|| format!("{name} needs a value"))
        };
        match name {
            "-h" | "--help" => return Ok(Command::Help),
            super::GRANDCHILD_OPTION => {
                let address = to_text(take_value()?)?;
                return Ok(Command::Grandchild { address });
            }
            "--log" => args.log_path = Some(take_value()?.into()),
            "--modes" => args.modes = parse_modes(&to_text(take_value()?)?)?,
            "--ask" => args.should_ask = true,
            "--print" => args.print_path = Some(take_value()?.into()),
            "--connect" => args.address = Some(to_text(take_value()?)?),
            "--spawn-child" => args.spawn_child = Some(parse_kinship(&to_text(take_value()?)?)?),
            "--deaf" => args.is_deaf = true,
            "--exit" => {
                let code = to_text(take_value()?)?;
                args.exit_code = Some(code.parse().map_err(|_| format!("{code:?} is no code"))?);
            }
            "--exit-on-input" => args.should_exit_on_input = true,
            "--" => args.rest = arguments.by_ref().collect(),
            _ => return Err(format!("unknown option {}", argument.display())),
        }
    }
    Ok(Command::Child(args))
}

fn to_text(value: OsString) -> Result<String, String> {
    value
        .into_string()
        .map_err(|value| format!("{} is not text", value.display()))
}

fn parse_modes(list: &str) -> Result<Modes, String> {
    let mut modes = Modes::default();
    for name in list.split(',') {
        match name {
            "bracketed-paste" => modes.is_bracketed_paste = true,
            "application-cursor" => modes.is_application_cursor = true,
            "mouse" => modes.is_mouse = true,
            "alternate" => modes.is_alternate = true,
            _ => return Err(format!("unknown mode {name:?}")),
        }
    }
    Ok(modes)
}

fn parse_kinship(name: &str) -> Result<Kinship, String> {
    match name {
        "attached" => Ok(Kinship::Attached),
        "own-group" => Ok(Kinship::OwnGroup),
        #[cfg(windows)]
        "detached" => Ok(Kinship::Detached),
        _ => Err(format!("this platform has no child that is {name:?}")),
    }
}
```

Create `crates/avandar-tui-pty/examples/echo_input/family.rs`:

```rust
//! Processes whose end a test sees by itself, through a connection each.

use std::{
    io::{self, Read as _, Write as _},
    net::TcpStream,
    process::Command,
};

use super::args::Kinship;

/// A connection that says who this is. The system closes it when the process
/// ends, in whatever way.
pub fn connect(address: &str, role: &str) -> io::Result<TcpStream> {
    let mut connection = TcpStream::connect(address)?;
    writeln!(connection, "{role} {}", std::process::id())?;
    Ok(connection)
}

/// Lives until somebody ends it, or until the test closes the connection, so a
/// failed test leaves nothing behind.
pub fn live_as_grandchild(address: &str) -> io::Result<()> {
    let mut connection = connect(address, "grandchild")?;
    // An error means that the other end is gone too.
    let _ = connection.read(&mut [0]);
    Ok(())
}

/// Starts the second process and does not wait for it.
pub fn spawn_grandchild(address: &str, kinship: Kinship) -> io::Result<()> {
    let mut command = Command::new(std::env::current_exe()?);
    command.args([super::GRANDCHILD_OPTION, address]);
    set_kinship(&mut command, kinship);
    command.spawn()?;
    Ok(())
}

#[cfg(unix)]
fn set_kinship(command: &mut Command, kinship: Kinship) {
    use std::os::unix::process::CommandExt as _;

    match kinship {
        Kinship::Attached => {}
        Kinship::OwnGroup => {
            command.process_group(0);
        }
    }
}

#[cfg(windows)]
fn set_kinship(command: &mut Command, kinship: Kinship) {
    use std::os::windows::process::CommandExt as _;

    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

    command.creation_flags(match kinship {
        Kinship::Attached => 0,
        Kinship::OwnGroup => CREATE_NEW_PROCESS_GROUP,
        Kinship::Detached => DETACHED_PROCESS,
    });
}
```

Create `crates/avandar-tui-pty/examples/echo_input/input.rs`:

```rust
//! Reading and writing down.

use std::io::{self, Read as _};

use serde_json::json;

use super::{
    args::Args,
    json_log::{JsonLog, bytes_to_hex},
    write_to_terminal,
};

const END_KEY: u8 = 0x04;
const PANIC_KEY: u8 = 0x1c;

/// Logs what arrives until the end key, the end of the input, or the first
/// read when that is what `args` say.
pub fn echo(args: &Args, log: &JsonLog) -> io::Result<()> {
    if args.is_deaf {
        loop {
            std::thread::park();
        }
    }
    if args.is_reading_bytes() {
        echo_bytes(args, log)
    } else {
        echo_events(args, log)
    }
}

fn echo_bytes(args: &Args, log: &JsonLog) -> io::Result<()> {
    let mut buffer = [0; 4096];
    loop {
        let num_read = io::stdin().read(&mut buffer)?;
        let bytes = buffer.get(..num_read).unwrap_or_default();
        let shown = bytes_to_hex(bytes);
        log.record(json!({"kind": "read", "hex": shown}))?;
        write_to_terminal(format!("read {shown}\r\n").as_bytes())?;
        assert!(!bytes.contains(&PANIC_KEY), "Ctrl+\\ was pressed");
        if bytes.is_empty() || bytes.contains(&END_KEY) || args.should_exit_on_input {
            return Ok(());
        }
    }
}

/// How most programs on Windows read: the console hands out key events.
fn echo_events(args: &Args, log: &JsonLog) -> io::Result<()> {
    use crossterm::event::{Event, KeyCode, KeyModifiers};

    loop {
        let event = crossterm::event::read()?;
        let Event::Key(key) = event else {
            continue;
        };
        let shown = format!("{:?} {:?}", key.code, key.modifiers);
        log.record(json!({
            "kind": "key",
            "code": format!("{:?}", key.code),
            "modifiers": format!("{:?}", key.modifiers),
            "is_press": key.is_press(),
        }))?;
        write_to_terminal(format!("key {shown}\r\n").as_bytes())?;
        let is_control = key.modifiers.contains(KeyModifiers::CONTROL);
        assert!(
            !(is_control && matches!(key.code, KeyCode::Char('\\' | '4'))),
            "Ctrl+\\ was pressed"
        );
        let is_end = is_control && key.code == KeyCode::Char('d');
        if is_end || args.should_exit_on_input {
            return Ok(());
        }
    }
}
```

Create `crates/avandar-tui-pty/examples/echo_input/terminal.rs`:

```rust
//! The terminal's modes, set and given back.

use std::{
    io,
    sync::atomic::{AtomicBool, Ordering},
};

use super::{args::Modes, write_to_terminal};

const TEARDOWN: &[u8] = b"\x1b[?1006l\x1b[?1002l\x1b[?1000l\x1b[?2004l\x1b[?1l\x1b[?1049l";

/// The cursor's position, the kind of terminal, and both colors. The third one
/// is cut in two, for an answer to a question that arrives in pieces.
const QUESTIONS: [&[u8]; 4] = [
    b"\x1b[6n",
    b"\x1b[c\x1b]10",
    b";?\x1b\\",
    b"\x1b]11;?\x1b\\",
];

static IS_SET: AtomicBool = AtomicBool::new(false);

/// The modes of this program, given back when it is dropped and on a panic.
pub struct TerminalModes;

impl TerminalModes {
    /// Turns raw mode on and asks for `modes`. `should_ask` says that answers
    /// will be read as bytes.
    pub fn set(modes: Modes, should_ask: bool) -> io::Result<Self> {
        let previous_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |panic| {
            restore();
            previous_hook(panic);
        }));
        crossterm::terminal::enable_raw_mode()?;
        IS_SET.store(true, Ordering::Release);
        let guard = Self;
        prepare_console(should_ask || modes != Modes::default())?;
        for (is_wanted, sequence) in [
            (modes.is_alternate, "\x1b[?1049h"),
            (modes.is_bracketed_paste, "\x1b[?2004h"),
            (modes.is_application_cursor, "\x1b[?1h"),
            (modes.is_mouse, "\x1b[?1000h\x1b[?1002h\x1b[?1006h"),
        ] {
            if is_wanted {
                write_to_terminal(sequence.as_bytes())?;
            }
        }
        Ok(guard)
    }
}

impl Drop for TerminalModes {
    fn drop(&mut self) {
        restore();
    }
}

fn restore() {
    if IS_SET.swap(false, Ordering::AcqRel) {
        let _ = write_to_terminal(TEARDOWN);
        let _ = crossterm::terminal::disable_raw_mode();
    }
}

/// Sends the questions, each with a write of its own.
pub fn ask() -> io::Result<()> {
    QUESTIONS.into_iter().try_for_each(write_to_terminal)
}

#[cfg(not(windows))]
#[expect(clippy::unnecessary_wraps, reason = "a console can refuse")]
const fn prepare_console(_should_read_bytes: bool) -> io::Result<()> {
    Ok(())
}

/// A console takes escape sequences only from a program that says so, and gives
/// them only to one that asks.
#[cfg(windows)]
fn prepare_console(should_read_bytes: bool) -> io::Result<()> {
    use crossterm_winapi::{ConsoleMode, Handle};

    const ENABLE_VIRTUAL_TERMINAL_INPUT: u32 = 0x0200;

    if !crossterm::ansi_support::supports_ansi() {
        return Err(io::Error::other("this console takes no escape sequences"));
    }
    if should_read_bytes {
        let input = ConsoleMode::from(Handle::current_in_handle()?);
        input.set_mode(input.mode()? | ENABLE_VIRTUAL_TERMINAL_INPUT)?;
    }
    Ok(())
}
```

- [ ] **Step 2: Run it**

Run: `cargo run -p avandar-tui-pty --example echo_input -- --help`

Expected: the options, from `Write down everything that reaches a program in a
pane.` on. In a terminal, `cargo run -p avandar-tui-pty --example echo_input`
shows `read 61` for an `a` and ends with Ctrl+D.

- [ ] **Step 3: Commit**

```sh
git add Cargo.lock crates/avandar-tui-pty/Cargo.toml crates/avandar-tui-pty/examples
git commit -m "test(pty): add a child that writes down what reaches it"
```

### Task 2: What to start

**Files:**

- Create: `crates/avandar-tui-pty/src/pane.rs`, `crates/avandar-tui-pty/src/pane/command.rs`, `crates/avandar-tui-pty/src/pane/launch.rs`, `crates/avandar-tui-pty/src/pane/launch/tests.rs`
- Change: `crates/avandar-tui-pty/src/lib.rs`, `crates/avandar-tui-pty/src/lookup.rs`, `crates/avandar-tui-pty/src/env.rs`, `crates/avandar-tui-pty/src/env/tests.rs`

- [ ] **Step 0: Separate the parent's variables from the app's settings**

Append this test to `crates/avandar-tui-pty/src/env/tests.rs`.

```rust
#[test]
fn only_an_explicit_setting_can_supply_a_transport_name() {
    let parent = [
        ("AVANDAR_TUI_PTY_COMMAND", "parent"),
        ("AVANDAR_TUI_PTY_EXTRA", "parent"),
        ("avandar_tui_pty_other", "parent"),
    ];
    for environment in [
        PaneEnvironment::inherited(),
        PaneEnvironment::cleared()
            .with_allowed_names(["AVANDAR_TUI_PTY_COMMAND"])
            .with_allowed_prefixes(["AVANDAR_TUI_PTY_", "avandar_tui_pty_"]),
    ] {
        assert!(resolve(&environment, &defaults::WINDOWS, &parent).is_empty());
        assert_eq!(
            resolve(&environment, &defaults::UNIX, &parent),
            ["TERM=xterm-256color", "avandar_tui_pty_other=parent"]
        );
        let explicit = environment.with_variable("AVANDAR_TUI_PTY_COMMAND", "app");
        assert_eq!(
            resolve(&explicit, &defaults::WINDOWS, &parent),
            ["AVANDAR_TUI_PTY_COMMAND=app"]
        );
        assert_eq!(
            resolve(&explicit, &defaults::UNIX, &parent),
            ["AVANDAR_TUI_PTY_COMMAND=app", "TERM=xterm-256color", "avandar_tui_pty_other=parent"]
        );
    }
}
```

Run `cargo test -p avandar-tui-pty only_an_explicit_setting_can_supply_a_transport_name`.
Expect the parent names in the Windows result. In `src/env.rs`, insert this
condition just after `&& !is_terminal_name` in `lets_through`.

```rust
            && !has_prefix(name, OsStr::new("AVANDAR_TUI_PTY_"), is_case_ignored)
```

Keep explicit variables last in `resolve_on`. Update the docs for
`cleared`, `inherited`, both allowlist builders and `resolve`. Both modes
omit these parent names even when allowed, with the platform's case
rules. An app can explicitly set them. The launch step replaces only the
exact names it uses to carry the command. Run the test again, then
`cargo test -p avandar-tui-pty env::`. Require both to pass.

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-pty/src/lib.rs`, replace:

```rust
#[cfg_attr(not(test), expect(dead_code, reason = "a pane uses it"))]
mod lookup;
```

with:

```rust
mod lookup;
#[cfg_attr(not(test), expect(dead_code, reason = "a pane uses it"))]
mod pane;
```

In `crates/avandar-tui-pty/src/lib.rs`, replace:

```rust
pub use keys::key_to_bytes;
```

with:

```rust
pub use keys::key_to_bytes;
pub use pane::PaneCommand;
```

Create `crates/avandar-tui-pty/src/pane.rs`:

```rust
//! One child program in one pane.

mod command;
mod launch;

pub use command::PaneCommand;
```

Create `crates/avandar-tui-pty/src/pane/command.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_shows_counts_and_nothing_that_was_given() {
        let command = PaneCommand::new("zebra-program")
            .with_arguments(["zebra-one", "zebra-two"])
            .with_directory("/zebra-directory")
            .with_environment(PaneEnvironment::cleared().with_variable("ZEBRA", "zebra-value"));

        let shown = format!("{command:?} {command:#?}").to_lowercase();

        assert!(!shown.contains("zebra"), "{shown}");
        assert!(shown.contains("num_arguments: 2"), "{shown}");
        assert!(shown.contains("num_variables: 1"), "{shown}");
    }
}
```

Create `crates/avandar-tui-pty/src/pane/launch.rs`:

```rust
#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-pty/src/pane/launch/tests.rs`:

```rust
use super::*;
use crate::PaneEnvironment;

/// A program every platform has.
const PROGRAM: &str = if cfg!(windows) { "cmd" } else { "sh" };

fn resolve(command: &PaneCommand) -> Result<Launch, PtyError> {
    Launch::resolve(command)
}

fn refusal(command: &PaneCommand) -> PtyError {
    match resolve(command) {
        Ok(_) => panic!("this must be refused"),
        Err(error) => error,
    }
}

#[test]
fn a_name_is_found_in_the_childs_path_and_everything_becomes_absolute() {
    let launch = resolve(&PaneCommand::new(PROGRAM).with_arguments(["a b", ""]))
        .expect("the shell of this system");

    assert!(launch.program.is_absolute());
    assert_eq!(launch.arguments, ["a b", ""]);
    assert_eq!(
        launch.directory,
        std::env::current_dir().expect("a directory")
    );
}

#[test]
fn a_relative_directory_starts_at_the_apps_own() {
    let command = PaneCommand::new(PROGRAM).with_directory("src");

    let launch = resolve(&command).expect("the crate's source directory");

    let own = std::env::current_dir().expect("a directory");
    assert_eq!(launch.directory, own.join("src"));
}

#[test]
fn a_missing_directory_is_never_replaced_by_another_one() {
    for directory in ["no-such-directory", "Cargo.toml"] {
        let command = PaneCommand::new(PROGRAM).with_directory(directory);

        assert!(matches!(refusal(&command), PtyError::MissingDirectory));
    }
}

#[cfg(windows)]
#[test]
fn a_drive_relative_directory_does_not_reach_program_lookup() {
    let command = PaneCommand::new(r"bin\tool.exe").with_directory(r"C:work");
    let answer = Launch::resolve_with(&command, |_| panic!("lookup before an absolute directory"));
    assert!(matches!(answer, Err(PtyError::MissingDirectory)));
}

#[test]
fn a_program_outside_the_childs_path_is_not_found() {
    let nowhere = PaneEnvironment::cleared().with_variable("PATH", "");
    let hidden = PaneCommand::new(PROGRAM).with_environment(nowhere);

    assert!(matches!(refusal(&hidden), PtyError::ProgramNotFound));
    let unknown = PaneCommand::new("no-such-program-anywhere");
    assert!(matches!(refusal(&unknown), PtyError::ProgramNotFound));
}

#[test]
fn text_no_system_can_carry_is_refused() {
    let with_variable = |name: &str, value: &str| {
        PaneCommand::new(PROGRAM)
            .with_environment(PaneEnvironment::cleared().with_variable(name, value))
    };
    let commands = [
        PaneCommand::new(PROGRAM).with_arguments(["a\0b"]),
        PaneCommand::new("sh\0"),
        with_variable("NAME", "a\0b"),
        with_variable("NA=ME", "value"),
        with_variable("", "value"),
    ];

    for command in commands {
        assert!(matches!(refusal(&command), PtyError::Unsupported { .. }));
    }
}

#[test]
fn transport_replaces_only_the_name_in_use() {
    let mut variables = vec![
        ("avandar_tui_pty_command".into(), "app".into()),
        ("AVANDAR_TUI_PTY_COMMAND_1".into(), "keep".into()),
    ];
    set_transport(&mut variables, COMMAND_VARIABLE, "line".into());
    assert_eq!(variables.len(), 2);
    assert_eq!(variables[0].1, "keep");
    assert_eq!(variables[1].0, COMMAND_VARIABLE);
    assert_eq!(variables[1].1, "line");
}

#[test]
fn a_script_is_run_by_cmd_with_its_line_in_a_variable() {
    let script = Launch {
        program: PathBuf::from("dir with space/tool.cmd"),
        arguments: vec!["100%".into(), "a b".into()],
        directory: PathBuf::from("work"),
        variables: vec![("PATH".into(), "p".into())],
    };

    let launch = wrap_script(script, Path::new("windows")).expect("a line cmd.exe can carry");

    let program = Path::new("windows").join("System32").join("cmd.exe");
    assert_eq!(launch.program, program);
    assert_eq!(
        launch.arguments,
        ["/D", "/V:OFF", "/S", "/C", "%AVANDAR_TUI_PTY_COMMAND%"]
    );
    assert_eq!(launch.directory, Path::new("work"));
    assert_eq!(
        launch.variables[1],
        (
            OsString::from(COMMAND_VARIABLE),
            OsString::from("\"dir with space/tool.cmd\" \"100%\" \"a b\"")
        )
    );
}
```

Add Windows launch tests here for Task 4's path cases before writing
`prepare_script`. Use the same verbatim directory for one test and as
the script's parent in another. Compare both canonical identities after
conversion. For a trailing dot on a directory component, supply two
distinct fixtures with and without that dot. Fail the test if setup
cannot distinguish them. Require `Unsupported` for the lossy spelling
and for UNC and device working directories. Preserve missing-directory
errors and the native executable path.

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-pty pane::`

Expected: FAIL to compile, with ``unresolved import `command::PaneCommand` ``.

- [ ] **Step 3: Write the command and its launch**

Everything that can be refused is refused here, before a terminal or a process
exists: a directory that is not there, a program that is not found, text no
system can carry, and on Windows a program that would not use the console.

In `crates/avandar-tui-pty/src/pane/command.rs`, replace:

```rust
#[cfg(test)]
```

with:

```rust
//! What to start in a pane.

use std::{ffi::OsString, fmt, path::PathBuf};

use crate::PaneEnvironment;

/// A program, its arguments, its directory and its environment.
#[derive(Clone, PartialEq, Eq)]
pub struct PaneCommand {
    pub(super) program: OsString,
    pub(super) arguments: Vec<OsString>,
    pub(super) directory: Option<PathBuf>,
    pub(super) environment: PaneEnvironment,
}

/// Shows how many arguments and variables there are. Nothing else.
impl fmt::Debug for PaneCommand {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PaneCommand")
            .field("num_arguments", &self.arguments.len())
            .field("environment", &self.environment)
            .finish_non_exhaustive()
    }
}

impl PaneCommand {
    /// `program` with no arguments, in the app's own directory, with the
    /// default [`PaneEnvironment`]. A name without a separator is looked up in
    /// the child's `PATH`. Any other relative path starts at the child's
    /// directory.
    #[must_use]
    pub fn new(program: impl Into<OsString>) -> Self {
        Self {
            program: program.into(),
            arguments: Vec::new(),
            directory: None,
            environment: PaneEnvironment::default(),
        }
    }

    /// Adds arguments. They are never quoted by the caller: each arrives in
    /// the child exactly as given.
    #[must_use]
    pub fn with_arguments<I>(mut self, arguments: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<OsString>,
    {
        self.arguments.extend(arguments.into_iter().map(Into::into));
        self
    }

    /// The directory the child starts in.
    #[must_use]
    pub fn with_directory(mut self, directory: impl Into<PathBuf>) -> Self {
        self.directory = Some(directory.into());
        self
    }

    /// The environment the child gets.
    ///
    /// On macOS and Linux, `portable-pty` supplies `SHELL` even when
    /// `with_excluded_names` removed it from the resolved list.
    /// Both modes filter the parent's `AVANDAR_TUI_PTY_*` names, including
    /// allowed names. Explicit settings survive except for transport names
    /// used for this launch. Descendants can inherit the resulting variables.
    /// On Windows a script also gets `NoDefaultCurrentDirectoryInExePath=1`
    /// if the resolved environment lacks the name.
    #[must_use]
    pub fn with_environment(mut self, environment: PaneEnvironment) -> Self {
        self.environment = environment;
        self
    }
}

#[cfg(test)]
```

In `crates/avandar-tui-pty/src/pane/launch.rs`, replace:

```rust
#[cfg(test)]
```

with:

```rust
//! From a command to exactly what the system is asked to start.

use std::{
    ffi::{OsStr, OsString},
    fs,
    path::{Path, PathBuf},
};

use super::PaneCommand;
use crate::{
    PtyError,
    lookup::{FileKind, ProgramSearch},
};

/// What the system is asked to start. Every path in it is absolute.
pub struct Launch {
    pub program: PathBuf,
    pub arguments: Vec<OsString>,
    pub directory: PathBuf,
    pub variables: Vec<(OsString, OsString)>,
}

impl Launch {
    /// Checks everything that can be checked before a program runs.
    pub fn resolve(command: &PaneCommand) -> Result<Self, PtyError> {
        Self::resolve_with(command, file_kind)
    }

    fn resolve_with(
        command: &PaneCommand,
        kind_of: impl Fn(&Path) -> FileKind,
    ) -> Result<Self, PtyError> {
        let directory = find_directory(command.directory.as_deref())?;
        let variables = command.environment.resolve(std::env::vars_os());
        check_text(command, &variables)?;
        let program = ProgramSearch {
            directory: &directory,
            search_path: find_variable(&variables, "PATH"),
            extensions: &program_extensions(&variables),
        }
        .find(&command.program, kind_of)
        .ok_or(PtyError::ProgramNotFound)?;
        prepare_for_platform(Self {
            program,
            arguments: command.arguments.clone(),
            directory,
            variables,
        })
    }
}

fn find_directory(directory: Option<&Path>) -> Result<PathBuf, PtyError> {
    let own = std::env::current_dir();
    let found = match directory {
        Some(directory) if directory.is_absolute() => directory.to_owned(),
        Some(directory) => own.map_err(|_| PtyError::MissingDirectory)?.join(directory),
        None => own.map_err(|_| PtyError::MissingDirectory)?,
    };
    if found.is_absolute() && found.is_dir() {
        Ok(found)
    } else {
        Err(PtyError::MissingDirectory)
    }
}

/// Refuses what no system can hand to a program.
fn check_text(command: &PaneCommand, variables: &[(OsString, OsString)]) -> Result<(), PtyError> {
    let has_byte = |text: &OsStr, byte: u8| text.as_encoded_bytes().contains(&byte);
    let texts = command
        .arguments
        .iter()
        .chain([&command.program])
        .chain(variables.iter().flat_map(|(name, value)| [name, value]));
    if texts.into_iter().any(|text| has_byte(text, 0)) {
        return Err(PtyError::Unsupported {
            what: "a zero byte in an argument or a variable",
        });
    }
    let is_bad_name = |name: &OsStr| name.is_empty() || has_byte(name, b'=');
    if variables.iter().any(|(name, _)| is_bad_name(name)) {
        return Err(PtyError::Unsupported {
            what: "a variable without a name, or with = in it",
        });
    }
    Ok(())
}

fn find_variable<'a>(variables: &'a [(OsString, OsString)], name: &str) -> Option<&'a OsStr> {
    variables
        .iter()
        .find(|(given, _)| {
            if cfg!(windows) {
                given.eq_ignore_ascii_case(name)
            } else {
                given == name
            }
        })
        .map(|(_, value)| value.as_os_str())
}

#[cfg(windows)]
fn program_extensions(variables: &[(OsString, OsString)]) -> Vec<OsString> {
    let given = find_variable(variables, "PATHEXT").and_then(OsStr::to_str);
    crate::lookup::windows_programs::split_path_extensions(given)
}

#[cfg(not(windows))]
const fn program_extensions(_variables: &[(OsString, OsString)]) -> Vec<OsString> {
    Vec::new()
}

#[cfg(unix)]
fn file_kind(path: &Path) -> FileKind {
    use std::os::unix::fs::PermissionsExt as _;

    match fs::metadata(path) {
        Ok(metadata) if !metadata.is_file() => FileKind::Missing,
        Ok(metadata) if metadata.permissions().mode() & 0o111 == 0 => FileKind::File,
        Ok(_) => FileKind::Executable,
        Err(_) => FileKind::Missing,
    }
}

#[cfg(windows)]
fn file_kind(path: &Path) -> FileKind {
    if fs::metadata(path).is_ok_and(|metadata| metadata.is_file()) {
        FileKind::Executable
    } else {
        FileKind::Missing
    }
}

#[cfg(not(windows))]
#[expect(clippy::unnecessary_wraps, reason = "Windows refuses some programs")]
const fn prepare_for_platform(launch: Launch) -> Result<Launch, PtyError> {
    Ok(launch)
}

/// Hands a command script to `cmd.exe`. Refuses a program that would run
/// without the console, because the pane could not hold it.
#[cfg(windows)]
fn prepare_for_platform(launch: Launch) -> Result<Launch, PtyError> {
    use crate::lookup::windows_programs::{is_command_script, is_console_program};

    if is_command_script(&launch.program) {
        let launch = prepare_script(launch)?;
        let system_root = std::env::var_os("SystemRoot").ok_or(PtyError::ProgramNotFound)?;
        return wrap_script(launch, Path::new(&system_root));
    }
    let is_for_console = fs::File::open(&launch.program)
        .and_then(|mut file| is_console_program(&mut file))
        .unwrap_or(false);
    if is_for_console {
        Ok(launch)
    } else {
        Err(PtyError::Unsupported {
            what: "a program that is not for a console",
        })
    }
}

/// Only command scripts use the script directory and search rules.
#[cfg(windows)]
fn prepare_script(mut launch: Launch) -> Result<Launch, PtyError> {
    const SEARCH_NAME: &str = "NoDefaultCurrentDirectoryInExePath";
    launch.program = script_path(launch.program)?;
    launch.directory = script_path(launch.directory)?;
    let prefix = launch.directory.as_os_str().as_encoded_bytes().get(..2);
    if prefix.is_some_and(|bytes| bytes.iter().all(|byte| matches!(byte, b'\\' | b'/'))) {
        return Err(PtyError::Unsupported { what: "the script working directory" });
    }
    if !launch.variables.iter().any(|(name, _)| name.eq_ignore_ascii_case(OsStr::new(SEARCH_NAME))) {
        launch.variables.push((SEARCH_NAME.into(), "1".into()));
    }
    Ok(launch)
}

/// Shorten a verbatim local drive path only when its identity survives.
#[cfg(windows)]
fn script_path(path: PathBuf) -> Result<PathBuf, PtyError> {
    use std::{
        os::windows::ffi::{OsStrExt as _, OsStringExt as _},
        path::{Component, Prefix},
    };

    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return Ok(path);
    };
    if !matches!(prefix.kind(), Prefix::VerbatimDisk(_)) {
        return Ok(path);
    }
    let units: Vec<_> = path.as_os_str().encode_wide().skip(4).collect();
    let ordinary = PathBuf::from(OsString::from_wide(&units));
    if ordinary.is_absolute()
        && let Ok(original) = fs::canonicalize(&path)
        && let Ok(shortened) = fs::canonicalize(&ordinary)
        && original.as_os_str() == shortened.as_os_str()
    {
        return Ok(ordinary);
    }
    Err(PtyError::Unsupported { what: "a verbatim script path" })
}

/// Windows treats the spelling of an environment name without regard to case.
#[cfg(any(windows, test))]
fn set_transport(variables: &mut Vec<(OsString, OsString)>, name: &str, value: OsString) {
    variables.retain(|(key, _)| !key.eq_ignore_ascii_case(OsStr::new(name)));
    variables.push((name.into(), value));
}

/// The variable that carries a script's whole line past the quoting that
/// `portable-pty` does to every argument.
#[cfg(any(windows, test))]
const COMMAND_VARIABLE: &str = "AVANDAR_TUI_PTY_COMMAND";

/// `/D` skips the user's start commands, `/V:OFF` keeps `!` literal, and
/// after `/S /C` comes the line, which `cmd.exe` reads from the variable.
#[cfg(any(windows, test))]
fn wrap_script(launch: Launch, system_root: &Path) -> Result<Launch, PtyError> {
    let line = crate::lookup::cmd_shim::build_command_line(&launch.program, &launch.arguments)?;
    let mut variables = launch.variables;
    set_transport(&mut variables, COMMAND_VARIABLE, line.into());
    Ok(Launch {
        program: system_root.join("System32").join("cmd.exe"),
        arguments: ["/D", "/V:OFF", "/S", "/C", "%AVANDAR_TUI_PTY_COMMAND%"]
            .map(OsString::from)
            .to_vec(),
        directory: launch.directory,
        variables,
    })
}

#[cfg(test)]
```

In `crates/avandar-tui-pty/src/lookup.rs`, replace:

```rust
    /// A file that may not be run.
```

with:

```rust
    /// A file that may not be run. Windows does not know the difference.
    #[cfg_attr(
        all(windows, not(test)),
        expect(dead_code, reason = "only a file system with modes tells")
    )]
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-pty pane::`

Expected: the common tests pass, including `transport_replaces_only_the_name_in_use`. On Windows require
`a_drive_relative_directory_does_not_reach_program_lookup` too.
Repeat it with an existing drive-relative directory so an absent
directory alone cannot make it pass. Keep relative directories resolved
against the app's directory when that gives an absolute path.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-pty/src
git commit -m "feat(pty): find what to start before anything is started"
```

### Task 2a: Check error formatting before starting a child (ATK-50)

**Files:** `crates/avandar-tui-pty/src/error.rs` and
`crates/avandar-tui-pty/src/lookup/cmd_shim/tests.rs`. Finish before Task 3.

- [ ] In the existing error tests, keep `every_error` and add this test.
  Check absent optional sources too. The original error must stay available
  through `Error::source` even when the formatting shows only its kind
  and raw OS number.

```rust
#[test]
fn error_formats_keep_the_source_private() {
    let marker = "sample-marker";
    let cause = || io::Error::other(marker);
    let cases = [
        PtyError::OpenTerminal { source: Some(cause()) },
        PtyError::Spawn { source: Some(cause()) },
        PtyError::Contain { source: Some(cause()) },
        PtyError::Read { source: cause() },
        PtyError::Write { source: cause() },
        PtyError::Resize { source: Some(cause()) },
    ];
    for error in cases {
        assert_eq!(error.source().unwrap().to_string(), marker);
        let debug = format!("{error:?}");
        assert!(!format!("{error} {debug} {error:#?}").contains(marker));
        assert!(debug.contains("Other"));
    }
    let source = io::Error::from_raw_os_error(12345);
    let error = PtyError::Read { source };
    assert!(format!("{error:?}").contains("12345"));
}
```

- [ ] In the shim tests check the actual refusal, with a marker in the
  path and an argument. Keep it on the script route if Task 11 or 13
  changes the builder signature.

```rust
#[test]
fn a_refused_script_omits_its_text() {
    let marker = "sample-marker";
    let argument = format!("{marker}\n");
    let error = build_command_line(Path::new("sample-marker.cmd"), &[argument.into()])
        .expect_err("a line break");
    assert!(matches!(error, PtyError::Unsupported { .. }));
    assert!(!format!("{error} {error:?} {error:#?}").contains(marker));
}
```

- [ ] Run `cargo test -p avandar-tui-pty --lib error_formats_keep_the_source_private`.
  Require a failure on the marker assertion. The script guard may already pass.
- [ ] Replace the derived `Debug` on `PtyError`. Keep `Display` and
  `Error::source` as they are.

```rust
impl fmt::Debug for PtyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (name, source) = match self {
            Self::OpenTerminal { source } => ("OpenTerminal", source.as_ref()),
            Self::Spawn { source } => ("Spawn", source.as_ref()),
            Self::Contain { source } => ("Contain", source.as_ref()),
            Self::Resize { source } => ("Resize", source.as_ref()),
            Self::Read { source } => ("Read", Some(source)),
            Self::Write { source } => ("Write", Some(source)),
            Self::StillRunning { live_count } => return formatter.debug_struct("StillRunning")
                .field("live_count", live_count).finish(),
            Self::WritesDropped { count } => return formatter.debug_struct("WritesDropped")
                .field("count", count).finish(),
            Self::Unsupported { .. } => return formatter.write_str("Unsupported"),
            Self::MissingDirectory => return formatter.write_str("MissingDirectory"),
            Self::ProgramNotFound => return formatter.write_str("ProgramNotFound"),
            Self::CleanupUncertain => return formatter.write_str("CleanupUncertain"),
            Self::ChildLost => return formatter.write_str("ChildLost"),
            Self::NotRunning => return formatter.write_str("NotRunning"),
        };
        let mut debug = formatter.debug_struct(name);
        if let Some(error) = source {
            debug.field("kind", &error.kind()).field("raw_os_error", &error.raw_os_error());
        }
        debug.finish()
    }
}
```

- [ ] Run `cargo test -p avandar-tui-pty --lib`. Require both named cases,
  existing text and source tests, and the whole baseline to pass.

```sh
git add crates/avandar-tui-pty/src/error.rs crates/avandar-tui-pty/src/lookup/cmd_shim/tests.rs
git commit -m "test(pty): check pane error formatting and preserve error sources"
```

### Task 3: A child on a terminal, and what is left of it

**Files:**

- Create: `crates/avandar-tui-pty/tests/support/mod.rs`, `crates/avandar-tui-pty/tests/support/echo_log.rs`, `crates/avandar-tui-pty/tests/support/family.rs`, `crates/avandar-tui-pty/tests/support/temp_directory.rs`, `crates/avandar-tui-pty/src/pane/child.rs`, `crates/avandar-tui-pty/src/pane/child/windows.rs`, `crates/avandar-tui-pty/src/pane/child/tests.rs`, `crates/avandar-tui-pty/src/pane/child/tests/exits.rs`, `crates/avandar-tui-pty/src/pane/child/tests/input.rs`, `crates/avandar-tui-pty/src/pane/child/tests/lifetime.rs`, `crates/avandar-tui-pty/src/pane/terminal.rs`, `crates/avandar-tui-pty/src/shutdown.rs`, `crates/avandar-tui-pty/src/shutdown/system.rs`, `crates/avandar-tui-pty/src/shutdown/unix.rs`, `crates/avandar-tui-pty/src/shutdown/unix/process_list.rs`, `crates/avandar-tui-pty/src/shutdown/unix/process_list/proc_files.rs`, `crates/avandar-tui-pty/src/shutdown/unix/process_list/ps.rs`, `crates/avandar-tui-pty/src/shutdown/windows.rs`
- Change: `Cargo.toml`, `crates/avandar-tui-pty/Cargo.toml`, `crates/avandar-tui-pty/src/lib.rs`, `crates/avandar-tui-pty/src/pane.rs`

- [ ] **Step 1: Write the failing tests**

`Stand` is the least that can take the place of a pane: it reads, answers the
child's questions and writes. So the platform's part is proved before anything is
built on it.

The tests of `lifetime.rs` and `input.rs` run on all three platforms. On Windows
they are proofs 2 and 3.

Create `crates/avandar-tui-pty/tests/support/mod.rs`:

```rust
//! What tests with real children share. The crate's own tests use it too.
#![allow(
    dead_code,
    unreachable_pub,
    reason = "each test program uses a part of it"
)]

pub mod echo_log;
pub mod family;
pub mod temp_directory;

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

/// Nothing takes this long, on any machine: with every program starved, the
/// process list of macOS alone has taken 20 seconds. Reaching it only ever means
/// failure, and a test that succeeds never waits for it.
pub const TIME_LIMIT: Duration = Duration::from_secs(120);

const PAUSE: Duration = Duration::from_millis(5);

/// Asks again and again until there is an answer.
pub fn wait_for<T>(what: &str, mut find: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + TIME_LIMIT;
    loop {
        if let Some(found) = find() {
            return found;
        }
        assert!(Instant::now() < deadline, "waited too long for {what}");
        std::thread::sleep(PAUSE);
    }
}

/// The example program, which `cargo test` builds too.
///
/// Cargo puts it into `examples` in the directory of the profile. How far below
/// that directory a test program is depends on the version of cargo, so this
/// looks upward from the test program.
pub fn echo_input() -> PathBuf {
    let name = format!("echo_input{}", std::env::consts::EXE_SUFFIX);
    let test_program = std::env::current_exe().expect("a path");
    test_program
        .ancestors()
        .map(|directory| directory.join("examples").join(&name))
        .find(|path| path.is_file())
        .expect("`cargo test --lib` and `--test` do not build echo_input, `cargo test` does")
}
```

Create `crates/avandar-tui-pty/tests/support/echo_log.rs`:

```rust
//! The log of an `echo_input`.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::wait_for;

/// Reads the log while it is being written.
pub struct EchoLog(PathBuf);

impl EchoLog {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self(path.into())
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Every whole record so far.
    pub fn records(&self) -> Vec<Value> {
        let text = std::fs::read_to_string(&self.0).unwrap_or_default();
        text.split_inclusive('\n')
            .filter(|line| line.ends_with('\n'))
            .map(|line| serde_json::from_str(line).expect("one object per line"))
            .collect()
    }

    pub fn records_of(&self, kind: &str) -> Vec<Value> {
        let mut records = self.records();
        records.retain(|record| record["kind"] == kind);
        records
    }

    pub fn wait_for(&self, kind: &str) -> Value {
        wait_for(kind, || self.records_of(kind).into_iter().next())
    }

    pub fn wait_until_ready(&self) {
        self.wait_for("ready");
    }

    /// Everything the program has read, as text.
    pub fn input(&self) -> String {
        let hex: String = self
            .records_of("read")
            .iter()
            .filter_map(|record| record["hex"].as_str())
            .collect();
        let bytes: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|start| u8::from_str_radix(&hex[start..start + 2], 16).expect("hexadecimal"))
            .collect();
        String::from_utf8(bytes).expect("the tests send text")
    }

    /// Waits until the program has read exactly `expected`, and fails as soon
    /// as it has read something else.
    pub fn wait_for_input(&self, expected: &str) {
        wait_for("the input", || {
            let input = self.input();
            assert!(
                expected.starts_with(&input),
                "{input:?} is not the start of {expected:?}"
            );
            (input == expected).then_some(())
        });
    }
}
```

Create `crates/avandar-tui-pty/tests/support/family.rs`:

```rust
//! A child and its grandchild, each seen through a connection of its own. What
//! the pane says about them is never the evidence.

use std::{
    io::{BufRead as _, BufReader, ErrorKind, Read as _},
    net::{TcpListener, TcpStream},
    time::{Duration, Instant},
};

use super::{TIME_LIMIT, wait_for};

/// Where the processes of one test connect to.
pub struct Family {
    listener: TcpListener,
}

/// One process that connected.
pub struct Member {
    pub role: String,
    pub process_id: u32,
    connection: TcpStream,
}

impl Family {
    pub fn new() -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("a free port");
        listener.set_nonblocking(true).expect("a socket");
        Self { listener }
    }

    /// What `--connect` takes.
    pub fn address(&self) -> String {
        self.listener.local_addr().expect("an address").to_string()
    }

    /// The child and the grandchild, in this order, once both are there.
    pub fn wait_for_both(&self) -> (Member, Member) {
        let (first, second) = (self.wait_for_member(), self.wait_for_member());
        let (child, grandchild) = if first.role == "child" {
            (first, second)
        } else {
            (second, first)
        };
        assert_eq!(child.role, "child");
        assert_eq!(grandchild.role, "grandchild");
        (child, grandchild)
    }

    pub fn wait_for_member(&self) -> Member {
        let connection = wait_for("a connection", || match self.listener.accept() {
            Ok((connection, _)) => Some(connection),
            Err(error) if error.kind() == ErrorKind::WouldBlock => None,
            Err(error) => panic!("no connection: {error}"),
        });
        Member::greet(connection)
    }

    /// Whether anything has connected that was not waited for.
    pub fn has_visitor(&self) -> bool {
        self.listener.accept().is_ok()
    }
}

impl Member {
    fn greet(connection: TcpStream) -> Self {
        connection.set_nonblocking(false).expect("a socket");
        connection
            .set_read_timeout(Some(TIME_LIMIT))
            .expect("a socket");
        let mut line = String::new();
        BufReader::new(&connection)
            .read_line(&mut line)
            .expect("a first line");
        let (role, process_id) = line.trim_end().split_once(' ').expect("a role and an id");
        Self {
            role: role.to_owned(),
            process_id: process_id.parse().expect("a number"),
            connection,
        }
    }

    /// Whether the process still holds its connection.
    pub fn is_alive(&self) -> bool {
        self.connection.set_nonblocking(true).expect("a socket");
        let read = (&self.connection).read(&mut [0]);
        self.connection.set_nonblocking(false).expect("a socket");
        matches!(read, Err(error) if error.kind() == ErrorKind::WouldBlock)
    }

    /// Waits until the system has closed the connection, because the process
    /// is gone.
    pub fn wait_for_end(&self) {
        assert!(
            self.has_ended_within(TIME_LIMIT),
            "the {} is still alive",
            self.role
        );
    }

    pub fn has_ended_within(&self, limit: Duration) -> bool {
        let deadline = Instant::now() + limit;
        while self.is_alive() {
            if Instant::now() > deadline {
                return false;
            }
            std::thread::sleep(super::PAUSE);
        }
        true
    }
}
```

Create `crates/avandar-tui-pty/tests/support/temp_directory.rs`:

```rust
//! A directory for one test.

use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
};

/// Removed when the test ends.
pub struct TempDirectory(PathBuf);

impl TempDirectory {
    /// A new, empty directory with `name` in its own name.
    pub fn new(name: &str) -> Self {
        static NUM_MADE: AtomicU32 = AtomicU32::new(0);

        let number = NUM_MADE.fetch_add(1, Ordering::Relaxed);
        let name = format!("avandar-tui-pty {name} {} {number}", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&path).expect("a writable directory");
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TempDirectory {
    fn drop(&mut self) {
        // A program that is still ending may hold a file on Windows.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
```

In `crates/avandar-tui-pty/src/lib.rs`, replace:

```rust
mod status;
mod supervise;
```

with:

```rust
mod shutdown;
mod status;
mod supervise;
#[cfg(test)]
#[path = "../tests/support/mod.rs"]
mod test_support;
```

In `crates/avandar-tui-pty/src/lib.rs`, replace:

```rust
pub use screen::{PaneCell, PaneModes, PaneScreen};
```

with:

```rust
pub use screen::{PaneCell, PaneModes, PaneScreen};
pub use shutdown::ShutdownStage;
```

In `crates/avandar-tui-pty/src/pane.rs`, replace:

```rust

mod command;
```

with:

```rust

mod child;
mod command;
```

Create `crates/avandar-tui-pty/src/pane/child.rs`:

```rust
#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-pty/src/pane/child/tests.rs`:

```rust
//! Real children, without a pane around them.

#[cfg(unix)]
mod exits;
mod input;
mod lifetime;

use std::sync::{Arc, Condvar, Mutex, PoisonError};

use super::*;
use crate::{
    PaneColors, PaneCommand, PaneModes,
    screen::{PaneScreen as _, emulator::Emulator},
    shutdown::{ExitCheck, Look, ProcessSystem as _, ShutdownStage},
    test_support::{TIME_LIMIT, echo_input, family::Family, wait_for},
};

const SIZE: Size = Size::new(80, 24);

type SharedWriter = Arc<Mutex<Box<dyn Write + Send>>>;

/// The least that can stand in for a pane: it reads what the child writes,
/// answers its questions, and remembers the modes it asked for.
struct Stand {
    process_id: u32,
    terminal: Terminal,
    processes: SystemProcesses,
    writer: SharedWriter,
    modes: Arc<(Mutex<PaneModes>, Condvar)>,
}

impl Stand {
    fn new(started: StartedChild) -> Self {
        let writer: SharedWriter = Arc::new(Mutex::new(started.writer));
        let modes = Arc::new((Mutex::new(PaneModes::default()), Condvar::new()));
        let reader = started.reader;
        let (reply_writer, reader_modes) = (Arc::clone(&writer), Arc::clone(&modes));
        std::thread::spawn(move || answer(reader, &reply_writer, &reader_modes));
        std::thread::spawn(move || started.exit_waiter.wait());
        Self {
            process_id: started.process_id,
            terminal: started.terminal,
            processes: started.processes,
            writer,
            modes,
        }
    }

    fn start(command: &PaneCommand) -> Self {
        let launch = Launch::resolve(command).expect("a program");
        Self::new(start_in_time(|| start(&launch, SIZE), || ()))
    }

    fn write(&self, bytes: &[u8]) {
        let mut writer = self.writer.lock().expect("no writer panics");
        writer.write_all(bytes).expect("a terminal");
        writer.flush().expect("a terminal");
    }

    /// Waits until the child has asked for what `is_wanted` looks at.
    fn wait_for_modes(&self, is_wanted: impl Fn(PaneModes) -> bool) -> PaneModes {
        let (modes, changed) = &*self.modes;
        let (modes, waited) = changed
            .wait_timeout_while(modes.lock().expect("a lock"), TIME_LIMIT, |modes| {
                !is_wanted(*modes)
            })
            .expect("a lock");
        assert!(!waited.timed_out(), "the child asked for {modes:?} only");
        *modes
    }

    fn wait_for_exit(&mut self) -> crate::PaneExit {
        wait_for("the exit", || match self.processes.check_exit() {
            ExitCheck::Exited(exit) => Some(exit),
            _ => None,
        })
    }

    fn look(&mut self) -> Look {
        self.processes.look(TIME_LIMIT)
    }

    /// Waits until nothing is left, and gives up the child and its terminal.
    fn finish(mut self) {
        wait_for("an empty list", || {
            (self.look() == Look::Nothing).then_some(())
        });
        self.processes.collect();
        self.processes.close_terminal();
    }
}

fn answer(
    mut reader: Box<dyn Read + Send>,
    writer: &SharedWriter,
    modes: &(Mutex<PaneModes>, Condvar),
) {
    let mut emulator = Emulator::new(SIZE, 100);
    let mut buffer = [0; 4096];
    while let Ok(num_read) = reader.read(&mut buffer) {
        if num_read == 0 {
            return;
        }
        for asked in emulator.feed(&buffer[..num_read]) {
            if let Some(reply) = asked.question.to_reply(asked.cursor, PaneColors::default()) {
                let mut writer = writer.lock().unwrap_or_else(PoisonError::into_inner);
                let _ = writer.write_all(&reply).and_then(|()| writer.flush());
            }
        }
        *modes.0.lock().unwrap_or_else(PoisonError::into_inner) = emulator.view().modes();
        modes.1.notify_all();
    }
}

/// On Windows the crate refuses a start that took too long. That says something
/// about the machine and nothing about the crate, so this calls `note_refusal`
/// and starts again.
fn start_in_time(
    mut start_once: impl FnMut() -> Result<StartedChild, PtyError>,
    mut note_refusal: impl FnMut(),
) -> StartedChild {
    wait_for("a start in time", || match start_once() {
        Ok(started) => Some(started),
        Err(PtyError::Contain { source: None }) => {
            note_refusal();
            None
        }
        Err(error) => panic!("no child: {error:?}"),
    })
}

/// `echo_input`, whose first act is to start a grandchild.
fn command_with_grandchild(family: &Family, kinship: &str) -> PaneCommand {
    PaneCommand::new(echo_input()).with_arguments([
        "--connect",
        &family.address(),
        "--spawn-child",
        kinship,
    ])
}
```

Create `crates/avandar-tui-pty/src/pane/child/tests/exits.rs`:

```rust
//! What macOS and Linux say about an ended child.

use rustix::process::{Pid, WaitId, WaitIdOptions, test_kill_process_group, waitid};

use super::*;
use crate::PaneExit;

fn to_pid(process_id: u32) -> Pid {
    i32::try_from(process_id)
        .ok()
        .and_then(Pid::from_raw)
        .expect("a process id")
}

impl Stand {
    /// Whether the ended child still holds its id.
    fn is_uncollected(&self) -> bool {
        let options = WaitIdOptions::EXITED | WaitIdOptions::NOWAIT | WaitIdOptions::NOHANG;
        let child = WaitId::Pid(to_pid(self.process_id));
        waitid(child, options).is_ok_and(|status| status.is_some())
    }
}

#[test]
fn an_ended_child_keeps_its_id_while_something_it_left_is_alive() {
    let family = Family::new();
    let command = command_with_grandchild(&family, "own-group").with_arguments(["--exit", "0"]);
    let mut stand = Stand::start(&command);
    let (_child, grandchild) = family.wait_for_both();
    stand.wait_for_exit();

    assert_eq!(stand.look(), Look::Something(1));
    assert!(stand.is_uncollected());

    stand.processes.signal(ShutdownStage::Kill, TIME_LIMIT);
    grandchild.wait_for_end();
    wait_for("an empty list", || {
        (stand.look() == Look::Nothing).then_some(())
    });
    assert!(stand.is_uncollected());
    stand.processes.collect();
    assert_eq!(stand.processes.check_exit(), ExitCheck::Lost);
}

#[test]
fn an_ended_child_alone_is_nothing() {
    let mut stand = Stand::start(&PaneCommand::new("true"));
    stand.wait_for_exit();

    assert_eq!(stand.look(), Look::Nothing);
    // The test signal alone would not tell: Linux takes it, macOS refuses it.
    let is_taken = test_kill_process_group(to_pid(stand.process_id)).is_ok();
    assert_eq!(is_taken, cfg!(not(target_os = "macos")));
    stand.finish();
}

#[test]
fn a_signal_that_ended_a_child_is_told() {
    let mut stand = Stand::start(&PaneCommand::new("cat"));

    stand.processes.signal(ShutdownStage::Kill, TIME_LIMIT);

    let expected = PaneExit {
        code: None,
        signal: Some(9),
    };
    assert_eq!(stand.wait_for_exit(), expected);
    stand.finish();
}

#[test]
fn the_systems_own_processes_are_never_children() {
    let mut stand = Stand::start(&PaneCommand::new("true"));

    for process_id in [0, 1, u32::MAX] {
        let result = SystemProcesses::new(process_id, stand.terminal.clone());
        assert!(matches!(result, Err(PtyError::Spawn { source: None })));
    }
    stand.wait_for_exit();
    stand.finish();
}
```

Create `crates/avandar-tui-pty/src/pane/child/tests/input.rs`:

```rust
//! What the app sends reaches the child. Proof 3: a child on this platform can
//! ask for bracketed paste, and gets one.

use super::*;
use crate::{
    paste_to_bytes,
    test_support::{echo_log::EchoLog, temp_directory::TempDirectory},
};

#[test]
fn a_child_that_asked_gets_one_marked_paste() {
    let directory = TempDirectory::new("paste");
    let log = EchoLog::new(directory.join("child.jsonl"));
    let command = PaneCommand::new(echo_input())
        .with_arguments(["--modes", "bracketed-paste", "--log"])
        .with_arguments([log.path()]);
    let stand = Stand::start(&command);
    log.wait_until_ready();

    let modes = stand.wait_for_modes(|modes| modes.is_bracketed_paste);
    stand.write(&paste_to_bytes("one\ntwo", modes));

    log.wait_for_input("\x1b[200~one\rtwo\x1b[201~");
}

#[test]
fn a_child_that_did_not_ask_gets_keys() {
    let directory = TempDirectory::new("keys");
    let log = EchoLog::new(directory.join("child.jsonl"));
    let command = PaneCommand::new(echo_input())
        .with_arguments(["--modes", "application-cursor", "--log"])
        .with_arguments([log.path()]);
    let stand = Stand::start(&command);
    log.wait_until_ready();

    let modes = stand.wait_for_modes(|modes| modes.is_application_cursor);
    stand.write(&paste_to_bytes("one\ntwo", modes));

    log.wait_for_input("one\rtwo");
}

#[test]
fn a_new_size_reaches_the_child() {
    let directory = TempDirectory::new("size");
    let log = EchoLog::new(directory.join("child.jsonl"));
    let command = PaneCommand::new(echo_input())
        .with_arguments(["--log"])
        .with_arguments([log.path()]);
    let stand = Stand::start(&command);
    log.wait_until_ready();

    stand
        .terminal
        .resize(Size::new(61, 17))
        .expect("a terminal");

    wait_for("the new size", || {
        let sizes = log.records_of("size");
        sizes
            .iter()
            .any(|size| size["columns"] == 61 && size["rows"] == 17)
            .then_some(())
    });
}
```

Create `crates/avandar-tui-pty/src/pane/child/tests/lifetime.rs`:

```rust
//! Proof 2: whatever happens to the child or to the app, nothing outlives it.

use super::*;

/// Kinships of a grandchild that outlives the child on this platform. On macOS
/// and Linux the end of the child hangs up its own group.
#[cfg(unix)]
const SURVIVORS: &[&str] = &["own-group"];
#[cfg(windows)]
const SURVIVORS: &[&str] = &["attached", "own-group", "detached"];

#[test]
fn a_grandchild_that_outlives_the_child_is_counted_and_ended() {
    for kinship in SURVIVORS {
        let family = Family::new();
        let command = command_with_grandchild(&family, kinship).with_arguments(["--exit", "7"]);
        let mut stand = Stand::start(&command);
        let (child, grandchild) = family.wait_for_both();

        assert_eq!(stand.wait_for_exit().code, Some(7), "{kinship}");
        child.wait_for_end();
        assert_eq!(stand.look(), Look::Something(1), "{kinship}");
        assert!(grandchild.is_alive(), "{kinship}");

        stand.processes.signal(ShutdownStage::Kill, TIME_LIMIT);

        grandchild.wait_for_end();
        stand.finish();
    }
}

#[test]
fn a_kill_ends_the_child_and_its_grandchild() {
    for kinship in SURVIVORS {
        let family = Family::new();
        let mut stand = Stand::start(&command_with_grandchild(&family, kinship));
        let (child, grandchild) = family.wait_for_both();
        assert_eq!(child.process_id, stand.process_id);

        stand.processes.signal(ShutdownStage::Kill, TIME_LIMIT);

        child.wait_for_end();
        grandchild.wait_for_end();
        stand.wait_for_exit();
        stand.finish();
    }
}

#[test]
fn a_second_kill_does_no_harm() {
    let family = Family::new();
    let mut stand = Stand::start(&command_with_grandchild(&family, SURVIVORS[0]));
    let (child, grandchild) = family.wait_for_both();

    for stage in [
        ShutdownStage::HangUp,
        ShutdownStage::Terminate,
        ShutdownStage::Kill,
        ShutdownStage::HangUp,
        ShutdownStage::Kill,
    ] {
        stand.processes.signal(stage, TIME_LIMIT);
    }

    child.wait_for_end();
    grandchild.wait_for_end();
    stand.finish();
}

/// On macOS and Linux this is the terminal's hang-up, which a program may
/// ignore. The jobs of Windows leave no choice.
#[test]
fn the_child_ends_with_its_app() {
    const ADDRESS_VARIABLE: &str = "AVANDAR_TUI_PTY_TEST_ADDRESS";
    const NAME: &str = "pane::child::tests::lifetime::the_child_ends_with_its_app";

    if let Ok(address) = std::env::var(ADDRESS_VARIABLE) {
        let command = PaneCommand::new(echo_input()).with_arguments([
            "--connect",
            &address,
            "--spawn-child",
            "attached",
        ]);
        let _stand = Stand::start(&command);
        loop {
            std::thread::park();
        }
    }

    let family = Family::new();
    let mut app = std::process::Command::new(std::env::current_exe().expect("this test"))
        .args(["--exact", NAME])
        .env(ADDRESS_VARIABLE, family.address())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("a second run of this test");
    let (child, grandchild) = family.wait_for_both();
    assert!(child.is_alive() && grandchild.is_alive());

    app.kill().expect("our own process");

    child.wait_for_end();
    grandchild.wait_for_end();
    app.wait().expect("an exit");
}
```

Create `crates/avandar-tui-pty/src/shutdown.rs`:

```rust
#[cfg(unix)]
mod unix;
```

Create `crates/avandar-tui-pty/src/shutdown/unix.rs`:

```rust
mod process_list;
```

Create `crates/avandar-tui-pty/src/shutdown/unix/process_list.rs`:

```rust
#[cfg(target_os = "linux")]
mod proc_files;
#[cfg(not(target_os = "linux"))]
mod ps;
```

Create `crates/avandar-tui-pty/src/shutdown/unix/process_list/proc_files.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TIME_LIMIT;

    fn line(name: &str, state: char, num_threads: u32) -> String {
        format!(
            "321 ({name}) {state} 1 320 319 34816 320 4194304 90 0 0 0 0 0 0 0 20 0 {num_threads} 0 12"
        )
    }

    const fn stat(is_live: bool) -> Stat {
        Stat {
            process: 321,
            group: 320,
            session: 319,
            is_live,
        }
    }

    #[test]
    fn a_name_cannot_shift_the_fields() {
        for name in ["sh", "a b", "x) Z 1 2 3", "(((", "\u{fffd}\n"] {
            assert_eq!(
                parse_stat(&line(name, 'S', 1)),
                Some(stat(true)),
                "{name:?}"
            );
        }
    }

    #[test]
    fn an_ended_process_is_not_live_unless_a_thread_goes_on() {
        assert_eq!(parse_stat(&line("sh", 'Z', 1)), Some(stat(false)));
        assert_eq!(parse_stat(&line("sh", 'X', 0)), Some(stat(false)));
        assert_eq!(parse_stat(&line("sh", 'Z', 3)), Some(stat(true)));
    }

    #[test]
    fn a_line_that_is_cut_short_is_not_understood() {
        assert_eq!(parse_stat("321 (sh) S 1 320"), None);
        assert_eq!(parse_stat(""), None);
    }

    #[test]
    fn the_first_process_must_prove_visibility_or_the_mount_must() {
        assert!(has_every_user(0, 42, || unreachable!()));
        assert!(has_every_user(0, 0, || unreachable!()));
        assert!(!has_every_user(42, 42, || false));
        let full = "0 0 4294967295";
        let hidden = "proc /proc proc rw,hidepid=invisible,gid=17 0 0\n";
        let open = "proc /proc proc rw 0 0\n";
        let sees = |mounts: &str, groups: &[u32], map: &str| {
            has_every_user(42, 42, || shows_every_user(mounts, groups, map))
        };
        assert!(!sees("", &[17], full));
        assert!(!sees(&format!("{open}{hidden}"), &[0], full));
        assert!(sees(&format!("{hidden}{open}"), &[], ""));
        assert!(sees(hidden, &[42, 17], full));
        assert!(!sees(hidden, &[17], "0 0 65536"));
        assert!(!sees(hidden, &[17], ""));
        assert!(!sees(&format!("{hidden}proc /proc/bus proc rw 0 0"), &[0], full));
        for (option, expected) in [
            ("off", true), ("0", true), ("noaccess", true), ("1", true),
            ("ptraceable", false), ("4", false), ("unknown", false),
        ] {
            let row = format!("proc /proc proc rw,hidepid={option} 0 0");
            assert_eq!(sees(&row, &[0], full), expected, "{option}");
        }
        assert!(sees("proc /proc proc rw,hidepid=2 0 0", &[0], full));
        assert!(!sees("proc /proc proc rw,hidepid=2 0 0", &[42], full));
    }

    #[test]
    fn a_list_without_the_sessions_first_process_is_not_trusted() {
        let nobody = Pid::from_raw(i32::MAX).expect("not zero");

        assert_eq!(read_session(nobody, TIME_LIMIT), None);
        assert!(read_session(rustix::process::getpid(), TIME_LIMIT).is_some());
    }
}
```

Create `crates/avandar-tui-pty/src/shutdown/unix/process_list/ps.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TIME_LIMIT;

    #[test]
    fn each_line_is_a_process_and_an_ended_one_is_not_live() {
        let row = |process, group, is_live| ListedProcess {
            process,
            group,
            is_live,
        };

        assert_eq!(
            parse_list("    1     1 Ss\n  42    40 S+\n  43    40 Z\n"),
            Some(vec![row(1, 1, true), row(42, 40, true), row(43, 40, false)])
        );
    }

    #[test]
    fn a_list_that_is_not_one_is_not_understood() {
        for list in ["", "ps: not allowed\n", "1 1\n", "1 1 S\n2 x S\n"] {
            assert_eq!(parse_list(list), None, "{list:?}");
        }
    }

    #[test]
    fn a_list_that_takes_too_long_is_none() {
        assert_eq!(run_ps(Duration::ZERO), None);
    }

    #[test]
    fn a_list_without_the_sessions_first_process_is_not_trusted() {
        let nobody = Pid::from_raw(i32::MAX).expect("not zero");

        assert_eq!(read_session(nobody, TIME_LIMIT), None);
        assert!(read_session(rustix::process::getpid(), TIME_LIMIT).is_some());
    }
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-pty`

Expected: FAIL to compile, with ``unresolved imports `crate::shutdown::ExitCheck` ``.

- [ ] **Step 3: Write the start and both platforms**

- `portable-pty` makes a Unix child the leader of a session. Everything in that
  session belongs to the pane, in whatever group it is.
- An exit is seen with `waitid` and `NOWAIT`, which leaves the child uncollected,
  so its id stays taken while a signal may still go to it.
- On Windows the child is put into both jobs before the pane's reader starts. The
  console answers its first program only after its terminal, which is that
  reader, has answered two questions.

In `Cargo.toml`, after:

```toml
vt100 = "0.16"
```

add:

```toml
# Pseudo-terminals for terminal panes, on every platform.
portable-pty = "0.9"
# Job objects, which hold a pane's child on Windows, without unsafe code.
win32job = "2.1"
```

In `crates/avandar-tui-pty/Cargo.toml`, replace:

```toml
crossterm.workspace = true
```

with:

```toml
crossterm.workspace = true
portable-pty.workspace = true
```

In `crates/avandar-tui-pty/Cargo.toml`, replace:

```toml
vt100.workspace = true
```

with:

```toml
vt100.workspace = true

[target.'cfg(unix)'.dependencies]
rustix = { workspace = true, features = ["process"] }

[target.'cfg(windows)'.dependencies]
win32job.workspace = true
```

In `crates/avandar-tui-pty/src/lib.rs`, replace:

```rust
mod screen;
```

with:

```rust
mod screen;
#[cfg_attr(not(test), expect(dead_code, reason = "a pane uses it"))]
```

In `crates/avandar-tui-pty/src/pane.rs`, replace:

```rust

pub use command::PaneCommand;
```

with:

```rust
mod terminal;

pub use command::PaneCommand;
pub use terminal::Terminal;
```

Create `crates/avandar-tui-pty/src/pane/terminal.rs`:

```rust
//! The app's end of a child's terminal.

use std::{
    error::Error,
    io,
    sync::{Arc, Mutex, PoisonError},
};

use portable_pty::{MasterPty, PtySize};
use ratatui::layout::Size;

use crate::PtyError;

/// The app's end of a child's terminal, shared by the pane, which changes its
/// size, and by the shutdown, which closes it.
#[derive(Clone)]
pub struct Terminal {
    /// `None` once it was closed.
    master: Arc<Mutex<Option<Box<dyn MasterPty + Send>>>>,
}

impl Terminal {
    pub fn new(master: Box<dyn MasterPty + Send>) -> Self {
        Self {
            master: Arc::new(Mutex::new(Some(master))),
        }
    }

    /// Tells the child its size. A closed terminal has none, which is fine.
    pub fn resize(&self, size: Size) -> Result<(), PtyError> {
        let master = self.master.lock().unwrap_or_else(PoisonError::into_inner);
        master.as_ref().map_or(Ok(()), |master| {
            master
                .resize(to_pty_size(size))
                .map_err(|error| PtyError::Resize {
                    source: to_system_error(&*error),
                })
        })
    }

    /// Closes it and returns at once. Windows may take until all output was
    /// read, so a thread of its own waits for that.
    pub fn close(&self) {
        let terminal = self.clone();
        let close = move || drop(terminal.take());
        if cfg!(windows) {
            // Without a thread the console stays open until the pane is gone.
            // The jobs end the child either way.
            let _ = std::thread::Builder::new()
                .name("pane-close".to_owned())
                .spawn(close);
        } else {
            close();
        }
    }

    fn take(&self) -> Option<Box<dyn MasterPty + Send>> {
        self.master
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }
}

pub const fn to_pty_size(size: Size) -> PtySize {
    PtySize {
        rows: size.height,
        cols: size.width,
        pixel_width: 0,
        pixel_height: 0,
    }
}

/// The system's error underneath, by its number. The text of the others holds
/// command lines and directories.
pub fn to_system_error(error: &(dyn Error + 'static)) -> Option<io::Error> {
    let mut cause = Some(error);
    while let Some(error) = cause {
        let number = error
            .downcast_ref::<io::Error>()
            .and_then(io::Error::raw_os_error);
        if let Some(number) = number {
            return Some(io::Error::from_raw_os_error(number));
        }
        cause = error.source();
    }
    None
}
```

In `crates/avandar-tui-pty/src/pane/child.rs`, replace:

```rust
#[cfg(test)]
```

with:

```rust
//! Starting a child on a terminal of its own. The only file that asks
//! `portable-pty` for something.

use std::{
    io::{Read, Write},
    time::Duration,
};

use portable_pty::{CommandBuilder, PtyPair, native_pty_system};
use ratatui::layout::Size;

use super::{
    launch::Launch,
    terminal::{Terminal, to_pty_size, to_system_error},
};
use crate::{
    PtyError,
    shutdown::{ExitWaiter, SystemProcesses},
};

/// A child that runs, and everything the pane needs of it.
pub struct StartedChild {
    pub process_id: u32,
    pub terminal: Terminal,
    pub reader: Box<dyn Read + Send>,
    pub writer: Box<dyn Write + Send>,
    pub processes: SystemProcesses,
    pub exit_waiter: ExitWaiter,
}

/// Starts `launch` on a new terminal of `size`. On an error nothing is left
/// running.
pub fn start(launch: &Launch, size: Size) -> Result<StartedChild, PtyError> {
    start_with_delay(launch, size, Duration::ZERO)
}

/// `delay` holds the child back on Windows for a test of the time limit.
fn start_with_delay(
    launch: &Launch,
    size: Size,
    delay: Duration,
) -> Result<StartedChild, PtyError> {
    #[cfg(windows)]
    let containment = windows::Containment::begin(delay)?;
    #[cfg(not(windows))]
    let _ = delay;
    let PtyPair { slave, master } = native_pty_system()
        .openpty(to_pty_size(size))
        .map_err(|error| to_open_error(&*error))?;
    // Both before the child starts, so that no failure leaves it running.
    let reader = master
        .try_clone_reader()
        .map_err(|error| to_open_error(&*error))?;
    let writer = master
        .take_writer()
        .map_err(|error| to_open_error(&*error))?;
    let terminal = Terminal::new(master);
    let child = slave
        .spawn_command(build_command(launch))
        .map_err(|error| PtyError::Spawn {
            source: to_system_error(&*error),
        })?;
    // The app's copy of the child's end would keep the terminal open.
    drop(slave);
    let process_id = child.process_id().ok_or(PtyError::Spawn { source: None })?;
    #[cfg(windows)]
    let (processes, exit_waiter) = containment.hold(child, terminal.clone())?;
    #[cfg(unix)]
    let (processes, exit_waiter) = SystemProcesses::new(process_id, terminal.clone())?;
    Ok(StartedChild {
        process_id,
        terminal,
        reader,
        writer,
        processes,
        exit_waiter,
    })
}

fn to_open_error(error: &(dyn std::error::Error + 'static)) -> PtyError {
    PtyError::OpenTerminal {
        source: to_system_error(error),
    }
}

fn build_command(launch: &Launch) -> CommandBuilder {
    let mut command = CommandBuilder::new(&launch.program);
    command.args(&launch.arguments);
    command.cwd(&launch.directory);
    // Without this it adds the app's variables and, on Windows, the registry's.
    command.env_clear();
    for (name, value) in &launch.variables {
        command.env(name, value);
    }
    command
}

#[cfg(windows)]
mod windows;

#[cfg(test)]
```

Create `crates/avandar-tui-pty/src/pane/child/windows.rs`:

```rust
//! Putting a child under the pane's control before it runs anything.
//!
//! `portable-pty` starts the child running, and what it starts before it is in
//! a job would never be in one. The console closes that gap. It answers its
//! first program only after its terminal has answered two questions, for the
//! cursor and for the kind of terminal. The pane is that terminal, and its
//! reader starts only after the child is in both jobs.

use std::time::{Duration, Instant};

use portable_pty::Child;

use crate::{
    PtyError,
    pane::terminal::Terminal,
    shutdown::{ExitWaiter, Jobs, SystemProcesses},
};

/// Newer consoles give up on their terminal: after one second at the earliest.
const TIME_LIMIT: Duration = Duration::from_millis(500);

/// How long a killed child may take to end.
const END_LIMIT: Duration = Duration::from_millis(500);

/// Two jobs that wait for a child, and until when it must be in them.
pub struct Containment {
    jobs: Jobs,
    deadline: Instant,
    delay: Duration,
}

impl Containment {
    /// Called before anything else of a start, because the time counts from
    /// there.
    pub fn begin(delay: Duration) -> Result<Self, PtyError> {
        let deadline = Instant::now() + TIME_LIMIT;
        let jobs = Jobs::create().map_err(|error| PtyError::Contain {
            source: Some(error),
        })?;
        Ok(Self {
            jobs,
            deadline,
            delay,
        })
    }

    /// Puts `child` into both jobs, or ends it.
    pub fn hold(
        self,
        mut child: Box<dyn Child + Send + Sync>,
        terminal: Terminal,
    ) -> Result<(SystemProcesses, ExitWaiter), PtyError> {
        std::thread::sleep(self.delay);
        let held = child.as_raw_handle().map(|process| self.jobs.hold(process));
        let is_in_time = Instant::now() < self.deadline;
        match held {
            Some(Ok(())) if is_in_time => Ok(SystemProcesses::new(child, self.jobs, terminal)),
            held => {
                end(child.as_mut());
                terminal.close();
                Err(PtyError::Contain {
                    source: held.and_then(Result::err),
                })
            }
        }
    }
}

/// Ends a child that has run nothing yet. What `kill` says about its success is
/// the wrong way round, so only the exit counts.
fn end(child: &mut dyn Child) {
    let _ = child.kill();
    let deadline = Instant::now() + END_LIMIT;
    while matches!(child.try_wait(), Ok(None)) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
}
```

In `crates/avandar-tui-pty/src/shutdown.rs`, replace:

```rust
#[cfg(unix)]
mod unix;
```

with:

```rust
//! Ending a child and everything it left, in stages.

mod system;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

pub use system::{ExitCheck, Look, ProcessSystem};
#[cfg(unix)]
pub use unix::{ExitWaiter, SystemProcesses};
#[cfg(windows)]
pub use windows::{ExitWaiter, Jobs, SystemProcesses};

/// The stages, in order.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ShutdownStage {
    /// The terminal hung up.
    HangUp,
    /// The processes were asked to end.
    Terminate,
    /// The processes were killed.
    Kill,
}
```

Create `crates/avandar-tui-pty/src/shutdown/system.rs`:

```rust
//! What a platform must be able to do for one child.

use std::time::Duration;

use super::ShutdownStage;
use crate::PaneExit;

/// The answer to "did the child end?". Asking collects nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExitCheck {
    Running,
    Exited(PaneExit),
    /// Something else collected the child.
    #[cfg_attr(windows, expect(dead_code, reason = "a finished shutdown asks for it"))]
    Lost,
    Unknown,
}

/// The answer to "what is left of an ended child?".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// This many live processes, at least.
    Something(usize),
    Nothing,
    Uncertain,
}

/// What a platform can do for one child. Every call is made under the lock.
pub trait ProcessSystem {
    fn check_exit(&mut self) -> ExitCheck;
    /// Takes no longer than `limit`.
    fn look(&mut self, limit: Duration) -> Look;
    /// Does what `stage` calls for. Takes no longer than `limit`.
    fn signal(&mut self, stage: ShutdownStage, limit: Duration);
    /// Gives the child's id back to the system.
    fn collect(&mut self);
    /// Closes the app's end of the child's terminal.
    fn close_terminal(&mut self);
}
```

In `crates/avandar-tui-pty/src/shutdown/unix.rs`, replace:

```rust
mod process_list;
```

with:

```rust
//! Signals, sessions and the process list on macOS and Linux.
//!
//! `portable-pty` makes the child the leader of a session, whose id is the
//! child's. What belongs to the pane is every process in that session, in
//! whatever group: a shell gives each command a group of its own.

mod process_list;

use std::time::Duration;

use process_list::ProcessRow;
use rustix::{
    io::Errno,
    process::{Pid, Signal, WaitId, WaitIdOptions, WaitIdStatus},
};

use super::{ExitCheck, Look, ProcessSystem, ShutdownStage};
use crate::{PaneExit, PtyError, pane::Terminal};

/// Waits for the child's exit and leaves it uncollected.
pub struct ExitWaiter {
    child: Pid,
}

impl ExitWaiter {
    /// Returns when the child ended, or when the system will not say.
    pub fn wait(self) {
        while matches!(
            wait_for(self.child, WaitIdOptions::NOWAIT),
            Err(Errno::INTR)
        ) {}
    }
}

/// The child's session.
pub struct SystemProcesses {
    child: Pid,
    terminal: Terminal,
    /// What the latest look found alive, until a signal has used it.
    live_rows: Option<Vec<ProcessRow>>,
}

impl SystemProcesses {
    /// The child `process_id` and its terminal.
    pub fn new(process_id: u32, terminal: Terminal) -> Result<(Self, ExitWaiter), PtyError> {
        let child = i32::try_from(process_id)
            .ok()
            .and_then(Pid::from_raw)
            .filter(|child| !child.is_init())
            .ok_or(PtyError::Spawn { source: None })?;
        let processes = Self {
            child,
            terminal,
            live_rows: None,
        };
        Ok((processes, ExitWaiter { child }))
    }
}

impl ProcessSystem for SystemProcesses {
    fn check_exit(&mut self) -> ExitCheck {
        match wait_for(self.child, WaitIdOptions::NOWAIT | WaitIdOptions::NOHANG) {
            Ok(None) => ExitCheck::Running,
            Ok(Some(status)) => ExitCheck::Exited(to_exit(&status)),
            Err(Errno::CHILD) => ExitCheck::Lost,
            Err(_) => ExitCheck::Unknown,
        }
    }

    fn look(&mut self, limit: Duration) -> Look {
        let Some(rows) = process_list::read_session(self.child, limit) else {
            return Look::Uncertain;
        };
        let num_live = rows.len();
        self.live_rows = Some(rows);
        if num_live > 0 {
            Look::Something(num_live)
        } else if can_group_still_be_signalled(self.child) {
            Look::Uncertain
        } else {
            Look::Nothing
        }
    }

    fn signal(&mut self, stage: ShutdownStage, limit: Duration) {
        let signal = match stage {
            ShutdownStage::HangUp => Signal::HUP,
            ShutdownStage::Terminate => Signal::TERM,
            ShutdownStage::Kill => Signal::KILL,
        };
        let rows = self
            .live_rows
            .take()
            .or_else(|| process_list::read_session(self.child, limit))
            .unwrap_or_default();
        // A failure means that nobody is there any more, which the next look
        // finds out.
        let _ = rustix::process::kill_process_group(self.child, signal);
        let mut done = vec![self.child];
        for row in rows {
            if !done.contains(&row.group) && row.is_still_in(self.child) {
                let _ = rustix::process::kill_process_group(row.group, signal);
                done.push(row.group);
            }
        }
    }

    fn collect(&mut self) {
        let _ = wait_for(self.child, WaitIdOptions::NOHANG);
    }

    fn close_terminal(&mut self) {
        self.terminal.close();
    }
}

fn wait_for(child: Pid, options: WaitIdOptions) -> Result<Option<WaitIdStatus>, Errno> {
    rustix::process::waitid(WaitId::Pid(child), options | WaitIdOptions::EXITED)
}

fn to_exit(status: &WaitIdStatus) -> PaneExit {
    PaneExit {
        code: status.exit_status().map(i32::cast_unsigned),
        signal: status.terminating_signal(),
    }
}

/// macOS refuses the test signal when only an ended process is left in the
/// group. Success there contradicts a list without a live process.
#[cfg(target_os = "macos")]
fn can_group_still_be_signalled(group: Pid) -> bool {
    rustix::process::test_kill_process_group(group).is_ok()
}

/// On Linux the test succeeds for an ended child alone, so it says nothing.
#[cfg(not(target_os = "macos"))]
const fn can_group_still_be_signalled(_group: Pid) -> bool {
    false
}
```

In `crates/avandar-tui-pty/src/shutdown/unix/process_list.rs`, replace:

```rust
#[cfg(target_os = "linux")]
```

with:

```rust
//! The live processes of one session.

#[cfg(target_os = "linux")]
```

In `crates/avandar-tui-pty/src/shutdown/unix/process_list.rs`, replace:

```rust
mod ps;
```

with:

```rust
mod ps;

use rustix::process::{Pid, RawPid};

#[cfg(target_os = "linux")]
pub use proc_files::read_session;
#[cfg(not(target_os = "linux"))]
pub use ps::read_session;

/// A live process, and the group it is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessRow {
    pub process: Pid,
    pub group: Pid,
}

impl ProcessRow {
    /// `None` for the system's own processes, which have no ids of their own.
    fn new(process: RawPid, group: RawPid) -> Option<Self> {
        Some(Self {
            process: Pid::from_raw(process)?,
            group: Pid::from_raw(group).filter(|group| !group.is_init())?,
        })
    }

    /// Whether the process is where the list said, right now. Asked before its
    /// group gets a signal, because the list is a moment old.
    pub fn is_still_in(self, session: Pid) -> bool {
        rustix::process::getsid(Some(self.process)) == Ok(session)
            && rustix::process::getpgid(Some(self.process)) == Ok(self.group)
    }
}
```

In `crates/avandar-tui-pty/src/shutdown/unix/process_list/proc_files.rs`, replace:

```rust
#[cfg(test)]
```

with:

```rust
//! The process list of Linux.

use std::{
    fs, io,
    path::Path,
    time::{Duration, Instant},
};

use rustix::{
    io::Errno,
    process::{Pid, RawPid},
};

use super::ProcessRow;

/// The live processes in `session`. `None` when the list cannot be read, cannot
/// be understood, or takes longer than `limit`. Also when the session's first
/// process is not in it: that one is there until it is collected, so such a
/// list hides something.
pub fn read_session(session: Pid, limit: Duration) -> Option<Vec<ProcessRow>> {
    let deadline = Instant::now() + limit;
    let session = session.as_raw_nonzero().get();
    use std::os::unix::fs::MetadataExt as _;
    fs::read("/proc/1/stat").ok()?;
    let owner = fs::metadata("/proc/1").ok()?.uid();
    let user = rustix::process::geteuid().as_raw();
    if !has_every_user(owner, user, mount_shows_every_user) {
        return None;
    }
    let mut rows = Vec::new();
    let mut has_first = false;
    for entry in fs::read_dir("/proc").ok()? {
        if Instant::now() > deadline {
            return None;
        }
        let path = entry.ok()?.path();
        if !is_process(&path) {
            continue;
        }
        let Some(line) = read_stat(&path).ok()? else {
            continue;
        };
        let stat = parse_stat(&line)?;
        has_first |= stat.process == session;
        if stat.is_live && stat.session == session {
            rows.extend(ProcessRow::new(stat.process, stat.group));
        }
    }
    (has_first && Instant::now() <= deadline).then_some(rows)
}

fn has_every_user(owner: u32, user: u32, check_mount: impl FnOnce() -> bool) -> bool {
    owner != user || user == 0 || check_mount()
}

fn mount_shows_every_user() -> bool {
    use rustix::process::{Gid, getegid, getgroups};

    let mounts = fs::read("/proc/self/mounts").unwrap_or_default();
    let map = fs::read_to_string("/proc/self/gid_map").unwrap_or_default();
    let mut groups = getgroups().unwrap_or_default();
    groups.push(getegid());
    let groups: Vec<_> = groups.into_iter().map(Gid::as_raw).collect();
    shows_every_user(&String::from_utf8_lossy(&mounts), &groups, &map)
}

fn shows_every_user(mounts: &str, groups: &[u32], map: &str) -> bool {
    let Some((_, mount)) = mounts.lines().rev().find_map(|line| line.split_once(" /proc ")) else {
        return false;
    };
    let setting = |key: &str| mount.split([',', ' ']).find_map(|part| part.strip_prefix(key));
    match setting("hidepid=") {
        None | Some("off" | "0" | "noaccess" | "1") => true,
        Some("invisible" | "2") => {
            let exempt = setting("gid=").unwrap_or("0");
            map.split_whitespace().eq(["0", "0", "4294967295"])
                && groups.iter().any(|group| group.to_string() == exempt)
        }
        Some(_) => false,
    }
}

fn is_process(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|name| name.as_encoded_bytes().iter().all(u8::is_ascii_digit))
}

/// `None` when the process was collected since the directory was read.
fn read_stat(path: &Path) -> io::Result<Option<String>> {
    match fs::read(path.join("stat")) {
        Ok(line) => Ok(Some(String::from_utf8_lossy(&line).into_owned())),
        Err(error)
            if error.kind() == io::ErrorKind::NotFound
                || error.raw_os_error() == Some(Errno::SRCH.raw_os_error()) =>
        {
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

/// One line of `/proc/<pid>/stat`.
#[derive(Debug, PartialEq, Eq)]
struct Stat {
    process: RawPid,
    group: RawPid,
    session: RawPid,
    is_live: bool,
}

/// The program's name stands in parentheses and may hold any character, so the
/// fields are counted from the last closing one.
fn parse_stat(line: &str) -> Option<Stat> {
    const NUM_THREADS_FIELD: usize = 17;

    let (start, rest) = line.rsplit_once(')')?;
    let fields: Vec<&str> = rest.split_ascii_whitespace().collect();
    let has_ended = matches!(*fields.first()?, "Z" | "X" | "x");
    // The first thread may have ended while others go on.
    let num_threads: u32 = fields.get(NUM_THREADS_FIELD)?.parse().ok()?;
    Some(Stat {
        process: start.split_once(' ')?.0.parse().ok()?,
        group: fields.get(2)?.parse().ok()?,
        session: fields.get(3)?.parse().ok()?,
        is_live: !has_ended || num_threads > 1,
    })
}

#[cfg(test)]
```

In `crates/avandar-tui-pty/src/shutdown/unix/process_list/ps.rs`, replace:

```rust
#[cfg(test)]
```

with:

```rust
//! The process list of macOS, where only `ps` shows every user's processes
//! without `unsafe` code here.

use std::{
    io::Read as _,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    process::{Pid, RawPid},
};

use super::ProcessRow;

/// The live processes in `session`. `None` when the list cannot be read, cannot
/// be understood, or takes longer than `limit`. Also when the session's first
/// process is not in it: that one is there until it is collected, so such a
/// list hides something.
pub fn read_session(session: Pid, limit: Duration) -> Option<Vec<ProcessRow>> {
    let listed = parse_list(&run_ps(limit)?)?;
    listed
        .iter()
        .find(|row| row.process == session.as_raw_nonzero().get())?;
    let rows = listed
        .into_iter()
        .filter(|row| row.is_live)
        .filter_map(|row| ProcessRow::new(row.process, row.group))
        .filter(|row| rustix::process::getsid(Some(row.process)) == Ok(session))
        .collect();
    Some(rows)
}

fn run_ps(limit: Duration) -> Option<String> {
    let deadline = Instant::now() + limit;
    let mut ps = Command::new("/bin/ps")
        .args(["-A", "-o", "pid=,pgid=,stat="])
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let output = read_until(&mut ps, deadline);
    if output.is_none() {
        let _ = ps.kill();
    }
    // Something else in the app may have collected it. The output is whole.
    let _ = ps.wait();
    output
}

/// Everything `ps` printed. `None` when it is not done at `deadline`.
fn read_until(ps: &mut Child, deadline: Instant) -> Option<String> {
    let mut stdout = ps.stdout.take()?;
    let mut output = Vec::new();
    let mut buffer = [0; 16 * 1024];
    loop {
        let time_left = deadline.checked_duration_since(Instant::now())?;
        let timeout = Timespec::try_from(time_left).ok()?;
        let mut waiting = [PollFd::new(&stdout, PollFlags::IN)];
        if poll(&mut waiting, Some(&timeout)).ok()? == 0 {
            return None;
        }
        match stdout.read(&mut buffer).ok()? {
            0 => return String::from_utf8(output).ok(),
            num_read => output.extend_from_slice(buffer.get(..num_read)?),
        }
    }
}

/// One line of the list.
#[derive(Debug, PartialEq, Eq)]
struct ListedProcess {
    process: RawPid,
    group: RawPid,
    is_live: bool,
}

/// `None` when any line is not what was asked for. An empty list is not
/// understood either: `ps` itself is running.
fn parse_list(list: &str) -> Option<Vec<ListedProcess>> {
    let rows: Vec<ListedProcess> = list.lines().map(parse_line).collect::<Option<_>>()?;
    (!rows.is_empty()).then_some(rows)
}

fn parse_line(line: &str) -> Option<ListedProcess> {
    let mut fields = line.split_ascii_whitespace();
    Some(ListedProcess {
        process: fields.next()?.parse().ok()?,
        group: fields.next()?.parse().ok()?,
        is_live: !fields.next()?.starts_with('Z'),
    })
}

#[cfg(test)]
```

Create `crates/avandar-tui-pty/src/shutdown/windows.rs`:

```rust
//! Two jobs and the console.
//!
//! The outer job has no limits and is asked what is left. The inner one ends
//! every process in it when its only handle closes, also when the app dies.
//! `win32job` has no call that ends a job, so one job could either be asked or
//! be closed, not both.

use std::{
    io,
    os::windows::io::RawHandle,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use win32job::{ExtendedLimitInfo, Job};

use super::{ExitCheck, Look, ProcessSystem, ShutdownStage};
use crate::{PaneExit, pane::Terminal};

/// Both jobs of one child.
pub struct Jobs {
    outer: Job,
    inner: Job,
}

impl Jobs {
    pub fn create() -> io::Result<Self> {
        let mut limits = ExtendedLimitInfo::new();
        limits.limit_kill_on_job_close();
        Ok(Self {
            outer: Job::create()?,
            inner: Job::create_with_limit_info(&limits)?,
        })
    }

    /// Puts a process into both. What it starts from then on is in both too.
    pub fn hold(&self, process: RawHandle) -> io::Result<()> {
        let process = process.expose_provenance().cast_signed();
        self.outer.assign_process(process)?;
        self.inner.assign_process(process)?;
        Ok(())
    }
}

/// How many processes are alive in the job.
fn count_live(job: &Job) -> io::Result<usize> {
    let info = job.query_basic_and_io_accounting_info()?;
    Ok(usize::try_from(info.active_processes).unwrap_or(usize::MAX))
}

/// What the waiting thread learned about the child's end.
type SharedExit = Arc<Mutex<ExitCheck>>;

/// Waits for the child's exit. On Windows this collects nothing: an id is taken
/// for as long as a handle is open.
pub struct ExitWaiter {
    child: Box<dyn portable_pty::Child + Send + Sync>,
    exit: SharedExit,
}

impl ExitWaiter {
    /// Returns when the child ended, or when the system will not say.
    pub fn wait(mut self) {
        // Not `try_wait`, which takes the exit code 259 for a running child.
        let check = self.child.wait().map_or(ExitCheck::Unknown, |status| {
            ExitCheck::Exited(PaneExit {
                code: Some(status.exit_code()),
                signal: None,
            })
        });
        *self.exit.lock().unwrap_or_else(PoisonError::into_inner) = check;
    }
}

/// Everything in the child's jobs.
pub struct SystemProcesses {
    outer: Job,
    /// `None` once it was closed.
    inner: Option<Job>,
    terminal: Terminal,
    exit: SharedExit,
}

impl SystemProcesses {
    /// The child whose process both `jobs` hold.
    pub fn new(
        child: Box<dyn portable_pty::Child + Send + Sync>,
        jobs: Jobs,
        terminal: Terminal,
    ) -> (Self, ExitWaiter) {
        let exit = Arc::new(Mutex::new(ExitCheck::Running));
        let waiter = ExitWaiter {
            child,
            exit: Arc::clone(&exit),
        };
        let processes = Self {
            outer: jobs.outer,
            inner: Some(jobs.inner),
            terminal,
            exit,
        };
        (processes, waiter)
    }
}

impl ProcessSystem for SystemProcesses {
    fn check_exit(&mut self) -> ExitCheck {
        self.exit
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn look(&mut self, _limit: Duration) -> Look {
        match count_live(&self.outer) {
            Ok(0) => Look::Nothing,
            Ok(num_live) => Look::Something(num_live),
            Err(_) => Look::Uncertain,
        }
    }

    fn signal(&mut self, stage: ShutdownStage, _limit: Duration) {
        match stage {
            // Tells every process on the console to end.
            ShutdownStage::HangUp => self.terminal.close(),
            ShutdownStage::Terminate => {}
            ShutdownStage::Kill => drop(self.inner.take()),
        }
    }

    fn collect(&mut self) {
        drop(self.inner.take());
    }

    fn close_terminal(&mut self) {
        self.terminal.close();
    }
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-pty`

Require the new child and process-list tests and the baseline. The Linux
reader is compiled only on Linux. Reserve the Linux build volume and run
`just linux cargo test -p avandar-tui-pty --lib the_first_process_must_prove_visibility_or_the_mount_must`.
Check the named test actually ran and passed. Exercise the Linux session
reader with `just linux cargo test -p avandar-tui-pty shutdown::unix::process_list`.
Keep the pane's session search and time limit independent of the task
runner. An unreadable, incomplete or late list is uncertain. Do not apply
the abandoned-task collection exception to panes.

- [ ] **Step 5: Commit**

```sh
git add Cargo.toml Cargo.lock crates/avandar-tui-pty
git commit -m "feat(pty): start a child on a terminal and see what is left of it"
```

### Task 4: The Windows proofs

**Files:**

- Create: `crates/avandar-tui-pty/src/pane/child/tests/containment.rs`, `crates/avandar-tui-pty/src/pane/child/tests/scripts.rs`
- Change: `crates/avandar-tui-pty/src/pane/child/tests.rs`, `crates/avandar-tui-pty/examples/echo_input/program.rs`

- [ ] **Step 1: Write proofs 1, 4 and 5**

In `crates/avandar-tui-pty/src/pane/child/tests.rs`, replace:

```rust

#[cfg(unix)]
```

with:

```rust

#[cfg(windows)]
mod containment;
#[cfg(unix)]
```

In `crates/avandar-tui-pty/src/pane/child/tests.rs`, replace:

```rust
mod lifetime;
```

with:

```rust
mod lifetime;
#[cfg(windows)]
mod scripts;
```

Create `crates/avandar-tui-pty/src/pane/child/tests/containment.rs`:

```rust
//! Proof 1: nothing a child starts is ever outside its jobs.

use std::sync::atomic::{AtomicBool, Ordering};

use super::*;
use crate::test_support::temp_directory::TempDirectory;

const NUM_STARTS: usize = 200;

#[test]
fn a_grandchild_started_at_once_is_always_held() {
    start_again_and_again();
}

#[test]
fn a_grandchild_started_at_once_is_always_held_on_a_busy_machine() {
    let is_done = AtomicBool::new(false);
    let num_threads = 2 * std::thread::available_parallelism().map_or(4, usize::from);
    std::thread::scope(|scope| {
        for _ in 0..num_threads {
            scope.spawn(|| {
                while !is_done.load(Ordering::Relaxed) {
                    std::hint::spin_loop();
                }
            });
        }
        // Set also when an assertion fails, or the scope would never end.
        let result = std::panic::catch_unwind(start_again_and_again);
        is_done.store(true, Ordering::Relaxed);
        if let Err(panic) = result {
            std::panic::resume_unwind(panic);
        }
    });
}

fn start_again_and_again() {
    let mut num_refused = 0;
    for number in 0..NUM_STARTS {
        let family = Family::new();
        let command = command_with_grandchild(&family, "detached");
        let launch = Launch::resolve(&command).expect("a program");
        let note_refusal = || {
            assert!(!family.has_visitor(), "start {number} ran before its job");
            num_refused += 1;
        };
        let started = start_in_time(|| start(&launch, SIZE), note_refusal);
        let mut stand = Stand::new(started);
        let (child, grandchild) = family.wait_for_both();

        assert_eq!(stand.look(), Look::Something(2), "start {number}");

        stand.processes.signal(ShutdownStage::Kill, TIME_LIMIT);
        child.wait_for_end();
        grandchild.wait_for_end();
        stand.finish();
    }
    // Past the test's own capture, so that a green run shows the number too. It
    // depends on the machine, so nothing fails over it.
    let _ = writeln!(
        std::io::stderr(),
        "{num_refused} starts were refused for being late, and {NUM_STARTS} were held"
    );
}

#[test]
fn a_child_runs_nothing_before_it_is_held() {
    let family = Family::new();
    let launch = Launch::resolve(&command_with_grandchild(&family, "attached")).expect("a program");

    let check = || {
        assert!(
            !family.has_visitor(),
            "the child ran before its job held it"
        );
    };
    let delay = Duration::from_millis(300);
    let started = start_in_time(|| start_with_delay(&launch, SIZE, delay), check);
    check();

    let mut stand = Stand::new(started);
    let (child, grandchild) = family.wait_for_both();
    assert_eq!(stand.look(), Look::Something(2));
    stand.processes.signal(ShutdownStage::Kill, TIME_LIMIT);
    child.wait_for_end();
    grandchild.wait_for_end();
}

#[test]
fn a_child_that_is_held_too_late_is_ended() {
    let directory = TempDirectory::new("late");
    let program = directory.join("echo_input.exe");
    std::fs::copy(echo_input(), &program).expect("a copy");
    let family = Family::new();
    let command = PaneCommand::new(&program).with_arguments(["--connect", &family.address()]);
    let launch = Launch::resolve(&command).expect("a program");

    let result = start_with_delay(&launch, SIZE, Duration::from_millis(600));

    assert!(matches!(result, Err(PtyError::Contain { source: None })));
    // Windows deletes no program that is still running.
    wait_for("the end of the child", || {
        std::fs::remove_file(&program).is_ok().then_some(())
    });
    assert!(!family.has_visitor(), "the child ran");
}
```

Create `crates/avandar-tui-pty/src/pane/child/tests/scripts.rs`:

```rust
//! Proofs 4 and 5: a command script gets every argument as it was given, with
//! no more variables than a pane passes by default.

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

use serde_json::json;

use super::*;
use crate::{
    PaneEnvironment,
    test_support::{echo_log::EchoLog, temp_directory::TempDirectory},
};

const ARGUMENTS: [&str; 20] = [
    "",
    "two words",
    r#"say "hello & world""#,
    r#"a\"b"#,
    r"C:\folder\",
    "%PATH%",
    "100%",
    "%1",
    "!PATH!",
    "^",
    "&",
    "|",
    "<",
    ">",
    "(",
    ")",
    "漢字",
    "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}",
    "plain",
    r#"^ & | < > ( ) %PATH% !x! "漢字" \"#,
];

/// What npm 11 writes for a program of its own, line by line.
const NPM_SHIM: &str = "@ECHO off\r\n\
    GOTO start\r\n\
    :find_dp0\r\n\
    SET dp0=%~dp0\r\n\
    EXIT /b\r\n\
    :start\r\n\
    SETLOCAL\r\n\
    CALL :find_dp0\r\n\
    \"%dp0%\\echo_input.exe\"   %*\r\n";

const SHORT_SHIM: &str = "@\"%~dp0echo_input.exe\" %*\r\n";

/// A directory with a space in its name, the program, and both shims.
fn create_shims() -> TempDirectory {
    let directory = TempDirectory::new("shims");
    std::fs::copy(echo_input(), directory.join("echo_input.exe")).expect("a copy");
    std::fs::write(directory.join("short-shim.cmd"), SHORT_SHIM).expect("a file");
    std::fs::write(directory.join("npm-shim.cmd"), NPM_SHIM).expect("a file");
    std::fs::write(directory.join("path-shim.cmd"), "@echo_input.exe %*\r\n").expect("a file");
    directory
}

/// The app's own `PATH` with `directory` in front.
fn environment_with_path(directory: &Path) -> PaneEnvironment {
    let own = std::env::var_os("PATH").unwrap_or_default();
    let directories = std::iter::once(directory.to_owned()).chain(std::env::split_paths(&own));
    let path = std::env::join_paths(directories).expect("plain names");
    PaneEnvironment::cleared().with_variable("PATH", path)
}

fn check_arguments(directory: &TempDirectory, program: PathBuf) {
    let logs = TempDirectory::new("arguments");
    let log = EchoLog::new(logs.join("child.jsonl"));
    let family = Family::new();
    let options: [OsString; 5] = [
        "--log".into(),
        log.path().into(),
        "--connect".into(),
        family.address().into(),
        "--".into(),
    ];
    let command = PaneCommand::new(program)
        .with_arguments(options)
        .with_arguments(ARGUMENTS)
        .with_environment(environment_with_path(directory.path()));
    let mut stand = Stand::start(&command);
    let child = family.wait_for_member();
    log.wait_until_ready();

    assert_eq!(log.wait_for("start")["arguments"], json!(ARGUMENTS));
    // `cmd.exe` and the program below it.
    assert_eq!(stand.look(), Look::Something(2));

    stand.processes.signal(ShutdownStage::Kill, TIME_LIMIT);
    child.wait_for_end();
    stand.finish();
}

#[test]
fn every_argument_arrives_through_a_script_found_by_name() {
    let directory = create_shims();

    check_arguments(&directory, "short-shim".into());
    check_arguments(&directory, "npm-shim".into());
}

#[test]
fn every_argument_arrives_through_a_script_found_by_path() {
    let directory = create_shims();

    check_arguments(&directory, directory.join("short-shim.cmd"));
    check_arguments(&directory, directory.join("npm-shim.cmd"));
}

#[test]
fn the_default_variables_are_enough_for_a_script_that_runs_a_program_from_the_path() {
    let directory = create_shims();

    check_arguments(&directory, "path-shim".into());
}

#[test]
fn what_a_script_cannot_get_is_refused() {
    let directory = create_shims();
    let long = "x".repeat(8_191);
    for argument in ["one\ntwo", "one\rtwo", long.as_str()] {
        let command = PaneCommand::new(directory.join("short-shim.cmd")).with_arguments([argument]);

        assert!(matches!(
            Launch::resolve(&command),
            Err(PtyError::Unsupported { .. })
        ));
    }
}
```

- [ ] **Step 1a: Prove the launch rules with real Windows children**

Extend `scripts.rs` for both `.cmd` and `.bat`. Use the same readiness and
exit signals as `check_arguments`. Give the Windows test fixture in
`examples/echo_input/program.rs` an opt-in probe for these tests. Record
only fixture IDs and boolean comparisons against synthetic values,
including checks in a descendant it starts. Keep the ordinary log free
of values. Set the parent environment on an isolated test process with
`Command::env`, leaving the runner's environment alone.

| Windows test | Setup and required observation |
| --- | --- |
| `transport_names_belong_to_this_launch` | Supply synthetic parent values for the command name, a numbered name and a mixed-case extra name. Check both inherited and cleared with the exact name and prefix allowed. Neither child nor descendant sees the parent markers. Repeat with explicit mixed-case settings. Inspect `Launch.variables` for exactly one entry per used name, verify the intended arguments arrive and that the child and descendant retain explicit values under unused names. Also run a direct executable. Only names its launch actually uses may change. |
| `a_script_uses_path_or_an_explicit_local_path` | Put two distinct copies of `echo_input.exe` in the working directory and a separate directory on the resolved `PATH`. Have the probe compare `current_exe` with the expected copy. From the same script directory, run `@echo_input.exe %*`, then `@.\echo_input.exe %*`. Require the PATH copy, then the local copy. Repeat with the working directory explicitly first on PATH and require the local copy for the bare name. |
| `the_script_search_setting_reaches_descendants` | For the script, check `NoDefaultCurrentDirectoryInExePath` is `1` when absent. With a differently cased existing name (including `0` and a nonnumeric value) require a single entry with the original value. Verify the value after another spawn and repeat on an ordinary executable, which gets no extra setting. |
| `the_script_and_its_working_directory_keep_their_identity` | Pass verbatim drive paths from `canonicalize` for the script and a different working directory, separately and together. Check the actual script by a distinct fixture marker and `%~f0`, and the child's `current_dir` against that directory, comparing canonical paths. Include names with spaces. |
| `a_refused_script_never_starts` | Use an existing verbatim drive path whose ordinary spelling selects another object or none (for example a trailing dot), for both the script and the directory. Also use a reachable UNC directory such as `\\localhost\C$\` and its verbatim form with a local script. Require `PtyError::Unsupported` before the terminal opens. Count calls at the launch boundary and assert zero, with no child log or marker. A missing share or permission error is not evidence. Provide an accessible test share on the Windows runner. |

In Task 4 run the full cases on
Windows with `cargo test -p avandar-tui-pty pane::child::tests::scripts`.
Require all five new test names in the Windows job. A failing row blocks
the slice until the corresponding rule passes, including after a fallback
in Tasks 11 through 14.

- [ ] **Step 2: Check them for Windows here**

Run:

```sh
rustup target add x86_64-pc-windows-msvc
cargo clippy -p avandar-tui-pty --all-targets --all-features --target x86_64-pc-windows-msvc -- -D warnings
cargo test -p avandar-tui-pty
```

Expected: clippy finds nothing, and all of Task 3 still passes.

- [ ] **Step 3: Commit, push and run them on Windows**

```sh
git add crates/avandar-tui-pty/src/pane crates/avandar-tui-pty/examples/echo_input/program.rs
git commit -m "test(pty): prove on Windows that a child is held before it runs"
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
gh run view "$run" --log | grep '^Windows' | grep -E 'pane::child::tests|starts were refused'
```

- [ ] **Step 4: Read what CI shows**

The Windows job must have every line of this table with `ok`. The two "refused"
lines print past the test's own capture, so they are there in a green run too:
write both numbers into the pull request or the commit of Task 10.

| Proof | Lines under `pane::child::tests` | If one fails |
| --- | --- | --- |
| 1, containment | `containment::a_grandchild_started_at_once_is_always_held`, the same `_on_a_busy_machine`, `containment::a_child_runs_nothing_before_it_is_held`, `containment::a_child_that_is_held_too_late_is_ended`. Twice "N starts were refused for being late, and 200 were held": read N, which has to be below 20. | Do Task 11, then this task again from Step 2 |
| 2, lifetime | `lifetime::a_grandchild_that_outlives_the_child_is_counted_and_ended`, `lifetime::a_kill_ends_the_child_and_its_grandchild`, `lifetime::a_second_kill_does_no_harm`, `lifetime::the_child_ends_with_its_app` | Read the paragraph below |
| 3, paste | `input::a_child_that_asked_gets_one_marked_paste`, `input::a_child_that_did_not_ask_gets_keys` | Do Task 12, then this task again from Step 2 |
| 4, `.cmd` | `scripts::every_argument_arrives_through_a_script_found_by_name`, the same `_by_path`, `scripts::what_a_script_cannot_get_is_refused` | Do Task 13, then this task again from Step 2 |
| 5, variables | `scripts::the_default_variables_are_enough_for_a_script_that_runs_a_program_from_the_path` | Do Task 14, then this task again from Step 2 |

A start that is refused for being late is no failure of proof 1: the crate ended
the child before it ran, and said so. The test then starts it again, until 200
are held. How many that takes depends on the machine, so no test fails over it.
But 20 or more would make panes useless on a busy machine: then proof 1 counts as
failed.

Proof 2 rests on the system and not on this code: a job counts its processes, and
ends them when its last handle closes. If it fails, find out which half does not
hold: print the result of `count_live` after the grandchild's connection closed,
and look with the outer job whether a process is alive after the inner one was
closed. The spec's next route is the job of another library, or a crate of its
own with a reviewed interface. Both change what this repository depends on, so
stop there: write the two measurements into the pty spec's row for proof 2 and
have the route decided before you go on. The rest of this plan stays the same,
because only `shutdown/windows.rs` knows how a job works.

If the next route of a proof fails too, stop there as well. The requirement is
then held, the spec is changed openly, and nothing claims the behavior.

### Task 5: Who may touch the child

**Files:**

- Create: `crates/avandar-tui-pty/src/shutdown/ownership.rs`, `crates/avandar-tui-pty/src/shutdown/ownership/stages.rs`, `crates/avandar-tui-pty/src/shutdown/ownership/tests.rs`
- Change: `crates/avandar-tui-pty/src/lib.rs`, `crates/avandar-tui-pty/src/shutdown.rs`, `crates/avandar-tui-pty/src/shutdown/system.rs`, `crates/avandar-tui-pty/src/pane/child/tests.rs`, `crates/avandar-tui-pty/src/pane/child/tests/lifetime.rs`

- [ ] **Step 1: Write the failing tests**

A script takes the system's place here, so every order of answers is tested,
also those a real system shows once a year. One test in `lifetime.rs` runs out of
time with a real child and calls again.

In `crates/avandar-tui-pty/src/shutdown.rs`, replace:

```rust

mod system;
```

with:

```rust

mod ownership;
mod system;
```

In `crates/avandar-tui-pty/src/shutdown.rs`, replace:

```rust
}
```

with:

```rust
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn milliseconds(count: u64) -> Duration {
        Duration::from_millis(count)
    }

    #[test]
    fn the_stages_follow_each_other_within_the_budget() {
        let settings = ShutdownSettings::default();
        let expected = [
            (0, Some((ShutdownStage::HangUp, 400))),
            (399, Some((ShutdownStage::HangUp, 1))),
            (400, Some((ShutdownStage::Terminate, 600))),
            (999, Some((ShutdownStage::Terminate, 1))),
            (1_000, Some((ShutdownStage::Kill, 1_000))),
            (1_999, Some((ShutdownStage::Kill, 1))),
            (2_000, None),
        ];

        assert_eq!(settings.budget(), milliseconds(2_000));
        for (elapsed, stage) in expected {
            assert_eq!(
                settings.stage_after(milliseconds(elapsed)),
                stage.map(|(stage, time_left)| (stage, milliseconds(time_left))),
                "{elapsed}"
            );
        }
    }

    #[test]
    fn a_stage_without_time_is_left_out() {
        let settings = ShutdownSettings {
            hang_up: Duration::ZERO,
            terminate: Duration::ZERO,
            kill: milliseconds(1),
        };

        assert_eq!(
            settings.stage_after(Duration::ZERO),
            Some((ShutdownStage::Kill, milliseconds(1)))
        );
    }
}
```

Create `crates/avandar-tui-pty/src/shutdown/ownership.rs`:

```rust
#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-pty/src/shutdown/ownership/tests.rs`:

```rust
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use super::*;
use crate::{
    PaneExit, ShutdownReport, ShutdownSettings,
    test_support::{TIME_LIMIT, wait_for},
};

const NO_TIME: Duration = Duration::ZERO;
/// What a drop gives a look, a signal and its wait.
const DROP_LIMIT: Duration = Duration::from_millis(50);
const EXIT: PaneExit = PaneExit {
    code: Some(0),
    signal: None,
};

/// What was done to the child, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Signal(ShutdownStage),
    Collect,
    CloseTerminal,
}

/// A child that does as it is told.
#[derive(Clone)]
struct Scripted {
    /// Behind a lock of its own, so a test can change it at any time.
    state: Arc<Mutex<ScriptedState>>,
}

struct ScriptedState {
    exit: ExitCheck,
    look: Look,
    /// The signal that ends everything, once it came more than `num_survived`
    /// times.
    ends_at: Option<ShutdownStage>,
    num_survived: usize,
    acts: Vec<Act>,
    num_looks: usize,
    longest_limit: Duration,
}

impl Scripted {
    fn new(exit: ExitCheck, look: Look) -> Self {
        Self {
            state: Arc::new(Mutex::new(ScriptedState {
                exit,
                look,
                ends_at: None,
                num_survived: 0,
                acts: Vec::new(),
                num_looks: 0,
                longest_limit: NO_TIME,
            })),
        }
    }

    /// Runs, and ends at `stage` with nothing left.
    fn ending_at(stage: ShutdownStage) -> Self {
        let scripted = Self::new(ExitCheck::Running, Look::Something(1));
        scripted.state().ends_at = Some(stage);
        scripted
    }

    fn state(&self) -> MutexGuard<'_, ScriptedState> {
        self.state.lock().expect("no test panics while it holds it")
    }

    fn set(&self, exit: ExitCheck, look: Look) {
        let mut state = self.state();
        (state.exit, state.look) = (exit, look);
    }

    fn acts(&self) -> Vec<Act> {
        self.state().acts.clone()
    }

    fn own(&self) -> OwnedChild<Self> {
        OwnedChild::new(self.clone())
    }
}

impl ProcessSystem for Scripted {
    fn check_exit(&mut self) -> ExitCheck {
        self.state().exit.clone()
    }

    fn look(&mut self, limit: Duration) -> Look {
        let mut state = self.state();
        state.num_looks += 1;
        state.longest_limit = state.longest_limit.max(limit);
        state.look
    }

    fn signal(&mut self, stage: ShutdownStage, limit: Duration) {
        let mut script = self.state();
        script.acts.push(Act::Signal(stage));
        script.longest_limit = script.longest_limit.max(limit);
        if script.ends_at != Some(stage) {
            return;
        }
        if script.num_survived > 0 {
            script.num_survived -= 1;
        } else {
            script.exit = ExitCheck::Exited(EXIT);
            script.look = Look::Nothing;
        }
    }

    fn collect(&mut self) {
        self.state().acts.push(Act::Collect);
    }

    fn close_terminal(&mut self) {
        self.state().acts.push(Act::CloseTerminal);
    }
}

/// Stages of a few looks each, for a shutdown that has to run out of time.
fn short_settings() -> ShutdownSettings {
    ShutdownSettings {
        hang_up: Duration::from_millis(60),
        terminate: Duration::from_millis(60),
        kill: Duration::from_millis(60),
    }
}

/// More time for `stage` than any machine needs. The stages before it have to
/// run out, so they are short.
fn time_for(stage: ShutdownStage) -> ShutdownSettings {
    let mut settings = short_settings();
    match stage {
        ShutdownStage::HangUp => settings.hang_up = TIME_LIMIT,
        ShutdownStage::Terminate => settings.terminate = TIME_LIMIT,
        ShutdownStage::Kill => settings.kill = TIME_LIMIT,
    }
    settings
}

/// Looks twice, far enough apart to count.
fn observe_twice(scripted: &Scripted) -> [Remains; 2] {
    let mut ownership = Ownership::new(scripted.clone());
    let start = Instant::now();
    [
        ownership.observe(start, NO_TIME),
        ownership.observe(start + LOOK_INTERVAL, NO_TIME),
    ]
}

#[test]
fn every_answer_of_the_system_leads_to_one_conclusion() {
    let exited = || ExitCheck::Exited(EXIT);
    let table = [
        (ExitCheck::Running, Look::Nothing, Remains::Something(1)),
        (ExitCheck::Unknown, Look::Nothing, Remains::Uncertain),
        (ExitCheck::Lost, Look::Nothing, Remains::Lost),
        (exited(), Look::Something(3), Remains::Something(3)),
        (exited(), Look::Uncertain, Remains::Uncertain),
        (exited(), Look::Nothing, Remains::Gone),
    ];
    for (exit, look, expected) in table {
        let scripted = Scripted::new(exit.clone(), look);

        let [_, remains] = observe_twice(&scripted);

        assert_eq!(remains, expected, "{exit:?} {look:?}");
        let is_collected = scripted.acts().contains(&Act::Collect);
        assert_eq!(is_collected, expected == Remains::Gone);
    }
}

#[test]
fn one_empty_look_is_not_enough() {
    let scripted = Scripted::new(ExitCheck::Exited(EXIT), Look::Nothing);
    let mut ownership = Ownership::new(scripted.clone());
    let start = Instant::now();
    let mut look_at = |count| ownership.observe(start + Duration::from_millis(count), NO_TIME);

    assert_eq!(look_at(0), Remains::AlmostGone);
    assert_eq!(look_at(14), Remains::AlmostGone, "too soon");
    scripted.set(ExitCheck::Exited(EXIT), Look::Something(1));
    assert_eq!(look_at(20), Remains::Something(1), "it was a gap");
    scripted.set(ExitCheck::Exited(EXIT), Look::Nothing);
    assert_eq!(look_at(40), Remains::AlmostGone, "it counts from here");
    assert_eq!(scripted.acts(), []);
    assert_eq!(look_at(55), Remains::Gone);
    assert_eq!(scripted.acts(), [Act::Collect, Act::CloseTerminal]);
}

#[test]
fn an_unclear_answer_never_makes_an_ended_child_run_again() {
    let scripted = Scripted::new(ExitCheck::Exited(EXIT), Look::Something(1));
    let mut ownership = Ownership::new(scripted.clone());
    ownership.observe(Instant::now(), NO_TIME);
    scripted.set(ExitCheck::Unknown, Look::Nothing);

    let remains = ownership.observe(Instant::now(), NO_TIME);

    assert_eq!(remains, Remains::Uncertain);
    assert_eq!(ownership.status, PaneStatus::Exited(EXIT));
}

#[test]
fn a_shutdown_stops_at_the_stage_that_worked() {
    let hang_up = Act::Signal(ShutdownStage::HangUp);
    let terminate = Act::Signal(ShutdownStage::Terminate);
    for (stage, signals) in [
        (ShutdownStage::HangUp, &[hang_up][..]),
        (ShutdownStage::Terminate, &[hang_up, terminate]),
    ] {
        let scripted = Scripted::ending_at(stage);
        let owned = scripted.own();

        let report = owned.shut_down(time_for(stage)).expect("an end");

        let expected = ShutdownReport {
            exit: Some(EXIT),
            stage: Some(stage),
        };
        assert_eq!(report, expected);
        assert!(!owned.is_owned());
        let acts = scripted.acts();
        let (sent, ending) = acts.split_at(acts.len() - 2);
        assert_eq!(ending, [Act::Collect, Act::CloseTerminal]);
        // A machine that stood still for a whole stage leaves its signal out.
        let is_expected = sent == signals || sent == &signals[signals.len() - 1..];
        assert!(is_expected, "{sent:?}");
    }
}

#[test]
fn a_look_may_take_the_rest_of_its_stage() {
    let scripted = Scripted::new(ExitCheck::Exited(EXIT), Look::Nothing);
    let settings = time_for(ShutdownStage::HangUp);

    scripted.own().shut_down(settings).expect("an end");

    let longest = scripted.state().longest_limit;
    assert!(longest > Duration::from_secs(1) && longest <= settings.hang_up);
}

#[test]
fn a_kill_is_repeated() {
    let scripted = Scripted::ending_at(ShutdownStage::Kill);
    scripted.state().num_survived = 2;

    let report = scripted.own().shut_down(time_for(ShutdownStage::Kill));

    assert_eq!(report.expect("an end").stage, Some(ShutdownStage::Kill));
    let kill = Act::Signal(ShutdownStage::Kill);
    let num_kills = scripted.acts().iter().filter(|act| **act == kill).count();
    assert_eq!(num_kills, 3);
}

#[test]
fn a_second_call_starts_again() {
    let scripted = Scripted::new(ExitCheck::Running, Look::Something(1));
    let owned = scripted.own();

    let result = owned.shut_down(short_settings());

    assert!(matches!(
        result,
        Err(PtyError::StillRunning { live_count: 1 })
    ));
    assert!(owned.is_owned());

    scripted.state().ends_at = Some(ShutdownStage::HangUp);
    let report = owned.shut_down(time_for(ShutdownStage::HangUp));
    assert_eq!(report.expect("an end").stage, Some(ShutdownStage::HangUp));
}

#[test]
fn what_is_still_there_at_the_end_is_named() {
    let exited = || ExitCheck::Exited(EXIT);
    let some = Look::Something(4);
    let table = [
        (exited(), some, PtyError::StillRunning { live_count: 4 }),
        (exited(), Look::Uncertain, PtyError::CleanupUncertain),
        (ExitCheck::Unknown, some, PtyError::CleanupUncertain),
        (ExitCheck::Lost, some, PtyError::ChildLost),
    ];
    for (exit, look, expected) in table {
        let owned = Scripted::new(exit, look).own();
        for _ in 0..2 {
            let error = owned.shut_down(short_settings()).expect_err("no success");

            assert_eq!(error.to_string(), expected.to_string());
        }
    }
}

#[test]
fn a_lost_child_gets_no_signal() {
    let scripted = Scripted::new(ExitCheck::Lost, Look::Nothing);
    let owned = scripted.own();

    let result = owned.shut_down(ShutdownSettings::default());
    owned.signal(ShutdownStage::Kill, NO_TIME);
    owned.let_go();

    assert!(matches!(result, Err(PtyError::ChildLost)));
    assert_eq!(owned.status(), PaneStatus::Lost);
    assert_eq!(scripted.acts(), [Act::CloseTerminal]);
}

#[test]
fn a_child_that_is_lost_before_its_signal_gets_none() {
    let scripted = Scripted::new(ExitCheck::Running, Look::Something(1));
    let owned = scripted.own();
    assert_eq!(owned.observe(NO_TIME), Remains::Something(1));
    scripted.set(ExitCheck::Lost, Look::Nothing);

    owned.signal(ShutdownStage::HangUp, NO_TIME);

    assert_eq!(scripted.acts(), [Act::CloseTerminal]);
}

#[test]
fn a_new_child_waits_for_the_second_look_and_for_nothing_else() {
    let ended = Scripted::new(ExitCheck::Exited(EXIT), Look::Nothing);
    let busy = Scripted::new(ExitCheck::Exited(EXIT), Look::Something(1));

    assert_eq!(ended.own().look_twice(), Remains::Gone);
    assert_eq!(busy.own().look_twice(), Remains::Something(1));

    assert_eq!(ended.state().num_looks, 2);
    assert_eq!(busy.state().num_looks, 1);
}

#[test]
fn a_shutdown_with_nothing_to_end_names_no_stage() {
    let scripted = Scripted::new(ExitCheck::Exited(EXIT), Look::Nothing);
    let owned = scripted.own();
    let expected = ShutdownReport {
        exit: Some(EXIT),
        stage: None,
    };

    for _ in 0..2 {
        let settings = time_for(ShutdownStage::HangUp);
        let report = owned.shut_down(settings).expect("an end");
        assert_eq!(report, expected);
    }
    assert_eq!(scripted.acts(), [Act::Collect, Act::CloseTerminal]);
}

#[test]
fn no_signal_follows_the_collection_while_threads_race() {
    for _ in 0..50 {
        let scripted = Scripted::ending_at(ShutdownStage::Kill);
        let owned = scripted.own();
        std::thread::scope(|scope| {
            for _ in 0..2 {
                scope.spawn(|| {
                    owned.shut_down(ShutdownSettings {
                        hang_up: NO_TIME,
                        terminate: NO_TIME,
                        kill: Duration::from_secs(5),
                    })
                });
            }
            scope.spawn(|| {
                while owned.is_owned() {
                    owned.signal(ShutdownStage::Kill, NO_TIME);
                }
            });
            scope.spawn(|| owned.watch(|| {}, || {}));
        });

        let acts = scripted.acts();
        assert_eq!(acts[acts.len() - 2..], [Act::Collect, Act::CloseTerminal]);
        let num_collected = acts.iter().filter(|act| **act == Act::Collect).count();
        assert_eq!(num_collected, 1);
    }
}

#[test]
fn letting_go_hangs_up_and_kills_what_stays() {
    let scripted = Scripted::new(ExitCheck::Running, Look::Something(1));
    let owned = scripted.own();

    owned.let_go();

    assert_eq!(scripted.state().longest_limit, DROP_LIMIT);
    assert!(owned.is_owned(), "the observer still needs it");
    assert_eq!(
        scripted.acts(),
        [
            Act::Signal(ShutdownStage::HangUp),
            Act::Signal(ShutdownStage::Kill)
        ]
    );
}

/// The limit of a drop is fixed, so a busy machine can use it up. Then the kill
/// is right, and the test tries again.
#[test]
fn letting_go_of_a_child_that_hangs_up_kills_nothing() {
    let kill = Act::Signal(ShutdownStage::Kill);
    let (scripted, owned) = wait_for("a drop without a kill", || {
        let scripted = Scripted::ending_at(ShutdownStage::HangUp);
        let owned = scripted.own();
        let started_at = Instant::now();
        owned.let_go();
        let is_killed = scripted.acts().contains(&kill);
        assert!(!is_killed || started_at.elapsed() >= DROP_LIMIT, "too soon");
        (!is_killed).then_some((scripted, owned))
    });

    assert!(!owned.is_owned());
    assert_eq!(
        scripted.acts(),
        [
            Act::Signal(ShutdownStage::HangUp),
            Act::Collect,
            Act::CloseTerminal
        ]
    );
}

#[test]
fn the_observer_finishes_what_was_let_go() {
    let scripted = Scripted::new(ExitCheck::Running, Look::Something(1));
    let owned = scripted.own();
    let num_ends = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let note_end = || {
                num_ends.fetch_add(1, Ordering::Relaxed);
            };
            owned.watch(|| {}, note_end);
        });
        owned.let_go();
        scripted.state().ends_at = Some(ShutdownStage::Kill);
    });

    assert_eq!(num_ends.load(Ordering::Relaxed), 1);
    assert!(!owned.is_owned());
    // Nobody else waits for the lock any more, so a slow answer still counts.
    assert_eq!(scripted.state().longest_limit, Duration::from_secs(5));
    let acts = scripted.acts();
    assert_eq!(acts[acts.len() - 2..], [Act::Collect, Act::CloseTerminal]);
}

#[test]
fn the_observer_sends_no_signal_while_the_pane_is_there() {
    let scripted = Scripted::new(ExitCheck::Exited(EXIT), Look::Something(1));
    let owned = scripted.own();
    std::thread::scope(|scope| {
        scope.spawn(|| owned.watch(|| {}, || {}));
        while scripted.state().num_looks < 3 {
            std::thread::yield_now();
        }
        scripted.set(ExitCheck::Exited(EXIT), Look::Nothing);
    });

    assert_eq!(scripted.acts(), [Act::Collect, Act::CloseTerminal]);
}
```

In `crates/avandar-tui-pty/src/pane/child/tests.rs`, replace:

```rust
    PaneColors, PaneCommand, PaneModes,
    screen::{PaneScreen as _, emulator::Emulator},
    shutdown::{ExitCheck, Look, ProcessSystem as _, ShutdownStage},
```

with:

```rust
    PaneColors, PaneCommand, PaneModes, ShutdownSettings,
    screen::{PaneScreen as _, emulator::Emulator},
    shutdown::{ExitCheck, Look, OwnedChild, ProcessSystem as _, ShutdownStage},
```

In `crates/avandar-tui-pty/src/pane/child/tests/lifetime.rs`, replace:

```rust

/// On macOS and Linux this is the terminal's hang-up, which a program may
```

with:

```rust

/// The first call has no time, so all it does is look. The second one has more
/// than any machine needs.
#[test]
fn a_shutdown_that_ran_out_of_time_can_be_called_again() {
    const NO_TIME: ShutdownSettings = ShutdownSettings {
        hang_up: Duration::ZERO,
        terminate: Duration::ZERO,
        kill: Duration::ZERO,
    };
    let enough_time = ShutdownSettings {
        kill: TIME_LIMIT,
        ..ShutdownSettings::default()
    };
    let family = Family::new();
    let stand = Stand::start(&command_with_grandchild(&family, SURVIVORS[0]));
    let (child, grandchild) = family.wait_for_both();
    let owned = OwnedChild::new(stand.processes);

    let first = owned.shut_down(NO_TIME);

    assert!(
        matches!(first, Err(crate::PtyError::StillRunning { live_count: 1 })),
        "{first:?}"
    );
    assert!(child.is_alive() && grandchild.is_alive());

    let report = owned.shut_down(enough_time).expect("time to end them");

    assert!(report.exit.is_some());
    child.wait_for_end();
    grandchild.wait_for_end();
}

/// On macOS and Linux this is the terminal's hang-up, which a program may
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-pty shutdown`

Expected: FAIL to compile, with ``unresolved import `crate::ShutdownSettings` ``.

- [ ] **Step 3: Write the ownership, its stages and the report**

- One lock is held for a signal, for a look and for the collection. That is why a
  signal can never follow the collection.
- Nothing is left only after two looks, 15 ms apart. A process can start another
  one behind the reader's back and end.
- `Unknown` and `Uncertain` never end a shutdown with success.

In `crates/avandar-tui-pty/src/lib.rs`, replace:

```rust
pub use shutdown::ShutdownStage;
```

with:

```rust
pub use shutdown::{ShutdownReport, ShutdownSettings, ShutdownStage};
```

In `crates/avandar-tui-pty/src/shutdown.rs`, replace:

```rust

pub use system::{ExitCheck, Look, ProcessSystem};
```

with:

```rust

use std::time::Duration;

#[cfg_attr(not(test), expect(unused_imports, reason = "a pane uses it"))]
pub use ownership::OwnedChild;
pub use system::{ExitCheck, Look, ProcessSystem};
```

In `crates/avandar-tui-pty/src/shutdown.rs`, replace:

```rust
pub use windows::{ExitWaiter, Jobs, SystemProcesses};
```

with:

```rust
pub use windows::{ExitWaiter, Jobs, SystemProcesses};

use crate::PaneExit;

/// How long each stage of a shutdown may take. The budget is their sum.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShutdownSettings {
    /// After the hang-up. Default: 400 ms.
    pub hang_up: Duration,
    /// After the request to end. Default: 600 ms.
    pub terminate: Duration,
    /// After the kill. Default: 1 s.
    pub kill: Duration,
}

impl Default for ShutdownSettings {
    fn default() -> Self {
        Self {
            hang_up: Duration::from_millis(400),
            terminate: Duration::from_millis(600),
            kill: Duration::from_secs(1),
        }
    }
}

impl ShutdownSettings {
    /// The sum of the three.
    #[must_use]
    pub const fn budget(&self) -> Duration {
        self.hang_up
            .saturating_add(self.terminate)
            .saturating_add(self.kill)
    }

    /// The stage `elapsed` after the start of a shutdown, and how much of it is
    /// left. `None` once the budget is spent.
    fn stage_after(&self, elapsed: Duration) -> Option<(ShutdownStage, Duration)> {
        let mut elapsed = elapsed;
        for (stage, duration) in [
            (ShutdownStage::HangUp, self.hang_up),
            (ShutdownStage::Terminate, self.terminate),
            (ShutdownStage::Kill, self.kill),
        ] {
            match elapsed.checked_sub(duration) {
                Some(rest) => elapsed = rest,
                None => return Some((stage, duration.saturating_sub(elapsed))),
            }
        }
        None
    }
}

/// What a finished shutdown did.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShutdownReport {
    /// How the child ended. `None` when this pane never had one.
    pub exit: Option<PaneExit>,
    /// The last stage that ran. `None` when there was nothing left to end.
    pub stage: Option<ShutdownStage>,
}
```

In `crates/avandar-tui-pty/src/shutdown/system.rs`, delete:

```rust
    #[cfg_attr(windows, expect(dead_code, reason = "a finished shutdown asks for it"))]
```

In `crates/avandar-tui-pty/src/shutdown/ownership.rs`, replace:

```rust
#[cfg(test)]
```

with:

```rust
//! What is known about a child, and who may touch it.
//!
//! One lock is held for each of the three things that need the child's id to
//! be its own: sending a signal, looking for what is left, and collecting the
//! child, which gives the id up. So a signal can never follow the collection.

mod stages;

use std::{
    sync::{Condvar, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use super::{ExitCheck, Look, ProcessSystem, ShutdownStage};
use crate::{PaneStatus, PtyError};

/// Between two looks. One look is no moment: a process can start another one
/// behind its back and end.
const LOOK_INTERVAL: Duration = Duration::from_millis(15);

/// What is left of a child, as far as it is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Remains {
    /// Nothing. The child is collected.
    Gone,
    /// One look found nothing. It takes a second one.
    AlmostGone,
    /// This many live processes, at least.
    Something(usize),
    Uncertain,
    /// Something else collected the child.
    Lost,
}

impl Remains {
    /// Why this is no success. `None` for [`Remains::Gone`].
    pub const fn to_error(self) -> Option<PtyError> {
        match self {
            Self::Gone => None,
            Self::Something(live_count) => Some(PtyError::StillRunning { live_count }),
            Self::AlmostGone | Self::Uncertain => Some(PtyError::CleanupUncertain),
            Self::Lost => Some(PtyError::ChildLost),
        }
    }
}

/// A child, for as long as its id is known to be its own.
struct Ownership<S> {
    system: S,
    status: PaneStatus,
    is_owned: bool,
    /// When the first of the looks in a row that found nothing was taken.
    empty_since: Option<Instant>,
}

impl<S: ProcessSystem> Ownership<S> {
    const fn new(system: S) -> Self {
        Self {
            system,
            status: PaneStatus::Running,
            is_owned: true,
            empty_since: None,
        }
    }

    /// Asks whether the child ended and, once it did, what it left. Collects
    /// it when that is nothing.
    fn observe(&mut self, now: Instant, limit: Duration) -> Remains {
        if !self.is_owned {
            return match self.status {
                PaneStatus::Lost => Remains::Lost,
                _ => Remains::Gone,
            };
        }
        match self.system.check_exit() {
            ExitCheck::Running => {
                self.status = PaneStatus::Running;
                Remains::Something(1)
            }
            ExitCheck::Unknown => {
                if !matches!(self.status, PaneStatus::Exited(_)) {
                    self.status = PaneStatus::Unknown;
                }
                Remains::Uncertain
            }
            ExitCheck::Lost => {
                self.lose();
                Remains::Lost
            }
            ExitCheck::Exited(exit) => {
                self.status = PaneStatus::Exited(exit);
                self.look(now, limit)
            }
        }
    }

    fn look(&mut self, now: Instant, limit: Duration) -> Remains {
        let look = self.system.look(limit);
        if look != Look::Nothing {
            self.empty_since = None;
        }
        match look {
            Look::Something(live_count) => Remains::Something(live_count),
            Look::Uncertain => Remains::Uncertain,
            Look::Nothing => {
                let empty_since = *self.empty_since.get_or_insert(now);
                if now.duration_since(empty_since) < LOOK_INTERVAL {
                    return Remains::AlmostGone;
                }
                self.system.collect();
                self.system.close_terminal();
                self.is_owned = false;
                Remains::Gone
            }
        }
    }

    /// Does what `stage` calls for, unless the child is not ours any more.
    fn signal(&mut self, stage: ShutdownStage, limit: Duration) {
        if !self.is_owned {
            return;
        }
        if self.system.check_exit() == ExitCheck::Lost {
            self.lose();
        } else {
            self.system.signal(stage, limit);
        }
    }

    fn lose(&mut self) {
        self.status = PaneStatus::Lost;
        self.is_owned = false;
        self.system.close_terminal();
    }
}

/// What everybody may read without waiting for a look.
struct Snapshot {
    status: PaneStatus,
    is_owned: bool,
    /// The pane is gone, and only the observer is left to end the child.
    is_let_go: bool,
    /// Grows with every change of the others.
    num_changes: u64,
}

/// A child under its lock, shared by the pane and its observer.
pub struct OwnedChild<S> {
    ownership: Mutex<Ownership<S>>,
    snapshot: Mutex<Snapshot>,
    changed: Condvar,
}

impl<S: ProcessSystem> OwnedChild<S> {
    pub const fn new(system: S) -> Self {
        Self {
            ownership: Mutex::new(Ownership::new(system)),
            snapshot: Mutex::new(Snapshot {
                status: PaneStatus::Running,
                is_owned: true,
                is_let_go: false,
                num_changes: 0,
            }),
            changed: Condvar::new(),
        }
    }

    pub fn status(&self) -> PaneStatus {
        self.snapshot().status.clone()
    }

    /// Whether the child's id is still its own.
    pub fn is_owned(&self) -> bool {
        self.snapshot().is_owned
    }

    fn observe(&self, limit: Duration) -> Remains {
        self.with_ownership(|ownership| ownership.observe(Instant::now(), limit))
    }

    fn signal(&self, stage: ShutdownStage, limit: Duration) {
        self.with_ownership(|ownership| ownership.signal(stage, limit));
    }

    /// Runs `act` under the child's lock and tells everybody what changed. The
    /// lock is held until they are told, so an older state never comes last.
    fn with_ownership<R>(&self, act: impl FnOnce(&mut Ownership<S>) -> R) -> R {
        let mut ownership = self
            .ownership
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let result = act(&mut ownership);
        self.change_snapshot(|snapshot| {
            let has_changed =
                snapshot.status != ownership.status || snapshot.is_owned != ownership.is_owned;
            snapshot.status = ownership.status.clone();
            snapshot.is_owned = ownership.is_owned;
            has_changed
        });
        drop(ownership);
        result
    }

    /// Wakes everybody who waits when `change` says that something changed.
    fn change_snapshot(&self, change: impl FnOnce(&mut Snapshot) -> bool) {
        let mut snapshot = self.snapshot();
        let has_changed = change(&mut snapshot);
        snapshot.num_changes += u64::from(has_changed);
        drop(snapshot);
        if has_changed {
            self.changed.notify_all();
        }
    }

    fn snapshot(&self) -> MutexGuard<'_, Snapshot> {
        self.snapshot.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits until something changed since `num_changes` was read, or for
    /// `duration`. `true` when something changed.
    fn wait_for_change(&self, num_changes: u64, duration: Duration) -> bool {
        let (snapshot, _) = self
            .changed
            .wait_timeout_while(self.snapshot(), duration, |snapshot| {
                snapshot.num_changes == num_changes
            })
            .unwrap_or_else(PoisonError::into_inner);
        snapshot.num_changes != num_changes
    }
}

#[cfg(test)]
```

Create `crates/avandar-tui-pty/src/shutdown/ownership/stages.rs`:

```rust
//! Who drives a child to its end: a shutdown, a drop, and the observer.

use std::time::{Duration, Instant};

use super::{LOOK_INTERVAL, OwnedChild, ProcessSystem, Remains};
use crate::{PaneStatus, PtyError, ShutdownReport, ShutdownSettings, ShutdownStage};

/// What a look or a signal may always take. One of the observer gets no more as
/// long as there is a pane, which waits for the lock meanwhile.
const CALL_LIMIT: Duration = Duration::from_millis(100);

/// The same while a pane is dropped, and how long it waits after the hang-up.
const DROP_LIMIT: Duration = Duration::from_millis(50);

/// What a new child may wait for the last looks at the one before.
const RESTART_LIMIT: Duration = Duration::from_secs(1);

/// The observer never looks less often than this. Without a pane one look may
/// take as long.
const LONGEST_PAUSE: Duration = Duration::from_secs(5);

impl<S: ProcessSystem> OwnedChild<S> {
    /// Ends the child and what it left, stage by stage, and says what is
    /// still there when the budget is spent. A look may take what is left of its
    /// stage: on a busy machine a slow answer is better than none.
    pub fn shut_down(&self, settings: ShutdownSettings) -> Result<ShutdownReport, PtyError> {
        let started_at = Instant::now();
        let mut last_stage = None;
        let find_limit = || {
            let stage = settings.stage_after(started_at.elapsed());
            stage.map_or(CALL_LIMIT, |(_, time_left)| time_left.max(CALL_LIMIT))
        };
        let mut remains = self.observe(find_limit());
        loop {
            if remains == Remains::Gone {
                return Ok(self.report(last_stage));
            }
            let stage = settings.stage_after(started_at.elapsed());
            let (false, Some((stage, _))) = (remains == Remains::Lost, stage) else {
                return remains
                    .to_error()
                    .map_or_else(|| Ok(self.report(last_stage)), Err);
            };
            let num_changes = self.snapshot().num_changes;
            // A process that starts others may be faster than one signal.
            let is_due = last_stage != Some(stage) || stage == ShutdownStage::Kill;
            if is_due && remains != Remains::AlmostGone {
                self.signal(stage, find_limit());
                last_stage = Some(stage);
            }
            self.wait_for_change(num_changes, LOOK_INTERVAL);
            if settings.stage_after(started_at.elapsed()).is_some() {
                remains = self.observe(find_limit());
            }
        }
    }

    /// Hangs up, kills what is left shortly after, and leaves the rest to the
    /// observer.
    pub fn let_go(&self) {
        let remains = self.observe(DROP_LIMIT);
        if matches!(remains, Remains::Something(_) | Remains::Uncertain) {
            self.signal(ShutdownStage::HangUp, DROP_LIMIT);
            let deadline = Instant::now() + DROP_LIMIT;
            loop {
                let num_changes = self.snapshot().num_changes;
                let time_left = deadline.saturating_duration_since(Instant::now());
                if matches!(self.observe(time_left), Remains::Gone | Remains::Lost) {
                    return;
                }
                let time_left = deadline.saturating_duration_since(Instant::now());
                if time_left.is_zero() {
                    break;
                }
                self.wait_for_change(num_changes, time_left.min(LOOK_INTERVAL));
            }
            self.signal(ShutdownStage::Kill, DROP_LIMIT);
        }
        self.change_snapshot(|snapshot| {
            snapshot.is_let_go = true;
            true
        });
    }

    /// Looks until one look has an answer that will hold: for a child that has
    /// just ended, that takes two.
    pub fn look_twice(&self) -> Remains {
        let deadline = Instant::now() + RESTART_LIMIT;
        loop {
            let time_left = deadline.saturating_duration_since(Instant::now());
            let remains = self.observe(time_left.max(CALL_LIMIT));
            if remains != Remains::AlmostGone {
                return remains;
            }
            std::thread::sleep(LOOK_INTERVAL);
        }
    }

    /// The observer's whole life: waits for the exit with `wait_for_exit`,
    /// which collects nothing, calls `note_end` when the child has ended, and
    /// returns when the child is collected or lost.
    pub fn watch(&self, wait_for_exit: impl FnOnce(), note_end: impl FnOnce()) {
        wait_for_exit();
        let mut note_end = Some(note_end);
        let mut pause = LOOK_INTERVAL;
        loop {
            let num_changes = self.snapshot().num_changes;
            let limit = if self.snapshot().is_let_go {
                LONGEST_PAUSE
            } else {
                CALL_LIMIT
            };
            let remains = self.observe(limit);
            if matches!(self.status(), PaneStatus::Exited(_) | PaneStatus::Lost)
                && let Some(note_end) = note_end.take()
            {
                note_end();
            }
            match remains {
                Remains::Gone | Remains::Lost => return,
                Remains::AlmostGone => pause = LOOK_INTERVAL,
                Remains::Something(_) | Remains::Uncertain => {
                    if self.snapshot().is_let_go {
                        self.signal(ShutdownStage::Kill, LONGEST_PAUSE);
                    }
                }
            }
            let has_changed = self.wait_for_change(num_changes, pause);
            pause = if has_changed {
                LOOK_INTERVAL
            } else {
                (pause * 2).min(LONGEST_PAUSE)
            };
        }
    }

    fn report(&self, stage: Option<ShutdownStage>) -> ShutdownReport {
        let exit = match self.status() {
            PaneStatus::Exited(exit) => Some(exit),
            _ => None,
        };
        ShutdownReport { exit, stage }
    }
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-pty shutdown`

Expected: PASS. Keep the platform-specific process-list tests. 17 of `shutdown::ownership`, 2 of
`shutdown` and the one that calls again are new.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-pty/src
git commit -m "feat(pty): end a child in stages and never signal a stranger"
```

### Task 6: The order of all input

**Files:**

- Create: `crates/avandar-tui-pty/src/pane/queue.rs`, `crates/avandar-tui-pty/src/pane/queue/tests.rs`, `crates/avandar-tui-pty/src/pane/writes.rs`
- Change: `crates/avandar-tui-pty/src/lib.rs`, `crates/avandar-tui-pty/src/pane.rs`

- [ ] **Step 1: Write the failing tests**

Every time in them is made up, so none of them waits.

In `crates/avandar-tui-pty/src/pane.rs`, replace:

```rust
mod terminal;
```

with:

```rust
mod queue;
mod terminal;
mod writes;
```

In `crates/avandar-tui-pty/src/pane.rs`, replace:

```rust
pub use terminal::Terminal;
```

with:

```rust
pub use terminal::Terminal;
pub use writes::{PaneWrite, PaneWriteRecord, WriteId, WriteOutcome, WriteResult};
```

Create `crates/avandar-tui-pty/src/pane/writes.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_shows_the_length_of_a_write_and_not_its_bytes() {
        let write = PaneWrite::new("zebra-marker");

        let shown = format!("{write:?} {write:#?}");

        assert!(
            !shown.contains("zebra") && !shown.contains("122"),
            "{shown}"
        );
        assert!(shown.contains("byte_count: 12"), "{shown}");
    }
}
```

Create `crates/avandar-tui-pty/src/pane/queue.rs`:

```rust
#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-pty/src/pane/queue/tests.rs`:

```rust
//! Every time here is made up.

use super::*;

const PASTE_WAIT: Duration = Duration::from_secs(5);

const PASTE_MODES: PaneModes = PaneModes {
    is_application_cursor: false,
    is_bracketed_paste: true,
};

/// A queue with a clock of its own.
struct Desk {
    queue: WriteQueue,
    start: Instant,
    now: Instant,
}

impl Desk {
    fn new() -> Self {
        let start = Instant::now();
        Self {
            queue: WriteQueue::new(start, PASTE_WAIT),
            start,
            now: start,
        }
    }

    const fn milliseconds(count: u64) -> Duration {
        Duration::from_millis(count)
    }

    /// Moves the clock to `count` ms after the start.
    fn at(&mut self, count: u64) -> &mut Self {
        self.now = self.start + Self::milliseconds(count);
        self
    }

    fn track(&mut self, id: u64, writes: &[(u64, &str)]) {
        let writes = writes
            .iter()
            .map(|(settle, text)| PaneWrite {
                settle: Self::milliseconds(*settle),
                bytes: text.as_bytes().to_vec(),
            })
            .collect();
        assert!(self.queue.push_writes(Some(WriteId(id)), writes));
    }

    fn type_key(&mut self, text: &str) {
        assert!(self.queue.push_writes(None, vec![PaneWrite::new(text)]));
    }

    fn take_step(&mut self) -> Step {
        self.queue.take_step(self.now)
    }

    fn paste_deadline(&self) -> Option<Instant> {
        self.queue.paste_deadline(self.now)
    }

    /// Hands out one write and says that all of it was taken.
    fn write(&mut self) -> String {
        let Step::Write(bytes) = self.take_step() else {
            panic!("nothing to write");
        };
        self.queue.finish_write(self.now, Ok(()));
        String::from_utf8(bytes).expect("text")
    }

    fn wait_until(&self, count: u64) -> Step {
        Step::WaitUntil(self.start + Self::milliseconds(count))
    }

    fn results(&mut self) -> Vec<(u64, WriteOutcome)> {
        let results = self.queue.take_results();
        results
            .iter()
            .map(|result| (result.id.0, result.outcome))
            .collect()
    }

    fn fail(&mut self, num_written: usize) {
        assert!(matches!(self.take_step(), Step::Write(_)));
        let source = io::ErrorKind::BrokenPipe.into();
        let failure = WriteFailure {
            num_written,
            source,
        };
        self.queue.finish_write(self.now, Err(failure));
    }
}

#[test]
fn nothing_lands_between_the_writes_of_a_sequence() {
    let mut desk = Desk::new();
    desk.track(0, &[(0, "text"), (400, "enter")]);
    desk.type_key("k");
    desk.queue.push_reply(b"reply".to_vec());
    desk.track(1, &[(400, "other")]);

    assert_eq!(desk.at(10).write(), "text");
    assert_eq!(desk.take_step(), desk.wait_until(410));
    assert_eq!(desk.at(409).take_step(), desk.wait_until(410));
    assert_eq!(desk.at(410).write(), "enter");
    assert_eq!(desk.write(), "k");
    assert_eq!(desk.write(), "reply");
    assert_eq!(desk.at(500).take_step(), desk.wait_until(900));
    assert_eq!(desk.at(900).write(), "other");
    assert_eq!(desk.take_step(), Step::Wait);
    assert_eq!(
        desk.results(),
        [(0, WriteOutcome::Written), (1, WriteOutcome::Written)]
    );
    assert_eq!(desk.results(), []);
}

#[test]
fn a_wait_is_counted_from_the_end_of_the_write_before() {
    let mut desk = Desk::new();
    desk.track(0, &[(0, "text"), (400, "enter")]);

    assert!(matches!(desk.take_step(), Step::Write(_)));
    assert_eq!(desk.at(300).take_step(), Step::Wait, "one write at a time");
    desk.queue.finish_write(desk.now, Ok(()));

    assert_eq!(desk.take_step(), desk.wait_until(700));
}

#[test]
fn an_empty_sequence_is_written_and_an_empty_write_waits() {
    let mut desk = Desk::new();
    desk.track(0, &[]);
    desk.track(1, &[(50, "")]);

    assert_eq!(desk.take_step(), desk.wait_until(50));
    assert_eq!(desk.results(), [(0, WriteOutcome::Written)]);
    assert_eq!(desk.at(50).write(), "");
    assert_eq!(desk.results(), [(1, WriteOutcome::Written)]);
}

#[test]
fn a_wait_that_is_too_long_for_the_clock_never_ends() {
    let mut desk = Desk::new();
    let forever = PaneWrite {
        settle: Duration::MAX,
        bytes: b"never".to_vec(),
    };
    assert!(desk.queue.push_writes(None, vec![forever]));

    assert_eq!(desk.take_step(), Step::Wait);
}

#[test]
fn the_end_settles_each_sequence_by_how_far_it_came() {
    let waiting = |desk: &mut Desk| {
        desk.track(8, &[(0, "behind")]);
        desk.type_key("k");
        desk.queue.close();
        desk.results()
    };
    let behind = (8, WriteOutcome::NotSent);

    let mut desk = Desk::new();
    desk.track(0, &[(400, "first")]);
    desk.take_step();
    assert_eq!(waiting(&mut desk), [(0, WriteOutcome::NotSent), behind]);

    let mut desk = Desk::new();
    desk.track(0, &[(0, "first"), (400, "second")]);
    desk.write();
    desk.take_step();
    assert_eq!(waiting(&mut desk), [(0, WriteOutcome::PartlySent), behind]);

    let mut desk = Desk::new();
    desk.track(0, &[(0, "in the terminal's hands")]);
    desk.take_step();
    assert_eq!(waiting(&mut desk), [(0, WriteOutcome::PartlySent), behind]);

    let mut desk = Desk::new();
    desk.track(0, &[(0, "all of it")]);
    desk.write();
    assert_eq!(waiting(&mut desk), [(0, WriteOutcome::Written), behind]);
}

#[test]
fn a_write_that_comes_back_after_the_end_changes_nothing() {
    let mut desk = Desk::new();
    desk.track(0, &[(0, "first")]);
    desk.take_step();
    desk.queue.settle_all();
    desk.track(1, &[(0, "next")]);

    assert_eq!(desk.take_step(), Step::Wait);
    desk.queue.finish_write(desk.now, Ok(()));

    assert_eq!(desk.results(), [(0, WriteOutcome::PartlySent)]);
    assert_eq!(desk.queue.records(), []);
    assert_eq!(desk.write(), "next");
    assert_eq!(desk.results(), [(1, WriteOutcome::Written)]);
}

#[test]
fn a_failed_write_settles_its_sequence_and_everything_behind() {
    for (num_written, outcome) in [(0, WriteOutcome::NotSent), (3, WriteOutcome::PartlySent)] {
        let mut desk = Desk::new();
        desk.track(0, &[(0, "first")]);
        desk.track(1, &[(0, "second")]);
        desk.type_key("k");

        desk.fail(num_written);

        assert_eq!(desk.results(), [(0, outcome), (1, WriteOutcome::NotSent)]);
        assert!(matches!(
            desk.queue.take_errors()[..],
            [PtyError::Write { .. }, PtyError::WritesDropped { count: 1 }]
        ));
    }
}

#[test]
fn dropped_sequences_are_counted_but_no_replies() {
    let mut desk = Desk::new();
    desk.type_key("a");
    desk.type_key("b");
    desk.queue.push_reply(b"reply".to_vec());
    desk.queue.settle_all();
    desk.type_key("c");
    desk.queue.close();

    assert!(matches!(
        desk.queue.take_error(),
        Some(PtyError::WritesDropped { count: 3 })
    ));
    assert!(desk.queue.take_error().is_none());
}

#[test]
fn of_each_kind_of_failure_the_first_is_kept() {
    let read_error = |kind: io::ErrorKind| PtyError::Read {
        source: kind.into(),
    };
    let mut queue = Desk::new().queue;
    queue.note_error(read_error(io::ErrorKind::TimedOut));
    queue.note_error(read_error(io::ErrorKind::Other));

    let errors = queue.take_errors();

    assert!(matches!(
        &errors[..],
        [PtyError::Read { source }] if source.kind() == io::ErrorKind::TimedOut
    ));
}

#[test]
fn after_the_end_nothing_is_taken_and_the_writer_leaves_last() {
    let mut desk = Desk::new();
    desk.queue.close();

    assert!(!desk.queue.push_writes(None, vec![PaneWrite::new("k")]));
    assert!(!desk.queue.push_paste("text".to_owned()));
    desk.queue.push_reply(b"reply".to_vec());
    assert_eq!(desk.take_step(), Step::Wait);
    desk.queue.end();
    assert_eq!(desk.take_step(), Step::End);
}

#[test]
fn a_child_that_asks_without_reading_gets_64_replies() {
    let mut desk = Desk::new();
    for _ in 0..70 {
        desk.queue.push_reply(b"reply".to_vec());
    }
    assert_eq!(desk.queue.num_waiting(), 64);

    desk.write();
    desk.queue.push_reply(b"reply".to_vec());
    assert_eq!(desk.queue.num_waiting(), 64);
}

#[test]
fn the_latest_64_writes_are_remembered_with_their_time() {
    let mut desk = Desk::new();
    for count in 0..70 {
        desk.at(count).type_key("ab");
        desk.write();
    }
    desk.queue.push_reply(b"reply".to_vec());
    desk.write();
    desk.track(5, &[(0, "end")]);
    desk.at(100).write();

    let records = desk.queue.records();

    assert_eq!(records.len(), 64);
    let record = |id, at, byte_count| PaneWriteRecord {
        id,
        at: desk.start + Desk::milliseconds(at),
        byte_count,
    };
    assert_eq!(records[0], record(None, 7, 2));
    assert_eq!(records[63], record(Some(WriteId(5)), 100, 3));
}

#[test]
fn a_paste_is_marked_at_once_for_a_child_that_asked() {
    let mut desk = Desk::new();
    desk.queue.set_modes(PASTE_MODES);
    assert!(desk.queue.push_paste("one\ntwo".to_owned()));

    assert_eq!(desk.paste_deadline(), None);
    assert_eq!(desk.write(), "\x1b[200~one\rtwo\x1b[201~");
}

#[test]
fn a_paste_waits_for_a_child_that_may_still_ask() {
    let mut desk = Desk::new();
    desk.at(100);
    assert!(desk.queue.push_paste("text".to_owned()));
    desk.type_key("k");
    assert_eq!(desk.paste_deadline(), Some(desk.start + PASTE_WAIT));
    assert_eq!(desk.take_step(), desk.wait_until(5_000));

    desk.at(3_000).queue.set_modes(PASTE_MODES);

    assert_eq!(desk.write(), "\x1b[200~text\x1b[201~");
    assert_eq!(desk.write(), "k");
}

#[test]
fn a_paste_is_typed_when_the_child_never_asks() {
    let mut desk = Desk::new();
    assert!(desk.queue.push_paste("one\ntwo".to_owned()));

    assert_eq!(desk.at(4_999).take_step(), desk.wait_until(5_000));
    assert_eq!(desk.at(5_000).paste_deadline(), None);
    assert_eq!(desk.write(), "one\rtwo");
}

#[test]
fn a_child_that_asked_and_stopped_asking_is_not_waited_for() {
    let mut desk = Desk::new();
    desk.queue.set_modes(PASTE_MODES);
    desk.queue.set_modes(PaneModes::default());
    assert!(desk.queue.push_paste("text".to_owned()));

    assert_eq!(desk.at(1).write(), "text");
}

#[test]
fn a_paste_that_still_waited_at_the_end_is_dropped() {
    let mut desk = Desk::new();
    assert!(desk.queue.push_paste("text".to_owned()));
    desk.take_step();
    desk.queue.close();

    assert_eq!(desk.paste_deadline(), None);
    assert!(matches!(
        desk.queue.take_error(),
        Some(PtyError::WritesDropped { count: 1 })
    ));
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-pty pane::`

Expected: FAIL to compile, with ``unresolved imports `writes::PaneWrite` ``.

- [ ] **Step 3: Write the queue and the types of a write**

- The queue never writes. `take_step` says what to do at a given time, and
  `finish_write` takes the result.
- A sequence goes out as a whole, with nothing between its writes.
- Each tracked sequence is settled exactly once, in order, also when the child
  ends while a write is on its way.

In `crates/avandar-tui-pty/src/lib.rs`, replace:

```rust
pub use pane::PaneCommand;
```

with:

```rust
pub use pane::{PaneCommand, PaneWrite, PaneWriteRecord, WriteId, WriteOutcome, WriteResult};
```

In `crates/avandar-tui-pty/src/pane/writes.rs`, replace:

```rust
#[cfg(test)]
```

with:

```rust
//! What an app can say about bytes for a child, and what it hears back.

use std::{
    fmt,
    time::{Duration, Instant},
};

/// Bytes for the child, and how long to wait before writing them. `Debug`
/// shows the wait and the number of bytes, never the bytes.
#[derive(Clone, PartialEq, Eq)]
pub struct PaneWrite {
    /// The wait before these bytes, counted from the end of the write before,
    /// or for a first write from when its sequence reached the front.
    pub settle: Duration,
    /// The bytes, written as they are.
    pub bytes: Vec<u8>,
}

impl fmt::Debug for PaneWrite {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PaneWrite")
            .field("settle", &self.settle)
            .field("byte_count", &self.bytes.len())
            .finish()
    }
}

impl PaneWrite {
    /// A write with no wait.
    #[must_use]
    pub fn new(bytes: impl Into<Vec<u8>>) -> Self {
        Self {
            settle: Duration::ZERO,
            bytes: bytes.into(),
        }
    }
}

/// Names one tracked sequence. Counts up within one pane, across all its
/// children: a new child never brings an old number back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WriteId(pub(super) u64);

/// What became of a sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum WriteOutcome {
    /// Every byte was accepted by the pseudo-terminal. Not that the child read
    /// it.
    Written,
    /// Not one byte of the sequence left.
    NotSent,
    /// Some bytes left, or may have. Never replay it.
    PartlySent,
}

/// The result of one tracked sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WriteResult {
    /// Which sequence.
    pub id: WriteId,
    /// What became of it.
    pub outcome: WriteOutcome,
}

/// When a write reached the child's terminal.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaneWriteRecord {
    /// The sequence, when it is tracked.
    pub id: Option<WriteId>,
    /// When the write finished.
    pub at: Instant,
    /// How many bytes it had.
    pub byte_count: usize,
}

#[cfg(test)]
```

In `crates/avandar-tui-pty/src/pane/queue.rs`, replace:

```rust
#[cfg(test)]
```

with:

```rust
//! What the writer does next. Pure: the time and the child's modes come in, and
//! the next step comes out.

use std::{
    collections::VecDeque,
    io,
    time::{Duration, Instant},
};

use super::writes::{PaneWrite, PaneWriteRecord, WriteId, WriteOutcome, WriteResult};
use crate::{PaneModes, PtyError, paste_to_bytes};

/// A child that asks without reading gets no more answers than this.
const MAX_WAITING_REPLIES: usize = 64;

const MAX_RECORDS: usize = 64;

/// What the writer does next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Hand these bytes to the terminal, then call [`WriteQueue::finish_write`].
    Write(Vec<u8>),
    /// Ask again at this time, or as soon as something changed.
    WaitUntil(Instant),
    /// Ask again as soon as something changed.
    Wait,
    /// Nothing can come any more.
    End,
}

/// What the terminal took of a write that failed.
#[derive(Debug)]
pub struct WriteFailure {
    pub num_written: usize,
    pub source: io::Error,
}

enum Content {
    Writes(VecDeque<PaneWrite>),
    /// Its form is chosen when its turn comes.
    Paste(String),
}

enum Origin {
    Tracked(WriteId),
    Untracked,
    /// The answer to a question of the child. Nobody hears what became of it.
    Reply,
}

/// Writes that go out together, with nothing between them.
struct Sequence {
    origin: Origin,
    content: Content,
    /// When the current settle time began. `None` before the sequence reached
    /// the front.
    settles_since: Option<Instant>,
    has_sent_bytes: bool,
}

/// The write that was handed to the terminal and has not come back.
struct WriteInFlight {
    byte_count: usize,
    /// `false` once the sequence was settled without waiting for it.
    is_awaited: bool,
}

/// Everything that waits to be written to one child.
pub struct WriteQueue {
    waiting: VecDeque<Sequence>,
    in_flight: Option<WriteInFlight>,
    modes: PaneModes,
    /// Until when a paste waits for the child to ask for bracketed paste.
    /// `None` once it asked.
    paste_deadline: Option<Instant>,
    /// Takes nothing any more: the child has ended.
    is_closed: bool,
    /// The writer may let go of the terminal.
    is_over: bool,
    results: Vec<WriteResult>,
    records: VecDeque<PaneWriteRecord>,
    errors: Vec<PtyError>,
}

impl WriteQueue {
    /// The queue of a child that starts at `now`.
    pub fn new(now: Instant, paste_wait: Duration) -> Self {
        Self {
            waiting: VecDeque::new(),
            in_flight: None,
            modes: PaneModes::default(),
            paste_deadline: now.checked_add(paste_wait),
            is_closed: false,
            is_over: false,
            results: Vec::new(),
            records: VecDeque::new(),
            errors: Vec::new(),
        }
    }

    /// Queues one sequence. `false` when the child takes nothing any more.
    pub fn push_writes(&mut self, id: Option<WriteId>, writes: Vec<PaneWrite>) -> bool {
        let origin = id.map_or(Origin::Untracked, Origin::Tracked);
        self.push(origin, Content::Writes(writes.into()))
    }

    /// Queues a paste. `false` when the child takes nothing any more.
    pub fn push_paste(&mut self, text: String) -> bool {
        self.push(Origin::Untracked, Content::Paste(text))
    }

    /// Queues the answer to a question of the child.
    pub fn push_reply(&mut self, bytes: Vec<u8>) {
        let num_replies = self
            .waiting
            .iter()
            .filter(|sequence| matches!(sequence.origin, Origin::Reply))
            .count();
        if num_replies < MAX_WAITING_REPLIES {
            let write = VecDeque::from([PaneWrite::new(bytes)]);
            self.push(Origin::Reply, Content::Writes(write));
        }
    }

    fn push(&mut self, origin: Origin, content: Content) -> bool {
        if self.is_closed {
            return false;
        }
        self.waiting.push_back(Sequence {
            origin,
            content,
            settles_since: None,
            has_sent_bytes: false,
        });
        true
    }

    /// What the child asked its terminal for, as of its latest output.
    pub const fn set_modes(&mut self, modes: PaneModes) {
        self.modes = modes;
        if modes.is_bracketed_paste {
            self.paste_deadline = None;
        }
    }

    /// Until when a paste would wait. `None` once the child asked, and once the
    /// wait is over.
    pub fn paste_deadline(&self, now: Instant) -> Option<Instant> {
        self.paste_deadline
            .filter(|deadline| now < *deadline && !self.is_closed)
    }

    /// What to do now. Call it again after every change and at the time it
    /// names.
    pub fn take_step(&mut self, now: Instant) -> Step {
        if self.is_over {
            return Step::End;
        }
        if self.in_flight.is_some() {
            return Step::Wait;
        }
        loop {
            self.choose_paste_form(now);
            let Some(front) = self.waiting.front_mut() else {
                return Step::Wait;
            };
            let writes = match &mut front.content {
                Content::Writes(writes) => writes,
                Content::Paste(_) => {
                    return self.paste_deadline(now).map_or(Step::Wait, Step::WaitUntil);
                }
            };
            let Some(write) = writes.front() else {
                self.settle_front(WriteOutcome::Written);
                continue;
            };
            let settles_since = *front.settles_since.get_or_insert(now);
            // A wait too long for the clock never ends.
            let Some(is_due_at) = settles_since.checked_add(write.settle) else {
                return Step::Wait;
            };
            if now < is_due_at {
                return Step::WaitUntil(is_due_at);
            }
            let bytes = writes
                .pop_front()
                .map(|write| write.bytes)
                .unwrap_or_default();
            self.in_flight = Some(WriteInFlight {
                byte_count: bytes.len(),
                is_awaited: true,
            });
            return Step::Write(bytes);
        }
    }

    /// Turns a paste at the front into bytes, unless it still waits for the
    /// child to ask for markers.
    fn choose_paste_form(&mut self, now: Instant) {
        if self.paste_deadline(now).is_some() {
            return;
        }
        let modes = self.modes;
        if let Some(front) = self.waiting.front_mut()
            && let Content::Paste(text) = &front.content
        {
            let bytes = paste_to_bytes(text, modes);
            front.content = Content::Writes(VecDeque::from([PaneWrite::new(bytes)]));
        }
    }

    /// The write from the last [`Step::Write`] came back.
    pub fn finish_write(&mut self, now: Instant, result: Result<(), WriteFailure>) {
        let Some(in_flight) = self.in_flight.take() else {
            return;
        };
        let (num_written, failure) = match result {
            Ok(()) => (in_flight.byte_count, None),
            Err(failure) => (failure.num_written, Some(failure.source)),
        };
        if in_flight.is_awaited
            && let Some(front) = self.waiting.front_mut()
        {
            front.settles_since = Some(now);
            front.has_sent_bytes |= num_written > 0;
        }
        match failure {
            None if in_flight.is_awaited => {
                self.record(now, in_flight.byte_count);
                self.settle_finished_front();
            }
            None => {}
            Some(source) => {
                self.note_error(PtyError::Write { source });
                self.settle_all();
            }
        }
    }

    fn record(&mut self, at: Instant, byte_count: usize) {
        let Some(front) = self.waiting.front() else {
            return;
        };
        let id = match front.origin {
            Origin::Tracked(id) => Some(id),
            Origin::Untracked => None,
            Origin::Reply => return,
        };
        if self.records.len() == MAX_RECORDS {
            self.records.pop_front();
        }
        self.records
            .push_back(PaneWriteRecord { id, at, byte_count });
    }

    /// A sequence is written as soon as its last write came back, and nothing
    /// that happens later can change that.
    fn settle_finished_front(&mut self) {
        let is_finished = self.waiting.front().is_some_and(
            |front| matches!(&front.content, Content::Writes(writes) if writes.is_empty()),
        );
        if is_finished {
            self.settle_front(WriteOutcome::Written);
        }
    }

    /// Gives every sequence its result now. A write that has not come back may
    /// have left, so its sequence is partly sent.
    pub fn settle_all(&mut self) {
        let is_front_leaving = self
            .in_flight
            .as_mut()
            .is_some_and(|in_flight| std::mem::take(&mut in_flight.is_awaited));
        let mut num_dropped = 0;
        let mut is_front = true;
        while let Some(sequence) = self.waiting.front() {
            let has_left = sequence.has_sent_bytes || (is_front && is_front_leaving);
            num_dropped += usize::from(matches!(sequence.origin, Origin::Untracked));
            self.settle_front(if has_left {
                WriteOutcome::PartlySent
            } else {
                WriteOutcome::NotSent
            });
            is_front = false;
        }
        if num_dropped > 0 {
            self.note_error(PtyError::WritesDropped { count: num_dropped });
        }
    }

    fn settle_front(&mut self, outcome: WriteOutcome) {
        if let Some(sequence) = self.waiting.pop_front()
            && let Origin::Tracked(id) = sequence.origin
        {
            self.results.push(WriteResult { id, outcome });
        }
    }

    /// The child has ended: settles everything and takes nothing any more.
    pub fn close(&mut self) {
        self.settle_all();
        self.is_closed = true;
    }

    /// Nothing the child left is alive, so the writer may let go.
    pub const fn end(&mut self) {
        self.is_over = true;
    }

    /// Keeps a failure until it is taken: one of each kind, and of dropped
    /// sequences the sum.
    pub fn note_error(&mut self, error: PtyError) {
        let known = self
            .errors
            .iter_mut()
            .find(|known| std::mem::discriminant(*known) == std::mem::discriminant(&error));
        match (known, error) {
            (Some(PtyError::WritesDropped { count }), PtyError::WritesDropped { count: more }) => {
                *count += more;
            }
            (Some(_), _) => {}
            (None, error) => self.errors.push(error),
        }
    }

    /// The oldest failure nobody has taken yet.
    pub fn take_error(&mut self) -> Option<PtyError> {
        (!self.errors.is_empty()).then(|| self.errors.remove(0))
    }

    /// Every failure nobody has taken yet, oldest first.
    pub fn take_errors(&mut self) -> Vec<PtyError> {
        std::mem::take(&mut self.errors)
    }

    /// The results since the last call, in the order of the sequences.
    pub fn take_results(&mut self) -> Vec<WriteResult> {
        std::mem::take(&mut self.results)
    }

    /// The latest writes, oldest first.
    pub fn records(&self) -> Vec<PaneWriteRecord> {
        self.records.iter().copied().collect()
    }

    /// How many sequences wait.
    pub fn num_waiting(&self) -> usize {
        self.waiting.len()
    }
}

#[cfg(test)]
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-pty pane::`

Expected: PASS. Keep every previous pane test. 17 of `pane::queue` and 1 of
`pane::writes` are new.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-pty/src
git commit -m "feat(pty): keep all input in order, with waits and one result each"
```

### Task 7: The reader and the writer

**Files:**

- Create: `crates/avandar-tui-pty/src/pane/shared.rs`, `crates/avandar-tui-pty/src/pane/reader.rs`, `crates/avandar-tui-pty/src/pane/reader/tests.rs`, `crates/avandar-tui-pty/src/pane/writer.rs`, `crates/avandar-tui-pty/src/pane/writer/tests.rs`
- Change: `crates/avandar-tui-pty/src/lib.rs`, `crates/avandar-tui-pty/src/pane.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-pty/src/pane.rs`, replace:

```rust
mod terminal;
```

with:

```rust
mod reader;
mod terminal;
mod writer;
```

Create `crates/avandar-tui-pty/src/pane/reader.rs`:

```rust
#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-pty/src/pane/reader/tests.rs`:

```rust
use std::time::{Duration, Instant};

use ratatui::layout::Size;

use super::*;
use crate::{
    PaneColors,
    pane::{
        queue::{Step, WriteQueue},
        shared::ScreenState,
    },
    screen::{PaneScreen as _, emulator::Emulator},
};

/// Gives one piece per read, then fails or ends.
struct Pieces {
    pieces: Vec<&'static [u8]>,
    failure: Option<io::ErrorKind>,
}

impl Read for Pieces {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.pieces.is_empty() {
            return self.failure.map_or(Ok(0), |kind| Err(kind.into()));
        }
        let piece = self.pieces.remove(0);
        buffer[..piece.len()].copy_from_slice(piece);
        Ok(piece.len())
    }
}

fn create_shared(latest_child: Option<u64>) -> (SharedScreen, SharedQueue) {
    let screen = SharedScreen::new(ScreenState {
        emulator: Emulator::new(Size::new(20, 5), 10),
        colors: PaneColors::default(),
        latest_child,
        output_count: 0,
    });
    let queue = SharedQueue::new(WriteQueue::new(Instant::now(), Duration::from_secs(5)));
    (screen, queue)
}

#[test]
fn output_reaches_the_screen_and_its_questions_are_answered() {
    let (screen, queue) = create_shared(Some(1));
    let mut source = Pieces {
        pieces: vec![b"ab\x1b[6", b"n\x1b[?2004h"],
        failure: None,
    };

    read_output(&mut source, 1, &screen, &queue);

    assert_eq!(screen.lock().emulator.live_text().trim(), "ab");
    assert_eq!(screen.lock().output_count, 2);
    let now = Instant::now();
    assert_eq!(
        queue.lock().take_step(now),
        Step::Write(b"\x1b[1;3R".to_vec())
    );
    assert_eq!(
        queue.lock().paste_deadline(now),
        None,
        "it asked for pastes"
    );
}

#[test]
fn late_output_of_an_earlier_child_is_read_and_dropped() {
    let (screen, queue) = create_shared(Some(2));
    let mut source = Pieces {
        pieces: vec![b"late", b"\x1b[6n"],
        failure: None,
    };

    read_output(&mut source, 1, &screen, &queue);

    assert_eq!(source.pieces.len(), 0);
    assert_eq!(screen.lock().emulator.view().text().trim(), "");
    assert_eq!(screen.lock().output_count, 0);
    assert_eq!(queue.lock().num_waiting(), 0);
}

#[test]
fn a_closed_console_is_an_end_and_other_errors_are_noted() {
    for (kind, is_noted) in [
        (io::ErrorKind::BrokenPipe, false),
        (io::ErrorKind::PermissionDenied, true),
    ] {
        let (screen, queue) = create_shared(Some(1));
        let mut source = Pieces {
            pieces: vec![b"text"],
            failure: Some(kind),
        };

        read_output(&mut source, 1, &screen, &queue);

        let error = queue.lock().take_error();
        assert_eq!(matches!(error, Some(PtyError::Read { .. })), is_noted);
    }
}
```

Create `crates/avandar-tui-pty/src/pane/writer.rs`:

```rust
#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-pty/src/pane/writer/tests.rs`:

```rust
use std::{sync::mpsc, time::Duration};

use super::*;
use crate::pane::{PaneWrite, queue::WriteQueue};

/// Tells the test about each write.
struct Reporter(mpsc::Sender<Vec<u8>>);

impl Write for Reporter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0
            .send(bytes.to_vec())
            .map_err(|_| io::ErrorKind::BrokenPipe)?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Takes a few bytes at a time and fails after some of them.
struct Narrow {
    taken: Vec<u8>,
    capacity: usize,
}

impl Write for Narrow {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let num_free = self.capacity - self.taken.len();
        let num_taken = bytes.len().min(num_free).min(2);
        if num_taken == 0 {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        self.taken.extend_from_slice(&bytes[..num_taken]);
        Ok(num_taken)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn write(capacity: usize) -> (Vec<u8>, Result<(), usize>) {
    let mut target = Narrow {
        taken: Vec::new(),
        capacity,
    };
    let result = write_all(&mut target, b"12345").map_err(|failure| failure.num_written);
    (target.taken, result)
}

#[test]
fn a_write_goes_on_until_everything_is_taken() {
    assert_eq!(write(9), (b"12345".to_vec(), Ok(())));
}

#[test]
fn a_failed_write_says_how_much_was_taken() {
    assert_eq!(write(3), (b"123".to_vec(), Err(3)));
    assert_eq!(write(0), (Vec::new(), Err(0)));
}

#[test]
fn the_writer_wakes_for_a_write_and_ends_with_the_queue() {
    let queue = SharedQueue::new(WriteQueue::new(Instant::now(), Duration::ZERO));
    let (sender, written) = mpsc::channel();
    let writer = std::thread::spawn({
        let queue = queue.clone();
        move || write_input(&mut Reporter(sender), &queue)
    });

    for text in ["one", "two"] {
        queue.change(|queue| queue.push_writes(None, vec![PaneWrite::new(text)]));
        assert_eq!(written.recv().expect("a write"), text.as_bytes());
    }
    queue.change(|queue| {
        queue.close();
        queue.end();
    });

    writer.join().expect("the writer ended by itself");
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-pty pane::`

Expected: FAIL to compile, with ``unresolved import `crate::pane::shared` ``.

- [ ] **Step 3: Write both, and what they share**

The reader of an older child goes on reading and drops what it reads: a program
that cannot write cannot end, and a console that nobody reads never closes.

In `crates/avandar-tui-pty/src/lib.rs`, replace:

```rust
mod paste;
#[cfg_attr(not(test), expect(dead_code, reason = "a pane uses it"))]
```

with:

```rust
mod paste;
```

In `crates/avandar-tui-pty/src/pane.rs`, replace:

```rust
mod reader;
```

with:

```rust
mod reader;
mod shared;
```

Create `crates/avandar-tui-pty/src/pane/shared.rs`:

```rust
//! What a pane shares with its threads.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use super::queue::WriteQueue;
use crate::{PaneColors, screen::emulator::Emulator};

/// The screen of a pane, and which child may write to it.
pub struct ScreenState {
    pub emulator: Emulator,
    pub colors: PaneColors,
    /// Counts the children. `None` when nothing may write any more.
    pub latest_child: Option<u64>,
    /// Grows with every output of the latest child.
    pub output_count: u64,
}

/// Shared by the pane and the reader of each child.
#[derive(Clone)]
pub struct SharedScreen(Arc<Mutex<ScreenState>>);

impl SharedScreen {
    pub fn new(state: ScreenState) -> Self {
        Self(Arc::new(Mutex::new(state)))
    }

    /// A poisoned screen is used as it is: showing slightly wrong text is
    /// better than ending the app.
    pub fn lock(&self) -> MutexGuard<'_, ScreenState> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The queue of one child, shared by the pane and the child's threads.
#[derive(Clone)]
pub struct SharedQueue(Arc<(Mutex<WriteQueue>, Condvar)>);

impl SharedQueue {
    pub fn new(queue: WriteQueue) -> Self {
        Self(Arc::new((Mutex::new(queue), Condvar::new())))
    }

    pub fn lock(&self) -> MutexGuard<'_, WriteQueue> {
        self.0.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Changes the queue and wakes the writer.
    pub fn change<R>(&self, change: impl FnOnce(&mut WriteQueue) -> R) -> R {
        let result = change(&mut self.lock());
        self.0.1.notify_all();
        result
    }

    /// Gives the queue back while the writer waits for a change, or for
    /// `duration`.
    pub fn wait<'a>(
        &self,
        queue: MutexGuard<'a, WriteQueue>,
        duration: Option<std::time::Duration>,
    ) -> MutexGuard<'a, WriteQueue> {
        let changed = &self.0.1;
        match duration {
            Some(duration) => {
                let waited = changed.wait_timeout(queue, duration);
                waited.unwrap_or_else(PoisonError::into_inner).0
            }
            None => changed.wait(queue).unwrap_or_else(PoisonError::into_inner),
        }
    }
}
```

In `crates/avandar-tui-pty/src/pane/reader.rs`, replace:

```rust
#[cfg(test)]
```

with:

```rust
//! The thread that reads a child's output.

use std::io::{self, Read};

use super::shared::{SharedQueue, SharedScreen};
use crate::PtyError;

const BUFFER_BYTES: usize = 64 * 1024;

/// Reads until the output ends. Output of a child that is not the latest one
/// is read and dropped, because a console that nobody reads never closes.
pub fn read_output(source: &mut dyn Read, child: u64, screen: &SharedScreen, queue: &SharedQueue) {
    let mut buffer = vec![0; BUFFER_BYTES];
    loop {
        match source.read(&mut buffer) {
            Ok(0) => return,
            Ok(num_read) => {
                let output = buffer.get(..num_read).unwrap_or_default();
                show_output(output, child, screen, queue);
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            // Windows ends a closed console's output this way.
            Err(error) if error.kind() == io::ErrorKind::BrokenPipe => return,
            Err(source) => {
                queue.change(|queue| queue.note_error(PtyError::Read { source }));
                return;
            }
        }
    }
}

/// Puts output on the screen, then queues the answers to what the child asked
/// on the way.
fn show_output(output: &[u8], child: u64, screen: &SharedScreen, queue: &SharedQueue) {
    let mut screen = screen.lock();
    if screen.latest_child != Some(child) {
        return;
    }
    let colors = screen.colors;
    let replies: Vec<Vec<u8>> = screen
        .emulator
        .feed(output)
        .into_iter()
        .filter_map(|asked| asked.question.to_reply(asked.cursor, colors))
        .collect();
    screen.output_count += 1;
    let modes = screen.emulator.modes();
    drop(screen);
    queue.change(|queue| {
        queue.set_modes(modes);
        for reply in replies {
            queue.push_reply(reply);
        }
    });
}

#[cfg(test)]
```

In `crates/avandar-tui-pty/src/pane/writer.rs`, replace:

```rust
#[cfg(test)]
```

with:

```rust
//! The thread that writes to a child.

use std::{
    io::{self, Write},
    time::Instant,
};

use super::{
    queue::{Step, WriteFailure},
    shared::SharedQueue,
};

/// Does what the queue says until it is over. Dropping `target` afterwards types
/// a newline and an end of file on macOS and Linux, so nothing of the child may
/// be alive by then.
pub fn write_input(target: &mut dyn Write, queue: &SharedQueue) {
    let mut state = queue.lock();
    loop {
        let now = Instant::now();
        state = match state.take_step(now) {
            Step::Write(bytes) => {
                drop(state);
                let result = write_all(target, &bytes);
                let mut state = queue.lock();
                state.finish_write(Instant::now(), result);
                state
            }
            Step::WaitUntil(due_at) => {
                queue.wait(state, Some(due_at.saturating_duration_since(now)))
            }
            Step::Wait => queue.wait(state, None),
            Step::End => return,
        };
    }
}

/// Unlike the one in the standard library, this one knows how much was taken
/// when a write fails.
fn write_all(target: &mut dyn Write, bytes: &[u8]) -> Result<(), WriteFailure> {
    let mut num_written = 0;
    while let Some(rest) = bytes.get(num_written..).filter(|rest| !rest.is_empty()) {
        let failure = |source| WriteFailure {
            num_written,
            source,
        };
        match target.write(rest) {
            Ok(0) => return Err(failure(io::ErrorKind::WriteZero.into())),
            Ok(num_taken) => num_written += num_taken,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(failure(error)),
        }
    }
    target.flush().map_err(|source| WriteFailure {
        num_written,
        source,
    })
}

#[cfg(test)]
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-pty pane::`

Expected: PASS. Keep every previous pane test. 3 of `pane::reader` and 3 of
`pane::writer` are new.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-pty/src
git commit -m "feat(pty): read a child's output and write its input on threads"
```

### Task 8: `Pane`

**Files:**

- Create: `crates/avandar-tui-pty/tests/support/pane.rs`, `crates/avandar-tui-pty/tests/lifecycle.rs`, `crates/avandar-tui-pty/tests/input.rs`, `crates/avandar-tui-pty/tests/shutdown.rs`, `crates/avandar-tui-pty/tests/unix.rs`, `crates/avandar-tui-pty/src/pane/settings.rs`, `crates/avandar-tui-pty/src/pane/threads.rs`, `crates/avandar-tui-pty/src/pane/view.rs`, `crates/avandar-tui-pty/src/pane/input.rs`
- Change: `crates/avandar-tui-pty/src/lib.rs`, `crates/avandar-tui-pty/src/pane.rs`, `crates/avandar-tui-pty/src/screen.rs`, `crates/avandar-tui-pty/src/shutdown.rs`, `crates/avandar-tui-pty/README.md`

- [ ] **Step 1: Write the failing tests**

Exercise the public API with real children. Also put this unit test in
`src/pane/view.rs` before adding `notify_resize`. Run
`cargo test -p avandar-tui-pty --lib resize_retries_only_until_success`.
Require the missing helper first, then check that returning immediately
on an unchanged size fails the second assertion. Keep the flag in
`CurrentChild` so a replacement starts with no pending size.

```rust
#[cfg(test)]
#[test]
fn resize_retries_only_until_success() {
    let mut attempts = 0;
    let mut pending = false;
    let mut resize = |changed| notify_resize(changed, &mut pending, || {
        attempts += 1;
        if attempts == 1 { Err(PtyError::Resize { source: None }) } else { Ok(()) }
    });
    assert!(matches!(resize(true), Err(PtyError::Resize { .. })));
    assert!(matches!(resize(false), Ok(true)));
    assert!(matches!(resize(false), Ok(false)));
    assert_eq!(attempts, 2);
}
```

In the test of an actual child, retain the one-notification assertion.
Also drive `Pane::resize` with the same new size three times through a
test terminal that fails once. Check the same three results and two calls
at the clamped size. In the stub, prove the screen can be locked during
the call. Replace a child after a failure and require the first unchanged
request for the replacement to return `Ok(false)`.

For the immediate-exit case used by `m13-brain-pane` (BR-63), add a
macOS unit test `start_returns_before_exit_observation` in `src/pane.rs`.
Pass a per-test pair of channels into `ObserverWork` under `cfg(test)`.
Signal arrival and wait for release just before `owned.watch`. Call
`Pane::spawn` with `/bin/sh -c 'printf done'` on a separate thread and
send the result and pane back over a channel. Require arrival, successful
return and `done` in `live_text` while the observer is held. Release it,
then require a successful exit and shutdown. Use bounded channel receives
and release on failure by dropping the sender. Never delay the reader or
wait for the child before handing it to the reader. Run the named test
with `cargo test -p avandar-tui-pty --lib start_returns_before_exit_observation`
on macOS and keep its result with the revision. No production test switch.

Create `crates/avandar-tui-pty/tests/support/pane.rs`:

```rust
//! A pane with an `echo_input` in it. Not for the crate's own tests, which see
//! the same types under another name.

#![allow(dead_code, reason = "each test program uses a part of it")]

use avandar_tui_pty::{
    Pane, PaneCommand, PaneExit, PaneSettings, PaneStatus, PtyError, WriteOutcome,
};

use crate::support::{
    TIME_LIMIT, echo_input, echo_log::EchoLog, temp_directory::TempDirectory, wait_for,
};

/// A pane, and where its children log.
pub struct TestPane {
    pub pane: Pane,
    pub directory: TempDirectory,
}

impl TestPane {
    /// A pane that has time to end its children: see [`create_patient_pane`].
    pub fn new(settings: PaneSettings) -> Self {
        Self {
            pane: create_patient_pane(settings),
            directory: TempDirectory::new("pane"),
        }
    }

    /// Starts an `echo_input` and waits until it is ready.
    pub fn start(&mut self, name: &str, options: &[&str]) -> EchoLog {
        let log = EchoLog::new(self.directory.join(&format!("{name}.jsonl")));
        let command = PaneCommand::new(echo_input())
            .with_arguments(["--log"])
            .with_arguments([log.path()])
            .with_arguments(options);
        start_child(&mut self.pane, &command);
        log.wait_until_ready();
        log
    }

    pub fn wait_for_exit(&self) -> PaneExit {
        wait_for_exit(&self.pane)
    }

    pub fn wait_for_text(&self, text: &str) {
        wait_for(text, || self.pane.live_text().contains(text).then_some(()));
    }

    /// The outcomes of the tracked writes, once there are `count`.
    pub fn wait_for_outcomes(&mut self, count: usize) -> Vec<WriteOutcome> {
        let mut outcomes = Vec::new();
        wait_for("the results", || {
            let results = self.pane.take_write_results();
            outcomes.extend(results.iter().map(|result| result.outcome));
            (outcomes.len() >= count).then_some(())
        });
        outcomes
    }
}

/// A pane with more time for the last stage of a shutdown than any machine
/// needs. The stages before it keep their defaults, because a child that ignores
/// them is waited for until they are over.
pub fn create_patient_pane(mut settings: PaneSettings) -> Pane {
    settings.shutdown.kill = TIME_LIMIT;
    Pane::new(settings)
}

/// Starts `command`. A pane refuses a start on Windows that took too long, and
/// one after a child whose end it could not confirm in time. Both say something
/// about the machine and nothing about the pane, so they are tried again.
pub fn start_child(pane: &mut Pane, command: &PaneCommand) {
    wait_for("a start in time", || match pane.spawn(command) {
        Ok(()) => Some(()),
        Err(PtyError::Contain { source: None } | PtyError::CleanupUncertain) => None,
        Err(error) => panic!("no child: {error:?}"),
    });
}

pub fn wait_for_exit(pane: &Pane) -> PaneExit {
    wait_for("the exit", || match pane.status() {
        Some(PaneStatus::Exited(exit)) => Some(exit),
        _ => None,
    })
}
```

Create `crates/avandar-tui-pty/tests/lifecycle.rs`:

```rust
//! Children that come and go in one pane.

mod support;
#[path = "support/pane.rs"]
mod test_pane;

use avandar_tui_pty::{
    Pane, PaneCommand, PaneModes, PaneSettings, PaneStatus, PtyError, ShutdownReport,
    ShutdownSettings,
};
use ratatui::{layout::Size, text::Text};
use support::{echo_input, family::Family, wait_for};
use test_pane::TestPane;

/// Does not compile unless a pane can move to another thread.
#[test]
fn a_pane_can_be_sent() {
    const fn assert_send<T: Send>() {}
    assert_send::<Pane>();
}

#[test]
fn a_pane_without_a_child_is_quiet() {
    let mut pane = Pane::new(PaneSettings::default());

    assert_eq!(pane.status(), None);
    assert_eq!(pane.child_pid(), None);
    assert_eq!(pane.modes(), PaneModes::default());
    assert_eq!(pane.output_count(), 0);
    assert_eq!(pane.recent_writes(), []);
    assert!(pane.take_error().is_none());
    assert!(matches!(
        pane.write_paste("text"),
        Err(PtyError::NotRunning)
    ));
    assert!(matches!(pane.write_tracked(&[]), Err(PtyError::NotRunning)));
    let report = pane.shutdown().expect("nothing to end");
    assert!(matches!(
        report,
        ShutdownReport {
            exit: None,
            stage: None,
            ..
        }
    ));
    assert_eq!(pane.close(), []);
}

#[test]
fn a_child_runs_and_its_exit_code_is_kept() {
    let mut test = TestPane::new(PaneSettings::default());
    let log = test.start("child", &["--exit", "7", "--exit-on-input"]);
    assert_eq!(test.pane.status(), Some(PaneStatus::Running));
    let process_id = test.pane.child_pid().expect("a child");
    assert_eq!(log.wait_for("start")["process_id"], process_id);

    test.pane.write_paste("").expect("a child");
    test.pane
        .write(&[avandar_tui_pty::PaneWrite::new("k")])
        .expect("a child");

    let exit = test.wait_for_exit();
    assert_eq!((exit.code, exit.signal), (Some(7), None));
    wait_for("the end of its input", || {
        let result = test.pane.write_tracked(&[]);
        matches!(result, Err(PtyError::NotRunning)).then_some(())
    });
    test.pane.shutdown().expect("nothing left to end");
    assert_eq!(test.pane.child_pid(), None);
}

/// On Windows 259 is also what a running program's code reads as.
#[cfg(windows)]
#[test]
fn a_code_that_looks_like_running_is_an_exit() {
    let mut test = TestPane::new(PaneSettings::default());
    test.start("child", &["--exit", "259"]);

    assert_eq!(test.wait_for_exit().code, Some(259));
}

#[test]
fn a_second_child_continues_below_the_first() {
    let mut test = TestPane::new(PaneSettings::default());
    let printed = test.directory.join("printed");
    std::fs::write(&printed, "from the first").expect("a file");
    let print = printed.to_str().expect("a plain path");
    let options = ["--print", print, "--modes", "application-cursor"];
    test.start("first", &options);
    test.wait_for_text("from the first");
    wait_for("the mode", || {
        test.pane.modes().is_application_cursor.then_some(())
    });
    test.pane.shutdown().expect("an end");
    test.pane.write_to_screen(&Text::from("from the app"));

    std::fs::write(&printed, "from the second").expect("a file");
    test.start("second", &["--print", print]);
    test.wait_for_text("from the second");

    let screen = test.pane.live_text();
    let places = ["from the first", "from the app", "from the second"].map(|text| {
        screen
            .lines()
            .position(|line| line.contains(text))
            .unwrap_or_else(|| panic!("{text:?} is not in {screen}"))
    });
    assert!(places.is_sorted(), "{places:?}");
    assert_eq!(test.pane.modes(), PaneModes::default());
}

#[test]
fn a_running_child_is_not_replaced() {
    let mut test = TestPane::new(PaneSettings::default());
    let log = test.start("child", &[]);
    let command = PaneCommand::new(echo_input());

    let result = test.pane.spawn(&command);

    assert!(matches!(
        result,
        Err(PtyError::StillRunning { live_count: 1 })
    ));
    test.pane
        .write(&[avandar_tui_pty::PaneWrite::new("k")])
        .expect("the same child");
    #[cfg(unix)]
    log.wait_for_input("k");
    #[cfg(windows)]
    log.wait_for("key");
}

#[test]
fn nothing_changes_when_a_child_cannot_start() {
    let mut pane = Pane::new(PaneSettings::default());
    let missing = std::env::temp_dir().join("avandar-tui-pty-missing");
    let in_missing = PaneCommand::new(echo_input()).with_directory(&missing);
    let no_program = PaneCommand::new("avandar-tui-pty-missing");

    assert!(matches!(
        pane.spawn(&in_missing),
        Err(PtyError::MissingDirectory)
    ));
    assert!(matches!(
        pane.spawn(&no_program),
        Err(PtyError::ProgramNotFound)
    ));
    assert!(matches!(
        pane.spawn(&PaneCommand::new(missing)),
        Err(PtyError::ProgramNotFound)
    ));
    assert_eq!(pane.status(), None);
    assert_eq!(pane.live_text().trim(), "");
}

#[test]
fn what_an_ended_child_left_is_found_and_ended() {
    let mut test = TestPane::new(PaneSettings::default());
    let family = Family::new();
    let options = ["--connect", &family.address(), "--exit", "0"];
    test.start(
        "child",
        &[&options[..], &["--spawn-child", "own-group"]].concat(),
    );
    let (child, grandchild) = family.wait_for_both();
    child.wait_for_end();
    test.wait_for_exit();

    let command = PaneCommand::new(echo_input());
    let result = wait_for("a clear answer", || match test.pane.spawn(&command) {
        Err(PtyError::CleanupUncertain) => None,
        result => Some(result),
    });

    assert!(matches!(
        result,
        Err(PtyError::StillRunning { live_count: 1 })
    ));
    assert!(grandchild.is_alive());
    let report = test.pane.shutdown().expect("an end");
    grandchild.wait_for_end();
    assert_eq!(report.exit.and_then(|exit| exit.code), Some(0));
    assert!(report.stage.is_some());
    test.start("next", &[]);
}

#[test]
fn the_child_is_told_a_new_size_once() {
    let settings = {
        let mut settings = PaneSettings::default();
        settings.size = Size::new(60, 20);
        settings
    };
    let mut test = TestPane::new(settings);
    let log = test.start("child", &[]);

    assert!(!test.pane.resize(Size::new(60, 20)).expect("the same size"));
    assert!(test.pane.resize(Size::new(100, 30)).expect("a new size"));
    wait_for("the new size", || {
        (log.records_of("size").len() == 2).then_some(())
    });
    assert!(!test.pane.resize(Size::new(100, 30)).expect("the same size"));

    let sizes: Vec<(u64, u64)> = log
        .records_of("size")
        .iter()
        .filter_map(|size| Some((size["columns"].as_u64()?, size["rows"].as_u64()?)))
        .collect();
    assert_eq!(sizes, [(60, 20), (100, 30)]);
    assert_eq!(test.pane.size(), Size::new(100, 30));
}

#[test]
fn debug_shows_no_text() {
    let mut test = TestPane::new(PaneSettings::default());
    let printed = test.directory.join("printed");
    std::fs::write(&printed, "zebra on the screen").expect("a file");
    test.start(
        "child",
        &[
            "--print",
            printed.to_str().expect("a plain path"),
            "--",
            "zebra",
        ],
    );
    test.wait_for_text("zebra");

    let shown = format!("{:?}", test.pane);

    assert!(!shown.contains("zebra"), "{shown}");
    assert!(shown.contains("output_count"), "{shown}");
}

#[test]
fn the_default_budget_is_two_seconds() {
    assert_eq!(ShutdownSettings::default().budget().as_secs(), 2);
}
```

Create `crates/avandar-tui-pty/tests/input.rs`:

```rust
//! What reaches a real child, and what the app hears about it.

mod support;
#[path = "support/pane.rs"]
mod test_pane;

use std::time::{Duration, Instant};

use avandar_tui_pty::{PaneSettings, PaneWrite, WriteId, WriteOutcome};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use support::{TIME_LIMIT, wait_for};
use test_pane::TestPane;

/// Makes `echo_input` read bytes on every platform.
const READ_BYTES: [&str; 2] = ["--modes", "application-cursor"];

fn write_after(milliseconds: u64, text: &str) -> PaneWrite {
    PaneWrite {
        settle: Duration::from_millis(milliseconds),
        bytes: text.into(),
    }
}

const fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

#[test]
fn a_key_typed_during_a_sequence_arrives_after_it() {
    let mut test = TestPane::new(PaneSettings::default());
    let log = test.start("child", &READ_BYTES);

    let id = test
        .pane
        .write_tracked(&[PaneWrite::new("text"), write_after(300, "\r")])
        .expect("a child");
    let is_written = test.pane.write_key(&key(KeyCode::Char('k')));

    assert!(is_written.expect("a child"));
    log.wait_for_input("text\rk");
    assert_eq!(test.wait_for_outcomes(1), [WriteOutcome::Written]);
    let records = wait_for("three records", || {
        let records = test.pane.recent_writes();
        (records.len() == 3).then_some(records)
    });
    let ids: Vec<Option<WriteId>> = records.iter().map(|record| record.id).collect();
    assert_eq!(ids, [Some(id), Some(id), None]);
    assert!(records[1].at - records[0].at >= Duration::from_millis(300));
}

#[test]
fn a_key_follows_the_mode_the_child_set() {
    let mut test = TestPane::new(PaneSettings::default());
    let log = test.start("child", &READ_BYTES);
    wait_for("the mode", || {
        test.pane.modes().is_application_cursor.then_some(())
    });

    test.pane.write_key(&key(KeyCode::Up)).expect("a child");

    log.wait_for_input("\x1bOA");
    let ignored = test.pane.write_key(&key(KeyCode::CapsLock));
    assert!(!ignored.expect("a child"));
}

#[test]
fn an_end_during_a_wait_says_what_left() {
    let mut test = TestPane::new(PaneSettings::default());
    let hour = 3_600_000;
    let start = |test: &mut TestPane, name: &str| {
        let options = ["--exit", "0", "--exit-on-input"];
        test.start(name, &[&READ_BYTES[..], &options].concat())
    };

    start(&mut test, "first");
    let writes = [PaneWrite::new("text"), write_after(hour, "\r")];
    let first = test.pane.write_tracked(&writes).expect("a child");
    let second = test.pane.write_tracked(&writes).expect("a child");
    test.wait_for_exit();

    start(&mut test, "second");
    let third = test
        .pane
        .write_tracked(&[write_after(hour, "text")])
        .expect("a child");
    test.pane.shutdown().expect("an end");

    let results: Vec<_> = test
        .pane
        .take_write_results()
        .into_iter()
        .map(|result| (result.id, result.outcome))
        .collect();
    assert_eq!(
        results,
        [
            (first, WriteOutcome::PartlySent),
            (second, WriteOutcome::NotSent),
            (third, WriteOutcome::NotSent),
        ]
    );
    assert!(first < second && second < third);
    assert!(test.pane.take_error().is_none());
}

#[test]
fn closing_a_pane_returns_what_nobody_took() {
    let mut test = TestPane::new(PaneSettings::default());
    let log = test.start("child", &READ_BYTES);
    test.pane
        .write_tracked(&[PaneWrite::new("text")])
        .expect("a child");
    log.wait_for_input("text");
    test.pane
        .write_tracked(&[write_after(3_600_000, "never")])
        .expect("a child");

    let outcomes: Vec<WriteOutcome> = test
        .pane
        .close()
        .iter()
        .map(|result| result.outcome)
        .collect();

    assert_eq!(outcomes, [WriteOutcome::Written, WriteOutcome::NotSent]);
}

/// A console on Windows takes everything into a buffer that grows.
#[cfg(unix)]
#[test]
fn a_write_the_child_does_not_read_is_partly_sent() {
    let mut test = TestPane::new(PaneSettings::default());
    test.start("child", &["--deaf"]);
    let large = PaneWrite::new("x".repeat(1024 * 1024));
    test.pane
        .write_tracked(&[PaneWrite::new("start"), large])
        .expect("a child");
    test.pane.write_key(&key(KeyCode::Enter)).expect("a child");
    wait_for("the first write", || {
        (test.pane.recent_writes().len() == 1).then_some(())
    });

    test.pane.shutdown().expect("an end");

    assert_eq!(test.wait_for_outcomes(1), [WriteOutcome::PartlySent]);
    assert!(matches!(
        test.pane.take_error(),
        Some(avandar_tui_pty::PtyError::WritesDropped { count: 1 })
    ));
}

#[test]
fn a_paste_waits_for_the_mode_and_is_typed_without_it() {
    let settings = {
        let mut settings = PaneSettings::default();
        settings.bracketed_paste_wait = Duration::from_millis(200);
        settings
    };
    let mut test = TestPane::new(settings);
    let log = test.start("typed", &READ_BYTES);

    test.pane.write_paste("one\ntwo").expect("a child");

    log.wait_for_input("one\rtwo");
    assert_eq!(test.pane.bracketed_paste_deadline(Instant::now()), None);
}

#[test]
fn a_paste_is_marked_for_a_child_that_asks() {
    let settings = {
        let mut settings = PaneSettings::default();
        settings.bracketed_paste_wait = TIME_LIMIT;
        settings
    };
    let mut test = TestPane::new(settings);
    let log = test.start("marked", &["--modes", "bracketed-paste"]);

    test.pane.write_paste("one\ntwo").expect("a child");

    log.wait_for_input("\x1b[200~one\rtwo\x1b[201~");
    assert_eq!(test.pane.bracketed_paste_deadline(Instant::now()), None);
}

/// Windows answers color questions itself.
#[test]
fn questions_are_answered() {
    let settings = {
        let mut settings = PaneSettings::default();
        settings.colors.foreground = Some(ratatui::style::Color::Rgb(255, 0, 171));
        settings
    };
    let mut test = TestPane::new(settings);
    let log = test.start("child", &["--ask"]);

    let answers = [
        "\x1b[1;1R",
        "\x1b[?62;c",
        "\x1b]10;rgb:ffff/0000/abab\x1b\\",
    ];
    #[cfg(unix)]
    log.wait_for_input(&answers.concat());
    #[cfg(windows)]
    wait_for("an answer", || {
        let input = log.input();
        (input.contains('R') && input.contains(&answers[1][..3])).then_some(())
    });
}
```

Create `crates/avandar-tui-pty/tests/shutdown.rs`:

```rust
//! After a shutdown, a drop or a close, neither the child nor its grandchild is
//! alive. Their own connections say so.

mod support;
#[path = "support/pane.rs"]
mod test_pane;

use avandar_tui_pty::{PaneSettings, ShutdownStage};
use support::family::{Family, Member};
use test_pane::TestPane;

#[cfg(unix)]
const KINSHIPS: [&str; 2] = ["attached", "own-group"];
#[cfg(windows)]
const KINSHIPS: [&str; 3] = ["attached", "own-group", "detached"];

fn start_family(kinship: &str) -> (TestPane, Member, Member) {
    let mut test = TestPane::new(PaneSettings::default());
    let family = Family::new();
    let address = family.address();
    test.start("child", &["--connect", &address, "--spawn-child", kinship]);
    let (child, grandchild) = family.wait_for_both();
    (test, child, grandchild)
}

#[test]
fn a_shutdown_ends_both() {
    for kinship in KINSHIPS {
        let (mut test, child, grandchild) = start_family(kinship);

        let report = test.pane.shutdown().expect("an end");

        assert!(report.stage >= Some(ShutdownStage::HangUp), "{kinship}");
        assert!(report.exit.is_some(), "{kinship}");
        child.wait_for_end();
        grandchild.wait_for_end();
        assert_eq!(test.pane.child_pid(), None);

        let again = test.pane.shutdown().expect("nothing left to end");
        assert_eq!((again.exit, again.stage), (report.exit, None));
    }
}

#[test]
fn a_drop_and_a_close_end_both() {
    for kinship in KINSHIPS {
        for should_close in [false, true] {
            let (test, child, grandchild) = start_family(kinship);
            let TestPane { pane, directory } = test;

            if should_close {
                assert_eq!(pane.close(), []);
            } else {
                drop(pane);
            }

            child.wait_for_end();
            grandchild.wait_for_end();
            drop(directory);
        }
    }
}
```

Create `crates/avandar-tui-pty/tests/unix.rs`:

```rust
//! What only macOS and Linux have: signals, and shells that give each command a
//! group of its own.
#![cfg(unix)]

mod support;
#[path = "support/pane.rs"]
mod test_pane;

use avandar_tui_pty::{Pane, PaneCommand, PaneSettings, PaneStatus, PtyError, ShutdownStage};
use support::{
    echo_input,
    family::{Family, Member},
    wait_for,
};
use test_pane::create_patient_pane;

#[test]
fn the_terminal_supplies_shell_when_the_resolved_list_omits_it() {
    use avandar_tui_pty::PaneEnvironment;
    use support::{echo_log::EchoLog, temp_directory::TempDirectory};

    let environment = PaneEnvironment::cleared().with_excluded_names(["SHELL"]);
    let parent = [("SHELL".into(), "/bin/sh".into())];
    assert!(environment.resolve(parent).iter().all(|(name, _)| name != "SHELL"));
    let directory = TempDirectory::new("shell");
    let log = EchoLog::new(directory.join("child.jsonl"));
    let command = PaneCommand::new(echo_input())
        .with_arguments(["--log"])
        .with_arguments([log.path()])
        .with_environment(environment);
    let mut pane = create_patient_pane(PaneSettings::default());
    pane.spawn(&command).expect("start");
    let start = log.wait_for("start");
    assert!(start["variables"].as_array().unwrap().iter().any(|name| name == "SHELL"));
    pane.shutdown().expect("end");
}

/// Runs `script` with `$1` as `echo_input` and `$2` as the address.
fn start_script(shell: &str, options: &[&str], script: &str) -> (Pane, Member) {
    let family = Family::new();
    let mut pane = create_patient_pane(PaneSettings::default());
    let command = PaneCommand::new(shell)
        .with_arguments(options)
        .with_arguments(["-c", script, "script"])
        .with_arguments([echo_input()])
        .with_arguments([family.address()]);
    pane.spawn(&command).expect("a shell");
    let member = family.wait_for_member();
    (pane, member)
}

const IGNORE_HANG_UP: &str = r#"trap '' HUP; "$1" --deaf --connect "$2"; true"#;

#[test]
fn a_job_of_an_interactive_shell_that_ignores_the_hang_up_is_ended() {
    let own_shell = std::env::var("SHELL").unwrap_or_else(|_| "sh".to_owned());
    for shell in ["sh", "bash", &own_shell] {
        let (mut pane, job) = start_script(shell, &["-i"], IGNORE_HANG_UP);
        assert_ne!(pane.child_pid(), Some(job.process_id), "{shell}");

        let report = pane.shutdown().expect("an end");

        job.wait_for_end();
        assert!(report.stage >= Some(ShutdownStage::Terminate), "{shell}");
    }
}

#[test]
fn a_child_that_ignores_both_signals_is_killed() {
    let script = r#"trap '' HUP TERM; exec "$1" --deaf --connect "$2""#;
    let (mut pane, child) = start_script("sh", &[], script);
    assert_eq!(pane.child_pid(), Some(child.process_id));

    let report = pane.shutdown().expect("an end");

    child.wait_for_end();
    assert_eq!(report.stage, Some(ShutdownStage::Kill));
    let exit = report.exit.expect("an exit");
    assert_eq!((exit.code, exit.signal), (None, Some(9)));
}

#[test]
fn a_child_somebody_else_collected_is_lost() {
    let sleep = PaneCommand::new("sleep").with_arguments(["600"]);
    let mut pane = Pane::new(PaneSettings::default());
    wait_for("a child the pane did not collect first", || {
        pane.spawn(&sleep).expect("a child");
        kill_and_collect(pane.child_pid().expect("a child")).then_some(())
    });

    wait_for("the loss", || {
        (pane.status() == Some(PaneStatus::Lost)).then_some(())
    });

    assert_eq!(pane.child_pid(), None);
    assert!(matches!(pane.shutdown(), Err(PtyError::ChildLost)));
    pane.spawn(&sleep).expect("the next child");
}

/// `false` when the pane was faster.
fn kill_and_collect(process_id: u32) -> bool {
    use rustix::process::{Pid, Signal, WaitOptions, kill_process, waitpid};

    let child = i32::try_from(process_id)
        .ok()
        .and_then(Pid::from_raw)
        .expect("a process id");
    kill_process(child, Signal::KILL).expect("our own child");
    waitpid(Some(child), WaitOptions::empty()).is_ok()
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-pty`

Expected: FAIL to compile, with ``unresolved imports `avandar_tui_pty::Pane` ``.

- [ ] **Step 3: Write the pane**

The threads are made before the child, so a failure there leaves no child
without them. The README's examples are compiled with the doc tests.

Create `crates/avandar-tui-pty/src/pane/settings.rs`:

```rust
//! How a pane is made.

use std::time::Duration;

use ratatui::layout::Size;

use crate::{PaneColors, ShutdownSettings};

/// How a pane is made. Change the fields of a default value.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaneSettings {
    /// The first size, in cells. Default: 80 by 24.
    pub size: Size,
    /// Rows kept above the screen. Default: 10,000.
    pub scrollback_rows: usize,
    /// The colors a child is told about when it asks. Default: none.
    pub colors: PaneColors,
    /// How long after its start a child may still ask for bracketed paste
    /// before a paste is typed without it. Default: 5 s.
    pub bracketed_paste_wait: Duration,
    /// How a child is ended.
    pub shutdown: ShutdownSettings,
}

impl Default for PaneSettings {
    fn default() -> Self {
        Self {
            size: Size::new(80, 24),
            scrollback_rows: 10_000,
            colors: PaneColors::default(),
            bracketed_paste_wait: Duration::from_secs(5),
            shutdown: ShutdownSettings::default(),
        }
    }
}
```

Create `crates/avandar-tui-pty/src/pane/threads.rs`:

```rust
//! The three threads of a child.

use std::{
    io::{self, Read, Write},
    sync::{Arc, mpsc},
};

use super::{
    queue::WriteQueue,
    reader::read_output,
    shared::{SharedQueue, SharedScreen},
    writer::write_input,
};
use crate::shutdown::{ExitWaiter, OwnedChild, SystemProcesses};

/// What the threads work on.
pub struct ChildThreads {
    pub child: u64,
    pub screen: SharedScreen,
    pub queue: SharedQueue,
    pub owned: Arc<OwnedChild<SystemProcesses>>,
    pub reader: Box<dyn Read + Send>,
    pub writer: Box<dyn Write + Send>,
    pub exit_waiter: ExitWaiter,
}

struct ReaderWork {
    source: Box<dyn Read + Send>,
    child: u64,
    screen: SharedScreen,
    queue: SharedQueue,
}

struct WriterWork {
    target: Box<dyn Write + Send>,
    queue: SharedQueue,
}

struct ObserverWork {
    exit_waiter: ExitWaiter,
    owned: Arc<OwnedChild<SystemProcesses>>,
    queue: SharedQueue,
}

/// Three threads that exist before the child does. A thread that cannot be
/// started then fails before the child is, and leaves nothing running. Dropping
/// this ends them.
pub struct Threads {
    reader: mpsc::Sender<ReaderWork>,
    writer: mpsc::Sender<WriterWork>,
    observer: mpsc::Sender<ObserverWork>,
}

impl Threads {
    pub fn prepare() -> io::Result<Self> {
        Ok(Self {
            reader: start_waiting("pane-reader", |mut work: ReaderWork| {
                read_output(&mut work.source, work.child, &work.screen, &work.queue);
            })?,
            writer: start_waiting("pane-writer", |mut work: WriterWork| {
                write_input(&mut work.target, &work.queue);
            })?,
            observer: start_waiting("pane-observer", |work: ObserverWork| {
                let ObserverWork {
                    exit_waiter,
                    owned,
                    queue,
                } = work;
                owned.watch(|| exit_waiter.wait(), || queue.change(WriteQueue::close));
                queue.change(WriteQueue::end);
            })?,
        })
    }

    /// Gives each thread its work. The threads wait for it, so nothing here can
    /// fail.
    pub fn begin(self, threads: ChildThreads) {
        let _ = self.observer.send(ObserverWork {
            exit_waiter: threads.exit_waiter,
            owned: threads.owned,
            queue: threads.queue.clone(),
        });
        let _ = self.writer.send(WriterWork {
            target: threads.writer,
            queue: threads.queue.clone(),
        });
        let _ = self.reader.send(ReaderWork {
            source: threads.reader,
            child: threads.child,
            screen: threads.screen,
            queue: threads.queue,
        });
    }
}

fn start_waiting<T: Send + 'static>(
    name: &str,
    work: impl FnOnce(T) + Send + 'static,
) -> io::Result<mpsc::Sender<T>> {
    let (sender, receiver) = mpsc::channel();
    std::thread::Builder::new()
        .name(name.to_owned())
        .spawn(move || {
            if let Ok(value) = receiver.recv() {
                work(value);
            }
        })?;
    Ok(sender)
}
```

Create `crates/avandar-tui-pty/src/pane/view.rs`:

```rust
//! The screen of a pane: reading it, its size, and the place in its history.

use ratatui::{layout::Size, text::Text};

use super::Pane;
use crate::{PaneColors, PaneModes, PaneStatus, PtyError, screen::PaneScreen};

fn notify_resize(
    changed: bool,
    pending: &mut bool,
    notify: impl FnOnce() -> Result<(), PtyError>,
) -> Result<bool, PtyError> {
    if !changed && !*pending {
        return Ok(false);
    }
    *pending = true;
    notify()?;
    *pending = false;
    Ok(true)
}

impl Pane {
    /// Reads the screen. Output waits meanwhile, so copy what you need and
    /// return. Calling this pane from inside `read` can wait forever.
    pub fn with_screen<R>(&self, read: impl FnOnce(&dyn PaneScreen) -> R) -> R {
        read(&self.screen.lock().emulator.view())
    }

    /// The live screen as text, wherever the user has scrolled.
    #[must_use]
    pub fn live_text(&self) -> String {
        self.screen.lock().emulator.live_text()
    }

    /// What the child asked for. All `false` while no child runs.
    #[must_use]
    pub fn modes(&self) -> PaneModes {
        match self.status() {
            Some(PaneStatus::Running | PaneStatus::Unknown) => self.screen.lock().emulator.modes(),
            _ => PaneModes::default(),
        }
    }

    /// Grows each time output of the current child has reached the screen.
    /// Compare it with the value you saw last: to redraw, or to clear a
    /// selection. The app's own text does not count.
    #[must_use]
    pub fn output_count(&self) -> u64 {
        self.screen.lock().output_count
    }

    /// Writes the app's own text below what is there, on a fresh row, with
    /// its styles. Control characters are removed.
    pub fn write_to_screen(&mut self, text: &Text<'_>) {
        self.screen.lock().emulator.write_app_text(text);
    }

    /// Changes the colors a child is told about.
    pub fn set_colors(&mut self, colors: PaneColors) {
        self.screen.lock().colors = colors;
    }

    /// The size, in cells.
    #[must_use]
    pub fn size(&self) -> Size {
        self.screen.lock().emulator.size()
    }

    /// Changes the screen and tells the child. A failed notification
    /// stays pending for this child. An unchanged size without a pending
    /// notification returns `false`. Both dimensions are at least two.
    ///
    /// # Errors
    ///
    /// [`PtyError::Resize`] when the child could not be told.
    pub fn resize(&mut self, size: Size) -> Result<bool, PtyError> {
        let (changed, actual) = {
            let mut screen = self.screen.lock();
            let changed = screen.emulator.resize(size);
            (changed, screen.emulator.size())
        };
        let Some(current) = &mut self.current else {
            return Ok(changed);
        };
        // The reader must be able to take the screen during terminal I/O.
        notify_resize(changed, &mut current.resize_pending, || current.terminal.resize(actual))
    }

    /// Moves the view. Negative is toward the oldest row. Returns the rows
    /// moved, 0 on the alternate screen.
    pub fn scroll_by(&mut self, rows: i32) -> i32 {
        self.screen.lock().emulator.scroll_by(rows)
    }

    /// Moves the view to the oldest row kept.
    pub fn scroll_to_start(&mut self) {
        self.screen.lock().emulator.scroll_to_start();
    }

    /// Moves the view to the live screen.
    pub fn scroll_to_end(&mut self) {
        self.screen.lock().emulator.scroll_to_end();
    }

    /// The rows a page key moves: one less than the height, at least 1.
    #[must_use]
    pub fn page_rows(&self) -> u16 {
        self.size().height.saturating_sub(1).max(1)
    }
}
```

Create `crates/avandar-tui-pty/src/pane/input.rs`:

```rust
//! Writing to the child of a pane.

use std::time::Instant;

use crossterm::event::KeyEvent;

use super::{Pane, PaneWrite, PaneWriteRecord, WriteId, WriteResult, queue::WriteQueue};
use crate::{PtyError, key_to_bytes};

impl Pane {
    /// Queues writes that nobody waits for, as one sequence, and returns at
    /// once. Nothing written later lands between them. Does not move the view.
    ///
    /// # Errors
    ///
    /// [`PtyError::NotRunning`] when there is no child to write to. Nothing
    /// was queued.
    pub fn write(&mut self, writes: &[PaneWrite]) -> Result<(), PtyError> {
        self.push(|queue| queue.push_writes(None, writes.to_vec()))
    }

    /// Queues one sequence and names it, so its result can be told apart.
    ///
    /// # Errors
    ///
    /// Those of [`Pane::write`]. Then there is no result to wait for.
    pub fn write_tracked(&mut self, writes: &[PaneWrite]) -> Result<WriteId, PtyError> {
        let id = WriteId(self.num_tracked);
        self.push(|queue| queue.push_writes(Some(id), writes.to_vec()))?;
        self.num_tracked += 1;
        Ok(id)
    }

    /// Results since the last call, in the order they were queued. Those of
    /// earlier children are among them until they are taken.
    pub fn take_write_results(&mut self) -> Vec<WriteResult> {
        let mut results = std::mem::take(&mut self.earlier_results);
        if let Some(current) = &self.current {
            results.extend(current.queue.lock().take_results());
        }
        results
    }

    /// Writes a key as the child expects it now, and moves the view to the
    /// live screen. `false` for a key that has no bytes: see [`key_to_bytes`].
    ///
    /// # Errors
    ///
    /// Those of [`Pane::write`].
    pub fn write_key(&mut self, key: &KeyEvent) -> Result<bool, PtyError> {
        let Some(bytes) = key_to_bytes(key, self.modes()) else {
            return Ok(false);
        };
        self.write(&[PaneWrite::new(bytes)])?;
        self.scroll_to_end();
        Ok(true)
    }

    /// Queues a paste, and moves the view to the live screen.
    ///
    /// Its form is chosen when its turn comes. A child that asked for
    /// bracketed paste gets the text between markers. One that has not asked
    /// is waited for until [`Pane::bracketed_paste_deadline`], and then gets
    /// the text as if it were typed, each line break as Enter.
    ///
    /// # Errors
    ///
    /// Those of [`Pane::write`].
    pub fn write_paste(&mut self, text: &str) -> Result<(), PtyError> {
        self.push(|queue| queue.push_paste(text.to_owned()))?;
        self.scroll_to_end();
        Ok(())
    }

    /// Until when a paste waits for the child to ask for bracketed paste.
    /// `None` once it asked, once the wait is over, and without a child.
    #[must_use]
    pub fn bracketed_paste_deadline(&self, now: Instant) -> Option<Instant> {
        self.current.as_ref()?.queue.lock().paste_deadline(now)
    }

    /// The latest writes to this child, oldest first, at most 64. Query
    /// replies are not among them.
    #[must_use]
    pub fn recent_writes(&self) -> Vec<PaneWriteRecord> {
        self.current
            .as_ref()
            .map_or_else(Vec::new, |current| current.queue.lock().records())
    }

    fn push(&self, push: impl FnOnce(&mut WriteQueue) -> bool) -> Result<(), PtyError> {
        let is_queued = self
            .current
            .as_ref()
            .is_some_and(|current| current.queue.change(push));
        if is_queued {
            Ok(())
        } else {
            Err(PtyError::NotRunning)
        }
    }
}
```

In `crates/avandar-tui-pty/src/pane.rs`, replace:

```rust
mod command;
```

with:

```rust
mod command;
mod input;
```

In `crates/avandar-tui-pty/src/pane.rs`, replace:

```rust
mod shared;
mod terminal;
```

with:

```rust
mod settings;
mod shared;
mod terminal;
mod threads;
mod view;
```

In `crates/avandar-tui-pty/src/pane.rs`, replace:

```rust
pub use command::PaneCommand;
pub use terminal::Terminal;
pub use writes::{PaneWrite, PaneWriteRecord, WriteId, WriteOutcome, WriteResult};
```

with:

```rust
use std::{fmt, sync::Arc, time::Instant};

pub use command::PaneCommand;
pub use settings::PaneSettings;
pub use terminal::Terminal;
pub use writes::{PaneWrite, PaneWriteRecord, WriteId, WriteOutcome, WriteResult};

use child::StartedChild;
use launch::Launch;
use queue::WriteQueue;
use shared::{ScreenState, SharedQueue, SharedScreen};
use threads::{ChildThreads, Threads};

use crate::{
    PaneStatus, PtyError, ShutdownReport,
    screen::{PaneScreen as _, emulator::Emulator},
    shutdown::{OwnedChild, SystemProcesses},
};

/// One child program, its screen, and what the user scrolled to.
///
/// A pane exists before its first child and after its last one, with the same
/// screen throughout. `Pane` is `Send`.
///
/// Each child has three threads: one reads its output, one writes to it, and
/// one waits for its end. Dropping the pane ends the child: see
/// [`Pane::shutdown`] for a way to be sure of it.
pub struct Pane {
    settings: PaneSettings,
    screen: SharedScreen,
    current: Option<CurrentChild>,
    num_children: u64,
    num_tracked: u64,
    /// Of the children before the current one, until they are taken.
    earlier_results: Vec<WriteResult>,
    earlier_errors: Vec<PtyError>,
}

/// The latest child, running or not.
struct CurrentChild {
    resize_pending: bool,
    process_id: u32,
    owned: Arc<OwnedChild<SystemProcesses>>,
    queue: SharedQueue,
    terminal: Terminal,
}

/// Shows the status, the size and the counts. Never text, arguments or values.
impl fmt::Debug for Pane {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let num_waiting = self
            .current
            .as_ref()
            .map_or(0, |current| current.queue.lock().num_waiting());
        let screen = self.screen.lock();
        let rows_above_end = screen.emulator.view().rows_above_end();
        formatter
            .debug_struct("Pane")
            .field("status", &self.status())
            .field("size", &screen.emulator.size())
            .field("rows_above_end", &rows_above_end)
            .field("output_count", &screen.output_count)
            .field("num_waiting", &num_waiting)
            .finish_non_exhaustive()
    }
}

impl Pane {
    /// A pane with an empty screen and no child. Starts no thread.
    #[must_use]
    pub fn new(settings: PaneSettings) -> Self {
        let screen = SharedScreen::new(ScreenState {
            emulator: Emulator::new(settings.size, settings.scrollback_rows),
            colors: settings.colors,
            latest_child: None,
            output_count: 0,
        });
        Self {
            settings,
            screen,
            current: None,
            num_children: 0,
            num_tracked: 0,
            earlier_results: Vec::new(),
            earlier_errors: Vec::new(),
        }
    }

    /// Starts `command` in this pane's screen and returns as soon as it runs.
    ///
    /// After an earlier child, the new one continues below its output, with
    /// the modes that child had set turned off. Late output of the earlier
    /// child is dropped. The view moves to the live screen.
    ///
    /// # Errors
    ///
    /// No program is left running, and the screen is unchanged, on any of
    /// these:
    ///
    /// - [`PtyError::StillRunning`] while an earlier child, or anything it left
    ///   on its terminal, is alive, and [`PtyError::CleanupUncertain`] while
    ///   the system does not say. Call [`Pane::shutdown`] first. After a lost
    ///   child there is nothing to wait for, and the new one starts.
    /// - [`PtyError::MissingDirectory`] and [`PtyError::ProgramNotFound`].
    /// - [`PtyError::Unsupported`] for what this platform cannot start.
    /// - [`PtyError::OpenTerminal`], [`PtyError::Spawn`] and
    ///   [`PtyError::Contain`].
    pub fn spawn(&mut self, command: &PaneCommand) -> Result<(), PtyError> {
        if let Some(current) = &self.current {
            match current.owned.look_twice().to_error() {
                None | Some(PtyError::ChildLost) => {}
                Some(error) => return Err(error),
            }
        }
        let launch = Launch::resolve(command)?;
        let threads = Threads::prepare().map_err(|source| PtyError::Spawn {
            source: Some(source),
        })?;
        let size = self.screen.lock().emulator.size();
        let started = child::start(&launch, size)?;
        self.replace_child(started, threads);
        Ok(())
    }

    /// Nothing in here can fail, because the child runs already.
    fn replace_child(&mut self, started: StartedChild, threads: Threads) {
        self.keep_what_nobody_took();
        self.num_children += 1;
        let child = self.num_children;
        let queue = SharedQueue::new(WriteQueue::new(
            Instant::now(),
            self.settings.bracketed_paste_wait,
        ));
        let owned = Arc::new(OwnedChild::new(started.processes));
        let mut screen = self.screen.lock();
        screen.emulator.start_child();
        screen.latest_child = Some(child);
        drop(screen);
        threads.begin(ChildThreads {
            child,
            screen: self.screen.clone(),
            queue: queue.clone(),
            owned: Arc::clone(&owned),
            reader: started.reader,
            writer: started.writer,
            exit_waiter: started.exit_waiter,
        });
        self.current = Some(CurrentChild {
            resize_pending: false,
            process_id: started.process_id,
            owned,
            queue,
            terminal: started.terminal,
        });
    }
}

impl Pane {
    /// What is known about the latest child. `None` before the first one.
    ///
    /// The child's last output may reach the screen a moment after this says
    /// that it ended.
    #[must_use]
    pub fn status(&self) -> Option<PaneStatus> {
        self.current.as_ref().map(|current| current.owned.status())
    }

    /// The latest child's process id, for as long as the pane owns it.
    #[must_use]
    pub fn child_pid(&self) -> Option<u32> {
        self.current
            .as_ref()
            .filter(|current| current.owned.is_owned())
            .map(|current| current.process_id)
    }

    /// The oldest failure a background thread met and nobody has taken yet.
    /// At most one of each kind is kept per child.
    pub fn take_error(&mut self) -> Option<PtyError> {
        if !self.earlier_errors.is_empty() {
            return Some(self.earlier_errors.remove(0));
        }
        self.current.as_ref()?.queue.lock().take_error()
    }

    /// Ends the child and everything it left on its terminal, in stages, and
    /// confirms it. Blocks for at most the budget in [`ShutdownSettings`] and
    /// 100 ms. `Ok` at once when there is nothing to end.
    ///
    /// On macOS and Linux a process that started a session of its own has left
    /// the pane on purpose. It is not counted and not ended.
    ///
    /// # Errors
    ///
    /// - [`PtyError::StillRunning`] when a process is still alive after the
    ///   last stage. The pane still owns the child: call this again.
    /// - [`PtyError::CleanupUncertain`] when the system gave no clear answer.
    ///   The same holds.
    /// - [`PtyError::ChildLost`] when something else collected the child.
    ///   Calling again changes nothing.
    ///
    /// [`ShutdownSettings`]: crate::ShutdownSettings
    pub fn shutdown(&mut self) -> Result<ShutdownReport, PtyError> {
        let Some(current) = &self.current else {
            return Ok(ShutdownReport {
                exit: None,
                stage: None,
            });
        };
        current.queue.change(WriteQueue::settle_all);
        current.owned.shut_down(self.settings.shutdown)
    }

    /// Ends the pane as a drop does, for a caller that still wants to know
    /// what became of its writes. Says nothing about processes: for that, call
    /// [`Pane::shutdown`] first.
    #[must_use]
    pub fn close(mut self) -> Vec<WriteResult> {
        self.let_go();
        std::mem::take(&mut self.earlier_results)
    }

    /// Bounded: what cannot be confirmed in time is left to the observer, which
    /// goes on without the pane.
    fn let_go(&mut self) {
        let Some(current) = &self.current else {
            return;
        };
        current.queue.change(WriteQueue::close);
        self.screen.lock().latest_child = None;
        current.owned.let_go();
        self.keep_what_nobody_took();
        self.current = None;
    }

    fn keep_what_nobody_took(&mut self) {
        if let Some(current) = &self.current {
            let mut queue = current.queue.lock();
            self.earlier_results.extend(queue.take_results());
            self.earlier_errors.extend(queue.take_errors());
        }
    }
}

impl Drop for Pane {
    fn drop(&mut self) {
        self.let_go();
    }
}
```

In `crates/avandar-tui-pty/src/screen.rs`, replace:

```rust
mod app_text;
```

with:

```rust
mod app_text;
#[cfg_attr(not(test), expect(dead_code, reason = "the view uses it"))]
```

In `crates/avandar-tui-pty/src/shutdown.rs`, delete:

```rust
#[cfg_attr(not(test), expect(unused_imports, reason = "a pane uses it"))]
```

In `crates/avandar-tui-pty/src/lib.rs`, replace:

```rust
//! The parts here need no child. They are the bytes a child gets, the variables
//! it starts with, its screen, and what follows when it ends.
//!
//! Built on `vt100`, which turns output into a screen. The crate cannot start a
//! child yet.
```

with:

```rust
//! A [`Pane`] is one child on a terminal of its own. The app starts it, sends it
//! input, and reads its screen whenever it draws. Nothing here draws by itself,
//! and only the end of a child is waited for: up to its budget in
//! [`Pane::shutdown`], and a moment when a pane is dropped or used again.
//!
//! ```no_run
//! use avandar_tui_pty::{Pane, PaneCommand, PaneSettings};
//!
//! # fn main() -> Result<(), avandar_tui_pty::PtyError> {
//! let mut pane = Pane::new(PaneSettings::default());
//! pane.spawn(&PaneCommand::new("htop"))?;
//! pane.write_paste("text a user pasted")?;
//! let rows = pane.with_screen(|screen| screen.text());
//! pane.shutdown()?;
//! # drop(rows);
//! # Ok(())
//! # }
//! ```
//!
//! Built on `vt100`, which turns output into a screen.
```

In `crates/avandar-tui-pty/src/lib.rs`, replace:

```rust
//! | Send a key to a child | [`key_to_bytes`] |
//! | Send a paste to a child | [`paste_to_bytes`] |
```

with:

```rust
//! | Run a child in a pane | [`Pane`], [`PaneCommand`], [`PaneSettings`] |
//! | Send writes with waits between them, and learn what became of them | [`Pane::write_tracked`] |
//! | End a child and all it started, and know it | [`Pane::shutdown`] |
//! | Know the bytes of a key or a paste without a pane | [`key_to_bytes`], [`paste_to_bytes`] |
```

In `crates/avandar-tui-pty/src/lib.rs`, replace:

```rust
mod lookup;
#[cfg_attr(not(test), expect(dead_code, reason = "a pane uses it"))]
```

with:

```rust
mod lookup;
```

In `crates/avandar-tui-pty/src/lib.rs`, replace:

```rust
#[cfg_attr(not(test), expect(dead_code, reason = "a pane uses it"))]
mod screen;
#[cfg_attr(not(test), expect(dead_code, reason = "a pane uses it"))]
```

with:

```rust
mod screen;
```

In `crates/avandar-tui-pty/src/lib.rs`, replace:

```rust
pub use pane::{PaneCommand, PaneWrite, PaneWriteRecord, WriteId, WriteOutcome, WriteResult};
```

with:

```rust
pub use pane::{
    Pane, PaneCommand, PaneSettings, PaneWrite, PaneWriteRecord, WriteId, WriteOutcome, WriteResult,
};
```

In `crates/avandar-tui-pty/README.md`, replace:

```markdown
The crate is built on [`vt100`](https://crates.io/crates/vt100), which turns
output into a screen. What it adds is everything around that: the bytes for a
key and a paste, the child's environment, and the decision what to do about a
child that ended. If you only want to read recorded terminal output, use
`vt100` directly.

It is not published yet. It cannot start a child so far.
```

with:

````markdown
The crate is built on [`portable-pty`](https://crates.io/crates/portable-pty),
which opens the terminal, and [`vt100`](https://crates.io/crates/vt100), which
turns output into a screen. What it adds is everything around those two: input
that keeps its order, answers to a child's questions, the child's environment,
and an end that leaves no process behind. If you only want to read recorded
terminal output, use `vt100` directly.

It is not published yet.

```rust,no_run
use std::time::Duration;

use avandar_tui_pty::{Pane, PaneCommand, PaneSettings, PaneStatus};
use crossterm::event::{self, Event};
use ratatui::layout::Size;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut pane = Pane::new(PaneSettings::default());
    pane.spawn(&PaneCommand::new("htop"))?;
    while pane.status() == Some(PaneStatus::Running) {
        // Your app draws the rows in the place it has for them.
        let rows = pane.with_screen(|screen| screen.text());
        println!("{rows}");
        if !event::poll(Duration::from_millis(20))? {
            continue;
        }
        match event::read()? {
            Event::Key(key) => {
                pane.write_key(&key)?;
            }
            Event::Paste(text) => pane.write_paste(&text)?,
            Event::Resize(columns, rows) => {
                pane.resize(Size::new(columns, rows))?;
            }
            _ => {}
        }
    }
    // Ends the child and everything it started, and says whether that worked.
    pane.shutdown()?;
    Ok(())
}
```
````

In `crates/avandar-tui-pty/README.md`, replace:

```markdown
| Send a key to a child | `key_to_bytes` |
| Send a paste to a child | `paste_to_bytes` |
```

with:

```markdown
| Run a child in a pane | `Pane`, `PaneCommand`, `PaneSettings` |
| Send writes with waits between them, and learn what became of them | `Pane::write_tracked` |
| End a child and all it started, and know it | `Pane::shutdown` |
| Know the bytes of a key or a paste without a pane | `key_to_bytes`, `paste_to_bytes` |
```

In `crates/avandar-tui-pty/README.md`, replace:

```markdown
| Decide what follows when a child ends | `PaneSupervisor` |
```

with:

```markdown
| Decide what follows when a child ends | `PaneSupervisor` |

The parts work without a child too:
```

In `crates/avandar-tui-pty/src/lib.rs`, replace:

```rust
//! `Debug`, `Display` and errors never show a program, an argument, a
//! variable, typed text or what is on a screen. [`PaneSupervisor`] and
//! [`PaneEnding::RelaunchFresh`] show the app's own `Id` in `Debug`.
```

with:

```rust
//! `Debug`, `Display` and errors never show a program, an argument, a
//! variable, typed text or what is on a screen. [`PaneSupervisor`] and
//! [`PaneEnding::RelaunchFresh`] show the app's own `Id` in `Debug`.
//!
//! On Windows, `portable-pty` writes the command line to the `log` crate when a
//! program cannot be started. This crate cannot take that back: an app with a
//! logger turns the target `portable_pty` off.
```

In `crates/avandar-tui-pty/README.md`, replace:

```markdown
`Debug` output and errors never show programs, arguments, variables, typed text
or what is on a screen.
```

with:

```markdown
`Debug` output and errors never show programs, arguments, variables, typed text
or what is on a screen.

On Windows, `portable-pty` writes the command line to the `log` crate when a
program cannot be started. If your app has a logger, turn the target
`portable_pty` off.
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-pty`

Require all unit and doc tests including the encoding examples and
the resize retry. Expect at least 8 in `input`, 10 in `lifecycle`, 2 in
`shutdown` and on Unix at least 3 in `unix` plus the shell case.
Save the passing names for Task 10. On Windows `unix` has none.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-pty
git commit -m "feat(pty): run a child in a pane"
```

### Task 9: `pane_lab` and its scenarios

**P6 acceptance in addition to the size records below.** In the X and T
paths of `runResize`, I's `run_resize` and the W run of the resize case,
start `echo_input --print` with numbered short rows ending at a distinct
cursor marker. Print more rows than the initial screen holds. Wait for the
marker on the live screen before reducing the height. Keep each row shorter
than both widths and end the marker without a newline. Add a lab command
to copy the live rows, cursor and main history tail into the test report
using `with_screen`, `scroll_by` and `scroll_to_end` in separate calls.
Collect once before and once after the child confirms the final size.
Keep this test data out of ordinary lab output.

Check that the cursor row remains visible and the rows pushed off the top
appear in order at the end of history, once each. Compare the fine-grained
size records separately, allowing intermediate sizes during the iTerm2 drag.
On Windows save the actual console output after resizing and distinguish
its redraw from history. Use the same fixture in the scenario unit tests.
The size-only examples below need these assertions before P6 passes.

**Files:**

- Create: `crates/avandar-tui-pty/examples/pane_lab.rs`, `crates/avandar-tui-pty/examples/pane_lab/app.rs`, `crates/avandar-tui-pty/examples/pane_lab/args.rs`, `crates/avandar-tui-pty/examples/pane_lab/draw.rs`, `crates/avandar-tui-pty/examples/pane_lab/patience.rs`, `crates/avandar-tui-pty/examples/pane_lab/records.rs`, `rig/xterm/src/labs/pane_lab.mjs`, `rig/xterm/src/labs/pane_lab/expected.mjs`, `rig/xterm/src/labs/pane_lab/session.mjs`, `rig/xterm/src/labs/pane_lab/input.mjs`, `rig/xterm/src/labs/pane_lab/writes.mjs`, `rig/xterm/src/labs/pane_lab/life.mjs`, `rig/xterm/src/labs/pane_lab/scripts.mjs`, `rig/xterm/src/labs/support/connections.mjs`, `rig/xterm/src/labs/support/resizable_session.mjs`, `rig/xterm/test/unit/connections.test.mjs`, `rig/orca/labs/pane_lab.mjs`, `rig/orca/labs/pane_lab/scenarios.mjs`, `rig/orca/test/pane_lab.test.mjs`, `rig/iterm2/driver/labs/pane_lab.py`, `rig/iterm2/driver/labs/support/guest_connections.py`, `rig/iterm2/tests/test_pane_lab_unit.py`
- Change: `crates/avandar-tui-pty/Cargo.toml`

- [ ] **Step 1: Write the failing tests of the scenarios**

A scenario that cannot fail proves nothing. These tests give each check a
process that lives on, a wrong byte or a missing record, and expect it to say so.

Create `rig/xterm/test/unit/connections.test.mjs`:

```js
import assert from 'node:assert/strict';
import net from 'node:net';
import test from 'node:test';

import { withConnections } from '../../src/labs/support/connections.mjs';

async function connect(address, greeting) {
  const [host, port] = address.split(':');
  const socket = net.connect(Number(port), host);
  await new Promise((resolve, reject) => { socket.once('connect', resolve).once('error', reject); });
  for (const piece of greeting) socket.write(piece);
  return socket;
}

test('a process is known by its role from its first line to its end', async () => {
  await withConnections(20_000, async (family) => {
    const child = await connect(family.address, ['chi', 'ld 12\n']);
    await family.waitForStart('child');
    const grandchild = await connect(family.address, ['grandchild 13\n']);
    await family.waitForStart('grandchild');
    grandchild.destroy();
    await family.waitForEnd('grandchild');
    assert.equal(family.isAlive('child'), true);
    child.destroy();
    await family.waitForEnd('child');
    assert.equal(family.isAlive('child'), false);
  });
});

test('a process that never starts or never ends fails with its role', async () => {
  await withConnections(50, async (family) => {
    await assert.rejects(family.waitForStart('child'), /the start of the child/);
  });
  // Long enough for a busy machine to see the start.
  await withConnections(2000, async (family) => {
    await connect(family.address, ['child 12\n']);
    await family.waitForStart('child');
    await assert.rejects(family.waitForEnd('child'), /the end of the child/);
  });
});

test('leaving closes the connections, so nothing outlives a failed scenario', async () => {
  let isClosed = null;
  await assert.rejects(withConnections(20_000, async (family) => {
    const child = await connect(family.address, ['child 12\n']);
    isClosed = new Promise((resolve) => { child.once('close', () => resolve(true)); });
    child.resume();
    await family.waitForStart('child');
    throw new Error('a failed scenario');
  }), /a failed scenario/);
  assert.equal(await isClosed, true);
});
```

Create `rig/orca/test/pane_lab.test.mjs`:

```js
import assert from 'node:assert/strict';
import { appendFileSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import net from 'node:net';
import { tmpdir } from 'node:os';
import path from 'node:path';
import test from 'node:test';

import { readCommandPaths } from './command_paths.mjs';

import lab from '../labs/pane_lab.mjs';

const toHex = (text) => Buffer.from(text).toString('hex');

/** A terminal that behaves like the laboratory, with one difference a test may ask for. */
function createFakeDriver({ writeAtMs = 1000, exitCode = 0, hasLostMarks = false, shouldKeepGrandchild = false } = {}) {
  let paths = null;
  let connections = [];
  let isAskingForMarks = false;
  const record = (value, suffix = '') => appendFileSync(`${paths.logPath}${suffix}`, `${JSON.stringify(value)}\n`);
  const connect = (address, role) => {
    const socket = net.connect(Number(address.split(':')[1]), '127.0.0.1', () => socket.write(`${role} 1\n`));
    socket.on('error', () => {});
    return socket;
  };
  const end = (status) => {
    connections.slice(0, shouldKeepGrandchild ? 1 : 2).forEach((socket) => socket.end());
    record({ kind: 'shutdown' });
    writeFileSync(paths.exitPath, String(status));
  };
  return {
    async create(command) {
      isAskingForMarks = command.includes('bracketed-paste');
      const address = command.match(/'--connect' '([^']+)'/)?.[1];
      paths = readCommandPaths(command);
      connections = address ? [connect(address, 'child'), connect(address, 'grandchild')] : [];
      record({ kind: 'start', at_ms: 0 });
      record({ kind: 'modes', is_bracketed_paste: isAskingForMarks });
      record({ kind: 'ready' });
      record({ kind: 'ready' }, '.child-1');
      writeFileSync(`${paths.logPath}.ready`, 'ready');
      return 'term_test';
    },
    async send(handle, text) {
      if (text === '\x1dq') return end(exitCode);
      if (text === '\x1d!') return end(101);
      const isPlain = text.startsWith('\x1b[200~') && (hasLostMarks || !isAskingForMarks);
      const childText = isPlain ? text.slice(6, -6) : text;
      record({ kind: 'input', hex: toHex(text) });
      record({ kind: 'write', at_ms: writeAtMs });
      return record({ kind: 'read', hex: toHex(childText) }, '.child-1');
    },
    async waitExit() {},
    async close() { connections.forEach((socket) => socket.destroy()); },
  };
}

/** Long enough for a busy machine to get to the condition that is never met. */
const FAILING_TIMEOUT_MS = 2000;

function run(scenarioName, behavior, timeoutMs = 20_000) {
  const runtime = {
    program: 'pane_lab', binaryPath: '/bin/pane_lab', programArgs: [], tmuxMode: null, timeoutMs,
    // A terminal of its own for each session.
    get driver() { return createFakeDriver(behavior); },
  };
  return lab.scenarios[scenarioName].run(runtime);
}

// A failed run keeps its log, so each test has a temporary directory of its own.
const outerRoot = process.env.TMPDIR;
test.beforeEach(() => { process.env.TMPDIR = mkdtempSync(path.join(outerRoot ?? tmpdir(), 'orca-pane-test-')); });
test.afterEach(() => {
  rmSync(process.env.TMPDIR, { recursive: true, force: true });
  if (outerRoot === undefined) delete process.env.TMPDIR; else process.env.TMPDIR = outerRoot;
});

test('keys and pastes pass when the child gets what the table says', async () => {
  await run('p1');
  await run('p3');
  assert.equal((await run('p4')).waitedMs, 1000);
});

test('a paste without its marks, or too early, fails', async () => {
  await assert.rejects(run('p3', { hasLostMarks: true }, FAILING_TIMEOUT_MS), /bytes 1b5b/);
  await assert.rejects(run('p4', { writeAtMs: 300 }), /300ms after the start/);
});

test('both processes must end after quitting and after a panic', async () => {
  await run('p10');
  await assert.rejects(run('p10', { shouldKeepGrandchild: true }, FAILING_TIMEOUT_MS), /the end of the grandchild/);
  await assert.rejects(run('p10', { exitCode: 1 }), /exit status/);
});
```

Use the runner's `readCommandPaths` for both files. After the fixture
passes, run `node --test "rig/orca/test/*.test.mjs"`. Require the whole
suite to pass and check that this fake has no direct or computed matcher
for the log or exit path. Keep the runner's quoted-directory test.

Create `rig/iterm2/tests/test_pane_lab_unit.py`:

```python
"""The pane laboratory's checks, and the listener that sees processes end."""

from __future__ import annotations

import json
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from driver.cli_args import DriverRuntimeError  # noqa: E402
from driver.labs import pane_lab  # noqa: E402
from driver.labs.support.guest_connections import open_guest_connections  # noqa: E402
from driver.tart_vm import GUEST_SHARED_ROOT  # noqa: E402


class _LocalGuest:
    """Runs what the guest would run here, on the same shared directory."""

    def __init__(self, shared_dir: Path) -> None:
        self.shared_dir = shared_dir

    def exec_guest(self, shell_command: str) -> None:
        command = shell_command.replace(GUEST_SHARED_ROOT, str(self.shared_dir))
        subprocess.run(["/bin/sh", "-c", command], check=True, timeout=10)


class GuestConnectionsTests(unittest.TestCase):
    def test_the_listener_reports_each_process_by_its_role(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            guest = _LocalGuest(Path(directory))
            with open_guest_connections(guest, "sample", 10.0) as connections:
                host, port = connections.address.split(":")
                with socket.create_connection((host, int(port))) as child:
                    child.sendall(b"child 12\n")
                    connections.wait_for_start("child")
                    with socket.create_connection((host, int(port))) as grandchild:
                        grandchild.sendall(b"grandchild 13\n")
                        connections.wait_for_start("grandchild")
                    connections.wait_for_end("grandchild")
                    connections._timeout_seconds = 0.05
                    with self.assertRaises(DriverRuntimeError):
                        connections.wait_for_end("child")
                connections._timeout_seconds = 10.0
                connections.wait_for_end("child")
            self.assertEqual([path.name for path in Path(directory).iterdir()], ["_connections.py"])


class PaneLabTests(unittest.TestCase):
    def setUp(self) -> None:
        temporary_directory = tempfile.TemporaryDirectory()
        self.addCleanup(temporary_directory.cleanup)
        self.log_path = Path(temporary_directory.name) / "p1_01.jsonl"
        self.context = mock.Mock(timeout_seconds=0.3)
        self.lab = pane_lab.PaneLabSession(
            self.context, mock.Mock(host_log_path=self.log_path), mock.Mock()
        )

    def _write_keys(self, child_bytes: dict[bytes, bytes]) -> None:
        """Lets the laboratory log each key, and its child what `child_bytes` makes of it."""
        bytes_by_tokens = {tuple(tokens): key_bytes for tokens, key_bytes in pane_lab.KEYS}

        def _press(tokens: list[str]) -> None:
            key_bytes = bytes_by_tokens[tuple(tokens)]
            for path, kind, received in (
                (self.log_path, "input", key_bytes),
                (Path(f"{self.log_path}.child-1"), "read", child_bytes.get(key_bytes, key_bytes)),
            ):
                with path.open("a", encoding="utf-8") as log:
                    log.write(json.dumps({"kind": kind, "hex": received.hex()}) + "\n")

        self.context.vnc.run_tokens.side_effect = _press

    def test_every_key_must_reach_the_child_as_the_bytes_of_the_table(self) -> None:
        self._write_keys({})
        pane_lab._send_keys(self.lab, pane_lab.KEYS)
        self.assertEqual(self.context.vnc.run_tokens.call_count, len(pane_lab.KEYS))

    def test_a_child_that_gets_other_bytes_fails_the_scenario(self) -> None:
        self._write_keys({b"\x1b[H": b"\x1b[1~"})
        with self.assertRaises(DriverRuntimeError):
            pane_lab._send_keys(self.lab, pane_lab.KEYS)

    def test_a_paste_that_did_not_wait_fails(self) -> None:
        start = {"kind": "start", "at_ms": 5}
        in_time = {"kind": "write", "at_ms": pane_lab.PASTE_WAIT_MS + 5}
        too_early = {"kind": "write", "at_ms": 300}
        self.assertEqual(pane_lab.check_paste_wait([start, in_time]), pane_lab.PASTE_WAIT_MS)
        for records in ([start, too_early], [start]):
            with self.assertRaises(DriverRuntimeError):
                pane_lab.check_paste_wait(records)


if __name__ == "__main__":
    unittest.main()
```

- [ ] **Step 2: Run them**

Run:

```sh
node --test rig/xterm/test/unit/connections.test.mjs
node --test rig/orca/test/pane_lab.test.mjs
python3 -m unittest discover -s rig/iterm2/tests -p 'test_pane_lab_unit.py'
```

Expected: FAIL, the first two with `ERR_MODULE_NOT_FOUND` and the last one with
`cannot import name 'pane_lab'`.

- [ ] **Step 3: Write the lab and its three descriptions**

- The lab logs the bytes it was asked to send and the child logs the bytes it
  got. A scenario compares both with the table.
- The paste wait runs from the child's start. P4 gives it 1000 ms, and 10 s in
  iTerm2, where a key takes seconds to arrive, and measures from the `start`
  record.
- Every process holds a connection to the scenario, which sees each one end.
- P6 changes the size of the terminal itself: `node-pty`'s size, tmux's window,
  and the corner of iTerm2's window.

In `crates/avandar-tui-pty/Cargo.toml`, replace:

```toml
[dev-dependencies]
```

with:

```toml
[dev-dependencies]
avandar-tui-term.workspace = true
ratatui = { workspace = true, features = ["crossterm"] }
```

Create `crates/avandar-tui-pty/examples/pane_lab.rs`:

```rust
//! One pane and a status line, for a person and for the test rigs.

#[path = "pane_lab/app.rs"]
mod app;
#[path = "pane_lab/args.rs"]
mod args;
#[path = "pane_lab/draw.rs"]
mod draw;
/// The default child, in the same program, so that one build has both.
#[path = "echo_input/program.rs"]
mod echo_input;
#[path = "pane_lab/patience.rs"]
mod patience;
#[path = "pane_lab/records.rs"]
mod records;

use std::{env, error::Error, ffi::OsString, process::ExitCode, time::Duration};

use app::{App, Flow};
use args::{Args, Command};
use avandar_tui_term::{
    guard::{TerminalGuard, TerminalSettings},
    input::InputReader,
    panic::install_panic_hook,
    screen::{ScreenChoice, TerminalOutput},
};
use echo_input::json_log::JsonLog;
use ratatui::{Terminal, backend::CrosstermBackend, layout::Size};

/// How long the lab waits for a key before it looks at the pane again.
const INPUT_WAIT: Duration = Duration::from_millis(10);

fn main() -> ExitCode {
    let arguments: Vec<OsString> = env::args_os().skip(1).collect();
    if let Some(arguments) = find_child_arguments(&arguments) {
        return echo_input::start(arguments.iter().cloned());
    }
    let result = match args::parse_args(arguments.into_iter()) {
        Ok(Command::Help) => {
            print!("{}", args::HELP);
            Ok(())
        }
        Ok(Command::Run(args)) => run(args),
        Err(message) => Err(message.into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("pane_lab: {error}\nRun pane_lab --help.");
            ExitCode::FAILURE
        }
    }
}

/// The options of `echo_input`, when this process was started to be one. The
/// second process of an `echo_input` gets only its own option.
fn find_child_arguments(arguments: &[OsString]) -> Option<&[OsString]> {
    let first = arguments.first()?;
    if first == args::CHILD_NAME {
        arguments.get(1..)
    } else {
        (first == echo_input::GRANDCHILD_OPTION).then_some(arguments)
    }
}

fn run(args: Args) -> Result<(), Box<dyn Error>> {
    let log = JsonLog::create(Some(&args.log_path))?;
    install_panic_hook();
    let settings = TerminalSettings::full_screen();
    let mut guard = TerminalGuard::enter(ScreenChoice::Stdout, &settings)?;
    let output = TerminalOutput::open(ScreenChoice::Stdout)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(output))?;
    terminal.clear()?;
    let size = terminal.size()?;
    let mut app = App::new(args, log, draw::find_pane_size(size));
    app.start_child()?;
    let mut input = InputReader::new();
    loop {
        if app.take_news()? {
            terminal.draw(|frame| draw::draw(frame, &app))?;
        }
        if app.note_ready()? {
            continue;
        }
        if let Some(event) = input.next_event(INPUT_WAIT)?
            && app.handle_event(event)? == Flow::Exit
        {
            break;
        }
    }
    drop(app);
    guard.restore()?;
    Ok(())
}

/// The part of the screen a pane gets.
const fn without_status_line(size: Size) -> Size {
    Size::new(size.width, size.height.saturating_sub(1))
}
```

Create `crates/avandar-tui-pty/examples/pane_lab/patience.rs`:

```rust
//! What a busy machine needs: more time, and another try. A scenario then fails
//! for the lab, and never for a slow machine.

use std::time::{Duration, Instant};

use avandar_tui_pty::{Pane, PaneCommand, PtyError};

/// No machine needs as long. An app has less patience: see the defaults of
/// `ShutdownSettings`.
pub const TIME_LIMIT: Duration = Duration::from_secs(30);

/// Starts `command`. Tries again while the pane only says that the machine was
/// too slow: to start a child on Windows, or to see what the last one left.
pub fn spawn(pane: &mut Pane, command: &PaneCommand) -> Result<(), PtyError> {
    let deadline = Instant::now() + TIME_LIMIT;
    loop {
        let result = pane.spawn(command);
        let is_too_slow = matches!(
            result,
            Err(PtyError::Contain { source: None } | PtyError::CleanupUncertain)
        );
        if !is_too_slow || Instant::now() > deadline {
            return result;
        }
    }
}
```

Create `crates/avandar-tui-pty/examples/pane_lab/app.rs`:

```rust
//! The lab's state, its commands, and what it has logged so far.

use std::{
    io,
    path::PathBuf,
    time::{Duration, Instant},
};

use avandar_tui_pty::{
    Pane, PaneCommand, PaneEnvironment, PaneModes, PaneSettings, PaneStatus, PaneWrite,
    key_to_bytes,
};
use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    layout::Size,
    style::{Color, Stylize as _},
    text::Text,
};
use serde_json::{Value, json};

use super::{
    args::{Args, CHILD_NAME, Child},
    echo_input::json_log::{JsonLog, bytes_to_hex},
    records, without_status_line,
};

/// Whether the lab goes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    Continue,
    Exit,
}

/// One pane and everything around it.
pub struct App {
    pub pane: Pane,
    /// Whether the next key is a command.
    pub is_command_next: bool,
    args: Args,
    log: JsonLog,
    started_at: Instant,
    num_children: usize,
    is_ready: bool,
    seen: Seen,
}

/// What was logged or drawn last, to find out what is new.
#[derive(Default)]
struct Seen {
    status: Option<PaneStatus>,
    modes: PaneModes,
    output_count: u64,
    last_write_at: Option<Instant>,
    is_drawn: bool,
}

impl App {
    /// The lab with an empty pane of `size`.
    pub fn new(args: Args, log: JsonLog, size: Size) -> Self {
        Self {
            pane: create_pane(&args, size),
            is_command_next: false,
            args,
            log,
            started_at: Instant::now(),
            num_children: 0,
            is_ready: false,
            seen: Seen::default(),
        }
    }

    /// Starts the child in the pane and logs how that went.
    pub fn start_child(&mut self) -> io::Result<()> {
        let child_log = self.build_child_log_path(self.num_children + 1);
        let command = self.create_command(&child_log);
        let called_at = self.started_at.elapsed();
        match super::patience::spawn(&mut self.pane, &command) {
            Ok(()) => {
                self.num_children += 1;
                self.record(json!({
                    "kind": "start",
                    "at_ms": called_at.as_millis(),
                    "process_id": self.pane.child_pid(),
                    "child_log": child_log,
                }))
            }
            Err(error) => self.record(records::from_error("start", &error)),
        }
    }

    fn build_child_log_path(&self, number: usize) -> PathBuf {
        let mut path = self.args.log_path.as_os_str().to_owned();
        path.push(format!(".child-{number}"));
        path.into()
    }

    fn create_command(&self, child_log: &std::path::Path) -> PaneCommand {
        let command = match &self.args.child {
            Child::Program { program, arguments } => {
                PaneCommand::new(program).with_arguments(arguments)
            }
            Child::EchoInput(options) => {
                PaneCommand::new(std::env::current_exe().unwrap_or_default())
                    .with_arguments([CHILD_NAME, "--log"])
                    .with_arguments([child_log])
                    .with_arguments(options)
            }
        };
        if self.args.should_inherit {
            command.with_environment(PaneEnvironment::inherited())
        } else {
            command
        }
    }

    /// Says once that keys may be sent. `true` when it just did.
    pub fn note_ready(&mut self) -> io::Result<bool> {
        if self.is_ready {
            return Ok(false);
        }
        self.is_ready = true;
        self.log.note_ready().map(|()| true)
    }

    /// Logs everything new about the pane. `true` when it has to be drawn.
    pub fn take_news(&mut self) -> io::Result<bool> {
        let status = self.pane.status();
        let output_count = self.pane.output_count();
        let is_changed = status != self.seen.status || output_count != self.seen.output_count;
        if status != self.seen.status {
            self.record(records::from_status(status.as_ref(), self.pane.child_pid()))?;
        }
        (self.seen.status, self.seen.output_count) = (status, output_count);
        self.note_modes()?;
        for record in self.pane.recent_writes() {
            if self.seen.last_write_at.is_none_or(|last| record.at > last) {
                self.seen.last_write_at = Some(record.at);
                self.record(records::from_write(&record, self.started_at))?;
            }
        }
        for result in self.pane.take_write_results() {
            self.record(records::from_result(&result))?;
        }
        while let Some(error) = self.pane.take_error() {
            self.record(records::from_error("background", &error))?;
        }
        Ok(!std::mem::replace(&mut self.seen.is_drawn, true) || is_changed)
    }

    /// A test waits for this record, because a child is ready a little before
    /// the pane has read what it asked for.
    fn note_modes(&mut self) -> io::Result<()> {
        let modes = self.pane.modes();
        if std::mem::replace(&mut self.seen.modes, modes) == modes {
            return Ok(());
        }
        self.record(records::from_modes(modes))
    }

    /// Does what the outer terminal reported.
    pub fn handle_event(&mut self, event: Event) -> io::Result<Flow> {
        self.record(json!({
            "kind": "event",
            "at_ms": self.started_at.elapsed().as_millis(),
            "event": records::describe_event(&event),
        }))?;
        self.seen.is_drawn = false;
        match event {
            Event::Key(key) if key.is_press() && self.is_command_next => {
                self.is_command_next = false;
                return self.run_command(&key);
            }
            Event::Key(key) if key.is_press() && is_command_key(&key) => {
                self.is_command_next = true;
            }
            Event::Key(key) => self.send_key(&key)?,
            Event::Paste(text) => {
                let result = self.pane.write_paste(&text);
                self.note_result("paste", result)?;
            }
            Event::Resize(columns, rows) => self.resize(Size::new(columns, rows))?,
            _ => {}
        }
        Ok(Flow::Continue)
    }

    fn send_key(&mut self, key: &KeyEvent) -> io::Result<()> {
        let bytes = key_to_bytes(key, self.pane.modes());
        if let Some(bytes) = &bytes {
            self.record(json!({"kind": "input", "hex": bytes_to_hex(bytes)}))?;
        }
        let result = self.pane.write_key(key).map(|_| ());
        self.note_result("key", result)
    }

    fn resize(&mut self, size: Size) -> io::Result<()> {
        let size = without_status_line(size);
        let result = self.pane.resize(size);
        let is_changed = matches!(result, Ok(true));
        self.record(json!({
            "kind": "resize",
            "columns": size.width,
            "rows": size.height,
            "is_changed": is_changed,
        }))?;
        self.note_result("resize", result.map(|_| ()))
    }

    fn run_command(&mut self, key: &KeyEvent) -> io::Result<Flow> {
        match key.code {
            _ if is_command_key(key) => self.send_key(key)?,
            KeyCode::Char('q') => {
                self.shut_down()?;
                return Ok(Flow::Exit);
            }
            KeyCode::Char('!') => panic!("the lab was asked to panic"),
            KeyCode::Char('r') => {
                if self.shut_down()? {
                    self.start_child()?;
                }
            }
            KeyCode::Char('s') => self.start_child()?,
            KeyCode::Char('k') => {
                self.shut_down()?;
            }
            KeyCode::Char('w') => self.queue_writes()?,
            KeyCode::Char('d') => {
                let size = self.pane.size();
                self.pane = create_pane(&self.args, size);
                self.seen = Seen::default();
                self.record(json!({"kind": "dropped"}))?;
            }
            KeyCode::Char('t') => {
                self.pane
                    .write_to_screen(&Text::from("a line of the lab".fg(Color::Cyan)));
            }
            _ => {}
        }
        Ok(Flow::Continue)
    }

    /// `true` when nothing is left.
    fn shut_down(&mut self) -> io::Result<bool> {
        let started_at = Instant::now();
        let result = self.pane.shutdown();
        let is_done = result.is_ok();
        let record = match result {
            Ok(report) => records::from_report(&report, started_at.elapsed()),
            Err(error) => records::from_error("shutdown", &error),
        };
        self.record(record)?;
        self.take_news()?;
        Ok(is_done)
    }

    fn queue_writes(&mut self) -> io::Result<()> {
        let Some(path) = &self.args.writes_path else {
            return self
                .record(json!({"kind": "error", "during": "writes", "error": "no --writes"}));
        };
        let writes = parse_writes(&std::fs::read_to_string(path)?).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "--writes holds no file of writes",
            )
        })?;
        match self.pane.write_tracked(&writes) {
            Ok(id) => self.record(json!({"kind": "queued", "id": format!("{id:?}")})),
            Err(error) => self.record(records::from_error("writes", &error)),
        }
    }

    fn note_result(
        &self,
        during: &str,
        result: Result<(), avandar_tui_pty::PtyError>,
    ) -> io::Result<()> {
        match result {
            Ok(()) => Ok(()),
            Err(error) => self.record(records::from_error(during, &error)),
        }
    }

    fn record(&self, record: Value) -> io::Result<()> {
        self.log.record(record)
    }
}

fn create_pane(args: &Args, size: Size) -> Pane {
    let mut settings = PaneSettings::default();
    settings.size = size;
    settings.shutdown.kill = super::patience::TIME_LIMIT;
    settings.colors.foreground = Some(Color::Rgb(0xe6, 0xe1, 0xcf));
    settings.colors.background = Some(Color::Rgb(0x0a, 0x0e, 0x14));
    if let Some(paste_wait) = args.paste_wait {
        settings.bracketed_paste_wait = paste_wait;
    }
    Pane::new(settings)
}

/// Ctrl+]. On macOS and Linux it arrives as Ctrl+5, which is the same byte.
fn is_command_key(key: &KeyEvent) -> bool {
    key.modifiers == KeyModifiers::CONTROL && matches!(key.code, KeyCode::Char(']' | '5'))
}

/// One write per line. `None` when any of them is not one.
fn parse_writes(text: &str) -> Option<Vec<PaneWrite>> {
    text.lines()
        .map(|line| {
            let value: Value = serde_json::from_str(line).ok()?;
            Some(PaneWrite {
                settle: Duration::from_millis(value["settle_ms"].as_u64()?),
                bytes: parse_hex(value["hex"].as_str()?)?,
            })
        })
        .collect()
}

fn parse_hex(hex: &str) -> Option<Vec<u8>> {
    (0..hex.len())
        .step_by(2)
        .map(|start| u8::from_str_radix(hex.get(start..start + 2)?, 16).ok())
        .collect()
}
```

Create `crates/avandar-tui-pty/examples/pane_lab/args.rs`:

```rust
//! The options of `pane_lab`.

use std::{ffi::OsString, path::PathBuf, time::Duration};

/// The first argument that makes this program an `echo_input`.
pub const CHILD_NAME: &str = "echo-input";

/// The `--help` text.
pub const HELP: &str = "\
One terminal pane and a status line. Everything that happens is logged.

Usage: pane_lab [options] [-- <options of echo_input>]
       pane_lab [options] --child <program> [arguments]
       pane_lab echo-input [options of echo_input]

Options:
  -h, --help          Show this help and exit
  --log <path>        One JSON object per line. <path>.ready appears once the
                      first child runs. Each echo_input logs to <path>.child-1,
                      -2 and so on. (default: pane_lab.jsonl)
  --writes <path>     A file of writes for Ctrl+] w, one JSON object per line:
                      {\"settle_ms\":400,\"hex\":\"0d\"}
  --paste-wait <ms>   How long a paste waits for a child to ask for it
                      (default: 5000)
  --inherit           Give the child every variable of the lab
  --child <program>   What to run in place of echo_input. Everything behind the
                      program belongs to it.
  -- <options>        Options of echo_input, without --log

Every key goes to the child but Ctrl+], which makes the next key a command:
  q  shut down and exit         !  panic
  r  shut down, start again     s  start again without a shutdown
  k  shut down and stay         d  drop the pane and make an empty one
  w  queue the file of writes   t  write a line of the lab into the pane
  Ctrl+]  send Ctrl+] itself
";

/// What runs in the pane.
#[derive(Debug)]
pub enum Child {
    /// This program as an `echo_input`, with these options.
    EchoInput(Vec<OsString>),
    Program {
        program: OsString,
        arguments: Vec<OsString>,
    },
}

/// What the lab does.
#[derive(Debug)]
pub struct Args {
    pub log_path: PathBuf,
    pub writes_path: Option<PathBuf>,
    pub paste_wait: Option<Duration>,
    pub should_inherit: bool,
    pub child: Child,
}

/// What to do.
#[derive(Debug)]
pub enum Command {
    Help,
    Run(Args),
}

/// Reads the command line. The error is a sentence for the user.
pub fn parse_args(arguments: impl Iterator<Item = OsString>) -> Result<Command, String> {
    let mut arguments = arguments;
    let mut args = Args {
        log_path: "pane_lab.jsonl".into(),
        writes_path: None,
        paste_wait: None,
        should_inherit: false,
        child: Child::EchoInput(Vec::new()),
    };
    while let Some(argument) = arguments.next() {
        let name = argument.to_str().unwrap_or_default();
        let mut take_value = || {
            arguments
                .next()
                .ok_or_else(|| format!("{name} needs a value"))
        };
        match name {
            "-h" | "--help" => return Ok(Command::Help),
            "--log" => args.log_path = take_value()?.into(),
            "--writes" => args.writes_path = Some(take_value()?.into()),
            "--paste-wait" => args.paste_wait = Some(parse_milliseconds(&take_value()?)?),
            "--inherit" => args.should_inherit = true,
            "--child" => {
                args.child = Child::Program {
                    program: take_value()?,
                    arguments: arguments.by_ref().collect(),
                }
            }
            "--" => args.child = Child::EchoInput(arguments.by_ref().collect()),
            _ => return Err(format!("unknown option {}", argument.display())),
        }
    }
    Ok(Command::Run(args))
}

fn parse_milliseconds(value: &OsString) -> Result<Duration, String> {
    value
        .to_str()
        .and_then(|value| value.parse().ok())
        .map(Duration::from_millis)
        .ok_or_else(|| format!("{} is no number of milliseconds", value.display()))
}
```

Create `crates/avandar-tui-pty/examples/pane_lab/draw.rs`:

```rust
//! The pane as plain rows, and the status line below it.

use avandar_tui_pty::PaneStatus;
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Size},
    style::Stylize as _,
    text::{Line, Text},
};

use super::{app::App, without_status_line};

/// The pane's size on a screen of `size`.
pub const fn find_pane_size(size: Size) -> Size {
    without_status_line(size)
}

/// Draws both.
pub fn draw(frame: &mut Frame, app: &App) {
    let [pane_area, status_area] =
        Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(frame.area());
    let text = app.pane.with_screen(|screen| screen.text());
    frame.render_widget(Text::from(text), pane_area);
    frame.render_widget(create_status_line(app).reversed(), status_area);
}

fn create_status_line(app: &App) -> Line<'static> {
    let status = match app.pane.status() {
        None => "no child".to_owned(),
        Some(PaneStatus::Running) => "running".to_owned(),
        Some(PaneStatus::Exited(exit)) => exit.signal.map_or_else(
            || format!("ended with code {}", exit.code.unwrap_or_default()),
            |signal| format!("ended by signal {signal}"),
        ),
        Some(status) => format!("{status:?}"),
    };
    let hint = if app.is_command_next {
        "q quit, r restart, s start, k end, d drop, w writes, t text, ! panic"
    } else {
        "Ctrl+] for commands"
    };
    Line::from(format!(" pane_lab: {status}. {hint} "))
}
```

Create `crates/avandar-tui-pty/examples/pane_lab/records.rs`:

```rust
//! What the lab writes down about a pane.

use std::time::{Duration, Instant};

use avandar_tui_pty::{
    PaneExit, PaneModes, PaneStatus, PaneWriteRecord, PtyError, ShutdownReport, WriteResult,
};
use crossterm::event::Event;
use serde_json::{Value, json};

/// A new status, and the child's id while the pane owns it.
pub fn from_status(status: Option<&PaneStatus>, process_id: Option<u32>) -> Value {
    let (name, exit) = match status {
        None => ("none", None),
        Some(PaneStatus::Running) => ("running", None),
        Some(PaneStatus::Exited(exit)) => ("exited", Some(exit)),
        Some(PaneStatus::Lost) => ("lost", None),
        Some(_) => ("unknown", None),
    };
    json!({
        "kind": "status",
        "status": name,
        "exit": exit.map(describe_exit),
        "process_id": process_id,
    })
}

/// What the child asked its terminal for, whenever that changes.
pub fn from_modes(modes: PaneModes) -> Value {
    json!({
        "kind": "modes",
        "is_application_cursor": modes.is_application_cursor,
        "is_bracketed_paste": modes.is_bracketed_paste,
    })
}

/// What a finished shutdown did, and how long it took.
pub fn from_report(report: &ShutdownReport, duration: Duration) -> Value {
    json!({
        "kind": "shutdown",
        "exit": report.exit.as_ref().map(describe_exit),
        "stage": report.stage.map(|stage| format!("{stage:?}")),
        "took_ms": duration.as_millis(),
    })
}

/// A write that reached the child's terminal, by the lab's own clock.
pub fn from_write(record: &PaneWriteRecord, started_at: Instant) -> Value {
    json!({
        "kind": "write",
        "id": record.id.map(|id| format!("{id:?}")),
        "at_ms": record.at.saturating_duration_since(started_at).as_millis(),
        "byte_count": record.byte_count,
    })
}

/// What became of a sequence.
pub fn from_result(result: &WriteResult) -> Value {
    json!({
        "kind": "result",
        "id": format!("{:?}", result.id),
        "outcome": format!("{:?}", result.outcome),
    })
}

/// A failure. The variant's name is what a test compares.
pub fn from_error(during: &str, error: &PtyError) -> Value {
    let debug = format!("{error:?}");
    let name = debug.split([' ', '(']).next().unwrap_or_default();
    json!({"kind": "error", "during": during, "error": name, "message": error.to_string()})
}

/// An event of the outer terminal.
pub fn describe_event(event: &Event) -> Value {
    match event {
        Event::Key(key) => json!({
            "kind": "key",
            "code": format!("{:?}", key.code),
            "modifiers": format!("{:?}", key.modifiers),
            "key_kind": format!("{:?}", key.kind),
        }),
        Event::Paste(text) => json!({"kind": "paste", "text": text}),
        Event::Resize(columns, rows) => {
            json!({"kind": "resize", "columns": columns, "rows": rows})
        }
        _ => json!({"kind": format!("{event:?}")}),
    }
}

fn describe_exit(exit: &PaneExit) -> Value {
    json!({"code": exit.code, "signal": exit.signal})
}
```

Create `rig/xterm/src/labs/pane_lab.mjs`:

```js
/** The pane lab: one child in a pane, its input, its answers and its end. */

import {
  runApplicationCursorKeys, runKeys, runMarkedPaste, runPasteAfterWait, runQuestions,
} from './pane_lab/input.mjs';
import { runDrop, runEnds, runLeftBehind, runRestart } from './pane_lab/life.mjs';
import { runScripts } from './pane_lab/scripts.mjs';
import { runInterruptedSequence, runResize, runSequences } from './pane_lab/writes.mjs';

const EVERY_PLATFORM = ['linux', 'macos', 'windows'];
const EVERY_TMUX = ['none', 'stock', 'full'];

function createScenario(summary, run, { tmux = ['none'], platforms = EVERY_PLATFORM } = {}) {
  return { summary, isInAll: true, tmux, platforms, run };
}

export default Object.freeze({
  package: 'avandar-tui-pty',
  features: [],
  summary: 'A child in a pane: input, queries, sizes, writes and cleanup',
  defaultScenario: 'all',
  timeoutMs: 20000,
  scenarios: {
    p1: createScenario('Keys arrive as the bytes of the table', runKeys, { tmux: EVERY_TMUX }),
    p2: createScenario('Arrows in application cursor mode', runApplicationCursorKeys, { tmux: EVERY_TMUX }),
    p3: createScenario('A paste of two lines between its marks', runMarkedPaste, { tmux: EVERY_TMUX }),
    p4: createScenario('A paste for a child that never asks', runPasteAfterWait, { tmux: EVERY_TMUX }),
    p5: createScenario('Answers to the questions of a child', runQuestions),
    p6: createScenario('A new size reaches the child once', runResize, { tmux: EVERY_TMUX }),
    p7: createScenario('Sequences keep their order and their waits', runSequences),
    p8: createScenario('A child that ends during a wait', runInterruptedSequence),
    p9: createScenario('A second child below the rows of the first', runRestart),
    p10: createScenario('Quitting and a panic leave nothing behind', runEnds, { tmux: EVERY_TMUX }),
    p11: createScenario('A process left behind is found and ended', runLeftBehind),
    p12: createScenario('Dropping the pane leaves nothing behind', runDrop),
    p13: createScenario('Command scripts keep every argument', runScripts, { platforms: ['windows'] }),
  },
  ci: { scenario: 'all', tmux: EVERY_TMUX },
});
```

Create `rig/xterm/src/labs/pane_lab/expected.mjs`:

```js
/** What the pane lab is sent and what a child must get, in every terminal. */

const PASTED_LINES = ['first line', 'second line'];

/** The text on the clipboard. */
export const PASTED_TEXT = PASTED_LINES.join('\n');

/** A line break in a paste arrives as the Enter key does. */
export const TYPED_PASTE = PASTED_LINES.join('\r');

/** What a child gets that asked for bracketed paste, and what a terminal sends. */
export const MARKED_PASTE = `\x1b[200~${TYPED_PASTE}\x1b[201~`;

/** Counted from the start of the child. Long enough that the paste comes before its end. */
export const PASTE_WAIT_MS = 1000;

/** Each key as Playwright names it, the bytes a child gets, and the event a console makes of them. */
export const KEYS = Object.freeze([
  ['a', 'a', 'Char(\'a\')'],
  ['Shift+B', 'B', 'Char(\'B\')'],
  ['Control+c', '\x03', 'Char(\'c\')'],
  ['ArrowUp', '\x1b[A', 'Up'],
  ['ArrowLeft', '\x1b[D', 'Left'],
  ['Home', '\x1b[H', 'Home'],
  ['F5', '\x1b[15~', 'F(5)'],
  ['Control+ArrowRight', '\x1b[1;5C', 'Right'],
]);

/** The same for a child that asked for application cursor keys. */
export const APPLICATION_CURSOR_KEYS = Object.freeze([
  ['ArrowUp', '\x1bOA', 'Up'],
  ['ArrowDown', '\x1bOB', 'Down'],
  ['ArrowRight', '\x1bOC', 'Right'],
  ['ArrowLeft', '\x1bOD', 'Left'],
]);

/** Returns the bytes of `text` the way every log shows them. */
export function toHex(text) {
  return Buffer.from(text, 'utf8').toString('hex');
}

/** Joins the bytes of every record of `kind`, which may have arrived in any pieces. */
export function joinHex(records, kind) {
  return records.filter((record) => record.kind === kind).map((record) => record.hex).join('');
}

/** Returns how long after the start of the child its first write went out, or `null`. */
export function findWaitBeforeFirstWrite(records) {
  const [start, write] = ['start', 'write'].map((kind) => records.find((record) => record.kind === kind));
  return start && write ? write.at_ms - start.at_ms : null;
}
```

Create `rig/xterm/src/labs/pane_lab/session.mjs`:

```js
/** One session of the pane lab, and the steps its scenarios are made of. */

import assert from 'node:assert/strict';
import fs from 'node:fs';

import { readCompleteJsonLines, waitForLogRecords, waitForProbeReady } from '../../ready_waiter.mjs';
import { withManagedSession } from '../support/managed_session.mjs';
import { readScreenRows } from '../support/screen_rows.mjs';

/** Whether a child reads the console's key events here, and not bytes. */
export const IS_WINDOWS = process.platform === 'win32';

function readLog(logPath) {
  return fs.existsSync(logPath) ? readCompleteJsonLines(logPath) : [];
}

/** The lab's log, its children's logs, its keys and its screen. */
class PaneLabSession {
  constructor(context) {
    this.context = context;
  }

  /** Every record the lab logged so far. */
  records() {
    return readLog(this.context.logPath);
  }

  /** Every record child number `childNumber` logged so far. */
  childRecords(childNumber = 1) {
    return readLog(`${this.context.logPath}.child-${childNumber}`);
  }

  /** Waits until `selectValue(records)` of the lab's log returns something, and returns it. */
  waitForLab(selectValue, description) {
    return this.waitForLog(this.context.logPath, selectValue, description);
  }

  /** The same for the log of a child. */
  waitForChild(selectValue, description, childNumber = 1) {
    return this.waitForLog(`${this.context.logPath}.child-${childNumber}`, selectValue, description);
  }

  /** The same for a log at any path. */
  waitForLog(logPath, selectValue, description) {
    const { session, timeoutMs } = this.context;
    return waitForLogRecords(logPath, selectValue, {
      timeoutMs, processExitPromise: session.exitPromise, description,
    });
  }

  /** Waits until a child has set its modes and says that it reads. */
  waitForChildReady(childNumber = 1) {
    return this.waitForChild(
      (records) => records.find((record) => record.kind === 'ready'), 'a ready child', childNumber);
  }

  /** Presses one key, in the names Playwright has for it. */
  press(keyName) {
    return this.context.bridge.page.keyboard.press(keyName);
  }

  /** Gives the lab one of its own commands. */
  async command(keyName) {
    await this.press('Control+]');
    await this.press(keyName);
  }

  /** Waits until a row of the lab's screen satisfies `isMatch`, and returns all rows. */
  async waitForRows(isMatch, description) {
    const deadline = Date.now() + this.context.timeoutMs;
    for (;;) {
      const rows = await readScreenRows(this.context);
      if (rows.some(isMatch)) return rows;
      assert.ok(Date.now() < deadline, `${description} never appeared in:\n${rows.join('\n')}`);
    }
  }

  /** Waits for the end of the lab, and checks its exit status and what it gave back. */
  async waitForExit({ isPanic = false } = {}) {
    const { bridge, session, timeoutMs } = this.context;
    const { exitCode, signal } = await session.waitForExit(timeoutMs);
    assert.equal(exitCode !== 0 || signal !== 0, isPanic, `the lab ended with ${exitCode} and signal ${signal}`);
    const terminalState = await bridge.getTerminalState(timeoutMs);
    assert.equal(terminalState.mouseTrackingMode, 'none');
    assert.equal(terminalState.bracketedPasteMode, false);
    assert.equal(terminalState.isCursorHidden, false);
    assert.equal(terminalState.activeBuffer, 'normal');
    return { exitCode, signal, terminalState };
  }

  /** Ends the child and the lab, and returns the report of that shutdown. */
  async quit() {
    await this.command('q');
    await this.waitForExit();
    const report = this.records().findLast((record) => record.kind === 'shutdown');
    assert.ok(report, 'the lab must log its last shutdown');
    return report;
  }
}

/**
 * Runs the lab with `labArgs`, and `echo_input` with `childArgs` inside it,
 * until `run(lab)` returns. The scenario ends the lab itself.
 */
export function withPaneLab(runtime, { label, labArgs = [], childArgs = [] }, run) {
  const managedArgs = childArgs.length === 0 ? labArgs : [...labArgs, '--', ...childArgs];
  return withManagedSession(runtime, managedArgs, async (context) => {
    const lab = new PaneLabSession(context);
    await waitForProbeReady(context.logPath, context.timeoutMs, context.session.exitPromise);
    const evidence = await run(lab);
    return { scenario: label, ...evidence, records: lab.records(), childRecords: lab.childRecords() };
  }, label);
}
```

Create `rig/xterm/src/labs/pane_lab/input.mjs`:

```js
/** P1 to P5: keys, pastes and the answers to a child's questions. */

import assert from 'node:assert/strict';

import {
  APPLICATION_CURSOR_KEYS, findWaitBeforeFirstWrite, joinHex, KEYS, MARKED_PASTE, PASTE_WAIT_MS, PASTED_TEXT, toHex,
  TYPED_PASTE,
} from './expected.mjs';
import { IS_WINDOWS, withPaneLab } from './session.mjs';

async function pressEach(lab, keys) {
  let expectedHex = '';
  for (const [keyName, bytes] of keys) {
    expectedHex += toHex(bytes);
    await lab.press(keyName);
    await lab.waitForLab(
      (records) => joinHex(records, 'input') === expectedHex || null, `the bytes of ${keyName}`);
  }
  return expectedHex;
}

function assertChildGotKeys(lab, keys, expectedHex) {
  if (IS_WINDOWS) {
    return lab.waitForChild((records) => {
      const codes = records.filter((record) => record.kind === 'key' && record.is_press).map((record) => record.code);
      return JSON.stringify(codes) === JSON.stringify(keys.map(([, , code]) => code)) || null;
    }, 'every key as an event of the console');
  }
  return lab.waitForChild((records) => joinHex(records, 'read') === expectedHex || null, `bytes ${expectedHex}`);
}

/** P1: letters, control, arrow and function keys arrive as the bytes of the table. */
export function runKeys(runtime) {
  return withPaneLab(runtime, { label: 'p1' }, async (lab) => {
    await lab.waitForChildReady();
    const expectedHex = await pressEach(lab, KEYS);
    await assertChildGotKeys(lab, KEYS, expectedHex);
    return { expectedHex, shutdown: await lab.quit() };
  });
}

/**
 * P2: arrow keys for a child that asked for application cursor keys. A console
 * keeps that request to itself, so on Windows the pane may send the plain form,
 * and the console gives the child whatever form it makes of it.
 */
export function runApplicationCursorKeys(runtime) {
  return withPaneLab(runtime, { label: 'p2', childArgs: ['--modes', 'application-cursor'] }, async (lab) => {
    await lab.waitForChildReady();
    if (!IS_WINDOWS) {
      await lab.waitForLab(
        (records) => records.find((record) => record.kind === 'modes' && record.is_application_cursor),
        'application cursor keys in the pane');
    }
    const expectedText = APPLICATION_CURSOR_KEYS.map(([, bytes]) => bytes).join('');
    const accepted = [expectedText, ...(IS_WINDOWS ? [expectedText.replaceAll('O', '[')] : [])].map(toHex);
    const findAccepted = (kind) => (records) => accepted.find((hex) => hex === joinHex(records, kind)) ?? null;
    for (const [keyName] of APPLICATION_CURSOR_KEYS) await lab.press(keyName);
    const sentHex = await lab.waitForLab(findAccepted('input'), `the bytes ${accepted}`);
    const childHex = await lab.waitForChild(findAccepted('read'), `the bytes ${accepted}`);
    return { sentHex, childHex, shutdown: await lab.quit() };
  });
}

/** P3: two lines arrive as one paste, with nothing outside its marks. */
export function runMarkedPaste(runtime) {
  return withPaneLab(runtime, { label: 'p3', childArgs: ['--modes', 'bracketed-paste'] }, async (lab) => {
    await lab.waitForChildReady();
    await lab.waitForLab(
      (records) => records.find((record) => record.kind === 'modes' && record.is_bracketed_paste),
      'bracketed paste in the pane');
    await lab.context.bridge.pasteText(PASTED_TEXT);
    const expectedHex = toHex(MARKED_PASTE);
    await lab.waitForChild((records) => joinHex(records, 'read') === expectedHex || null, `bytes ${expectedHex}`);
    return { expectedHex, shutdown: await lab.quit() };
  });
}

/** P4: a child that never asks gets the lines typed, and not before the wait is over. */
export function runPasteAfterWait(runtime) {
  const labArgs = ['--paste-wait', String(PASTE_WAIT_MS)];
  return withPaneLab(runtime, { label: 'p4', labArgs }, async (lab) => {
    await lab.waitForChildReady();
    await lab.context.bridge.pasteText(PASTED_TEXT);
    const typedCodes = [...TYPED_PASTE].map((character) => (character === '\r' ? 'Enter' : `Char('${character}')`));
    await assertChildGotKeys(lab, typedCodes.map((code) => [null, null, code]), toHex(TYPED_PASTE));
    const waitedMs = await lab.waitForLab(findWaitBeforeFirstWrite, 'the write of the paste');
    // Both times are cut to whole milliseconds.
    assert.ok(waitedMs >= PASTE_WAIT_MS - 1, `the paste went out ${waitedMs}ms after the start`);
    return { waitedMs, shutdown: await lab.quit() };
  });
}

// What the lab tells a child: a position, the kind of terminal, and its two colors.
const POSITION_AND_KIND = String.raw`\x1b\[\d+;\d+R\x1b\[\?[\d;]+c`;
const COLORS = String.raw`\x1b\]10;rgb:e6e6/e1e1/cfcf\x1b\\\x1b\]11;rgb:0a0a/0e0e/1414\x1b\\`;

/** P5: each question of a child is answered, also the one that arrives in two pieces. */
export function runQuestions(runtime) {
  return withPaneLab(runtime, { label: 'p5', childArgs: ['--ask'] }, async (lab) => {
    // Questions about colors stay in the console of Windows, which answers none.
    const expected = new RegExp(`^${POSITION_AND_KIND}${IS_WINDOWS ? '' : COLORS}$`);
    const answers = await lab.waitForChild((records) => {
      const text = Buffer.from(joinHex(records, 'read'), 'hex').toString('latin1');
      return expected.test(text) ? text : null;
    }, `answers like ${expected}`);
    return { answers, shutdown: await lab.quit() };
  });
}
```

Create `rig/xterm/src/labs/pane_lab/writes.mjs`:

```js
/** P6 to P8: the size of the child, and sequences of writes with waits. */

import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

import { withResizableSessions } from '../support/resizable_session.mjs';
import { joinHex, toHex } from './expected.mjs';
import { IS_WINDOWS, withPaneLab } from './session.mjs';

const SETTLE_MS = 400;
const NEW_COLUMNS = 90;
const NEW_ROWS = 24;

/** P6: a smaller window makes one new size for the child. */
export function runResize(runtime) {
  return withPaneLab(withResizableSessions(runtime), { label: 'p6' }, async (lab) => {
    await lab.waitForChildReady();
    lab.context.session.resize(NEW_COLUMNS, NEW_ROWS);
    // One row less for the status line of the lab.
    const expectedRows = NEW_ROWS - 1;
    const resized = await lab.waitForLab(
      (records) => records.find((record) => record.kind === 'resize' && record.is_changed), 'a new size of the pane');
    await lab.waitForChild(
      (records) => records.find((record) => record.kind === 'size' && record.columns === NEW_COLUMNS),
      'the new size in the child');
    // A key goes behind the size, so nothing about the size can still be under way.
    await lab.press('x');
    await lab.waitForChild((records) => records.find((record) => ['read', 'key'].includes(record.kind)), 'a key');
    const sizes = lab.childRecords().filter((record) => record.kind === 'size');
    assert.equal(sizes.length, 2, `the child must see one change: ${JSON.stringify(sizes)}`);
    assert.deepEqual([sizes[1].columns, sizes[1].rows], [resized.columns, resized.rows]);
    assert.deepEqual([resized.columns, resized.rows], [NEW_COLUMNS, expectedRows]);
    return { sizes, shutdown: await lab.quit() };
  });
}

/** Runs `run(path)` with a file of writes that `--writes` takes. */
async function withWritesFile(writes, run) {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'tuikit-writes-'));
  const writesPath = path.join(directory, 'writes.jsonl');
  const lines = writes.map(([settleMs, text]) => JSON.stringify({ settle_ms: settleMs, hex: toHex(text) }));
  fs.writeFileSync(writesPath, `${lines.join('\n')}\n`);
  try {
    return await run(writesPath);
  } finally {
    fs.rmSync(directory, { recursive: true, force: true });
  }
}

function listOutcomes(records) {
  return records.filter((record) => record.kind === 'result').map(({ id, outcome }) => [id, outcome]);
}

function listQueuedIds(records) {
  return records.filter((record) => record.kind === 'queued').map((record) => record.id);
}

async function queueTwice(lab) {
  await lab.command('w');
  await lab.command('w');
  const ids = await lab.waitForLab((records) => {
    const queued = listQueuedIds(records);
    return queued.length === 2 ? queued : null;
  }, 'two queued sequences');
  assert.equal(new Set(ids).size, 2, 'each sequence has an id of its own');
  return ids;
}

/** P7: two sequences and a key arrive in the order they were given, with their waits. */
export function runSequences(runtime) {
  return withWritesFile([[0, 'one'], [SETTLE_MS, 'two']], (writesPath) =>
    withPaneLab(runtime, { label: 'p7', labArgs: ['--writes', writesPath] }, async (lab) => {
      await lab.waitForChildReady();
      const ids = await queueTwice(lab);
      await lab.press('k');
      const writes = await lab.waitForLab((records) => {
        const found = records.filter((record) => record.kind === 'write');
        return found.length === 5 && listOutcomes(records).length === 2 ? found : null;
      }, 'four writes, a key and two results');
      assert.deepEqual(writes.map((write) => write.id), [ids[0], ids[0], ids[1], ids[1], null]);
      for (const [first, second] of [[writes[0], writes[1]], [writes[2], writes[3]]]) {
        assert.ok(second.at_ms - first.at_ms >= SETTLE_MS - 1, `${second.at_ms - first.at_ms}ms between two writes`);
      }
      assert.deepEqual(listOutcomes(lab.records()), ids.map((id) => [id, 'Written']));
      await assertChildRead(lab, 'onetwoonetwok');
      return { writes, shutdown: await lab.quit() };
    }));
}

function assertChildRead(lab, text) {
  return lab.waitForChild((records) => {
    const typed = IS_WINDOWS
      ? records.filter((record) => record.kind === 'key' && record.is_press)
        .map((record) => record.code.slice('Char(\''.length, -'\')'.length)).join('')
      : Buffer.from(joinHex(records, 'read'), 'hex').toString();
    return typed === text || null;
  }, `the child to read '${text}'`);
}

/** P8: the child ends in the wait of a sequence, and what was behind it is not sent. */
export function runInterruptedSequence(runtime) {
  return withWritesFile([[0, 'bye'], [60_000, 'never']], (writesPath) => withPaneLab(
    runtime,
    { label: 'p8', labArgs: ['--writes', writesPath], childArgs: ['--exit', '7', '--exit-on-input'] },
    async (lab) => {
      await lab.waitForChildReady();
      const ids = await queueTwice(lab);
      const exited = await lab.waitForLab(
        (records) => records.find((record) => record.kind === 'status' && record.status === 'exited'), 'the end of the child');
      assert.equal(exited.exit.code, 7);
      const outcomes = await lab.waitForLab((records) => {
        const found = listOutcomes(records);
        return found.length === 2 ? found : null;
      }, 'two results');
      assert.deepEqual(outcomes, [[ids[0], 'PartlySent'], [ids[1], 'NotSent']]);
      return { outcomes, shutdown: await lab.quit() };
    },
  ));
}
```

Create `rig/xterm/src/labs/pane_lab/life.mjs`:

```js
/** P9 to P12: starting again, and the end of a child and of what it started. */

import assert from 'node:assert/strict';

import { withConnections } from '../support/connections.mjs';
import { withPaneLab } from './session.mjs';

/** Runs the lab with a child that has started a second process, and waits for both. */
function withFamily(runtime, { label, kinship = 'own-group', childArgs = [] }, run) {
  return withConnections(runtime.timeoutMs, (family) => {
    const options = ['--connect', family.address, '--spawn-child', kinship, ...childArgs];
    return withPaneLab(runtime, { label, childArgs: options }, async (lab) => {
      await family.waitForStart('child');
      await family.waitForStart('grandchild');
      return run(lab, family);
    });
  });
}

async function waitForFamilyEnd(family) {
  await family.waitForEnd('child');
  await family.waitForEnd('grandchild');
}

/** P9: the second child starts below the rows of the first one. */
export function runRestart(runtime) {
  return withPaneLab(runtime, { label: 'p9' }, async (lab) => {
    await lab.waitForChildReady(1);
    await lab.command('t');
    await lab.waitForRows((row) => row.includes('a line of the lab'), 'the line of the lab');
    await lab.command('r');
    await lab.waitForChildReady(2);
    const starts = lab.records().filter((record) => record.kind === 'start');
    assert.equal(starts.length, 2);
    assert.notEqual(starts[0].process_id, starts[1].process_id);
    await lab.press('2');
    const rows = await lab.waitForRows((row) => /^(read 32|key Char\('2'\))/.test(row), 'the second child');
    const firstRow = rows.findIndex((row) => row.includes('a line of the lab'));
    const secondRow = rows.findIndex((row) => /^(read 32|key Char\('2'\))/.test(row));
    assert.ok(firstRow >= 0 && firstRow < secondRow, `the first child's rows must stay above:\n${rows.join('\n')}`);
    return { rows, shutdown: await lab.quit() };
  });
}

/**
 * P10: `q` and a panic both end the child and what it started, and give the terminal back.
 * The app is gone right after its panic, and its last drop has a fixed time to find other
 * groups. So the second process is in the child's own group there, which needs no finding.
 */
export async function runEnds(runtime) {
  const quit = await withFamily(runtime, { label: 'p10-quit' }, async (lab, family) => {
    const shutdown = await lab.quit();
    await waitForFamilyEnd(family);
    return { shutdown };
  });
  const panic = await withFamily(runtime, { label: 'p10-panic', kinship: 'attached' }, async (lab, family) => {
    await lab.command('!');
    const exit = await lab.waitForExit({ isPanic: true });
    await waitForFamilyEnd(family);
    return { exit };
  });
  return { scenario: 'p10', quit, panic };
}

/** P11: a process the child left behind keeps the pane from starting again until it is ended. */
export function runLeftBehind(runtime) {
  return withFamily(runtime, { label: 'p11', childArgs: ['--exit', '0'] }, async (lab, family) => {
    await family.waitForEnd('child');
    await lab.waitForLab(
      (records) => records.find((record) => record.kind === 'status' && record.status === 'exited'), 'the exit');
    await lab.command('s');
    const error = await lab.waitForLab((records) => records.find((record) => record.kind === 'error'), 'an answer');
    assert.equal(error.error, 'StillRunning');
    assert.ok(family.isAlive('grandchild'), 'a refused start ends nothing');
    await lab.command('k');
    const shutdown = await lab.waitForLab(
      (records) => records.find((record) => record.kind === 'shutdown'), 'the report of the shutdown');
    assert.deepEqual(shutdown.exit, { code: 0, signal: null });
    await family.waitForEnd('grandchild');
    await lab.quit();
    return { error, shutdown };
  });
}

/** P12: dropping the pane ends everything in it, and the lab goes on with a new one. */
export function runDrop(runtime) {
  return withFamily(runtime, { label: 'p12' }, async (lab, family) => {
    await lab.command('d');
    await lab.waitForLab((records) => records.find((record) => record.kind === 'dropped'), 'the drop');
    await waitForFamilyEnd(family);
    await lab.command('r');
    await lab.waitForChildReady(2);
    return { shutdown: await lab.quit() };
  });
}
```

Create `rig/xterm/src/labs/pane_lab/scripts.mjs`:

```js
/** P13: a command script of Windows hands every argument on as it was given. */

import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

import { withPaneLab } from './session.mjs';

const ARGUMENTS = [
  '', 'two words', 'say "hello & world"', 'a\\"b', 'C:\\folder\\', '%PATH%', '100%', '%1', '!PATH!',
  '^', '&', '|', '<', '>', '(', ')', '\u6f22\u5b57', '\u{1f468}\u200d\u{1f469}\u200d\u{1f467}', 'plain',
  '^ & | < > ( ) %PATH% !x! "\u6f22\u5b57" \\',
];

/** One line, and what npm 11 writes. Both add the options that make the lab an `echo_input`. */
const SCRIPT_LINES = {
  short: (options) => [`@"%~dp0pane_lab.exe" ${options} %*`],
  npm: (options) => [
    '@ECHO off', 'GOTO start', ':find_dp0', 'SET dp0=%~dp0', 'EXIT /b', ':start', 'SETLOCAL', 'CALL :find_dp0',
    `"%dp0%\\pane_lab.exe" ${options}   %*`,
  ],
};

async function runOneScript(runtime, directory, name) {
  const scriptPath = path.join(directory, `${name}.cmd`);
  const childLogPath = path.join(directory, `${name}.jsonl`);
  const lines = SCRIPT_LINES[name](`echo-input --log "${childLogPath}" --`);
  fs.writeFileSync(scriptPath, `${lines.join('\r\n')}\r\n`);
  return withPaneLab(runtime, { label: `p13-${name}`, labArgs: ['--child', scriptPath, ...ARGUMENTS] }, async (lab) => {
    const start = await lab.waitForLog(
      childLogPath, (records) => records.find((record) => record.kind === 'start'), 'the start of the program');
    assert.deepEqual(start.arguments, ARGUMENTS);
    return { childArguments: start.arguments, shutdown: await lab.quit() };
  });
}

/** P13: through a script of one line, and through one like npm's. */
export async function runScripts(runtime) {
  // The space in the name is part of the test.
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'tuikit scripts-'));
  try {
    fs.copyFileSync(runtime.programPath, path.join(directory, 'pane_lab.exe'));
    const short = await runOneScript(runtime, directory, 'short');
    return { scenario: 'p13', short, npm: await runOneScript(runtime, directory, 'npm') };
  } finally {
    fs.rmSync(directory, { recursive: true, force: true, maxRetries: 5, retryDelay: 50 });
  }
}
```

Create `rig/xterm/src/labs/support/connections.mjs`:

```js
/**
 * Sees the start and the end of processes a program starts. Each of them holds
 * one connection open for as long as it lives, and the system closes it, so
 * its end is seen however it ended.
 */

import net from 'node:net';

function createProcessTable() {
  const processes = new Map();
  const waiters = new Set();
  return {
    processes,
    change(applyChange) {
      applyChange();
      waiters.forEach((retry) => retry());
    },
    waitFor(isMet, description, timeoutMs) {
      return new Promise((resolve, reject) => {
        const failureTimer = setTimeout(() => {
          waiters.delete(retry);
          reject(new Error(`Timed out after ${timeoutMs}ms waiting for ${description}`));
        }, timeoutMs);
        const retry = () => {
          if (!isMet()) return;
          clearTimeout(failureTimer);
          waiters.delete(retry);
          resolve();
        };
        waiters.add(retry);
        retry();
      });
    },
  };
}

// The first line of a connection says who it is: a role and a process id.
function followSocket(socket, table) {
  let greeting = '';
  let role = null;
  socket.setEncoding('utf8');
  socket.on('data', (text) => {
    if (role !== null) return;
    greeting += text;
    if (!greeting.includes('\n')) return;
    const [name, processId] = greeting.trim().split(' ');
    role = name;
    table.change(() => table.processes.set(role, { processId: Number(processId), isAlive: true }));
  });
  // A process that was killed resets its connection on Windows.
  socket.on('error', () => {});
  socket.on('close', () => {
    if (role !== null) table.change(() => { table.processes.get(role).isAlive = false; });
  });
}

function listen(server) {
  return new Promise((resolve, reject) => {
    server.once('error', reject);
    server.listen(0, '127.0.0.1', () => resolve(server.address().port));
  });
}

/**
 * Listens while `run({ address, waitForStart, waitForEnd, isAlive })` runs. The
 * three functions take the role a process gave, such as `child`.
 */
export async function withConnections(timeoutMs, run) {
  const table = createProcessTable();
  const sockets = new Set();
  const server = net.createServer((socket) => {
    sockets.add(socket);
    followSocket(socket, table);
  });
  const isAlive = (role) => table.processes.get(role)?.isAlive === true;
  const port = await listen(server);
  try {
    return await run({
      address: `127.0.0.1:${port}`,
      isAlive,
      waitForStart: (role) => table.waitFor(() => table.processes.has(role), `the start of the ${role}`, timeoutMs),
      waitForEnd: (role) => table.waitFor(
        () => table.processes.has(role) && !isAlive(role), `the end of the ${role}`, timeoutMs),
    });
  } finally {
    // Closing a connection also ends a process that outlived its scenario.
    sockets.forEach((socket) => socket.destroy());
    await new Promise((resolve) => { server.close(resolve); });
  }
}
```

Create `rig/xterm/src/labs/support/resizable_session.mjs`:

```js
/**
 * Changes the size of the terminal a program runs in. The program sees what it
 * sees when a person drags a corner of the window: xterm.js itself keeps its
 * grid, so a new size must fit into the old one.
 */

import { execFileSync } from 'node:child_process';

import pty from 'node-pty';

function resizeTmuxWindow(socketName, columns, rows) {
  execFileSync('tmux', ['-L', socketName, 'resize-window', '-t', 'probe:', '-x', columns, '-y', rows]);
}

/**
 * Returns `runtime` with sessions that also have `resize(columns, rows)`. In
 * tmux the window of the program changes, and without it the terminal itself.
 */
export function withResizableSessions(runtime) {
  return {
    ...runtime,
    async createSession(options) {
      let ptyProcess = null;
      const session = await runtime.createSession({
        ...options,
        ptySpawner: (...spawnArgs) => {
          ptyProcess = pty.spawn(...spawnArgs);
          return ptyProcess;
        },
      });
      return Object.assign(session, {
        resize: (columns, rows) => (session.socketName === undefined
          ? ptyProcess.resize(columns, rows)
          : resizeTmuxWindow(session.socketName, columns, rows)),
      });
    },
  };
}
```

Create `rig/orca/labs/pane_lab.mjs`:

```js
/** The pane lab in live Orca, driven by the bytes its terminal would send. */

import { runEnds, runKeys, runMarkedPaste, runPasteAfterWait } from './pane_lab/scenarios.mjs';

function createScenario(summary, run) {
  return { summary, isInAll: true, tmux: ['none'], run };
}

export default Object.freeze({
  summary: 'Keys, pastes and cleanup of a child in a pane',
  defaultScenario: 'all',
  scenarios: {
    p1: createScenario('Keys arrive as the bytes of the table', runKeys),
    p3: createScenario('A paste of two lines between its marks', runMarkedPaste),
    p4: createScenario('A paste for a child that never asks', runPasteAfterWait),
    p10: createScenario('Quitting and a panic leave nothing behind', runEnds),
  },
});
```

Create `rig/orca/labs/pane_lab/scenarios.mjs`:

```js
/** P1, P3, P4 and P10 of the pane lab in one unfocused Orca terminal each. */

import assert from 'node:assert/strict';

import {
  findWaitBeforeFirstWrite, joinHex, KEYS, MARKED_PASTE, PASTE_WAIT_MS, toHex, TYPED_PASTE,
} from '../../../xterm/src/labs/pane_lab/expected.mjs';
import { withConnections } from '../../../xterm/src/labs/support/connections.mjs';
import { waitForLogRecords } from '../../../xterm/src/ready_waiter.mjs';
import { withOrcaSession } from '../support/terminal_session.mjs';

/** The byte Ctrl+] sends, which makes the next key a command of the lab. */
const COMMAND_KEY = '\x1d';

function waitForChildRecords(session, timeoutMs, selectValue, description) {
  return waitForLogRecords(`${session.logPath}.child-1`, selectValue, { timeoutMs, description });
}

/** Runs the lab until its child reads, and hands both to `run`. */
function withPaneLab(runtime, { labArgs = [], childArgs = [] }, run) {
  const managedArgs = [...labArgs, ...(childArgs.length === 0 ? [] : ['--', ...childArgs])];
  return withOrcaSession(runtime, [...managedArgs, ...runtime.programArgs], async (session) => {
    const waitForChild = (selectValue, description) =>
      waitForChildRecords(session, runtime.timeoutMs, selectValue, description);
    await session.waitForReady();
    await waitForChild((records) => records.find((record) => record.kind === 'ready'), 'a ready child');
    const evidence = await run(session, waitForChild);
    return { ...evidence, records: session.readRecords() };
  });
}

async function quit(session) {
  await session.send(`${COMMAND_KEY}q`);
  assert.equal(await session.waitForExit(), 0, 'exit status of the lab');
  assert.ok(session.readRecords().some((record) => record.kind === 'shutdown'), 'the report of the shutdown');
}

function waitForBytes(waitForChild, text) {
  const expectedHex = toHex(text);
  return waitForChild((records) => joinHex(records, 'read') === expectedHex || null, `bytes ${expectedHex}`);
}

/** P1: each key, as the bytes a terminal sends for it, reaches the child. */
export function runKeys(runtime) {
  return withPaneLab(runtime, {}, async (session, waitForChild) => {
    let sentText = '';
    for (const [keyName, bytes] of KEYS) {
      sentText += bytes;
      const expectedHex = toHex(sentText);
      await session.send(bytes);
      await session.waitForRecords(
        (records) => joinHex(records, 'input') === expectedHex || null, `the bytes of ${keyName}`);
    }
    await waitForBytes(waitForChild, sentText);
    await quit(session);
    return { scenario: 'p1' };
  });
}

/** P3: a marked paste of two lines reaches a child that asked for marks. */
export function runMarkedPaste(runtime) {
  return withPaneLab(runtime, { childArgs: ['--modes', 'bracketed-paste'] }, async (session, waitForChild) => {
    await session.waitForRecords(
      (records) => records.find((record) => record.kind === 'modes' && record.is_bracketed_paste),
      'bracketed paste in the pane');
    await session.send(MARKED_PASTE);
    await waitForBytes(waitForChild, MARKED_PASTE);
    await quit(session);
    return { scenario: 'p3' };
  });
}

/** P4: a child that never asks gets the lines typed, once the wait is over. */
export function runPasteAfterWait(runtime) {
  const labArgs = ['--paste-wait', String(PASTE_WAIT_MS)];
  return withPaneLab(runtime, { labArgs }, async (session, waitForChild) => {
    await session.send(MARKED_PASTE);
    await waitForBytes(waitForChild, TYPED_PASTE);
    const waitedMs = await session.waitForRecords(findWaitBeforeFirstWrite, 'the write of the paste');
    assert.ok(waitedMs >= PASTE_WAIT_MS - 1, `the paste went out ${waitedMs}ms after the start`);
    await quit(session);
    return { scenario: 'p4', waitedMs };
  });
}

function runOneEnd(runtime, kinship, end) {
  return withConnections(runtime.timeoutMs, (family) => {
    const childArgs = ['--connect', family.address, '--spawn-child', kinship];
    return withPaneLab(runtime, { childArgs }, async (session) => {
      await family.waitForStart('child');
      await family.waitForStart('grandchild');
      await end(session);
      await family.waitForEnd('child');
      await family.waitForEnd('grandchild');
      return {};
    });
  });
}

/**
 * P10: `q` and a panic both end the child and what it started. After a panic the lab has only
 * a fixed time to find other groups, so there the second process is in the child's own.
 */
export async function runEnds(runtime) {
  const afterQuit = await runOneEnd(runtime, 'own-group', quit);
  const afterPanic = await runOneEnd(runtime, 'attached', async (session) => {
    await session.send(`${COMMAND_KEY}!`);
    assert.notEqual(await session.waitForExit(), 0, 'a panic must not end with success');
  });
  return { scenario: 'p10', quit: afterQuit, panic: afterPanic };
}
```

Create `rig/iterm2/driver/labs/pane_lab.py`:

```python
"""The pane laboratory in iTerm2: keys, pastes, sizes and cleanup of a child in a pane."""

from __future__ import annotations

from collections.abc import Callable, Iterator, Sequence
from contextlib import contextmanager
from dataclasses import dataclass
from pathlib import Path
import shutil

from driver.cli_args import DriverRuntimeError
from driver.interactive_steps import ensure_iterm_window_focused, wait_for_session_exit_and_teardown
from driver.iterm_window import (
    GuestItermSession,
    SessionLaunchSpec,
    launch_iterm_session,
    resolve_session_geometry,
)
from driver.labs.support.guest_connections import GuestConnections, open_guest_connections
from driver.scenarios.runtime_context import ScenarioRuntimeContext
from driver.vnc_input import WindowGeometry, build_chord_tokens, build_drag_tokens
from driver.wait_helpers import poll_until, read_complete_jsonl_records, wait_for_probe_ready

Record = dict[str, object]

PASTED_TEXT = "first line\nsecond line"
TYPED_PASTE = b"first line\rsecond line"
MARKED_PASTE = b"\x1b[200~" + TYPED_PASTE + b"\x1b[201~"
# Counted from the start of the child, and a paste over VNC comes seconds later.
PASTE_WAIT_MS = 10_000

# Each key as VNC names it, with the bytes a child gets. Control with an arrow
# is left out: macOS keeps it for switching between spaces.
KEYS: tuple[tuple[list[str], bytes], ...] = (
    (["key", "a"], b"a"),
    (build_chord_tokens("b", ("shift",)), b"B"),
    (build_chord_tokens("c", ("ctrl",)), b"\x03"),
    (["key", "up"], b"\x1b[A"),
    (["key", "left"], b"\x1b[D"),
    (["key", "home"], b"\x1b[H"),
    (["key", "f5"], b"\x1b[15~"),
)
APPLICATION_CURSOR_KEYS: tuple[tuple[list[str], bytes], ...] = (
    (["key", "up"], b"\x1bOA"),
    (["key", "down"], b"\x1bOB"),
    (["key", "right"], b"\x1bOC"),
    (["key", "left"], b"\x1bOD"),
)
COMMAND_KEY = build_chord_tokens("]", ("ctrl",))


def join_bytes(records: Sequence[Record], kind: str) -> bytes:
    """Joins the bytes of every record of `kind`, which may have arrived in any pieces."""
    return bytes.fromhex("".join(str(record["hex"]) for record in records if record.get("kind") == kind))


def find_record(records: Sequence[Record], kind: str, **fields: object) -> Record | None:
    """Returns the first record of `kind` that has these fields."""
    return next(
        (
            record
            for record in records
            if record.get("kind") == kind and all(record.get(name) == value for name, value in fields.items())
        ),
        None,
    )


@dataclass(frozen=True)
class PaneLabSession:
    """One laboratory in one iTerm2 window, and the logs of it and of its child."""

    context: ScenarioRuntimeContext
    session: GuestItermSession
    geometry: WindowGeometry

    def lab_records(self) -> list[Record]:
        """Every record the laboratory logged so far."""
        return read_complete_jsonl_records(self.session.host_log_path)

    def child_records(self) -> list[Record]:
        """Every record the child logged so far."""
        return read_complete_jsonl_records(Path(f"{self.session.host_log_path}.child-1"))

    def wait_for(self, condition: Callable[[], object], description: str) -> object:
        """Waits until `condition` returns something."""
        return poll_until(condition, self.context.timeout_seconds, description)

    def send_key(self, tokens: Sequence[str]) -> None:
        """Presses one key, or one chord."""
        self.context.vnc.run_tokens(tokens)

    def paste(self, text: str) -> None:
        """Pastes with the menu key of the terminal, as a person does."""
        self.context.vm.write_guest_clipboard(text)
        modifiers = self.context.vnc.calibrate_modifiers(self.context.vm)
        self.send_key(build_chord_tokens("v", (modifiers.command_key,)))

    def quit(self) -> dict[str, object]:
        """Ends the child and the laboratory, and checks what the terminal got back."""
        self.send_key([*COMMAND_KEY, "key", "q"])
        return self.finish(is_panic=False)

    def finish(self, is_panic: bool) -> dict[str, object]:
        """Waits for the end of the laboratory. Modes that are still on are an error."""
        exit_outcome = wait_for_session_exit_and_teardown(self.session, self.context.timeout_seconds)
        if (exit_outcome["exitCode"] != 0) != is_panic:
            raise DriverRuntimeError(
                f"The laboratory ended with {exit_outcome}.", "Read its log and the failure screenshot.",
            )
        return exit_outcome


@contextmanager
def open_pane_lab(
    context: ScenarioRuntimeContext, label: str, arguments: Sequence[str],
) -> Iterator[PaneLabSession]:
    """Starts the laboratory, waits until its child reads, and keeps both logs."""
    session = launch_iterm_session(
        context.vm,
        SessionLaunchSpec(
            context.next_session_id(label),
            context.guest_program_path,
            [*arguments, *context.extra_args],
            context.tmux_mode,
            context.get_guest_tmux_config_path_from_mode(context.tmux_mode),
        ),
    )
    try:
        wait_for_probe_ready(session.host_log_path, context.timeout_seconds, session.host_exit_path)
        geometry = resolve_session_geometry(context.vm, session, context.timeout_seconds)
        ensure_iterm_window_focused(context.vm, context.vnc, geometry, context.timeout_seconds)
        lab = PaneLabSession(context, session, geometry)
        lab.wait_for(lambda: find_record(lab.child_records(), "ready"), "a ready child")
        yield lab
    finally:
        _archive_logs(context, session)


def _archive_logs(context: ScenarioRuntimeContext, session: GuestItermSession) -> None:
    if context.artifact_dir is None:
        return
    context.artifact_dir.mkdir(parents=True, exist_ok=True)
    for log_path in session.host_log_path.parent.glob(f"{session.host_log_path.name}*"):
        shutil.copy2(log_path, context.artifact_dir / log_path.name)


def _send_keys(lab: PaneLabSession, keys: Sequence[tuple[list[str], bytes]]) -> None:
    expected = b""
    for tokens, key_bytes in keys:
        expected += key_bytes
        lab.send_key(tokens)
        lab.wait_for(
            lambda: join_bytes(lab.lab_records(), "input") == expected, f"{key_bytes!r} in the laboratory",
        )
    lab.wait_for(lambda: join_bytes(lab.child_records(), "read") == expected, f"{expected!r} in the child")


def run_keys(context: ScenarioRuntimeContext) -> dict[str, object]:
    """P1: letters, control, arrow and function keys arrive as the bytes of the table"""
    with open_pane_lab(context, "p1", []) as lab:
        _send_keys(lab, KEYS)
        return {"scenario": "p1", **lab.quit()}


def run_application_cursor_keys(context: ScenarioRuntimeContext) -> dict[str, object]:
    """P2: arrow keys for a child that asked for application cursor keys"""
    with open_pane_lab(context, "p2", ["--", "--modes", "application-cursor"]) as lab:
        lab.wait_for(
            lambda: find_record(lab.lab_records(), "modes", is_application_cursor=True), "the mode in the pane",
        )
        _send_keys(lab, APPLICATION_CURSOR_KEYS)
        return {"scenario": "p2", **lab.quit()}


def run_marked_paste(context: ScenarioRuntimeContext) -> dict[str, object]:
    """P3: two lines arrive as one paste, with nothing outside its marks"""
    with open_pane_lab(context, "p3", ["--", "--modes", "bracketed-paste"]) as lab:
        lab.wait_for(
            lambda: find_record(lab.lab_records(), "modes", is_bracketed_paste=True), "the mode in the pane",
        )
        lab.paste(PASTED_TEXT)
        lab.wait_for(lambda: join_bytes(lab.child_records(), "read") == MARKED_PASTE, "the marked paste")
        return {"scenario": "p3", **lab.quit()}


def check_paste_wait(records: Sequence[Record]) -> int:
    """Returns how long after the start of the child the paste went out."""
    start, write = find_record(records, "start"), find_record(records, "write")
    if start is None or write is None:
        raise DriverRuntimeError("The laboratory logged no write.", "Read its log.")
    waited_ms = int(str(write["at_ms"])) - int(str(start["at_ms"]))
    # Both times are cut to whole milliseconds.
    if waited_ms < PASTE_WAIT_MS - 1:
        raise DriverRuntimeError(f"The paste went out after {waited_ms} ms.", "Read the log of the laboratory.")
    return waited_ms


def run_paste_after_wait(context: ScenarioRuntimeContext) -> dict[str, object]:
    """P4: a child that never asks gets the lines typed, once the wait is over"""
    with open_pane_lab(context, "p4", ["--paste-wait", str(PASTE_WAIT_MS)]) as lab:
        lab.paste(PASTED_TEXT)
        poll_until(
            lambda: join_bytes(lab.child_records(), "read") == TYPED_PASTE,
            context.timeout_seconds + PASTE_WAIT_MS / 1000,
            "the typed paste",
        )
        return {"scenario": "p4", "waitedMs": check_paste_wait(lab.lab_records()), **lab.quit()}


def run_resize(context: ScenarioRuntimeContext) -> dict[str, object]:
    """P6: dragging a corner of the window gives the child its new size"""
    with open_pane_lab(context, "p6", []) as lab:
        geometry = lab.geometry
        scale = geometry.backing_scale
        right = geometry.window_x_pt + geometry.window_width_pt - 2.0
        bottom = geometry.window_y_pt + geometry.window_height_pt - 2.0
        lab.send_key(
            build_drag_tokens(
                (int(right * scale), int(bottom * scale)),
                (int((right - 140.0) * scale), int((bottom - 100.0) * scale)),
            )
        )

        def _find_common_size() -> tuple[object, object] | None:
            # A window can pass through several sizes on its way.
            resizes = [record for record in lab.lab_records() if record.get("kind") == "resize"]
            sizes = [record for record in lab.child_records() if record.get("kind") == "size"]
            if not resizes or len(sizes) < 2:
                return None
            wanted, found = ((record["columns"], record["rows"]) for record in (resizes[-1], sizes[-1]))
            return wanted if wanted == found else None

        size = lab.wait_for(_find_common_size, "the new size in the child")
        return {"scenario": "p6", "size": size, **lab.quit()}


def run_ends(context: ScenarioRuntimeContext) -> dict[str, object]:
    """P10: quitting and a panic both leave nothing behind"""
    quit_outcome = _run_one_end(context, "p10_quit", "own-group", PaneLabSession.quit)
    # The lab is gone right after its panic, and its last drop has a fixed time
    # to find other groups. The child's own group needs no finding.
    panic_outcome = _run_one_end(context, "p10_panic", "attached", _panic)
    return {"scenario": "p10", "quit": quit_outcome, "panic": panic_outcome}


def _panic(lab: PaneLabSession) -> dict[str, object]:
    # The exclamation mark needs its physical Shift.
    lab.send_key([*COMMAND_KEY, *build_chord_tokens("1", ("shift",))])
    return lab.finish(is_panic=True)


def _run_one_end(
    context: ScenarioRuntimeContext,
    label: str,
    kinship: str,
    end: Callable[[PaneLabSession], dict[str, object]],
) -> dict[str, object]:
    family: GuestConnections
    with open_guest_connections(context.vm, label, context.timeout_seconds) as family:
        arguments = ["--", "--connect", family.address, "--spawn-child", kinship]
        with open_pane_lab(context, label, arguments) as lab:
            for role in ("child", "grandchild"):
                family.wait_for_start(role)
            exit_outcome = end(lab)
            for role in ("child", "grandchild"):
                family.wait_for_end(role)
            return exit_outcome


DEFAULT_SCENARIO = "all"
SCENARIOS = {
    "p1": run_keys,
    "p2": run_application_cursor_keys,
    "p3": run_marked_paste,
    "p4": run_paste_after_wait,
    "p6": run_resize,
    "p10": run_ends,
}
IN_ALL = tuple(SCENARIOS)
TMUX_MODES = {name: (None, "stock", "full") for name in SCENARIOS}
```

Create `rig/iterm2/driver/labs/support/guest_connections.py`:

```python
"""Sees the start and the end of processes inside the guest.

Each process holds one connection open for as long as it lives, and says who it
is in the first line. A listener in the guest writes what it sees into the
shared directory, so the end of a process is seen however it ended.
"""

from __future__ import annotations

from collections.abc import Iterator
from contextlib import contextmanager

from driver.tart_vm import GUEST_SHARED_ROOT, TartVmSession
from driver.wait_helpers import poll_until, read_complete_jsonl_records

# Listens until its log is deleted, which the host does at the end of a session.
LISTENER_SCRIPT = """import json, os, selectors, socket, sys
log_path = sys.argv[1]
def write(record):
    with open(log_path, "a") as log:
        log.write(json.dumps(record) + "\\n")
server = socket.create_server(("127.0.0.1", 0))
selector = selectors.DefaultSelector()
selector.register(server, selectors.EVENT_READ, None)
write({"kind": "listening", "address": "127.0.0.1:%d" % server.getsockname()[1]})
while os.path.exists(log_path):
    for key, _ in selector.select(0.2):
        if key.data is None:
            connection, _ = server.accept()
            selector.register(connection, selectors.EVENT_READ, {"text": b"", "role": None})
            continue
        try:
            received = key.fileobj.recv(4096)
        except OSError:
            received = b""
        process = key.data
        process["text"] += received
        if process["role"] is None and b"\\n" in process["text"]:
            process["role"] = process["text"].split()[0].decode()
            write({"kind": "started", "role": process["role"]})
        if not received:
            selector.unregister(key.fileobj)
            key.fileobj.close()
            write({"kind": "ended", "role": process["role"]})
"""


class GuestConnections:
    """What the listener has seen so far."""

    def __init__(self, vm: TartVmSession, label: str, timeout_seconds: float) -> None:
        self._log_path = vm.shared_dir / f"{label}.connections.jsonl"
        self._timeout_seconds = timeout_seconds
        self.address = ""

    def open(self, vm: TartVmSession) -> None:
        """Starts the listener and waits for its address."""
        script_name = "_connections.py"
        (vm.shared_dir / script_name).write_text(LISTENER_SCRIPT, encoding="utf-8")
        self._log_path.touch()
        guest_log = f"{GUEST_SHARED_ROOT}/{self._log_path.name}"
        vm.exec_guest(
            f'nohup python3 "{GUEST_SHARED_ROOT}/{script_name}" "{guest_log}" >/dev/null 2>&1 &'
        )
        self.address = str(self._wait_for("listening")["address"])

    def close(self) -> None:
        """Deletes the log, which ends the listener."""
        self._log_path.unlink(missing_ok=True)

    def _wait_for(self, kind: str, role: str | None = None) -> dict[str, object]:
        def _find() -> dict[str, object] | None:
            records = read_complete_jsonl_records(self._log_path)
            return next(
                (
                    record
                    for record in records
                    if record.get("kind") == kind and (role is None or record.get("role") == role)
                ),
                None,
            )

        return poll_until(_find, self._timeout_seconds, f"{role or 'the listener'} to be {kind}")

    def wait_for_start(self, role: str) -> None:
        """Waits until the process that calls itself `role` has connected."""
        self._wait_for("started", role)

    def wait_for_end(self, role: str) -> None:
        """Waits until the system has closed the connection of `role`."""
        self._wait_for("ended", role)


@contextmanager
def open_guest_connections(
    vm: TartVmSession, label: str, timeout_seconds: float,
) -> Iterator[GuestConnections]:
    """Runs a listener in the guest for as long as the block lasts."""
    connections = GuestConnections(vm, label, timeout_seconds)
    try:
        connections.open(vm)
        yield connections
    finally:
        connections.close()
```

- [ ] **Step 4: Run them again**

Run the three commands of Step 2.

Expected: PASS, 3, 3 and 9 tests.

- [ ] **Step 5: Run the scenarios in xterm.js, alone and through tmux**

Run:

```sh
just xterm pane_lab
just xterm-tmux stock pane_lab
just xterm-tmux full pane_lab
```

Expected: each prints a report with `"ok": true` for P1 to P12, through tmux for
P1 to P4, P6 and P10. P13 is for Windows only.

- [ ] **Step 6: Commit, push and read the Windows report**

```sh
git add Cargo.lock crates/avandar-tui-pty rig/xterm rig/orca rig/iterm2
git commit -m "test(pty): add pane_lab and its scenarios"
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
gh run download "$run" --name windows-event-logs --dir target/windows-event-logs
grep -rhoE '"(sentHex|childHex)":"[0-9a-f]+"' target/windows-event-logs/labs/pane_lab
```

Expected: every job succeeds. The last command prints `sentHex` and `childHex` of
P2: the four arrows as the pane sent them on Windows, and as the child got them.
A value that starts with `1b4f41` has `ESC O A`, and one that starts with
`1b5b41` has `ESC [ A`. Task 10 writes them down.

### Task 10: Finish

**Files:**

- Change: `docs/pty.md`, `docs/architecture.md`, `docs/terminals.md`, `docs/specs/avandar-tui-pty.md`
- Delete: `docs/plans/m7-pty-pane.md`

- [ ] **Step 1: Write the docs**

The launch, process and resize rules are in `docs/specs/avandar-tui-pty.md`
on the planning base. Verify each against the landed encoding API and its
tests before the corresponding task. Carry these rules into `docs/pty.md`
and the crate docs. Keep the spec current through the last commit.

- Under **The pane**, require an absolute resolved directory before lookup.
  The Windows extension list defaults when unset or when it yields no
  endings. Keep the exact Unix locale list.
- Under the environment rules and **What a child starts with** in
  `docs/pty.md`, qualify `inherited` and both allowlists. Omit ambient
  `AVANDAR_TUI_PTY_*` names in both modes using platform case rules.
  Explicit app settings survive except for the exact transport names
  used by that launch. Descendants can inherit the resulting variables.
- In the Windows script section of both documents describe the setting
  added only for `.cmd` and `.bat`. If `NoDefaultCurrentDirectoryInExePath`
  is absent add `1`. Preserve any existing value, including `0`. Presence
  skips implicit current-directory lookup. `PATH` still applies and `.\`
  explicitly names a local program. Descendants inherit the setting.
  For script and working directory shorten a verbatim drive path only
  when it identifies the same object. Return `Unsupported` before spawn
  for lossy conversion or any working directory still starting with `\\`.
  Explain that scripts may reparse `%*`, including `set ARGS=%*`, and
  delayed expansion can replace `!NAME!` in an argument. Keep these
  qualifications alongside the argument tests and the script rustdoc.
- Under **Process life**, require a readable Linux PID 1 and the session
  leader. A different owner of PID 1 or effective UID zero is sufficient
  for the user-visibility check. Otherwise require the last `/proc` mount
  itself to show every user. Missing `hidepid`, `off`, `0`, `noaccess` or `1`
  permits enumeration. For `invisible` or `2` require the exempt group
  (`gid`, default 0) among effective or supplementary groups and the full
  identity `gid_map`. Treat any other mode, unreadable required evidence,
  unreadable live entry or timeout as uncertain. Only a vanished entry
  may be skipped. Retain the two looks and the group test.
- Under **Size**, specify a retry on the next equal size after failure
  for that child, followed by `false` after success. Extend the P6 row
  for X, T, I and W with Task 9's cursor, history and console checks.
- Under **What a child starts with** in `docs/pty.md` state that on
  macOS and Linux `portable-pty` supplies `SHELL` even when
  `with_excluded_names` left it out. Retain the distinction between the
  resolved list and what the child receives.

In the row "Arrow keys" of the table in `docs/terminals.md`, the Windows cell
says what the report of Task 9 has. If one of its two values starts with
`1b5b41`, write `ESC [ A` in its place.

In `docs/pty.md`, replace:

```markdown
The crate cannot start a child yet. What is here needs none: every decision a
pane makes about bytes, cells and endings, as code that can be tested without a
process, a clock or a terminal.
```

with:

````markdown
A `Pane` is one child on a terminal of its own. The app calls it and draws what
it has: a pane never blocks the app's loop, never draws and never asks for a
redraw. Every decision about bytes, waits, cells and endings is separate from
it, as code that can be tested without a process, a clock or a terminal.

## Around one child

```text
app -> Pane -> queue -> writer thread -> the child's terminal
                 ^                              |
                 +-- replies -- reader thread <-+
                                     |
                                   screen -> app
                 observer thread: waits for the exit, then looks what is left
```

- **Three threads per child**, and no more. They are made before the child is,
  so a failure leaves no child behind without them. Closing a console may take
  long, so on Windows a fourth, short one does that.
- **`Pane` holds no lock while it waits.** The screen, the queue and the child
  each have a lock of their own, and no thread takes a second one of these.
- **The screen outlives the child.** `spawn` on a pane whose child has ended
  puts the next one below the rows of the last one.
- **Only the latest child may write to the screen.** The reader of an older one
  still empties its terminal, because a program that cannot write cannot end,
  but what it reads is dropped.
- **An app learns that something happened by asking.** `output_count` grows with
  every piece of output, so one comparison per turn of the loop is enough.
````

In `docs/pty.md`, replace:

```markdown
  them, so a marker inside the text is harmless.
```

with:

```markdown
  them, so a marker inside the text is harmless.

## Input in order

All input goes through one queue, `pane/queue.rs`. It decides from the time and
the child's modes what to do next, and the writer thread only does it. So every
rule about order is tested with made-up times.

- **A sequence is never interrupted.** Its writes and the waits between them go
  out without anything in between, also not a key or a second sequence. An app
  that types a prompt and then submits it relies on that.
- **A tracked sequence has exactly one result**: `Written`, `PartlySent` or
  `NotSent`. When a child ends, everything that still waits is settled first,
  so the app never waits for a result that cannot come.
- **`Written` means that the terminal took it.** What the child did with it is
  its own business. An app that needs to know reads the screen.
- **A paste may wait for the child.** A program asks for bracketed paste when its
  input line is ready. A paste before that, in the first seconds of a child,
  waits for it, and what was typed after it waits behind it.
- **Errors of the threads are kept**, and `take_error` hands them out one by one.
  They never hold what was typed.
```

In `docs/pty.md`, replace:

```markdown
## When a child ends
```

with:

```markdown
## Ending a child

What a pane must end is more than its child: the programs a shell started, and
those that left the shell's group. The difficult part is to know that nothing is
left, without ever sending a signal to a stranger.

| | macOS and Linux | Windows |
| --- | --- | --- |
| What belongs to the pane | Every process in the child's session | Every process in the pane's job |
| How it is counted | `ps` on macOS, `/proc` on Linux, and a test of the child's group | The job counts |
| Hang up | `SIGHUP` to each group | The console is closed |
| Terminate | `SIGTERM` to each group | Only time |
| Kill | `SIGKILL` to each group | The job is closed |

- **The child's id is kept until the end.** The observer sees an exit without
  collecting the child, so the id cannot be given to another process while a
  signal may still go to it. The child is collected once nothing is left. One
  lock in `shutdown/ownership.rs` is held for each signal, each look and the
  collection, so a signal can never follow the collection.
- **"Nothing is left" takes two looks.** A list of processes is not read in one
  instant, and a process can start another one behind the reader's back.
- **A system that gives no answer is not taken for an exit.** The error is then
  `CleanupUncertain`, and the same call can be made again. A list that hides
  something is no answer: one without the child, which is in it until it is
  collected, and one of a Linux that shows its users only their own processes.
- **A slow answer is better than none.** On a busy machine `ps` can take longer
  than a whole second. A look in a shutdown may use what is left of its stage.
- **A drop is short and makes no claim.** It hangs up, waits a moment and kills.
  The observer goes on behind it, with more time for each look, because nobody
  waits for it any more. An app that wants to know calls `shutdown`.

A program that makes a session of its own has left the pane on purpose, and is
neither counted nor signalled.

### A job before the first instruction

`portable-pty` starts a Windows child that already runs, so a process it starts
at once would not be in the job. The console prevents that: it lets no program
connect before its terminal has answered two questions. The pane is that
terminal, so `pane/child/windows.rs` puts the child into both jobs first and
starts to answer after that. If that takes 500 ms, the child is ended and `spawn`
returns `Contain`.

There are two jobs because `win32job` cannot end one. Closing the last handle of
the inner job ends its processes, and the outer one can still be asked how many
there are.

## When a child has ended
```

In `docs/pty.md`, replace:

```markdown
## Tests

Layers 1 and 2 of [testing.md](testing.md). Nothing here writes to a terminal.
Most rules that differ per platform are data or arguments, so they are tested on
every platform.
```

with:

````markdown
## The labs

`echo_input` is a child that writes down everything that reaches it, and can
start a second process, hold a connection open for as long as it lives, or never
read. `pane_lab` is a pane with a status line around one child, by default an
`echo_input` of its own. Both are examples of the crate, and
`pane_lab --help` lists the commands behind Ctrl+].

```sh
cargo run -p avandar-tui-pty --example pane_lab
cargo run -p avandar-tui-pty --example pane_lab -- --inherit --child bash
```

## Tests

All layers of [testing.md](testing.md).

- **Rules** are tested without a child, and those that differ per platform are
  data or arguments, so each is tested on every platform.
- **Ownership** is tested with a system made of a script, which can answer in
  every order, also in those a real one shows once a year.
- **Real children** are `echo_input`s. A test sees the end of each process through
  a connection of its own, and never by the word of the crate. The tests start
  the example, so they need `cargo test -p avandar-tui-pty`: with `--lib` or
  `--test` alone cargo does not build it.
- **No test measures the machine.** A shutdown that must succeed has two minutes
  for its last stage, and a start that the crate refuses as too late is tried
  again. What has a fixed limit, such as a drop, is judged by what follows it.
- **In terminals**, the scenarios P1 to P13 of `pane_lab` send keys and pastes
  through the outer terminal, change its size, and end the lab in every way.
  What they found is in [terminals.md](terminals.md#a-child-in-a-pane).
````

In `docs/architecture.md`, replace:

```markdown
| `avandar-tui-pty` | Embedded terminal panes, key encoding, child supervision | portable-pty, vt100, tui-term |
```

with:

```markdown
| `avandar-tui-pty` | Embedded terminal panes, key encoding, child supervision | portable-pty, vt100 |
```

In `docs/architecture.md`, extend the existing workspace dependency
row in place. Keep any other uses added since then.

```markdown
| `rustix` | Safe Unix system calls for process groups behind `avandar-tui-tasks`'s `process` feature, reads in the mouse laboratory, and observing and ending pane sessions on macOS and Linux. |
```

In `docs/architecture.md`, before:

```markdown
| `vt100` | The emulator behind a terminal pane, and optional mouse surfaces over one, enabled by the mouse crate's `vt100` feature. |
```

add:

```markdown
| `portable-pty` | A terminal for a child of a pane, and the start of that child: a pseudo-terminal on macOS and Linux, a pseudo-console on Windows. |
| `win32job` | Windows only: the jobs that hold a pane's child and everything it starts, without `unsafe` code here. |
```

In `docs/architecture.md`, replace:

```markdown
[Terminal panes](pty.md): what a child gets, what it has drawn, and what follows
when it ends. So far the crate starts no child. Everything in it is a decision
that needs no process: keys and pastes as bytes, the child's variables, the
program to start, the output scanner and the emulator behind `PaneScreen`, and
`PaneSupervisor`.
```

with:

```markdown
[Terminal panes](pty.md): a child on a terminal of its own, its input in order,
what it has drawn, and an end that leaves no process behind. `Pane` is the
crate's one stateful type and has three threads per child. What it decides is
in modules that need no process: keys and pastes as bytes, the child's
variables, the program to start, the queue of writes, the output scanner and the
emulator behind `PaneScreen`, the stages of a shutdown, and `PaneSupervisor`.
```

In `docs/architecture.md`, after:

```markdown
| `ratatui`, `crossterm` | Cells, styles, text and the key event |
```

add:

```markdown
| `portable-pty` | Opens the terminal and starts the child, in `pane/child.rs` only. Private too. |
| `rustix` | macOS and Linux: sees an exit without collecting the child, and signals its groups |
| `win32job` | Windows: the two jobs of a child |
```

In `docs/architecture.md`, replace:

```markdown
It is not published and not in the umbrella until a pane can be started, drawn
and ended.
```

with:

```markdown
It is not published and not in the umbrella until a pane can also be drawn.
```

In `docs/architecture.md`, replace:

```markdown
  glue layer over existing ecosystem crates (`portable-pty`, `vt100`, and
  `tui-term` in `avandar-tui-pty`, `tui-tree-widget` or `nucleo-matcher` in
```

with:

```markdown
  glue layer over existing ecosystem crates (`portable-pty` and `vt100` in
  `avandar-tui-pty`, `tui-tree-widget` or `nucleo-matcher` in
```

In `docs/terminals.md`, replace:

```markdown
| Embedded terminals | Children run under ConPTY, not a Unix pseudo-terminal. There is no login shell to resolve aliases through. |
```

with:

```markdown
| Embedded terminals | Children run under ConPTY, not a Unix pseudo-terminal. There is no login shell to resolve aliases through. See [A child in a pane](#a-child-in-a-pane). |
```

In `docs/terminals.md`, replace:

```markdown
| Stopping a child and its descendants | Unix process groups do not exist. A job object does the same work. |
```

with:

```markdown
| Stopping a child and its descendants | Unix process groups do not exist. A job object does the same work, and no process can leave it. |
```

In `docs/terminals.md`, before:

```markdown
## The capability probe
```

add:

```markdown
### A child in a pane

What a child of `avandar-tui-pty` gets, measured with the scenarios P1 to P13 of
`pane_lab`: in xterm.js on all three platforms, on macOS and Linux also through
tmux with both configurations, and in Orca and iTerm2 as the last row says.

| Area | macOS and Linux | Windows |
| --- | --- | --- |
| Keys (P1) | The bytes of the [key table](pty.md#from-a-key-to-the-child), in every terminal and through tmux | The same bytes go to the console, and a program that reads key events gets each key as one |
| Arrow keys for a child that asked for application cursor keys (P2) | The pane sees the request and sends `ESC O A` | The pane sends `ESC O A`, and the child gets `ESC O A` |
| Bracketed paste (P3) | The pane sees the request. The child gets one marked paste, with the line break as `CR`. | The console passes the request on, and the child gets the same bytes |
| Paste for a child that never asks (P4) | Typed once the wait since its start is over, the line break as Enter | The same, as key events |
| Questions (P5) | The cursor's position, the kind of terminal and both colors are answered | The position and the kind are answered. The questions about colors stay in the console. |
| A new size (P6) | One size per change, cursor row visible, displaced main rows at the end of history | Record the console's output after the change and the same screen and history checks |
| What outlives the child (P11) | A process in a group of its own. The end of a shell hangs up only the group in front. | Every process. The end of the child ends none of the others. |
| What outlives the app | A process that ignores the hang-up | Nothing |
| Keys the terminal keeps | iTerm2 never sees Control with an arrow: macOS switches spaces with it. Orca is sent the bytes of each key, because its command line has no keys. | None of those tried |

In Orca, P1, P3, P4 and P10 run. In iTerm2, alone and through tmux with both
configurations, P1 to P4, P6 and P10.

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

Expected: all succeed. Require every passing test from Task 8. If one
fails, fix what it reports, then run all of them again.

- [ ] **Step 3: Run the terminal layers**

Layers 3 and 4, on this machine and in the Linux container:

```sh
just xterm pane_lab
just xterm-tmux stock pane_lab
just xterm-tmux full pane_lab
just linux ./rig/xterm/run.sh pane_lab
just linux ./rig/xterm/run-tmux.sh stock pane_lab
just linux ./rig/xterm/run-tmux.sh full pane_lab
```

Layer 5, in Orca, and layer 6, in the virtual machine with iTerm2:

```sh
just orca pane_lab
just iterm2 pane_lab
just iterm2 --tmux stock pane_lab
just iterm2 --tmux full pane_lab
```

Expected: P1 to P12 in xterm.js, P1, P3, P4 and P10 in Orca, and P1 to P4, P6 and
P10 in iTerm2 all pass. Layer 7 is CI in Step 5, with P1 to P13. If a terminal
gives other bytes than the table in `docs/terminals.md` says, the table is
corrected and the scenario asserts what was measured.

- [ ] **Step 4: Delete this plan**

Run: `git rm docs/plans/m7-pty-pane.md`

- [ ] **Step 5: Commit, push and read CI**

```sh
git add docs/pty.md docs/architecture.md docs/terminals.md docs/specs/avandar-tui-pty.md
git commit -m "docs(pty): describe a child in a pane"
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: every job succeeds, and `run_labs.mjs` lists `pane_lab` on each
platform.

Landing gives `m7-pty-render` a pane to draw. No app uses the crate before that.

---

## Only when a Windows proof fails

Each of these tasks belongs to one row of the table in Task 4. Skip them when
that table sends you to none. A task done from here is followed by Task 4 again,
from its Step 2, and by one line in the pty spec's table of proofs that names the
route taken.

### Task 11: Only if proof 1 fails: `cmd.exe` waits at the door

The child that starts is always `cmd.exe`, and its first command waits for a
line. The pane sends that line once both jobs hold `cmd.exe`. So nothing rests on
the console's own order any more.

It costs something, which goes into `docs/pty.md` and the rustdoc of
`Pane::child_pid` when this route is taken:

- Every program then has the limits of a script: no line break in an argument,
  and 8,191 UTF-16 units for the whole line.
- `child_pid` names `cmd.exe`, and the pane counts one process more.
- The pane's first row is empty, because the console shows the sent line.

`set/p` waits, and not `pause`, because `pause` may throw away a key that came
before it. Neither command has a space or a quote in it, so `portable-pty` adds
nothing.

**Files:**

- Change: `crates/avandar-tui-pty/src/lookup/cmd_shim.rs`, `crates/avandar-tui-pty/src/lookup/cmd_shim/tests.rs`, `crates/avandar-tui-pty/src/pane/launch.rs`, `crates/avandar-tui-pty/src/pane/launch/tests.rs`, `crates/avandar-tui-pty/src/pane/child.rs`, `crates/avandar-tui-pty/src/pane/child/windows.rs`, `crates/avandar-tui-pty/src/pane/child/tests/containment.rs`, `crates/avandar-tui-pty/src/pane/child/tests/lifetime.rs`

- [ ] **Step 1: Change the tests**

A program's line goes through `cmd.exe` once and a script's twice. The proof now
counts three processes, and holds the child back for longer than any console
waits.

In `crates/avandar-tui-pty/src/lookup/cmd_shim/tests.rs`, replace:

```rust
fn round_trip(arguments: &[&str]) -> Vec<String> {
    let given: Vec<OsString> = arguments.iter().map(OsString::from).collect();
    let line = build_command_line(Path::new(SCRIPT), &given).expect("cmd.exe can carry these");
    parse_arguments(&pass_through_cmd(&pass_through_cmd(&line)))
```

with:

```rust
fn round_trip(arguments: &[&str], target: Target) -> Vec<String> {
    let given: Vec<OsString> = arguments.iter().map(OsString::from).collect();
    let line =
        build_command_line(Path::new(SCRIPT), &given, target).expect("cmd.exe can carry these");
    let once = pass_through_cmd(&line);
    parse_arguments(&match target {
        Target::Program => once,
        Target::Script => pass_through_cmd(&once),
    })
```

In `crates/avandar-tui-pty/src/lookup/cmd_shim/tests.rs`, replace:

```rust
fn every_argument_survives_both_passes_and_the_parser() {
```

with:

```rust
fn every_argument_survives_each_pass_and_the_parser() {
```

In `crates/avandar-tui-pty/src/lookup/cmd_shim/tests.rs`, replace:

```rust
    let parsed = round_trip(&arguments);

    assert_eq!(parsed.first().map(String::as_str), Some(SCRIPT));
    assert_eq!(&parsed[1..], arguments);
```

with:

```rust
    for target in [Target::Program, Target::Script] {
        let parsed = round_trip(&arguments, target);

        assert_eq!(parsed.first().map(String::as_str), Some(SCRIPT));
        assert_eq!(&parsed[1..], arguments, "{target:?}");
    }
```

In `crates/avandar-tui-pty/src/lookup/cmd_shim/tests.rs`, replace:

```rust
    let line = build_command_line(Path::new(SCRIPT), &[]).expect("a script");
```

with:

```rust
    let line = build_command_line(Path::new(SCRIPT), &[], Target::Script).expect("a script");
```

In `crates/avandar-tui-pty/src/lookup/cmd_shim/tests.rs`, replace:

```rust
    match build_command_line(Path::new(SCRIPT), &[argument.into()]) {
```

with:

```rust
    match build_command_line(Path::new(SCRIPT), &[argument.into()], Target::Script) {
```

In `crates/avandar-tui-pty/src/lookup/cmd_shim/tests.rs`, replace:

```rust
        build_command_line(Path::new(SCRIPT), &[argument]),
```

with:

```rust
        build_command_line(Path::new(SCRIPT), &[argument], Target::Program),
```

In `crates/avandar-tui-pty/src/pane/launch/tests.rs`, replace:

```rust
use crate::PaneEnvironment;
```

with:

```rust
use crate::{PaneEnvironment, lookup::cmd_shim::Target};
```

In `crates/avandar-tui-pty/src/pane/launch/tests.rs`, replace:

```rust
    let launch = wrap_script(script, Path::new("windows")).expect("a line cmd.exe can carry");
```

with:

```rust
    let launch = wrap_in_cmd(script, Target::Script, Path::new("windows"))
        .expect("a line cmd.exe can carry");
```

In `crates/avandar-tui-pty/src/pane/launch/tests.rs`, replace:

```rust
        ["/D", "/V:OFF", "/S", "/C", "%AVANDAR_TUI_PTY_COMMAND%"]
```

with:

```rust
        [
            "/D",
            "/V:OFF",
            "/S",
            "/C",
            "set/pAVANDAR_TUI_PTY_GATE=&%AVANDAR_TUI_PTY_COMMAND%"
        ]
```

In `crates/avandar-tui-pty/src/pane/child/tests/containment.rs`, replace:

```rust
use super::*;
use crate::test_support::temp_directory::TempDirectory;

const NUM_STARTS: usize = 200;
```

with:

```rust
use super::*;

const NUM_STARTS: usize = 200;

/// `cmd.exe`, the program and what the program started.
const ALL_THREE: Look = Look::Something(3);
```

In `crates/avandar-tui-pty/src/pane/child/tests/containment.rs`, replace:

```rust
    let mut num_refused = 0;
    for number in 0..NUM_STARTS {
```

with:

```rust
    for number in 0..NUM_STARTS {
```

In `crates/avandar-tui-pty/src/pane/child/tests/containment.rs`, replace:

```rust
        let note_refusal = || {
            assert!(!family.has_visitor(), "start {number} ran before its job");
            num_refused += 1;
        };
        let started = start_in_time(|| start(&launch, SIZE), note_refusal);
```

with:

```rust
        let started = start(&launch, SIZE)
            .unwrap_or_else(|error| panic!("start {number}: {error}: {error:?}"));
```

In `crates/avandar-tui-pty/src/pane/child/tests/containment.rs`, replace:

```rust
        assert_eq!(stand.look(), Look::Something(2), "start {number}");
```

with:

```rust
        assert_eq!(stand.look(), ALL_THREE, "start {number}");
```

In `crates/avandar-tui-pty/src/pane/child/tests/containment.rs`, replace:

```rust
    // Past the test's own capture, so that a green run shows the number too. It
    // depends on the machine, so nothing fails over it.
    let _ = writeln!(
        std::io::stderr(),
        "{num_refused} starts were refused for being late, and {NUM_STARTS} were held"
    );
}

#[test]
fn a_child_runs_nothing_before_it_is_held() {
```

with:

```rust
}

/// The console waits for its terminal for three seconds at most.
#[test]
fn a_child_runs_nothing_before_it_is_held_however_long_that_takes() {
```

In `crates/avandar-tui-pty/src/pane/child/tests/containment.rs`, replace:

```rust
    let check = || {
        assert!(
            !family.has_visitor(),
            "the child ran before its job held it"
        );
    };
    let delay = Duration::from_millis(300);
    let started = start_in_time(|| start_with_delay(&launch, SIZE, delay), check);
    check();

```

with:

```rust
    let started = start_with_delay(&launch, SIZE, Duration::from_secs(4)).expect("a child");

```

In `crates/avandar-tui-pty/src/pane/child/tests/containment.rs`, replace:

```rust
    assert_eq!(stand.look(), Look::Something(2));
```

with:

```rust
    assert_eq!(stand.look(), ALL_THREE);
```

In `crates/avandar-tui-pty/src/pane/child/tests/containment.rs`, delete:

```rust

#[test]
fn a_child_that_is_held_too_late_is_ended() {
    let directory = TempDirectory::new("late");
    let program = directory.join("echo_input.exe");
    std::fs::copy(echo_input(), &program).expect("a copy");
    let family = Family::new();
    let command = PaneCommand::new(&program).with_arguments(["--connect", &family.address()]);
    let launch = Launch::resolve(&command).expect("a program");

    let result = start_with_delay(&launch, SIZE, Duration::from_millis(600));

    assert!(matches!(result, Err(PtyError::Contain { source: None })));
    // Windows deletes no program that is still running.
    wait_for("the end of the child", || {
        std::fs::remove_file(&program).is_ok().then_some(())
    });
    assert!(!family.has_visitor(), "the child ran");
}
```

In `crates/avandar-tui-pty/src/pane/child/tests/lifetime.rs`, replace:

```rust
        assert_eq!(child.process_id, stand.process_id);
```

with:

```rust
        // On Windows the pane's child is the `cmd.exe` around the program.
        assert_eq!(child.process_id == stand.process_id, cfg!(unix));
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-pty`

Expected: FAIL to compile, with ``unresolved import `crate::lookup::cmd_shim::Target` ``.

- [ ] **Step 3: Write the door**

In `crates/avandar-tui-pty/src/lookup/cmd_shim.rs`, replace:

```rust
//! The line `cmd.exe` gets for a `.cmd` or `.bat`.
//!
//! The text goes through `cmd.exe` twice, for the script's line and for the
//! script's own `%*`, and then through the program's argument parser. The line
//! travels in a variable, which `cmd.exe` replaces once without looking for
//! variables in the result, so a percent sign needs nothing.
```

with:

```rust
//! The line `cmd.exe` gets for a program or a script.
//!
//! The text goes through `cmd.exe` once for a program, and twice for a
//! `.cmd` or `.bat`, whose own `%*` is a second line. Then comes the program's
//! argument parser. The line travels in a variable, which `cmd.exe` replaces
//! once without looking for variables in the result, so a percent sign needs
//! nothing.
```

In `crates/avandar-tui-pty/src/lookup/cmd_shim.rs`, replace:

```rust
/// The line that runs `script` with exactly these `arguments`.
```

with:

```rust
/// What the line starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Program,
    Script,
}

impl Target {
    /// A quote inside an argument. It closes the quoted part, stands alone, and
    /// opens the next part. Each pass through `cmd.exe` takes one layer of
    /// carets.
    const fn quote(self) -> &'static str {
        match self {
            Self::Program => r#""\^"""#,
            Self::Script => r#""\^^^"""#,
        }
    }
}

/// The line that runs `program` with exactly these `arguments`.
```

In `crates/avandar-tui-pty/src/lookup/cmd_shim.rs`, replace:

```rust
pub fn build_command_line(script: &Path, arguments: &[OsString]) -> Result<String, PtyError> {
    let mut line = quote_for_cmd(to_text(script.to_str())?)?;
    for argument in arguments {
        line.push(' ');
        line.push_str(&quote_for_cmd(to_text(argument.to_str())?)?);
```

with:

```rust
pub fn build_command_line(
    program: &Path,
    arguments: &[OsString],
    target: Target,
) -> Result<String, PtyError> {
    let mut line = quote_for_cmd(to_text(program.to_str())?, target)?;
    for argument in arguments {
        line.push(' ');
        line.push_str(&quote_for_cmd(to_text(argument.to_str())?, target)?);
```

In `crates/avandar-tui-pty/src/lookup/cmd_shim.rs`, replace:

```rust
            what: "a command script with a line this long",
```

with:

```rust
            what: "a command line this long on Windows",
```

In `crates/avandar-tui-pty/src/lookup/cmd_shim.rs`, replace:

```rust
        what: "a command script with text that is not Unicode",
```

with:

```rust
        what: "an argument that is not Unicode on Windows",
```

In `crates/avandar-tui-pty/src/lookup/cmd_shim.rs`, replace:

```rust
/// before a quote, so they are doubled there and at the end. A quote closes the
/// quoted part, stands alone as `\^^^"`, of which each pass through `cmd.exe`
/// takes one layer of carets, and opens the next part.
fn quote_for_cmd(argument: &str) -> Result<String, PtyError> {
    if argument.contains(['\0', '\r', '\n']) {
        return Err(PtyError::Unsupported {
            what: "a command script with a line break or a zero byte",
```

with:

```rust
/// before a quote, so they are doubled there and at the end.
fn quote_for_cmd(argument: &str, target: Target) -> Result<String, PtyError> {
    if argument.contains(['\0', '\r', '\n']) {
        return Err(PtyError::Unsupported {
            what: "a line break or a zero byte in an argument on Windows",
```

In `crates/avandar-tui-pty/src/lookup/cmd_shim.rs`, replace:

```rust
                quoted.push_str("\"\\^^^\"\"");
```

with:

```rust
                quoted.push_str(target.quote());
```

In `crates/avandar-tui-pty/src/pane/launch.rs`, replace:

```rust
/// Hands a command script to `cmd.exe`. Refuses a program that would run
/// without the console, because the pane could not hold it.
#[cfg(windows)]
fn prepare_for_platform(launch: Launch) -> Result<Launch, PtyError> {
    use crate::lookup::windows_programs::{is_command_script, is_console_program};

    if is_command_script(&launch.program) {
        let launch = prepare_script(launch)?;
        let system_root = std::env::var_os("SystemRoot").ok_or(PtyError::ProgramNotFound)?;
        return wrap_script(launch, Path::new(&system_root));
```

with:

```rust
/// Hands every program to `cmd.exe`, which waits until the pane holds it.
/// Refuses a program that would run without the console, because its end would
/// not be the end of `cmd.exe`.
#[cfg(windows)]
fn prepare_for_platform(launch: Launch) -> Result<Launch, PtyError> {
    use crate::lookup::{
        cmd_shim::Target,
        windows_programs::{is_command_script, is_console_program},
    };

    let system_root = std::env::var_os("SystemRoot").ok_or(PtyError::ProgramNotFound)?;
    if is_command_script(&launch.program) {
        let launch = prepare_script(launch)?;
        return wrap_in_cmd(launch, Target::Script, Path::new(&system_root));
```

In `crates/avandar-tui-pty/src/pane/launch.rs`, replace:

```rust
        Ok(launch)
```

with:

```rust
        wrap_in_cmd(launch, Target::Program, Path::new(&system_root))
```

In `crates/avandar-tui-pty/src/pane/launch.rs`, replace:

```rust
/// The variable that carries a script's whole line past the quoting that
```

with:

```rust
/// The variable that carries the whole line past the quoting that
```

In `crates/avandar-tui-pty/src/pane/launch.rs`, replace:

```rust
/// after `/S /C` comes the line, which `cmd.exe` reads from the variable.
#[cfg(any(windows, test))]
fn wrap_script(launch: Launch, system_root: &Path) -> Result<Launch, PtyError> {
    let line = crate::lookup::cmd_shim::build_command_line(&launch.program, &launch.arguments)?;
```

with:

```rust
/// after `/S /C` come two commands. The first one waits for a line, which is the
/// pane's sign to go on. The second one is the line in the variable. There is
/// no space or quote in them, so nothing is added to them on the way.
#[cfg(any(windows, test))]
fn wrap_in_cmd(
    launch: Launch,
    target: crate::lookup::cmd_shim::Target,
    system_root: &Path,
) -> Result<Launch, PtyError> {
    use crate::lookup::cmd_shim::build_command_line;

    let line = build_command_line(&launch.program, &launch.arguments, target)?;
    let mut launch = launch;
    launch.variables.retain(|(name, _)| !name.eq_ignore_ascii_case(OsStr::new("AVANDAR_TUI_PTY_GATE")));
```

Only this fallback uses the gate name. Keep `prepare_script` inside the script
branch. Recheck the exact names used for both programs and scripts in Task 4.

In `crates/avandar-tui-pty/src/pane/launch.rs`, replace:

```rust
        arguments: ["/D", "/V:OFF", "/S", "/C", "%AVANDAR_TUI_PTY_COMMAND%"]
            .map(OsString::from)
            .to_vec(),
```

with:

```rust
        arguments: [
            "/D",
            "/V:OFF",
            "/S",
            "/C",
            "set/pAVANDAR_TUI_PTY_GATE=&%AVANDAR_TUI_PTY_COMMAND%",
        ]
        .map(OsString::from)
        .to_vec(),
```

In `crates/avandar-tui-pty/src/pane/child.rs`, replace:

```rust
/// `delay` holds the child back on Windows for a test of the time limit.
```

with:

```rust
/// `delay` holds the child back on Windows for a test.
```

In `crates/avandar-tui-pty/src/pane/child.rs`, replace:

```rust
    let writer = master
```

with:

```rust
    #[cfg_attr(not(windows), expect(unused_mut, reason = "Windows opens a gate"))]
    let mut writer = master
```

In `crates/avandar-tui-pty/src/pane/child.rs`, replace:

```rust
    let (processes, exit_waiter) = containment.hold(child, terminal.clone())?;
```

with:

```rust
    let (processes, exit_waiter) = containment.hold(child, terminal.clone(), &mut writer)?;
```

In `crates/avandar-tui-pty/src/pane/child/windows.rs`, replace:

```rust
//! a job would never be in one. The console closes that gap. It answers its
//! first program only after its terminal has answered two questions, for the
//! cursor and for the kind of terminal. The pane is that terminal, and its
//! reader starts only after the child is in both jobs.

use std::time::{Duration, Instant};
```

with:

```rust
//! a job would never be in one. So what starts is always `cmd.exe`, and its
//! first command waits for a line. The pane sends that line once both jobs hold
//! `cmd.exe`, and only then does it start the program.

use std::{
    io::{self, Write},
    time::{Duration, Instant},
};
```

In `crates/avandar-tui-pty/src/pane/child/windows.rs`, replace:

```rust
/// Newer consoles give up on their terminal: after one second at the earliest.
const TIME_LIMIT: Duration = Duration::from_millis(500);
```

with:

```rust
/// The line `cmd.exe` waits for: an empty one.
const GO_ON: &[u8] = b"\r";
```

In `crates/avandar-tui-pty/src/pane/child/windows.rs`, replace:

```rust
/// Two jobs that wait for a child, and until when it must be in them.
pub struct Containment {
    jobs: Jobs,
    deadline: Instant,
```

with:

```rust
/// Two jobs that wait for a child.
pub struct Containment {
    jobs: Jobs,
```

In `crates/avandar-tui-pty/src/pane/child/windows.rs`, replace:

```rust
    /// Called before anything else of a start, because the time counts from
    /// there.
    pub fn begin(delay: Duration) -> Result<Self, PtyError> {
        let deadline = Instant::now() + TIME_LIMIT;
```

with:

```rust
    pub fn begin(delay: Duration) -> Result<Self, PtyError> {
```

In `crates/avandar-tui-pty/src/pane/child/windows.rs`, replace:

```rust
        Ok(Self {
            jobs,
            deadline,
            delay,
        })
    }

    /// Puts `child` into both jobs, or ends it.
```

with:

```rust
        Ok(Self { jobs, delay })
    }

    /// Puts `child` into both jobs and lets it go on through `writer`, or ends
    /// it.
```

In `crates/avandar-tui-pty/src/pane/child/windows.rs`, replace:

```rust
    ) -> Result<(SystemProcesses, ExitWaiter), PtyError> {
        std::thread::sleep(self.delay);
        let held = child.as_raw_handle().map(|process| self.jobs.hold(process));
        let is_in_time = Instant::now() < self.deadline;
        match held {
            Some(Ok(())) if is_in_time => Ok(SystemProcesses::new(child, self.jobs, terminal)),
            held => {
```

with:

```rust
        writer: &mut dyn Write,
    ) -> Result<(SystemProcesses, ExitWaiter), PtyError> {
        std::thread::sleep(self.delay);
        let held = child
            .as_raw_handle()
            .ok_or_else(|| io::ErrorKind::NotFound.into())
            .and_then(|process| self.jobs.hold(process))
            .and_then(|()| writer.write_all(GO_ON))
            .and_then(|()| writer.flush());
        match held {
            Ok(()) => Ok(SystemProcesses::new(child, self.jobs, terminal)),
            Err(error) => {
```

In `crates/avandar-tui-pty/src/pane/child/windows.rs`, replace:

```rust
                    source: held.and_then(Result::err),
```

with:

```rust
                    source: Some(error),
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-pty`

Expected: PASS, as many tests as before.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-pty/src
git commit -m "fix(pty): hold a Windows child at the door until its job has it"
```

### Task 12: Only if proof 3 fails: a paste as key records

A console finds keys in the escape sequences it reads, and could take a marker
for one. It also takes key records, which name a character, and passes them on as
they are.

**Files:**

- Create: `crates/avandar-tui-pty/src/pane/console_input.rs`
- Change: `crates/avandar-tui-pty/src/pane.rs`, `crates/avandar-tui-pty/src/pane/child/tests.rs`, and in Task 7 `crates/avandar-tui-pty/src/pane/writer.rs`

- [ ] **Step 1: Write the records, with their tests, and send them in the proof**

Create `crates/avandar-tui-pty/src/pane/console_input.rs`:

```rust
//! A marked paste as the key records a Windows console asks its terminal for.
//!
//! The console reads escape sequences to find keys in them. A record names the
//! character and is passed on as it is.

use std::fmt::Write as _;

const PASTE_START: &[u8] = b"\x1b[200~";

/// `bytes` as this platform's terminal takes them.
pub fn to_terminal_bytes(bytes: Vec<u8>) -> Vec<u8> {
    if cfg!(windows) {
        paste_to_key_records(&bytes).unwrap_or(bytes)
    } else {
        bytes
    }
}

/// One record for each UTF-16 unit of a write with a marked paste in it. `None`
/// for any other write.
fn paste_to_key_records(bytes: &[u8]) -> Option<Vec<u8>> {
    let has_paste = bytes
        .windows(PASTE_START.len())
        .any(|part| part == PASTE_START);
    let text = std::str::from_utf8(bytes).ok().filter(|_| has_paste)?;
    let records = text
        .encode_utf16()
        .fold(String::new(), |mut records, unit| {
            // No key and no scan code, the unit, pressed, no modifiers, once.
            // Writing to a string cannot fail.
            let _ = write!(records, "\x1b[0;0;{unit};1;0;1_");
            records
        });
    Some(records.into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_marked_paste_becomes_one_record_for_each_unit() {
        let expected = concat!(
            "\x1b[0;0;27;1;0;1_",
            "\x1b[0;0;91;1;0;1_",
            "\x1b[0;0;50;1;0;1_",
            "\x1b[0;0;48;1;0;1_",
            "\x1b[0;0;48;1;0;1_",
            "\x1b[0;0;126;1;0;1_",
            "\x1b[0;0;97;1;0;1_",
            "\x1b[0;0;55357;1;0;1_",
            "\x1b[0;0;56424;1;0;1_",
        );

        assert_eq!(
            paste_to_key_records("\x1b[200~a\u{1f468}".as_bytes()),
            Some(expected.as_bytes().to_vec())
        );
    }

    #[test]
    fn keys_and_unmarked_pastes_stay_as_they_are() {
        for bytes in [&b"one\rtwo"[..], b"\x1b[A", b"\xff\x1b[200~"] {
            assert_eq!(paste_to_key_records(bytes), None, "{bytes:?}");
        }
    }
}
```

In `crates/avandar-tui-pty/src/pane.rs`, replace:

```rust
mod command;
```

with:

```rust
mod command;
mod console_input;
```

In `crates/avandar-tui-pty/src/pane/child/tests.rs`, replace:

```rust
    PaneColors, PaneCommand, PaneModes, ShutdownSettings,
```

with:

```rust
    PaneColors, PaneCommand, PaneModes, ShutdownSettings,
    pane::console_input::to_terminal_bytes,
```

In `crates/avandar-tui-pty/src/pane/child/tests.rs`, replace:

```rust
        writer.write_all(bytes).expect("a terminal");
```

with:

```rust
        let bytes = to_terminal_bytes(bytes.to_vec());
        writer.write_all(&bytes).expect("a terminal");
```

- [ ] **Step 2: Run the tests**

Run: `cargo test -p avandar-tui-pty console_input`

Expected: PASS, 2 tests. Whether a console passes the records on is what Task 4
then shows.

- [ ] **Step 3: Commit**

```sh
git add crates/avandar-tui-pty/src
git commit -m "fix(pty): send a marked paste to a Windows console as key records"
```

- [ ] **Step 4: After Task 7, send them from the writer too**

`writer.rs` exists from Task 7 on. Make this change there, before that task's
commit.

In `crates/avandar-tui-pty/src/pane/writer.rs`, replace:

```rust
use super::{
```

with:

```rust
use super::{
    console_input::to_terminal_bytes,
```

In `crates/avandar-tui-pty/src/pane/writer.rs`, replace:

```rust
                let result = write_all(target, &bytes);
```

with:

```rust
                let result = write_all(target, &to_terminal_bytes(bytes));
```

### Task 13: Only if proof 4 fails: one variable for each argument

The whole line in one variable is replaced by one variable for the script and one
for each argument. The text is the same, but `cmd.exe` splits the line before it
replaces them.

If Task 11 was done too, `wrap_in_cmd` takes the place of `wrap_script` here: put
the variables behind `set/pAVANDAR_TUI_PTY_GATE=&` in the last argument, each one
as an argument of its own. Keep the gate handling in that case. Replace
only the numbered names actually referenced. Prove that an explicit
unnumbered name and a number beyond the last part survive. Repeat the
Task 4 collision and search tests with this command format.

**Files:**

- Change: `crates/avandar-tui-pty/src/lookup/cmd_shim.rs`, `crates/avandar-tui-pty/src/lookup/cmd_shim/tests.rs`, `crates/avandar-tui-pty/src/pane/launch.rs`, `crates/avandar-tui-pty/src/pane/launch/tests.rs`

- [ ] **Step 1: Change the tests**

In `crates/avandar-tui-pty/src/lookup/cmd_shim/tests.rs`, replace:

```rust
    let line = build_command_line(Path::new(SCRIPT), &given).expect("cmd.exe can carry these");
    parse_arguments(&pass_through_cmd(&pass_through_cmd(&line)))
```

with:

```rust
    let parts = build_command_parts(Path::new(SCRIPT), &given).expect("cmd.exe can carry these");
    parse_arguments(&pass_through_cmd(&pass_through_cmd(&parts.join(" "))))
```

In `crates/avandar-tui-pty/src/lookup/cmd_shim/tests.rs`, replace:

```rust
    let line = build_command_line(Path::new(SCRIPT), &[]).expect("a script");

    assert_eq!(line, format!("\"{SCRIPT}\""));
```

with:

```rust
    let parts = build_command_parts(Path::new(SCRIPT), &[]).expect("a script");

    assert_eq!(parts, [format!("\"{SCRIPT}\"")]);
```

In `crates/avandar-tui-pty/src/lookup/cmd_shim/tests.rs`, replace:

```rust
    match build_command_line(Path::new(SCRIPT), &[argument.into()]) {
```

with:

```rust
    match build_command_parts(Path::new(SCRIPT), &[argument.into()]) {
```

In `crates/avandar-tui-pty/src/lookup/cmd_shim/tests.rs`, replace:

```rust
        build_command_line(Path::new(SCRIPT), &[argument]),
```

with:

```rust
        build_command_parts(Path::new(SCRIPT), &[argument]),
```

In `crates/avandar-tui-pty/src/pane/launch/tests.rs`, replace:

```rust
fn a_script_is_run_by_cmd_with_its_line_in_a_variable() {
```

with:

```rust
fn a_script_is_run_by_cmd_with_each_part_of_its_line_in_a_variable() {
```

In `crates/avandar-tui-pty/src/pane/launch/tests.rs`, replace:

```rust
        ["/D", "/V:OFF", "/S", "/C", "%AVANDAR_TUI_PTY_COMMAND%"]
    );
    assert_eq!(launch.directory, Path::new("work"));
    assert_eq!(
        launch.variables[1],
        (
            OsString::from(COMMAND_VARIABLE),
            OsString::from("\"dir with space/tool.cmd\" \"100%\" \"a b\"")
        )
```

with:

```rust
        [
            "/D",
            "/V:OFF",
            "/S",
            "/C",
            "%AVANDAR_TUI_PTY_COMMAND_0%",
            "%AVANDAR_TUI_PTY_COMMAND_1%",
            "%AVANDAR_TUI_PTY_COMMAND_2%"
        ]
    );
    assert_eq!(launch.directory, Path::new("work"));
    let carried = [
        ("AVANDAR_TUI_PTY_COMMAND_0", "\"dir with space/tool.cmd\""),
        ("AVANDAR_TUI_PTY_COMMAND_1", "\"100%\""),
        ("AVANDAR_TUI_PTY_COMMAND_2", "\"a b\""),
    ];
    assert_eq!(
        launch.variables[1..],
        carried.map(|(name, value)| (OsString::from(name), OsString::from(value)))
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-pty`

Expected: FAIL to compile, with ``cannot find function `build_command_parts` ``.

- [ ] **Step 3: Write the variables**

In `crates/avandar-tui-pty/src/lookup/cmd_shim.rs`, replace:

```rust
/// The line that runs `script` with exactly these `arguments`.
```

with:

```rust
/// The parts of the line that runs `script` with exactly these `arguments`. In
/// the line, one space stands between them.
```

In `crates/avandar-tui-pty/src/lookup/cmd_shim.rs`, replace:

```rust
pub fn build_command_line(script: &Path, arguments: &[OsString]) -> Result<String, PtyError> {
    let mut line = quote_for_cmd(to_text(script.to_str())?)?;
    for argument in arguments {
        line.push(' ');
        line.push_str(&quote_for_cmd(to_text(argument.to_str())?)?);
    }
    if line.encode_utf16().count() > MAX_LINE_UNITS {
```

with:

```rust
pub fn build_command_parts(script: &Path, arguments: &[OsString]) -> Result<Vec<String>, PtyError> {
    let mut parts = vec![quote_for_cmd(to_text(script.to_str())?)?];
    for argument in arguments {
        parts.push(quote_for_cmd(to_text(argument.to_str())?)?);
    }
    if parts.join(" ").encode_utf16().count() > MAX_LINE_UNITS {
```

In `crates/avandar-tui-pty/src/lookup/cmd_shim.rs`, replace:

```rust
    Ok(line)
```

with:

```rust
    Ok(parts)
```

In `crates/avandar-tui-pty/src/pane/launch.rs`, replace:

```rust
/// The variable that carries a script's whole line past the quoting that
/// `portable-pty` does to every argument.
```

with:

```rust
/// What the variables that carry a script's line are named, before their
/// number. They take each part of it past the quoting that `portable-pty` does
/// to every argument.
```

In `crates/avandar-tui-pty/src/pane/launch.rs`, replace:

```rust
/// after `/S /C` comes the line, which `cmd.exe` reads from the variable.
#[cfg(any(windows, test))]
fn wrap_script(launch: Launch, system_root: &Path) -> Result<Launch, PtyError> {
    let line = crate::lookup::cmd_shim::build_command_line(&launch.program, &launch.arguments)?;
    let mut variables = launch.variables;
    set_transport(&mut variables, COMMAND_VARIABLE, line.into());
    Ok(Launch {
        program: system_root.join("System32").join("cmd.exe"),
        arguments: ["/D", "/V:OFF", "/S", "/C", "%AVANDAR_TUI_PTY_COMMAND%"]
            .map(OsString::from)
            .to_vec(),
```

with:

```rust
/// after `/S /C` comes the line, one variable for each part of it.
#[cfg(any(windows, test))]
fn wrap_script(launch: Launch, system_root: &Path) -> Result<Launch, PtyError> {
    let parts = crate::lookup::cmd_shim::build_command_parts(&launch.program, &launch.arguments)?;
    let mut arguments: Vec<OsString> = ["/D", "/V:OFF", "/S", "/C"].map(OsString::from).to_vec();
    let mut variables = launch.variables;
    for (number, part) in parts.into_iter().enumerate() {
        let name = format!("{COMMAND_VARIABLE}_{number}");
        arguments.push(format!("%{name}%").into());
        set_transport(&mut variables, &name, part.into());
    }
    Ok(Launch {
        program: system_root.join("System32").join("cmd.exe"),
        arguments,
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-pty`

Expected: PASS, as many tests as before.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-pty/src
git commit -m "fix(pty): hand cmd.exe each argument in a variable of its own"
```

### Task 14: Only if proof 5 fails: the missing variable

**Files:**

- Change: `crates/avandar-tui-pty/src/pane/child/tests/scripts.rs` for one run, then `crates/avandar-tui-pty/src/env/defaults.rs`

- [ ] **Step 1: Find the name**

In `crates/avandar-tui-pty/src/pane/child/tests/scripts.rs`, replace:

```rust
    }
}
```

with:

```rust
    }
}

/// Names each of the app's variables that alone makes the script work. Not kept:
/// it is there to find a name.
#[test]
fn which_variable_is_missing() {
    let directory = create_shims();
    let is_known = |name: &OsString| {
        crate::DEFAULT_ENVIRONMENT_NAMES
            .iter()
            .any(|known| name.eq_ignore_ascii_case(known))
    };
    let helpful: Vec<OsString> = std::env::vars_os()
        .filter(|(name, _)| !is_known(name))
        .filter(|(name, value)| does_run(&directory, name, value))
        .map(|(name, _)| name)
        .collect();

    panic!("one of these is missing: {helpful:?}");
}

/// Whether the script starts the program. Its end without a line in the log is
/// an answer too.
fn does_run(directory: &TempDirectory, name: &OsString, value: &OsString) -> bool {
    let log = EchoLog::new(directory.join("search.jsonl"));
    let _ = std::fs::remove_file(log.path());
    let command = PaneCommand::new("path-shim")
        .with_arguments(["--exit", "0", "--log"])
        .with_arguments([log.path()])
        .with_environment(environment_with_path(directory.path()).with_variable(name, value));
    let mut stand = Stand::start(&command);
    stand.wait_for_exit();
    stand.finish();
    !log.records_of("start").is_empty()
}
```

- [ ] **Step 2: Run the search on Windows**

Commit and push as in Task 4, Step 3, with the message
`test(pty): find the variable a script needs`.

Expected: FAIL, with `one of these is missing:` and the names that alone make the
script work. An empty list means that two are needed together: add `SystemDrive`
to the command in `does_run` and search again.

- [ ] **Step 3: Add it**

Take the search out again with `git revert --no-edit HEAD`. Put the name at the
end of `names` in `WINDOWS` in `crates/avandar-tui-pty/src/env/defaults.rs`, into
the test of that list in `crates/avandar-tui-pty/src/env/tests.rs`, and into the
lists in the pty spec and in `docs/pty.md`.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p avandar-tui-pty env::`

Expected: PASS, 10 tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-pty/src docs/pty.md docs/specs/avandar-tui-pty.md
git commit -m "fix(pty): pass on the variable a command script needs"
```
