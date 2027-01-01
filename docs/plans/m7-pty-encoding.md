# `m7-pty-encoding` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** A new crate, `avandar-tui-pty`, with every decision a terminal pane
makes that needs no child: keys and pastes as bytes, the child's variables, the
program to start, what output becomes on a screen, and what follows an end.

**Architecture:** Output goes through a scanner that hands the emulator whole
characters and sequences only, so app text and a new size can come at any time.
One file feeds `vt100`. Readers see the text of the pane through `ScreenView`.
Rules that differ per
platform are data or arguments of pure functions, so every platform tests all of
them.

**Tech Stack:** Rust 1.88, edition 2024, ratatui 0.30, crossterm 0.29, vt100
0.16, unicode-segmentation 1, `avandar-tui-widgets` for the width of a character.

**Repository:** `AvandarLabs/avandar-tui-kit`, from `main`.

**Specs:** [roadmap, M7](../specs/roadmap.md#m7-avandar-tui-pty) and the pty
spec: [modules](../specs/avandar-tui-pty.md#modules),
[keys](../specs/avandar-tui-pty.md#keys),
[paste](../specs/avandar-tui-pty.md#paste),
[environment](../specs/avandar-tui-pty.md#environment),
[the screen](../specs/avandar-tui-pty.md#the-screen),
[queries](../specs/avandar-tui-pty.md#queries),
[supervision](../specs/avandar-tui-pty.md#supervision),
[a `.cmd` or `.bat` on Windows](../specs/avandar-tui-pty.md#a-cmd-or-bat-on-windows),
[errors](../specs/avandar-tui-pty.md#errors),
[test plan, layer 1](../specs/avandar-tui-pty.md#layer-1-pure).

---

## Before you start

Follow the [toolkit checks](README.md#toolkit-checks). The scanner needs
`m4-style` for the width of one decoded character. It does no portable
rewriting or document source mapping. No style correction is needed to
start. Verify the crate and its width contract on the prepared base.

```sh
test ! -e docs/plans/m4-style.md || exit 1
cargo test --locked -p avandar-tui-widgets --lib style::width::tests || exit 1
git grep -n 'pub fn cell_width' -- crates/avandar-tui-widgets/src     # one line
grep -nE '^vt100|^unicode-segmentation' Cargo.toml                    # two lines
grep -nE 'the umbrella crate: re-exports|plans/  |^## Public READMEs' docs/architecture.md   # three lines
```

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `avandar_tui_widgets::style::cell_width(text: &str) -> usize` counts the columns ratatui gives a text | `grep -rn -A1 'pub fn cell_width' crates/avandar-tui-widgets/src` | It is called in one place, `count_columns` in `screen/scanner.rs`. Adapt it there. |
| The widgets crate is a row of `[workspace.dependencies]` and pulls in nothing heavy without features | `grep -n 'avandar-tui-widgets' Cargo.toml` | Add the row: `avandar-tui-widgets = { path = "crates/avandar-tui-widgets", version = "0.1.0" }`, with the version the other rows of the toolkit's crates have |
| `vt100` and `unicode-segmentation` are rows of `[workspace.dependencies]` | The manifest check above prints two lines | Add `vt100 = "0.16"` or `unicode-segmentation = "1"` |
| Every crate has `[package.metadata.docs.rs]`, and its `lib.rs` has `#![cfg_attr(docsrs, feature(doc_cfg))]` | `grep -A2 docs.rs crates/ratatui-mouse/Cargo.toml; grep docsrs crates/ratatui-mouse/src/lib.rs` | Copy what `ratatui-mouse` has now into the manifest and `lib.rs` of Task 1 |
| `docs/architecture.md` lists the crates and the docs pages in one tree, and has the heading "Public READMEs and crate docs" | The architecture check above prints three lines | Put the rows and the section of Finish in the same places by hand |

## Interfaces

### Consumes

```rust
// avandar_tui_widgets::style
pub fn cell_width(text: &str) -> usize;

// vt100 0.16, in `screen/` only
impl Parser {
    pub fn new(rows: u16, cols: u16, scrollback_len: usize) -> Self;
    pub fn process(&mut self, bytes: &[u8]);
    pub fn screen(&self) -> &Screen;
    pub fn screen_mut(&mut self) -> &mut Screen;
}
```

### Produces

Every item is re-exported from the crate root. `#[must_use]` attributes and docs
are left out here. `PaneColors`, `PaneStatus` and `PaneExit` are part of this
slice because the replies and the supervisor use them.

`error` and `status`:

```rust
#[non_exhaustive]
#[derive(Debug)]
pub enum PtyError {
    OpenTerminal { source: Option<io::Error> },
    MissingDirectory,
    ProgramNotFound,
    Spawn { source: Option<io::Error> },
    Contain { source: Option<io::Error> },
    StillRunning {
        live_count: usize,
    },
    CleanupUncertain,
    ChildLost,
    NotRunning,
    WritesDropped {
        count: usize,
    },
    Read { source: io::Error },
    Write { source: io::Error },
    Resize { source: Option<io::Error> },
    Unsupported {
        what: &'static str,
    },
}

impl fmt::Display for PtyError { /* one sentence each */ }
impl std::error::Error for PtyError { /* `source` where there is one */ }

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaneStatus {
    Running,
    Exited(PaneExit),
    Unknown,
    Lost,
}

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaneExit {
    pub code: Option<u32>,
    pub signal: Option<i32>,
}

impl PaneExit {
    pub const fn is_success(&self) -> bool;
}
```

`env`:

```rust
#[derive(Clone, PartialEq, Eq)]
pub struct PaneEnvironment { /* private */ }

impl fmt::Debug for PaneEnvironment { /* ... */ }

impl Default for PaneEnvironment { /* ... */ }

impl PaneEnvironment {
    pub fn cleared() -> Self;
    pub fn inherited() -> Self;
    pub fn with_allowed_names<I>(self, names: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<OsString>;
    pub fn with_allowed_prefixes<I>(self, prefixes: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<OsString>;
    pub fn with_excluded_names<I>(self, names: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<OsString>;
    pub fn with_variable(self, name: impl Into<OsString>, value: impl Into<OsString>) -> Self;
    pub fn resolve<I>(&self, parent: I) -> Vec<(OsString, OsString)>
    where
        I: IntoIterator<Item = (OsString, OsString)>;
}

pub const DEFAULT_ENVIRONMENT_NAMES: &[&str];
pub const DEFAULT_ENVIRONMENT_PREFIXES: &[&str];
```

`cleared` and `inherited` are `const fn` in the code, and so are
`note_submitted` and `next_deadline` below, because the workspace's lints ask
for it. Nothing changes for a caller.

`keys`, `paste`, `screen` and `queries`:

```rust
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PaneModes {
    pub is_application_cursor: bool,
    pub is_bracketed_paste: bool,
}

pub fn key_to_bytes(key: &KeyEvent, modes: PaneModes) -> Option<Vec<u8>>;

pub fn paste_to_bytes(text: &str, modes: PaneModes) -> Vec<u8>;

pub trait PaneScreen {
    fn size(&self) -> Size;
    fn cell(&self, column: u16, row: u16) -> Option<PaneCell<'_>>;
    fn cursor(&self) -> Option<Position>;
    fn text(&self) -> String;
    fn is_row_wrapped(&self, row: u16) -> bool;
    fn is_alternate(&self) -> bool;
    fn rows_above_end(&self) -> usize;
    fn modes(&self) -> PaneModes;
}

#[non_exhaustive]
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct PaneCell<'a> {
    pub text: &'a str,
    pub style: Style,
    pub columns: u16,
}

impl fmt::Debug for PaneCell<'_> { /* ... */ }

impl<'a> PaneCell<'a> {
    pub const fn new(text: &'a str, style: Style, columns: u16) -> Self;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PaneColors {
    pub foreground: Option<Color>,
    pub background: Option<Color>,
}
```

`supervise`:

```rust
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SupervisorSettings {
    pub startup_grace: Duration,
    pub should_relaunch: bool,
}

impl Default for SupervisorSettings { /* the defaults above */ }

#[derive(Debug, Clone)]
pub struct PaneSupervisor<Id> { /* private */ }

impl<Id: Clone + Eq + Hash> PaneSupervisor<Id> {
    pub fn new(settings: SupervisorSettings) -> Self;
    pub fn note_spawned(&mut self, resumed: Option<Id>, now: Instant);
    pub fn note_submitted(&mut self);
    pub fn note_stopped(&mut self);
    pub fn observe(
        &mut self,
        status: Option<&PaneStatus>,
        is_refusal_proven: bool,
        now: Instant,
    ) -> Option<PaneEnding<Id>>;
    pub fn next_deadline(&self) -> Option<Instant>;
    pub fn refuse(&mut self, id: Id);
    pub fn was_refused(&self, id: &Id) -> bool;
}

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaneEnding<Id> {
    Close,
    Relaunch,
    RelaunchFresh {
        refused: Id,
    },
    StartupFailed,
    Lost,
}
```

Inside the crate, for the slices that start and draw a pane:

```rust
// screen/emulator.rs
pub struct AskedQuestion { pub question: Question, pub cursor: Position }
impl Emulator {
    pub fn new(size: Size, scrollback_rows: usize) -> Self;
    pub fn feed(&mut self, output: &[u8]) -> Vec<AskedQuestion>;
    pub fn write_app_text(&mut self, text: &Text<'_>);
    pub fn start_child(&mut self);
    pub fn resize(&mut self, size: Size) -> bool;
    pub fn size(&self) -> Size;
    pub fn modes(&self) -> PaneModes;
    pub fn view(&self) -> ScreenView<'_>;      // implements PaneScreen
    pub fn live_text(&mut self) -> String;
    pub fn scroll_by(&mut self, rows: i32) -> i32;
    pub fn scroll_to_start(&mut self);
    pub fn scroll_to_end(&mut self);
}

// queries.rs
impl Question {
    pub fn to_reply(self, cursor: Position, colors: PaneColors) -> Option<Vec<u8>>;
}

// screen/clusters.rs
pub struct CellRow<'a> { pub cells: Vec<PaneCell<'a>>, pub is_wrapped: bool }
pub struct Cluster { pub text: String, pub places: Vec<CellPlace> }
pub struct CellPlace { pub row: usize, pub column: u16, pub columns: u16 }
pub fn find_clusters(rows: &[CellRow<'_>]) -> Vec<Cluster>;
pub fn does_row_continue(row: &CellRow<'_>, next_row: &CellRow<'_>) -> bool;

// lookup.rs
pub enum FileKind { Missing, File, Executable }
pub struct ProgramSearch<'a> {
    pub directory: &'a Path,
    pub search_path: Option<&'a OsStr>,
    pub extensions: &'a [OsString],
}
impl ProgramSearch<'_> {
    pub fn find(&self, program: &OsStr, kind_of: impl Fn(&Path) -> FileKind) -> Option<PathBuf>;
}

// lookup/windows_programs.rs, on Windows and in tests
pub fn split_path_extensions(path_extensions: Option<&str>) -> Vec<OsString>;
pub fn is_command_script(program: &Path) -> bool;
pub fn is_console_program(file: &mut (impl Read + Seek)) -> io::Result<bool>;

// lookup/cmd_shim.rs, on Windows and in tests
pub fn build_command_line(script: &Path, arguments: &[OsString]) -> Result<String, PtyError>;
```

## Files

All under `crates/avandar-tui-pty/` unless the row says otherwise. Tests that
are longer than their module are in a file of their own, `<module>/tests.rs`.

| File | Create or change | What it holds |
| --- | --- | --- |
| `Cargo.toml`, `src/lib.rs`, `README.md` | Create | The crate, its re-exports, its first page |
| `src/error.rs` | Create | `PtyError` |
| `src/status.rs` | Create | `PaneStatus`, `PaneExit` |
| `src/env.rs`, `src/env/defaults.rs` | Create | `PaneEnvironment`, and the lists per platform as data |
| `src/keys.rs`, `src/paste.rs` | Create | The bytes for a key and a paste |
| `src/screen.rs` | Create | `PaneScreen`, `PaneCell`, `PaneModes` |
| `src/screen/scanner.rs` | Create | Cuts output into whole pieces and finds the questions |
| `src/queries.rs` | Create | `PaneColors`, the questions and their replies |
| `src/screen/emulator.rs` | Create | The only file that feeds `vt100` |
| `src/screen/emulator/tests.rs`, `src/screen/emulator/tests/edges.rs` | Create | Screen behavior, replacement cells and resizes |
| `src/screen/view.rs` | Create | The emulator's screen as a `PaneScreen` |
| `src/screen/app_text.rs` | Create | The app's styled text as output |
| `src/screen/clusters.rs` | Create | Which cells form one character |
| `src/lookup.rs`, `src/lookup/cmd_shim.rs`, `src/lookup/windows_programs.rs` | Create | The program to start, what Windows wants to know about it, and the line for `cmd.exe` |
| `src/supervise.rs` | Create | `PaneSupervisor` |
| `docs/pty.md` | Create | How the parts fit, and why |
| `docs/architecture.md` | Change | The rows of the crate and its section |

## Rules for this slice

- No child is started, no thread, and nothing is written to a terminal.
- The crate has `publish = false` and is not in the umbrella. `README.md` at the
  root gets its row when the crate joins the umbrella.
- Items that only a later slice uses are `pub` inside private modules. The
  module that has no user yet is marked `expect(dead_code)` in `lib.rs`. The
  slice that uses it removes the mark, and the compiler reminds it to.

---

### Task 1: The crate, `PtyError` and `PaneStatus`

**Files:**

- Create: `crates/avandar-tui-pty/Cargo.toml`, `crates/avandar-tui-pty/src/lib.rs`, `crates/avandar-tui-pty/src/error.rs`, `crates/avandar-tui-pty/src/status.rs`

- [x] **Step 1: Write the manifest, the root module and the failing tests**

Create `crates/avandar-tui-pty/Cargo.toml`:

```toml
[package]
name = "avandar-tui-pty"
description = "Terminal panes for ratatui apps: a child program in a pane, its keys, its screen, and its end."
readme = "README.md"
keywords = ["ratatui", "tui", "terminal", "pty"]
categories = ["command-line-interface"]
# Out of releases until a pane can be started, drawn and ended.
publish = false
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true
repository.workspace = true
homepage.workspace = true
authors.workspace = true

[package.metadata.docs.rs]
all-features = true
rustdoc-args = ["--cfg", "docsrs"]

[features]
default = []

[dependencies]
avandar-tui-widgets.workspace = true
crossterm.workspace = true
ratatui.workspace = true
unicode-segmentation.workspace = true
vt100.workspace = true

[lints]
workspace = true
```

Create `crates/avandar-tui-pty/src/lib.rs`:

```rust
//! Terminal panes for ratatui apps: a child program in a pane, with its keys,
//! its screen and its end.

#![cfg_attr(docsrs, feature(doc_cfg))]

mod error;
mod status;

pub use error::PtyError;
pub use status::{PaneExit, PaneStatus};
```

Create `crates/avandar-tui-pty/src/error.rs`:

```rust
#[cfg(test)]
mod tests {
    use std::error::Error as _;

    use super::*;

    fn every_error() -> Vec<PtyError> {
        let refused = || io::Error::from(io::ErrorKind::PermissionDenied);
        vec![
            PtyError::OpenTerminal {
                source: Some(refused()),
            },
            PtyError::MissingDirectory,
            PtyError::ProgramNotFound,
            PtyError::Spawn { source: None },
            PtyError::Contain { source: None },
            PtyError::StillRunning { live_count: 2 },
            PtyError::CleanupUncertain,
            PtyError::ChildLost,
            PtyError::NotRunning,
            PtyError::WritesDropped { count: 3 },
            PtyError::Read { source: refused() },
            PtyError::Write { source: refused() },
            PtyError::Resize { source: None },
            PtyError::Unsupported {
                what: "a program that is not for a console",
            },
        ]
    }

    #[test]
    fn every_error_reads_as_one_sentence_of_its_own() {
        let mut messages: Vec<String> = every_error().iter().map(ToString::to_string).collect();

        assert!(
            messages
                .iter()
                .all(|message| !message.is_empty() && !message.contains(['\n', '.']))
        );
        messages.sort_unstable();
        messages.dedup();
        assert_eq!(messages.len(), every_error().len());
    }

    #[test]
    fn counts_are_in_the_message() {
        let still_running = PtyError::StillRunning { live_count: 2 }.to_string();
        let dropped = PtyError::WritesDropped { count: 3 }.to_string();

        assert!(still_running.contains('2'), "{still_running}");
        assert!(dropped.contains('3'), "{dropped}");
    }

    #[test]
    fn the_system_error_is_the_source_when_there_is_one() {
        let num_sources = every_error()
            .iter()
            .filter(|error| error.source().is_some())
            .count();

        assert_eq!(num_sources, 3);
    }
}
```

Create `crates/avandar-tui-pty/src/status.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_code_zero_is_a_success() {
        let exit = |code, signal| PaneExit { code, signal };

        assert!(exit(Some(0), None).is_success());
        assert!(!exit(Some(1), None).is_success());
        assert!(!exit(None, Some(9)).is_success());
    }
}
```

- [x] **Step 2: Run them**

Run: `cargo test -p avandar-tui-pty`

Expected: FAIL to compile, with ``unresolved import `error::PtyError` ``.

- [x] **Step 3: Write both modules**

`Display` gives one sentence per variant and `source` the system's error.
Neither ever holds text that came from the app or the child.

In `crates/avandar-tui-pty/src/error.rs`, replace:

```rust
#[cfg(test)]
```

with:

```rust
//! What can go wrong with a pane.

use std::{fmt, io};

/// What went wrong with a pane. No variant and no message holds a program, an
/// argument, a directory, a variable or typed text.
#[non_exhaustive]
#[derive(Debug)]
pub enum PtyError {
    /// The system gave no pseudo-terminal.
    OpenTerminal {
        /// The system's error, when there was one.
        source: Option<io::Error>,
    },
    /// The directory to start in does not exist or is not a directory.
    MissingDirectory,
    /// The program is not in the child's `PATH`, or not at the path given.
    ProgramNotFound,
    /// The program was found and could not be started.
    Spawn {
        /// The system's error, when there was one.
        source: Option<io::Error>,
    },
    /// The child could not be put under the pane's control in time. It was
    /// ended before it ran.
    Contain {
        /// The system's error, when there was one.
        source: Option<io::Error>,
    },
    /// The child, or something it left on its terminal, is alive.
    StillRunning {
        /// How many processes were seen alive, at least.
        live_count: usize,
    },
    /// The system gave no clear answer whether anything is still alive.
    CleanupUncertain,
    /// Something else collected the child. What it left cannot be found.
    ChildLost,
    /// There is no child to write to.
    NotRunning,
    /// Untracked sequences did not get through before the child ended.
    WritesDropped {
        /// How many.
        count: usize,
    },
    /// Reading the child's output failed.
    Read {
        /// The system's error.
        source: io::Error,
    },
    /// Writing to the child failed.
    Write {
        /// The system's error.
        source: io::Error,
    },
    /// The child could not be told its new size.
    Resize {
        /// The system's error, when there was one.
        source: Option<io::Error>,
    },
    /// This platform cannot do it.
    Unsupported {
        /// What, in a few words.
        what: &'static str,
    },
}

impl fmt::Display for PtyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OpenTerminal { .. } => {
                formatter.write_str("the system could not open a pseudo-terminal")
            }
            Self::MissingDirectory => {
                formatter.write_str("the directory to start in does not exist")
            }
            Self::ProgramNotFound => formatter.write_str("the program to start was not found"),
            Self::Spawn { .. } => formatter.write_str("the program could not be started"),
            Self::Contain { .. } => formatter
                .write_str("the program could not be put under control in time and was ended"),
            Self::StillRunning { live_count } => {
                write!(
                    formatter,
                    "at least {live_count} of the pane's processes are still running"
                )
            }
            Self::CleanupUncertain => {
                formatter.write_str("the system did not say whether anything is still running")
            }
            Self::ChildLost => {
                formatter.write_str("the program ended and something else collected it")
            }
            Self::NotRunning => formatter.write_str("no program is running in the pane"),
            Self::WritesDropped { count } => {
                write!(
                    formatter,
                    "{count} writes did not reach the program before it ended"
                )
            }
            Self::Read { .. } => formatter.write_str("the program's output could not be read"),
            Self::Write { .. } => formatter.write_str("the program's input could not be written"),
            Self::Resize { .. } => {
                formatter.write_str("the program could not be told the pane's new size")
            }
            Self::Unsupported { what } => {
                write!(formatter, "this platform cannot start {what}")
            }
        }
    }
}

impl std::error::Error for PtyError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::OpenTerminal { source }
            | Self::Spawn { source }
            | Self::Contain { source }
            | Self::Resize { source } => source.as_ref().map(|error| error as _),
            Self::Read { source } | Self::Write { source } => Some(source),
            _ => None,
        }
    }
}

#[cfg(test)]
```

In `crates/avandar-tui-pty/src/status.rs`, replace:

```rust
#[cfg(test)]
```

with:

```rust
//! What is known about a child.

/// What is known about a child.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaneStatus {
    /// It runs.
    Running,
    /// The child ended with this status.
    Exited(PaneExit),
    /// The system could not say. The child may still be running.
    Unknown,
    /// Something else collected the child. How it ended is not known, and the
    /// pane never signals it again.
    Lost,
}

/// How a child ended.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaneExit {
    /// Its exit code. `None` when a signal ended it.
    pub code: Option<u32>,
    /// The signal that ended it. Always `None` on Windows.
    pub signal: Option<i32>,
}

impl PaneExit {
    /// Whether it ended by itself with code 0.
    #[must_use]
    pub const fn is_success(&self) -> bool {
        matches!(self.code, Some(0))
    }
}

#[cfg(test)]
```

- [x] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-pty`

Expected: PASS, 4 tests.

- [x] **Step 5: Commit**

```sh
git add Cargo.lock crates/avandar-tui-pty
git commit -m "feat(pty): add the crate with its errors and a child's status"
```

### Task 2: What a child starts with

**Files:**

- Create: `crates/avandar-tui-pty/src/env.rs`, `crates/avandar-tui-pty/src/env/defaults.rs`, `crates/avandar-tui-pty/src/env/tests.rs`
- Change: `crates/avandar-tui-pty/src/lib.rs`

- [ ] **Step 1: Write the failing tests**

The tests take the lists of either platform as an argument, so both are tested
everywhere.

In `crates/avandar-tui-pty/src/lib.rs`, replace:

```rust

mod error;
```

with:

```rust

mod env;
mod error;
```

In `crates/avandar-tui-pty/src/lib.rs`, replace:

```rust

pub use error::PtyError;
```

with:

```rust

pub use env::{DEFAULT_ENVIRONMENT_NAMES, DEFAULT_ENVIRONMENT_PREFIXES, PaneEnvironment};
pub use error::PtyError;
```

Create `crates/avandar-tui-pty/src/env.rs`:

```rust
#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-pty/src/env/tests.rs`:

```rust
use super::*;

const MARKER: &str = "zebra-marker";

fn pairs(variables: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
    variables
        .iter()
        .map(|(name, value)| (OsString::from(name), OsString::from(value)))
        .collect()
}

fn resolve(
    environment: &PaneEnvironment,
    platform: &PlatformVariables,
    parent: &[(&str, &str)],
) -> Vec<String> {
    environment
        .resolve_on(platform, pairs(parent))
        .into_iter()
        .map(|(name, value)| format!("{}={}", name.display(), value.display()))
        .collect()
}

#[test]
fn a_cleared_environment_has_the_default_names_and_nothing_else() {
    let parent = [
        ("SECRET_TOKEN", "x"),
        ("PATH", "/bin"),
        ("HOME", "/h"),
        ("LC_ALL", "C"),
        ("LC", "no"),
        ("TERM", "dumb"),
    ];

    assert_eq!(
        resolve(&PaneEnvironment::cleared(), &defaults::UNIX, &parent),
        ["HOME=/h", "LC_ALL=C", "PATH=/bin", "TERM=xterm-256color"]
    );
}

#[test]
fn names_and_prefixes_let_more_through() {
    let environment = PaneEnvironment::cleared()
        .with_allowed_names(["EDITOR"])
        .with_allowed_prefixes(["XDG_", ""]);
    let parent = [
        ("EDITOR", "vi"),
        ("EDITORS", "no"),
        ("XDG_DATA_HOME", "/d"),
        ("OTHER", "no"),
    ];

    assert_eq!(
        resolve(&environment, &defaults::UNIX, &parent),
        ["EDITOR=vi", "TERM=xterm-256color", "XDG_DATA_HOME=/d"]
    );
}

#[test]
fn an_inherited_environment_has_all_but_the_excluded_names_and_the_apps_terminal() {
    let environment = PaneEnvironment::inherited().with_excluded_names(["GIT_DIR"]);
    let parent = [("GIT_DIR", "x"), ("ANY", "1"), ("TERM", "tmux-256color")];

    assert_eq!(
        resolve(&environment, &defaults::UNIX, &parent),
        ["ANY=1", "TERM=xterm-256color"]
    );
}

#[test]
fn exclusion_wins_over_permission_and_covers_the_terminal_name() {
    let environment = PaneEnvironment::cleared()
        .with_allowed_names(["KEPT", "PATH"])
        .with_excluded_names(["PATH", "TERM"]);

    assert_eq!(
        resolve(
            &environment,
            &defaults::UNIX,
            &[("KEPT", "1"), ("PATH", "/bin")]
        ),
        ["KEPT=1"]
    );
}

#[test]
fn a_variable_wins_over_everything_and_the_last_value_wins() {
    let environment = PaneEnvironment::inherited()
        .with_excluded_names(["COLOR"])
        .with_variable("COLOR", "first")
        .with_variable("COLOR", "last")
        .with_variable("TERM", "xterm");

    assert_eq!(
        resolve(&environment, &defaults::UNIX, &[("COLOR", "parent")]),
        ["COLOR=last", "TERM=xterm"]
    );
}

#[test]
fn windows_compares_names_without_case_and_sets_no_terminal_name() {
    let environment = PaneEnvironment::cleared()
        .with_allowed_prefixes(["my_"])
        .with_excluded_names(["temp"])
        .with_variable("path", "C:\\new");
    let parent = [
        ("Path", "C:\\old"),
        ("SYSTEMROOT", "C:\\Windows"),
        ("Temp", "no"),
        ("MY_TOOL", "1"),
        ("Term", "cygwin"),
        ("SHELL", "no"),
    ];

    assert_eq!(
        resolve(&environment, &defaults::WINDOWS, &parent),
        ["MY_TOOL=1", "path=C:\\new", "SYSTEMROOT=C:\\Windows"]
    );
}

#[test]
fn names_no_program_could_be_given_are_left_out() {
    let parent = [("=C:", "C:\\"), ("", "empty"), ("A", "1")];

    assert_eq!(
        resolve(&PaneEnvironment::inherited(), &defaults::WINDOWS, &parent),
        ["A=1"]
    );
}

#[test]
fn the_public_lists_are_this_platforms() {
    let has_shell = DEFAULT_ENVIRONMENT_NAMES.contains(&"SHELL");

    assert!(DEFAULT_ENVIRONMENT_NAMES.contains(&"PATH"));
    assert_eq!(has_shell, cfg!(not(windows)));
    assert_eq!(
        DEFAULT_ENVIRONMENT_PREFIXES.contains(&"LC_"),
        cfg!(not(windows))
    );
    assert_eq!(PaneEnvironment::default(), PaneEnvironment::cleared());
}

#[test]
fn resolving_uses_the_list_of_this_platform() {
    let resolved = PaneEnvironment::cleared().resolve(pairs(&[("PATH", "p"), ("OTHER", "o")]));

    assert!(resolved.contains(&(OsString::from("PATH"), OsString::from("p"))));
    assert!(resolved.iter().all(|(name, _)| name != "OTHER"));
}

#[test]
fn debug_shows_counts_and_no_names_or_values() {
    let environment = PaneEnvironment::inherited()
        .with_allowed_names([MARKER])
        .with_allowed_prefixes([MARKER])
        .with_excluded_names([MARKER])
        .with_variable(MARKER, MARKER);

    let shown = format!("{environment:?} {environment:#?}");

    assert!(!shown.contains(MARKER), "{shown}");
    assert!(shown.contains("num_variables: 1"), "{shown}");
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-pty env::`

Expected: FAIL to compile, with ``unresolved imports
`env::DEFAULT_ENVIRONMENT_NAMES` ``.

- [ ] **Step 3: Write the environment**

Create `crates/avandar-tui-pty/src/env/defaults.rs`:

```rust
//! What a child gets by default, per platform.

/// How variables work on one platform.
pub(super) struct PlatformVariables {
    /// Names a cleared environment lets through.
    pub(super) names: &'static [&'static str],
    /// Prefixes it lets through.
    pub(super) prefixes: &'static [&'static str],
    /// What a program finds in `TERM`, when it looks there at all.
    pub(super) terminal_name: Option<&'static str>,
    /// Whether `Path` and `PATH` are one variable.
    pub(super) is_case_ignored: bool,
}

/// macOS and Linux.
pub(super) const UNIX: PlatformVariables = PlatformVariables {
    names: &["HOME", "PATH", "SHELL", "LANG", "USER", "TMPDIR"],
    prefixes: &["LC_"],
    terminal_name: Some("xterm-256color"),
    is_case_ignored: false,
};

/// Windows. Without `SystemRoot` a program cannot even load its libraries.
pub(super) const WINDOWS: PlatformVariables = PlatformVariables {
    names: &[
        "SystemRoot",
        "PATH",
        "PATHEXT",
        "COMSPEC",
        "USERPROFILE",
        "APPDATA",
        "LOCALAPPDATA",
        "TEMP",
        "TMP",
        "USERNAME",
    ],
    prefixes: &[],
    terminal_name: None,
    is_case_ignored: true,
};

/// The platform this crate was built for.
pub(super) const CURRENT: PlatformVariables = if cfg!(windows) { WINDOWS } else { UNIX };

/// What a cleared environment lets through on this platform.
pub const DEFAULT_ENVIRONMENT_NAMES: &[&str] = CURRENT.names;
/// The prefixes it lets through on this platform.
pub const DEFAULT_ENVIRONMENT_PREFIXES: &[&str] = CURRENT.prefixes;
```

In `crates/avandar-tui-pty/src/env.rs`, replace:

```rust
#[cfg(test)]
```

with:

```rust
//! The variables a child gets.

mod defaults;

use std::{
    collections::BTreeMap,
    ffi::{OsStr, OsString},
    fmt,
};

use defaults::PlatformVariables;
pub use defaults::{DEFAULT_ENVIRONMENT_NAMES, DEFAULT_ENVIRONMENT_PREFIXES};

/// `TERM` describes the pane, so the app's own value never passes.
const TERMINAL_NAME_VARIABLE: &str = "TERM";

/// Which variables a child gets.
#[derive(Clone, PartialEq, Eq)]
pub struct PaneEnvironment {
    is_inherited: bool,
    allowed_names: Vec<OsString>,
    allowed_prefixes: Vec<OsString>,
    excluded_names: Vec<OsString>,
    variables: Vec<(OsString, OsString)>,
}

/// Shows the kind and how many names, prefixes and variables were given.
impl fmt::Debug for PaneEnvironment {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PaneEnvironment")
            .field("is_inherited", &self.is_inherited)
            .field("num_allowed_names", &self.allowed_names.len())
            .field("num_allowed_prefixes", &self.allowed_prefixes.len())
            .field("num_excluded_names", &self.excluded_names.len())
            .field("num_variables", &self.variables.len())
            .finish()
    }
}

/// The same as [`PaneEnvironment::cleared`].
impl Default for PaneEnvironment {
    fn default() -> Self {
        Self::cleared()
    }
}

impl PaneEnvironment {
    /// Nothing but the platform's default names: see
    /// [`DEFAULT_ENVIRONMENT_NAMES`].
    #[must_use]
    pub const fn cleared() -> Self {
        Self {
            is_inherited: false,
            allowed_names: Vec::new(),
            allowed_prefixes: Vec::new(),
            excluded_names: Vec::new(),
            variables: Vec::new(),
        }
    }

    /// Everything the app has. Secrets included, so an app asks for it by
    /// name, and leaves variables out with
    /// [`PaneEnvironment::with_excluded_names`].
    #[must_use]
    pub const fn inherited() -> Self {
        let mut environment = Self::cleared();
        environment.is_inherited = true;
        environment
    }

    /// Lets more names through. Changes nothing when inherited.
    #[must_use]
    pub fn with_allowed_names<I>(mut self, names: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<OsString>,
    {
        self.allowed_names.extend(names.into_iter().map(Into::into));
        self
    }

    /// Lets through every name that starts with one of these. An empty prefix
    /// is ignored. Changes nothing when inherited.
    #[must_use]
    pub fn with_allowed_prefixes<I>(mut self, prefixes: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<OsString>,
    {
        self.allowed_prefixes
            .extend(prefixes.into_iter().map(Into::into));
        self
    }

    /// Keeps these names out, even when they are allowed.
    #[must_use]
    pub fn with_excluded_names<I>(mut self, names: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<OsString>,
    {
        self.excluded_names
            .extend(names.into_iter().map(Into::into));
        self
    }

    /// Sets a variable. Wins over everything else, and the last value given
    /// for a name wins.
    #[must_use]
    pub fn with_variable(mut self, name: impl Into<OsString>, value: impl Into<OsString>) -> Self {
        self.variables.push((name.into(), value.into()));
        self
    }

    /// The child's variables when the app has `parent`. Pure, sorted by name.
    /// `spawn` calls it with the process's own environment.
    #[must_use]
    pub fn resolve<I>(&self, parent: I) -> Vec<(OsString, OsString)>
    where
        I: IntoIterator<Item = (OsString, OsString)>,
    {
        self.resolve_on(&defaults::CURRENT, parent)
    }

    fn resolve_on(
        &self,
        platform: &PlatformVariables,
        parent: impl IntoIterator<Item = (OsString, OsString)>,
    ) -> Vec<(OsString, OsString)> {
        let mut variables = VariableMap::new(platform.is_case_ignored);
        for (name, value) in parent {
            if self.lets_through(platform, &name) {
                variables.insert(name, value);
            }
        }
        if let Some(terminal_name) = platform.terminal_name
            && !self.is_excluded(platform, OsStr::new(TERMINAL_NAME_VARIABLE))
        {
            variables.insert(TERMINAL_NAME_VARIABLE.into(), terminal_name.into());
        }
        for (name, value) in &self.variables {
            variables.insert(name.clone(), value.clone());
        }
        variables.into_sorted()
    }

    fn lets_through(&self, platform: &PlatformVariables, name: &OsStr) -> bool {
        let is_case_ignored = platform.is_case_ignored;
        // Windows keeps the directory of each drive in names such as `=C:`.
        let is_ordinary = !name.is_empty() && !name.as_encoded_bytes().contains(&b'=');
        let is_terminal_name = is_same_name(name, TERMINAL_NAME_VARIABLE, is_case_ignored);
        is_ordinary
            && !is_terminal_name
            && !self.is_excluded(platform, name)
            && (self.is_inherited || self.is_allowed(platform, name))
    }

    fn is_excluded(&self, platform: &PlatformVariables, name: &OsStr) -> bool {
        self.excluded_names
            .iter()
            .any(|excluded| is_same_name(name, excluded, platform.is_case_ignored))
    }

    fn is_allowed(&self, platform: &PlatformVariables, name: &OsStr) -> bool {
        let is_case_ignored = platform.is_case_ignored;
        let is_named = platform
            .names
            .iter()
            .map(OsStr::new)
            .chain(self.allowed_names.iter().map(OsString::as_os_str))
            .any(|allowed| is_same_name(name, allowed, is_case_ignored));
        is_named
            || platform
                .prefixes
                .iter()
                .map(OsStr::new)
                .chain(self.allowed_prefixes.iter().map(OsString::as_os_str))
                .any(|prefix| has_prefix(name, prefix, is_case_ignored))
    }
}

/// Variables by name, one per name as the platform compares names.
struct VariableMap {
    is_case_ignored: bool,
    by_key: BTreeMap<OsString, (OsString, OsString)>,
}

impl VariableMap {
    const fn new(is_case_ignored: bool) -> Self {
        Self {
            is_case_ignored,
            by_key: BTreeMap::new(),
        }
    }

    fn insert(&mut self, name: OsString, value: OsString) {
        let key = if self.is_case_ignored {
            name.to_ascii_uppercase()
        } else {
            name.clone()
        };
        self.by_key.insert(key, (name, value));
    }

    fn into_sorted(self) -> Vec<(OsString, OsString)> {
        self.by_key.into_values().collect()
    }
}

fn is_same_name(name: &OsStr, other: impl AsRef<OsStr>, is_case_ignored: bool) -> bool {
    let other = other.as_ref();
    if is_case_ignored {
        name.eq_ignore_ascii_case(other)
    } else {
        name == other
    }
}

fn has_prefix(name: &OsStr, prefix: &OsStr, is_case_ignored: bool) -> bool {
    let prefix = prefix.as_encoded_bytes();
    if prefix.is_empty() {
        return false;
    }
    name.as_encoded_bytes()
        .get(..prefix.len())
        .is_some_and(|start| {
            if is_case_ignored {
                start.eq_ignore_ascii_case(prefix)
            } else {
                start == prefix
            }
        })
}

#[cfg(test)]
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-pty env::`

Expected: PASS, 10 tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-pty/src
git commit -m "feat(pty): decide which variables a child gets"
```

### Task 3: Keys and pastes as bytes

**Files:**

- Create: `crates/avandar-tui-pty/src/screen.rs`, `crates/avandar-tui-pty/src/keys.rs`, `crates/avandar-tui-pty/src/keys/tests.rs`, `crates/avandar-tui-pty/src/paste.rs`
- Change: `crates/avandar-tui-pty/src/lib.rs`

- [ ] **Step 1: Write the failing tests**

The key tests are the spec's table, row by row.

In `crates/avandar-tui-pty/src/lib.rs`, replace:

```rust
mod error;
```

with:

```rust
mod error;
mod keys;
mod paste;
mod screen;
```

In `crates/avandar-tui-pty/src/lib.rs`, replace:

```rust
pub use error::PtyError;
```

with:

```rust
pub use error::PtyError;
pub use keys::key_to_bytes;
pub use paste::paste_to_bytes;
pub use screen::{PaneCell, PaneModes, PaneScreen};
```

Create `crates/avandar-tui-pty/src/screen.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_shows_a_cell_without_its_text() {
        let cell = PaneCell::new("zebra-marker", Style::new().bold(), 1);

        let shown = format!("{cell:?} {cell:#?}");

        assert!(!shown.contains("zebra-marker"), "{shown}");
        assert!(shown.contains("columns: 1"), "{shown}");
    }
}
```

Create `crates/avandar-tui-pty/src/keys.rs`:

```rust
#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-pty/src/keys/tests.rs`:

```rust
use crossterm::event::{KeyEventState, MediaKeyCode, ModifierKeyCode};

use super::*;

const NONE: KeyModifiers = KeyModifiers::NONE;
const SHIFT: KeyModifiers = KeyModifiers::SHIFT;
const ALT: KeyModifiers = KeyModifiers::ALT;
const CONTROL: KeyModifiers = KeyModifiers::CONTROL;

fn modes(is_application_cursor: bool) -> PaneModes {
    PaneModes {
        is_application_cursor,
        is_bracketed_paste: false,
    }
}

fn encode(code: KeyCode, held: KeyModifiers) -> Option<String> {
    let bytes = encode_key(&KeyEvent::new(code, held), modes(false), false)?;
    Some(String::from_utf8(bytes).expect("these keys are text"))
}

fn bytes(code: KeyCode, held: KeyModifiers) -> Vec<u8> {
    encode_key(&KeyEvent::new(code, held), modes(false), false).expect("the key has bytes")
}

#[test]
fn a_character_is_its_text_and_shift_and_alt_add_to_it() {
    let character = KeyCode::Char;

    assert_eq!(encode(character('a'), NONE).as_deref(), Some("a"));
    assert_eq!(encode(character('中'), NONE).as_deref(), Some("中"));
    assert_eq!(encode(character('a'), SHIFT).as_deref(), Some("A"));
    assert_eq!(encode(character('A'), SHIFT).as_deref(), Some("A"));
    assert_eq!(encode(character('é'), SHIFT).as_deref(), Some("é"));
    assert_eq!(encode(character('b'), ALT).as_deref(), Some("\x1bb"));
    assert_eq!(
        encode(character('b'), ALT | SHIFT).as_deref(),
        Some("\x1bB")
    );
}

#[test]
fn control_has_a_byte_for_these_characters_only() {
    let rows: [(&str, u8); 8] = [
        (" @2", 0),
        ("[3", 27),
        ("\\4", 28),
        ("]5", 29),
        ("^~6", 30),
        ("_/7", 31),
        ("?8", 127),
        ("cC", 3),
    ];

    for (characters, byte) in rows {
        for character in characters.chars() {
            assert_eq!(bytes(KeyCode::Char(character), CONTROL), [byte]);
            assert_eq!(bytes(KeyCode::Char(character), CONTROL | ALT), [27, byte]);
        }
    }
    for (index, character) in ('a'..='z').enumerate() {
        let byte = u8::try_from(index + 1).expect("26 letters");
        assert_eq!(bytes(KeyCode::Char(character), CONTROL), [byte]);
    }
    for character in ['1', '9', '0', '-', '.', 'é', '中'] {
        assert_eq!(encode(KeyCode::Char(character), CONTROL), None);
    }
}

#[test]
fn editing_keys_have_one_byte_or_two() {
    let rows = [
        (KeyCode::Enter, NONE, "\r"),
        (KeyCode::Enter, SHIFT, "\r"),
        (KeyCode::Enter, CONTROL, "\r"),
        (KeyCode::Enter, ALT, "\x1b\r"),
        (KeyCode::Tab, NONE, "\t"),
        (KeyCode::Tab, ALT, "\x1b\t"),
        (KeyCode::Tab, SHIFT, "\x1b[Z"),
        (KeyCode::BackTab, SHIFT, "\x1b[Z"),
        (KeyCode::BackTab, SHIFT | ALT, "\x1b\x1b[Z"),
        (KeyCode::Backspace, NONE, "\x7f"),
        (KeyCode::Backspace, CONTROL, "\x08"),
        (KeyCode::Backspace, ALT, "\x1b\x7f"),
        (KeyCode::Esc, NONE, "\x1b"),
        (KeyCode::Esc, ALT, "\x1b\x1b"),
        (KeyCode::Null, NONE, "\0"),
    ];

    for (code, held, expected) in rows {
        assert_eq!(encode(code, held).as_deref(), Some(expected), "{code:?}");
    }
}

#[test]
fn cursor_keys_follow_the_mode_unless_a_modifier_is_held() {
    let rows = [
        (KeyCode::Up, 'A'),
        (KeyCode::Down, 'B'),
        (KeyCode::Right, 'C'),
        (KeyCode::Left, 'D'),
        (KeyCode::KeypadBegin, 'E'),
        (KeyCode::End, 'F'),
        (KeyCode::Home, 'H'),
    ];

    for (code, letter) in rows {
        let in_mode = |held, is_application_cursor| {
            let event = KeyEvent::new(code, held);
            encode_key(&event, modes(is_application_cursor), false).expect("a cursor key")
        };
        assert_eq!(in_mode(NONE, false), format!("\x1b[{letter}").as_bytes());
        assert_eq!(in_mode(NONE, true), format!("\x1bO{letter}").as_bytes());
        assert_eq!(
            in_mode(CONTROL, true),
            format!("\x1b[1;5{letter}").as_bytes()
        );
    }
}

#[test]
fn every_modifier_has_its_number() {
    let rows = [
        (SHIFT, 2),
        (ALT, 3),
        (SHIFT | ALT, 4),
        (CONTROL, 5),
        (CONTROL | SHIFT, 6),
        (CONTROL | ALT, 7),
        (CONTROL | ALT | SHIFT, 8),
    ];

    for (held, number) in rows {
        assert_eq!(
            encode(KeyCode::Right, held),
            Some(format!("\x1b[1;{number}C"))
        );
        assert_eq!(
            encode(KeyCode::Delete, held),
            Some(format!("\x1b[3;{number}~"))
        );
        assert_eq!(
            encode(KeyCode::F(1), held),
            Some(format!("\x1b[1;{number}P"))
        );
    }
}

#[test]
fn numbered_and_function_keys_have_their_xterm_codes() {
    let numbered = [
        (KeyCode::Insert, 2),
        (KeyCode::Delete, 3),
        (KeyCode::PageUp, 5),
        (KeyCode::PageDown, 6),
    ];
    let functions = [
        15, 17, 18, 19, 20, 21, 23, 24, 25, 26, 28, 29, 31, 32, 33, 34,
    ];

    for (code, number) in numbered {
        assert_eq!(encode(code, NONE), Some(format!("\x1b[{number}~")));
    }
    for (function, number) in (5..=20).zip(functions) {
        let key = KeyCode::F(function);
        assert_eq!(
            encode(key, NONE),
            Some(format!("\x1b[{number}~")),
            "F{function}"
        );
    }
    for (function, letter) in (1..=4).zip('P'..='S') {
        assert_eq!(
            encode(KeyCode::F(function), NONE),
            Some(format!("\x1bO{letter}"))
        );
    }
}

#[test]
fn keys_without_bytes_are_left_to_the_app() {
    let without_bytes = [
        KeyCode::F(21),
        KeyCode::CapsLock,
        KeyCode::PrintScreen,
        KeyCode::Pause,
        KeyCode::Menu,
        KeyCode::Media(MediaKeyCode::Play),
        KeyCode::Modifier(ModifierKeyCode::LeftShift),
    ];

    for code in without_bytes {
        assert_eq!(encode(code, NONE), None, "{code:?}");
    }
    for held in [KeyModifiers::SUPER, KeyModifiers::HYPER, KeyModifiers::META] {
        assert_eq!(encode(KeyCode::Char('c'), held), None);
        assert_eq!(encode(KeyCode::Up, held | SHIFT), None);
    }
}

#[test]
fn a_repeat_is_a_press_and_a_release_is_nothing() {
    let event = |kind| KeyEvent {
        code: KeyCode::Char('x'),
        modifiers: NONE,
        kind,
        state: KeyEventState::NONE,
    };

    assert_eq!(
        key_to_bytes(&event(KeyEventKind::Repeat), modes(false)),
        Some(b"x".to_vec())
    );
    assert_eq!(
        key_to_bytes(&event(KeyEventKind::Release), modes(false)),
        None
    );
}

#[test]
fn altgr_types_its_character_where_it_is_reported_as_control_and_alt() {
    let on_windows = |character| {
        let event = KeyEvent::new(KeyCode::Char(character), CONTROL | ALT);
        encode_key(&event, modes(false), true)
    };

    for character in ['@', '{', '€', '\\'] {
        assert_eq!(
            on_windows(character),
            Some(character.to_string().into_bytes())
        );
    }
    assert_eq!(on_windows('c'), Some(vec![27, 3]));
    assert_eq!(on_windows(' '), Some(vec![27, 0]));
    assert_eq!(on_windows('2'), Some(vec![27, 0]));
}
```

Create `crates/avandar-tui-pty/src/paste.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN: PaneModes = PaneModes {
        is_application_cursor: false,
        is_bracketed_paste: false,
    };
    const BRACKETED: PaneModes = PaneModes {
        is_application_cursor: false,
        is_bracketed_paste: true,
    };

    fn paste(text: &str, modes: PaneModes) -> String {
        String::from_utf8(paste_to_bytes(text, modes)).expect("a paste of text is text")
    }

    #[test]
    fn every_kind_of_line_break_is_one_enter() {
        assert_eq!(paste("a\r\nb\nc\rd\n\ne", PLAIN), "a\rb\rc\rd\r\re");
    }

    #[test]
    fn tabs_stay_and_other_control_characters_go() {
        assert_eq!(
            paste("a\tb\u{0}\u{7}\u{1b}\u{7f}\u{85}\u{9b}c", PLAIN),
            "a\tbc"
        );
    }

    #[test]
    fn text_outside_ascii_is_whole() {
        assert_eq!(paste("é中👨\u{200d}👩", PLAIN), "é中👨\u{200d}👩");
    }

    #[test]
    fn a_program_that_asked_gets_markers_around_the_text() {
        assert_eq!(
            paste("one\ntwo", BRACKETED),
            "\u{1b}[200~one\rtwo\u{1b}[201~"
        );
    }

    #[test]
    fn a_marker_inside_the_text_cannot_end_the_paste() {
        let pasted = paste("a\u{1b}[201~b\u{9b}201~c", BRACKETED);

        assert_eq!(pasted, "\u{1b}[200~a[201~b201~c\u{1b}[201~");
        assert_eq!(pasted.matches("\u{1b}[201~").count(), 1);
    }

    #[test]
    fn nothing_to_paste_is_nothing_even_with_markers() {
        assert_eq!(paste_to_bytes("", BRACKETED), b"");
        assert_eq!(paste_to_bytes("\u{1b}\u{7}", BRACKETED), b"");
    }
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-pty`

Expected: FAIL to compile, with ``unresolved import `keys::key_to_bytes` ``.

- [ ] **Step 3: Write the screen's types, the keys and the paste**

`PaneModes` lives with the screen, because a child sets its modes by writing to
it.

In `crates/avandar-tui-pty/src/screen.rs`, replace:

```rust
#[cfg(test)]
```

with:

```rust
//! What a child has drawn.

use std::fmt;

use ratatui::{
    layout::{Position, Size},
    style::Style,
};

/// What the child asked its terminal for.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PaneModes {
    /// Arrow keys, Home and End are sent as `SS3` (`DECCKM`).
    pub is_application_cursor: bool,
    /// Pastes are marked (mode 2004).
    pub is_bracketed_paste: bool,
}

/// What a child has drawn, as the user sees it now.
///
/// Rows and columns count from the top left of the view, which may be
/// scrolled back. Implement it to test code that reads a screen.
pub trait PaneScreen {
    /// The size, in cells.
    fn size(&self) -> Size;
    /// One cell. `None` outside the screen.
    fn cell(&self, column: u16, row: u16) -> Option<PaneCell<'_>>;
    /// Where the cursor is. `None` when the child hid it, or when it is
    /// scrolled out of view.
    fn cursor(&self) -> Option<Position>;
    /// The visible rows as text, without trailing blank space.
    fn text(&self) -> String;
    /// Whether `row` continues on the next one.
    fn is_row_wrapped(&self, row: u16) -> bool;
    /// Whether the child is on the alternate screen, which has no history.
    fn is_alternate(&self) -> bool;
    /// How many rows the view is above the live screen.
    fn rows_above_end(&self) -> usize;
    /// What the child asked for.
    fn modes(&self) -> PaneModes;
}

/// One cell of a screen. `Debug` shows its style and its columns, never its
/// text.
#[non_exhaustive]
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct PaneCell<'a> {
    /// Its text. Empty for a blank cell.
    pub text: &'a str,
    /// Its colors and attributes.
    pub style: Style,
    /// The cells it covers: 1, or 2 for a wide character, or 0 for the second
    /// half of one.
    pub columns: u16,
}

impl fmt::Debug for PaneCell<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PaneCell")
            .field("style", &self.style)
            .field("columns", &self.columns)
            .finish_non_exhaustive()
    }
}

impl<'a> PaneCell<'a> {
    /// A cell with `text` in `style` over `columns` cells.
    #[must_use]
    pub const fn new(text: &'a str, style: Style, columns: u16) -> Self {
        Self {
            text,
            style,
            columns,
        }
    }
}

#[cfg(test)]
```

In `crates/avandar-tui-pty/src/keys.rs`, replace:

```rust
#[cfg(test)]
```

with:

```rust
//! What a terminal sends for a key.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::PaneModes;

const ESCAPE: u8 = 0x1b;

/// The bytes a terminal sends for `key`. `None` for a key release and for a
/// key that has no bytes. The app can then handle the key itself.
#[must_use]
pub fn key_to_bytes(key: &KeyEvent, modes: PaneModes) -> Option<Vec<u8>> {
    encode_key(key, modes, cfg!(windows))
}

/// `is_altgr_reported` says that the platform reports AltGr as Control with
/// Alt, as Windows does.
fn encode_key(key: &KeyEvent, modes: PaneModes, is_altgr_reported: bool) -> Option<Vec<u8>> {
    let app_modifiers = KeyModifiers::SUPER | KeyModifiers::HYPER | KeyModifiers::META;
    if key.kind == KeyEventKind::Release || key.modifiers.intersects(app_modifiers) {
        return None;
    }
    let held = key.modifiers;
    let has_alt = held.contains(KeyModifiers::ALT);
    match key.code {
        KeyCode::Char(character) => encode_character(character, held, is_altgr_reported),
        KeyCode::Enter => Some(with_alt(has_alt, b"\r")),
        KeyCode::Tab if held.contains(KeyModifiers::SHIFT) => Some(with_alt(has_alt, b"\x1b[Z")),
        KeyCode::Tab => Some(with_alt(has_alt, b"\t")),
        KeyCode::BackTab => Some(with_alt(has_alt, b"\x1b[Z")),
        KeyCode::Backspace if held.contains(KeyModifiers::CONTROL) => {
            Some(with_alt(has_alt, b"\x08"))
        }
        KeyCode::Backspace => Some(with_alt(has_alt, b"\x7f")),
        KeyCode::Esc => Some(with_alt(has_alt, b"\x1b")),
        KeyCode::Null => Some(vec![0]),
        code => {
            let shape = to_sequence_shape(code)?;
            Some(shape.encode(modifier_parameter(held), modes.is_application_cursor))
        }
    }
}

fn encode_character(
    character: char,
    held: KeyModifiers,
    is_altgr_reported: bool,
) -> Option<Vec<u8>> {
    let has_alt = held.contains(KeyModifiers::ALT);
    let has_control = held.contains(KeyModifiers::CONTROL);
    let is_shortcut_character = character.is_ascii_alphanumeric() || character == ' ';
    if is_altgr_reported && has_control && has_alt && !is_shortcut_character {
        return Some(character.to_string().into_bytes());
    }
    if has_control {
        return Some(with_alt(has_alt, &[control_byte(character)?]));
    }
    let typed = if held.contains(KeyModifiers::SHIFT) {
        character.to_ascii_uppercase()
    } else {
        character
    };
    Some(with_alt(has_alt, typed.to_string().as_bytes()))
}

/// The byte of Control with `character`. The digits are here because crossterm
/// reads bytes 28 to 31 as Control with `4` to `7`.
const fn control_byte(character: char) -> Option<u8> {
    Some(match character {
        'a'..='z' | 'A'..='Z' => character as u8 & 0x1f,
        ' ' | '@' | '2' => 0,
        '[' | '3' => 27,
        '\\' | '4' => 28,
        ']' | '5' => 29,
        '^' | '~' | '6' => 30,
        '_' | '/' | '7' => 31,
        '?' | '8' => 127,
        _ => return None,
    })
}

fn with_alt(has_alt: bool, bytes: &[u8]) -> Vec<u8> {
    let mut encoded = Vec::with_capacity(bytes.len() + 1);
    if has_alt {
        encoded.push(ESCAPE);
    }
    encoded.extend_from_slice(bytes);
    encoded
}

/// 1, plus 1 for Shift, 2 for Alt and 4 for Control.
fn modifier_parameter(held: KeyModifiers) -> u8 {
    1 + u8::from(held.contains(KeyModifiers::SHIFT))
        + 2 * u8::from(held.contains(KeyModifiers::ALT))
        + 4 * u8::from(held.contains(KeyModifiers::CONTROL))
}

/// The three shapes a key without a character has.
enum SequenceShape {
    /// `CSI` and a letter, or `SS3` in application cursor mode.
    Cursor(char),
    /// `SS3` and a letter, in every mode.
    Function(char),
    /// `CSI`, a number and `~`.
    Numbered(u8),
}

impl SequenceShape {
    fn encode(&self, modifiers: u8, is_application_cursor: bool) -> Vec<u8> {
        let is_plain = modifiers == 1;
        let text = match self {
            Self::Cursor(letter) if is_plain && is_application_cursor => format!("\x1bO{letter}"),
            Self::Cursor(letter) if is_plain => format!("\x1b[{letter}"),
            Self::Function(letter) if is_plain => format!("\x1bO{letter}"),
            Self::Cursor(letter) | Self::Function(letter) => format!("\x1b[1;{modifiers}{letter}"),
            Self::Numbered(number) if is_plain => format!("\x1b[{number}~"),
            Self::Numbered(number) => format!("\x1b[{number};{modifiers}~"),
        };
        text.into_bytes()
    }
}

const fn to_sequence_shape(code: KeyCode) -> Option<SequenceShape> {
    use SequenceShape::{Cursor, Function, Numbered};
    Some(match code {
        KeyCode::Up => Cursor('A'),
        KeyCode::Down => Cursor('B'),
        KeyCode::Right => Cursor('C'),
        KeyCode::Left => Cursor('D'),
        KeyCode::KeypadBegin => Cursor('E'),
        KeyCode::End => Cursor('F'),
        KeyCode::Home => Cursor('H'),
        KeyCode::Insert => Numbered(2),
        KeyCode::Delete => Numbered(3),
        KeyCode::PageUp => Numbered(5),
        KeyCode::PageDown => Numbered(6),
        KeyCode::F(1) => Function('P'),
        KeyCode::F(2) => Function('Q'),
        KeyCode::F(3) => Function('R'),
        KeyCode::F(4) => Function('S'),
        KeyCode::F(5) => Numbered(15),
        KeyCode::F(number @ 6..=10) => Numbered(number + 11),
        KeyCode::F(number @ 11..=14) => Numbered(number + 12),
        KeyCode::F(number @ 15..=16) => Numbered(number + 13),
        KeyCode::F(number @ 17..=20) => Numbered(number + 14),
        _ => return None,
    })
}

#[cfg(test)]
```

In `crates/avandar-tui-pty/src/paste.rs`, replace:

```rust
#[cfg(test)]
```

with:

```rust
//! What a terminal sends for a paste.

use crate::PaneModes;

const PASTE_START: &[u8] = b"\x1b[200~";
const PASTE_END: &[u8] = b"\x1b[201~";

/// The bytes a terminal sends for a paste.
///
/// Line breaks become `CR`: `CRLF`, `LF` and a lone `CR` each count as one.
/// Tabs stay. Every other control character is removed, C1 included. When
/// `modes` has bracketed paste, the text goes between `CSI 200 ~` and
/// `CSI 201 ~`, and nothing in it can end the paste early.
///
/// Empty when nothing is left to paste.
#[must_use]
pub fn paste_to_bytes(text: &str, modes: PaneModes) -> Vec<u8> {
    let typed = text_to_typed(text);
    if typed.is_empty() || !modes.is_bracketed_paste {
        return typed.into_bytes();
    }
    [PASTE_START, typed.as_bytes(), PASTE_END].concat()
}

/// Without the escape character no marker inside the text can work, so what is
/// left of one arrives as harmless characters.
fn text_to_typed(text: &str) -> String {
    let mut typed = String::with_capacity(text.len());
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '\r' => {
                characters.next_if_eq(&'\n');
                typed.push('\r');
            }
            '\n' => typed.push('\r'),
            '\t' => typed.push('\t'),
            other if other.is_control() => {}
            other => typed.push(other),
        }
    }
    typed
}

#[cfg(test)]
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-pty`

Expected: PASS, 30 tests: 9 of `keys`, 6 of `paste` and 1 of `screen` are new.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-pty/src
git commit -m "feat(pty): encode keys and pastes as xterm does"
```

### Task 4: Whole pieces of output, and the questions in it

**Files:**

- Create: `crates/avandar-tui-pty/src/queries.rs`, `crates/avandar-tui-pty/src/screen/scanner.rs`, `crates/avandar-tui-pty/src/screen/scanner/tests.rs`
- Change: `crates/avandar-tui-pty/src/lib.rs`, `crates/avandar-tui-pty/src/screen.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-pty/src/lib.rs`, replace:

```rust
mod paste;
```

with:

```rust
mod paste;
#[cfg_attr(not(test), expect(dead_code, reason = "a pane uses it"))]
mod queries;
#[cfg_attr(not(test), expect(dead_code, reason = "a pane uses it"))]
```

In `crates/avandar-tui-pty/src/lib.rs`, replace:

```rust
pub use paste::paste_to_bytes;
```

with:

```rust
pub use paste::paste_to_bytes;
pub use queries::PaneColors;
```

In `crates/avandar-tui-pty/src/screen.rs`, replace:

```rust
//! What a child has drawn.
```

with:

```rust
//! What a child has drawn.

mod scanner;
```

Create `crates/avandar-tui-pty/src/queries.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    const ORIGIN: Position = Position::ORIGIN;

    fn reply(question: Question, colors: PaneColors) -> Option<String> {
        let bytes = question.to_reply(Position::new(4, 2), colors)?;
        Some(String::from_utf8(bytes).expect("replies are text"))
    }

    #[test]
    fn position_and_device_are_always_answered() {
        let colors = PaneColors::default();

        assert_eq!(
            reply(Question::CursorPosition, colors).as_deref(),
            Some("\x1b[3;5R")
        );
        assert_eq!(
            reply(Question::DeviceAttributes, colors).as_deref(),
            Some("\x1b[?62;c")
        );
    }

    #[test]
    fn only_a_known_color_is_reported() {
        let colors = PaneColors {
            foreground: Some(Color::Rgb(255, 0, 171)),
            background: Some(Color::Black),
        };

        assert_eq!(
            reply(Question::Foreground, colors).as_deref(),
            Some("\x1b]10;rgb:ffff/0000/abab\x1b\\")
        );
        assert_eq!(reply(Question::Background, colors), None);
        assert_eq!(
            Question::Background.to_reply(ORIGIN, PaneColors::default()),
            None
        );
    }

    #[test]
    fn a_question_is_recognized_by_its_exact_form() {
        assert_eq!(
            Question::from_control_sequence(b"0", b'c'),
            Some(Question::DeviceAttributes)
        );
        assert_eq!(Question::from_control_sequence(b"?6", b'n'), None);
        assert_eq!(Question::from_control_sequence(b"5", b'n'), None);
        assert_eq!(Question::from_control_sequence(b">", b'c'), None);
        assert_eq!(Question::from_system_command(b"10;red"), None);
        assert_eq!(Question::from_system_command(b"12;?"), None);
    }
}
```

Create `crates/avandar-tui-pty/src/screen/scanner.rs`:

```rust
#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-pty/src/screen/scanner/tests.rs`:

```rust
use super::*;

fn output(text: &str) -> Piece {
    Piece::Output(text.as_bytes().to_vec())
}

/// The pieces of `bytes`, with neighboring output joined so that they can be
/// compared however the bytes were cut.
fn scan_in_parts(parts: &[&[u8]]) -> Vec<Piece> {
    let mut scanner = OutputScanner::default();
    let mut joined: Vec<Piece> = Vec::new();
    for piece in parts.iter().flat_map(|part| scanner.scan(part)) {
        match (joined.last_mut(), piece) {
            (Some(Piece::Output(before)), Piece::Output(after)) => before.extend(after),
            (_, piece) => joined.push(piece),
        }
    }
    joined
}

fn scan(text: &str) -> Vec<Piece> {
    scan_in_parts(&[text.as_bytes()])
}

#[test]
fn every_question_is_found_wherever_the_read_was_cut() {
    let questions = [
        ("\x1b[6n", Question::CursorPosition),
        ("\x1b[c", Question::DeviceAttributes),
        ("\x1b[0c", Question::DeviceAttributes),
        ("\x1b]10;?\x07", Question::Foreground),
        ("\x1b]10;?\x1b\\", Question::Foreground),
        ("\x1b]11;?\x07", Question::Background),
        ("\x1b]11;?\x1b\\", Question::Background),
    ];

    for (text, question) in questions {
        let whole = format!("a{text}b");
        let expected = vec![output("a"), Piece::Question(question), output("b")];
        for cut in 0..=whole.len() {
            let parts = [&whole.as_bytes()[..cut], &whole.as_bytes()[cut..]];
            assert_eq!(scan_in_parts(&parts), expected, "{text:?} at {cut}");
        }
    }
}

#[test]
fn two_questions_in_one_read_come_in_order_between_the_output() {
    assert_eq!(
        scan("ab\x1b[6n\x1b[2;2H\x1b[6n"),
        [
            output("ab"),
            Piece::Question(Question::CursorPosition),
            output("\x1b[2;2H"),
            Piece::Question(Question::CursorPosition),
        ]
    );
}

#[test]
fn half_a_sequence_and_half_a_character_wait() {
    let mut scanner = OutputScanner::default();

    assert_eq!(scanner.scan(b"a\x1b[3"), [output("a")]);
    assert_eq!(scanner.scan(b"1mb"), [output("\x1b[31mb")]);
    assert_eq!(scanner.scan(&[0xc3]), []);
    assert_eq!(scanner.scan(&[0xa9]), [output("é")]);
}

#[test]
fn a_wide_character_is_a_piece_of_its_own() {
    assert_eq!(
        scan("a中b👨\u{200d}"),
        [
            output("a"),
            Piece::WideCharacter('中'),
            output("b"),
            Piece::WideCharacter('👨'),
            output("\u{200d}"),
        ]
    );
}

#[test]
fn the_width_is_the_one_the_emulator_counts() {
    assert_eq!(scan("ｶ\u{ff9e}\u{ff9f}"), [output("ｶ\u{ff9e}\u{ff9f}")]);
    assert_eq!(scan("a\u{17d8}b"), [output("a\u{fdd0}b")]);
    assert_eq!(scan("a\u{fffd}b"), [output("a\u{fdd0}b")]);
}

#[test]
fn strings_that_are_not_for_the_screen_are_dropped() {
    let strings = [
        "\x1b]0;title\x07",
        "\x1b]52;c;aGk=\x1b\\",
        "\x1b]8;;https://example.com\x1b\\",
        "\x1bPq#0\x1b\\",
        "\x1b_Gi=1;AAAA\x1b\\",
        "\x1b^private\x1b\\",
        "\x1bXstart\x1b\\",
    ];

    for text in strings {
        let pieces = scan(&format!("a{text}b"));
        let shown: Vec<u8> = pieces
            .into_iter()
            .flat_map(|piece| match piece {
                Piece::Output(bytes) => bytes,
                other => panic!("{other:?} from {text:?}"),
            })
            .collect();
        let shown = String::from_utf8(shown).expect("text");
        assert_eq!(shown.replace("\x1b\\", ""), "ab", "{text:?}");
    }
}

#[test]
fn a_canceled_sequence_is_dropped_and_a_new_one_starts_afresh() {
    assert_eq!(scan("\x1b[31\x18a"), [output("a")]);
    assert_eq!(scan("\x1b]10;?\x1aa"), [output("a")]);
    assert_eq!(scan("\x1b[31\x1b[32mb"), [output("\x1b[32mb")]);
    assert_eq!(scan("\x1b]10;?\x1b[1mb"), [output("\x1b[1mb")]);
}

#[test]
fn control_characters_inside_a_sequence_act_at_once() {
    assert_eq!(scan("\x1b[3\r\n1m"), [output("\r\n\x1b[31m")]);
}

#[test]
fn a_filler_from_a_child_is_dropped() {
    assert_eq!(scan("a\u{10fffe}b"), [output("ab")]);
}

#[test]
fn invalid_bytes_become_replacement_characters_and_hide_nothing() {
    assert_eq!(scan_in_parts(&[b"a\xffb"]), [output("a\u{fdd0}b")]);
    assert_eq!(scan_in_parts(&[b"a\xe4\xb8b"]), [output("a\u{fdd0}b")]);
    assert_eq!(
        scan_in_parts(&[b"\xe4\x1b[1m"]),
        [output("\u{fdd0}\x1b[1m")]
    );
    assert_eq!(scan_in_parts(&[b"a\x9bb"]), [output("ab")]);
}

#[test]
fn a_sequence_that_never_ends_is_not_kept() {
    for start in ["\x1b[", "\x1b]10;?", "\x1b(", "\x1bP"] {
        let mut scanner = OutputScanner::default();
        scanner.scan(start.as_bytes());
        for _ in 0..1024 {
            assert_eq!(scanner.scan(&[b'!'; 1024]), [], "{start:?}");
        }

        assert!(scanner.held.capacity() <= 2 * MAX_HELD_BYTES, "{start:?}");
        let after = scanner.scan(b"\x07\x1b\\z");
        assert!(
            !after.contains(&Piece::Question(Question::Foreground)),
            "{start:?}"
        );
    }
}

#[test]
fn a_long_sequence_of_colors_is_whole() {
    let colors = "\x1b[38;2;255;255;255;48;2;128;128;128;1;3;4;7m";

    assert_eq!(scan(colors), [output(colors)]);
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-pty`

Expected: FAIL to compile, with ``unresolved import `queries::PaneColors` ``.

- [ ] **Step 3: Write the scanner and the replies**

What the scanner holds back is what makes the rest simple: the emulator never
sees half a character or half a sequence.

In `crates/avandar-tui-pty/src/queries.rs`, replace:

```rust
#[cfg(test)]
```

with:

```rust
//! The questions a program asks its terminal, and their answers.

use ratatui::{layout::Position, style::Color};

/// The colors to report to a child. Only [`Color::Rgb`] can be reported: a
/// question about any other value goes unanswered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PaneColors {
    /// The answer to `OSC 10 ; ?`.
    pub foreground: Option<Color>,
    /// The answer to `OSC 11 ; ?`.
    pub background: Option<Color>,
}

/// A question the pane answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    CursorPosition,
    DeviceAttributes,
    Foreground,
    Background,
}

impl Question {
    /// The question a `CSI` sequence with these parameters asks.
    pub const fn from_control_sequence(parameters: &[u8], final_byte: u8) -> Option<Self> {
        match (parameters, final_byte) {
            (b"6", b'n') => Some(Self::CursorPosition),
            (b"" | b"0", b'c') => Some(Self::DeviceAttributes),
            _ => None,
        }
    }

    /// The question an `OSC` sequence with this content asks.
    pub const fn from_system_command(content: &[u8]) -> Option<Self> {
        match content {
            b"10;?" => Some(Self::Foreground),
            b"11;?" => Some(Self::Background),
            _ => None,
        }
    }

    /// The bytes that answer it. `None` when there is nothing true to say.
    pub fn to_reply(self, cursor: Position, colors: PaneColors) -> Option<Vec<u8>> {
        let reply = match self {
            Self::CursorPosition => format!(
                "\x1b[{};{}R",
                u32::from(cursor.y) + 1,
                u32::from(cursor.x) + 1
            ),
            Self::DeviceAttributes => "\x1b[?62;c".to_owned(),
            Self::Foreground => color_reply(10, colors.foreground)?,
            Self::Background => color_reply(11, colors.background)?,
        };
        Some(reply.into_bytes())
    }
}

fn color_reply(number: u8, color: Option<Color>) -> Option<String> {
    let Some(Color::Rgb(red, green, blue)) = color else {
        return None;
    };
    Some(format!(
        "\x1b]{number};rgb:{red:02x}{red:02x}/{green:02x}{green:02x}/{blue:02x}{blue:02x}\x1b\\"
    ))
}

#[cfg(test)]
```

In `crates/avandar-tui-pty/src/screen/scanner.rs`, replace:

```rust
#[cfg(test)]
```

with:

```rust
//! Cuts a child's output into pieces the emulator can take whole.
//!
//! Output arrives cut anywhere, and the app may write text or change the size
//! between two reads. So half a character and half a sequence wait here, and
//! the emulator only ever sees complete ones. Titles, clipboard requests,
//! images and hyperlinks stop here too: they are not for the pane's screen.

use avandar_tui_widgets::style::cell_width;

use crate::queries::Question;

/// Longer sequences than this are malformed: the emulator reads at most 32
/// parameters of 5 digits.
const MAX_HELD_BYTES: usize = 256;

/// Fills the last column where a wide character did not fit. Unicode reserves
/// it as never being text.
pub const FILLER: char = '\u{10fffe}';

/// One printable cell inside vt100. Readers see U+FFFD.
pub(super) const REPLACEMENT: char = '\u{fdd0}';

const ESCAPE: u8 = 0x1b;
const CANCEL: u8 = 0x18;
const SUBSTITUTE: u8 = 0x1a;
const BELL: u8 = 0x07;

/// Something whole from a child's output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Piece {
    /// Narrow text, control characters and sequences.
    Output(Vec<u8>),
    /// A character of two cells, which may not fit in its row.
    WideCharacter(char),
    /// The child asked something. Everything before it was already given.
    Question(Question),
}

/// Where in the output the scanner is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum ScanState {
    /// Between sequences. Holds the first bytes of a character.
    #[default]
    Text,
    /// After `ESC`. Holds the sequence.
    Escape,
    /// After `CSI`. Holds the sequence.
    Control,
    /// After `OSC`. Holds the content.
    SystemCommand,
    /// After `OSC` and `ESC`. Holds the content.
    SystemCommandEnd,
    /// In a string nobody here reads. Holds nothing.
    Ignored,
}

/// Keeps its place between two reads.
#[derive(Default)]
pub(super) struct OutputScanner {
    state: ScanState,
    held: Vec<u8>,
    is_too_long: bool,
    pieces: Vec<Piece>,
    output: Vec<u8>,
}

impl OutputScanner {
    /// The whole pieces that end in `output`, in order.
    pub(super) fn scan(&mut self, output: &[u8]) -> Vec<Piece> {
        for &byte in output {
            self.take_byte(byte);
        }
        self.finish_output();
        std::mem::take(&mut self.pieces)
    }

    fn take_byte(&mut self, byte: u8) {
        match self.state {
            ScanState::Text => self.take_text(byte),
            ScanState::Escape => self.take_escape(byte),
            ScanState::Control => self.take_control(byte),
            ScanState::SystemCommand => self.take_system_command(byte),
            ScanState::SystemCommandEnd if byte == b'\\' => self.finish_system_command(),
            ScanState::SystemCommandEnd => {
                self.start_escape();
                self.take_byte(byte);
            }
            ScanState::Ignored => match byte {
                ESCAPE => self.start_escape(),
                CANCEL | SUBSTITUTE => self.enter(ScanState::Text),
                _ => {}
            },
        }
    }

    fn take_text(&mut self, byte: u8) {
        if self.held.is_empty() && byte.is_ascii() {
            if byte == ESCAPE {
                self.start_escape();
            } else {
                self.output.push(byte);
            }
            return;
        }
        self.held.push(byte);
        match str::from_utf8(&self.held) {
            Ok(text) => {
                let character = text.chars().next();
                self.held.clear();
                if let Some(character) = character {
                    self.put(character);
                }
            }
            Err(error) if error.error_len().is_none() => {}
            Err(_) => self.take_invalid(byte),
        }
    }

    /// The held bytes are no character. The last one may start something new.
    fn take_invalid(&mut self, last_byte: u8) {
        let is_continued = self.held.len() > 1;
        self.held.clear();
        if is_continued {
            self.put(char::REPLACEMENT_CHARACTER);
            self.take_byte(last_byte);
        } else if last_byte > 0x9f {
            // Bytes 0x80 to 0x9f are the old eight-bit control characters.
            self.put(char::REPLACEMENT_CHARACTER);
        }
    }

    fn put(&mut self, character: char) {
        if character == FILLER || character.is_control() {
            return;
        }
        let character = if character == char::REPLACEMENT_CHARACTER {
            REPLACEMENT
        } else {
            character
        };
        match count_columns(character) {
            0 | 1 => {
                let mut buffer = [0; 4];
                self.output
                    .extend_from_slice(character.encode_utf8(&mut buffer).as_bytes());
            }
            2 => {
                self.finish_output();
                self.pieces.push(Piece::WideCharacter(character));
            }
            // One character, a Khmer sign, has three. The emulator has cells
            // for two.
            _ => self.put(char::REPLACEMENT_CHARACTER),
        }
    }

    fn take_escape(&mut self, byte: u8) {
        let is_first = self.held.len() == 1;
        match byte {
            ESCAPE => self.start_escape(),
            CANCEL | SUBSTITUTE => self.enter(ScanState::Text),
            b'[' if is_first => {
                self.hold(byte);
                self.state = ScanState::Control;
            }
            b']' if is_first => self.enter(ScanState::SystemCommand),
            b'P' | b'X' | b'^' | b'_' if is_first => self.enter(ScanState::Ignored),
            0x20..=0x2f => self.hold(byte),
            0x30..=0x7e => self.finish_sequence(byte),
            _ => self.put_control(byte),
        }
    }

    fn take_control(&mut self, byte: u8) {
        match byte {
            ESCAPE => self.start_escape(),
            CANCEL | SUBSTITUTE => self.enter(ScanState::Text),
            0x20..=0x3f => self.hold(byte),
            0x40..=0x7e => {
                let parameters = self.held.get(2..).unwrap_or_default();
                match Question::from_control_sequence(parameters, byte) {
                    Some(question) => self.ask(question),
                    None => self.finish_sequence(byte),
                }
            }
            _ => self.put_control(byte),
        }
    }

    fn take_system_command(&mut self, byte: u8) {
        match byte {
            BELL => self.finish_system_command(),
            ESCAPE => self.state = ScanState::SystemCommandEnd,
            CANCEL | SUBSTITUTE => self.enter(ScanState::Text),
            _ => self.hold(byte),
        }
    }

    fn finish_system_command(&mut self) {
        match Question::from_system_command(&self.held) {
            Some(question) if !self.is_too_long => self.ask(question),
            _ => self.enter(ScanState::Text),
        }
    }

    fn ask(&mut self, question: Question) {
        self.finish_output();
        self.pieces.push(Piece::Question(question));
        self.enter(ScanState::Text);
    }

    /// Control characters inside a sequence act at once, as in any terminal.
    fn put_control(&mut self, byte: u8) {
        if byte < 0x20 {
            self.output.push(byte);
        }
    }

    fn hold(&mut self, byte: u8) {
        if self.held.len() < MAX_HELD_BYTES {
            self.held.push(byte);
        } else {
            self.is_too_long = true;
        }
    }

    fn start_escape(&mut self) {
        self.enter(ScanState::Escape);
        self.hold(ESCAPE);
    }

    fn finish_sequence(&mut self, final_byte: u8) {
        if !self.is_too_long {
            self.output.append(&mut self.held);
            self.output.push(final_byte);
        }
        self.enter(ScanState::Text);
    }

    fn enter(&mut self, state: ScanState) {
        self.state = state;
        self.held.clear();
        self.is_too_long = false;
    }

    fn finish_output(&mut self) {
        if !self.output.is_empty() {
            self.pieces
                .push(Piece::Output(std::mem::take(&mut self.output)));
        }
    }
}

/// The columns the emulator gives `character`. The width ratatui counts for a
/// half-width sound mark includes a letter before it, and here there is none.
fn count_columns(character: char) -> usize {
    match character {
        '\u{ff9e}' | '\u{ff9f}' => 1,
        _ => cell_width(character.encode_utf8(&mut [0; 4])),
    }
}

#[cfg(test)]
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-pty`

Expected: PASS, 45 tests: 12 of `screen::scanner` and 3 of `queries` are new.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-pty/src
git commit -m "feat(pty): cut a child's output into whole pieces and find its questions"
```

### Task 5: The emulator

**Files:**

- Create: `crates/avandar-tui-pty/src/screen/emulator.rs`, `crates/avandar-tui-pty/src/screen/emulator/tests.rs`, `crates/avandar-tui-pty/src/screen/emulator/tests/edges.rs`, `crates/avandar-tui-pty/src/screen/view.rs`, `crates/avandar-tui-pty/src/screen/app_text.rs`
- Change: `crates/avandar-tui-pty/src/screen.rs`

- [ ] **Step 1: Write the failing tests**

The last test feeds random output, sizes, app text and new children with fixed
seeds. `vt100` 0.16.2 alone panics on several of them: when it scrolls a single
row, and when something is written over a wide character that a narrower screen
cut.

In `crates/avandar-tui-pty/src/screen.rs`, replace:

```rust
mod scanner;
```

with:

```rust
mod app_text;
pub mod emulator;
mod scanner;
mod view;
```

Create `crates/avandar-tui-pty/src/screen/app_text.rs`:

```rust
#[cfg(test)]
mod tests {
    use ratatui::{
        style::Stylize as _,
        text::{Line, Span},
    };

    use super::*;

    #[test]
    fn each_line_is_a_row_and_ends_without_a_style() {
        let text = Text::from(vec![Line::from("one"), Line::from("two")]);

        assert_eq!(
            text_to_output(&text),
            "\x1b[0mone\x1b[0m\r\n\x1b[0mtwo\x1b[0m\r\n"
        );
    }

    #[test]
    fn styles_of_the_text_the_line_and_the_span_add_up() {
        let line = Line::from(vec![Span::from("a").bold(), Span::from("b").on_red()]);
        let text = Text::from(line.italic()).cyan();

        assert_eq!(
            text_to_output(&text),
            "\x1b[0;1;3;38;5;6ma\x1b[0;3;38;5;6;48;5;1mb\x1b[0m\r\n"
        );
    }

    #[test]
    fn exact_colors_stay_exact_and_a_reset_color_is_the_default() {
        let exact = Text::from(Span::from("a").fg(Color::Rgb(1, 2, 3)).bg(Color::Reset));

        assert_eq!(text_to_output(&exact), "\x1b[0;38;2;1;2;3ma\x1b[0m\r\n");
    }

    #[test]
    fn control_characters_cannot_get_through() {
        let text = Text::from(Span::from("a\x1b[2J\u{9b}2J\tb"));

        assert_eq!(text_to_output(&text), "\x1b[0ma[2J2Jb\x1b[0m\r\n");
    }
}
```

Create `crates/avandar-tui-pty/src/screen/view.rs`:

```rust
//! The emulator's screen, read as a [`PaneScreen`].
```

Create `crates/avandar-tui-pty/src/screen/emulator.rs`:

```rust
#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-pty/src/screen/emulator/tests.rs`:

```rust
mod edges;

use ratatui::{
    style::{Color, Modifier, Style, Stylize as _},
    text::Line,
};

use super::*;
use crate::{PaneCell, PaneScreen};

fn emulator(columns: u16, rows: u16) -> Emulator {
    Emulator::new(Size::new(columns, rows), 100)
}

fn fed(columns: u16, rows: u16, output: &str) -> Emulator {
    let mut emulator = emulator(columns, rows);
    emulator.feed(output.as_bytes());
    emulator
}

fn wrapped_rows(emulator: &Emulator) -> Vec<u16> {
    let view = emulator.view();
    (0..view.size().height)
        .filter(|row| view.is_row_wrapped(*row))
        .collect()
}

#[test]
fn output_becomes_cells_with_text_style_and_columns() {
    let emulator = fed(10, 2, "a\x1b[1;4;31;48;2;1;2;3m中\x1b[0m");
    let view = emulator.view();

    let style = Style::new()
        .fg(Color::Indexed(1))
        .bg(Color::Rgb(1, 2, 3))
        .add_modifier(Modifier::BOLD | Modifier::UNDERLINED);
    assert_eq!(view.cell(0, 0), Some(PaneCell::new("a", Style::new(), 1)));
    assert_eq!(view.cell(1, 0), Some(PaneCell::new("中", style, 2)));
    assert_eq!(view.cell(2, 0).map(|cell| cell.columns), Some(0));
    assert_eq!(view.cell(3, 0), Some(PaneCell::new("", Style::new(), 1)));
    assert_eq!(view.cell(10, 0), None);
    assert_eq!(view.cell(0, 2), None);
}

#[test]
fn text_is_one_line_per_row_without_trailing_blanks() {
    let emulator = fed(5, 4, "ab  \r\n\r\n中cdef");

    assert_eq!(emulator.view().text(), "ab\n\n中cde\nf");
}

#[test]
fn reads_may_be_cut_anywhere() {
    let output = "a中\x1b[31mb\x1b]0;title\x07é\x1b[2;3H👨\u{200d}👩x\x1b[6n";
    let whole = fed(6, 4, output);

    for cut in 0..=output.len() {
        let mut cut_emulator = emulator(6, 4);
        let (first, second) = output.as_bytes().split_at(cut);
        let mut asked = cut_emulator.feed(first);
        asked.extend(cut_emulator.feed(second));

        assert_eq!(cut_emulator.view().text(), whole.view().text(), "at {cut}");
        assert_eq!(asked.len(), 1, "at {cut}");
    }
}

#[test]
fn a_question_carries_the_cursor_of_its_own_moment() {
    let mut emulator = emulator(5, 3);

    let asked = emulator.feed(b"ab\x1b[6n\x1b[3;1H\x1b[6nabcde\x1b[6n");
    let cursors: Vec<_> = asked.iter().map(|asked| asked.cursor).collect();

    assert_eq!(
        cursors,
        [
            Position::new(2, 0),
            Position::new(0, 2),
            // The cursor waits beyond the last column, and is reported in it.
            Position::new(4, 2),
        ]
    );
}

#[test]
fn modes_follow_what_the_child_asks_for() {
    let mut emulator = emulator(5, 2);
    assert_eq!(emulator.modes(), PaneModes::default());

    emulator.feed(b"\x1b[?1h\x1b[?2004h");
    assert!(emulator.modes().is_application_cursor);
    assert!(emulator.modes().is_bracketed_paste);

    emulator.feed(b"\x1b[?1l\x1b[?2004l");
    assert_eq!(emulator.modes(), PaneModes::default());
}

#[test]
fn the_cursor_is_none_when_hidden_or_scrolled_out_of_view() {
    let mut emulator = fed(5, 2, "1\r\n2\r\n3\r\n4");
    assert_eq!(emulator.view().cursor(), Some(Position::new(1, 1)));

    emulator.scroll_by(-1);
    assert_eq!(emulator.view().cursor(), None);
    emulator.scroll_to_end();
    emulator.feed(b"\x1b[1;1H");
    emulator.scroll_by(-1);
    assert_eq!(emulator.view().cursor(), Some(Position::new(0, 1)));

    emulator.feed(b"\x1b[?25l");
    assert_eq!(emulator.view().cursor(), None);
}

#[test]
fn the_view_stays_put_while_output_arrives() {
    let mut emulator = fed(5, 2, "1\r\n2\r\n3\r\n4");

    assert_eq!(emulator.scroll_by(-1), -1);
    assert_eq!(emulator.view().text(), "2\n3");
    emulator.feed(b"\r\n5\r\n6");

    assert_eq!(emulator.view().text(), "2\n3");
    assert_eq!(emulator.view().rows_above_end(), 3);
    assert_eq!(emulator.live_text(), "5\n6");
    assert_eq!(emulator.view().text(), "2\n3");
}

#[test]
fn scrolling_reports_the_rows_moved_and_stops_at_both_ends() {
    let mut emulator = fed(5, 2, "1\r\n2\r\n3\r\n4");

    assert_eq!(emulator.scroll_by(-10), -2);
    assert_eq!(emulator.scroll_by(-1), 0);
    assert_eq!(emulator.scroll_by(1), 1);
    assert_eq!(emulator.scroll_by(i32::MAX), 1);
    emulator.scroll_to_start();
    assert_eq!(emulator.view().rows_above_end(), 2);
    assert_eq!(emulator.scroll_by(i32::MIN), 0);

    emulator.feed(b"\x1b[?1049h");
    assert!(emulator.view().is_alternate());
    assert_eq!(emulator.scroll_by(-1), 0);
}

#[test]
fn a_row_is_marked_as_wrapped_where_a_wide_character_did_not_fit() {
    let emulator = fed(6, 3, "abc中文字z");
    let view = emulator.view();

    assert_eq!(wrapped_rows(&emulator), [0]);
    assert_eq!(view.text(), "abc中\n文字z");
    assert_eq!(view.cell(5, 0).map(|cell| cell.text), Some(""));
}

#[test]
fn a_wrap_is_marked_while_the_user_reads_the_history() {
    let mut emulator = fed(6, 2, "1\r\n2\r\n3\r\nabcde");
    emulator.scroll_by(-1);

    emulator.feed("中".as_bytes());
    emulator.scroll_to_end();

    assert_eq!(emulator.view().text(), "abcde\n中");
    assert_eq!(wrapped_rows(&emulator), [0]);
}

#[test]
fn a_filled_last_column_needs_no_filler() {
    let moved_back = fed(4, 2, "abcd\x1b[1;4H中");

    assert_eq!(moved_back.view().text(), "abcd\n中");
    assert_eq!(wrapped_rows(&moved_back), [0]);
}

#[test]
fn no_text_ever_holds_a_filler() {
    let mut emulator = fed(6, 2, "a\u{10fffe}b\r\nabcde中\r\nabcde中");
    emulator.scroll_to_start();
    let from_start = emulator.view().text();
    emulator.scroll_to_end();

    assert!(!from_start.contains(FILLER));
    assert!(!emulator.live_text().contains(FILLER));
    assert_eq!(from_start, "ab\nabcde");
}

#[test]
fn app_text_goes_below_everything_and_keeps_the_childs_style() {
    let mut emulator = fed(10, 5, "one\r\ntwo\x1b[31m\x1b[1;2H");

    emulator.write_app_text(&Text::from(Line::from("app").bold()));
    emulator.feed(b"x");

    assert_eq!(emulator.view().text(), "one\ntwo\napp\nx");
    let style_at = |row| {
        emulator
            .view()
            .cell(0, row)
            .map(|cell| (cell.style.fg, cell.style.add_modifier))
    };
    assert_eq!(style_at(2), Some((None, Modifier::BOLD)));
    assert_eq!(
        style_at(3),
        Some((Some(Color::Indexed(1)), Modifier::empty()))
    );
}

#[test]
fn app_text_scrolls_a_full_screen_and_starts_at_the_top_of_an_empty_one() {
    let mut full = fed(5, 2, "1\r\n2");
    full.write_app_text(&Text::from("app"));
    assert_eq!(full.view().text(), "app");
    full.scroll_to_start();
    assert_eq!(full.view().text(), "1\n2");

    let mut empty = emulator(5, 2);
    empty.write_app_text(&Text::from("app"));
    assert_eq!(empty.view().text(), "app");
}

#[test]
fn app_text_and_a_new_size_never_land_inside_a_sequence_or_a_character() {
    let output = "a\x1b[31mé\x1b]0;t\x07b";

    for cut in 0..=output.len() {
        let mut emulator = emulator(10, 6);
        let (first, second) = output.as_bytes().split_at(cut);
        emulator.feed(first);
        emulator.write_app_text(&Text::from("app"));
        emulator.resize(Size::new(9, 6));
        emulator.feed(second);

        let text = emulator.view().text();
        assert_eq!(text.replace("app", "").replace('\n', ""), "aéb", "at {cut}");
    }
}

#[test]
fn a_new_child_continues_below_with_nothing_left_of_the_modes() {
    let mut emulator = fed(
        10,
        6,
        "old\x1b[?1h\x1b[?2004h\x1b[?1003h\x1b[?25l\x1b[31m\x1b[2;3r\x1b[?6h\x1b[3",
    );

    emulator.start_child();
    emulator.feed(b"mnew");

    let view = emulator.view();
    assert_eq!(view.text(), "old\nmnew");
    assert_eq!(emulator.modes(), PaneModes::default());
    assert_eq!(view.cell(0, 1).map(|cell| cell.style), Some(Style::new()));
    assert_eq!(view.cursor(), Some(Position::new(4, 1)));
    assert_eq!(
        emulator.parser.screen().mouse_protocol_mode(),
        vt100::MouseProtocolMode::None
    );
}

#[test]
fn a_new_child_leaves_the_alternate_screen_and_keeps_the_history() {
    let mut emulator = fed(10, 2, "1\r\n2\r\n3\x1b[?1049hfull");
    emulator.scroll_by(-5);

    emulator.start_child();
    emulator.feed(b"new");

    assert!(!emulator.view().is_alternate());
    assert_eq!(emulator.view().text(), "3\nnew");
    emulator.scroll_to_start();
    assert_eq!(emulator.view().text(), "1\n2");
}

#[test]
fn a_new_child_cannot_go_back_to_a_cursor_the_old_one_saved() {
    let mut emulator = fed(10, 4, "\x1b[1;5H\x1b7\x1b[1;1Hold");

    emulator.start_child();
    emulator.feed(b"\x1b8new");

    assert_eq!(emulator.view().text(), "old\nnew");
}

#[test]
fn the_scanner_knows_which_characters_the_emulator_gives_two_cells() {
    let mut emulator = emulator(8, 2);
    let characters = ('\u{a0}'..='\u{33ff}').chain('\u{a000}'..='\u{1fbff}');
    for character in characters {
        let pieces = OutputScanner::default().scan(character.to_string().as_bytes());
        let is_wide = pieces.contains(&Piece::WideCharacter(character));

        emulator.feed(format!("\x1b[H\x1b[2K{character}").as_bytes());

        let columns = emulator.view().cell(0, 0).map(|cell| cell.columns);
        assert_eq!(columns, Some(if is_wide { 2 } else { 1 }), "{character:?}");
    }
}

/// Repeatable numbers, so a failure can be run again.
struct Numbers(u64);

impl Numbers {
    fn next_below(&mut self, limit: u16) -> u16 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        u16::try_from(self.0 % u64::from(limit)).unwrap_or(0)
    }

    fn next_of<T: Copy>(&mut self, choices: &[T]) -> T {
        let num_choices = u16::try_from(choices.len()).expect("few choices");
        choices[usize::from(self.next_below(num_choices))]
    }

    fn next_size(&mut self) -> Size {
        Size::new(self.next_below(12), self.next_below(12))
    }

    fn next_output(&mut self) -> Vec<u8> {
        match self.next_below(4) {
            0 => self
                .next_of(&[
                    "a",
                    "中",
                    "👨\u{200d}👩",
                    "e\u{301}",
                    "\r\n",
                    "\t",
                    "\x08",
                    "\x1bM",
                    "\x1bc",
                    "\x1b7",
                    "\x1b8",
                    "\u{10fffe}",
                ])
                .into(),
            1 => (0..3)
                .map(|_| self.next_of(b"\x1b[\xff\xe4\xb8;]\x07P\\"))
                .collect(),
            2 => {
                let mode = self.next_of(&[1, 6, 9, 25, 47, 1000, 1003, 1005, 1006, 1049, 2004]);
                let switch = self.next_of(&['h', 'l']);
                format!("\x1b[?{mode}{switch}").into_bytes()
            }
            _ => {
                let (first, second) = (self.next_below(14), self.next_below(14));
                let end = char::from(self.next_of(b"@ABCDEFGHJKLMPSTXdmrn"));
                format!("\x1b[{first};{second}{end}").into_bytes()
            }
        }
    }
}

#[test]
fn no_output_and_no_size_can_make_it_panic() {
    for seed in 1..=100 {
        let mut numbers = Numbers(seed);
        let mut emulator = Emulator::new(numbers.next_size(), 5);
        for _ in 0..500 {
            match numbers.next_below(12) {
                0 => _ = emulator.resize(numbers.next_size()),
                1 => emulator.write_app_text(&Text::from("app 中")),
                2 => emulator.start_child(),
                3 => _ = emulator.scroll_by(i32::from(numbers.next_below(9)) - 4),
                _ => _ = emulator.feed(&numbers.next_output()),
            }
            assert!(!emulator.view().text().contains(FILLER));
            emulator.view().cursor();
        }
    }
}
```

Create `crates/avandar-tui-pty/src/screen/emulator/tests/edges.rs`:

```rust
use super::*;

#[test]
fn a_replacement_keeps_one_cell_at_every_byte_split() {
    let cases: &[&[u8]] = &[
        b"a\xffb",
        b"a\xe4\xb8b",
        "a\u{fffd}b".as_bytes(),
        "a\u{17d8}b".as_bytes(),
        "a\u{fdd0}b".as_bytes(),
    ];
    for bytes in cases {
        for cut in 0..=bytes.len() {
            let mut pane = emulator(8, 2);
            let (first, second) = bytes.split_at(cut);
            pane.feed(first);
            pane.feed(second);

            assert_eq!(pane.live_text(), "a\u{fffd}b", "{bytes:?} at {cut}");
            let view = pane.view();
            assert_eq!(view.text(), "a\u{fffd}b");
            assert_eq!(view.cell(1, 0), Some(PaneCell::new("\u{fffd}", Style::new(), 1)));
            assert_eq!(view.cell(2, 0).unwrap().text, "b");
            assert_eq!(view.cursor(), Some(Position::new(3, 0)));
            assert_eq!(pane.parser.screen().cell(0, 1).unwrap().contents(), "\u{fdd0}");
        }
    }
}

#[test]
fn a_size_is_never_too_small_for_the_emulator() {
    let mut emulator = emulator(0, 0);
    assert_eq!(emulator.size(), Size::new(2, 2));

    emulator.feed("中文a".as_bytes());
    assert!(!emulator.resize(Size::new(1, 1)));
    assert!(emulator.resize(Size::new(3, 0)));
    emulator.feed("中文a".as_bytes());
    assert_eq!(emulator.size(), Size::new(3, 2));
}

#[test]
fn a_narrower_screen_may_cut_a_wide_character_on_either_screen() {
    for (enter, hide, show) in [
        ("", "", ""),
        ("\x1b[?47h", "", ""),
        ("\x1b[?47h", "\x1b[?47l", "\x1b[?47h"),
        ("", "\x1b[?1049h", "\x1b[?1049l"),
    ] {
        for wide in ["☰", "🫩", "ｶﾞ中"] {
            for edit in ["\x1b[K", "x", "\x1b[P", "\x1b[X"] {
                let mut pane = fed(8, 3, &format!("{enter}\x1b[1;3H{wide}{hide}"));
                let width = if wide == "ｶﾞ中" { 5 } else { 3 };
                let alternate = pane.view().is_alternate();
                assert!(pane.resize(Size::new(width, 3)));
                assert_eq!(pane.view().is_alternate(), alternate);
                pane.feed(show.as_bytes());
                assert_eq!(pane.view().cell(width - 1, 0).unwrap().text, "");
                pane.feed(format!("\x1b[1;{width}H{edit}\x1b[2;1Hok").as_bytes());
                assert!(pane.live_text().ends_with("ok"));
            }
        }
    }
}

#[test]
fn a_shrink_keeps_a_split_command_and_origin_relative_positioning() {
    for at_decoder in [false, true] {
        let mut pane = fed(8, 5, "ab中\x1b[2;4r\x1b[?6h\x1b[1;1H\x1b[1m");
        if at_decoder {
            // Exercise the decoder independently of the scanner's holdback.
            pane.parser.process(b"\x1b[3");
        } else {
            pane.feed(b"\x1b[3");
        }
        pane.resize(Size::new(3, 5));
        assert_eq!(pane.view().cursor(), Some(Position::new(0, 1)));
        if at_decoder {
            pane.parser.process(b"1m");
        } else {
            pane.feed(b"1m");
        }
        pane.feed(b"\x1b[2;1Hok");
        let style = Style::new().fg(Color::Indexed(1)).add_modifier(Modifier::BOLD);
        assert_eq!(pane.view().cell(0, 2), Some(PaneCell::new("o", style, 1)));
        assert_eq!(pane.live_text(), "ab\n\nok");
    }
}

#[test]
fn a_shrink_without_a_cut_keeps_both_edges_and_saved_cursors() {
    for active in ["", "\x1b[?47l"] {
        let mut pane = fed(8, 3, "abc\x1b[1;3H\x1b7\x1b[?47hxyz\x1b[1;3H\x1b7");
        pane.feed(active.as_bytes());
        pane.resize(Size::new(3, 3));
        assert_eq!(pane.view().is_alternate(), active.is_empty());
        for (switch, expected) in [(LEAVE_ALTERNATE, "abc"), (ENTER_ALTERNATE, "xyz")] {
            pane.feed(switch);
            assert_eq!(pane.live_text(), expected);
            assert_eq!(pane.view().cursor(), Some(Position::new(2, 0)));
            pane.feed(b"\x1b[2;1H\x1b8");
            assert_eq!(pane.view().cursor(), Some(Position::new(2, 0)));
        }
    }
}

#[test]
fn a_resize_keeps_the_users_place_in_the_history() {
    let mut emulator = fed(6, 2, "1\r\n2\r\n3\r\nabc中");
    emulator.scroll_by(-1);

    emulator.resize(Size::new(4, 2));

    assert_eq!(emulator.view().rows_above_end(), 1);
    assert_eq!(emulator.view().text(), "2\n3");
    emulator.scroll_to_end();
    emulator.feed(b"\x1b[2;4H\x1b[Xx");
    assert_eq!(emulator.live_text(), "3\nabcx");
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-pty screen::`

Expected: FAIL to compile, with ``cannot find type `Emulator` in this scope``.

- [ ] **Step 3: Write the emulator, its view and the app's text**

In `crates/avandar-tui-pty/src/screen/app_text.rs`, replace:

```rust
#[cfg(test)]
```

with:

```rust
//! The app's own text, as output for the emulator.

use std::fmt::Write as _;

use ratatui::{
    style::{Color, Modifier, Style},
    text::Text,
};

const RESET_STYLE: &str = "\x1b[0m";

/// `text` with its styles, one row per line, ending on a new row. Without
/// control characters, so it cannot change a mode or move the cursor.
pub(super) fn text_to_output(text: &Text<'_>) -> String {
    let mut output = String::new();
    for line in &text.lines {
        let line_style = text.style.patch(line.style);
        for span in &line.spans {
            push_style(&mut output, line_style.patch(span.style));
            output.extend(
                span.content
                    .chars()
                    .filter(|character| !character.is_control()),
            );
        }
        output.push_str(RESET_STYLE);
        output.push_str("\r\n");
    }
    output
}

fn push_style(output: &mut String, style: Style) {
    let attributes = [
        (Modifier::BOLD, "1"),
        (Modifier::DIM, "2"),
        (Modifier::ITALIC, "3"),
        (Modifier::UNDERLINED, "4"),
        (Modifier::REVERSED, "7"),
    ];
    output.push_str("\x1b[0");
    for (modifier, code) in attributes {
        if style.add_modifier.contains(modifier) {
            output.push(';');
            output.push_str(code);
        }
    }
    if let Some(color) = style.fg {
        push_color(output, color, 30);
    }
    if let Some(color) = style.bg {
        push_color(output, color, 40);
    }
    output.push('m');
}

/// `base` is 30 for text and 40 for the background.
fn push_color(output: &mut String, color: Color, base: u8) {
    let index = match color {
        Color::Reset => return,
        Color::Rgb(red, green, blue) => {
            // Writing to a string cannot fail.
            let _ = write!(output, ";{};2;{red};{green};{blue}", base + 8);
            return;
        }
        Color::Black => 0,
        Color::Red => 1,
        Color::Green => 2,
        Color::Yellow => 3,
        Color::Blue => 4,
        Color::Magenta => 5,
        Color::Cyan => 6,
        Color::Gray => 7,
        Color::DarkGray => 8,
        Color::LightRed => 9,
        Color::LightGreen => 10,
        Color::LightYellow => 11,
        Color::LightBlue => 12,
        Color::LightMagenta => 13,
        Color::LightCyan => 14,
        Color::White => 15,
        Color::Indexed(index) => index,
    };
    let _ = write!(output, ";{};5;{index}", base + 8);
}

#[cfg(test)]
```

In `crates/avandar-tui-pty/src/screen/view.rs`, replace:

```rust
//! The emulator's screen, read as a [`PaneScreen`].
```

with:

```rust
//! The emulator's screen, read as a [`PaneScreen`].

use ratatui::{
    layout::{Position, Size},
    style::{Color, Modifier, Style},
};

use super::{PaneCell, PaneModes, PaneScreen, scanner::{FILLER, REPLACEMENT}};

/// The two reserved cells have different meanings for a reader.
fn visible_text(text: &str) -> &str {
    if text.starts_with(FILLER) {
        ""
    } else if text.starts_with(REPLACEMENT) {
        "\u{fffd}"
    } else {
        text
    }
}

/// The visible part of an emulator's screen.
pub struct ScreenView<'a> {
    screen: &'a vt100::Screen,
}

impl<'a> ScreenView<'a> {
    pub(super) const fn new(screen: &'a vt100::Screen) -> Self {
        Self { screen }
    }

    fn row_text(&self, row: u16) -> String {
        let text: String = (0..self.size().width)
            .filter_map(|column| self.cell(column, row))
            .filter(|cell| cell.columns > 0)
            .map(|cell| if cell.text.is_empty() { " " } else { cell.text })
            .collect();
        text.trim_end().to_owned()
    }
}

impl PaneScreen for ScreenView<'_> {
    fn size(&self) -> Size {
        let (rows, columns) = self.screen.size();
        Size::new(columns, rows)
    }

    fn cell(&self, column: u16, row: u16) -> Option<PaneCell<'_>> {
        // Rows of the history keep the width they were written with.
        if column >= self.size().width {
            return None;
        }
        let cell = self.screen.cell(row, column)?;
        let columns = if cell.is_wide_continuation() {
            0
        } else if cell.is_wide() {
            2
        } else {
            1
        };
        let text = visible_text(cell.contents());
        Some(PaneCell::new(text, cell_style(cell), columns))
    }

    fn cursor(&self) -> Option<Position> {
        if self.screen.hide_cursor() {
            return None;
        }
        let size = self.size();
        let (row, column) = self.screen.cursor_position();
        let row = u16::try_from(usize::from(row) + self.screen.scrollback()).ok()?;
        // After the last column is written the cursor waits beyond it.
        let column = column.min(size.width.saturating_sub(1));
        (row < size.height).then_some(Position::new(column, row))
    }

    fn text(&self) -> String {
        let rows: Vec<String> = (0..self.size().height)
            .map(|row| self.row_text(row))
            .collect();
        rows.join("\n").trim_end_matches('\n').to_owned()
    }

    fn is_row_wrapped(&self, row: u16) -> bool {
        self.screen.row_wrapped(row)
    }

    fn is_alternate(&self) -> bool {
        self.screen.alternate_screen()
    }

    fn rows_above_end(&self) -> usize {
        self.screen.scrollback()
    }

    fn modes(&self) -> PaneModes {
        PaneModes {
            is_application_cursor: self.screen.application_cursor(),
            is_bracketed_paste: self.screen.bracketed_paste(),
        }
    }
}

fn cell_style(cell: &vt100::Cell) -> Style {
    let modifiers = [
        (cell.bold(), Modifier::BOLD),
        (cell.dim(), Modifier::DIM),
        (cell.italic(), Modifier::ITALIC),
        (cell.underline(), Modifier::UNDERLINED),
        (cell.inverse(), Modifier::REVERSED),
    ];
    let mut style = Style::new();
    style.fg = to_color(cell.fgcolor());
    style.bg = to_color(cell.bgcolor());
    modifiers
        .into_iter()
        .filter(|(is_on, _)| *is_on)
        .fold(style, |style, (_, modifier)| style.add_modifier(modifier))
}

const fn to_color(color: vt100::Color) -> Option<Color> {
    match color {
        vt100::Color::Default => None,
        vt100::Color::Idx(index) => Some(Color::Indexed(index)),
        vt100::Color::Rgb(red, green, blue) => Some(Color::Rgb(red, green, blue)),
    }
}
```

In `crates/avandar-tui-pty/src/screen/emulator.rs`, replace:

```rust
#[cfg(test)]
```

with:

```rust
//! The only code that feeds the emulator.
//!
//! It is fed whole characters and sequences only, so app text and a new size
//! never land inside one.

use ratatui::{
    layout::{Position, Size},
    text::Text,
};

use super::{
    PaneModes, PaneScreen as _,
    app_text::text_to_output,
    scanner::{FILLER, OutputScanner, Piece},
    view::ScreenView,
};
use crate::queries::Question;

/// A wide character needs two columns, and the emulator cannot scroll a single
/// row.
const SMALLEST_SIZE: Size = Size::new(2, 2);

/// Switches between the two screens and leaves what is on both.
const ENTER_ALTERNATE: &[u8] = b"\x1b[?47h";
const LEAVE_ALTERNATE: &[u8] = b"\x1b[?47l";

/// Turns off what a child may have asked for, without touching what it drew:
/// cursor keys, origin mode, a hidden cursor, the mouse, marked pastes, the
/// keypad, styles and the scroll region.
const RESET_MODES: &[u8] = b"\x1b[?1l\x1b[?6l\x1b[?25h\x1b[?9l\x1b[?1000l\x1b[?1002l\
\x1b[?1003l\x1b[?1005l\x1b[?1006l\x1b[?2004l\x1b>\x1b[0m\x1b[r";

/// A question, and where the cursor was when it came.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AskedQuestion {
    pub question: Question,
    pub cursor: Position,
}

/// A child's screen with its history, and the user's place in it.
pub struct Emulator {
    parser: vt100::Parser,
    scanner: OutputScanner,
}

impl Emulator {
    pub fn new(size: Size, scrollback_rows: usize) -> Self {
        let size = limit_size(size);
        Self {
            parser: vt100::Parser::new(size.height, size.width, scrollback_rows),
            scanner: OutputScanner::default(),
        }
    }

    /// Applies a child's output and returns what it asked on the way.
    pub fn feed(&mut self, output: &[u8]) -> Vec<AskedQuestion> {
        let pieces = self.scanner.scan(output);
        self.apply(pieces)
    }

    /// Writes `text` below everything on the live screen, on rows of its own.
    pub fn write_app_text(&mut self, text: &Text<'_>) {
        let child_style = self.parser.screen().attributes_formatted();
        self.start_fresh_row();
        let pieces = OutputScanner::default().scan(text_to_output(text).as_bytes());
        self.apply(pieces);
        self.parser.process(&child_style);
    }

    /// Makes room for a new child: below the rows of the one before, with
    /// nothing left of its modes or of a sequence it did not finish.
    pub fn start_child(&mut self) {
        self.scanner = OutputScanner::default();
        self.parser.process(LEAVE_ALTERNATE);
        // Resetting the scroll region moves the cursor.
        let cursor = self.cursor();
        self.parser.process(RESET_MODES);
        self.move_cursor(cursor);
        self.start_fresh_row();
        self.parser.process(b"\x1b7");
        self.scroll_to_end();
    }

    /// `false` when the size was already this one.
    pub fn resize(&mut self, size: Size) -> bool {
        let size = limit_size(size);
        let current = self.size();
        if size == current {
            return false;
        }
        if size.width < current.width {
            // Only the screen travels. Neither decoder state nor the scanner's
            // partial command may consume a byte of the repair.
            let mut scratch = Self::new(SMALLEST_SIZE, 0);
            std::mem::swap(self.parser.screen_mut(), scratch.parser.screen_mut());
            scratch.erase_cut_characters(size.width);
            std::mem::swap(self.parser.screen_mut(), scratch.parser.screen_mut());
        }
        self.parser.screen_mut().set_size(size.height, size.width);
        true
    }

    pub fn size(&self) -> Size {
        self.view().size()
    }

    pub fn modes(&self) -> PaneModes {
        self.view().modes()
    }

    /// The screen as the user sees it.
    pub fn view(&self) -> ScreenView<'_> {
        ScreenView::new(self.parser.screen())
    }

    /// The live screen as text, wherever the user has scrolled.
    pub fn live_text(&mut self) -> String {
        self.on_live_screen(|emulator| emulator.view().text())
    }

    /// Negative is toward the oldest row. Returns the rows moved.
    pub fn scroll_by(&mut self, rows: i32) -> i32 {
        let before = self.parser.screen().scrollback();
        let distance = usize::try_from(rows.unsigned_abs()).unwrap_or(usize::MAX);
        let wanted = if rows < 0 {
            before.saturating_add(distance)
        } else {
            before.saturating_sub(distance)
        };
        self.parser.screen_mut().set_scrollback(wanted);
        let after = self.parser.screen().scrollback();
        let moved = i32::try_from(before.abs_diff(after)).unwrap_or(i32::MAX);
        if after > before { -moved } else { moved }
    }

    pub fn scroll_to_start(&mut self) {
        self.parser.screen_mut().set_scrollback(usize::MAX);
    }

    pub fn scroll_to_end(&mut self) {
        self.parser.screen_mut().set_scrollback(0);
    }

    fn apply(&mut self, pieces: Vec<Piece>) -> Vec<AskedQuestion> {
        let mut asked = Vec::new();
        for piece in pieces {
            match piece {
                Piece::Output(bytes) => self.parser.process(&bytes),
                Piece::WideCharacter(character) => self.write_wide(character),
                Piece::Question(question) => asked.push(AskedQuestion {
                    question,
                    cursor: self.cursor(),
                }),
            }
        }
        asked
    }

    /// The emulator marks a row as wrapped only when its last column is
    /// filled. A wide character that does not fit leaves it empty, and a copy
    /// would then break the line there.
    fn write_wide(&mut self, character: char) {
        if self.is_last_column_left_empty() {
            self.write_character(FILLER);
        }
        self.write_character(character);
    }

    fn write_character(&mut self, character: char) {
        self.parser
            .process(character.encode_utf8(&mut [0; 4]).as_bytes());
    }

    fn is_last_column_left_empty(&mut self) -> bool {
        let last_column = self.size().width - 1;
        let (row, column) = self.parser.screen().cursor_position();
        column == last_column
            && self.on_live_screen(|emulator| {
                emulator
                    .parser
                    .screen()
                    .cell(row, column)
                    .is_some_and(|cell| !cell.has_contents() && !cell.is_wide_continuation())
            })
    }

    /// The cursor on the live screen, never beyond the last column.
    fn cursor(&self) -> Position {
        let (row, column) = self.parser.screen().cursor_position();
        Position::new(column.min(self.size().width - 1), row)
    }

    /// Moves the cursor to the first row below everything drawn. Scrolls when
    /// there is none.
    fn start_fresh_row(&mut self) {
        let cursor = self.cursor();
        let last_row = self.last_row_with_text();
        let Some(last_row) = last_row.filter(|last_row| *last_row >= cursor.y) else {
            self.move_cursor(Position::new(0, cursor.y));
            return;
        };
        self.move_cursor(Position::new(0, last_row));
        self.parser.process(b"\r\n");
    }

    fn last_row_with_text(&mut self) -> Option<u16> {
        self.on_live_screen(|emulator| {
            let (rows, columns) = emulator.parser.screen().size();
            (0..rows).rev().find(|row| {
                (0..columns).any(|column| {
                    emulator
                        .parser
                        .screen()
                        .cell(*row, column)
                        .is_some_and(vt100::Cell::has_contents)
                })
            })
        })
    }

    /// Row and column by themselves, because the usual sequence for both
    /// depends on a mode of the child.
    fn move_cursor(&mut self, cursor: Position) {
        let row = u32::from(cursor.y) + 1;
        let column = u32::from(cursor.x) + 1;
        self.parser
            .process(format!("\x1b[{row}d\x1b[{column}G").as_bytes());
    }

    /// On the temporary decoder, clear only a wide lead at the new edge of
    /// either live grid. Mode 47 retains both grids and both saved cursors.
    fn erase_cut_characters(&mut self, new_width: u16) {
        let offset = self.parser.screen().scrollback();
        let there_and_back = if self.view().is_alternate() {
            [LEAVE_ALTERNATE, ENTER_ALTERNATE]
        } else {
            [ENTER_ALTERNATE, LEAVE_ALTERNATE]
        };
        for switch in there_and_back {
            self.parser.process(switch);
            self.erase_wide_characters_at(new_width - 1);
        }
        self.parser.screen_mut().set_scrollback(offset);
    }

    fn erase_wide_characters_at(&mut self, column: u16) {
        self.scroll_to_end();
        let cursor = self.cursor();
        for row in 0..self.size().height {
            let is_wide = self
                .parser
                .screen()
                .cell(row, column)
                .is_some_and(vt100::Cell::is_wide);
            if is_wide {
                self.move_cursor(Position::new(column, row));
                self.parser.process(b"\x1b[X");
            }
        }
        self.move_cursor(cursor);
    }

    /// Runs `read` with the view at the live screen, then puts it back.
    fn on_live_screen<R>(&mut self, read: impl FnOnce(&Self) -> R) -> R {
        let offset = self.parser.screen().scrollback();
        self.parser.screen_mut().set_scrollback(0);
        let result = read(self);
        self.parser.screen_mut().set_scrollback(offset);
        result
    }
}

fn limit_size(size: Size) -> Size {
    Size::new(
        size.width.max(SMALLEST_SIZE.width),
        size.height.max(SMALLEST_SIZE.height),
    )
}

#[cfg(test)]
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-pty screen::`

Expected: PASS, 43 tests: 26 of `screen::emulator` and 4 of `screen::app_text`
are new.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-pty/src
git commit -m "feat(pty): keep a child's screen, its history and the app's own text"
```

### Task 6: Characters over several cells

**Files:**

- Create: `crates/avandar-tui-pty/src/screen/clusters.rs`, `crates/avandar-tui-pty/src/screen/clusters/tests.rs`
- Change: `crates/avandar-tui-pty/src/screen.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-pty/src/screen.rs`, replace:

```rust
mod app_text;
```

with:

```rust
mod app_text;
pub mod clusters;
```

Create `crates/avandar-tui-pty/src/screen/clusters.rs`:

```rust
#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-pty/src/screen/clusters/tests.rs`:

```rust
use ratatui::layout::Size;

use super::*;
use crate::{PaneScreen as _, screen::emulator::Emulator};

/// The row and column of each cell.
type Places = Vec<(usize, u16)>;

const FAMILY: &str = "👨\u{200d}👩\u{200d}👧";

/// The clusters on a screen of `columns` by 6 after `output`, each with its
/// text and the row and column of its cells.
fn clusters_after(columns: u16, output: &str) -> Vec<(String, Places)> {
    let mut emulator = Emulator::new(Size::new(columns, 6), 0);
    emulator.feed(output.as_bytes());
    let view = emulator.view();
    let rows: Vec<CellRow<'_>> = (0..6)
        .map(|row| CellRow {
            cells: (0..columns)
                .filter_map(|column| view.cell(column, row))
                .collect(),
            is_wrapped: view.is_row_wrapped(row),
        })
        .collect();
    find_clusters(&rows)
        .into_iter()
        .map(|cluster| {
            let places = cluster
                .places
                .iter()
                .map(|place| (place.row, place.column))
                .collect();
            (cluster.text, places)
        })
        .collect()
}

#[test]
fn each_kind_of_long_character_is_found_with_its_cells() {
    let expected = [
        (FAMILY, vec![(0, 1), (0, 3), (0, 5)]),
        ("👍🏽", vec![(0, 1), (0, 3)]),
        ("🏳\u{fe0f}\u{200d}🌈", vec![(0, 1), (0, 2)]),
        ("🇺🇸", vec![(0, 1), (0, 2)]),
        ("क\u{94d}\u{200d}ष", vec![(0, 1), (0, 2)]),
        ("ｶ\u{ff9e}", vec![(0, 1), (0, 2)]),
    ];

    for (character, places) in expected {
        assert_eq!(
            clusters_after(12, &format!("a{character}b")),
            [(character.to_owned(), places)]
        );
    }
}

#[test]
fn ordinary_text_has_none() {
    assert_eq!(clusters_after(12, "plain é e\u{301} 中文 👨 👩"), []);
}

#[test]
fn a_family_is_one_wherever_its_row_breaks() {
    for num_before in 0..=6 {
        let before = "x".repeat(num_before);
        let clusters = clusters_after(6, &format!("{before}{FAMILY}z"));

        assert_eq!(clusters.len(), 1, "after {num_before}");
        assert_eq!(clusters[0].0, FAMILY, "after {num_before}");
        assert_eq!(clusters[0].1.len(), 3, "after {num_before}");
    }
}

#[test]
fn neighbors_and_colors_do_not_change_what_belongs_together() {
    let two = clusters_after(14, &format!("{FAMILY}{FAMILY}"));
    assert_eq!(two.len(), 2);
    assert_eq!(two[1].1, [(0, 6), (0, 8), (0, 10)]);

    let colored = clusters_after(12, "\x1b[31m👨\u{200d}\x1b[32m👩\u{200d}\x1b[33m👧");
    assert_eq!(colored.len(), 1);
    assert_eq!(colored[0].0, FAMILY);
}

#[test]
fn a_row_that_ends_in_a_joiner_goes_on_without_a_mark() {
    let after_a_full_row = clusters_after(4, "ab👨\u{200d}\r\n👩\u{200d}👧");
    assert_eq!(after_a_full_row.len(), 1);
    assert_eq!(after_a_full_row[0].0, FAMILY);
    assert_eq!(after_a_full_row[0].1, [(0, 2), (1, 0), (1, 2)]);
    let after_a_gap = clusters_after(5, "ab👨\u{200d}\r\n👩\u{200d}👧z");
    assert_eq!(after_a_gap, after_a_full_row);

    // The row has room, the next row has no emoji, and nothing is joined.
    assert_eq!(clusters_after(6, "ab👨\u{200d}\r\n👩"), []);
    assert_eq!(clusters_after(4, "ab👨\u{200d}\r\nz"), []);
    assert_eq!(clusters_after(4, "ab👨\r\n👩"), []);
}

#[test]
fn a_gap_before_the_wrap_is_not_part_of_the_character() {
    let clusters = clusters_after(5, &format!("ab{FAMILY}"));

    assert_eq!(clusters.len(), 1);
    assert_eq!(clusters[0].0, FAMILY);
    assert_eq!(clusters[0].1, [(0, 2), (1, 0), (1, 2)]);
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-pty screen::clusters`

Expected: FAIL to compile, with ``cannot find function `find_clusters` in this
scope``.

- [ ] **Step 3: Write the search**

In `crates/avandar-tui-pty/src/screen/clusters.rs`, replace:

```rust
#[cfg(test)]
```

with:

```rust
//! Characters that cover several cells.
//!
//! The emulator gives every code point its own cells, so one character of the
//! reader, a family for example, can lie in several of them and even on two
//! rows. Drawing and copying ask here which cells belong together.

use unicode_segmentation::UnicodeSegmentation as _;

use super::PaneCell;

const JOINER: char = '\u{200d}';

/// One row of cells, and whether it goes on in the next one.
pub struct CellRow<'a> {
    pub cells: Vec<PaneCell<'a>>,
    pub is_wrapped: bool,
}

/// A character over more than one cell of text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cluster {
    /// The whole character.
    pub text: String,
    /// Its cells with text, in order. Never fewer than two.
    pub places: Vec<CellPlace>,
}

/// Where one cell with text is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellPlace {
    /// Counted from the first row given.
    pub row: usize,
    pub column: u16,
    /// 1 or 2.
    pub columns: u16,
}

/// The characters in `rows` that cover several cells, in reading order.
pub fn find_clusters(rows: &[CellRow<'_>]) -> Vec<Cluster> {
    let mut clusters = Vec::new();
    let mut first_row = 0;
    for (index, row) in rows.iter().enumerate() {
        let is_continued = rows
            .get(index + 1)
            .is_some_and(|next_row| does_row_continue(row, next_row));
        if !is_continued {
            let lines = rows.get(first_row..=index).unwrap_or_default();
            find_in_line(lines, first_row, &mut clusters);
            first_row = index + 1;
        }
    }
    clusters
}

/// Whether the text of `row` goes on in `next_row`. A console may break a row
/// inside a character without saying so, and then a joiner stands at the end.
pub fn does_row_continue(row: &CellRow<'_>, next_row: &CellRow<'_>) -> bool {
    if row.is_wrapped {
        return true;
    }
    let mut from_the_end = row.cells.iter().rev().filter(|cell| cell.columns > 0);
    let is_joined = from_the_end
        .by_ref()
        .take(2)
        .find(|cell| !cell.text.trim().is_empty())
        .is_some_and(|cell| cell.text.ends_with(JOINER));
    is_joined
        && next_row
            .cells
            .first()
            .and_then(|cell| cell.text.chars().next())
            .is_some_and(is_emoji)
}

fn find_in_line(rows: &[CellRow<'_>], first_row: usize, clusters: &mut Vec<Cluster>) {
    let is_simple = rows
        .iter()
        .all(|row| row.cells.iter().all(|cell| cell.text.is_ascii()));
    if is_simple {
        return;
    }
    let (text, starts) = join_cells(rows, first_row);
    let mut remaining_starts = starts.as_slice();
    for (offset, cluster) in text.grapheme_indices(true) {
        let end = offset + cluster.len();
        let num_cells = remaining_starts.partition_point(|(start, _)| *start < end);
        let (cells, after) = remaining_starts.split_at(num_cells);
        remaining_starts = after;
        if cells.len() > 1 {
            clusters.push(Cluster {
                text: cluster.to_owned(),
                places: cells.iter().map(|(_, place)| *place).collect(),
            });
        }
    }
}

/// The text of `rows` as one line, and where in it each cell starts.
fn join_cells(rows: &[CellRow<'_>], first_row: usize) -> (String, Vec<(usize, CellPlace)>) {
    let mut text = String::new();
    let mut starts = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let has_next_row = index + 1 < rows.len();
        for (column, cell) in (0..).zip(&row.cells) {
            let is_last_column = usize::from(column) + 1 == row.cells.len();
            // The column a wide character did not fit into is not text.
            let is_gap = has_next_row && is_last_column && cell.text.is_empty();
            if cell.columns == 0 || is_gap {
                continue;
            }
            let place = CellPlace {
                row: first_row + index,
                column,
                columns: cell.columns,
            };
            starts.push((text.len(), place));
            text.push_str(if cell.text.is_empty() { " " } else { cell.text });
        }
    }
    (text, starts)
}

/// Only an emoji is a picture that can be drawn without what is joined to it.
/// Other scripts use the same joiner to shape letters.
const fn is_emoji(character: char) -> bool {
    matches!(
        character,
        '\u{a9}' | '\u{ae}' | '\u{2190}'..='\u{2bff}' | '\u{3030}' | '\u{303d}' | '\u{3297}'
            | '\u{3299}' | '\u{1f000}'..='\u{1faff}'
    )
}

#[cfg(test)]
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-pty screen::clusters`

Expected: PASS, 6 tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-pty/src
git commit -m "feat(pty): find the characters that lie in several cells"
```

### Task 7: The program to start

**Files:**

- Create: `crates/avandar-tui-pty/src/lookup.rs`, `crates/avandar-tui-pty/src/lookup/tests.rs`, `crates/avandar-tui-pty/src/lookup/cmd_shim.rs`, `crates/avandar-tui-pty/src/lookup/cmd_shim/tests.rs`, `crates/avandar-tui-pty/src/lookup/windows_programs.rs`, `crates/avandar-tui-pty/src/lookup/windows_programs/tests.rs`
- Change: `crates/avandar-tui-pty/src/lib.rs`

- [ ] **Step 1: Write the failing tests**

The test of the `cmd.exe` line reads each line back through a small model of the
three readers it goes through: `cmd.exe` twice, then the program's own argument
parser.

In `crates/avandar-tui-pty/src/lib.rs`, replace:

```rust
mod keys;
```

with:

```rust
mod keys;
#[cfg_attr(not(test), expect(dead_code, reason = "a pane uses it"))]
mod lookup;
```

Create `crates/avandar-tui-pty/src/lookup.rs`:

```rust
mod cmd_shim;
mod windows_programs;

#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-pty/src/lookup/tests.rs`:

```rust
use std::collections::HashMap;

use super::*;

/// A made-up disk under one absolute root, so the same cases run everywhere.
struct Disk {
    root: PathBuf,
    files: HashMap<PathBuf, FileKind>,
}

impl Disk {
    fn new(files: &[(&str, FileKind)]) -> Self {
        let root = PathBuf::from(if cfg!(windows) { "C:\\" } else { "/" });
        let files = files
            .iter()
            .map(|(name, kind)| (root.join(name), *kind))
            .collect();
        Self { root, files }
    }

    fn find(&self, program: &str, search: &[&str], extensions: &[&str]) -> Option<String> {
        let directories = search.iter().map(|directory| {
            if directory.starts_with('.') || directory.is_empty() {
                PathBuf::from(directory)
            } else {
                self.root.join(directory)
            }
        });
        let search_path = std::env::join_paths(directories).expect("plain names");
        let extensions: Vec<OsString> = extensions.iter().map(OsString::from).collect();
        let found = ProgramSearch {
            directory: &self.root.join("work"),
            search_path: Some(&search_path),
            extensions: &extensions,
        }
        .find(OsStr::new(program), |path| {
            self.files.get(path).copied().unwrap_or(FileKind::Missing)
        })?;
        let relative = found.strip_prefix(&self.root).expect("an absolute path");
        Some(relative.to_string_lossy().replace('\\', "/"))
    }
}

use FileKind::{Executable, File};

#[test]
fn a_name_is_looked_up_in_order_and_only_programs_count() {
    let disk = Disk::new(&[
        ("one/tool", File),
        ("two/tool", Executable),
        ("three/tool", Executable),
    ]);

    assert_eq!(
        disk.find("tool", &["one", "two", "three"], &[]).as_deref(),
        Some("two/tool")
    );
    assert_eq!(disk.find("other", &["one", "two"], &[]), None);
    assert_eq!(disk.find("", &["one"], &[]), None);
}

#[test]
fn empty_and_relative_entries_are_skipped() {
    let disk = Disk::new(&[("work/tool", Executable), ("bin/tool", Executable)]);

    assert_eq!(
        disk.find("tool", &["", ".", "./work", "bin"], &[])
            .as_deref(),
        Some("bin/tool")
    );
}

#[test]
fn a_path_starts_at_the_childs_directory_and_is_not_looked_up() {
    let disk = Disk::new(&[
        ("work/bin/tool", File),
        ("elsewhere/tool", Executable),
        ("elsewhere/bin/other", Executable),
    ]);

    assert_eq!(
        disk.find("bin/tool", &["elsewhere"], &[]).as_deref(),
        Some("work/bin/tool")
    );
    assert_eq!(disk.find("bin/other", &["elsewhere"], &[]), None);

    let absolute = disk.root.join("elsewhere").join("tool");
    let absolute = absolute.to_str().expect("a plain path");
    assert_eq!(
        disk.find(absolute, &[], &[]).as_deref(),
        Some("elsewhere/tool")
    );
}

#[test]
fn extensions_are_tried_in_order_in_each_directory() {
    let disk = Disk::new(&[
        ("one/tool", Executable),
        ("one/tool.CMD", Executable),
        ("two/tool.EXE", Executable),
        ("two/tool.CMD", Executable),
    ]);
    let extensions = [".EXE", ".CMD"];

    assert_eq!(
        disk.find("tool", &["one", "two"], &extensions).as_deref(),
        Some("one/tool.CMD")
    );
    assert_eq!(
        disk.find("tool", &["two"], &extensions).as_deref(),
        Some("two/tool.EXE")
    );
    assert_eq!(
        disk.find("tool.CMD", &["two"], &extensions).as_deref(),
        Some("two/tool.CMD")
    );
}

#[test]
fn a_name_with_another_ending_still_gets_an_extension() {
    let disk = Disk::new(&[("bin/tool.v2.EXE", Executable)]);

    assert_eq!(
        disk.find("tool.v2", &["bin"], &[".EXE"]).as_deref(),
        Some("bin/tool.v2.EXE")
    );
}

#[cfg(windows)]
#[test]
fn a_backslash_is_a_separator_too() {
    let disk = Disk::new(&[("work/bin/tool.EXE", Executable)]);

    assert_eq!(
        disk.find("bin\\tool", &[], &[".EXE"]).as_deref(),
        Some("work/bin/tool.EXE")
    );
}
```

Create `crates/avandar-tui-pty/src/lookup/cmd_shim.rs`:

```rust
#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-pty/src/lookup/cmd_shim/tests.rs`:

```rust
use super::*;

const SCRIPT: &str = "C:\\Program Files\\Tools\\tool.cmd";

/// What `cmd.exe` leaves of a line: carets outside quotes escape the next
/// character, and an operator there would cut the line.
fn pass_through_cmd(line: &str) -> String {
    let mut output = String::new();
    let mut is_quoted = false;
    let mut characters = line.chars();
    while let Some(character) = characters.next() {
        match character {
            '"' => {
                is_quoted = !is_quoted;
                output.push('"');
            }
            '^' if !is_quoted => output.extend(characters.next()),
            '&' | '|' | '<' | '>' | '(' | ')' if !is_quoted => {
                panic!("the operator {character} is outside quotes in {line}")
            }
            _ => output.push(character),
        }
    }
    assert!(!is_quoted, "a quote is left open in {line}");
    output
}

/// The arguments a Windows program reads from a command line.
fn parse_arguments(line: &str) -> Vec<String> {
    let mut arguments = Vec::new();
    let mut current: Option<String> = None;
    let mut is_quoted = false;
    let mut num_backslashes = 0;
    let mut characters = line.chars().peekable();
    while let Some(character) = characters.next() {
        if character == '\\' {
            num_backslashes += 1;
            continue;
        }
        let kept = if character == '"' {
            num_backslashes / 2
        } else {
            num_backslashes
        };
        let is_escaped = num_backslashes % 2 == 1;
        num_backslashes = 0;
        if kept > 0 {
            current
                .get_or_insert_default()
                .extend(std::iter::repeat_n('\\', kept));
        }
        match character {
            '"' if is_escaped => current.get_or_insert_default().push('"'),
            '"' if is_quoted && characters.next_if_eq(&'"').is_some() => {
                current.get_or_insert_default().push('"');
            }
            '"' => {
                current.get_or_insert_default();
                is_quoted = !is_quoted;
            }
            ' ' if !is_quoted => arguments.extend(current.take()),
            _ => current.get_or_insert_default().push(character),
        }
    }
    arguments.extend(current);
    arguments
}

fn round_trip(arguments: &[&str]) -> Vec<String> {
    let given: Vec<OsString> = arguments.iter().map(OsString::from).collect();
    let line = build_command_line(Path::new(SCRIPT), &given).expect("cmd.exe can carry these");
    parse_arguments(&pass_through_cmd(&pass_through_cmd(&line)))
}

#[test]
fn every_argument_survives_both_passes_and_the_parser() {
    let arguments = [
        "",
        "two words",
        "say \"hello & world\"",
        "a\\\"b",
        "\"quoted\"",
        "\"\"",
        "C:\\with space\\",
        "%PATH% 100% %1 %*",
        "!PATH!",
        "^ & | < > ( )",
        "中文 👩\u{200d}💻",
        "\"%PATH%\" & ^\\\" !x! (中) \\",
    ];

    let parsed = round_trip(&arguments);

    assert_eq!(parsed.first().map(String::as_str), Some(SCRIPT));
    assert_eq!(&parsed[1..], arguments);
}

#[test]
fn a_line_without_arguments_is_the_quoted_script() {
    let line = build_command_line(Path::new(SCRIPT), &[]).expect("a script");

    assert_eq!(line, format!("\"{SCRIPT}\""));
}

fn refusal(argument: &str) -> Option<&'static str> {
    match build_command_line(Path::new(SCRIPT), &[argument.into()]) {
        Err(PtyError::Unsupported { what }) => Some(what),
        _ => None,
    }
}

#[test]
fn what_cmd_cannot_carry_is_refused_and_not_changed() {
    for argument in ["a\nb", "a\rb", "a\0b"] {
        assert!(refusal(argument).is_some_and(|what| what.contains("line break")));
    }
}

#[test]
fn the_length_is_counted_in_utf_16() {
    // Quotes around both, and the space between them.
    let room = MAX_LINE_UNITS - SCRIPT.len() - 5;

    assert_eq!(refusal(&"a".repeat(room)), None);
    assert!(refusal(&"a".repeat(room + 1)).is_some_and(|what| what.contains("long")));
    assert_eq!(refusal(&"👨".repeat(room / 2)), None);
    assert!(refusal(&"👨".repeat(room / 2 + 1)).is_some());
}

#[cfg(unix)]
#[test]
fn text_that_is_not_unicode_is_refused() {
    use std::os::unix::ffi::OsStringExt as _;

    let argument = OsString::from_vec(vec![0xff]);

    assert!(matches!(
        build_command_line(Path::new(SCRIPT), &[argument]),
        Err(PtyError::Unsupported { .. })
    ));
}
```

Create `crates/avandar-tui-pty/src/lookup/windows_programs.rs`:

```rust
#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-pty/src/lookup/windows_programs/tests.rs`:

```rust
use std::io::Cursor;

use super::*;

#[test]
fn the_extension_list_falls_back_to_the_usual_four() {
    assert_eq!(
        split_path_extensions(None),
        [".COM", ".EXE", ".BAT", ".CMD"]
    );
    assert_eq!(
        split_path_extensions(Some(".EXE; .PY ;;PS1;.")),
        [".EXE", ".PY"]
    );
}

#[test]
fn command_scripts_are_told_by_their_ending() {
    assert!(is_command_script(Path::new("a/tool.cmd")));
    assert!(is_command_script(Path::new("a/tool.BAT")));
    assert!(!is_command_script(Path::new("a/cmd.exe")));
    assert!(!is_command_script(Path::new("a/cmd")));
}

/// The parts of a program's header that are read, with `subsystem` in place.
fn program_header(subsystem: u16) -> Vec<u8> {
    let mut header = vec![0; 0x80];
    header[..2].copy_from_slice(b"MZ");
    header[0x3c..0x40].copy_from_slice(&0x80_u32.to_le_bytes());
    header.extend_from_slice(b"PE\0\0");
    header.extend_from_slice(&[0; 20 + 68]);
    header.extend_from_slice(&subsystem.to_le_bytes());
    header
}

fn read_header(header: &[u8]) -> Option<bool> {
    is_console_program(&mut Cursor::new(header)).ok()
}

#[test]
fn a_programs_header_says_whether_it_is_for_a_console() {
    assert_eq!(read_header(&program_header(3)), Some(true));
    assert_eq!(read_header(&program_header(2)), Some(false));
}

#[test]
fn a_header_that_cannot_be_read_is_an_error() {
    let whole = program_header(3);

    assert_eq!(read_header(b"#!/bin/sh and more text"), None);
    assert_eq!(read_header(b""), None);
    assert_eq!(read_header(&whole[..whole.len() - 1]), None);
    let mut without_signature = whole;
    without_signature[0x80] = b'N';
    assert_eq!(read_header(&without_signature), None);
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-pty lookup::`

Expected: FAIL to compile, with ``unresolved import `FileKind` ``.

- [ ] **Step 3: Write the search and the line**

In `crates/avandar-tui-pty/src/lookup.rs`, replace:

```rust
mod cmd_shim;
mod windows_programs;
```

with:

```rust
//! Finding the program to start, by the child's own variables.

#[cfg(any(windows, test))]
pub mod cmd_shim;
#[cfg(any(windows, test))]
pub mod windows_programs;

use std::{
    ffi::{OsStr, OsString},
    path::{Path, PathBuf},
};

/// What is at a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    /// Nothing, or a directory.
    Missing,
    /// A file that may not be run.
    File,
    /// A file that may be run.
    Executable,
}

/// What decides where a program is looked for.
pub struct ProgramSearch<'a> {
    /// The directory the child starts in. Absolute.
    pub directory: &'a Path,
    /// The child's `PATH`.
    pub search_path: Option<&'a OsStr>,
    /// Endings to try, with their dot. Empty where programs have none.
    pub extensions: &'a [OsString],
}

impl ProgramSearch<'_> {
    /// The absolute path of `program`. A name without a separator is looked up
    /// in `PATH`, and any other path starts at the child's directory.
    pub fn find(&self, program: &OsStr, kind_of: impl Fn(&Path) -> FileKind) -> Option<PathBuf> {
        if program.is_empty() {
            return None;
        }
        if has_separator(program) {
            return self
                .to_candidates(&self.directory.join(program))
                .into_iter()
                .find(|candidate| kind_of(candidate) != FileKind::Missing);
        }
        std::env::split_paths(self.search_path?)
            .filter(|directory| directory.is_absolute())
            .flat_map(|directory| self.to_candidates(&directory.join(program)))
            .find(|candidate| kind_of(candidate) == FileKind::Executable)
    }

    /// `path` as it is when it has an ending, then with each ending added.
    fn to_candidates(&self, path: &Path) -> Vec<PathBuf> {
        let has_extension = path.extension().is_some();
        let as_given = (has_extension || self.extensions.is_empty()).then(|| path.to_owned());
        let with_extension = self.extensions.iter().map(|extension| {
            let mut name = path.as_os_str().to_owned();
            name.push(extension);
            PathBuf::from(name)
        });
        as_given.into_iter().chain(with_extension).collect()
    }
}

fn has_separator(program: &OsStr) -> bool {
    program
        .as_encoded_bytes()
        .iter()
        .any(|byte| std::path::is_separator(char::from(*byte)))
}
```

In `crates/avandar-tui-pty/src/lookup/cmd_shim.rs`, replace:

```rust
#[cfg(test)]
```

with:

```rust
//! The line `cmd.exe` gets for a `.cmd` or `.bat`.
//!
//! The text goes through `cmd.exe` twice, for the script's line and for the
//! script's own `%*`, and then through the program's argument parser. The line
//! travels in a variable, which `cmd.exe` replaces once without looking for
//! variables in the result, so a percent sign needs nothing.

use std::{ffi::OsString, path::Path};

use crate::PtyError;

/// Where `cmd.exe` stops reading a line.
const MAX_LINE_UNITS: usize = 8191;

/// The line that runs `script` with exactly these `arguments`.
///
/// # Errors
///
/// [`PtyError::Unsupported`] for what `cmd.exe` cannot carry.
pub fn build_command_line(script: &Path, arguments: &[OsString]) -> Result<String, PtyError> {
    let mut line = quote_for_cmd(to_text(script.to_str())?)?;
    for argument in arguments {
        line.push(' ');
        line.push_str(&quote_for_cmd(to_text(argument.to_str())?)?);
    }
    if line.encode_utf16().count() > MAX_LINE_UNITS {
        return Err(PtyError::Unsupported {
            what: "a command script with a line this long",
        });
    }
    Ok(line)
}

fn to_text(text: Option<&str>) -> Result<&str, PtyError> {
    text.ok_or(PtyError::Unsupported {
        what: "a command script with an argument that is not Unicode",
    })
}

/// `argument` in double quotes. The argument parser halves backslashes only
/// before a quote, so they are doubled there and at the end. A quote closes the
/// quoted part, stands alone as `\^^^"`, of which each pass through `cmd.exe`
/// takes one layer of carets, and opens the next part.
fn quote_for_cmd(argument: &str) -> Result<String, PtyError> {
    if argument.contains(['\0', '\r', '\n']) {
        return Err(PtyError::Unsupported {
            what: "a command script with a line break in an argument",
        });
    }
    let mut quoted = String::with_capacity(argument.len() + 2);
    quoted.push('"');
    let mut num_backslashes = 0;
    for character in argument.chars() {
        match character {
            '\\' => num_backslashes += 1,
            '"' => {
                quoted.extend(std::iter::repeat_n('\\', num_backslashes));
                quoted.push_str("\"\\^^^\"\"");
                num_backslashes = 0;
                continue;
            }
            _ => num_backslashes = 0,
        }
        quoted.push(character);
    }
    quoted.extend(std::iter::repeat_n('\\', num_backslashes));
    quoted.push('"');
    Ok(quoted)
}

#[cfg(test)]
```

In `crates/avandar-tui-pty/src/lookup/windows_programs.rs`, replace:

```rust
#[cfg(test)]
```

with:

```rust
//! What Windows wants to know about a program before it can start it.

use std::{
    ffi::OsString,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
};

/// What Windows tries when `PATHEXT` is not set.
const DEFAULT_PATH_EXTENSIONS: &str = ".COM;.EXE;.BAT;.CMD";

/// The endings in `PATHEXT`, or those of a plain Windows without it.
pub fn split_path_extensions(path_extensions: Option<&str>) -> Vec<OsString> {
    path_extensions
        .unwrap_or(DEFAULT_PATH_EXTENSIONS)
        .split(';')
        .map(str::trim)
        .filter(|extension| extension.len() > 1 && extension.starts_with('.'))
        .map(OsString::from)
        .collect()
}

/// Whether only `cmd.exe` can run the file.
pub fn is_command_script(program: &Path) -> bool {
    program.extension().is_some_and(|extension| {
        extension.eq_ignore_ascii_case("cmd") || extension.eq_ignore_ascii_case("bat")
    })
}

/// Whether a Windows program is one for a console, as its header says. An
/// error means that this is not a program, or that it cannot be read.
pub fn is_console_program(file: &mut (impl Read + Seek)) -> io::Result<bool> {
    const HEADER_OFFSET: u64 = 0x3c;
    const SUBSYSTEM_OFFSET: i64 = 20 + 68;
    const CONSOLE_SUBSYSTEM: u16 = 3;

    let not_a_program = || io::Error::from(io::ErrorKind::InvalidData);
    if read_bytes::<2>(file)? != *b"MZ" {
        return Err(not_a_program());
    }
    file.seek(SeekFrom::Start(HEADER_OFFSET))?;
    let header_start = u32::from_le_bytes(read_bytes(file)?);
    file.seek(SeekFrom::Start(header_start.into()))?;
    if read_bytes::<4>(file)? != *b"PE\0\0" {
        return Err(not_a_program());
    }
    file.seek(SeekFrom::Current(SUBSYSTEM_OFFSET))?;
    Ok(u16::from_le_bytes(read_bytes(file)?) == CONSOLE_SUBSYSTEM)
}

fn read_bytes<const LENGTH: usize>(file: &mut impl Read) -> io::Result<[u8; LENGTH]> {
    let mut bytes = [0; LENGTH];
    file.read_exact(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-pty lookup::`

Expected: PASS, 14 tests, 5 of them of `lookup::cmd_shim`.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-pty/src
git commit -m "feat(pty): find a program and build the line for a command script"
```

### Task 8: `PaneSupervisor`

**Files:**

- Create: `crates/avandar-tui-pty/src/supervise.rs`, `crates/avandar-tui-pty/src/supervise/tests.rs`
- Change: `crates/avandar-tui-pty/src/lib.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-pty/src/lib.rs`, replace:

```rust
mod status;
```

with:

```rust
mod status;
mod supervise;
```

In `crates/avandar-tui-pty/src/lib.rs`, replace:

```rust
pub use status::{PaneExit, PaneStatus};
```

with:

```rust
pub use status::{PaneExit, PaneStatus};
pub use supervise::{PaneEnding, PaneSupervisor, SupervisorSettings};
```

Create `crates/avandar-tui-pty/src/supervise.rs`:

```rust
#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-pty/src/supervise/tests.rs`:

```rust
use super::*;
use crate::PaneExit;

const GRACE: Duration = Duration::from_secs(5);
const ALMOST_GRACE: Duration = Duration::from_millis(4_999);
const MOMENT: Duration = Duration::from_millis(1);

fn exited(code: u32) -> PaneStatus {
    PaneStatus::Exited(PaneExit {
        code: Some(code),
        signal: None,
    })
}

struct Watched {
    supervisor: PaneSupervisor<&'static str>,
    started_at: Instant,
}

impl Watched {
    fn start(resumed: Option<&'static str>, should_relaunch: bool) -> Self {
        let started_at = Instant::now();
        let mut supervisor = PaneSupervisor::new(SupervisorSettings {
            should_relaunch,
            ..SupervisorSettings::default()
        });
        supervisor.note_spawned(resumed, started_at);
        Self {
            supervisor,
            started_at,
        }
    }

    fn observe(
        &mut self,
        status: &PaneStatus,
        is_refusal_proven: bool,
        after: Duration,
    ) -> Option<PaneEnding<&'static str>> {
        self.supervisor
            .observe(Some(status), is_refusal_proven, self.started_at + after)
    }
}

#[test]
fn a_child_seen_running_for_the_whole_grace_is_started() {
    let mut watched = Watched::start(None, false);
    assert_eq!(
        watched.supervisor.next_deadline(),
        Some(watched.started_at + GRACE)
    );

    assert_eq!(
        watched.observe(&PaneStatus::Running, false, ALMOST_GRACE),
        None
    );
    assert!(watched.supervisor.next_deadline().is_some());
    assert_eq!(watched.observe(&PaneStatus::Running, false, GRACE), None);

    assert_eq!(watched.supervisor.next_deadline(), None);
    assert_eq!(
        watched.observe(&exited(1), false, GRACE),
        Some(PaneEnding::Close)
    );
}

#[test]
fn a_started_child_that_ends_is_started_again_only_when_asked_for() {
    for (should_relaunch, ending) in [(true, PaneEnding::Relaunch), (false, PaneEnding::Close)] {
        let mut watched = Watched::start(Some("a"), should_relaunch);
        watched.observe(&PaneStatus::Running, false, GRACE);

        assert_eq!(watched.observe(&exited(0), true, GRACE), Some(ending));
    }
}

#[test]
fn a_quick_success_closes_the_pane_even_when_restarts_are_on() {
    let mut watched = Watched::start(Some("a"), true);

    assert_eq!(
        watched.observe(&exited(0), true, MOMENT),
        Some(PaneEnding::Close)
    );
}

#[test]
fn a_proven_refusal_starts_a_new_conversation_and_is_remembered() {
    let mut watched = Watched::start(Some("a"), true);

    let ending = watched.observe(&exited(1), true, MOMENT);

    assert_eq!(ending, Some(PaneEnding::RelaunchFresh { refused: "a" }));
    assert!(watched.supervisor.was_refused(&"a"));
    assert!(!watched.supervisor.was_refused(&"b"));
}

#[test]
fn every_other_early_failure_is_a_failed_start() {
    let mut without_proof = Watched::start(Some("a"), true);
    assert_eq!(
        without_proof.observe(&exited(1), false, MOMENT),
        Some(PaneEnding::StartupFailed)
    );
    assert!(!without_proof.supervisor.was_refused(&"a"));

    let mut not_resuming = Watched::start(None, true);
    assert_eq!(
        not_resuming.observe(&exited(1), true, MOMENT),
        Some(PaneEnding::StartupFailed)
    );

    let mut submitted_to = Watched::start(Some("a"), true);
    submitted_to.supervisor.note_submitted();
    assert_eq!(
        submitted_to.observe(&exited(1), true, MOMENT),
        Some(PaneEnding::StartupFailed)
    );
}

#[test]
fn a_lost_child_is_reported_and_never_started_again() {
    for running_for in [MOMENT, GRACE] {
        let mut watched = Watched::start(Some("a"), true);
        watched.observe(&PaneStatus::Running, false, running_for);

        assert_eq!(
            watched.observe(&PaneStatus::Lost, true, running_for),
            Some(PaneEnding::Lost)
        );
        assert_eq!(watched.observe(&PaneStatus::Lost, true, running_for), None);
    }
}

#[test]
fn an_unknown_status_keeps_the_pane_open_and_changes_nothing() {
    let mut watched = Watched::start(None, true);

    assert_eq!(watched.observe(&PaneStatus::Unknown, true, GRACE), None);
    assert_eq!(
        watched.supervisor.observe(None, true, watched.started_at),
        None
    );

    assert_eq!(
        watched.observe(&exited(1), true, GRACE),
        Some(PaneEnding::StartupFailed)
    );
}

#[test]
fn each_end_is_reported_once_and_a_child_the_app_stopped_never() {
    let mut watched = Watched::start(None, false);
    assert!(watched.observe(&exited(1), false, MOMENT).is_some());
    assert_eq!(watched.observe(&exited(1), false, MOMENT), None);

    let mut stopped = Watched::start(None, true);
    stopped.supervisor.note_stopped();
    assert_eq!(stopped.observe(&exited(1), false, MOMENT), None);
    assert_eq!(stopped.supervisor.next_deadline(), None);
}

#[test]
fn a_refusal_from_another_pane_can_be_remembered() {
    let mut supervisor = PaneSupervisor::new(SupervisorSettings::default());

    supervisor.refuse("a");

    assert!(supervisor.was_refused(&"a"));
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-pty supervise::`

Expected: FAIL to compile, with ``unresolved imports `supervise::PaneEnding` ``.

- [ ] **Step 3: Write the supervisor**

In `crates/avandar-tui-pty/src/supervise.rs`, replace:

```rust
#[cfg(test)]
```

with:

```rust
//! What to do about a child that ended. Pure decisions: no clock, no process,
//! no pane.

use std::{
    collections::HashSet,
    hash::Hash,
    time::{Duration, Instant},
};

use crate::PaneStatus;

/// When a child counts as started, and what follows an ordinary end.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SupervisorSettings {
    /// How long a child must be seen running to count as started. Default: 5 s.
    pub startup_grace: Duration,
    /// Whether a started child that ended is started again. Default: `false`.
    pub should_relaunch: bool,
}

impl Default for SupervisorSettings {
    fn default() -> Self {
        Self {
            startup_grace: Duration::from_secs(5),
            should_relaunch: false,
        }
    }
}

/// Watches one pane. `Id` names a conversation that can be resumed. An app
/// that resumes nothing uses `()`.
#[derive(Debug, Clone)]
pub struct PaneSupervisor<Id> {
    settings: SupervisorSettings,
    phase: Phase<Id>,
    refused_ids: HashSet<Id>,
}

/// How far the latest child got.
#[derive(Debug, Clone)]
enum Phase<Id> {
    /// There is nothing to decide: no child, or its end was reported.
    Settled,
    Starting {
        resumed: Option<Id>,
        grace_ends_at: Instant,
        was_submitted_to: bool,
    },
    Started,
}

impl<Id: Clone + Eq + Hash> PaneSupervisor<Id> {
    /// A supervisor that has seen no child yet.
    #[must_use]
    pub fn new(settings: SupervisorSettings) -> Self {
        Self {
            settings,
            phase: Phase::Settled,
            refused_ids: HashSet::new(),
        }
    }

    /// A child was started. `resumed` is the conversation it was asked to
    /// continue.
    pub fn note_spawned(&mut self, resumed: Option<Id>, now: Instant) {
        self.phase = Phase::Starting {
            resumed,
            grace_ends_at: now + self.settings.startup_grace,
            was_submitted_to: false,
        };
    }

    /// Something was submitted to the child. From here on its output can hold
    /// the user's own words, so no refusal is believed.
    pub const fn note_submitted(&mut self) {
        if let Phase::Starting {
            was_submitted_to, ..
        } = &mut self.phase
        {
            *was_submitted_to = true;
        }
    }

    /// The app ended the child itself. There is nothing to decide.
    pub fn note_stopped(&mut self) {
        self.phase = Phase::Settled;
    }

    /// What to do now. Each end is reported once. `is_refusal_proven` says
    /// that something besides the exit shows the child refused to resume.
    pub fn observe(
        &mut self,
        status: Option<&PaneStatus>,
        is_refusal_proven: bool,
        now: Instant,
    ) -> Option<PaneEnding<Id>> {
        let is_success = match status? {
            PaneStatus::Running => {
                self.note_running(now);
                return None;
            }
            // The child may still be running, so its pane stays open.
            PaneStatus::Unknown => return None,
            PaneStatus::Lost => {
                return match std::mem::replace(&mut self.phase, Phase::Settled) {
                    Phase::Settled => None,
                    Phase::Starting { .. } | Phase::Started => Some(PaneEnding::Lost),
                };
            }
            PaneStatus::Exited(exit) => exit.is_success(),
        };
        match std::mem::replace(&mut self.phase, Phase::Settled) {
            Phase::Settled => None,
            Phase::Started if self.settings.should_relaunch => Some(PaneEnding::Relaunch),
            Phase::Started => Some(PaneEnding::Close),
            Phase::Starting { .. } if is_success => Some(PaneEnding::Close),
            Phase::Starting {
                resumed: Some(refused),
                was_submitted_to: false,
                ..
            } if is_refusal_proven => {
                self.refuse(refused.clone());
                Some(PaneEnding::RelaunchFresh { refused })
            }
            Phase::Starting { .. } => Some(PaneEnding::StartupFailed),
        }
    }

    /// When a starting child will count as started.
    #[must_use]
    pub const fn next_deadline(&self) -> Option<Instant> {
        match self.phase {
            Phase::Starting { grace_ends_at, .. } => Some(grace_ends_at),
            Phase::Settled | Phase::Started => None,
        }
    }

    /// Remembers that `id` cannot be resumed.
    pub fn refuse(&mut self, id: Id) {
        self.refused_ids.insert(id);
    }

    /// Whether `id` was refused before.
    #[must_use]
    pub fn was_refused(&self, id: &Id) -> bool {
        self.refused_ids.contains(id)
    }

    fn note_running(&mut self, now: Instant) {
        if self.next_deadline().is_some_and(|deadline| now >= deadline) {
            self.phase = Phase::Started;
        }
    }
}

/// What the end of a child calls for.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaneEnding<Id> {
    /// An ordinary end. Close the pane, or show that it ended.
    Close,
    /// An ordinary end, and the settings ask for a new child in place.
    Relaunch,
    /// It refused to resume. Start a new conversation. `refused` is already
    /// remembered here. Pass it to the supervisors of other panes that share
    /// conversations.
    RelaunchFresh {
        /// The conversation it would not continue.
        refused: Id,
    },
    /// It never got going. Starting it again would likely fail again.
    StartupFailed,
    /// Something else collected it, so how it ended is not known. Tell the
    /// user, and do not start it again by itself.
    Lost,
}

#[cfg(test)]
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-pty supervise::`

Expected: PASS, 9 tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-pty/src
git commit -m "feat(pty): decide what follows when a child ends"
```

### Task 9: Finish

**Files:**

- Create: `crates/avandar-tui-pty/README.md`, `docs/pty.md`
- Change: `crates/avandar-tui-pty/src/lib.rs`, `docs/architecture.md`
- Delete: `docs/plans/m7-pty-encoding.md`

- [ ] **Step 1: Write the docs**

The README's example is compiled and run with the crate's doc tests.

Create `crates/avandar-tui-pty/README.md`:

````markdown
# avandar-tui-pty

Terminal panes for [ratatui](https://ratatui.rs) apps: a child program in a
pane, with its keys, its screen and its end.

The crate is built on [`vt100`](https://crates.io/crates/vt100), which turns
output into a screen. What it adds is everything around that: the bytes for a
key and a paste, the child's environment, and the decision what to do about a
child that ended. If you only want to read recorded terminal output, use
`vt100` directly.

It is not published yet. It cannot start a child so far.

| To | Use |
| --- | --- |
| Send a key to a child | `key_to_bytes` |
| Send a paste to a child | `paste_to_bytes` |
| Decide which variables a child gets | `PaneEnvironment` |
| Read what a child has drawn, or stand in for it in a test | `PaneScreen` |
| Decide what follows when a child ends | `PaneSupervisor` |

```rust
use avandar_tui_pty::{PaneEnvironment, PaneModes, key_to_bytes, paste_to_bytes};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

let modes = PaneModes::default();
let control_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
assert_eq!(key_to_bytes(&control_c, modes), Some(vec![0x03]));

// Every line break in a paste is one Enter.
assert_eq!(paste_to_bytes("one\r\ntwo\n", modes), b"one\rtwo\r");

// A token in the app's own environment does not reach the child.
let app = [("PATH", "/bin"), ("API_TOKEN", "secret")];
let child = PaneEnvironment::cleared()
    .with_variable("EDITOR", "vi")
    .resolve(app.map(|(name, value)| (name.into(), value.into())));
assert!(child.iter().any(|(name, _)| name == "EDITOR"));
assert!(!child.iter().any(|(name, _)| name == "API_TOKEN"));
```

`Debug` output and errors never show programs, arguments, variables, typed text
or what is on a screen.

Rust 1.88 or newer. macOS, Linux and Windows are all tested.

## License

MIT.
````

In `crates/avandar-tui-pty/src/lib.rs`, replace:

```rust

#![cfg_attr(docsrs, feature(doc_cfg))]
```

with:

```rust
//!
//! The parts here need no child. They are the bytes a child gets, the variables
//! it starts with, what it has drawn, and what follows when it ends.
//!
//! | To | Use |
//! | --- | --- |
//! | Send a key to a child | [`key_to_bytes`] |
//! | Send a paste to a child | [`paste_to_bytes`] |
//! | Decide which variables a child gets | [`PaneEnvironment`] |
//! | Read what a child has drawn, or stand in for it in a test | [`PaneScreen`] |
//! | Decide what follows when a child ends | [`PaneSupervisor`] |
//!
//! # Private text
//!
//! `Debug`, `Display` and errors never show a program, an argument, a
//! variable, typed text or what is on a screen. They show counts.

#![cfg_attr(docsrs, feature(doc_cfg))]

/// Compiles the README's example.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;
```

Create `docs/pty.md`:

````markdown
# Terminal panes

`avandar-tui-pty` puts a child program into a pane of a terminal app. This page
says how its parts fit together and why they are as they are. Signatures and
contracts are in the crate's rustdoc.

The crate cannot start a child yet. What is here needs none: every decision a
pane makes about bytes, cells and endings, as code that can be tested without a
process, a clock or a terminal.

## From a key to the child

`key_to_bytes` gives the bytes xterm sends for a key, with the two forms arrow
keys have, and `paste_to_bytes` those for a paste. Both take the child's modes
as a value, `PaneModes`, so they never touch a pane.

- **A key without bytes is `None`.** Key releases, media keys, and anything with
  Super, Hyper or Meta stay with the app. What the pane does not send, the app
  can still act on.
- **AltGr.** Windows reports it as Control with Alt. There, both together with a
  character that is no letter, digit or space mean the character itself.
- **A paste cannot end itself.** Control characters are removed from the text,
  the escape character among them, so a marker inside the text is harmless.

## What a child starts with

`PaneEnvironment::cleared` passes a short list of names per platform and nothing
else, because an app's environment often holds secrets. `inherited` passes
everything and is asked for by name. The rules are data in `env/defaults.rs`, so
both platforms' lists are tested on every platform.

`TERM` never comes from the app: it describes the pane. On Windows a child's
terminal is the console, and the variable is not set at all.

`lookup.rs` finds the program with the child's `PATH` and directory, not with
the app's. On Windows `lookup/windows_programs.rs` decides more:

| File | What happens |
| --- | --- |
| A program for a console | It is started |
| A program for a window, or one whose header cannot be read | It is refused: it would run without the pane |
| A `.cmd` or `.bat` | `cmd.exe` runs it, with a line from `lookup/cmd_shim.rs` |

The line for `cmd.exe` is the one place where text is quoted. It is read twice
by `cmd.exe` and once by the program, and each reader has rules of its own. The
test holds a small model of all three readers and sends every argument through
it. What `cmd.exe` cannot carry, a line break for example, is refused and never
changed.

## From output to cells

```text
bytes -> scanner -> emulator (vt100) -> ScreenView -> PaneScreen
             \-> questions -> replies
```

- **The scanner cuts output into whole pieces.** Output arrives cut anywhere.
  Half a character or half a sequence waits in the scanner, so the emulator is
  always between two sequences. That is why the app's own text and a new size
  may come at any time.
- **The scanner drops what is not for the pane.** Titles, clipboard requests,
  hyperlinks and images belong to the outer terminal. A child cannot reach that
  one through the pane.
- **Questions are answered from data.** A child may ask for the cursor, the kind
  of terminal, and its two colors. The scanner finds the question,
  `queries.rs` writes the reply, and the colors are the ones the app knows. An
  unknown color gets no reply. Everything else a child asks stays unanswered.
- **`emulator.rs` is the only file that feeds `vt100`.** The scanner and the
  screen view agree on two reserved characters.

| `vt100` | Here |
| --- | --- |
| Needs room for a wide character and a scroll | No size is under 2 by 2 |
| Skips U+FFFD and has no three-column cell | Malformed text, literal U+FFFD and U+17D8 use U+FDD0 internally. Readers see one U+FFFD and the next column stays in place. |
| Resizes both grids, even the hidden one | A temporary decoder clears just the wide characters cut at the new edge of either live grid. The child's decoder, partial input, origin mode, saved cursors and history position stay intact. |
| Does not mark a row as wrapped when a wide character did not fit in its last column | The column gets a filler, U+10FFFE, that no reader of the screen ever sees |

A test feeds random output, sizes and app text with fixed seeds and expects no
panic.

`PaneScreen` is a trait, so an app can test code that reads a screen without a
child. Its rows and columns are those of the view, which may be scrolled back.

## Characters over several cells

`vt100` gives every code point its own cells. A family of three is three cells
with text there, two columns each, and may even lie on two rows. What a reader
sees as one character must be drawn and copied as one, so `screen/clusters.rs`
finds them: it joins the rows that belong together, cuts the text into grapheme
clusters, and returns those that cover more than one cell.

A console may break a row inside such a character without marking it. So a row
also goes on in the next one when it ends in a joiner and the next begins with
an emoji. Other scripts use the same joiner to shape letters, and a row that
ends in one of those ends there.

## When a child ends

`PaneSupervisor` turns what is known about a child into one decision: close,
start again, start a new conversation, or tell the user. It takes the status and
the time, and returns each decision once.

| What was seen | Decision |
| --- | --- |
| The child ran for the grace period, then ended | `Close`, or `Relaunch` when the settings say so |
| It ended early with code 0 | `Close` |
| It ended early with a failure | `StartupFailed`. Starting it again would likely fail again. |
| The same, it was asked to resume, and something besides the exit proves it refused | `RelaunchFresh`, once per conversation |
| Something else collected it | `Lost`, and never started again by itself |
| The system could not say | Nothing. The child may still run. |

A refusal is not believed once something was submitted to the child, because its
output may then hold the user's own words.

## Tests

Layers 1 and 2 of [testing.md](testing.md). Nothing here writes to a terminal.
Rules that differ per platform are data or arguments, so each is tested on every
platform.
````

In `docs/architecture.md`, after:

```text
├── avandar-tui-kit/    the umbrella crate: re-exports the others behind features
```

add:

```text
├── avandar-tui-pty/    a child program in a pane: its keys, its screen, its end
```

In `docs/architecture.md`, after:

```text
├── plans/              in-progress or queued implementation plans (deleted on completion)
```

add:

```text
├── pty.md              terminal panes: how the parts fit, and why
```

In `docs/architecture.md`, replace:

```markdown
| `vt100` | Optional emulator-backed mouse surfaces, enabled only by the mouse crate's `vt100` feature. |
```

with:

```markdown
| `vt100` | The emulator behind a terminal pane, and optional mouse surfaces over one, enabled by the mouse crate's `vt100` feature. |
```

In `docs/architecture.md`, before:

```markdown
## Public READMEs and crate docs
```

add:

```markdown
## avandar-tui-pty

[Terminal panes](pty.md): what a child gets, what it has drawn, and what follows
when it ends. So far the crate starts no child. Everything in it is a decision
that needs no process: keys and pastes as bytes, the child's variables, the
program to start, the output scanner and the emulator behind `PaneScreen`, and
`PaneSupervisor`.

| Dependency | Pty crate use |
| --- | --- |
| `ratatui`, `crossterm` | Cells, styles, text and the key event |
| `avandar-tui-widgets` | `style::cell_width`, so a pane counts columns as every other part does |
| `unicode-segmentation` | Finds the characters that lie in several cells |
| `vt100` | The emulator. Private: no public signature names its types. |

It is not published and not in the umbrella until a pane can be started, drawn
and ended.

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

Expected: all succeed. `avandar-tui-pty` has 104 tests in the crate and 1 in its
docs, and `check-features.sh` lists it. If one fails, fix what it reports, then
run all of them again.

- [ ] **Step 3: Check that nothing heavy came along**

Run: `cargo tree -p avandar-tui-pty -e normal --depth 1`

Expected: the crate, then `avandar-tui-widgets`, `crossterm`, `ratatui`,
`unicode-segmentation` and `vt100`, and nothing else.

This slice touches no terminal, so layers 3 to 6 do not apply. Layer 7 is CI in
Step 5, where the same tests run on Windows.

- [ ] **Step 4: Delete this plan**

Run: `git rm docs/plans/m7-pty-encoding.md`

- [ ] **Step 5: Commit, push and read CI**

```sh
git add crates/avandar-tui-pty docs/pty.md docs/architecture.md
git commit -m "docs(pty): describe the panes crate"
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: every job succeeds. In the Windows job `avandar_tui_pty` has 104
passed too: a test about paths with a backslash takes the place of the one about
text that is not Unicode.

Landing gives `m7-pty-pane` its base. No app uses the crate before a pane can be
drawn.
