# `m3-term-guard` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The new crate `avandar-tui-term` borrows the terminal for an app and gives it back after a clean exit, an error, a panic or a setup that failed halfway, in every configuration.

**Architecture:** A guard holds an ordered set of steps and undoes them in the exact reverse. What a step does is behind one private trait, so the order, the failures and the panic hook are tested over a terminal that only records. A laboratory, `term_lab`, proves the same in real terminals: its scenarios and checks are plain JavaScript data that the browser harness, Orca and iTerm2 share.

**Tech Stack:** Rust 1.88, edition 2024, crossterm 0.29, `crossterm_winapi` 0.9 on Windows, `ratatui-mouse` behind `mouse`. The harness uses Node 22 or later and Playwright. Use Python 3.10 or later with the current iTerm2 driver.

**Repository:** `AvandarLabs/avandar-tui-kit`, from `main`.

**Specs:** `avandar-tui-term`: [error](../specs/avandar-tui-term.md#error), [environment](../specs/avandar-tui-term.md#environment), [screen](../specs/avandar-tui-term.md#screen), [keyboard](../specs/avandar-tui-term.md#keyboard), [guard](../specs/avandar-tui-term.md#guard), [panic](../specs/avandar-tui-term.md#panic), [the laboratory](../specs/avandar-tui-term.md#term_lab), [which slice proves what](../specs/avandar-tui-term.md#which-slice-proves-what), [pending proofs](../specs/avandar-tui-term.md#pending-proofs). [Roadmap, Slices](../specs/roadmap.md#slices).

---

## Before you start

This slice starts with ATK-25, ATK-33 and ATK-38 in Tasks 0 and 0a, before registering
`term_lab`. It owns ATK-30 in Task 11a. The color proof must pass before
`m3-term-input` starts.

Follow the [toolkit checks](README.md#toolkit-checks) first, including the lab setup and the Python check for iTerm2.

`m3-lab-files` has landed. Its registry lists the labs:

```sh
node rig/xterm/src/describe_lab.mjs mouse_lab
ls rig/orca/labs rig/iterm2/driver/labs rig/checks
```

Expected: the first command prints JSON for `mouse_lab`, and the three directories exist.

`m4-style` has landed. It and this slice both write into `docs/terminals.md`:

```sh
grep -n '^## avandar-tui-widgets' docs/architecture.md
grep -c 'widgets.md#width' docs/terminals.md
grep -nE 'members|^ratatui-mouse|^rustix|^serde_json' Cargo.toml
git grep -nE 'pub fn enable_mouse_reporting|pub const ENABLE_MOUSE|EnableReporting\(' -- crates/ratatui-mouse/src
git grep -nE 'export.*function (withManagedSession|readScreenRows|readMeasured|withOrcaSession)' -- rig
```

Require the section heading, at least one width link, all four workspace
entries, the reporting API and four harness exports.

The harness can run here:

```sh
npm --prefix rig/xterm test
```

Expected: no failing test.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| No crate named `avandar-tui-term` exists | `ls crates` | Someone started this slice. Compare each task with what is there first. |
| The workspace takes every directory under `crates/` as a member, and has rows for `ratatui-mouse`, `rustix` and `serde_json` | The workspace check above | Add the missing row as the other crates write theirs, with a line in `docs/architecture.md` |
| `ratatui-mouse` has `enable_mouse_reporting`, `disable_mouse_reporting`, both sequences as constants, and `MouseError::{EnableReporting, DisableReporting}` | The reporting API check above | Use the names it has now, in `guard/operations.rs` and its tests only |
| The harness gives a lab `withManagedSession`, `readScreenRows` and `readMeasured`, and the Orca runner `withOrcaSession` | The harness export check above prints four lines | Change `xterm_driver.mjs` or `orca_driver.mjs`. No scenario and no check calls them. |

## Interfaces

### Consumes

- `ratatui-mouse`, behind the feature `mouse`: `enable_mouse_reporting(&mut impl Write)`, `disable_mouse_reporting(&mut impl Write)`, and in a test `ENABLE_MOUSE_REPORTING` and `DISABLE_MOUSE_REPORTING`.
- From `m3-lab-files`: a lab file in each driver, `rig/xterm/src/labs/support/{managed_session,measured,screen_rows}.mjs`, `createConfiguration` in `rig/xterm/src/lab_registry.mjs`, `rig/orca/labs/support/terminal_session.mjs`, and `read_measured` and `read_tmux_rows` in `rig/iterm2/driver/labs/support/`.

### Produces

Items are public through their module only. The crate root re-exports nothing.

`error`:

```rust
#[derive(Debug)]
#[non_exhaustive]
pub enum TermError {
    NoTerminal { choice: ScreenChoice, source: Option<io::Error> },
    AlreadyActive,
    Enter { step: TerminalStep, source: io::Error, rollback_failures: Vec<StepFailure> },
    Restore { failures: Vec<StepFailure> },
    Read { source: io::Error },
    Write { source: io::Error },
    Unsupported { what: &'static str },
}

#[derive(Debug)]
#[non_exhaustive]
pub struct StepFailure {
    pub step: TerminalStep,
    pub source: io::Error,
}
```

`environment`:

```rust
pub fn is_color_disabled(no_color: Option<&OsStr>) -> bool;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum HostSystem { MacOs, Linux, Wsl, Windows, OtherUnix }

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct TerminalStreams {
    pub is_stdin_terminal: bool,
    pub is_stdout_terminal: bool,
    pub is_stderr_terminal: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DisplayServers {
    pub has_wayland: bool,
    pub has_x11: bool,
}

#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct TerminalEnvironment {
    pub host: HostSystem,
    pub term: Option<String>,
    pub term_program: Option<String>,
    pub term_program_version: Option<String>,
    pub is_tmux: bool,
    pub is_ssh: bool,
    pub is_color_disabled: bool,
    pub displays: DisplayServers,
    pub streams: TerminalStreams,
}

impl TerminalEnvironment {
    pub fn detect() -> Self;

    pub fn from_lookup(lookup: impl Fn(&str) -> Option<OsString>) -> Self;

    pub fn is_dumb(&self) -> bool;
}
```

`screen`:

```rust
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ScreenChoice {
    #[default]
    Stdout,
    Stderr,
    ControllingTerminal,
}

pub struct TerminalOutput { /* private */ }

impl TerminalOutput {
    pub fn open(choice: ScreenChoice) -> Result<Self, TermError>;

    pub fn try_clone(&self) -> Result<Self, TermError>;

    pub const fn choice(&self) -> ScreenChoice;

    pub fn is_terminal(&self) -> bool;
}

impl Write for TerminalOutput { /* writes go straight through */ }
```

`keyboard`:

```rust
pub const DEFAULT_KEYBOARD_FLAGS: KeyboardEnhancementFlags; // DISAMBIGUATE_ESCAPE_CODES

pub fn push_keyboard_flags(
    writer: &mut impl Write,
    flags: KeyboardEnhancementFlags,
) -> Result<(), TermError>;

pub fn pop_keyboard_flags(writer: &mut impl Write) -> Result<(), TermError>;

pub fn enable_paste_reporting(writer: &mut impl Write) -> Result<(), TermError>;
pub fn disable_paste_reporting(writer: &mut impl Write) -> Result<(), TermError>;

pub fn enable_focus_reporting(writer: &mut impl Write) -> Result<(), TermError>;
pub fn disable_focus_reporting(writer: &mut impl Write) -> Result<(), TermError>;
```

`guard`:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TerminalStep {
    RawMode,
    AlternateScreen,
    HiddenCursor,
    Paste,
    Focus,
    KeyboardFlags,
    #[cfg(feature = "mouse")]
    Mouse,
    App,
}

pub type AppStepFunction = fn(&mut dyn Write) -> io::Result<()>;

#[derive(Debug, Clone, Copy)]
pub struct TerminalSettings { /* private */ }

impl TerminalSettings {
    pub const fn full_screen() -> Self;

    pub const fn inline_prompt() -> Self;

    #[must_use]
    pub const fn with_step(self, step: TerminalStep) -> Self;

    #[must_use]
    pub const fn without_step(self, step: TerminalStep) -> Self;

    #[must_use]
    pub const fn with_keyboard_flags(self, flags: KeyboardEnhancementFlags) -> Self;

    #[must_use]
    pub const fn with_app_step(self, enter: AppStepFunction, leave: AppStepFunction) -> Self;

    pub const fn has_step(&self, step: TerminalStep) -> bool;
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SkipReason {
    Unsupported,
    AlwaysOn,
    Refused { message: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SkippedStep {
    pub step: TerminalStep,
    pub reason: SkipReason,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct GuardReport {
    pub active_steps: Vec<TerminalStep>,
    pub skipped_steps: Vec<SkippedStep>,
}

#[must_use = "dropping the guard gives the terminal back"]
pub struct TerminalGuard { /* private */ }

impl TerminalGuard {
    pub fn enter(choice: ScreenChoice, settings: &TerminalSettings) -> Result<Self, TermError>;

    pub fn enter_with(
        writer: impl Write + Send + 'static,
        settings: &TerminalSettings,
    ) -> Result<Self, TermError>;

    pub const fn inactive() -> Self;

    pub fn restore(&mut self) -> Result<(), TermError>;

    pub fn resume(&mut self) -> Result<(), TermError>;

    pub fn set_paste_enabled(&mut self, is_enabled: bool) -> Result<(), TermError>;

    pub fn is_active(&self) -> bool;

    pub fn report(&self) -> GuardReport;
}

impl Drop for TerminalGuard { /* restores, and ignores failures */ }
```

`panic`:

```rust
pub fn install_panic_hook();

pub fn claim_terminal_for_current_thread() -> bool;

#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct BackgroundPanic {
    pub thread_name: Option<String>,
    pub location: Option<String>,
    pub message: Option<String>,
}

impl Display for BackgroundPanic { /* ... */ }

pub const MAX_BACKGROUND_PANICS: usize = 16;

pub fn take_background_panics() -> Vec<BackgroundPanic>;
```

What the next slices build on in the laboratory:

| Place | What it is for |
| --- | --- |
| `rig/xterm/src/labs/term_lab/runs.mjs` | A scenario is a summary, a list of runs as plain data, and a check of the same name in `checks.mjs`. Every driver has it then. |
| `examples/term_lab/interface.rs` | Each key is one arm of `handle_event` |
| `examples/term_lab/record.rs` | How an event, a guard and an error look in the log |

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `Cargo.toml`, `Cargo.lock` | Change | The version of `crossterm_winapi` |
| `crates/avandar-tui-term/Cargo.toml`, `README.md`, `src/lib.rs` | Create | The package, its front page, its modules |
| `src/error.rs` | Create | `TermError`, `StepFailure` |
| `src/environment.rs`, `src/environment/tests.rs` | Create | What the environment says about the terminal |
| `src/screen.rs`, `src/screen/{unix,windows,whole_text,tests}.rs` | Create | Where the app draws. `whole_text.rs` keeps characters whole for the Windows console. |
| `src/keyboard.rs`, `src/keyboard/{platform,tests}.rs` | Create | Keyboard flags, pastes, focus |
| `src/guard.rs` | Create | `TerminalGuard` and its reports |
| `src/guard/settings.rs` | Create | `TerminalStep`, `TerminalSettings` |
| `src/guard/plan.rs` | Create | The order, and what each platform leaves out |
| `src/guard/session.rs` | Create | Which steps are in force, taking and undoing them |
| `src/guard/operations.rs` | Create | What each step writes |
| `src/guard/active.rs` | Create | What the guards, the hook and every thread share |
| `src/guard/recording.rs`, `src/guard/tests.rs`, `src/guard/tests/{app_step,bytes,paste,settings}.rs` | Create | The recorded terminal and the tests over it |
| `src/panic.rs`, `src/panic/{records,response,tests}.rs` | Create | The hook, and what a background panic leaves |
| `examples/term_lab/*.rs`, `examples/term_lab/terminal_state/*.rs` | Create | The laboratory |
| `rig/xterm/src/labs/term_lab.mjs`, `rig/xterm/src/labs/term_lab/*.mjs` | Create | The scenarios, the checks and the browser's driver |
| `rig/xterm/test/fixtures/term_lab_evidence.mjs`, `rig/xterm/test/unit/term_lab/*.test.mjs` | Create | Tests of the checks |
| `rig/orca/run.sh` and `rig/checks/tests/orca_runner_tmux.rs` | Change | Preserve usage status on interrupted writes (ATK-38) |
| `rig/orca/test/{signals,early_exit}.test.mjs` | Change and create | Fail promptly on early exit (ATK-25) |
| `rig/xterm/src/{lab_registry,describe_lab}.mjs` | Change comments | Describe validation and build arguments (ATK-33) |
| Color query path and regression tests in `rig/{orca,probe,iterm2}` | Change where demonstrated | Reliable replies under tmux (ATK-30) |
| `rig/orca/labs/term_lab.mjs`, `rig/orca/labs/term_lab/orca_driver.mjs`, `rig/orca/test/term_lab.test.mjs` | Create | The same scenarios in Orca |
| `rig/iterm2/driver/labs/term_lab.py`, `rig/iterm2/driver/labs/term_scenarios/*.py`, `rig/iterm2/tests/term_scenarios/*.py` | Create | The same scenarios in iTerm2 |
| `docs/term.md` | Create | The guide to the crate |
| `docs/architecture.md`, `docs/terminals.md` | Change | The crate and its dependencies, and what was measured |

`src/` and `examples/` are inside `crates/avandar-tui-term/`.

## Rules for this slice

[`CLAUDE.md`](../../CLAUDE.md), [`docs/rules/rust.md`](../rules/rust.md) and [`docs/rules/tui.md`](../rules/tui.md) hold. Beyond them:

- **The two pending proofs need the guard, the laboratory and a driver.** They are Task 9, the first task where all three exist. Do not start Task 10 before both have passed on CI.
- **The guard sends no queries.** An answer arrives as keys, and reading it is the next slice's work. The laboratory's supervisor does ask, but only while the app does not run.
- **A test of the guard or of the hook holds `lock_terminal()`.** Both belong to the whole process.
- **`Cargo.lock` is never edited by hand.** The next `cargo` command changes it. Each task says which lines its diff may have.

## Tasks

### Task 0: Make an early runner exit observable (ATK-25 and ATK-33)

**Files:** `rig/orca/test/signals.test.mjs`, new
`rig/orca/test/early_exit.test.mjs`, and comments only in
`rig/xterm/src/{lab_registry,describe_lab}.mjs`.

- [ ] **Step 1. Exercise both early exits in disposable copies.**

Create `rig/orca/test/early_exit.test.mjs`. Start the test file directly
in each child so the deadline also bounds a blocked test. The four intact
cases still exercise the real signal paths with the mock CLI.

```js
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { cpSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../../../', import.meta.url));
const skip = process.platform === 'win32';

for (const problem of ['missing manifest', 'invalid descriptor']) {
  test(`signal checks stop on ${problem}`, { skip }, (context) => {
    const copy = mkdtempSync(path.join(tmpdir(), 'runner-exit-'));
    context.after(() => rmSync(copy, { force: true, recursive: true }));
    for (const part of ['rig/orca', 'rig/xterm/src']) {
      cpSync(path.join(root, part), path.join(copy, part), { recursive: true });
    }
    if (problem === 'invalid descriptor') {
      cpSync(path.join(root, 'Cargo.toml'), path.join(copy, 'Cargo.toml'));
      writeFileSync(path.join(copy, 'rig/xterm/src/labs/unfinished.mjs'), 'export default {};');
    }
    const env = { ...process.env };
    delete env.NODE_TEST_CONTEXT;
    const result = spawnSync(process.execPath, ['rig/orca/test/signals.test.mjs'], {
      cwd: copy, env, encoding: 'utf8', timeout: 10_000, killSignal: 'SIGKILL',
    });
    assert.ifError(result.error);
    assert.equal(result.status, 1);
    assert.match(result.stdout + result.stderr,
      problem === 'missing manifest' ? /Workspace Cargo.toml not found/ : /unfinished\.mjs/);
  });
}
```

Run `node --test rig/orca/test/early_exit.test.mjs`. Expect `ETIMEDOUT`
before the fix. A missing import or a setup error proves nothing.

- [ ] **Step 2. Wait for a marker or the actual exit.**

In `signals.test.mjs` create only the `release` FIFO, keeping its two-ended
handle and cleanup. The existing mock's redirection creates a regular
`started` file in its fresh directory. Replace the `node:fs/promises`
import with `import { existsSync, watch } from 'node:fs';` (combine it
with the other filesystem import). Replace the blocking `await readFile`
with `await waitForHeldCall(run, context)`. Add this helper above the tests.

```js
function waitForHeldCall(run, context) {
  return new Promise((resolve, reject) => {
    const marker = path.join(run.directory, 'started');
    const check = () => {
      if (existsSync(marker)) {
        watcher.close();
        resolve();
      }
    };
    const watcher = watch(run.directory, check);
    context.after(() => watcher.close());
    watcher.once('error', reject);
    run.child.once('error', reject);
    run.closed.then(() => {
      watcher.close();
      reject(new Error(`Runner stopped before the held call: ${run.stderrText}`));
    });
    check();
  });
}
```

- [ ] **Step 3. Correct the two descriptions (ATK-33).**

Above `checkCiConfigurations` explain that a skipped configuration is
logged but a configuration that runs in no CI job must fail validation.
On `createLabDescription` describe its JSON output. Orca and iTerm2
request `--cargo-args`, which calls `buildCargoExampleArgs`.

- [ ] **Step 4. Check both failures and the four ordinary cases.**

```sh
node --test rig/orca/test/early_exit.test.mjs rig/orca/test/signals.test.mjs
node --test rig/xterm/test/unit/{describe_lab,lab_registry,run_labs}.test.mjs
cargo test --locked -p rig-checks --test orca_runner_cli
```

Require six passing Node signal tests, the original diagnostics and zero
failures in both remaining commands. Check that a timeout still fails the
new tests. Commit before adding a descriptor.

```sh
git add rig/orca/test/{early_exit,signals}.test.mjs rig/xterm/src/{lab_registry,describe_lab}.mjs
git commit -m "test(rig): report early exits during signal checks"
```

### Task 0a. Preserve usage errors during diagnostic writes (ATK-38)

- [ ] In `rig/checks/tests/orca_runner_tmux.rs`, under `unix_tests`,
  add a deterministic failure of a diagnostic write. Simulate one failing
  Bash builtin in the child shell only. Keep the real invalid arguments,
  stream, recovery hint and exit assertions alongside it.

```rust
#[test]
fn interrupted_usage_write_preserves_status() {
    let output = Command::new("bash")
        .args(["-c", r#"
            printf() {
                if [[ $1 == *"run.sh:"* ]]; then
                    builtin printf '%s\n' interrupted >&2
                    return 1
                fi
                builtin printf "$@"
            }
            source "$1" --tmux invalid capability_probe
        "#, "bash"])
        .arg(repository_root().join("rig/orca/run.sh"))
        .env("NO_COLOR", "1")
        .output()
        .expect("run the usage path");
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("interrupted"));
    assert_eq!(output.status.code(), Some(2));
}
```

- [ ] Run `cargo test --locked -p rig-checks --test orca_runner_tmux interrupted_usage_write_preserves_status`.
  Require the injected failure to be observed and status 1 instead of 2.
  Cover a failed usage block and recovery hint separately. Verify ordinary
  errors still exit 1 and successful help exits 0.
- [ ] In `rig/orca/run.sh` make only the diagnostic writes on the failure
  path best effort. Capture the intended status first. Preserve arguments,
  text, stream routing and successful help. For example, in `fail_error`:

```sh
local exit_status="${3:-1}"
printf '%s❌ run.sh: %s%s\n' "$COLOR_ERROR" "$1" "$COLOR_RESET" >&2 || :
printf '  %s⚠️ %s%s\n' "$COLOR_WARN" "$2" "$COLOR_RESET" >&2 || :
exit "$exit_status"
```

  Protect `print_usage_block >&2` and the separator in `fail_usage` too.
  Leave strict errors enabled for builds, the lab and its data stream.
- [ ] Run both runner suites and the direct stress check on macOS using
  system Bash 3.2. Use a pipe for stderr like the integration test. All
  6,000 invocations must exit 2. Keep the first unexpected result, including
  stderr, and fix the cause before repeating the whole series.

```sh
cargo test --locked -p rig-checks --test orca_runner_cli --test orca_runner_tmux
/bin/bash --version
python3 -B - <<'PY'
from concurrent.futures import ThreadPoolExecutor
from subprocess import run

def invalid_call(index):
    result = run(["/bin/bash", "rig/orca/run.sh", "--tmux", "invalid",
                  "capability_probe"], capture_output=True, timeout=30)
    if result.returncode != 2 or result.stdout:
        raise RuntimeError((index, result.returncode, result.stdout, result.stderr))
    return result.returncode

with ThreadPoolExecutor(max_workers=8) as workers:
    print(sum(code == 2 for code in workers.map(invalid_call, range(6000))))
PY
```

- [ ] Require the count `6000`, the injected test and the original checks
  green. Record the Bash version, counts and revision with ATK-38. Commit
  before registering `term_lab`.

```sh
git add rig/orca/run.sh rig/checks/tests/orca_runner_tmux.rs
git commit -m "fix(rig): preserve usage status after a diagnostic write fails"
```

### Task 1: The crate, and what the environment says

**Files:**

- Create: `crates/avandar-tui-term/Cargo.toml`, `crates/avandar-tui-term/src/lib.rs`, `crates/avandar-tui-term/src/environment.rs`
- Test: `crates/avandar-tui-term/src/environment/tests.rs`

- [ ] **Step 1: The package and the failing test**

Create `crates/avandar-tui-term/Cargo.toml`:

```toml
[package]
name = "avandar-tui-term"
description = "Borrow the terminal for an app and give it back after an exit, an error or a panic."
readme = "README.md"
keywords = ["terminal", "tui", "ratatui", "crossterm", "panic"]
categories = ["command-line-interface"]
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true
repository.workspace = true
homepage.workspace = true
authors.workspace = true
# Not publishable until its whole matrix has passed in every terminal.
publish = false

[package.metadata.docs.rs]
all-features = true
rustdoc-args = ["--cfg", "docsrs"]

[lints]
workspace = true
```

Create `crates/avandar-tui-term/src/lib.rs`:

```rust
//! Borrowing the terminal for an app, and giving it back.

#![cfg_attr(docsrs, feature(doc_cfg))]

pub mod environment;
```

Create `crates/avandar-tui-term/src/environment/tests.rs`:

```rust
//! Every variable present, empty and absent.

use super::*;

fn create_environment(variables: &[(&str, &str)]) -> TerminalEnvironment {
    TerminalEnvironment::from_lookup(|name| {
        variables
            .iter()
            .find(|(variable, _)| *variable == name)
            .map(|(_, value)| OsString::from(value))
    })
}

#[test]
fn nothing_set_says_nothing_and_no_stream_is_a_terminal() {
    let environment = create_environment(&[]);
    assert_eq!(environment.host, HostSystem::from_build());
    assert_eq!(environment.term, None);
    assert_eq!(environment.term_program, None);
    assert_eq!(environment.term_program_version, None);
    assert!(!environment.is_tmux && !environment.is_ssh && !environment.is_color_disabled);
    assert_eq!(environment.displays, DisplayServers::default());
    assert_eq!(environment.streams, TerminalStreams::default());
    assert!(!environment.is_dumb());
}

#[test]
fn texts_are_kept_and_an_empty_one_counts_as_absent() {
    let environment = create_environment(&[
        ("TERM", "xterm-256color"),
        ("TERM_PROGRAM", "sample"),
        ("TERM_PROGRAM_VERSION", "1.2"),
    ]);
    assert_eq!(environment.term.as_deref(), Some("xterm-256color"));
    assert_eq!(environment.term_program.as_deref(), Some("sample"));
    assert_eq!(environment.term_program_version.as_deref(), Some("1.2"));

    let environment = create_environment(&[
        ("TERM", ""),
        ("TERM_PROGRAM", ""),
        ("TERM_PROGRAM_VERSION", ""),
    ]);
    assert_eq!(environment, create_environment(&[]));
}

#[test]
fn each_flag_follows_its_variables_when_they_are_not_empty() {
    type ReadFlag = fn(&TerminalEnvironment) -> bool;
    let cases: [(&str, ReadFlag); 7] = [
        ("TMUX", |environment| environment.is_tmux),
        ("SSH_CONNECTION", |environment| environment.is_ssh),
        ("SSH_CLIENT", |environment| environment.is_ssh),
        ("SSH_TTY", |environment| environment.is_ssh),
        ("NO_COLOR", |environment| environment.is_color_disabled),
        ("WAYLAND_DISPLAY", |environment| {
            environment.displays.has_wayland
        }),
        ("DISPLAY", |environment| environment.displays.has_x11),
    ];
    for (variable, read_flag) in cases {
        assert!(
            read_flag(&create_environment(&[(variable, "0")])),
            "{variable}"
        );
        assert!(
            !read_flag(&create_environment(&[(variable, "")])),
            "{variable}"
        );
    }
}

#[test]
fn only_a_dumb_terminal_is_dumb() {
    assert!(create_environment(&[("TERM", "dumb")]).is_dumb());
    assert!(!create_environment(&[("TERM", "dumber")]).is_dumb());
}

#[test]
fn wsl_is_seen_on_linux_only() {
    let environment = create_environment(&[("WSL_DISTRO_NAME", "Ubuntu")]);
    let expected_host = if cfg!(target_os = "linux") {
        HostSystem::Wsl
    } else {
        HostSystem::from_build()
    };
    assert_eq!(environment.host, expected_host);
}

#[test]
fn no_color_needs_a_value() {
    assert!(!is_color_disabled(None));
    assert!(!is_color_disabled(Some(OsStr::new(""))));
    assert!(is_color_disabled(Some(OsStr::new("0"))));
}

#[test]
fn debug_shows_no_value_of_a_variable() {
    let marker = "marker-7f3a";
    let environment = create_environment(&[
        ("TERM", marker),
        ("TERM_PROGRAM", marker),
        ("TERM_PROGRAM_VERSION", marker),
        ("TMUX", marker),
        ("SSH_TTY", marker),
        ("DISPLAY", marker),
    ]);
    let shown = format!("{environment:?}");
    assert!(!shown.contains(marker), "{shown}");
    assert!(shown.contains("has_term: true") && shown.contains("is_tmux: true"));
}
```

- [ ] **Step 2: See it fail**

Run: `cargo test -p avandar-tui-term`

Expected: FAIL with ``file not found for module `environment` ``. The diff of `Cargo.lock` is one new package, `avandar-tui-term`.

- [ ] **Step 3: Read the environment**

Create `crates/avandar-tui-term/src/environment.rs`:

```rust
//! What the environment says about the terminal, read once.

use std::ffi::{OsStr, OsString};
use std::io::IsTerminal;
use std::{env, fmt, io};

#[cfg(test)]
mod tests;

/// `NO_COLOR` is present and not empty.
#[must_use]
pub fn is_color_disabled(no_color: Option<&OsStr>) -> bool {
    no_color.is_some_and(|value| !value.is_empty())
}

/// The system the app runs on, as far as terminals and clipboards differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum HostSystem {
    /// macOS.
    MacOs,
    /// Linux with a system of its own.
    Linux,
    /// Linux inside Windows, where the terminal and the clipboard are Windows's.
    Wsl,
    /// Windows.
    Windows,
    /// Any other Unix.
    OtherUnix,
}

impl HostSystem {
    /// The system this build is for. WSL looks like Linux to the compiler.
    const fn from_build() -> Self {
        if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(target_os = "linux") {
            Self::Linux
        } else if cfg!(windows) {
            Self::Windows
        } else {
            Self::OtherUnix
        }
    }
}

/// Which standard streams are terminals.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct TerminalStreams {
    /// Standard input is a terminal.
    pub is_stdin_terminal: bool,
    /// Standard output is a terminal.
    pub is_stdout_terminal: bool,
    /// Standard error is a terminal.
    pub is_stderr_terminal: bool,
}

/// Which display servers the environment names.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DisplayServers {
    /// `WAYLAND_DISPLAY` is set.
    pub has_wayland: bool,
    /// `DISPLAY` is set.
    pub has_x11: bool,
}

/// What the environment says about the terminal. A snapshot: nothing here is
/// read again. An empty variable counts as absent. `Debug` shows the flags,
/// and for the three texts only whether they are set.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct TerminalEnvironment {
    /// The system the app runs on.
    pub host: HostSystem,
    /// `TERM`.
    pub term: Option<String>,
    /// `TERM_PROGRAM`. Nothing here decides by it.
    pub term_program: Option<String>,
    /// `TERM_PROGRAM_VERSION`. Nothing here decides by it.
    pub term_program_version: Option<String>,
    /// `TMUX` is set.
    pub is_tmux: bool,
    /// `SSH_CONNECTION`, `SSH_CLIENT` or `SSH_TTY` is set.
    pub is_ssh: bool,
    /// `NO_COLOR` is set. See [`is_color_disabled`].
    pub is_color_disabled: bool,
    /// The display servers the environment names.
    pub displays: DisplayServers,
    /// Which standard streams are terminals.
    pub streams: TerminalStreams,
}

impl TerminalEnvironment {
    /// Reads the process's environment and standard streams.
    #[must_use]
    pub fn detect() -> Self {
        Self {
            streams: TerminalStreams {
                is_stdin_terminal: io::stdin().is_terminal(),
                is_stdout_terminal: io::stdout().is_terminal(),
                is_stderr_terminal: io::stderr().is_terminal(),
            },
            ..Self::from_lookup(|name| env::var_os(name))
        }
    }

    /// The same decisions over any lookup, with every stream not a terminal.
    ///
    /// `host` is the build's own system, or [`HostSystem::Wsl`] on Linux when
    /// `WSL_DISTRO_NAME` is set.
    #[must_use]
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<OsString>) -> Self {
        let find = |name| lookup(name).filter(|value| !value.is_empty());
        let find_text = |name| find(name).map(|value| value.to_string_lossy().into_owned());
        let is_set = |name| find(name).is_some();
        let host = match HostSystem::from_build() {
            HostSystem::Linux if is_set("WSL_DISTRO_NAME") => HostSystem::Wsl,
            host => host,
        };
        Self {
            host,
            term: find_text("TERM"),
            term_program: find_text("TERM_PROGRAM"),
            term_program_version: find_text("TERM_PROGRAM_VERSION"),
            is_tmux: is_set("TMUX"),
            is_ssh: ["SSH_CONNECTION", "SSH_CLIENT", "SSH_TTY"]
                .into_iter()
                .any(is_set),
            is_color_disabled: is_color_disabled(lookup("NO_COLOR").as_deref()),
            displays: DisplayServers {
                has_wayland: is_set("WAYLAND_DISPLAY"),
                has_x11: is_set("DISPLAY"),
            },
            streams: TerminalStreams::default(),
        }
    }

    /// `TERM` is `dumb`.
    #[must_use]
    pub fn is_dumb(&self) -> bool {
        self.term.as_deref() == Some("dumb")
    }
}

impl fmt::Debug for TerminalEnvironment {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TerminalEnvironment")
            .field("host", &self.host)
            .field("has_term", &self.term.is_some())
            .field("has_term_program", &self.term_program.is_some())
            .field(
                "has_term_program_version",
                &self.term_program_version.is_some(),
            )
            .field("is_tmux", &self.is_tmux)
            .field("is_ssh", &self.is_ssh)
            .field("is_color_disabled", &self.is_color_disabled)
            .field("displays", &self.displays)
            .field("streams", &self.streams)
            .finish()
    }
}
```

- [ ] **Step 4: See it pass**

Run: `cargo test -p avandar-tui-term`

Expected: PASS, 7 tests.

- [ ] **Step 5: Commit**

```sh
git add Cargo.lock crates/avandar-tui-term
git commit -m "feat(term): read what the environment says about the terminal"
```

### Task 2: Where the app draws

**Files:**

- Create: `crates/avandar-tui-term/src/error.rs`, `crates/avandar-tui-term/src/screen.rs`, `crates/avandar-tui-term/src/screen/unix.rs`, `crates/avandar-tui-term/src/screen/windows.rs`, `crates/avandar-tui-term/src/screen/whole_text.rs`
- Modify: `Cargo.toml`, `crates/avandar-tui-term/Cargo.toml`, `crates/avandar-tui-term/src/lib.rs`
- Test: `crates/avandar-tui-term/src/screen/tests.rs`, and the test modules in `error.rs` and `whole_text.rs`

`TermError` gets each variant in the task whose code returns it.

- [ ] **Step 1: The dependency and the failing tests**

In `Cargo.toml`, after:

```toml
crossterm = "0.29"
```

add:

```toml
# Text outside ASCII on the Windows console output, without unsafe code. Already
# in crossterm's own tree.
crossterm_winapi = "0.9"
```

In `crates/avandar-tui-term/Cargo.toml`, replace:

```toml
rustdoc-args = ["--cfg", "docsrs"]

[lints]
```

with:

```toml
rustdoc-args = ["--cfg", "docsrs"]

[target.'cfg(windows)'.dependencies]
crossterm_winapi.workspace = true

[lints]
```

In `crates/avandar-tui-term/src/lib.rs`, replace:

```rust
pub mod environment;
```

with:

```rust
pub mod environment;
pub mod error;
pub mod screen;
```

Create `crates/avandar-tui-term/src/error.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_error_says_what_was_being_done_and_keeps_the_first_cause() {
        let cases = [
            (
                TermError::NoTerminal {
                    choice: ScreenChoice::Stderr,
                    source: None,
                },
                "Standard error is not a terminal",
                None,
            ),
            (
                TermError::NoTerminal {
                    choice: ScreenChoice::ControllingTerminal,
                    source: Some(io::Error::other("no device")),
                },
                "There is no controlling terminal",
                Some("no device"),
            ),
        ];
        for (error, message, cause) in cases {
            assert_eq!(error.to_string(), message);
            assert_eq!(
                error.source().map(ToString::to_string).as_deref(),
                cause,
                "{message}"
            );
        }
    }
}
```

Create `crates/avandar-tui-term/src/screen.rs`:

```rust
#[cfg(any(windows, test))]
mod whole_text;

#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-term/src/screen/tests.rs`:

```rust
//! What opens, what counts as a terminal, and that nothing is held back.

use super::*;

#[test]
fn the_standard_streams_open_and_keep_their_choice() {
    for choice in [ScreenChoice::Stdout, ScreenChoice::Stderr] {
        let output = TerminalOutput::open(choice).unwrap();
        assert_eq!(output.choice(), choice);
        assert_eq!(output.try_clone().unwrap().choice(), choice);
    }
    assert_eq!(ScreenChoice::default(), ScreenChoice::Stdout);
}

#[cfg(unix)]
#[test]
fn a_file_is_not_a_terminal_and_a_clone_writes_to_the_same_place_at_once() {
    use std::fs::{self, File};

    let path = std::env::temp_dir().join(format!("tui-term-screen-{}", std::process::id()));
    let mut output = TerminalOutput {
        choice: ScreenChoice::Stdout,
        target: platform::Target::from_file(File::create(&path).unwrap()),
    };
    let mut clone = output.try_clone().unwrap();
    output.write_all("no line end: 界".as_bytes()).unwrap();
    clone.write_all(b"!").unwrap();
    // Neither was flushed or closed.
    let contents = fs::read_to_string(&path).unwrap();
    fs::remove_file(&path).unwrap();
    assert!(!output.is_terminal() && !clone.is_terminal());
    assert_eq!(contents, "no line end: 界!");
}
```

Create `crates/avandar-tui-term/src/screen/whole_text.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct RecordingSink {
        calls: Vec<String>,
    }

    impl TextSink for RecordingSink {
        fn write_text(&mut self, text: &str) -> io::Result<()> {
            self.calls.push(text.to_owned());
            Ok(())
        }
    }

    #[test]
    fn a_character_split_at_every_byte_arrives_whole() {
        let text = "a é 界 🦀 z";
        for piece_length in 1..=text.len() {
            let mut writer = WholeText::new(RecordingSink::default());
            for piece in text.as_bytes().chunks(piece_length) {
                writer.write_all(piece).unwrap();
            }
            assert_eq!(writer.sink.calls.concat(), text, "{piece_length}");
            assert_eq!(writer.pending, b"");
        }
    }

    #[test]
    fn long_text_is_passed_on_in_pieces_that_keep_characters_whole() {
        let text = "界".repeat(3000);
        let mut writer = WholeText::new(RecordingSink::default());
        writer.write_all(text.as_bytes()).unwrap();
        assert_eq!(writer.sink.calls.concat(), text);
        assert_eq!(writer.sink.calls.len(), 3);
        assert!(
            writer
                .sink
                .calls
                .iter()
                .all(|call| call.len() <= MAX_CALL_BYTES)
        );
    }

    #[test]
    fn bytes_that_can_never_be_text_are_refused_and_not_kept() {
        let mut writer = WholeText::new(RecordingSink::default());
        let error = writer.write(b"\xff").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        writer.write_all("é".as_bytes()).unwrap();
        assert_eq!(writer.sink.calls, ["é"]);
    }
}
```

- [ ] **Step 2: See them fail**

Run: `cargo test -p avandar-tui-term`

Expected: FAIL. The errors are about names that do not exist yet: `TermError`, `ScreenChoice`, `TerminalOutput`, `WholeText`, `TextSink`. In `Cargo.lock` the new package depends on `crossterm_winapi` now, and nothing else changes.

- [ ] **Step 3: The error and the writer**

Replace all of `crates/avandar-tui-term/src/error.rs` with:

```rust
//! What can go wrong when borrowing, reading or giving back the terminal.

use std::error::Error;
use std::{fmt, io};

use crate::screen::ScreenChoice;

/// Why borrowing, reading or giving back the terminal failed.
#[derive(Debug)]
#[non_exhaustive]
pub enum TermError {
    /// The chosen output is not a terminal, or there is no terminal to open.
    /// An app usually treats this as "not interactive".
    NoTerminal {
        /// Where the app wanted to draw.
        choice: ScreenChoice,
        /// Why it could not be opened. `None` when it opened and is a file or a
        /// pipe.
        source: Option<io::Error>,
    },
}

impl fmt::Display for TermError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoTerminal { choice, .. } => formatter.write_str(match choice {
                ScreenChoice::Stdout => "Standard output is not a terminal",
                ScreenChoice::Stderr => "Standard error is not a terminal",
                ScreenChoice::ControllingTerminal => "There is no controlling terminal",
            }),
        }
    }
}

impl Error for TermError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::NoTerminal { source, .. } => {
                source.as_ref().map(|error| error as &(dyn Error + 'static))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_error_says_what_was_being_done_and_keeps_the_first_cause() {
        let cases = [
            (
                TermError::NoTerminal {
                    choice: ScreenChoice::Stderr,
                    source: None,
                },
                "Standard error is not a terminal",
                None,
            ),
            (
                TermError::NoTerminal {
                    choice: ScreenChoice::ControllingTerminal,
                    source: Some(io::Error::other("no device")),
                },
                "There is no controlling terminal",
                Some("no device"),
            ),
        ];
        for (error, message, cause) in cases {
            assert_eq!(error.to_string(), message);
            assert_eq!(
                error.source().map(ToString::to_string).as_deref(),
                cause,
                "{message}"
            );
        }
    }
}
```

Replace all of `crates/avandar-tui-term/src/screen.rs` with:

```rust
//! Which output the app draws on, and a writer for it.
//!
//! crossterm reads keys from standard input when it is a terminal, and from the
//! controlling terminal otherwise. So an app that draws on standard error or on
//! the controlling terminal works with its other streams in a pipe.

use std::io::{self, Write};

use crate::error::TermError;

#[cfg(unix)]
#[path = "screen/unix.rs"]
mod platform;
#[cfg(windows)]
#[path = "screen/windows.rs"]
mod platform;
#[cfg(any(windows, test))]
mod whole_text;

#[cfg(test)]
mod tests;

/// Where the app draws.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ScreenChoice {
    /// Standard output.
    #[default]
    Stdout,
    /// Standard error. Leaves standard output free for the app's result.
    Stderr,
    /// `/dev/tty`, or `CONOUT$` on Windows, whatever the streams point at.
    ControllingTerminal,
}

/// A writer for one screen. The guard has one, the app's ratatui backend has
/// another, and a third can write a clipboard sequence while drawing.
///
/// Every write goes straight to the terminal. An app that writes in many small
/// pieces can put it in a [`BufWriter`](std::io::BufWriter).
#[derive(Debug)]
pub struct TerminalOutput {
    choice: ScreenChoice,
    target: platform::Target,
}

impl TerminalOutput {
    /// Opens `choice` for writing.
    ///
    /// # Errors
    ///
    /// [`TermError::NoTerminal`] when there is no controlling terminal, or the
    /// chosen stream is closed.
    pub fn open(choice: ScreenChoice) -> Result<Self, TermError> {
        platform::Target::open(choice)
            .map(|target| Self { choice, target })
            .map_err(|source| TermError::NoTerminal {
                choice,
                source: Some(source),
            })
    }

    /// Another writer for the same screen.
    ///
    /// # Errors
    ///
    /// [`TermError::NoTerminal`] when the system refuses a second handle.
    pub fn try_clone(&self) -> Result<Self, TermError> {
        self.target
            .try_clone()
            .map(|target| Self {
                choice: self.choice,
                target,
            })
            .map_err(|source| TermError::NoTerminal {
                choice: self.choice,
                source: Some(source),
            })
    }

    /// The choice it was opened with.
    #[must_use]
    pub const fn choice(&self) -> ScreenChoice {
        self.choice
    }

    /// Whether what is written reaches a terminal and not a file or a pipe.
    #[must_use]
    pub fn is_terminal(&self) -> bool {
        self.target.is_terminal()
    }
}

impl Write for TerminalOutput {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.target.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.target.flush()
    }
}
```

Create `crates/avandar-tui-term/src/screen/unix.rs`:

```rust
//! macOS and Linux: a file on a duplicate of the stream, or on `/dev/tty`.
//!
//! The standard library's own handle for standard output holds back a line
//! that has not ended. A file does not.

use std::fs::{File, OpenOptions};
use std::io::{self, IsTerminal, Write};
use std::os::fd::AsFd;

use super::ScreenChoice;

/// Where [`TerminalOutput`](super::TerminalOutput) writes.
#[derive(Debug)]
pub(super) struct Target(File);

impl Target {
    pub(super) fn open(choice: ScreenChoice) -> io::Result<Self> {
        match choice {
            ScreenChoice::Stdout => io::stdout().as_fd().try_clone_to_owned().map(File::from),
            ScreenChoice::Stderr => io::stderr().as_fd().try_clone_to_owned().map(File::from),
            ScreenChoice::ControllingTerminal => {
                OpenOptions::new().read(true).write(true).open("/dev/tty")
            }
        }
        .map(Self)
    }

    pub(super) fn try_clone(&self) -> io::Result<Self> {
        self.0.try_clone().map(Self)
    }

    pub(super) fn is_terminal(&self) -> bool {
        self.0.is_terminal()
    }

    #[cfg(test)]
    pub(super) const fn from_file(file: File) -> Self {
        Self(file)
    }
}

impl Write for Target {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}
```

Create `crates/avandar-tui-term/src/screen/windows.rs`:

```rust
//! Windows: the standard streams, or the console's own output buffer.
//!
//! The standard library's handles already turn UTF-8 into what the console
//! takes. A file on `CONOUT$` would not: the console would read the bytes in
//! its code page.

use std::fmt;
use std::io::{self, IsTerminal, Stderr, Stdout, Write};

use crossterm_winapi::{Console, Handle};

use super::ScreenChoice;
use super::whole_text::{TextSink, WholeText};

/// Where [`TerminalOutput`](super::TerminalOutput) writes.
#[derive(Debug)]
pub(super) enum Target {
    Stdout(Stdout),
    Stderr(Stderr),
    Console(WholeText<ConsoleSink>),
}

impl Target {
    pub(super) fn open(choice: ScreenChoice) -> io::Result<Self> {
        Ok(match choice {
            ScreenChoice::Stdout => Self::Stdout(io::stdout()),
            ScreenChoice::Stderr => Self::Stderr(io::stderr()),
            ScreenChoice::ControllingTerminal => {
                Self::Console(WholeText::new(ConsoleSink::open()?))
            }
        })
    }

    pub(super) fn try_clone(&self) -> io::Result<Self> {
        Self::open(match self {
            Self::Stdout(_) => ScreenChoice::Stdout,
            Self::Stderr(_) => ScreenChoice::Stderr,
            Self::Console(_) => ScreenChoice::ControllingTerminal,
        })
    }

    pub(super) fn is_terminal(&self) -> bool {
        match self {
            Self::Stdout(stream) => stream.is_terminal(),
            Self::Stderr(stream) => stream.is_terminal(),
            Self::Console(_) => true,
        }
    }
}

impl Write for Target {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        match self {
            // Standard output holds back a line that has not ended.
            Self::Stdout(stream) => {
                let num_written = stream.write(bytes)?;
                stream.flush()?;
                Ok(num_written)
            }
            Self::Stderr(stream) => stream.write(bytes),
            Self::Console(console) => console.write(bytes),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Self::Stdout(stream) => stream.flush(),
            Self::Stderr(stream) => stream.flush(),
            Self::Console(console) => console.flush(),
        }
    }
}

/// The active screen buffer of the console, `CONOUT$`.
pub(super) struct ConsoleSink(Console);

impl ConsoleSink {
    fn open() -> io::Result<Self> {
        Handle::current_out_handle().map(|handle| Self(Console::from(handle)))
    }
}

impl TextSink for ConsoleSink {
    fn write_text(&mut self, text: &str) -> io::Result<()> {
        self.0.write_char_buffer(text.as_bytes()).map(|_| ())
    }
}

impl fmt::Debug for ConsoleSink {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ConsoleSink")
    }
}
```

In `crates/avandar-tui-term/src/screen/whole_text.rs`, replace:

```rust
#[cfg(test)]
```

with:

```rust
//! A writer for a sink that takes text and not bytes.

use std::io::{self, Write};
use std::str;

/// The most bytes given to the sink at once. A console refuses a call that is
/// too large for its buffer.
const MAX_CALL_BYTES: usize = 4096;

/// What takes the text.
pub(super) trait TextSink {
    fn write_text(&mut self, text: &str) -> io::Result<()>;
}

/// Passes whole characters on, and keeps one that is split across two writes
/// until the rest arrives.
#[derive(Debug)]
pub(super) struct WholeText<S> {
    sink: S,
    /// The start of a character: at most three bytes between two writes.
    pending: Vec<u8>,
}

impl<S: TextSink> WholeText<S> {
    pub(super) const fn new(sink: S) -> Self {
        Self {
            sink,
            pending: Vec::new(),
        }
    }

    fn write_pending(&mut self) -> io::Result<()> {
        let bytes = std::mem::take(&mut self.pending);
        let whole_length = find_whole_length(&bytes)?;
        let (whole, rest) = bytes.split_at(whole_length);
        let mut text = str::from_utf8(whole).map_err(io::Error::other)?;
        while !text.is_empty() {
            let (call, later) = text.split_at(find_call_length(text));
            self.sink.write_text(call)?;
            text = later;
        }
        self.pending = rest.to_vec();
        Ok(())
    }
}

impl<S: TextSink> Write for WholeText<S> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.pending.extend_from_slice(bytes);
        self.write_pending()?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// How much of `text` one call takes without splitting a character.
fn find_call_length(text: &str) -> usize {
    let mut length = text.len().min(MAX_CALL_BYTES);
    while !text.is_char_boundary(length) {
        length -= 1;
    }
    length
}

/// How many bytes at the start are whole characters. What follows them is the
/// start of one more.
fn find_whole_length(bytes: &[u8]) -> io::Result<usize> {
    match str::from_utf8(bytes) {
        Ok(_) => Ok(bytes.len()),
        Err(error) if error.error_len().is_none() => Ok(error.valid_up_to()),
        Err(error) => Err(io::Error::new(io::ErrorKind::InvalidData, error)),
    }
}

#[cfg(test)]
```

- [ ] **Step 4: See them pass, and check the platform that does not run here**

Run: `cargo test -p avandar-tui-term`

Expected: PASS, 13 tests.

Run: `cargo check -p avandar-tui-term --target x86_64-pc-windows-msvc`

Expected: PASS, with warnings about unused code at most. That `CONOUT$` shows the text whole is a pending proof, in Task 9.

- [ ] **Step 5: Commit**

```sh
git add Cargo.toml Cargo.lock crates/avandar-tui-term
git commit -m "feat(term): write to the screen the app chose"
```

### Task 3: Keyboard flags, pastes and focus

**Files:**

- Create: `crates/avandar-tui-term/src/keyboard.rs`, `crates/avandar-tui-term/src/keyboard/platform.rs`
- Modify: `crates/avandar-tui-term/Cargo.toml`, `crates/avandar-tui-term/src/lib.rs`, `crates/avandar-tui-term/src/error.rs`
- Test: `crates/avandar-tui-term/src/keyboard/tests.rs`, and the test module in `error.rs`

- [ ] **Step 1: The failing tests**

In `crates/avandar-tui-term/Cargo.toml`, replace:

```toml

[target.'cfg(windows)'.dependencies]
```

with:

```toml

[dependencies]
crossterm.workspace = true

[target.'cfg(windows)'.dependencies]
```

In `crates/avandar-tui-term/src/lib.rs`, replace:

```rust
pub mod error;
```

with:

```rust
pub mod error;
pub mod keyboard;
```

Create `crates/avandar-tui-term/src/keyboard/tests.rs`:

```rust
//! Exact bytes, and nothing written where a platform has no such mode.

use super::*;

type WriteMode = fn(&mut Vec<u8>) -> Result<(), TermError>;

fn collect_bytes(write_mode: WriteMode) -> (Result<(), TermError>, String) {
    let mut bytes = Vec::new();
    let result = write_mode(&mut bytes);
    (result, String::from_utf8(bytes).unwrap())
}

#[cfg(unix)]
#[test]
fn each_mode_writes_its_own_sequence() {
    let cases: [(WriteMode, &str); 6] = [
        (
            |writer| push_keyboard_flags(writer, DEFAULT_KEYBOARD_FLAGS),
            "\x1b[>1u",
        ),
        (pop_keyboard_flags, "\x1b[<1u"),
        (enable_paste_reporting, "\x1b[?2004h"),
        (disable_paste_reporting, "\x1b[?2004l"),
        (enable_focus_reporting, "\x1b[?1004h"),
        (disable_focus_reporting, "\x1b[?1004l"),
    ];
    for (write_mode, expected_bytes) in cases {
        let (result, bytes) = collect_bytes(write_mode);
        result.unwrap();
        assert_eq!(bytes, expected_bytes);
    }
}

#[cfg(unix)]
#[test]
fn a_failed_write_is_reported() {
    let mut full_buffer: &mut [u8] = &mut [];
    assert!(matches!(
        enable_paste_reporting(&mut full_buffer),
        Err(TermError::Write { .. })
    ));
}

#[cfg(windows)]
#[test]
fn a_mode_the_console_lacks_is_unsupported_and_writes_nothing() {
    let cases: [(WriteMode, bool); 6] = [
        (
            |writer| push_keyboard_flags(writer, DEFAULT_KEYBOARD_FLAGS),
            false,
        ),
        (pop_keyboard_flags, false),
        (enable_paste_reporting, false),
        (disable_paste_reporting, false),
        (enable_focus_reporting, true),
        (disable_focus_reporting, true),
    ];
    for (write_mode, is_supported) in cases {
        let (result, bytes) = collect_bytes(write_mode);
        assert_eq!(bytes, "");
        match result {
            Ok(()) => assert!(is_supported),
            Err(error) => {
                assert!(!is_supported && matches!(error, TermError::Unsupported { .. }));
            }
        }
    }
}
```

In `crates/avandar-tui-term/src/error.rs`, replace:

```rust
                Some("no device"),
            ),
        ];
```

with:

```rust
                Some("no device"),
            ),
            (
                TermError::Read {
                    source: io::Error::other("closed"),
                },
                "Could not read from the terminal",
                Some("closed"),
            ),
            (
                TermError::Write {
                    source: io::Error::other("closed"),
                },
                "Could not write to the terminal",
                Some("closed"),
            ),
            (
                TermError::Unsupported {
                    what: "keyboard flags",
                },
                "This platform has no keyboard flags",
                None,
            ),
        ];
```

- [ ] **Step 2: See them fail**

Run: `cargo test -p avandar-tui-term`

Expected: FAIL with ``file not found for module `keyboard` `` and ``no variant named `Write` found for enum `error::TermError` ``. In `Cargo.lock` the package depends on `crossterm` too.

- [ ] **Step 3: One function for each mode**

In `crates/avandar-tui-term/src/error.rs`, replace:

```rust
        source: Option<io::Error>,
    },
}
```

with:

```rust
        source: Option<io::Error>,
    },
    /// Reading an event failed.
    Read {
        /// Why it failed.
        source: io::Error,
    },
    /// Writing a query or a mode failed.
    Write {
        /// Why it failed.
        source: io::Error,
    },
    /// This platform has no way to do it.
    Unsupported {
        /// What was asked for, as a phrase.
        what: &'static str,
    },
}
```

In `crates/avandar-tui-term/src/error.rs`, replace:

```rust
                ScreenChoice::ControllingTerminal => "There is no controlling terminal",
            }),
        }
```

with:

```rust
                ScreenChoice::ControllingTerminal => "There is no controlling terminal",
            }),
            Self::Read { .. } => formatter.write_str("Could not read from the terminal"),
            Self::Write { .. } => formatter.write_str("Could not write to the terminal"),
            Self::Unsupported { what } => write!(formatter, "This platform has no {what}"),
        }
```

In `crates/avandar-tui-term/src/error.rs`, replace:

```rust
                source.as_ref().map(|error| error as &(dyn Error + 'static))
            }
        }
```

with:

```rust
                source.as_ref().map(|error| error as &(dyn Error + 'static))
            }
            Self::Read { source } | Self::Write { source } => Some(source),
            Self::Unsupported { .. } => None,
        }
```

Create `crates/avandar-tui-term/src/keyboard.rs`:

```rust
//! Keyboard flags, and whether pastes and focus are reported.
//!
//! The guard uses these, and so does an app that owns its modes itself. Each
//! writes one sequence and flushes. One that a platform does not have writes
//! nothing.

#![cfg_attr(
    windows,
    expect(
        clippy::missing_const_for_fn,
        reason = "on the other platforms these write"
    )
)]

use std::io::Write;

use crossterm::event::KeyboardEnhancementFlags;

use crate::error::TermError;

mod platform;
#[cfg(test)]
mod tests;

/// Keys that share a byte become different keys, for example Esc and Alt.
pub const DEFAULT_KEYBOARD_FLAGS: KeyboardEnhancementFlags =
    KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES;

/// Pushes `flags` on the terminal's stack for the current screen.
///
/// # Errors
///
/// - [`TermError::Unsupported`] on Windows.
/// - [`TermError::Write`] when writing fails.
pub fn push_keyboard_flags(
    writer: &mut impl Write,
    flags: KeyboardEnhancementFlags,
) -> Result<(), TermError> {
    platform::push_keyboard_flags(writer, flags)
}

/// Takes one entry off that stack.
///
/// # Errors
///
/// - [`TermError::Unsupported`] on Windows.
/// - [`TermError::Write`] when writing fails.
pub fn pop_keyboard_flags(writer: &mut impl Write) -> Result<(), TermError> {
    platform::pop_keyboard_flags(writer)
}

/// Asks for pastes as one event.
///
/// # Errors
///
/// - [`TermError::Unsupported`] on Windows, where a paste arrives as keys.
/// - [`TermError::Write`] when writing fails.
pub fn enable_paste_reporting(writer: &mut impl Write) -> Result<(), TermError> {
    platform::enable_paste_reporting(writer)
}

/// Asks for pastes as keys again.
///
/// # Errors
///
/// - [`TermError::Unsupported`] on Windows.
/// - [`TermError::Write`] when writing fails.
pub fn disable_paste_reporting(writer: &mut impl Write) -> Result<(), TermError> {
    platform::disable_paste_reporting(writer)
}

/// Asks for focus events. Writes nothing on Windows, where the console always
/// reports them.
///
/// # Errors
///
/// [`TermError::Write`] when writing fails.
pub fn enable_focus_reporting(writer: &mut impl Write) -> Result<(), TermError> {
    platform::enable_focus_reporting(writer)
}

/// Stops asking for focus events. Writes nothing on Windows.
///
/// # Errors
///
/// [`TermError::Write`] when writing fails.
pub fn disable_focus_reporting(writer: &mut impl Write) -> Result<(), TermError> {
    platform::disable_focus_reporting(writer)
}
```

Create `crates/avandar-tui-term/src/keyboard/platform.rs`:

```rust
//! The only difference between the platforms: macOS and Linux write the
//! sequences, and the Windows console has none of these modes.

#[cfg(windows)]
pub(super) use console::{
    disable_focus_reporting, disable_paste_reporting, enable_focus_reporting,
    enable_paste_reporting, pop_keyboard_flags, push_keyboard_flags,
};
#[cfg(unix)]
pub(super) use sequences::{
    disable_focus_reporting, disable_paste_reporting, enable_focus_reporting,
    enable_paste_reporting, pop_keyboard_flags, push_keyboard_flags,
};

#[cfg(unix)]
mod sequences {
    use std::io::Write;

    use crossterm::event::{
        DisableBracketedPaste, DisableFocusChange, EnableBracketedPaste, EnableFocusChange,
        KeyboardEnhancementFlags, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
    };
    use crossterm::{Command, ExecutableCommand};

    use crate::error::TermError;

    fn write_command(writer: &mut impl Write, command: impl Command) -> Result<(), TermError> {
        writer
            .execute(command)
            .map(|_| ())
            .map_err(|source| TermError::Write { source })
    }

    pub fn push_keyboard_flags(
        writer: &mut impl Write,
        flags: KeyboardEnhancementFlags,
    ) -> Result<(), TermError> {
        write_command(writer, PushKeyboardEnhancementFlags(flags))
    }

    pub fn pop_keyboard_flags(writer: &mut impl Write) -> Result<(), TermError> {
        write_command(writer, PopKeyboardEnhancementFlags)
    }

    pub fn enable_paste_reporting(writer: &mut impl Write) -> Result<(), TermError> {
        write_command(writer, EnableBracketedPaste)
    }

    pub fn disable_paste_reporting(writer: &mut impl Write) -> Result<(), TermError> {
        write_command(writer, DisableBracketedPaste)
    }

    pub fn enable_focus_reporting(writer: &mut impl Write) -> Result<(), TermError> {
        write_command(writer, EnableFocusChange)
    }

    pub fn disable_focus_reporting(writer: &mut impl Write) -> Result<(), TermError> {
        write_command(writer, DisableFocusChange)
    }
}

#[cfg(windows)]
mod console {
    use std::io::Write;

    use crossterm::event::KeyboardEnhancementFlags;

    use crate::error::TermError;

    const KEYBOARD_FLAGS: TermError = TermError::Unsupported {
        what: "keyboard flags",
    };
    // crossterm would write the sequence, which the console does not know.
    const PASTE_REPORTING: TermError = TermError::Unsupported {
        what: "paste reporting",
    };

    pub const fn push_keyboard_flags(
        _writer: &mut impl Write,
        _flags: KeyboardEnhancementFlags,
    ) -> Result<(), TermError> {
        Err(KEYBOARD_FLAGS)
    }

    pub const fn pop_keyboard_flags(_writer: &mut impl Write) -> Result<(), TermError> {
        Err(KEYBOARD_FLAGS)
    }

    pub const fn enable_paste_reporting(_writer: &mut impl Write) -> Result<(), TermError> {
        Err(PASTE_REPORTING)
    }

    pub const fn disable_paste_reporting(_writer: &mut impl Write) -> Result<(), TermError> {
        Err(PASTE_REPORTING)
    }

    #[expect(
        clippy::unnecessary_wraps,
        reason = "matches the other platforms, where writing can fail"
    )]
    pub const fn enable_focus_reporting(_writer: &mut impl Write) -> Result<(), TermError> {
        Ok(())
    }

    #[expect(
        clippy::unnecessary_wraps,
        reason = "matches the other platforms, where writing can fail"
    )]
    pub const fn disable_focus_reporting(_writer: &mut impl Write) -> Result<(), TermError> {
        Ok(())
    }
}
```

- [ ] **Step 4: See them pass**

Run: `cargo test -p avandar-tui-term`

Expected: PASS, 15 tests.

- [ ] **Step 5: Commit**

```sh
git add Cargo.lock crates/avandar-tui-term
git commit -m "feat(term): switch keyboard flags, pastes and focus reporting"
```

### Task 4: What an app asks for, and in which order

**Files:**

- Create: `crates/avandar-tui-term/src/guard.rs`, `crates/avandar-tui-term/src/guard/settings.rs`, `crates/avandar-tui-term/src/guard/plan.rs`
- Modify: `crates/avandar-tui-term/src/lib.rs`
- Test: `crates/avandar-tui-term/src/guard/tests.rs`, `crates/avandar-tui-term/src/guard/tests/settings.rs`

- [ ] **Step 1: The failing tests**

In `crates/avandar-tui-term/src/lib.rs`, replace:

```rust
pub mod error;
```

with:

```rust
pub mod error;
pub mod guard;
```

Create `crates/avandar-tui-term/src/guard.rs`:

```rust
//! One guard for every mode an app sets.

mod plan;
mod settings;
#[cfg(test)]
mod tests;

pub use settings::{AppStepFunction, TerminalSettings, TerminalStep};

```

Create `crates/avandar-tui-term/src/guard/tests.rs`:

```rust
//! What a guard would take, and in which order.

use std::io::Write;

use super::plan::{UNIX_RULES, WINDOWS_RULES, plan_steps};
use super::*;

mod settings;

const EVERY_COMMON_STEP: [TerminalStep; 6] = [
    TerminalStep::RawMode,
    TerminalStep::AlternateScreen,
    TerminalStep::HiddenCursor,
    TerminalStep::Paste,
    TerminalStep::Focus,
    TerminalStep::KeyboardFlags,
];

#[test]
fn windows_leaves_out_what_the_console_lacks() {
    let settings = TerminalSettings::full_screen()
        .with_step(TerminalStep::Focus)
        .with_step(TerminalStep::KeyboardFlags);
    let (taken_steps, skipped_steps) = plan_steps(&settings, WINDOWS_RULES);
    assert_eq!(taken_steps, EVERY_COMMON_STEP[..3]);
    let reasons: Vec<_> = skipped_steps
        .into_iter()
        .map(|skipped| (skipped.step, skipped.reason))
        .collect();
    assert_eq!(
        reasons,
        [
            (TerminalStep::Paste, SkipReason::Unsupported),
            (TerminalStep::Focus, SkipReason::AlwaysOn),
            (TerminalStep::KeyboardFlags, SkipReason::Unsupported),
        ]
    );
}
```

Create `crates/avandar-tui-term/src/guard/tests/settings.rs`:

```rust
//! What the presets hold, and what each change does to them.

use super::*;
use crossterm::event::KeyboardEnhancementFlags;

fn list_steps(settings: &TerminalSettings) -> Vec<TerminalStep> {
    plan_steps(settings, UNIX_RULES).0
}

fn write_nothing(writer: &mut dyn Write) -> std::io::Result<()> {
    writer.flush()
}

#[test]
fn the_presets_hold_what_their_names_say() {
    assert_eq!(
        list_steps(&TerminalSettings::full_screen()),
        EVERY_COMMON_STEP[..4]
    );
    assert_eq!(
        list_steps(&TerminalSettings::inline_prompt()),
        [TerminalStep::RawMode, TerminalStep::Paste]
    );
}

#[test]
fn steps_are_added_and_left_out_one_by_one() {
    let mut settings = TerminalSettings::inline_prompt();
    for step in EVERY_COMMON_STEP {
        settings = settings.with_step(step);
        assert!(settings.has_step(step));
        assert!(!settings.without_step(step).has_step(step));
    }
    assert_eq!(list_steps(&settings), EVERY_COMMON_STEP);
}

#[test]
fn the_app_step_needs_its_two_halves() {
    let settings = TerminalSettings::inline_prompt().with_step(TerminalStep::App);
    assert!(!settings.has_step(TerminalStep::App));
    let settings = settings.with_app_step(write_nothing, write_nothing);
    assert!(settings.has_step(TerminalStep::App));
    assert_eq!(list_steps(&settings).last(), Some(&TerminalStep::App));
    assert!(
        !settings
            .without_step(TerminalStep::App)
            .has_step(TerminalStep::App)
    );
}

#[test]
fn keyboard_flags_come_with_their_step() {
    let settings = TerminalSettings::inline_prompt().with_step(TerminalStep::KeyboardFlags);
    assert_eq!(
        settings.keyboard_flags,
        crate::keyboard::DEFAULT_KEYBOARD_FLAGS
    );
    let flags = KeyboardEnhancementFlags::REPORT_EVENT_TYPES;
    let settings = TerminalSettings::inline_prompt().with_keyboard_flags(flags);
    assert!(settings.has_step(TerminalStep::KeyboardFlags));
    assert_eq!(settings.keyboard_flags, flags);
}
```

- [ ] **Step 2: See them fail**

Run: `cargo test -p avandar-tui-term`

Expected: FAIL with ``file not found for module `plan` `` and ``file not found for module `settings` ``.

- [ ] **Step 3: Settings, and the plan made from them**

In `crates/avandar-tui-term/src/guard.rs`, replace:

```rust
pub use settings::{AppStepFunction, TerminalSettings, TerminalStep};

```

with:

```rust
pub use settings::{AppStepFunction, TerminalSettings, TerminalStep};

/// Why a step the app asked for was not taken.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SkipReason {
    /// This platform has no such mode.
    Unsupported,
    /// The platform always behaves this way.
    AlwaysOn,
    /// The keyboard flags could not be pushed. Never fatal.
    Refused {
        /// Why, in the system's words.
        message: String,
    },
}

/// A step that was asked for and skipped.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SkippedStep {
    /// The step.
    pub step: TerminalStep,
    /// Why it was not taken.
    pub reason: SkipReason,
}
```

Create `crates/avandar-tui-term/src/guard/settings.rs`:

```rust
//! Which steps a guard takes.

use std::io::{self, Write};

use crossterm::event::KeyboardEnhancementFlags;

use crate::keyboard::DEFAULT_KEYBOARD_FLAGS;

/// One thing the guard changes, in the order it changes them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TerminalStep {
    /// Keys arrive one by one and are not echoed.
    RawMode,
    /// A screen of the app's own. The shell's comes back afterwards.
    AlternateScreen,
    /// No cursor until the app draws one.
    HiddenCursor,
    /// A paste arrives as one event.
    Paste,
    /// Gaining and losing focus are events.
    Focus,
    /// Keys that share a byte become different keys.
    KeyboardFlags,
    /// The app's own, from [`TerminalSettings::with_app_step`].
    App,
}

impl TerminalStep {
    /// The step in plain words, for a sentence.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::RawMode => "raw mode",
            Self::AlternateScreen => "the alternate screen",
            Self::HiddenCursor => "the hidden cursor",
            Self::Paste => "paste reporting",
            Self::Focus => "focus reporting",
            Self::KeyboardFlags => "keyboard flags",
            Self::App => "the app's own step",
        }
    }

    const fn bit(self) -> u16 {
        1 << self as u16
    }
}

/// One half of an app's own step. It writes to the guard's writer.
pub type AppStepFunction = fn(&mut dyn Write) -> io::Result<()>;

/// Both halves of an app's own step.
#[derive(Debug, Clone, Copy)]
pub(super) struct AppStep {
    pub(super) enter: AppStepFunction,
    pub(super) leave: AppStepFunction,
}

/// Which steps a guard takes. Built from one of the two presets, because the
/// wrong one would clear someone's screen: there is no `Default`.
#[derive(Debug, Clone, Copy)]
pub struct TerminalSettings {
    /// One bit for each [`TerminalStep`] except the app's.
    steps: u16,
    pub(super) keyboard_flags: KeyboardEnhancementFlags,
    pub(super) app_step: Option<AppStep>,
}

impl TerminalSettings {
    /// Raw mode, the alternate screen, a hidden cursor and whole pastes.
    #[must_use]
    pub const fn full_screen() -> Self {
        Self::inline_prompt()
            .with_step(TerminalStep::AlternateScreen)
            .with_step(TerminalStep::HiddenCursor)
    }

    /// Raw mode and whole pastes, on the lines the shell is already using.
    #[must_use]
    pub const fn inline_prompt() -> Self {
        Self {
            steps: TerminalStep::RawMode.bit() | TerminalStep::Paste.bit(),
            keyboard_flags: DEFAULT_KEYBOARD_FLAGS,
            app_step: None,
        }
    }

    /// Adds `step`. [`TerminalStep::App`] needs
    /// [`with_app_step`](Self::with_app_step) instead, and does nothing here.
    #[must_use]
    pub const fn with_step(mut self, step: TerminalStep) -> Self {
        if !matches!(step, TerminalStep::App) {
            self.steps |= step.bit();
        }
        self
    }

    /// Leaves `step` out.
    #[must_use]
    pub const fn without_step(mut self, step: TerminalStep) -> Self {
        if matches!(step, TerminalStep::App) {
            self.app_step = None;
        }
        self.steps &= !step.bit();
        self
    }

    /// Adds [`TerminalStep::KeyboardFlags`] with these flags. `with_step` alone
    /// uses [`DEFAULT_KEYBOARD_FLAGS`].
    #[must_use]
    pub const fn with_keyboard_flags(mut self, flags: KeyboardEnhancementFlags) -> Self {
        self.keyboard_flags = flags;
        self.with_step(TerminalStep::KeyboardFlags)
    }

    /// Adds [`TerminalStep::App`]: a mode this crate does not have, or one the
    /// app sets its own way. It is taken last and undone first.
    ///
    /// `leave` must be safe to run twice, and after an `enter` that did not
    /// finish. It also runs in a panic, where it must not panic itself and must
    /// not wait for a lock. Neither half may call the guard. A second call
    /// replaces the first.
    #[must_use]
    pub const fn with_app_step(mut self, enter: AppStepFunction, leave: AppStepFunction) -> Self {
        self.app_step = Some(AppStep { enter, leave });
        self
    }

    /// Whether the settings ask for `step`.
    #[must_use]
    pub const fn has_step(&self, step: TerminalStep) -> bool {
        match step {
            TerminalStep::App => self.app_step.is_some(),
            _ => self.steps & step.bit() != 0,
        }
    }
}
```

Create `crates/avandar-tui-term/src/guard/plan.rs`:

```rust
//! Which steps are taken, in which order, and which a platform leaves out.
//!
//! Undoing is the exact reverse. Keyboard flags depend on it: they have a stack
//! for each screen, so they are taken off before the alternate screen is left.

use super::{SkipReason, SkippedStep, TerminalSettings, TerminalStep};

/// Every step in the order it is taken.
pub(super) const STEP_ORDER: &[TerminalStep] = &[
    TerminalStep::RawMode,
    TerminalStep::AlternateScreen,
    TerminalStep::HiddenCursor,
    TerminalStep::Paste,
    TerminalStep::Focus,
    TerminalStep::KeyboardFlags,
    TerminalStep::App,
];

/// How one platform differs. Tests read both tables on either.
#[derive(Debug, Clone, Copy)]
pub struct PlatformRules {
    /// Steps that are not taken, and why.
    skipped_steps: &'static [(TerminalStep, SkipReason)],
    /// Steps that count as in force only once they were written. Every other
    /// one does from before, so that a write that failed halfway is undone.
    late_steps: &'static [TerminalStep],
}

/// macOS, Linux and every other Unix.
pub(super) const UNIX_RULES: PlatformRules = PlatformRules {
    skipped_steps: &[],
    // One pop too many takes an entry that belongs to someone else.
    late_steps: &[TerminalStep::KeyboardFlags],
};

/// Windows, where the console reports input and not the terminal.
pub(super) const WINDOWS_RULES: PlatformRules = PlatformRules {
    skipped_steps: &[
        (TerminalStep::Paste, SkipReason::Unsupported),
        (TerminalStep::Focus, SkipReason::AlwaysOn),
        (TerminalStep::KeyboardFlags, SkipReason::Unsupported),
    ],
    late_steps: &[],
};

/// The rules of this build.
pub(super) const CURRENT_RULES: PlatformRules = if cfg!(windows) {
    WINDOWS_RULES
} else {
    UNIX_RULES
};

impl PlatformRules {
    /// Why this platform does not take `step`, if it does not.
    pub(super) fn skip_reason(self, step: TerminalStep) -> Option<SkipReason> {
        self.skipped_steps
            .iter()
            .find(|(skipped_step, _)| *skipped_step == step)
            .map(|(_, reason)| reason.clone())
    }

    /// Whether `step` counts as in force from before it writes.
    pub(super) fn is_armed_early(self, step: TerminalStep) -> bool {
        !self.late_steps.contains(&step)
    }
}

/// The steps `settings` asks for on a platform, in order, and those it skips.
pub(super) fn plan_steps(
    settings: &TerminalSettings,
    rules: PlatformRules,
) -> (Vec<TerminalStep>, Vec<SkippedStep>) {
    let mut taken_steps = Vec::new();
    let mut skipped_steps = Vec::new();
    for &step in STEP_ORDER.iter().filter(|&&step| settings.has_step(step)) {
        match rules.skip_reason(step) {
            Some(reason) => skipped_steps.push(SkippedStep { step, reason }),
            None => taken_steps.push(step),
        }
    }
    (taken_steps, skipped_steps)
}
```

- [ ] **Step 4: See them pass**

Run: `cargo test -p avandar-tui-term`

Expected: PASS, 20 tests, with warnings about code that Task 5 uses.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-term
git commit -m "feat(term): describe the steps an app wants and their order"
```

### Task 5: The guard

**Files:**

- Create: `crates/avandar-tui-term/src/guard/session.rs`, `crates/avandar-tui-term/src/guard/operations.rs`, `crates/avandar-tui-term/src/guard/active.rs`
- Modify: `crates/avandar-tui-term/src/guard.rs`, `crates/avandar-tui-term/src/error.rs`
- Test: `crates/avandar-tui-term/src/guard/recording.rs`, `crates/avandar-tui-term/src/guard/tests.rs`, `crates/avandar-tui-term/src/guard/tests/app_step.rs`, `crates/avandar-tui-term/src/guard/tests/bytes.rs`, and the test module in `error.rs`

- [ ] **Step 1: A terminal that records, and the failing tests over it**

In `crates/avandar-tui-term/src/guard.rs`, replace:

```rust
mod plan;
```

with:

```rust
mod plan;
#[cfg(test)]
mod recording;
```

Create `crates/avandar-tui-term/src/guard/recording.rs`:

```rust
//! A terminal that only records, for the tests of the guard and the hook.

use std::io::{self, Write};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::operations::TerminalOperations;
use super::plan::{CURRENT_RULES, PlatformRules};
use super::{TerminalGuard, TerminalSettings, TerminalStep};
use crate::error::TermError;

/// Held by every test that uses a guard or the hook, because both belong to the
/// whole process.
pub fn lock_terminal() -> MutexGuard<'static, ()> {
    static TERMINAL: Mutex<()> = Mutex::new(());
    TERMINAL.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug, Default)]
struct State {
    events: Vec<String>,
    failing_takes: Vec<TerminalStep>,
    failing_undos: Vec<TerminalStep>,
    panicking_undos: Vec<TerminalStep>,
}

/// What happened to the terminal: `+raw mode` when a step was taken, `-raw
/// mode` when it was undone, and the text the app's own step wrote. Clones
/// share it.
#[derive(Debug, Clone, Default)]
pub struct Recording(Arc<Mutex<State>>);

impl Recording {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn enter(&self, settings: &TerminalSettings) -> Result<TerminalGuard, TermError> {
        self.enter_on(settings, CURRENT_RULES)
    }

    pub fn enter_on(
        &self,
        settings: &TerminalSettings,
        rules: PlatformRules,
    ) -> Result<TerminalGuard, TermError> {
        TerminalGuard::enter_operations(self.clone(), settings, rules)
    }

    /// Takes what happened since the last call.
    pub fn take_events(&self) -> Vec<String> {
        std::mem::take(&mut self.state().events)
    }

    pub fn record(&self, event: &str) {
        self.state().events.push(event.to_owned());
    }

    /// Makes taking each of `steps` fail from now on.
    pub fn fail_takes(&self, steps: &[TerminalStep]) {
        self.state().failing_takes = steps.to_vec();
    }

    /// Makes undoing each of `steps` fail from now on.
    pub fn fail_undos(&self, steps: &[TerminalStep]) {
        self.state().failing_undos = steps.to_vec();
    }

    /// Makes undoing each of `steps` panic from now on.
    pub fn panic_in_undos(&self, steps: &[TerminalStep]) {
        self.state().panicking_undos = steps.to_vec();
    }

    fn finish(steps: &[TerminalStep], step: TerminalStep) -> io::Result<()> {
        if steps.contains(&step) {
            return Err(io::Error::other(format!("no {}", step.name())));
        }
        Ok(())
    }
}

impl TerminalOperations for Recording {
    fn take(&mut self, step: TerminalStep, settings: &TerminalSettings) -> io::Result<()> {
        self.record(&format!("+{}", step.name()));
        if let (TerminalStep::App, Some(app)) = (step, settings.app_step) {
            (app.enter)(self)?;
        }
        Self::finish(&self.state().failing_takes, step)
    }

    fn undo(&mut self, step: TerminalStep, settings: &TerminalSettings) -> io::Result<()> {
        self.record(&format!("-{}", step.name()));
        assert!(
            !self.state().panicking_undos.contains(&step),
            "the writer panicked"
        );
        if let (TerminalStep::App, Some(app)) = (step, settings.app_step) {
            (app.leave)(self)?;
        }
        Self::finish(&self.state().failing_undos, step)
    }
}

impl Write for Recording {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.record(&String::from_utf8_lossy(bytes));
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
```

Replace all of `crates/avandar-tui-term/src/guard/tests.rs` with:

```rust
//! The guard over a terminal that records: order, failures, and one at a time.

use super::plan::{UNIX_RULES, WINDOWS_RULES, plan_steps};
use super::recording::{Recording, lock_terminal};
use super::*;

mod app_step;
#[cfg(unix)]
mod bytes;
mod settings;

const EVERY_COMMON_STEP: [TerminalStep; 6] = [
    TerminalStep::RawMode,
    TerminalStep::AlternateScreen,
    TerminalStep::HiddenCursor,
    TerminalStep::Paste,
    TerminalStep::Focus,
    TerminalStep::KeyboardFlags,
];

fn create_full_settings() -> TerminalSettings {
    TerminalSettings::full_screen()
        .with_step(TerminalStep::Focus)
        .with_step(TerminalStep::KeyboardFlags)
}

/// What the recording shows for undoing `events` in the exact reverse.
fn reverse_events(events: &[String]) -> Vec<String> {
    events
        .iter()
        .rev()
        .map(|event| event.replacen('+', "-", 1))
        .collect()
}

#[test]
fn a_full_screen_is_taken_in_order_and_undone_in_the_exact_reverse() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let mut guard = recording
        .enter_on(&create_full_settings(), UNIX_RULES)
        .unwrap();
    assert!(guard.is_active());
    assert_eq!(guard.report().active_steps, EVERY_COMMON_STEP);
    assert_eq!(guard.report().skipped_steps, []);
    let taken = recording.take_events();
    assert_eq!(
        taken,
        [
            "+raw mode",
            "+the alternate screen",
            "+the hidden cursor",
            "+paste reporting",
            "+focus reporting",
            "+keyboard flags",
        ]
    );

    guard.restore().unwrap();
    assert_eq!(recording.take_events(), reverse_events(&taken));
    assert!(!guard.is_active());
    assert_eq!(guard.report().active_steps, []);
    guard.restore().unwrap();
    drop(guard);
    assert_eq!(recording.take_events(), Vec::<String>::new());
}

#[test]
fn windows_skips_what_the_console_lacks_and_says_why() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let guard = recording
        .enter_on(&create_full_settings(), WINDOWS_RULES)
        .unwrap();
    assert_eq!(
        recording.take_events(),
        ["+raw mode", "+the alternate screen", "+the hidden cursor"]
    );
    let skipped = guard.report().skipped_steps;
    let skipped: Vec<_> = skipped
        .iter()
        .map(|skipped| (skipped.step, &skipped.reason))
        .collect();
    assert_eq!(
        skipped,
        [
            (TerminalStep::Paste, &SkipReason::Unsupported),
            (TerminalStep::Focus, &SkipReason::AlwaysOn),
            (TerminalStep::KeyboardFlags, &SkipReason::Unsupported),
        ]
    );
    drop(guard);
    assert_eq!(
        recording.take_events(),
        ["-the hidden cursor", "-the alternate screen", "-raw mode"]
    );
}

#[test]
fn an_inline_prompt_never_changes_the_screen_and_still_shows_the_cursor() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let guard = recording
        .enter_on(&TerminalSettings::inline_prompt(), UNIX_RULES)
        .unwrap();
    assert_eq!(recording.take_events(), ["+raw mode", "+paste reporting"]);
    drop(guard);
    assert_eq!(
        recording.take_events(),
        ["-paste reporting", "-the hidden cursor", "-raw mode"]
    );
}

#[test]
fn a_step_that_fails_is_undone_with_every_step_before_it() {
    let _terminal = lock_terminal();
    for (index, failing_step) in EVERY_COMMON_STEP.into_iter().enumerate() {
        if failing_step == TerminalStep::KeyboardFlags {
            continue;
        }
        let recording = Recording::default();
        recording.fail_takes(&[failing_step]);
        let error = recording
            .enter_on(&create_full_settings(), UNIX_RULES)
            .unwrap_err();
        let TermError::Enter {
            step,
            source,
            rollback_failures,
        } = error
        else {
            panic!("{error:?}");
        };
        assert_eq!(step, failing_step);
        assert_eq!(source.to_string(), format!("no {}", failing_step.name()));
        assert!(rollback_failures.is_empty());

        let events = recording.take_events();
        let (taken, undone) = events.split_at(index + 1);
        let mut expected = reverse_events(taken);
        let cursor = "-the hidden cursor".to_owned();
        if index == 1 {
            // The cursor is always shown once anything was taken.
            expected.insert(0, cursor);
        }
        assert_eq!(undone, expected, "{failing_step:?}");
    }
}

#[test]
fn keyboard_flags_that_are_refused_are_reported_and_never_popped() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    recording.fail_takes(&[TerminalStep::KeyboardFlags]);
    let mut guard = recording
        .enter_on(&create_full_settings(), UNIX_RULES)
        .unwrap();
    assert_eq!(guard.report().active_steps, EVERY_COMMON_STEP[..5]);
    assert_eq!(
        guard.report().skipped_steps,
        [SkippedStep {
            step: TerminalStep::KeyboardFlags,
            reason: SkipReason::Refused {
                message: "no keyboard flags".to_owned()
            },
        }]
    );
    recording.take_events();
    guard.resume().unwrap();
    assert_eq!(recording.take_events(), Vec::<String>::new());
    guard.restore().unwrap();
    assert!(
        !recording
            .take_events()
            .contains(&"-keyboard flags".to_owned())
    );
}

#[test]
fn a_rollback_that_fails_is_part_of_the_error() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    recording.fail_takes(&[TerminalStep::Focus]);
    recording.fail_undos(&[TerminalStep::AlternateScreen]);
    let error = recording
        .enter_on(&create_full_settings(), UNIX_RULES)
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "Could not turn on focus reporting, and the alternate screen could not be undone"
    );
    assert!(recording.take_events().contains(&"-raw mode".to_owned()));
    // Nothing of it stays behind.
    drop(Recording::default().enter(&create_full_settings()).unwrap());
}

#[test]
fn a_restore_that_fails_goes_on_and_the_next_one_retries_only_that() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let mut guard = recording
        .enter_on(&create_full_settings(), UNIX_RULES)
        .unwrap();
    let taken = recording.take_events();
    let failing_steps = [TerminalStep::Focus, TerminalStep::AlternateScreen];
    recording.fail_undos(&failing_steps);

    let error = guard.restore().unwrap_err();
    assert_eq!(recording.take_events(), reverse_events(&taken));
    assert_eq!(
        error.to_string(),
        "Could not undo focus reporting, the alternate screen"
    );
    assert!(guard.is_active());
    assert_eq!(
        guard.report().active_steps,
        [failing_steps[1], failing_steps[0]]
    );

    assert!(guard.restore().is_err());
    let retried = ["-focus reporting", "-the alternate screen"];
    assert_eq!(recording.take_events(), retried);

    recording.fail_undos(&[]);
    drop(guard);
    assert_eq!(recording.take_events(), retried);
}

#[test]
fn resume_takes_the_same_steps_and_none_of_them_twice() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let mut guard = recording
        .enter_on(&create_full_settings(), UNIX_RULES)
        .unwrap();
    let taken = recording.take_events();
    guard.resume().unwrap();
    assert_eq!(recording.take_events(), Vec::<String>::new());

    guard.restore().unwrap();
    recording.take_events();
    guard.resume().unwrap();
    assert_eq!(recording.take_events(), taken);

    recording.fail_undos(&[TerminalStep::Paste]);
    guard.restore().unwrap_err();
    recording.fail_undos(&[]);
    recording.take_events();
    guard.resume().unwrap();
    let missing: Vec<_> = taken
        .iter()
        .filter(|event| *event != "+paste reporting")
        .cloned()
        .collect();
    assert_eq!(recording.take_events(), missing);
}

#[test]
fn a_second_guard_is_refused_until_the_first_is_restored() {
    let _terminal = lock_terminal();
    let (session, prompt) = (Recording::default(), Recording::default());
    let mut session_guard = session.enter(&TerminalSettings::full_screen()).unwrap();
    assert!(matches!(
        prompt.enter(&TerminalSettings::inline_prompt()),
        Err(TermError::AlreadyActive)
    ));
    assert_eq!(prompt.take_events(), Vec::<String>::new());
    assert!(session_guard.is_active());

    session_guard.restore().unwrap();
    let prompt_guard = prompt.enter(&TerminalSettings::inline_prompt()).unwrap();
    assert!(matches!(
        session_guard.resume(),
        Err(TermError::AlreadyActive)
    ));
    drop(prompt_guard);
    session_guard.resume().unwrap();
    assert!(session_guard.is_active());
}

#[test]
fn an_inactive_guard_holds_nothing_and_never_will() {
    let _terminal = lock_terminal();
    let mut guard = TerminalGuard::inactive();
    guard.resume().unwrap();
    assert!(!guard.is_active());
    assert_eq!(guard.report(), GuardReport::default());
    guard.restore().unwrap();
}

#[test]
fn a_writer_that_panics_during_a_restore_blocks_nothing_and_the_drop_finishes() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let mut guard = recording
        .enter_on(&TerminalSettings::full_screen(), UNIX_RULES)
        .unwrap();
    recording.take_events();
    recording.panic_in_undos(&[TerminalStep::HiddenCursor]);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| guard.restore()));
    assert!(result.is_err());
    assert!(guard.is_active());

    recording.panic_in_undos(&[]);
    recording.take_events();
    drop(guard);
    assert_eq!(
        recording.take_events(),
        ["-the hidden cursor", "-the alternate screen", "-raw mode"]
    );
}

#[test]
fn a_guard_can_move_to_another_thread() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let guard = recording.enter(&TerminalSettings::full_screen()).unwrap();
    std::thread::spawn(move || drop(guard)).join().unwrap();
    assert!(recording.take_events().contains(&"-raw mode".to_owned()));
}

#[test]
fn a_stream_that_is_not_a_terminal_is_refused_before_anything_is_written() {
    let _terminal = lock_terminal();
    if crate::environment::TerminalEnvironment::detect()
        .streams
        .is_stdout_terminal
    {
        // `cargo test -- --nocapture` in a terminal: there is nothing to refuse.
        return;
    }
    assert!(matches!(
        TerminalGuard::enter(ScreenChoice::Stdout, &TerminalSettings::full_screen()),
        Err(TermError::NoTerminal {
            choice: ScreenChoice::Stdout,
            source: None
        })
    ));
}
```

Create `crates/avandar-tui-term/src/guard/tests/app_step.rs`:

```rust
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
```

Create `crates/avandar-tui-term/src/guard/tests/bytes.rs`:

```rust
//! What the real terminal gets. Raw mode is left out: it needs a terminal.

use std::sync::{Arc, Mutex};

use super::*;

#[derive(Clone, Default)]
struct SharedBytes(Arc<Mutex<Vec<u8>>>);

impl SharedBytes {
    fn take(&self) -> String {
        String::from_utf8(std::mem::take(&mut self.0.lock().unwrap())).unwrap()
    }
}

impl Write for SharedBytes {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_full_screen_writes_these_bytes_and_undoes_them_backwards() {
    let _terminal = lock_terminal();
    let bytes = SharedBytes::default();
    let settings = create_full_settings().without_step(TerminalStep::RawMode);
    let mut guard = TerminalGuard::enter_with(bytes.clone(), &settings).unwrap();
    assert_eq!(
        bytes.take(),
        "\x1b[?1049h\x1b[?25l\x1b[?2004h\x1b[?1004h\x1b[>1u"
    );
    guard.restore().unwrap();
    assert_eq!(
        bytes.take(),
        "\x1b[<1u\x1b[?1004l\x1b[?2004l\x1b[?25h\x1b[?1049l"
    );
}

#[test]
fn an_inline_prompt_writes_no_screen_and_asks_nothing() {
    let _terminal = lock_terminal();
    let bytes = SharedBytes::default();
    let settings = TerminalSettings::inline_prompt().without_step(TerminalStep::RawMode);
    drop(TerminalGuard::enter_with(bytes.clone(), &settings).unwrap());
    assert_eq!(bytes.take(), "\x1b[?2004h\x1b[?2004l\x1b[?25h");
}
```

In `crates/avandar-tui-term/src/error.rs`, replace:

```rust
    use super::*;

    #[test]
```

with:

```rust
    use super::*;

    fn create_failure(step: TerminalStep, message: &str) -> StepFailure {
        StepFailure {
            step,
            source: io::Error::other(message.to_owned()),
        }
    }

    #[test]
```

In `crates/avandar-tui-term/src/error.rs`, replace:

```rust
                Some("no device"),
```

with:

```rust
                Some("no device"),
            ),
            (
                TermError::AlreadyActive,
                "Another guard in this process has the terminal",
                None,
            ),
            (
                TermError::Enter {
                    step: TerminalStep::Paste,
                    source: io::Error::other("closed"),
                    rollback_failures: Vec::new(),
                },
                "Could not turn on paste reporting",
                Some("closed"),
            ),
            (
                TermError::Enter {
                    step: TerminalStep::App,
                    source: io::Error::other("closed"),
                    rollback_failures: vec![create_failure(TerminalStep::RawMode, "gone")],
                },
                "Could not turn on the app's own step, and raw mode could not be undone",
                Some("closed"),
            ),
            (
                TermError::Restore {
                    failures: vec![
                        create_failure(TerminalStep::KeyboardFlags, "first"),
                        create_failure(TerminalStep::AlternateScreen, "second"),
                    ],
                },
                "Could not undo keyboard flags, the alternate screen",
                Some("first"),
```

- [ ] **Step 2: See them fail**

Run: `cargo test -p avandar-tui-term`

Expected: FAIL with ``unresolved import `super::operations` `` and ``unresolved import `super::TerminalGuard` ``.

- [ ] **Step 3: The errors of a guard**

In `crates/avandar-tui-term/src/error.rs`, replace:

```rust

use crate::screen::ScreenChoice;
```

with:

```rust

use crate::guard::TerminalStep;
use crate::screen::ScreenChoice;
```

In `crates/avandar-tui-term/src/error.rs`, replace:

```rust
        source: Option<io::Error>,
```

with:

```rust
        source: Option<io::Error>,
    },
    /// Another guard in this process has the terminal.
    AlreadyActive,
    /// A setup step failed. Every step before it was undone, in reverse.
    Enter {
        /// The step that failed.
        step: TerminalStep,
        /// Why it failed.
        source: io::Error,
        /// The earlier steps that could not be undone.
        rollback_failures: Vec<StepFailure>,
    },
    /// Some steps could not be undone. Every other step was.
    Restore {
        /// Each step that is still in force. Never empty.
        failures: Vec<StepFailure>,
```

In `crates/avandar-tui-term/src/error.rs`, replace:

```rust

impl fmt::Display for TermError {
```

with:

```rust

/// One step that could not be undone.
#[derive(Debug)]
#[non_exhaustive]
pub struct StepFailure {
    /// The step that is still in force.
    pub step: TerminalStep,
    /// Why undoing it failed.
    pub source: io::Error,
}

impl fmt::Display for TermError {
```

In `crates/avandar-tui-term/src/error.rs`, replace:

```rust
            }),
            Self::Read { .. } => formatter.write_str("Could not read from the terminal"),
```

with:

```rust
            }),
            Self::AlreadyActive => {
                formatter.write_str("Another guard in this process has the terminal")
            }
            Self::Enter {
                step,
                rollback_failures,
                ..
            } => {
                write!(formatter, "Could not turn on {}", step.name())?;
                if rollback_failures.is_empty() {
                    return Ok(());
                }
                write!(
                    formatter,
                    ", and {} could not be undone",
                    build_step_list(rollback_failures)
                )
            }
            Self::Restore { failures } => {
                write!(formatter, "Could not undo {}", build_step_list(failures))
            }
            Self::Read { .. } => formatter.write_str("Could not read from the terminal"),
```

In `crates/avandar-tui-term/src/error.rs`, replace:

```rust
            Self::Read { source } | Self::Write { source } => Some(source),
            Self::Unsupported { .. } => None,
        }
    }
```

with:

```rust
            Self::Enter { source, .. } | Self::Read { source } | Self::Write { source } => {
                Some(source)
            }
            Self::Restore { failures } => failures
                .first()
                .map(|failure| &failure.source as &(dyn Error + 'static)),
            Self::AlreadyActive | Self::Unsupported { .. } => None,
        }
    }
}

fn build_step_list(failures: &[StepFailure]) -> String {
    let names: Vec<&str> = failures.iter().map(|failure| failure.step.name()).collect();
    names.join(", ")
```

- [ ] **Step 4: What each step does, and which are in force**

Create `crates/avandar-tui-term/src/guard/operations.rs`:

```rust
//! What each step does to the terminal.

use std::io::{self, Write};

use crossterm::cursor::{Hide, Show};
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use crossterm::{Command, ExecutableCommand};

use super::{TerminalSettings, TerminalStep};
use crate::error::TermError;
use crate::keyboard::{
    disable_focus_reporting, disable_paste_reporting, enable_focus_reporting,
    enable_paste_reporting, pop_keyboard_flags, push_keyboard_flags,
};

/// Takes and undoes one step. Tests record them instead.
pub(super) trait TerminalOperations: Send {
    fn take(&mut self, step: TerminalStep, settings: &TerminalSettings) -> io::Result<()>;
    fn undo(&mut self, step: TerminalStep, settings: &TerminalSettings) -> io::Result<()>;
}

/// The real terminal, through crossterm and one writer.
pub(super) struct CrosstermOperations<W> {
    writer: W,
}

impl<W: Write + Send> CrosstermOperations<W> {
    pub(super) const fn new(writer: W) -> Self {
        Self { writer }
    }
}

impl<W: Write + Send> TerminalOperations for CrosstermOperations<W> {
    fn take(&mut self, step: TerminalStep, settings: &TerminalSettings) -> io::Result<()> {
        let writer = &mut self.writer;
        match step {
            TerminalStep::RawMode => enable_raw_mode(),
            TerminalStep::AlternateScreen => execute(writer, EnterAlternateScreen),
            TerminalStep::HiddenCursor => execute(writer, Hide),
            TerminalStep::Paste => enable_paste_reporting(writer).map_err(into_cause),
            TerminalStep::Focus => enable_focus_reporting(writer).map_err(into_cause),
            TerminalStep::KeyboardFlags => {
                push_keyboard_flags(writer, settings.keyboard_flags).map_err(into_cause)
            }
            TerminalStep::App => settings.app_step.map_or(Ok(()), |app| (app.enter)(writer)),
        }
    }

    fn undo(&mut self, step: TerminalStep, settings: &TerminalSettings) -> io::Result<()> {
        let writer = &mut self.writer;
        match step {
            TerminalStep::RawMode => disable_raw_mode(),
            TerminalStep::AlternateScreen => execute(writer, LeaveAlternateScreen),
            TerminalStep::HiddenCursor => execute(writer, Show),
            TerminalStep::Paste => disable_paste_reporting(writer).map_err(into_cause),
            TerminalStep::Focus => disable_focus_reporting(writer).map_err(into_cause),
            TerminalStep::KeyboardFlags => pop_keyboard_flags(writer).map_err(into_cause),
            TerminalStep::App => settings.app_step.map_or(Ok(()), |app| (app.leave)(writer)),
        }
    }
}

fn execute(writer: &mut impl Write, command: impl Command) -> io::Result<()> {
    writer.execute(command).map(|_| ())
}

/// The cause inside an error of [`crate::keyboard`], so that
/// [`TermError::Enter`] does not name the failure twice.
fn into_cause(error: TermError) -> io::Error {
    match error {
        TermError::Write { source } => source,
        other => io::Error::other(other),
    }
}
```

Create `crates/avandar-tui-term/src/guard/session.rs`:

```rust
//! One guard's steps: which are in force, taking them and undoing them.

use std::io;

use super::operations::TerminalOperations;
use super::plan::{PlatformRules, STEP_ORDER, plan_steps};
use super::{GuardReport, SkipReason, SkippedStep, TerminalSettings, TerminalStep};
use crate::error::{StepFailure, TermError};

/// What a guard holds, and how to give it back.
pub(super) struct Session {
    operations: Box<dyn TerminalOperations>,
    settings: TerminalSettings,
    rules: PlatformRules,
    /// Steps in force, in the order they were taken.
    active_steps: Vec<TerminalStep>,
    skipped_steps: Vec<SkippedStep>,
    /// Something was taken since the cursor was last shown. ratatui hides it
    /// while drawing, so it is shown whether or not hiding it was asked for.
    is_cursor_due: bool,
}

impl Session {
    pub(super) fn new(
        operations: Box<dyn TerminalOperations>,
        settings: TerminalSettings,
        rules: PlatformRules,
    ) -> Self {
        Self {
            operations,
            settings,
            rules,
            active_steps: Vec::new(),
            skipped_steps: Vec::new(),
            is_cursor_due: false,
        }
    }

    /// Whether any step is in force.
    pub(super) const fn is_held(&self) -> bool {
        !self.active_steps.is_empty()
    }

    /// Whether every step the settings ask for is in force.
    pub(super) fn is_complete(&self) -> bool {
        let (planned_steps, _) = plan_steps(&self.settings, self.rules);
        self.is_held()
            && planned_steps
                .iter()
                .all(|&step| self.is_active(step) || self.was_refused(step))
    }

    pub(super) fn report(&self) -> GuardReport {
        GuardReport {
            active_steps: self.active_steps.clone(),
            skipped_steps: self.skipped_steps.clone(),
        }
    }

    /// Takes every step that is not in force. When one fails, everything is
    /// undone.
    pub(super) fn take_steps(&mut self) -> Result<(), TermError> {
        let (planned_steps, skipped_steps) = plan_steps(&self.settings, self.rules);
        self.skipped_steps = skipped_steps;
        for step in planned_steps {
            if self.is_active(step) {
                continue;
            }
            match self.take_step(step) {
                Ok(()) => {}
                Err(error) if step == TerminalStep::KeyboardFlags => {
                    self.skipped_steps.push(SkippedStep {
                        step,
                        reason: SkipReason::Refused {
                            message: error.to_string(),
                        },
                    });
                }
                Err(source) => {
                    return Err(TermError::Enter {
                        step,
                        source,
                        rollback_failures: self.undo_steps(),
                    });
                }
            }
        }
        Ok(())
    }

    /// Undoes every step in force, in the reverse of [`STEP_ORDER`]. One that
    /// fails stays in force and is returned, and the others are still undone.
    pub(super) fn undo_steps(&mut self) -> Vec<StepFailure> {
        let mut failures = Vec::new();
        for &step in STEP_ORDER.iter().rev() {
            let is_due =
                self.is_active(step) || (step == TerminalStep::HiddenCursor && self.is_cursor_due);
            if is_due && let Err(source) = self.undo_step(step) {
                failures.push(StepFailure { step, source });
            }
        }
        failures
    }

    fn take_step(&mut self, step: TerminalStep) -> io::Result<()> {
        let is_armed_early = self.rules.is_armed_early(step);
        if is_armed_early {
            self.active_steps.push(step);
        }
        self.operations.take(step, &self.settings)?;
        if !is_armed_early {
            self.active_steps.push(step);
        }
        self.is_cursor_due = true;
        Ok(())
    }

    fn undo_step(&mut self, step: TerminalStep) -> io::Result<()> {
        let result = self.operations.undo(step, &self.settings);
        if result.is_ok() {
            self.active_steps.retain(|&active_step| active_step != step);
            if step == TerminalStep::HiddenCursor {
                self.is_cursor_due = false;
            }
        } else if !self.is_active(step) {
            self.active_steps.push(step);
        }
        result
    }

    fn is_active(&self, step: TerminalStep) -> bool {
        self.active_steps.contains(&step)
    }

    fn was_refused(&self, step: TerminalStep) -> bool {
        self.skipped_steps
            .iter()
            .any(|skipped| skipped.step == step)
    }
}
```

Create `crates/avandar-tui-term/src/guard/active.rs`:

```rust
//! The sessions of every guard in the process, of which at most one holds steps.

use std::sync::{Mutex, MutexGuard, PoisonError};

use super::session::Session;
use crate::error::{StepFailure, TermError};

/// Names one guard's session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct SessionId(u64);

struct Sessions {
    last_id: u64,
    /// One for each guard that was not dropped. At most one holds steps.
    entries: Vec<(SessionId, Session)>,
}

static SESSIONS: Mutex<Sessions> = Mutex::new(Sessions {
    last_id: 0,
    entries: Vec::new(),
});

/// A writer that panicked poisons the lock, and the drop that follows still has
/// steps to undo.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Adds a session that holds nothing yet.
pub(super) fn register_session(session: Session) -> SessionId {
    let mut sessions = lock(&SESSIONS);
    sessions.last_id += 1;
    let session_id = SessionId(sessions.last_id);
    sessions.entries.push((session_id, session));
    session_id
}

/// Undoes what the session still holds and forgets it.
pub(super) fn remove_session(session_id: SessionId) {
    let _ = undo_steps(session_id);
    let mut sessions = lock(&SESSIONS);
    let position = sessions
        .entries
        .iter()
        .position(|(entry_id, _)| *entry_id == session_id);
    let removed_session = position.map(|index| sessions.entries.swap_remove(index));
    // The app's writer is dropped after the lock is free.
    drop(sessions);
    drop(removed_session);
}

/// Calls `use_session` with one session, unless its guard was dropped.
pub(super) fn with_session<T>(
    session_id: SessionId,
    use_session: impl FnOnce(&mut Session) -> T,
) -> Option<T> {
    lock(&SESSIONS)
        .entries
        .iter_mut()
        .find(|(entry_id, _)| *entry_id == session_id)
        .map(|(_, session)| use_session(session))
}

/// Takes the session's steps. Does nothing when they are in force.
pub(super) fn take_steps(session_id: SessionId) -> Result<(), TermError> {
    let mut sessions = lock(&SESSIONS);
    let is_held_elsewhere = sessions
        .entries
        .iter()
        .any(|(entry_id, session)| *entry_id != session_id && session.is_held());
    if is_held_elsewhere {
        return Err(TermError::AlreadyActive);
    }
    sessions
        .entries
        .iter_mut()
        .find(|(entry_id, _)| *entry_id == session_id)
        .map_or(Ok(()), |(_, session)| take_session_steps(session))
}

fn take_session_steps(session: &mut Session) -> Result<(), TermError> {
    if session.is_complete() {
        return Ok(());
    }
    session.take_steps()
}

/// Undoes the session's steps and returns what could not be undone.
pub(super) fn undo_steps(session_id: SessionId) -> Vec<StepFailure> {
    with_session(session_id, |session| {
        if session.is_held() {
            session.undo_steps()
        } else {
            Vec::new()
        }
    })
    .unwrap_or_default()
}
```

- [ ] **Step 5: The guard itself**

Replace all of `crates/avandar-tui-term/src/guard.rs` with:

```rust
//! One guard for every mode an app sets.
//!
//! ```no_run
//! use avandar_tui_term::guard::{TerminalGuard, TerminalSettings};
//! use avandar_tui_term::screen::ScreenChoice;
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let mut guard = TerminalGuard::enter(ScreenChoice::Stdout, &TerminalSettings::full_screen())?;
//! // The app draws and reads keys here.
//! guard.restore()?;
//! println!("done");
//! # Ok(())
//! # }
//! ```
//!
//! Dropping the guard restores too. Calling `restore` is how an app learns that
//! something could not be undone. An app that ends with [`std::process::exit`]
//! has to call it, because nothing is dropped then.
//!
//! **Around a child program:** `restore`, run it, `resume`, then ratatui's
//! `Terminal::resize` with the current size, which repaints everything.
//! `Terminal::clear` would ask the terminal where its cursor is, and that answer
//! can take the app's next key with it.

use std::io::Write;

use crate::error::TermError;
use crate::screen::{ScreenChoice, TerminalOutput};

mod active;
mod operations;
mod plan;
#[cfg(test)]
pub(crate) mod recording;
mod session;
mod settings;
#[cfg(test)]
mod tests;

use active::SessionId;
use operations::{CrosstermOperations, TerminalOperations};
use plan::{CURRENT_RULES, PlatformRules};
use session::Session;

pub use settings::{AppStepFunction, TerminalSettings, TerminalStep};

/// Why a step the app asked for was not taken.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SkipReason {
    /// This platform has no such mode.
    Unsupported,
    /// The platform always behaves this way.
    AlwaysOn,
    /// The keyboard flags could not be pushed. Never fatal.
    Refused {
        /// Why, in the system's words.
        message: String,
    },
}

/// A step that was asked for and skipped.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SkippedStep {
    /// The step.
    pub step: TerminalStep,
    /// Why it was not taken.
    pub reason: SkipReason,
}

/// What a guard is holding.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct GuardReport {
    /// Steps in force now, in the order they were taken.
    pub active_steps: Vec<TerminalStep>,
    /// Steps that were asked for and are not in force on this platform.
    pub skipped_steps: Vec<SkippedStep>,
}

/// Holds the terminal, and gives it back on [`restore`](Self::restore) and on
/// drop. `Send`, so an app may hold it on any thread.
///
/// One guard holds steps in a process at a time. One that was restored does not
/// count, so a prompt may enter its own while a session is restored.
#[must_use = "dropping the guard gives the terminal back"]
#[derive(Debug)]
pub struct TerminalGuard {
    /// `None` for a guard that never holds anything.
    session_id: Option<SessionId>,
}

impl TerminalGuard {
    /// Opens `choice` and takes every step in `settings`.
    ///
    /// # Errors
    ///
    /// - [`TermError::NoTerminal`] when `choice` is not a terminal.
    /// - [`TermError::AlreadyActive`] while another guard holds steps.
    /// - [`TermError::Enter`] when a step fails. The steps before it were
    ///   undone.
    pub fn enter(choice: ScreenChoice, settings: &TerminalSettings) -> Result<Self, TermError> {
        let output = TerminalOutput::open(choice)?;
        if !output.is_terminal() {
            return Err(TermError::NoTerminal {
                choice,
                source: None,
            });
        }
        Self::enter_with(output, settings)
    }

    /// The same over a writer the app made. It is not checked for being a
    /// terminal.
    ///
    /// # Errors
    ///
    /// - [`TermError::AlreadyActive`] while another guard holds steps.
    /// - [`TermError::Enter`] when a step fails. The steps before it were
    ///   undone.
    pub fn enter_with(
        writer: impl Write + Send + 'static,
        settings: &TerminalSettings,
    ) -> Result<Self, TermError> {
        Self::enter_operations(CrosstermOperations::new(writer), settings, CURRENT_RULES)
    }

    /// A guard that holds nothing and never will, for an app's own tests.
    pub const fn inactive() -> Self {
        Self { session_id: None }
    }

    fn enter_operations(
        operations: impl TerminalOperations + 'static,
        settings: &TerminalSettings,
        rules: PlatformRules,
    ) -> Result<Self, TermError> {
        let session = Session::new(Box::new(operations), *settings, rules);
        // The guard exists before the first step, so its drop undoes what a
        // panicking writer left.
        let mut guard = Self {
            session_id: Some(active::register_session(session)),
        };
        guard.resume()?;
        Ok(guard)
    }

    /// Undoes every step in reverse. Every step is tried. Calling it again
    /// tries only what failed, and does nothing when nothing did.
    ///
    /// # Errors
    ///
    /// [`TermError::Restore`] with every step that could not be undone. They
    /// stay in force, and the drop tries them again.
    pub fn restore(&mut self) -> Result<(), TermError> {
        let failures = self.session_id.map(active::undo_steps).unwrap_or_default();
        if failures.is_empty() {
            Ok(())
        } else {
            Err(TermError::Restore { failures })
        }
    }

    /// Takes the same steps again after `restore`. Does nothing while they are in
    /// force.
    ///
    /// # Errors
    ///
    /// - [`TermError::AlreadyActive`] while another guard holds steps.
    /// - [`TermError::Enter`] when a step fails. The steps before it were
    ///   undone.
    pub fn resume(&mut self) -> Result<(), TermError> {
        self.session_id.map_or(Ok(()), active::take_steps)
    }

    /// Whether any step is in force.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.session_id
            .and_then(|session_id| active::with_session(session_id, |session| session.is_held()))
            .unwrap_or(false)
    }

    /// Which steps are in force, and which were asked for and skipped.
    #[must_use]
    pub fn report(&self) -> GuardReport {
        self.session_id
            .and_then(|session_id| active::with_session(session_id, |session| session.report()))
            .unwrap_or_default()
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        if let Some(session_id) = self.session_id {
            active::remove_session(session_id);
        }
    }
}
```

- [ ] **Step 6: See them pass**

Run: `cargo test -p avandar-tui-term`

Expected: PASS, 37 tests and 1 documentation test.

- [ ] **Step 7: Commit**

```sh
git add crates/avandar-tui-term
git commit -m "feat(term): hold the terminal and give it back in reverse"
```

### Task 6: Pastes while the guard is held, and the mouse

**Files:**

- Modify: `crates/avandar-tui-term/Cargo.toml`, `crates/avandar-tui-term/src/guard.rs`, `crates/avandar-tui-term/src/guard/settings.rs`, `crates/avandar-tui-term/src/guard/plan.rs`, `crates/avandar-tui-term/src/guard/session.rs`, `crates/avandar-tui-term/src/guard/operations.rs`
- Test: `crates/avandar-tui-term/src/guard/tests/paste.rs`, `crates/avandar-tui-term/src/guard/tests.rs`, `crates/avandar-tui-term/src/guard/tests/settings.rs`, `crates/avandar-tui-term/src/guard/tests/bytes.rs`

- [ ] **Step 1: The feature and the failing tests**

In `crates/avandar-tui-term/Cargo.toml`, replace:

```toml
[dependencies]
crossterm.workspace = true
```

with:

```toml
[features]
default = []
mouse = ["dep:ratatui-mouse"]

[dependencies]
crossterm.workspace = true
ratatui-mouse = { workspace = true, optional = true }
```

Create `crates/avandar-tui-term/src/guard/tests/paste.rs`:

```rust
//! Turning whole pastes on and off while the guard is held.

use super::*;

fn enter_without_paste(recording: &Recording, rules: PlatformRules) -> TerminalGuard {
    let settings = TerminalSettings::full_screen().without_step(TerminalStep::Paste);
    let guard = recording.enter_on(&settings, rules).unwrap();
    recording.take_events();
    guard
}

#[test]
fn turning_pastes_on_writes_at_once_and_is_undone_like_any_other_step() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let mut guard = enter_without_paste(&recording, UNIX_RULES);
    guard.set_paste_enabled(true).unwrap();
    guard.set_paste_enabled(true).unwrap();
    assert_eq!(recording.take_events(), ["+paste reporting"]);
    assert_eq!(
        guard.report().active_steps.last(),
        Some(&TerminalStep::Paste)
    );

    guard.restore().unwrap();
    assert_eq!(recording.take_events()[0], "-paste reporting");
    guard.resume().unwrap();
    assert!(
        recording
            .take_events()
            .contains(&"+paste reporting".to_owned())
    );

    guard.set_paste_enabled(false).unwrap();
    guard.set_paste_enabled(false).unwrap();
    assert_eq!(recording.take_events(), ["-paste reporting"]);
}

#[test]
fn a_restored_guard_remembers_it_for_resume_and_writes_nothing() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let mut guard = enter_without_paste(&recording, UNIX_RULES);
    guard.restore().unwrap();
    recording.take_events();
    guard.set_paste_enabled(true).unwrap();
    assert_eq!(recording.take_events(), Vec::<String>::new());
    guard.resume().unwrap();
    assert!(
        recording
            .take_events()
            .contains(&"+paste reporting".to_owned())
    );
}

#[test]
fn a_failed_write_is_an_error_and_restore_still_turns_pastes_off() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let mut guard = enter_without_paste(&recording, UNIX_RULES);
    recording.fail_takes(&[TerminalStep::Paste]);
    assert!(matches!(
        guard.set_paste_enabled(true),
        Err(TermError::Write { .. })
    ));
    assert!(guard.report().active_steps.contains(&TerminalStep::Paste));
    recording.take_events();
    guard.restore().unwrap();
    assert_eq!(recording.take_events()[0], "-paste reporting");
}

#[test]
fn windows_lists_it_as_skipped_while_it_is_wanted() {
    let _terminal = lock_terminal();
    let recording = Recording::default();
    let mut guard = enter_without_paste(&recording, WINDOWS_RULES);
    assert_eq!(guard.report().skipped_steps, []);
    guard.set_paste_enabled(true).unwrap();
    guard.set_paste_enabled(true).unwrap();
    assert_eq!(recording.take_events(), Vec::<String>::new());
    assert_eq!(
        guard.report().skipped_steps,
        [SkippedStep {
            step: TerminalStep::Paste,
            reason: SkipReason::Unsupported,
        }]
    );
    guard.set_paste_enabled(false).unwrap();
    assert_eq!(guard.report().skipped_steps, []);
}
```

In `crates/avandar-tui-term/src/guard/tests.rs`, replace:

```rust
mod bytes;
```

with:

```rust
mod bytes;
mod paste;
```

In `crates/avandar-tui-term/src/guard/tests.rs`, replace:

```rust
    guard.resume().unwrap();
    assert!(!guard.is_active());
```

with:

```rust
    guard.resume().unwrap();
    guard.set_paste_enabled(true).unwrap();
    assert!(!guard.is_active());
```

Append to `crates/avandar-tui-term/src/guard/tests/settings.rs`:

```rust
#[cfg(feature = "mouse")]
#[test]
fn the_mouse_comes_after_the_keyboard_flags_and_is_never_undone_untried_on_windows() {
    let settings = TerminalSettings::full_screen()
        .with_step(TerminalStep::Mouse)
        .with_step(TerminalStep::KeyboardFlags);
    let steps = list_steps(&settings);
    assert_eq!(
        steps[steps.len() - 2..],
        [TerminalStep::KeyboardFlags, TerminalStep::Mouse]
    );
    assert!(UNIX_RULES.is_armed_early(TerminalStep::Mouse));
    assert!(!WINDOWS_RULES.is_armed_early(TerminalStep::Mouse));

    let _terminal = lock_terminal();
    let recording = Recording::default();
    recording.fail_takes(&[TerminalStep::Mouse]);
    recording.enter_on(&settings, WINDOWS_RULES).unwrap_err();
    let events = recording.take_events();
    assert!(
        !events.contains(&"-mouse reporting".to_owned()),
        "{events:?}"
    );
    recording.enter_on(&settings, UNIX_RULES).unwrap_err();
    assert!(
        recording
            .take_events()
            .contains(&"-mouse reporting".to_owned())
    );
}
```

Append to `crates/avandar-tui-term/src/guard/tests/bytes.rs`:

```rust
#[cfg(feature = "mouse")]
#[test]
fn the_mouse_step_is_the_one_of_ratatui_mouse() {
    let _terminal = lock_terminal();
    let bytes = SharedBytes::default();
    let settings = TerminalSettings::inline_prompt()
        .without_step(TerminalStep::RawMode)
        .without_step(TerminalStep::Paste)
        .with_step(TerminalStep::Mouse);
    let guard = TerminalGuard::enter_with(bytes.clone(), &settings).unwrap();
    assert_eq!(
        bytes.take().as_bytes(),
        ratatui_mouse::ENABLE_MOUSE_REPORTING
    );
    drop(guard);
    let undone = bytes.take();
    assert!(
        undone
            .as_bytes()
            .starts_with(ratatui_mouse::DISABLE_MOUSE_REPORTING)
    );
}
```

- [ ] **Step 2: See them fail**

Run: `cargo test -p avandar-tui-term --all-features`

Expected: FAIL with ``no method named `set_paste_enabled` `` and ``no variant or associated item named `Mouse` ``. In `Cargo.lock` the package depends on `ratatui-mouse` too.

- [ ] **Step 3: The mouse step**

On Windows crossterm saves the console mode when mouse input starts, and turning it off without having turned it on is an error. So there the step counts only once it was taken.

In `crates/avandar-tui-term/src/guard/settings.rs`, replace:

```rust
    KeyboardFlags,
```

with:

```rust
    KeyboardFlags,
    /// Clicks, drags and the wheel are events, set by `ratatui-mouse`.
    #[cfg(feature = "mouse")]
    Mouse,
```

In `crates/avandar-tui-term/src/guard/settings.rs`, replace:

```rust
            Self::KeyboardFlags => "keyboard flags",
```

with:

```rust
            Self::KeyboardFlags => "keyboard flags",
            #[cfg(feature = "mouse")]
            Self::Mouse => "mouse reporting",
```

In `crates/avandar-tui-term/src/guard/plan.rs`, replace:

```rust
//! Undoing is the exact reverse. Keyboard flags depend on it: they have a stack
//! for each screen, so they are taken off before the alternate screen is left.
```

with:

```rust
//! Undoing is the exact reverse. Two steps depend on it. On Windows crossterm
//! saves the console mode when mouse capture starts and puts it back when it
//! stops, and with raw mode already on, that saved mode is a raw one. And
//! keyboard flags have a stack for each screen, so they are taken off before
//! the alternate screen is left.
```

In `crates/avandar-tui-term/src/guard/plan.rs`, replace:

```rust
    TerminalStep::KeyboardFlags,
```

with:

```rust
    TerminalStep::KeyboardFlags,
    #[cfg(feature = "mouse")]
    TerminalStep::Mouse,
```

In `crates/avandar-tui-term/src/guard/plan.rs`, replace:

```rust
    late_steps: &[],
```

with:

```rust
    // Turning the mouse off without having turned it on is an error there.
    late_steps: &[
        #[cfg(feature = "mouse")]
        TerminalStep::Mouse,
    ],
```

In `crates/avandar-tui-term/src/guard/operations.rs`, replace:

```rust
use crossterm::{Command, ExecutableCommand};
```

with:

```rust
use crossterm::{Command, ExecutableCommand};
#[cfg(feature = "mouse")]
use ratatui_mouse::MouseError;
```

In `crates/avandar-tui-term/src/guard/operations.rs`, replace:

```rust
            }
            TerminalStep::App => settings.app_step.map_or(Ok(()), |app| (app.enter)(writer)),
```

with:

```rust
            }
            #[cfg(feature = "mouse")]
            TerminalStep::Mouse => {
                ratatui_mouse::enable_mouse_reporting(writer).map_err(into_mouse_cause)
            }
            TerminalStep::App => settings.app_step.map_or(Ok(()), |app| (app.enter)(writer)),
```

In `crates/avandar-tui-term/src/guard/operations.rs`, replace:

```rust
            TerminalStep::KeyboardFlags => pop_keyboard_flags(writer).map_err(into_cause),
```

with:

```rust
            TerminalStep::KeyboardFlags => pop_keyboard_flags(writer).map_err(into_cause),
            #[cfg(feature = "mouse")]
            TerminalStep::Mouse => {
                ratatui_mouse::disable_mouse_reporting(writer).map_err(into_mouse_cause)
            }
```

In `crates/avandar-tui-term/src/guard/operations.rs`, replace:

```rust
        other => io::Error::other(other),
    }
}
```

with:

```rust
        other => io::Error::other(other),
    }
}

/// The same for the mouse step.
#[cfg(feature = "mouse")]
fn into_mouse_cause(error: MouseError) -> io::Error {
    match error {
        MouseError::EnableReporting(source) | MouseError::DisableReporting(source) => source,
        other => io::Error::other(other),
    }
}
```

- [ ] **Step 4: The switch for pastes**

In `crates/avandar-tui-term/src/guard/session.rs`, replace:

```rust

    fn take_step(&mut self, step: TerminalStep) -> io::Result<()> {
```

with:

```rust

    /// Remembers whether pastes are wanted, and changes it now if the guard
    /// holds the terminal.
    pub(super) fn set_paste_enabled(&mut self, is_enabled: bool) -> io::Result<()> {
        let step = TerminalStep::Paste;
        self.settings = if is_enabled {
            self.settings.with_step(step)
        } else {
            self.settings.without_step(step)
        };
        if let Some(reason) = self.rules.skip_reason(step) {
            self.skipped_steps.retain(|skipped| skipped.step != step);
            if is_enabled {
                self.skipped_steps.push(SkippedStep { step, reason });
            }
            return Ok(());
        }
        if !self.is_held() || self.is_active(step) == is_enabled {
            return Ok(());
        }
        if is_enabled {
            self.take_step(step)
        } else {
            self.undo_step(step)
        }
    }

    fn take_step(&mut self, step: TerminalStep) -> io::Result<()> {
```

In `crates/avandar-tui-term/src/guard.rs`, replace:

```rust

    /// Whether any step is in force.
```

with:

```rust

    /// Turns [`TerminalStep::Paste`] on or off while the guard is held, and
    /// remembers it for `resume`. The guard undoes it like any other step.
    /// Asking for what is already so writes nothing.
    ///
    /// # Errors
    ///
    /// [`TermError::Write`]. Turning it on counts as in force even then, so
    /// that `restore` still turns it off.
    pub fn set_paste_enabled(&mut self, is_enabled: bool) -> Result<(), TermError> {
        self.session_id
            .and_then(|session_id| {
                active::with_session(session_id, |session| session.set_paste_enabled(is_enabled))
            })
            .unwrap_or(Ok(()))
            .map_err(|source| TermError::Write { source })
    }

    /// Whether any step is in force.
```

- [ ] **Step 5: See them pass, with and without the feature**

Run: `cargo test -p avandar-tui-term --all-features`

Expected: PASS, 43 tests and 1 documentation test.

Run: `cargo test -p avandar-tui-term`

Expected: PASS, 41 tests and 1 documentation test.

- [ ] **Step 6: Commit**

```sh
git add Cargo.lock crates/avandar-tui-term
git commit -m "feat(term): report the mouse and switch pastes while running"
```

### Task 7: Panics

**Files:**

- Create: `crates/avandar-tui-term/src/panic.rs`, `crates/avandar-tui-term/src/panic/records.rs`, `crates/avandar-tui-term/src/panic/response.rs`, `crates/avandar-tui-term/README.md`
- Modify: `crates/avandar-tui-term/src/guard/active.rs`, `crates/avandar-tui-term/src/guard.rs`, `crates/avandar-tui-term/src/lib.rs`
- Test: `crates/avandar-tui-term/src/panic/tests.rs`

- [ ] **Step 1: The failing tests**

In `crates/avandar-tui-term/src/lib.rs`, replace:

```rust
pub mod keyboard;
```

with:

```rust
pub mod keyboard;
pub mod panic;
```

Create `crates/avandar-tui-term/src/panic/tests.rs`:

```rust
//! The real hook over a recorded terminal, one test at a time, because the hook
//! belongs to the whole process.

use std::panic::{self, AssertUnwindSafe, catch_unwind};
use std::sync::mpsc;
use std::thread;

use super::response::{PanicResponse, choose_response, respond_to_panic};
use super::*;
use crate::guard::recording::{Recording, lock_terminal};
use crate::guard::{TerminalGuard, TerminalSettings, TerminalStep};

const PREVIOUS_HOOK: &str = "previous hook";

/// Runs `test` with the hook installed over one that records its calls, and
/// puts back the hook that was there.
fn with_hook(test: impl FnOnce(&Recording)) {
    let _terminal = lock_terminal();
    drop(take_background_panics());
    let recording = Recording::default();
    let calls = recording.clone();
    let outer_hook = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        respond_to_panic(info);
        calls.record(PREVIOUS_HOOK);
    }));
    let outcome = catch_unwind(AssertUnwindSafe(|| test(&recording)));
    drop(panic::take_hook());
    panic::set_hook(outer_hook);
    if let Err(payload) = outcome {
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

#[test]
fn the_app_step_is_left_first_and_again_when_it_failed_in_the_hook() {
    with_hook(|recording| {
        let settings = TerminalSettings::full_screen()
            .without_step(TerminalStep::Paste)
            .with_app_step(
                |writer| writer.write_all(b"enter"),
                |writer| writer.write_all(b"leave"),
            );
        let left = ["-the app's own step", "leave"];
        let guard = recording.enter(&settings).unwrap();
        recording.take_events();
        recording.fail_undos(&[TerminalStep::App]);
        panic_here("with an app step");
        let expected = [&left[..], &UNDONE[..], &[PREVIOUS_HOOK]].concat();
        assert_eq!(recording.take_events(), expected);

        recording.fail_undos(&[]);
        drop(guard);
        assert_eq!(recording.take_events(), left);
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
    panic_here("once");
    drop(panic::take_hook());
    panic::set_hook(outer_hook);
    assert_eq!(recording.take_events(), [PREVIOUS_HOOK]);
}
```

- [ ] **Step 2: See them fail**

Run: `cargo test -p avandar-tui-term --all-features`

Expected: FAIL with ``file not found for module `panic` ``.

- [ ] **Step 3: Remember whose terminal it is**

The hook runs on the thread that panicked, maybe while a guard is at work. So the owner and the kept panics have a lock of their own, under which nothing slow and no code of the app runs.

In `crates/avandar-tui-term/src/guard/active.rs`, replace:

```rust
//! The sessions of every guard in the process, of which at most one holds steps.

use std::sync::{Mutex, MutexGuard, PoisonError};
```

with:

```rust
//! What the guards, the panic hook and every thread share.
//!
//! There are two locks. Terminal writes and the app's own step run under the
//! first, so the hook only tries it. Nothing slow and no app code runs under
//! the second, so a thread that panics can always tell whose terminal it is.

use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};
use std::thread::{self, ThreadId};
```

In `crates/avandar-tui-term/src/guard/active.rs`, replace:

```rust
use crate::error::{StepFailure, TermError};
```

with:

```rust
use crate::error::{StepFailure, TermError};
use crate::panic::{BackgroundPanic, MAX_BACKGROUND_PANICS};
```

In `crates/avandar-tui-term/src/guard/active.rs`, replace:

```rust

static SESSIONS: Mutex<Sessions> = Mutex::new(Sessions {
```

with:

```rust

struct Ownership {
    /// The thread whose panic restores the terminal, while a guard holds it.
    owner: Option<ThreadId>,
    background_panics: Vec<BackgroundPanic>,
}

static SESSIONS: Mutex<Sessions> = Mutex::new(Sessions {
```

In `crates/avandar-tui-term/src/guard/active.rs`, replace:

```rust
    entries: Vec::new(),
```

with:

```rust
    entries: Vec::new(),
});

static OWNERSHIP: Mutex<Ownership> = Mutex::new(Ownership {
    owner: None,
    background_panics: Vec::new(),
```

In `crates/avandar-tui-term/src/guard/active.rs`, replace:

```rust
    let removed_session = position.map(|index| sessions.entries.swap_remove(index));
```

with:

```rust
    let removed_session = position.map(|index| sessions.entries.swap_remove(index));
    if removed_session
        .as_ref()
        .is_some_and(|(_, session)| session.is_held())
    {
        set_owner(None);
    }
```

In `crates/avandar-tui-term/src/guard/active.rs`, replace:

```rust
/// Takes the session's steps. Does nothing when they are in force.
```

with:

```rust
/// Takes the session's steps and makes this thread the owner. Does nothing when
/// they are in force.
```

In `crates/avandar-tui-term/src/guard/active.rs`, replace:

```rust
    session.take_steps()
```

with:

```rust
    set_owner(Some(thread::current().id()));
    let result = session.take_steps();
    clear_owner_unless_held(session);
    result
```

In `crates/avandar-tui-term/src/guard/active.rs`, replace:

```rust
        if session.is_held() {
            session.undo_steps()
        } else {
            Vec::new()
        }
```

with:

```rust
        if !session.is_held() {
            return Vec::new();
        }
        let failures = session.undo_steps();
        clear_owner_unless_held(session);
        failures
```

In `crates/avandar-tui-term/src/guard/active.rs`, replace:

```rust
    .unwrap_or_default()
}
```

with:

```rust
    .unwrap_or_default()
}

/// Undoes the steps of whichever guard holds them, for the panic hook. Does
/// nothing when a guard is at work: its drop follows and does it.
pub fn try_undo_active_steps() {
    let mut sessions = match SESSIONS.try_lock() {
        Ok(sessions) => sessions,
        Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
        Err(TryLockError::WouldBlock) => return,
    };
    for (_, session) in &mut sessions.entries {
        if session.is_held() {
            let _ = session.undo_steps();
            clear_owner_unless_held(session);
        }
    }
}

/// The thread whose panic restores the terminal, or `None` with no guard
/// active.
pub fn find_owner() -> Option<ThreadId> {
    lock(&OWNERSHIP).owner
}

/// Makes `thread_id` the owner if a guard is active, and says whether one is.
pub fn claim_ownership(thread_id: ThreadId) -> bool {
    let mut ownership = lock(&OWNERSHIP);
    let is_guard_active = ownership.owner.is_some();
    if is_guard_active {
        ownership.owner = Some(thread_id);
    }
    is_guard_active
}

/// Keeps a background panic until it is taken, up to the limit.
pub fn keep_background_panic(background_panic: BackgroundPanic) {
    let mut ownership = lock(&OWNERSHIP);
    if ownership.background_panics.len() < MAX_BACKGROUND_PANICS {
        ownership.background_panics.push(background_panic);
    }
}

/// Takes the background panics kept so far, oldest first.
pub fn take_background_panics() -> Vec<BackgroundPanic> {
    std::mem::take(&mut lock(&OWNERSHIP).background_panics)
}

fn set_owner(owner: Option<ThreadId>) {
    lock(&OWNERSHIP).owner = owner;
}

fn clear_owner_unless_held(session: &Session) {
    if !session.is_held() {
        set_owner(None);
    }
}
```

- [ ] **Step 4: The hook, and what it keeps**

Create `crates/avandar-tui-term/src/panic.rs`:

```rust
//! A panic hook that gives the terminal back before the message prints, and
//! only for the thread that has it.
//!
//! Rust runs the hook on the thread that panicked, before `catch_unwind` or a
//! `JoinHandle` turns the panic into a value. A hook that always restored would
//! take a live screen down for a background panic the app is about to handle.
//! So [`install_panic_hook`] restores only for the thread that entered the
//! guard, or claimed the terminal with [`claim_terminal_for_current_thread`].
//! What panicked elsewhere is kept for [`take_background_panics`].
//!
//! `ratatui::init` installs a hook of its own, which restores for every thread
//! and stays for good. A process that uses this one does not also call it.

use std::sync::Once;
use std::thread;

use crate::guard::active;

mod records;
mod response;
#[cfg(test)]
mod tests;

pub use records::{BackgroundPanic, MAX_BACKGROUND_PANICS};

/// Installs the hook. Later calls do nothing.
///
/// Call it after the app's own hooks and before the first
/// [`TerminalGuard::enter`](crate::guard::TerminalGuard::enter): it then
/// restores, and the app's hooks log and print on a normal screen. Each of them
/// still runs once for every panic, on every thread.
///
/// # Panics
///
/// On a thread that is panicking, where a hook cannot be changed.
pub fn install_panic_hook() {
    static INSTALLED: Once = Once::new();
    INSTALLED.call_once(|| {
        let previous_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            response::respond_to_panic(info);
            previous_hook(info);
        }));
    });
}

/// Makes the calling thread the one whose panic restores the terminal. Returns
/// whether a guard is active.
///
/// For an app that enters the guard on one thread and runs its interface on
/// another. It holds until another claim, `enter` or `resume`.
#[expect(
    clippy::must_use_candidate,
    reason = "it is called for what it does, often on every pass"
)]
pub fn claim_terminal_for_current_thread() -> bool {
    active::claim_ownership(thread::current().id())
}

/// Takes the background panics so far, oldest first. When it is not empty the
/// frame has foreign text in it: repaint with ratatui's `Terminal::resize`.
/// Works after the guard is gone too.
#[must_use = "a background panic is lost once it is taken"]
pub fn take_background_panics() -> Vec<BackgroundPanic> {
    active::take_background_panics()
}
```

Create `crates/avandar-tui-term/src/panic/response.rs`:

```rust
//! What the hook does before it calls the one that was there.

use std::panic::PanicHookInfo;
use std::thread::{self, ThreadId};

use super::records::BackgroundPanic;
use crate::guard::active;

/// What a panic asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PanicResponse {
    /// The thread that has the terminal panicked: give it back.
    Restore,
    /// Another one did: keep a record, and leave the screen alone.
    Record,
    /// No guard is active: nothing of ours is at stake.
    Nothing,
}

/// Decides by the thread that owns the terminal, which is `None` with no guard
/// active, and the one that panicked.
pub(super) fn choose_response(owner: Option<ThreadId>, panicked: ThreadId) -> PanicResponse {
    match owner {
        None => PanicResponse::Nothing,
        Some(owner) if owner == panicked => PanicResponse::Restore,
        Some(_) => PanicResponse::Record,
    }
}

/// The hook without the previous hook. It writes nothing for a background
/// panic, and it never waits for a guard that is at work.
pub(super) fn respond_to_panic(info: &PanicHookInfo<'_>) {
    match choose_response(active::find_owner(), thread::current().id()) {
        PanicResponse::Restore => active::try_undo_active_steps(),
        PanicResponse::Record => {
            active::keep_background_panic(BackgroundPanic::from_hook_info(info));
        }
        PanicResponse::Nothing => {}
    }
}
```

Create `crates/avandar-tui-term/src/panic/records.rs`:

```rust
//! What is kept of a panic on a background thread.

use std::any::Any;
use std::fmt;
use std::panic::PanicHookInfo;
use std::thread;

/// The most panics kept until they are taken. Later ones reach the previous
/// hook and are not kept.
pub const MAX_BACKGROUND_PANICS: usize = 16;

/// The most bytes kept of one message.
const MAX_MESSAGE_BYTES: usize = 4096;

/// A panic on a thread that did not own the terminal while a guard was active.
/// `Debug` gives the message's length only, because a panic may quote anything.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct BackgroundPanic {
    /// The thread's name, when it has one.
    pub thread_name: Option<String>,
    /// `file:line:column`.
    pub location: Option<String>,
    /// The panic's text, when it had any. At most 4,096 bytes are kept.
    pub message: Option<String>,
}

impl BackgroundPanic {
    /// Describes the panic of the current thread.
    pub(super) fn from_hook_info(info: &PanicHookInfo<'_>) -> Self {
        Self {
            thread_name: thread::current().name().map(str::to_owned),
            location: info.location().map(ToString::to_string),
            message: find_message(info.payload()).map(shorten_message),
        }
    }
}

/// The thread and the place, on one line, without the message.
impl fmt::Display for BackgroundPanic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.thread_name {
            Some(name) => write!(formatter, "Thread '{name}' panicked")?,
            None => formatter.write_str("A thread panicked")?,
        }
        self.location
            .as_ref()
            .map_or(Ok(()), |location| write!(formatter, " at {location}"))
    }
}

impl fmt::Debug for BackgroundPanic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("BackgroundPanic")
            .field("thread_name", &self.thread_name)
            .field("location", &self.location)
            .field("message_bytes", &self.message.as_ref().map(String::len))
            .finish()
    }
}

/// The text of a panic. `panic!` with arguments carries a `String`, and without
/// them a `&str`. Anything else has none.
fn find_message(payload: &(dyn Any + Send)) -> Option<&str> {
    payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied())
}

fn shorten_message(message: &str) -> String {
    let mut length = message.len().min(MAX_MESSAGE_BYTES);
    while !message.is_char_boundary(length) {
        length -= 1;
    }
    message[..length].to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_string_and_a_str_have_a_message_and_another_payload_has_none() {
        assert_eq!(find_message(&"text"), Some("text"));
        assert_eq!(find_message(&String::from("text")), Some("text"));
        assert_eq!(find_message(&7_i32), None);
    }

    #[test]
    fn a_long_message_is_cut_between_characters() {
        assert_eq!(shorten_message("short"), "short");
        let shortened = shorten_message(&"界".repeat(2000));
        assert_eq!(shortened.len(), 4095);
        assert!(shortened.chars().all(|character| character == '界'));
    }

    #[test]
    fn display_and_debug_show_no_message() {
        let background_panic = BackgroundPanic {
            thread_name: Some("worker".to_owned()),
            location: Some("src/main.rs:7:9".to_owned()),
            message: Some("marker-7f3a".to_owned()),
        };
        assert_eq!(
            background_panic.to_string(),
            "Thread 'worker' panicked at src/main.rs:7:9"
        );
        let shown = format!("{background_panic:?}");
        assert!(!shown.contains("marker-7f3a"), "{shown}");
        assert!(shown.contains("message_bytes: Some(11)"), "{shown}");

        let unnamed = BackgroundPanic {
            thread_name: None,
            location: None,
            message: None,
        };
        assert_eq!(unnamed.to_string(), "A thread panicked");
    }
}
```

In `crates/avandar-tui-term/src/guard.rs`, replace:

```rust
//! use avandar_tui_term::guard::{TerminalGuard, TerminalSettings};
```

with:

```rust
//! use avandar_tui_term::guard::{TerminalGuard, TerminalSettings};
//! use avandar_tui_term::panic::install_panic_hook;
```

In `crates/avandar-tui-term/src/guard.rs`, replace:

```rust
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
```

with:

```rust
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! install_panic_hook();
```

In `crates/avandar-tui-term/src/guard.rs`, replace:

```rust
//! Dropping the guard restores too. Calling `restore` is how an app learns that
//! something could not be undone. An app that ends with [`std::process::exit`]
//! has to call it, because nothing is dropped then.
```

with:

```rust
//! Dropping the guard restores too, and so does the panic hook. Calling
//! `restore` is how an app learns that something could not be undone. An app
//! that ends with [`std::process::exit`] has to call it, because nothing is
//! dropped then.
```

In `crates/avandar-tui-term/src/guard.rs`, replace:

```rust
mod active;
```

with:

```rust
pub(crate) mod active;
```

In `crates/avandar-tui-term/src/guard.rs`, replace:

```rust
/// Holds the terminal, and gives it back on [`restore`](Self::restore) and on
/// drop. `Send`, so an app may hold it on any thread.
```

with:

```rust
/// Holds the terminal, and gives it back on [`restore`](Self::restore), on
/// drop, and from the panic hook. `Send`, so an app may hold it on any thread.
```

In `crates/avandar-tui-term/src/guard.rs`, replace:

```rust
    /// Opens `choice` and takes every step in `settings`.
```

with:

```rust
    /// Opens `choice` and takes every step in `settings`. The calling thread
    /// becomes the one whose panic restores the terminal.
```

In `crates/avandar-tui-term/src/guard.rs`, replace:

```rust
    /// Takes the same steps again after `restore`. Does nothing while they are in
    /// force.
```

with:

```rust
    /// Takes the same steps again after `restore`, or after the panic hook
    /// restored for a panic the app caught. Does nothing while they are in
    /// force. The calling thread becomes the owner, as in `enter`.
```

- [ ] **Step 5: See them pass**

Run: `cargo test -p avandar-tui-term --all-features`

Expected: PASS, 57 tests and 1 documentation test.

- [ ] **Step 6: The front page, whose examples are compiled too**

Create `crates/avandar-tui-term/README.md`:

````markdown
# avandar-tui-term

Borrowing the terminal for an app built with crossterm, and giving it back
after a clean exit, an error or a panic.

crossterm already has a command for every mode, and `ratatui::init` sets up a
simple full-screen app in one call. Use those if they are enough. This crate is
for the parts around them: a setup that can fail halfway, an app that starts
other programs, background threads that may panic, and drawing somewhere other
than standard output.

There are no default features. The only dependency is crossterm 0.29, and Rust
1.88 is required. The `mouse` feature adds a step that turns on mouse reporting
through `ratatui-mouse`. macOS, Linux and Windows are supported.

## One guard

```rust,no_run
use avandar_tui_term::guard::{TerminalGuard, TerminalSettings, TerminalStep};
use avandar_tui_term::panic::install_panic_hook;
use avandar_tui_term::screen::{ScreenChoice, TerminalOutput};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    install_panic_hook();
    let settings = TerminalSettings::full_screen().with_step(TerminalStep::Focus);
    let mut guard = TerminalGuard::enter(ScreenChoice::Stderr, &settings)?;
    let screen = TerminalOutput::open(ScreenChoice::Stderr)?;
    // Draw on `screen`, for example through ratatui's CrosstermBackend, and
    // read events with crossterm.
    drop(screen);
    guard.restore()?;
    println!("the app's result");
    Ok(())
}
```

- Steps are taken in a fixed order and undone in its exact reverse. When one
  fails, those before it are undone, and the error says which.
- `restore` tries every step, returns what could not be undone, and can be
  called again. Dropping the guard does the same.
- `restore` and `resume` go around a program the app starts in the same
  terminal.
- An app adds a mode this crate does not have with `with_app_step`.

## Panics

The hook gives the terminal back before the panic's message prints, so the
message is on the normal screen. It does that only for the thread that has the
terminal. A panic on another thread leaves the screen as it is, and
`take_background_panics` returns what happened:

```rust
use avandar_tui_term::panic::{install_panic_hook, take_background_panics};

install_panic_hook();
for background_panic in take_background_panics() {
    // The frame has foreign text in it now: repaint, and tell the user.
    eprintln!("{background_panic}");
}
```

What is not covered, and why each rule is there, is in the
[guide](https://github.com/AvandarLabs/avandar-tui-kit/blob/main/docs/term.md).

## License

MIT.
````

Replace all of `crates/avandar-tui-term/src/lib.rs` with:

```rust
//! Borrowing the terminal for an app, and giving it back.
//!
//! [`TerminalGuard`](guard::TerminalGuard) takes raw mode, the alternate screen
//! and every other mode an app wants in one call, and undoes them in reverse
//! after a clean exit, an error or a panic.
//! [`install_panic_hook`](panic::install_panic_hook) gives the terminal back
//! before a panic's message prints, and leaves it alone when the panic was on
//! another thread. [`screen`] chooses where the app draws, and [`environment`]
//! says what the environment knows about the terminal.
//!
//! Each part is something an app calls. None of them owns the event loop, draws
//! or starts a thread. crossterm is the only supported backend.

#![cfg_attr(docsrs, feature(doc_cfg))]

/// Compiles the README's examples.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;

pub mod environment;
pub mod error;
pub mod guard;
pub mod keyboard;
pub mod panic;
pub mod screen;
```

Run: `cargo test -p avandar-tui-term --all-features`

Expected: PASS, 57 tests and 3 documentation tests.

- [ ] **Step 7: Commit**

```sh
git add crates/avandar-tui-term
git commit -m "feat(term): give the terminal back when its own thread panics"
```

### Task 8: The scenarios and their checks

**Files:**

- Create: `rig/xterm/src/labs/term_lab/runs.mjs`, `rig/xterm/src/labs/term_lab/evidence.mjs`, `rig/xterm/src/labs/term_lab/state_checks.mjs`, `rig/xterm/src/labs/term_lab/checks.mjs`, `rig/xterm/src/labs/term_lab/run_scenario.mjs`, `rig/xterm/src/labs/term_lab/cli.mjs`
- Test: `rig/xterm/test/fixtures/term_lab_evidence.mjs`, `rig/xterm/test/unit/term_lab/checks.test.mjs`, `rig/xterm/test/unit/term_lab/evidence.test.mjs`, `rig/xterm/test/unit/term_lab/cli.test.mjs`

A driver only presses keys and collects evidence: the lab's records, looks at the screen, and the exit code. What to do and what must hold is written once, here.

- [ ] **Step 1: A faultless run as a fixture, and tests that spoil it**

Create `rig/xterm/test/fixtures/term_lab_evidence.mjs`:

```js
/** What a faultless run of the terminal laboratory leaves behind, for tests of its checks. */

import { TEXTS } from '../../src/labs/term_lab/runs.mjs';

export const DIRECT_CONFIGURATION = Object.freeze({ terminal: 'xterm', platform: 'macos', tmux: 'none' });

const HELD_MODES = { 25: 2, 1000: 2, 1002: 1, 1003: 2, 1004: 1, 1006: 1, 1049: 1, 2004: 1 };
const SHELL_MODES = { 25: 1, 1000: 2, 1002: 2, 1003: 2, 1004: 2, 1006: 2, 1049: 2, 2004: 2 };
const HELD_STATE = {
  activeBuffer: 'alternate', isCursorHidden: true, mouseTrackingMode: 'drag',
  bracketedPasteMode: true, sendFocusMode: true,
};
const SHELL_STATE = {
  activeBuffer: 'normal', isCursorHidden: false, mouseTrackingMode: 'none',
  bracketedPasteMode: false, sendFocusMode: false,
};
const MEASURED = {
  modes: { bracketed_paste: { after_enable: 'set' } },
  kitty_keyboard: { pushed_flags: null },
};

export const FRAME_ROWS = Object.freeze(['00 term_lab frame 1', '01 é界']);

const lineSettings = (phase, isCooked) => ({
  kind: 'line_settings', phase, is_echo: isCooked, is_line_mode: isCooked, every_setting: String(isCooked),
});

/** The records from the start up to `ready`. */
export function createRecordsUntilReady() {
  return [
    lineSettings('before', true),
    { kind: 'guard', phase: 'entered', is_active: true, active_steps: ['raw-mode'], skipped_steps: [] },
    lineSettings('held', false),
    { kind: 'terminal_state', phase: 'entered', modes: HELD_MODES, keyboard_flags: null },
    { kind: 'frame', number: 1, is_repaint: false, rows: [...FRAME_ROWS] },
    { kind: 'ready' },
  ];
}

/** The records after the lab has ended, up to the line the shell would read. */
export function createRecordsAfterExit(exitCode) {
  return [
    { kind: 'child_exit', exit_code: exitCode },
    lineSettings('after', true),
    { kind: 'terminal_state', phase: 'after', modes: SHELL_MODES, keyboard_flags: null },
    { kind: 'supervised' },
  ];
}

export const LINE_AFTER_EXIT = Object.freeze({ kind: 'line_after_exit', text: TEXTS.afterExit });

/** The evidence of `run` with `records` between readiness and the end. */
export function createEvidence(run, records = []) {
  return structuredClone({
    configuration: DIRECT_CONFIGURATION,
    measured: MEASURED,
    records: [
      ...createRecordsUntilReady(), ...records, ...createRecordsAfterExit(run.exitCode), LINE_AFTER_EXIT,
    ],
    looks: {
      entered: { rows: [...FRAME_ROWS], terminalState: HELD_STATE, paneFlags: null },
      after: { rows: ['$ term_lab', run.finalText, ''], terminalState: SHELL_STATE, paneFlags: null },
    },
    exitCode: run.exitCode,
  });
}
```

Create `rig/xterm/test/unit/term_lab/checks.test.mjs`:

```js
import assert from 'node:assert/strict';
import test from 'node:test';

import { checkRun } from '../../../src/labs/term_lab/checks.mjs';
import { listRuns, TEXTS } from '../../../src/labs/term_lab/runs.mjs';
import { createEvidence, DIRECT_CONFIGURATION } from '../../fixtures/term_lab_evidence.mjs';

const [cleanRun] = listRuns('exit-clean', DIRECT_CONFIGURATION);
const [panicRun] = listRuns('exit-panic', DIRECT_CONFIGURATION);
const findKind = (evidence, kind, phase) => evidence.records.find(
  (record) => record.kind === kind && (phase === undefined || record.phase === phase));

function checkClean(alter = () => {}) {
  const evidence = createEvidence(cleanRun);
  alter(evidence);
  checkRun('exit-clean', cleanRun, evidence);
}

const FAULTS = [
  ['a mode is left on', /after: mode 2004/, (evidence) => {
    findKind(evidence, 'terminal_state', 'after').modes[2004] = 1;
  }],
  ['a mode was never turned on', /entered: mode 1002/, (evidence) => {
    findKind(evidence, 'terminal_state', 'entered').modes[1002] = 2;
  }],
  ['the terminal stops answering', /mode 1049 of 'alternate-screen' has no answer/, (evidence) => {
    delete findKind(evidence, 'terminal_state', 'after').modes[1049];
  }],
  ['keyboard flags are left', /keyboard flags left: 1/, (evidence) => {
    findKind(evidence, 'terminal_state', 'after').keyboard_flags = 1;
  }],
  ['the line settings changed', /line settings before and after/, (evidence) => {
    findKind(evidence, 'line_settings', 'after').every_setting = 'other';
  }],
  ['the terminal still hides its cursor', /after: hidden cursor/, (evidence) => {
    evidence.looks.after.terminalState.isCursorHidden = true;
  }],
  ['text of a mode reaches the shell', /what the shell reads afterwards/, (evidence) => {
    findKind(evidence, 'line_after_exit').text = '\x1b[200~typed after the exit\x1b[201~';
  }],
  ['the frame is torn', /the first frame is whole/, (evidence) => {
    evidence.looks.entered.rows[1] = '01 ?界';
  }],
  ['the result is not on the screen', /is on the shell's screen/, (evidence) => {
    evidence.looks.after.rows = [''];
  }],
  ['the exit code is wrong', /exit code/, (evidence) => { evidence.exitCode = 1; }],
];

test('a run that holds passes', () => checkClean());

for (const [name, message, alter] of FAULTS) {
  test(`a run fails when ${name}`, () => {
    assert.throws(() => checkClean(alter), (error) => {
      assert.match(error.message, message);
      assert.match(error.message, /^exit-clean: /);
      return true;
    });
  });
}

test('a panic counts only when the hook of the app ran once, after the restore', () => {
  const createCall = (isGuardActive) => ({
    kind: 'hook', thread: 'main', message: TEXTS.interfacePanic, is_guard_active: isGuardActive,
  });
  checkRun('exit-panic', panicRun, createEvidence(panicRun, [createCall(false)]));
  for (const calls of [[], [createCall(true)], [createCall(false), createCall(false)]]) {
    assert.throws(() => checkRun('exit-panic', panicRun, createEvidence(panicRun, calls)), /calls of the app's hook/);
  }
});

test('the app step has to come last and to go first', () => {
  const [run] = listRuns('app-step', DIRECT_CONFIGURATION);
  const output = (text) => ({ kind: 'output', writer: 'guard', text });
  const setup = output('\x1b[?1049h\x1b[?25l\x1b[?2004h\x1b[?1004h\x1b[>1u');
  const teardown = output('\x1b[<1u\x1b[?1004l\x1b[?2004l\x1b[?25h\x1b[?1049l');
  const [enter, leave] = ['enter', 'leave'].map((half) => ({ kind: 'app_step', half }));
  const check = (records) => checkRun('app-step', run, createEvidence(run, records));
  check([setup, enter, leave, teardown]);
  assert.throws(() => check([enter, setup, leave, teardown]), /bytes before the app's step/);
  assert.throws(() => check([setup, enter, teardown, leave]), /undone in reverse/);
  assert.throws(() => check([setup, enter, leave, leave, teardown]), /halves of the app's step/);
});
```

Create `rig/xterm/test/unit/term_lab/evidence.test.mjs`:

```js
import assert from 'node:assert/strict';
import test from 'node:test';

import { collectEvidence, isShown, matchesPattern } from '../../../src/labs/term_lab/evidence.mjs';
import { listRuns, SCENARIO_SUMMARIES, TEXTS } from '../../../src/labs/term_lab/runs.mjs';
import {
  createEvidence, createRecordsAfterExit, createRecordsUntilReady, DIRECT_CONFIGURATION, FRAME_ROWS, LINE_AFTER_EXIT,
} from '../../fixtures/term_lab_evidence.mjs';

const CONFIGURATIONS = [
  DIRECT_CONFIGURATION,
  { terminal: 'xterm', platform: 'windows', tmux: 'none' },
  { terminal: 'xterm', platform: 'linux', tmux: 'stock' },
  { terminal: 'orca', platform: 'macos', tmux: 'full' },
  { terminal: 'iterm2', platform: 'macos', tmux: 'cc-stock' },
];

/** A session whose lab answers `keys` with records, and shows a frame one look late. */
function createFakeSession(records, answers, finalLook) {
  const actions = [];
  let numLooks = 0;
  return {
    actions,
    timeoutMs: 5000,
    readRecords: () => records,
    waitForReady: async () => assert.ok(records.some((record) => record.kind === 'ready')),
    async waitForRecords(selectValue, description) {
      const found = selectValue(records);
      assert.ok(found, `nothing for ${description}`);
      return found;
    },
    async act({ action, value }) {
      actions.push(value === undefined ? [action] : [action, value]);
      records.push(...(answers[value] ?? []));
    },
    async look() {
      numLooks += 1;
      if (actions.length > 0) return finalLook;
      return { rows: numLooks === 1 ? ['$'] : [...FRAME_ROWS], terminalState: null, paneFlags: null };
    },
    waitForExit: async () => 0,
  };
}

test('every run is plain data with a name of its own', () => {
  for (const configuration of CONFIGURATIONS) {
    const runs = Object.keys(SCENARIO_SUMMARIES).flatMap((name) => listRuns(name, configuration));
    assert.deepEqual(JSON.parse(JSON.stringify(runs)), runs);
    assert.equal(new Set(runs.map((run) => run.name)).size, runs.length);
    assert.ok(runs.every((run) => run.args[0] === '--supervise'));
  }
});

test('Orca, which sends text only, is asked for no pointer, focus or modified key', () => {
  const configuration = { terminal: 'orca', platform: 'macos', tmux: 'none' };
  for (const scenarioName of ['mouse', 'focus', 'keyboard-flags']) {
    const [run] = listRuns(scenarioName, configuration);
    assert.deepEqual(run.steps.map((step) => step.value), ['entered', 'q']);
  }
});

test('a pattern matches a record that has at least its fields', () => {
  const record = { kind: 'event', event: { kind: 'Key', code: 'Enter' } };
  assert.ok(matchesPattern(record, { kind: 'event', event: { code: 'Enter' } }));
  assert.ok(!matchesPattern(record, { event: { code: 'F(2)' } }));
  assert.ok(!matchesPattern({ kind: 'event' }, { event: { code: 'Enter' } }));
});

test('a frame has to fill the screen, and a prompt has to be one of its rows', () => {
  const look = (rows) => ({ rows });
  assert.ok(isShown(look(['a ', 'b']), { frameRows: ['a', 'b'] }));
  assert.ok(!isShown(look(['a', 'b', 'c']), { frameRows: ['a', 'b'] }));
  assert.ok(!isShown(look(['a', 'c']), { frameRows: ['a', 'b'] }));
  assert.ok(isShown(look(['$ x', 'prompt', '']), { frameRows: ['prompt'] }));
  assert.ok(isShown(look(null), { text: 'anything' }), 'rows that cannot be read');
});

test('a run is driven step by step, and looks again until the screen has caught up', async () => {
  const [run] = listRuns('exit-clean', DIRECT_CONFIGURATION);
  const finalLook = createEvidence(run).looks.after;
  const session = createFakeSession(
    createRecordsUntilReady(), { q: createRecordsAfterExit(0), Enter: [LINE_AFTER_EXIT] }, finalLook);
  const evidence = await collectEvidence(session, run);
  assert.deepEqual(evidence.looks.entered.rows, FRAME_ROWS);
  assert.deepEqual(evidence.looks.after, finalLook);
  assert.deepEqual(session.actions, [
    ['press', 'q'], ['paste', TEXTS.afterExit], ['click', { column: 4, row: 4 }], ['blur'], ['focus'], ['press', 'Enter'],
  ]);
});

test('a step waits for a record that comes after it, not for one from before', async () => {
  const [run] = listRuns('paste-switch', DIRECT_CONFIGURATION);
  const earlier = { kind: 'terminal_state', phase: 'paste-switched' };
  const session = createFakeSession([...createRecordsUntilReady(), earlier], {}, null);
  await assert.rejects(collectEvidence(session, run), /nothing for .*paste-switched.* after press "p"/);
});
```

Create `rig/xterm/test/unit/term_lab/cli.test.mjs`:

```js
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';

import { runTermLabCli } from '../../../src/labs/term_lab/cli.mjs';
import { listRuns, STEPS_AFTER_EXIT } from '../../../src/labs/term_lab/runs.mjs';
import { createEvidence, DIRECT_CONFIGURATION } from '../../fixtures/term_lab_evidence.mjs';

function runCli(argv) {
  const output = { stdout: '', stderr: '' };
  const collect = (name) => ({ write: (text) => { output[name] += text; } });
  return { status: runTermLabCli(argv, { stdout: collect('stdout'), stderr: collect('stderr') }), ...output };
}

test('runs prints what another driver has to do', () => {
  const { status, stdout } = runCli(['runs', 'app-step', JSON.stringify(DIRECT_CONFIGURATION)]);
  assert.equal(status, 0);
  assert.deepEqual(JSON.parse(stdout), {
    runs: listRuns('app-step', DIRECT_CONFIGURATION), stepsAfterExit: STEPS_AFTER_EXIT,
  });
});

test('check accepts evidence that holds and says what does not', (context) => {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'term-lab-cli-'));
  context.after(() => fs.rmSync(directory, { recursive: true, force: true }));
  const evidencePath = path.join(directory, 'evidence.json');
  const [run] = listRuns('exit-clean', DIRECT_CONFIGURATION);
  const evidence = createEvidence(run);
  fs.writeFileSync(evidencePath, JSON.stringify({ run, ...evidence }));
  assert.deepEqual(runCli(['check', 'exit-clean', evidencePath]), { status: 0, stdout: '', stderr: '' });
  fs.writeFileSync(evidencePath, JSON.stringify({ run, ...evidence, exitCode: 3 }));
  const refused = runCli(['check', 'exit-clean', evidencePath]);
  assert.equal(refused.status, 1);
  assert.match(refused.stderr, /^exit-clean: exit code/);
});

test('missing and unknown arguments are refused with the usage', () => {
  for (const argv of [[], ['runs', 'exit-clean'], ['runs', 'unknown', '{}'], ['other', 'exit-clean', '{}']]) {
    const refused = runCli(argv);
    assert.equal(refused.status, 2);
    assert.match(refused.stderr, /Usage:/);
  }
  assert.match(runCli(['--help']).stdout, /^Usage:/);
});
```

- [ ] **Step 2: See them fail**

Run: `node --test "rig/xterm/test/unit/term_lab/*.test.mjs"`

Expected: FAIL, 3 of 3 files, each with `ERR_MODULE_NOT_FOUND` for a file of `rig/xterm/src/labs/term_lab/`.

- [ ] **Step 3: What each scenario runs**

Create `rig/xterm/src/labs/term_lab/runs.mjs`:

```js
/**
 * What each scenario of the terminal laboratory runs, as plain data: the
 * options of the lab, and what a person would then do with it. Every driver
 * reads this, so a scenario is written once for all terminals.
 */

/** What the lab prints, and what the harness types after it has ended. */
export const TEXTS = Object.freeze({
  result: 'term_lab result: é 界 🦀',
  child: 'term_lab child: é 界 🦀',
  interfaceError: 'the interface was told to fail',
  interfacePanic: 'the interface was told to panic',
  backgroundPanic: 'the worker was told to panic',
  writerError: 'the writer was told to fail',
  appStepError: 'the app step was told to fail',
  afterExit: 'typed after the exit',
});

/** Every scenario with one line about it, in the order `all` runs them. */
export const SCENARIO_SUMMARIES = Object.freeze({
  'exit-clean': 'No mode is left on after q',
  'exit-error': 'No mode is left on after an error',
  'exit-panic': 'A panic gives the terminal back before its message prints',
  'setup-fails': 'A setup that fails halfway undoes what it did',
  redirected: 'Drawing on stderr and on the terminal itself, with stdout in a file',
  inline: 'A prompt on the shell\'s own lines, with no new screen',
  'child-program': 'Giving the terminal to another program and taking it back',
  'panic-background': 'A panic on another thread changes no mode and leaves no text',
  'panic-other-thread': 'A panic on the interface\'s thread, claimed and not',
  'app-step': 'The app\'s own step comes last, goes first and may fail',
  'paste-switch': 'Whole pastes turned on and off while running',
  mouse: 'A click arrives, and none does after the exit',
  focus: 'Losing and gaining focus arrive where the terminal reports them',
  'keyboard-flags': 'Keyboard flags where the terminal has them, and none left behind',
});

/** The modes the full profile holds. */
const FULL_MODES = Object.freeze({
  'alternate-screen': true, 'hidden-cursor': true, paste: true, focus: true, mouse: true,
});

/** The cell every click goes to. */
export const CLICKED_CELL = Object.freeze({ column: 4, row: 4 });

const press = (key, until = null) => ({ action: 'press', value: key, until });
/** Waits until the last frame is on the screen, and keeps what is seen by name. */
const lookAs = (name) => ({ action: 'look', value: name });
const PRESSED = Object.freeze({ kind: 'event', event: { kind: 'Key', key_kind: 'Press' } });

/** What happens once the lab has given the terminal back and reads one line. */
export const STEPS_AFTER_EXIT = Object.freeze([
  { action: 'paste', value: TEXTS.afterExit },
  { action: 'click', value: CLICKED_CELL },
  { action: 'blur' },
  { action: 'focus' },
  press('Enter', { kind: 'line_after_exit' }),
]);

/**
 * Fills in what most runs share: the full profile, a first look at the frame,
 * and a normal end that shows the result.
 */
function createRun(name, overrides = {}) {
  const { args = [], steps = [press('q')], ...rest } = overrides;
  return {
    name,
    args: ['--supervise', ...args],
    isReadyExpected: true,
    modes: FULL_MODES,
    steps: [lookAs('entered'), ...steps],
    exitCode: 0,
    finalText: TEXTS.result,
    ...rest,
  };
}

const PANIC_END = Object.freeze({ exitCode: 101, finalText: TEXTS.interfacePanic });
const APP_STEP_MODES = Object.freeze({ ...FULL_MODES, mouse: null });
const PASTE_OFF_MODES = Object.freeze({ ...FULL_MODES, paste: false });

function listRedirectedRuns() {
  return ['stderr', 'tty'].map((screen) => createRun(`redirected-${screen}`, {
    args: ['--screen', screen, '--redirect-stdout'],
    // A key that arrives with no Enter shows that raw mode holds.
    steps: [press('x', PRESSED), lookAs('typed'), press('q')],
    // The result is in the file, so nothing of the lab is left on the screen.
    finalText: null,
  }));
}

function listSetupFailures({ platform }) {
  // The Windows console gets no sequence for anything after the cursor.
  const steps = platform === 'windows' ? ['alternate-screen'] : ['alternate-screen', 'keyboard-flags'];
  return steps.map((step) => createRun(`setup-fails-after-${step}`, {
    args: ['--fail-after', step], isReadyExpected: false, steps: [],
    exitCode: 1, finalText: TEXTS.writerError,
  }));
}

function listOtherThreadRuns() {
  return ['other', 'other-claimed'].map((thread) => createRun(`interface-thread-${thread}`, {
    args: ['--ui-thread', thread], steps: [press('!')], exitCode: 1, finalText: TEXTS.interfacePanic,
  }));
}

function listAppStepRuns() {
  const shared = { modes: APP_STEP_MODES };
  return [
    createRun('app-step', { ...shared, args: ['--app-step', '--log-output'] }),
    createRun('app-step-panic', {
      ...shared, ...PANIC_END, args: ['--app-step', '--log-output'], steps: [press('!')],
    }),
    createRun('app-step-enter-fails', {
      ...shared, args: ['--app-step=fail', '--log-output'], isReadyExpected: false, steps: [],
      exitCode: 1, finalText: TEXTS.appStepError,
    }),
    createRun('app-step-leave-fails', { ...shared, args: ['--app-step=fail-leave', '--log-output'] }),
  ];
}

function listPasteRuns() {
  const shared = { args: ['--without', 'paste'], modes: PASTE_OFF_MODES };
  const switchPaste = (name) => [
    press('p', { kind: 'terminal_state', phase: 'paste-switched' }), lookAs(name),
  ];
  return [
    createRun('paste-switch', {
      ...shared,
      steps: [...switchPaste('on'), ...switchPaste('off'), ...switchPaste('on-again'), press('q')],
    }),
    createRun('paste-switch-panic', { ...shared, ...PANIC_END, steps: [...switchPaste('on'), press('!')] }),
  ];
}

/** Orca's command line sends text only: no pointer, no focus and no Shift+Enter. */
const canSendTextOnly = ({ terminal }) => terminal === 'orca';

function listMouseRuns(configuration) {
  const click = {
    action: 'click', value: CLICKED_CELL, until: { kind: 'event', event: { mouse_kind: 'Up(Left)' } },
  };
  return [createRun('mouse', { steps: [...(canSendTextOnly(configuration) ? [] : [click]), press('q')] })];
}

function listFocusRuns(configuration) {
  if (canSendTextOnly(configuration)) return [createRun('focus')];
  // tmux passes focus on only when its configuration says so.
  const expect = (kind) => (configuration.tmux === 'stock' ? null : { kind: 'event', event: { kind } });
  return [createRun('focus', {
    steps: [
      { action: 'blur', until: expect('FocusLost') },
      { action: 'focus', until: expect('FocusGained') },
      press('F2', { kind: 'fence' }),
      press('q'),
    ],
  })];
}

const RUN_LISTS = Object.freeze({
  'exit-clean': () => [createRun('exit-clean')],
  'exit-error': () => [createRun('exit-error', {
    steps: [press('e')], exitCode: 1, finalText: TEXTS.interfaceError,
  })],
  'exit-panic': () => [createRun('exit-panic', { ...PANIC_END, steps: [press('!')] })],
  'setup-fails': listSetupFailures,
  redirected: listRedirectedRuns,
  inline: () => [createRun('inline', {
    args: ['--profile', 'inline', '--log-output'],
    modes: { 'alternate-screen': false, 'hidden-cursor': false, paste: true, focus: false, mouse: false },
    steps: [press('x', PRESSED), lookAs('typed'), press('q')],
  })],
  'child-program': () => [createRun('child-program', {
    args: ['--log-output'],
    steps: [press('s', { kind: 'frame', is_repaint: true }), lookAs('resumed'), press('q')],
  })],
  'panic-background': () => [createRun('panic-background', {
    args: ['--log-output'],
    steps: [
      press('t', { kind: 'frame', is_repaint: true }), lookAs('repainted'),
      press('x', PRESSED), press('q'),
    ],
  })],
  'panic-other-thread': listOtherThreadRuns,
  'app-step': listAppStepRuns,
  'paste-switch': listPasteRuns,
  mouse: listMouseRuns,
  focus: listFocusRuns,
  'keyboard-flags': (configuration) => [createRun('keyboard-flags', {
    steps: [
      ...(canSendTextOnly(configuration) ? [] : [press('Shift+Enter', { kind: 'event', event: { code: 'Enter' } })]),
      press('q'),
    ],
  })],
});

/** Lists the runs of a scenario in a `{ terminal, platform, tmux }` configuration. */
export function listRuns(scenarioName, configuration) {
  return RUN_LISTS[scenarioName](configuration);
}
```

- [ ] **Step 4: Collecting the evidence**

Create `rig/xterm/src/labs/term_lab/evidence.mjs`:

```js
/** Drives one run of the terminal laboratory and collects what there is to check. */

import { STEPS_AFTER_EXIT } from './runs.mjs';

const LOOK_INTERVAL_MS = 50;

/** Checks whether `value` has every field of `pattern`, at any depth. */
export function matchesPattern(value, pattern) {
  if (pattern === null || typeof pattern !== 'object') return value === pattern;
  return value !== null && typeof value === 'object'
    && Object.entries(pattern).every(([key, expected]) => matchesPattern(value[key], expected));
}

/** The rows of the last frame the lab says it drew, or `null` before the first. */
export function findLastFrameRows(records) {
  return records.findLast((record) => record.kind === 'frame')?.rows ?? null;
}

/**
 * Checks whether a look shows what it should: the last frame row by row, or one
 * text on the shell's screen. A terminal whose rows cannot be read shows it.
 */
export function isShown(look, { frameRows = null, text = null }) {
  if (look.rows === null) return true;
  const rows = look.rows.map((row) => row.trimEnd());
  if (text !== null) return rows.some((row) => row.includes(text));
  if (frameRows === null) return true;
  // A prompt is one row somewhere on the screen, and a frame is all of it.
  return frameRows.length === 1
    ? rows.includes(frameRows[0])
    : frameRows.every((row, index) => row === (rows[index] ?? '')) && rows.length <= frameRows.length;
}

/** Looks until the terminal has caught up, and returns the last look either way. */
async function lookUntil(session, isExpected) {
  const deadline = Date.now() + session.timeoutMs;
  let look = await session.look();
  while (!isExpected(look) && Date.now() < deadline) {
    await new Promise((resolve) => setTimeout(resolve, LOOK_INTERVAL_MS));
    look = await session.look();
  }
  return look;
}

async function takeStep(session, step, looks) {
  if (step.action === 'look') {
    looks[step.value] = await lookUntil(session, (look) => (
      isShown(look, { frameRows: findLastFrameRows(session.readRecords()) })));
    return;
  }
  const numRecords = session.readRecords().length;
  await session.act(step);
  if (step.until) {
    await session.waitForRecords(
      (records) => records.slice(numRecords).find((record) => matchesPattern(record, step.until)),
      `${JSON.stringify(step.until)} after ${step.action} ${JSON.stringify(step.value ?? '')}`,
    );
  }
}

/** Checks whether the outer terminal and tmux are back at the shell's modes. */
export function isShellState({ terminalState, paneFlags }) {
  const isTerminalClean = terminalState === null || (
    terminalState.activeBuffer === 'normal' && !terminalState.isCursorHidden
    && terminalState.mouseTrackingMode === 'none' && !terminalState.bracketedPasteMode);
  const isPaneClean = paneFlags === null || (
    paneFlags.cursor_flag && !paneFlags.alternate_on && !paneFlags.mouse_any_flag
    && !paneFlags.mouse_button_flag && !paneFlags.mouse_standard_flag && !paneFlags.mouse_sgr_flag);
  return isTerminalClean && isPaneClean;
}

/**
 * Runs the lab as `run` says over a driver's session, and returns its records,
 * each look at the screen by name, and the exit code. `after` is the look once
 * the lab has ended.
 */
export async function collectEvidence(session, run) {
  const looks = {};
  if (run.isReadyExpected) await session.waitForReady();
  for (const step of run.steps) await takeStep(session, step, looks);
  await session.waitForRecords(
    (records) => records.find((record) => record.kind === 'supervised'), 'the end of the lab');
  looks.after = await lookUntil(session, (look) => (
    isShellState(look) && isShown(look, { text: run.finalText })));
  for (const step of STEPS_AFTER_EXIT) await takeStep(session, step, looks);
  const exitCode = await session.waitForExit();
  return { records: session.readRecords(), looks, exitCode };
}
```

Create `rig/xterm/src/labs/term_lab/run_scenario.mjs`:

```js
/** Runs one scenario of the terminal laboratory through any JavaScript driver. */

import { checkRun } from './checks.mjs';
import { collectEvidence } from './evidence.mjs';
import { listRuns } from './runs.mjs';

/**
 * Runs and checks every run of a scenario. A driver has a `configuration`, the
 * `measured` answers of that terminal, and `runLab(run, useSession)`.
 */
export async function runTermScenario(driver, scenarioName) {
  const { configuration, measured } = driver;
  const reports = [];
  for (const run of listRuns(scenarioName, configuration)) {
    const evidence = await driver.runLab(run, (session) => collectEvidence(session, run));
    checkRun(scenarioName, run, { ...evidence, configuration, measured });
    reports.push({ run: run.name, exitCode: evidence.exitCode, numRecords: evidence.records.length });
  }
  return { scenario: scenarioName, runs: reports };
}
```

- [ ] **Step 5: What must hold**

Create `rig/xterm/src/labs/term_lab/state_checks.mjs`:

```js
/** Checks on the modes of the terminal, for a phase the lab logged. */

import assert from 'node:assert/strict';

/** Every mode the guard can turn on, and its state while the step is in force. */
const MODES = Object.freeze({
  'alternate-screen': [{ mode: 1049, held: 1 }],
  'hidden-cursor': [{ mode: 25, held: 2 }],
  paste: [{ mode: 2004, held: 1 }],
  focus: [{ mode: 1004, held: 1 }],
  mouse: [{ mode: 1002, held: 1 }, { mode: 1006, held: 1 }],
});
const NOTHING_HELD = Object.freeze(Object.fromEntries(Object.keys(MODES).map((step) => [step, false])));
// A mode the guard never turns on, because every pointer move would be an event.
const ANY_MOTION_MODE = 1003;

/** Finds the only record of a kind and phase. */
export function findRecord(records, kind, phase) {
  const found = records.filter((record) => record.kind === kind && record.phase === phase);
  assert.equal(found.length, 1, `one '${kind}' record of phase '${phase}'`);
  return found[0];
}

/** Whether this terminal answers questions about its modes. */
export function isModeAnswered({ measured }) {
  return measured.modes.bracketed_paste.after_enable !== null;
}

function checkAnsweredModes(modes, steps, phase) {
  for (const [step, isHeld] of Object.entries(steps)) {
    if (isHeld === null) continue;
    for (const { mode, held } of MODES[step]) {
      const state = modes[mode];
      const label = `${phase}: mode ${mode} of '${step}'`;
      assert.ok(state !== undefined, `${label} has no answer`);
      if (isHeld) assert.equal(state, held, label);
      else assert.notEqual(state, held, label);
    }
  }
  assert.notEqual(modes[ANY_MOTION_MODE], 1, `${phase}: mode ${ANY_MOTION_MODE} is on`);
}

/**
 * Checks what the terminal answered about each step of `steps`, which says for
 * each whether it is in force, or `null` for one that is not checked.
 */
export function checkAnswers(evidence, phase, steps) {
  const { modes } = findRecord(evidence.records, 'terminal_state', phase);
  if (isModeAnswered(evidence)) checkAnsweredModes(modes, steps, phase);
  else assert.deepEqual(modes, {}, `${phase}: this terminal was measured to answer nothing`);
}

function checkHeldTerminal(state, steps, { platform }, name) {
  assert.equal(state.isCursorHidden, steps['hidden-cursor'], `${name}: hidden cursor`);
  if (platform === 'windows') {
    assert.equal(state.bracketedPasteMode, false, `${name}: ConPTY has no whole pastes`);
    if (steps.mouse) assert.equal(state.mouseTrackingMode, 'any', `${name}: mouse through ConPTY`);
    return;
  }
  assert.equal(state.activeBuffer === 'alternate', steps['alternate-screen'], `${name}: alternate screen`);
  assert.equal(state.bracketedPasteMode, steps.paste, `${name}: whole pastes`);
  assert.equal(state.sendFocusMode, steps.focus, `${name}: focus`);
  if (steps.mouse !== null) assert.equal(state.mouseTrackingMode, steps.mouse ? 'drag' : 'none', `${name}: mouse`);
}

function checkHeldPane(flags, steps, name) {
  assert.equal(flags.alternate_on, steps['alternate-screen'], `${name}: alternate screen of the pane`);
  assert.equal(flags.cursor_flag, !steps['hidden-cursor'], `${name}: cursor of the pane`);
  if (steps.mouse !== null) {
    assert.equal(flags.mouse_button_flag, steps.mouse, `${name}: mouse of the pane`);
    assert.equal(flags.mouse_sgr_flag, steps.mouse, `${name}: mouse encoding of the pane`);
  }
}

/** Checks the modes seen from outside in the look `name`, where they can be seen. */
export function checkLook({ looks, configuration }, name, steps) {
  const { terminalState, paneFlags } = looks[name];
  if (terminalState !== null) checkHeldTerminal(terminalState, steps, configuration, name);
  if (paneFlags !== null) checkHeldPane(paneFlags, steps, name);
}

/** Checks that the lab left the terminal as it found it. */
export function checkNothingLeft(evidence) {
  const { records, looks, configuration } = evidence;
  const before = findRecord(records, 'line_settings', 'before');
  const after = findRecord(records, 'line_settings', 'after');
  assert.equal(after.every_setting, before.every_setting, 'line settings before and after');
  assert.ok(after.is_echo && after.is_line_mode, 'typed text is echoed and read by line');
  checkAnswers(evidence, 'after', NOTHING_HELD);
  const { keyboard_flags: keyboardFlags } = findRecord(records, 'terminal_state', 'after');
  assert.ok([null, 0].includes(keyboardFlags), `keyboard flags left: ${keyboardFlags}`);
  const { terminalState } = looks.after;
  const seenSteps = configuration.platform === 'windows' ? { ...NOTHING_HELD, focus: null } : NOTHING_HELD;
  checkLook(evidence, 'after', seenSteps);
  if (terminalState !== null) assert.equal(terminalState.mouseTrackingMode, 'none', 'mouse of the terminal');
}
```

Create `rig/xterm/src/labs/term_lab/checks.mjs`:

```js
/** What each scenario of the terminal laboratory asserts over its evidence. */

import assert from 'node:assert/strict';

import { findLastFrameRows, isShown } from './evidence.mjs';
import { CLICKED_CELL, TEXTS } from './runs.mjs';
import { checkAnswers, checkLook, checkNothingLeft, findRecord } from './state_checks.mjs';

const ofKind = (records, kind) => records.filter((record) => record.kind === kind);
const listEvents = (records, kind) => ofKind(records, 'event')
  .map((record) => record.event).filter((event) => event.kind === kind);
const joinOutput = (records, writer) => ofKind(records, 'output')
  .filter((record) => writer === undefined || record.writer === writer).map((record) => record.text).join('');

/** The panic hook of the lab ran once, and with the terminal borrowed or not. */
function checkHookCalledOnce(records, { thread, message, isGuardActive }) {
  const calls = ofKind(records, 'hook')
    .map(({ thread: name, message: text, is_guard_active: isActive }) => ({ name, text, isActive }));
  assert.deepEqual(calls, [{ name: thread, text: message, isActive: isGuardActive }], 'calls of the app\'s hook');
}

function checkInterfacePanic(records, thread, isGuardActive) {
  checkHookCalledOnce(records, { thread, message: TEXTS.interfacePanic, isGuardActive });
}

function checkSkippedSteps({ records, configuration }, run) {
  const { active_steps: activeSteps, skipped_steps: skippedSteps } = findRecord(records, 'guard', 'entered');
  const windowsSkips = [
    { step: 'paste', reason: 'unsupported' },
    { step: 'focus', reason: 'always-on' },
    { step: 'keyboard-flags', reason: 'unsupported' },
  ].filter(({ step }) => (step === 'paste' ? run.modes.paste : run.modes.focus));
  assert.deepEqual(skippedSteps, configuration.platform === 'windows' ? windowsSkips : [], 'skipped steps');
  assert.equal(activeSteps[0], 'raw-mode', 'the first step');
}

/** What holds in every run: modes while it runs, and nothing left after it. */
function checkEveryRun(run, evidence) {
  const { records, looks, exitCode } = evidence;
  assert.equal(exitCode, run.exitCode, 'exit code');
  assert.equal(ofKind(records, 'child_exit')[0].exit_code, run.exitCode, 'exit code of the lab itself');
  if (run.isReadyExpected) {
    checkSkippedSteps(evidence, run);
    const held = findRecord(records, 'line_settings', 'held');
    assert.ok(!held.is_echo && !held.is_line_mode, 'raw mode holds');
    checkAnswers(evidence, 'entered', run.modes);
    const firstFrame = findLastFrameRows(records.slice(0, records.findIndex((record) => record.kind === 'ready')));
    assert.ok(isShown(looks.entered, { frameRows: firstFrame }), 'the first frame is whole');
    checkLook(evidence, 'entered', run.modes);
  }
  checkNothingLeft(evidence);
  assert.ok(isShown(looks.after, { text: run.finalText }), `'${run.finalText}' is on the shell's screen`);
  assert.equal(ofKind(records, 'line_after_exit')[0].text, TEXTS.afterExit, 'what the shell reads afterwards');
}

/** The last frame was on the screen when the lab was looked at. */
function checkFrameSeen({ records, looks }, name) {
  const frames = ofKind(records, 'frame').map((record) => record.rows);
  assert.ok(frames.some((frameRows) => isShown(looks[name], { frameRows })), `the frame is whole in '${name}'`);
}

function checkSetupFails(run, { records }) {
  const errors = ofKind(records, 'error').map((record) => record.message);
  const failedStep = run.name.endsWith('alternate-screen') ? 'the hidden cursor' : 'mouse reporting';
  assert.deepEqual(errors, [`Could not turn on ${failedStep}: ${TEXTS.writerError}`], 'the first error');
}

function checkRedirected(run, evidence) {
  const [redirected] = ofKind(evidence.records, 'redirected_stdout');
  assert.equal(redirected.text, `${TEXTS.result}\n`, 'standard output holds only the result');
  checkFrameSeen(evidence, 'typed');
}

function checkInline(run, evidence) {
  const output = joinOutput(evidence.records);
  for (const [label, sequence] of [['alternate screen', '1049'], ['cursor query', '\x1b[6n'], ['clear', '\x1b[2J']]) {
    assert.ok(!output.includes(sequence), `${label} in the output of a prompt`);
  }
  assert.ok(output.includes('\x1b[?25h'), 'the cursor is always shown');
  checkFrameSeen(evidence, 'typed');
}

function checkChildProgram(run, evidence) {
  const { records, looks } = evidence;
  const nothing = Object.fromEntries(Object.keys(run.modes).map((step) => [step, false]));
  checkAnswers(evidence, 'restored', nothing);
  checkAnswers(evidence, 'resumed', run.modes);
  checkLook(evidence, 'resumed', run.modes);
  checkFrameSeen(evidence, 'resumed');
  assert.ok(isShown(looks.after, { text: TEXTS.child }), 'the line of the child on the shell\'s screen');
  assert.ok(!joinOutput(records).includes('\x1b[6n'), 'no question for the cursor');
}

function checkPanicBackground(run, evidence) {
  const { records } = evidence;
  checkHookCalledOnce(records, { thread: 'worker', message: TEXTS.backgroundPanic, isGuardActive: true });
  const hookIndex = records.findIndex((record) => record.kind === 'hook');
  assert.ok(records[hookIndex - 1].text.endsWith('\x1b['), 'the panic came in the middle of a sequence');
  const [kept, ...others] = ofKind(records, 'background_panic');
  assert.equal(others.length, 0, 'one panic is kept');
  assert.equal(kept.thread, 'worker');
  assert.equal(kept.message, TEXTS.backgroundPanic);
  assert.match(kept.location, /interface\.rs:\d+:\d+$/);
  checkAnswers(evidence, 'after-background-panic', run.modes);
  checkLook(evidence, 'repainted', run.modes);
  checkFrameSeen(evidence, 'repainted');
}

function checkPanicOtherThread(run, { records }) {
  const isClaimed = run.name.endsWith('claimed');
  checkInterfacePanic(records, 'interface', !isClaimed);
  assert.equal(findRecord(records, 'guard', 'dropped').is_active, false, 'the holder gave the terminal back');
  const kept = ofKind(records, 'background_panic').map((record) => record.message);
  assert.deepEqual(kept, isClaimed ? [] : [TEXTS.interfacePanic], 'panics kept for the holder');
}

/** The sequences of the guard's other steps, as they are written and undone. */
function listStepSequences({ platform }) {
  return platform === 'windows'
    ? { setup: ['?1049h', '?25l'], teardown: ['?25h', '?1049l'] }
    : {
      setup: ['?1049h', '?25l', '?2004h', '?1004h', '>1u'],
      teardown: ['<1u', '?1004l', '?2004l', '?25h', '?1049l'],
    };
}

/** `enter` came after every other step was written, and `leave` before any was undone. */
function checkAppStepOrder({ records, configuration }) {
  const { setup, teardown } = listStepSequences(configuration);
  const written = records
    .filter((record) => record.kind === 'app_step' || (record.kind === 'output' && record.writer === 'guard'))
    .map((record) => (record.kind === 'app_step' ? `<${record.half}>` : record.text)).join('');
  const beforeEnter = written.slice(0, written.indexOf('<enter>'));
  assert.equal(beforeEnter, setup.map((sequence) => `\x1b[${sequence}`).join(''), 'bytes before the app\'s step');
  const positions = ['<leave>', ...teardown.map((sequence) => `\x1b[${sequence}`)]
    .map((text) => written.indexOf(text));
  assert.ok(positions[0] > written.indexOf('<enter>'), 'the app\'s step is undone');
  assert.deepEqual(positions, positions.toSorted((left, right) => left - right), 'undone in reverse');
}

function checkAppStep(run, evidence) {
  const { records } = evidence;
  checkAppStepOrder(evidence);
  const isLeaveFailing = run.name === 'app-step-leave-fails';
  assert.deepEqual(ofKind(records, 'app_step').map((record) => record.half),
    ['enter', 'leave', ...(isLeaveFailing ? ['leave'] : [])], 'halves of the app\'s step');
  const errors = ofKind(records, 'error').map((record) => record.message);
  if (run.name === 'app-step-panic') checkInterfacePanic(records, 'main', false);
  if (run.name === 'app-step-enter-fails') {
    assert.deepEqual(errors, [`Could not turn on the app's own step: ${TEXTS.appStepError}`]);
  } else {
    assert.deepEqual(errors, isLeaveFailing ? [`Could not undo the app's own step: ${TEXTS.appStepError} once`] : []);
  }
}

function checkPasteSwitch(run, evidence) {
  const { records, configuration } = evidence;
  const isWindows = configuration.platform === 'windows';
  const switches = records.filter((record) => record.kind === 'guard' && record.phase === 'paste-switched');
  const states = records.filter((record) => record.kind === 'terminal_state' && record.phase === 'paste-switched');
  const names = ['on', 'off', 'on-again'].filter((name) => evidence.looks[name] !== undefined);
  assert.equal(switches.length, names.length);
  names.forEach((name, index) => {
    const isOn = name !== 'off' && !isWindows;
    assert.equal(switches[index].active_steps.includes('paste'), isOn, `${name}: step in the report`);
    if (isWindows) assert.equal(switches[index].skipped_steps[0].step, 'paste', `${name}: step listed as skipped`);
    if (Object.keys(states[index].modes).length > 0) {
      assert.equal(states[index].modes[2004], isOn ? 1 : 2, `${name}: mode 2004`);
    }
    checkLook(evidence, name, { ...run.modes, paste: isOn });
  });
  if (run.name === 'paste-switch-panic') checkInterfacePanic(records, 'main', false);
}

const hasStep = (run, action) => run.steps.some((step) => step.action === action);

function checkMouse(run, { records }) {
  const clicks = listEvents(records, 'Mouse').filter((event) => /^(Down|Up)/.test(event.mouse_kind));
  const expected = hasStep(run, 'click') ? ['Down(Left)', 'Up(Left)'] : [];
  assert.deepEqual(clicks.map((event) => event.mouse_kind), expected);
  for (const { column, row } of clicks) assert.deepEqual({ column, row }, CLICKED_CELL);
}

function checkFocus(run, { records, configuration }) {
  const kinds = ofKind(records, 'event').map((record) => record.event.kind).filter((kind) => kind.startsWith('Focus'));
  const isExpected = hasStep(run, 'blur') && configuration.tmux !== 'stock';
  // Windows may report the focus the terminal already had when the lab starts.
  const sinceBlur = kinds.slice(Math.max(kinds.indexOf('FocusLost'), 0));
  assert.deepEqual(sinceBlur, isExpected ? ['FocusLost', 'FocusGained'] : []);
}

function checkKeyboardFlags(run, { records, measured }) {
  const enters = listEvents(records, 'Key').filter((event) => event.code === 'Enter' && event.key_kind === 'Press');
  const isPressed = run.steps.some((step) => step.value === 'Shift+Enter');
  const expected = isPressed ? [measured.interactive.kitty_enter.shift_enter[0].shift] : [];
  assert.deepEqual(enters.map((event) => event.is_shift), expected, 'Shift+Enter');
  const { keyboard_flags: flags } = findRecord(records, 'terminal_state', 'entered');
  assert.equal(flags, measured.kitty_keyboard.pushed_flags, 'keyboard flags while the lab runs');
}

const CHECKS = Object.freeze({
  'exit-clean': () => {},
  'exit-error': (run, { records }) => {
    assert.deepEqual(ofKind(records, 'error').map((record) => record.message), [TEXTS.interfaceError]);
  },
  'exit-panic': (run, { records }) => checkInterfacePanic(records, 'main', false),
  'setup-fails': checkSetupFails,
  redirected: checkRedirected,
  inline: checkInline,
  'child-program': checkChildProgram,
  'panic-background': checkPanicBackground,
  'panic-other-thread': checkPanicOtherThread,
  'app-step': checkAppStep,
  'paste-switch': checkPasteSwitch,
  mouse: checkMouse,
  focus: checkFocus,
  'keyboard-flags': checkKeyboardFlags,
});

/** Checks one run, and names it in the error when something does not hold. */
export function checkRun(scenarioName, run, evidence) {
  try {
    checkEveryRun(run, evidence);
    CHECKS[scenarioName](run, evidence);
  } catch (error) {
    error.message = `${run.name}: ${error.message}`;
    throw error;
  }
}
```

- [ ] **Step 6: The same for a driver that is not JavaScript**

Create `rig/xterm/src/labs/term_lab/cli.mjs`:

```js
/**
 * The terminal laboratory's runs and checks as a command, for a driver that is
 * not written in JavaScript.
 */

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { checkRun } from './checks.mjs';
import { listRuns, SCENARIO_SUMMARIES, STEPS_AFTER_EXIT } from './runs.mjs';

const HELP_TEXT = `Usage:
  node cli.mjs runs <scenario> <configuration-json>
  node cli.mjs check <scenario> <evidence-file>

Commands:
  runs    Print the scenario's runs, and the steps after each, as one JSON object
  check   Exit 0 when the evidence of one run holds, and 1 with the reason when not

The configuration has 'terminal', 'platform' and 'tmux'. The evidence file has
'run', 'records', 'looks', 'exitCode', 'configuration' and 'measured'.
`;

/** Runs one command and returns its exit code. */
export function runTermLabCli(argv, { stdout = process.stdout, stderr = process.stderr } = {}) {
  const [command, scenarioName, value] = argv;
  if (command === '--help') {
    stdout.write(HELP_TEXT);
    return 0;
  }
  if (!['runs', 'check'].includes(command) || !Object.hasOwn(SCENARIO_SUMMARIES, scenarioName ?? '') || !value) {
    stderr.write(`\u274c cli.mjs: missing or unknown arguments.\n${HELP_TEXT}`);
    return 2;
  }
  if (command === 'runs') {
    const runs = listRuns(scenarioName, JSON.parse(value));
    stdout.write(`${JSON.stringify({ runs, stepsAfterExit: STEPS_AFTER_EXIT })}\n`);
    return 0;
  }
  const { run, ...evidence } = JSON.parse(fs.readFileSync(value, 'utf8'));
  try {
    checkRun(scenarioName, run, evidence);
    return 0;
  } catch (error) {
    stderr.write(`${error.message}\n`);
    return 1;
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  process.exitCode = runTermLabCli(process.argv.slice(2));
}
```

- [ ] **Step 7: See them pass**

Run: `node --test "rig/xterm/test/unit/term_lab/*.test.mjs"`

Expected: PASS, 22 tests.

- [ ] **Step 8: Commit**

```sh
git add rig/xterm
git commit -m "test(rig): describe the terminal laboratory's scenarios as data"
```

### Task 9: The laboratory, and both pending proofs

**Files:**

- Create: `rig/xterm/src/labs/term_lab.mjs`, `rig/xterm/src/labs/term_lab/xterm_driver.mjs`, and in `crates/avandar-tui-term/examples/term_lab/`: `main.rs`, `args.rs`, `steps.rs`, `log.rs`, `record.rs`, `app_step.rs`, `writers.rs`, `hook.rs`, `canvas.rs`, `interface.rs`, `session.rs`, `supervisor.rs`, `terminal_state.rs`, `terminal_state/unix.rs`, `terminal_state/windows.rs`
- Modify: `crates/avandar-tui-term/Cargo.toml`

- [ ] **Step 1: The lab file for the browser harness**

Create `rig/xterm/src/labs/term_lab.mjs`:

```js
/** The terminal laboratory: borrowing the terminal and giving it back. */

import { runTermScenario } from './term_lab/run_scenario.mjs';
import { SCENARIO_SUMMARIES } from './term_lab/runs.mjs';
import { createXtermDriver } from './term_lab/xterm_driver.mjs';

function createScenario(scenarioName) {
  return {
    summary: SCENARIO_SUMMARIES[scenarioName],
    isInAll: true,
    tmux: ['none', 'stock', 'full'],
    platforms: ['linux', 'macos', 'windows'],
    run: (runtime) => runTermScenario(createXtermDriver(runtime), scenarioName),
  };
}

export default Object.freeze({
  package: 'avandar-tui-term',
  features: ['mouse'],
  summary: 'Setup and cleanup after an exit, an error and a panic',
  defaultScenario: 'all',
  timeoutMs: 20000,
  scenarios: Object.fromEntries(
    Object.keys(SCENARIO_SUMMARIES).map((scenarioName) => [scenarioName, createScenario(scenarioName)]),
  ),
  ci: { scenario: 'all', tmux: ['none', 'stock', 'full'] },
});
```

Create `rig/xterm/src/labs/term_lab/xterm_driver.mjs`:

```js
/** The terminal laboratory in xterm.js, alone or with tmux in between. */

import { clickCell } from '../../cell_coords.mjs';
import { readCompleteJsonLines, waitForLogRecords, waitForProbeReady } from '../../ready_waiter.mjs';
import { withManagedSession } from '../support/managed_session.mjs';
import { readMeasured } from '../support/measured.mjs';
import { readScreenRows } from '../support/screen_rows.mjs';

function createActions({ bridge, timeoutMs }) {
  const { page } = bridge;
  return {
    press: ({ value }) => page.keyboard.press(value),
    paste: ({ value }) => bridge.pasteText(value),
    click: async ({ value }) => (
      clickCell(page, await bridge.getTerminalState(timeoutMs), value.column, value.row)),
    blur: () => bridge.blurTerminal(),
    focus: () => bridge.focusTerminal(),
  };
}

function createSession(context) {
  const { bridge, session, logPath, timeoutMs, tmuxMode } = context;
  const actions = createActions(context);
  return {
    timeoutMs,
    act: (step) => actions[step.action](step),
    readRecords: () => readCompleteJsonLines(logPath),
    waitForReady: () => waitForProbeReady(logPath, timeoutMs, session.exitPromise),
    waitForRecords: (selectValue, description) => waitForLogRecords(
      logPath, selectValue, { timeoutMs, processExitPromise: session.exitPromise, description }),
    async look() {
      const rows = await readScreenRows(context);
      // Inside tmux, xterm.js shows what tmux itself has turned on.
      return tmuxMode === null
        ? { rows, terminalState: await bridge.getTerminalState(timeoutMs), paneFlags: null }
        : { rows, terminalState: null, paneFlags: session.readPaneFlags() };
    },
    waitForExit: async () => (await session.waitForExit(timeoutMs)).exitCode,
  };
}

/** Creates the driver for the configuration of `runtime`. */
export function createXtermDriver(runtime) {
  const configuration = { terminal: 'xterm', ...runtime.configuration };
  return {
    configuration,
    measured: readMeasured(configuration),
    runLab: (run, useSession) => withManagedSession(
      runtime, run.args, (context) => useSession(createSession(context)), run.name),
  };
}
```

- [ ] **Step 2: See it fail**

Run: `just xterm term_lab exit-clean`

Expected: FAIL with ``no example target named `term_lab` in `avandar-tui-term` package``.

- [ ] **Step 3: Declare the example**

In `crates/avandar-tui-term/Cargo.toml`, replace:

```toml
workspace = true
```

with:

```toml
workspace = true

[dev-dependencies]
ratatui = { workspace = true, features = ["crossterm"] }
serde_json.workspace = true

[target.'cfg(unix)'.dev-dependencies]
rustix = { workspace = true, features = ["termios"] }

[[example]]
name = "term_lab"
required-features = ["mouse"]
```

- [ ] **Step 4: Its command line and its log**

The log has two writers, the supervisor and the lab it starts. The supervisor empties the file and both append.

Create `crates/avandar-tui-term/examples/term_lab/main.rs`:

```rust
//! Laboratory for borrowing the terminal and giving it back.
//!
//! It draws a frame that fills the screen, writes what happens to a log of JSON
//! lines, and can fail or panic at every point where the guard has to clean up.
//! With `--supervise` it runs itself as a child in the same terminal, and then
//! asks the terminal what was left on.

mod app_step;
mod args;
mod canvas;
mod hook;
mod interface;
mod log;
mod record;
mod session;
mod steps;
mod supervisor;
mod terminal_state;
mod writers;

use std::error::Error;
use std::io::{self, Write};
use std::process::ExitCode;

use args::Invocation;

/// What can fail on any thread of the laboratory.
type LabResult<T> = Result<T, Box<dyn Error + Send + Sync>>;

fn main() -> ExitCode {
    match run() {
        Ok(exit_code) => exit_code,
        Err(error) => {
            log::record_if_open(&record::create_error_record(error.as_ref()));
            eprintln!("❌ term_lab: {}", record::describe_error(error.as_ref()));
            ExitCode::FAILURE
        }
    }
}

fn run() -> LabResult<ExitCode> {
    match args::parse_args(std::env::args().skip(1))? {
        Invocation::Help => print!("{}", args::HELP),
        Invocation::PrintLine(line) => println!("{line}"),
        Invocation::Supervise(options) => return supervisor::supervise(&options),
        Invocation::Run(options) => {
            session::run_session(&options)?;
            // The terminal is the shell's again, so this is the app's result.
            println!("{}", interface::RESULT_LINE);
        }
    }
    io::stdout().flush()?;
    Ok(ExitCode::SUCCESS)
}
```

Create `crates/avandar-tui-term/examples/term_lab/args.rs`:

```rust
//! The laboratory's command line.

use std::path::PathBuf;

use avandar_tui_term::guard::TerminalStep;
use avandar_tui_term::screen::ScreenChoice;

use super::steps::{list_step_names, parse_step};

/// The `--help` text.
pub const HELP: &str = "\
Borrow the terminal, fail in a chosen way, and log what happened.

Usage: term_lab [--log <path>] [options]

Options:
  -h, --help                  Show this help and exit
  --log <path>                JSON lines output (default: term_lab.jsonl)
  --profile full|inline       Steps to take. full adds focus, keyboard flags and
                              the mouse to a full screen (default: full)
  --screen stdout|stderr|tty  Where to draw (default: stdout)
  --without <step>            Leave a step out. Repeatable
  --app-step[=fail|=fail-leave]
                              Set up the mouse as the app's own step. Its enter
                              fails with =fail, its first leave with =fail-leave
  --fail-after <step>         The guard's writer fails once after that step
  --ui-thread same|other|other-claimed
                              The thread the interface runs on: the one with the
                              guard, another, or another that claims the terminal
  --log-output                Log every byte that is written to the terminal
  --supervise                 Run the same command as a child, then log what it
                              left on and one line of input
  --redirect-stdout           With --supervise, send the child's standard output
                              to a file and log what is in it

Steps: raw-mode, alternate-screen, hidden-cursor, paste, focus, keyboard-flags,
mouse, app

Keys:
  q   Restore and exit             e   Return an error through main
  !   Panic on this thread         t   Panic on another thread in a frame
  s   Run a child program          p   Turn whole pastes on or off
  F2  Write a fence to the log

Examples:
  term_lab --log term.jsonl
  term_lab --supervise --app-step=fail-leave --log-output
";

/// Which settings the guard starts from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    Full,
    Inline,
}

/// How the app's own step behaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppStep {
    Works,
    EnterFails,
    FirstLeaveFails,
}

/// The thread that runs the interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterfaceThread {
    Same,
    Other,
    OtherClaimed,
}

/// One run of the laboratory.
#[derive(Debug, Clone)]
pub struct LabOptions {
    pub log_path: PathBuf,
    pub profile: Profile,
    pub screen: ScreenChoice,
    pub left_out_steps: Vec<TerminalStep>,
    pub app_step: Option<AppStep>,
    pub failing_after: Option<TerminalStep>,
    pub interface_thread: InterfaceThread,
    pub should_log_output: bool,
    pub should_redirect_stdout: bool,
    /// What a supervisor passes on to its child.
    pub child_arguments: Vec<String>,
}

impl Default for LabOptions {
    fn default() -> Self {
        Self {
            log_path: "term_lab.jsonl".into(),
            profile: Profile::Full,
            screen: ScreenChoice::Stdout,
            left_out_steps: Vec::new(),
            app_step: None,
            failing_after: None,
            interface_thread: InterfaceThread::Same,
            should_log_output: false,
            should_redirect_stdout: false,
            child_arguments: Vec::new(),
        }
    }
}

/// What a command line asks for.
#[derive(Debug)]
pub enum Invocation {
    Help,
    /// Print one line and exit, as the program the lab starts with `s`.
    PrintLine(String),
    Supervise(LabOptions),
    Run(LabOptions),
}

/// Reads a command line.
///
/// # Errors
///
/// A sentence for a flag or a value that does not exist.
pub fn parse_args(arguments: impl Iterator<Item = String>) -> Result<Invocation, String> {
    let mut arguments = arguments;
    let mut options = LabOptions::default();
    let mut is_supervised = false;
    while let Some(flag) = arguments.next() {
        let mut read_value = || {
            arguments
                .next()
                .ok_or_else(|| format!("{flag} needs a value"))
        };
        match flag.as_str() {
            "-h" | "--help" => return Ok(Invocation::Help),
            "--print-line" => return Ok(Invocation::PrintLine(read_value()?)),
            "--supervise" => is_supervised = true,
            "--redirect-stdout" => options.should_redirect_stdout = true,
            _ => {
                let value = takes_value(&flag).then(&mut read_value).transpose()?;
                apply_flag(&mut options, &flag, value.as_deref().unwrap_or_default())?;
                options.child_arguments.push(flag);
                options.child_arguments.extend(value);
            }
        }
    }
    Ok(if is_supervised {
        Invocation::Supervise(options)
    } else {
        Invocation::Run(options)
    })
}

fn takes_value(flag: &str) -> bool {
    let flags = [
        "--log",
        "--profile",
        "--screen",
        "--without",
        "--fail-after",
        "--ui-thread",
    ];
    flags.contains(&flag)
}

fn apply_flag(options: &mut LabOptions, flag: &str, value: &str) -> Result<(), String> {
    match flag {
        "--log" => options.log_path = value.into(),
        "--log-output" => options.should_log_output = true,
        "--app-step" => options.app_step = Some(AppStep::Works),
        "--app-step=fail" => options.app_step = Some(AppStep::EnterFails),
        "--app-step=fail-leave" => options.app_step = Some(AppStep::FirstLeaveFails),
        "--without" => options.left_out_steps.push(read_step(value)?),
        "--fail-after" => options.failing_after = Some(read_step(value)?),
        "--profile" => {
            options.profile = match value {
                "full" => Profile::Full,
                "inline" => Profile::Inline,
                _ => return Err(format!("unknown profile '{value}'")),
            }
        }
        "--screen" => {
            options.screen = match value {
                "stdout" => ScreenChoice::Stdout,
                "stderr" => ScreenChoice::Stderr,
                "tty" => ScreenChoice::ControllingTerminal,
                _ => return Err(format!("unknown screen '{value}'")),
            }
        }
        "--ui-thread" => {
            options.interface_thread = match value {
                "same" => InterfaceThread::Same,
                "other" => InterfaceThread::Other,
                "other-claimed" => InterfaceThread::OtherClaimed,
                _ => return Err(format!("unknown thread '{value}'")),
            }
        }
        _ => return Err(format!("unknown argument '{flag}', see --help")),
    }
    Ok(())
}

fn read_step(name: &str) -> Result<TerminalStep, String> {
    parse_step(name).ok_or_else(|| {
        format!(
            "unknown step '{name}', expected one of {}",
            list_step_names()
        )
    })
}
```

Create `crates/avandar-tui-term/examples/term_lab/steps.rs`:

```rust
//! The guard's steps by name, for options and for the log.

use avandar_tui_term::guard::TerminalStep;

/// Each step, its name, and the last bytes that turn it on where a sequence
/// does.
const STEPS: [(TerminalStep, &str, &str); 8] = [
    (TerminalStep::RawMode, "raw-mode", ""),
    (
        TerminalStep::AlternateScreen,
        "alternate-screen",
        "\x1b[?1049h",
    ),
    (TerminalStep::HiddenCursor, "hidden-cursor", "\x1b[?25l"),
    (TerminalStep::Paste, "paste", "\x1b[?2004h"),
    (TerminalStep::Focus, "focus", "\x1b[?1004h"),
    (TerminalStep::KeyboardFlags, "keyboard-flags", "\x1b[>1u"),
    (TerminalStep::Mouse, "mouse", "\x1b[?1006h"),
    (TerminalStep::App, "app", "\x1b[?1003l"),
];

/// The step an option names.
pub fn parse_step(name: &str) -> Option<TerminalStep> {
    STEPS
        .iter()
        .find(|(_, step_name, _)| *step_name == name)
        .map(|(step, ..)| *step)
}

/// The name of a step in the log.
pub fn step_to_name(step: TerminalStep) -> &'static str {
    STEPS
        .iter()
        .find(|(known_step, ..)| *known_step == step)
        .map_or("unknown", |(_, name, _)| name)
}

/// The bytes after which a step is on. Empty for one that writes none.
pub fn step_to_last_bytes(step: TerminalStep) -> &'static [u8] {
    STEPS
        .iter()
        .find(|(known_step, ..)| *known_step == step)
        .map_or(b"", |(_, _, bytes)| bytes.as_bytes())
}

/// Every step name, for the help text and for errors.
pub fn list_step_names() -> String {
    STEPS.map(|(_, name, _)| name).join(", ")
}
```

Create `crates/avandar-tui-term/examples/term_lab/log.rs`:

```rust
//! The log of the process: flushed, numbered JSON lines.
//!
//! It is one value for the whole process because the panic hook and the app's
//! own step, which are plain functions, write to it too.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};

use serde_json::{Value, json};

static LOG: OnceLock<Log> = OnceLock::new();

/// A log that a supervisor and its child append to in turn.
#[derive(Debug)]
pub struct Log {
    process: &'static str,
    path: PathBuf,
    state: Mutex<LogState>,
}

#[derive(Debug)]
struct LogState {
    file: File,
    sequence: u64,
}

/// Opens the log of this process, which names itself in every record.
pub fn open(path: &Path, process: &'static str, should_clear: bool) -> io::Result<&'static Log> {
    if should_clear {
        File::create(path)?;
    }
    let log = Log {
        process,
        path: path.to_owned(),
        state: Mutex::new(LogState {
            file: OpenOptions::new().append(true).create(true).open(path)?,
            sequence: 0,
        }),
    };
    Ok(LOG.get_or_init(|| log))
}

/// Records `value` if the log was opened, for code that has no log at hand. A
/// log that cannot be written is not worth a second failure.
pub fn record_if_open(value: &Value) {
    if let Some(log) = LOG.get() {
        let _ = log.record(value.clone());
    }
}

impl Log {
    /// Appends one record and flushes it, so that a harness can follow along.
    pub fn record(&self, mut value: Value) -> io::Result<()> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.sequence += 1;
        value["process"] = json!(self.process);
        value["sequence"] = json!(state.sequence);
        let mut line = serde_json::to_vec(&value)?;
        line.push(b'\n');
        // One write, so that a record is never read in half.
        state.file.write_all(&line)
    }

    /// Records that every mode is on and the first frame is drawn, then makes
    /// the file a harness waits for before it sends any input.
    pub fn record_ready(&self) -> io::Result<()> {
        self.record(json!({"kind": "ready"}))?;
        std::fs::write(self.path_with(".ready"), b"ready\n")
    }

    /// The log's path with something added to its name.
    pub fn path_with(&self, suffix: &str) -> PathBuf {
        let mut path = self.path.clone().into_os_string();
        path.push(suffix);
        path.into()
    }
}
```

Create `crates/avandar-tui-term/examples/term_lab/record.rs`:

```rust
//! Records that more than one part of the laboratory writes.

use std::error::Error;

use avandar_tui_term::guard::{GuardReport, SkipReason};
use avandar_tui_term::panic::BackgroundPanic;
use crossterm::event::{Event, KeyModifiers};
use serde_json::{Value, json};

use super::steps::step_to_name;

/// What the guard holds, and what just happened to it.
pub fn create_guard_record(phase: &str, is_active: bool, report: &GuardReport) -> Value {
    let active_steps: Vec<_> = report
        .active_steps
        .iter()
        .map(|step| step_to_name(*step))
        .collect();
    let skipped_steps: Vec<_> = report
        .skipped_steps
        .iter()
        .map(|skipped| {
            let reason = match &skipped.reason {
                SkipReason::Unsupported => "unsupported",
                SkipReason::AlwaysOn => "always-on",
                SkipReason::Refused { .. } => "refused",
                _ => "unknown",
            };
            json!({"step": step_to_name(skipped.step), "reason": reason})
        })
        .collect();
    json!({
        "kind": "guard",
        "phase": phase,
        "is_active": is_active,
        "active_steps": active_steps,
        "skipped_steps": skipped_steps,
    })
}

/// An event as crossterm gave it.
pub fn create_event_record(event: &Event) -> Value {
    let fields = match event {
        Event::Key(key) => json!({
            "kind": "Key",
            "code": format!("{:?}", key.code),
            "key_kind": format!("{:?}", key.kind),
            "is_shift": key.modifiers.contains(KeyModifiers::SHIFT),
        }),
        Event::Mouse(mouse) => json!({
            "kind": "Mouse",
            "mouse_kind": format!("{:?}", mouse.kind),
            "column": mouse.column,
            "row": mouse.row,
        }),
        Event::Paste(text) => json!({"kind": "Paste", "text": text}),
        Event::Resize(columns, rows) => json!({"kind": "Resize", "columns": columns, "rows": rows}),
        Event::FocusGained => json!({"kind": "FocusGained"}),
        Event::FocusLost => json!({"kind": "FocusLost"}),
    };
    json!({"kind": "event", "event": fields})
}

/// A panic that the toolkit kept for the app.
pub fn create_background_panic_record(background_panic: &BackgroundPanic) -> Value {
    json!({
        "kind": "background_panic",
        "thread": background_panic.thread_name,
        "location": background_panic.location,
        "message": background_panic.message,
    })
}

/// An error with everything that caused it, for example what `main` returns.
pub fn create_error_record(error: &(dyn Error + 'static)) -> Value {
    json!({"kind": "error", "message": describe_error(error)})
}

/// An error and its causes in one sentence.
pub fn describe_error(error: &(dyn Error + 'static)) -> String {
    error.source().map_or_else(
        || error.to_string(),
        |source| format!("{error}: {}", describe_error(source)),
    )
}
```

- [ ] **Step 5: What it can make go wrong**

Create `crates/avandar-tui-term/examples/term_lab/app_step.rs`:

```rust
//! An app's own mouse setup, as the app step of the guard.
//!
//! It shows the shape and does not recommend the sequence: the last two resets
//! switch all mouse reporting off in the terminals this was measured in.

use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};

use avandar_tui_term::guard::TerminalSettings;
use crossterm::ExecutableCommand;
use crossterm::event::{DisableMouseCapture, EnableMouseCapture};
use serde_json::json;

use super::args::AppStep;
use super::log::record_if_open;

static SHOULD_FAIL_LEAVE: AtomicBool = AtomicBool::new(false);

/// Adds the step to `settings`.
pub fn add_app_step(settings: TerminalSettings, app_step: AppStep) -> TerminalSettings {
    SHOULD_FAIL_LEAVE.store(app_step == AppStep::FirstLeaveFails, Ordering::SeqCst);
    let enter = if app_step == AppStep::EnterFails {
        enter_mouse_and_fail
    } else {
        enter_mouse
    };
    settings.with_app_step(enter, leave_mouse)
}

fn enter_mouse(writer: &mut dyn Write) -> io::Result<()> {
    record_half("enter");
    writer.execute(EnableMouseCapture)?;
    writer.write_all(b"\x1b[?1002l\x1b[?1003l")?;
    writer.flush()
}

fn enter_mouse_and_fail(writer: &mut dyn Write) -> io::Result<()> {
    enter_mouse(writer)?;
    Err(io::Error::other("the app step was told to fail"))
}

fn leave_mouse(writer: &mut dyn Write) -> io::Result<()> {
    record_half("leave");
    if SHOULD_FAIL_LEAVE.swap(false, Ordering::SeqCst) {
        return Err(io::Error::other("the app step was told to fail once"));
    }
    writer.execute(DisableMouseCapture).map(|_| ())
}

fn record_half(half: &str) {
    record_if_open(&json!({"kind": "app_step", "half": half}));
}
```

Create `crates/avandar-tui-term/examples/term_lab/writers.rs`:

```rust
//! Writers that watch or disturb what goes to the terminal.

use std::io::{self, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::json;

use super::log::record_if_open;

/// Logs what it passes on, one record for everything up to a flush.
pub struct LoggedWriter<W> {
    inner: W,
    /// Who writes, or nothing to log nothing.
    name: Option<&'static str>,
    unlogged_bytes: Vec<u8>,
}

impl<W: Write> LoggedWriter<W> {
    pub const fn new(inner: W, name: Option<&'static str>) -> Self {
        Self {
            inner,
            name,
            unlogged_bytes: Vec::new(),
        }
    }
}

impl<W: Write> Write for LoggedWriter<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let num_written = self.inner.write(bytes)?;
        if self.name.is_some() {
            self.unlogged_bytes.extend_from_slice(&bytes[..num_written]);
        }
        Ok(num_written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()?;
        if !self.unlogged_bytes.is_empty() {
            let bytes = std::mem::take(&mut self.unlogged_bytes);
            let text = String::from_utf8_lossy(&bytes);
            record_if_open(&json!({"kind": "output", "writer": self.name, "text": text}));
        }
        Ok(())
    }
}

/// Fails exactly one write: the first one after some bytes were written.
pub struct FailingWriter<W> {
    inner: W,
    /// The bytes it waits for, or nothing once it has failed.
    awaited_bytes: Option<&'static [u8]>,
    written_bytes: Vec<u8>,
}

impl<W: Write> FailingWriter<W> {
    pub const fn new(inner: W, awaited_bytes: Option<&'static [u8]>) -> Self {
        Self {
            inner,
            awaited_bytes,
            written_bytes: Vec::new(),
        }
    }
}

impl<W: Write> Write for FailingWriter<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self
            .awaited_bytes
            .is_some_and(|awaited_bytes| self.written_bytes.ends_with(awaited_bytes))
        {
            self.awaited_bytes = None;
            return Err(io::Error::other("the writer was told to fail"));
        }
        let num_written = self.inner.write(bytes)?;
        if self.awaited_bytes.is_some() {
            self.written_bytes.extend_from_slice(&bytes[..num_written]);
        }
        Ok(num_written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

/// Runs a function in the middle of an escape sequence, once for each time it
/// is asked to: the worst place for another thread to print.
pub struct InterruptedWriter<W> {
    inner: W,
    interrupt: fn(),
    is_interrupt_due: Arc<AtomicBool>,
}

impl<W: Write> InterruptedWriter<W> {
    pub const fn new(inner: W, interrupt: fn(), is_interrupt_due: Arc<AtomicBool>) -> Self {
        Self {
            inner,
            interrupt,
            is_interrupt_due,
        }
    }
}

impl<W: Write> Write for InterruptedWriter<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let num_written = self.inner.write(bytes)?;
        if bytes[..num_written].ends_with(b"\x1b[")
            && self.is_interrupt_due.swap(false, Ordering::SeqCst)
        {
            self.inner.flush()?;
            (self.interrupt)();
        }
        Ok(num_written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}
```

Create `crates/avandar-tui-term/examples/term_lab/hook.rs`:

```rust
//! The laboratory's own panic hook, which is there before the toolkit's.

use std::panic::PanicHookInfo;
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::thread;

use avandar_tui_term::guard::TerminalGuard;
use avandar_tui_term::panic::install_panic_hook;
use serde_json::json;

use super::log::record_if_open;

/// The guard of this process, which the hook looks at and does not keep alive.
static GUARD: Mutex<Weak<Mutex<TerminalGuard>>> = Mutex::new(Weak::new());

/// Installs a hook that logs, and then the toolkit's. Rust's own prints last.
pub fn install_hooks() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        record_panic(info);
        default_hook(info);
    }));
    install_panic_hook();
}

/// Tells the hook which guard to look at.
pub fn watch_guard(guard: &Arc<Mutex<TerminalGuard>>) {
    *GUARD.lock().unwrap_or_else(PoisonError::into_inner) = Arc::downgrade(guard);
}

fn record_panic(info: &PanicHookInfo<'_>) {
    let payload = info.payload();
    let message = payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied());
    record_if_open(&json!({
        "kind": "hook",
        "thread": thread::current().name(),
        "message": message,
        "is_guard_active": is_guard_active(),
    }));
}

/// Whether the terminal is borrowed now, or nothing when that cannot be told.
fn is_guard_active() -> Option<bool> {
    let guard = GUARD
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .upgrade()?;
    let guard = guard.try_lock().ok()?;
    Some(guard.is_active())
}
```

- [ ] **Step 6: What it draws, and its keys**

Create `crates/avandar-tui-term/examples/term_lab/canvas.rs`:

```rust
//! What the laboratory draws on: a frame that fills the screen, or one line.

use std::io::{self, Write};

use avandar_tui_term::screen::TerminalOutput;
use ratatui::backend::CrosstermBackend;
use ratatui::buffer::{Buffer, CellWidth};
use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use ratatui::{Frame, Terminal};

use super::args::Profile;
use super::writers::{InterruptedWriter, LoggedWriter};

/// The writer frames go through.
pub type FrameWriter = InterruptedWriter<LoggedWriter<TerminalOutput>>;

/// Fills every row, with characters of one and two cells outside ASCII.
const FILLER: &str = "é界 ─ü🦀 ";

/// Where frames go.
pub enum Canvas {
    Screen(Box<Terminal<CrosstermBackend<FrameWriter>>>),
    Prompt(FrameWriter),
}

impl Canvas {
    pub fn new(profile: Profile, writer: FrameWriter) -> io::Result<Self> {
        Ok(match profile {
            Profile::Full => Self::Screen(Box::new(Terminal::new(CrosstermBackend::new(writer))?)),
            Profile::Inline => Self::Prompt(writer),
        })
    }

    /// Draws `lines` and returns the text of every row that is now drawn.
    pub fn draw(&mut self, lines: &[String]) -> io::Result<Vec<String>> {
        match self {
            Self::Screen(terminal) => {
                let completed = terminal.draw(|frame| draw_lines(frame, lines))?;
                Ok(list_rows(completed.buffer))
            }
            Self::Prompt(writer) => {
                let line = lines.concat();
                writer.write_all(format!("\r\x1b[K{line}").as_bytes())?;
                writer.flush()?;
                Ok(vec![line])
            }
        }
    }

    /// Makes the next `draw` write every cell again. Nothing is asked of the
    /// terminal, unlike with `Terminal::clear`.
    pub fn forget_screen(&mut self) -> io::Result<()> {
        if let Self::Screen(terminal) = self {
            let size = terminal.size()?;
            terminal.resize(Rect::from((ratatui::layout::Position::ORIGIN, size)))?;
        }
        Ok(())
    }

    /// Leaves the shell's next line free. A full screen has nothing to leave.
    pub fn finish(&mut self) -> io::Result<()> {
        if let Self::Prompt(writer) = self {
            writer.write_all(b"\r\n")?;
            writer.flush()?;
        }
        Ok(())
    }
}

fn draw_lines(frame: &mut Frame, lines: &[String]) {
    let area = frame.area();
    let rows: Vec<Line> = (0..area.height)
        .map(|row| {
            let text = lines.get(usize::from(row)).map_or("", String::as_str);
            let filler = FILLER.repeat(usize::from(area.width) / 8);
            Line::from(format!("{row:02} {text} {filler}"))
        })
        .collect();
    frame.render_widget(Paragraph::new(rows), area);
}

/// The text of each row, without the second cell of a wide character and
/// without blanks at the end, which is how terminals report it.
fn list_rows(buffer: &Buffer) -> Vec<String> {
    let area = buffer.area;
    (area.top()..area.bottom())
        .map(|row| {
            let mut text = String::new();
            let mut column = area.left();
            while column < area.right() {
                let symbol = buffer[(column, row)].symbol();
                text.push_str(symbol);
                column += symbol.cell_width().max(1);
            }
            text.trim_end().to_owned()
        })
        .collect()
}
```

Create `crates/avandar-tui-term/examples/term_lab/interface.rs`:

```rust
//! The keys, the frames, and the ways to go wrong between them.

use std::error::Error;
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, PoisonError};
use std::thread;

use avandar_tui_term::guard::TerminalGuard;
use avandar_tui_term::panic::take_background_panics;
use avandar_tui_term::screen::TerminalOutput;
use crossterm::event::{Event, KeyCode, KeyEventKind};
use serde_json::json;

use super::LabResult;
use super::args::LabOptions;
use super::canvas::Canvas;
use super::log::Log;
use super::record::{create_background_panic_record, create_event_record, create_guard_record};
use super::terminal_state::record_terminal_state;
use super::writers::{InterruptedWriter, LoggedWriter};

/// Printed on standard output after a clean exit.
pub const RESULT_LINE: &str = "term_lab result: é 界 🦀";
/// Printed by the program that `s` starts.
const CHILD_LINE: &str = "term_lab child: é 界 🦀";
const INTERFACE_PANIC: &str = "the interface was told to panic";
const BACKGROUND_PANIC: &str = "the worker was told to panic";

/// The interface and everything it changes.
pub struct Interface<'a> {
    guard: &'a Mutex<TerminalGuard>,
    log: &'static Log,
    canvas: Canvas,
    is_interrupt_due: Arc<AtomicBool>,
    frame_number: u32,
    fence_number: u32,
    last_event: String,
}

/// Draws and reads keys until `q`, or fails as a key says.
pub fn run_interface(
    options: &LabOptions,
    guard: &Mutex<TerminalGuard>,
    log: &'static Log,
) -> LabResult<()> {
    let is_interrupt_due = Arc::new(AtomicBool::new(false));
    let output = TerminalOutput::open(options.screen)?;
    let writer = InterruptedWriter::new(
        LoggedWriter::new(output, options.should_log_output.then_some("frame")),
        panic_on_worker,
        Arc::clone(&is_interrupt_due),
    );
    let mut interface = Interface {
        guard,
        log,
        canvas: Canvas::new(options.profile, writer)?,
        is_interrupt_due,
        frame_number: 0,
        fence_number: 0,
        last_event: "none".to_owned(),
    };
    interface.draw(false)?;
    log.record_ready()?;
    while interface.handle_event(&crossterm::event::read()?)? {}
    interface.canvas.finish()?;
    Ok(())
}

/// Panics on a thread of its own, as a background job would, and collects it.
fn panic_on_worker() {
    let worker = thread::Builder::new().name("worker".to_owned());
    let handle = worker.spawn(|| panic!("{BACKGROUND_PANIC}"));
    let _ = handle.map(thread::JoinHandle::join);
}

impl Interface<'_> {
    /// Does what one event asks for, and says whether to go on.
    fn handle_event(&mut self, event: &Event) -> LabResult<bool> {
        let record = create_event_record(event);
        let name = record["event"]["code"].as_str();
        self.last_event = String::from(name.unwrap_or("not a key"));
        self.log.record(record)?;
        let mut is_repaint_due = matches!(event, Event::Resize(..));
        if let Event::Key(key) = event
            && key.kind == KeyEventKind::Press
        {
            match key.code {
                KeyCode::Char('q') => return Ok(false),
                KeyCode::Char('e') => return Err("the interface was told to fail".into()),
                KeyCode::Char('!') => panic!("{INTERFACE_PANIC}"),
                KeyCode::Char('t') => self.is_interrupt_due.store(true, Ordering::SeqCst),
                KeyCode::Char('p') => self.switch_paste()?,
                KeyCode::Char('s') => {
                    self.run_child()?;
                    is_repaint_due = true;
                }
                KeyCode::F(2) => self.write_fence()?,
                _ => {}
            }
        }
        self.draw(is_repaint_due)?;
        self.repaint_after_background_panics()?;
        Ok(true)
    }

    fn draw(&mut self, is_repaint: bool) -> LabResult<()> {
        self.frame_number += 1;
        if is_repaint {
            self.canvas.forget_screen()?;
        }
        let lines = [
            format!("term_lab frame {}", self.frame_number),
            format!(" last event: {}", self.last_event),
        ];
        let rows = self.canvas.draw(&lines)?;
        self.log.record(json!({
            "kind": "frame",
            "number": self.frame_number,
            "is_repaint": is_repaint,
            "rows": rows,
        }))?;
        Ok(())
    }

    /// What an app does with a panic on another thread: repaint, and tell.
    fn repaint_after_background_panics(&mut self) -> LabResult<()> {
        let background_panics = take_background_panics();
        if background_panics.is_empty() {
            return Ok(());
        }
        for background_panic in &background_panics {
            self.log
                .record(create_background_panic_record(background_panic))?;
        }
        record_terminal_state(self.log, "after-background-panic")?;
        self.draw(true)
    }

    fn run_child(&self) -> LabResult<()> {
        self.with_guard("restored", TerminalGuard::restore)?;
        record_terminal_state(self.log, "restored")?;
        Command::new(std::env::current_exe()?)
            .args(["--print-line", CHILD_LINE])
            .status()?;
        self.with_guard("resumed", TerminalGuard::resume)?;
        record_terminal_state(self.log, "resumed")?;
        Ok(())
    }

    fn switch_paste(&self) -> LabResult<()> {
        self.with_guard("paste-switched", |guard| {
            let is_paste_on = guard
                .report()
                .active_steps
                .contains(&avandar_tui_term::guard::TerminalStep::Paste);
            guard.set_paste_enabled(!is_paste_on)
        })?;
        record_terminal_state(self.log, "paste-switched")?;
        Ok(())
    }

    fn write_fence(&mut self) -> LabResult<()> {
        self.fence_number += 1;
        self.log
            .record(json!({"kind": "fence", "number": self.fence_number}))?;
        Ok(())
    }

    /// Changes the guard and logs what it holds then.
    fn with_guard<E: Error + Send + Sync + 'static>(
        &self,
        phase: &str,
        change: impl FnOnce(&mut TerminalGuard) -> Result<(), E>,
    ) -> LabResult<()> {
        let mut guard = self.guard.lock().unwrap_or_else(PoisonError::into_inner);
        change(&mut guard)?;
        let record = create_guard_record(phase, guard.is_active(), &guard.report());
        drop(guard);
        self.log.record(record)?;
        Ok(())
    }
}
```

Create `crates/avandar-tui-term/examples/term_lab/session.rs`:

```rust
//! One borrowed terminal, from entering the guard to giving it back.

use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use avandar_tui_term::error::TermError;
use avandar_tui_term::guard::{TerminalGuard, TerminalSettings, TerminalStep};
use avandar_tui_term::panic::{claim_terminal_for_current_thread, take_background_panics};
use avandar_tui_term::screen::TerminalOutput;

use super::LabResult;
use super::app_step::add_app_step;
use super::args::{InterfaceThread, LabOptions, Profile};
use super::hook;
use super::interface::run_interface;
use super::log::{self, Log};
use super::record::{create_background_panic_record, create_error_record, create_guard_record};
use super::steps::step_to_last_bytes;
use super::terminal_state::{record_line_settings, record_terminal_state};
use super::writers::{FailingWriter, LoggedWriter};

/// Runs the interface over a guard until it ends or fails.
pub fn run_session(options: &LabOptions) -> LabResult<()> {
    let log = log::open(&options.log_path, "lab", false)?;
    hook::install_hooks();
    let guard = Arc::new(Mutex::new(enter_guard(options)?));
    hook::watch_guard(&guard);
    record_guard(log, "entered", &guard)?;
    record_line_settings(log, "held")?;
    record_terminal_state(log, "entered")?;

    run_on_chosen_thread(options, &guard, log)?;

    let result = lock(&guard).restore();
    if let Err(error) = &result {
        // Dropping the guard tries once more what could not be undone.
        log.record(create_error_record(error))?;
    }
    record_guard(log, "restored", &guard)?;
    Ok(())
}

fn build_settings(options: &LabOptions) -> TerminalSettings {
    let mut settings = match options.profile {
        Profile::Full => TerminalSettings::full_screen()
            .with_step(TerminalStep::Focus)
            .with_step(TerminalStep::KeyboardFlags)
            .with_step(TerminalStep::Mouse),
        Profile::Inline => TerminalSettings::inline_prompt(),
    };
    for step in &options.left_out_steps {
        settings = settings.without_step(*step);
    }
    options.app_step.map_or(settings, |app_step| {
        // One way to set up the mouse, never both.
        add_app_step(settings.without_step(TerminalStep::Mouse), app_step)
    })
}

/// Enters over the chosen screen, or over a writer when one has to watch or to
/// fail.
fn enter_guard(options: &LabOptions) -> Result<TerminalGuard, TermError> {
    let settings = build_settings(options);
    if !options.should_log_output && options.failing_after.is_none() {
        return TerminalGuard::enter(options.screen, &settings);
    }
    let output = TerminalOutput::open(options.screen)?;
    let name = options.should_log_output.then_some("guard");
    let awaited_bytes = options.failing_after.map(step_to_last_bytes);
    let writer = FailingWriter::new(LoggedWriter::new(output, name), awaited_bytes);
    TerminalGuard::enter_with(writer, &settings)
}

fn run_on_chosen_thread(
    options: &LabOptions,
    guard: &Arc<Mutex<TerminalGuard>>,
    log: &'static Log,
) -> LabResult<()> {
    if options.interface_thread == InterfaceThread::Same {
        return run_interface(options, guard, log);
    }
    let result = thread::scope(|scope| {
        let interface = thread::Builder::new().name("interface".to_owned());
        interface
            .spawn_scoped(scope, || {
                if options.interface_thread == InterfaceThread::OtherClaimed {
                    claim_terminal_for_current_thread();
                }
                run_interface(options, guard, log)
            })
            .map(thread::ScopedJoinHandle::join)
    })?;
    result.unwrap_or_else(|_| report_dead_interface(guard, log))
}

/// What the thread with the guard does when the interface's thread has died:
/// give the terminal back, and then say why.
fn report_dead_interface(guard: &Mutex<TerminalGuard>, log: &'static Log) -> LabResult<()> {
    *lock(guard) = TerminalGuard::inactive();
    record_guard(log, "dropped", guard)?;
    for background_panic in take_background_panics() {
        log.record(create_background_panic_record(&background_panic))?;
        eprintln!("{background_panic}");
        eprintln!("{}", background_panic.message.unwrap_or_default());
    }
    Err("the interface's thread panicked".into())
}

fn record_guard(log: &Log, phase: &str, guard: &Mutex<TerminalGuard>) -> std::io::Result<()> {
    let (is_active, report) = {
        let guard = lock(guard);
        (guard.is_active(), guard.report())
    };
    log.record(create_guard_record(phase, is_active, &report))
}

fn lock(guard: &Mutex<TerminalGuard>) -> std::sync::MutexGuard<'_, TerminalGuard> {
    guard.lock().unwrap_or_else(PoisonError::into_inner)
}
```

- [ ] **Step 7: The supervisor, and what it asks the terminal**

Create `crates/avandar-tui-term/examples/term_lab/supervisor.rs`:

```rust
//! Runs the laboratory as a child, and says what it left behind.

use std::fs::File;
use std::io;
use std::process::{Command, ExitCode, ExitStatus, Stdio};

use serde_json::json;

use super::LabResult;
use super::args::LabOptions;
use super::log::{self, Log};
use super::terminal_state::{record_line_settings, record_terminal_state};

/// Runs the same command without `--supervise` in this terminal, then logs what
/// is still on and the next line of input. Exits as the child did.
pub fn supervise(options: &LabOptions) -> LabResult<ExitCode> {
    let log = log::open(&options.log_path, "supervisor", true)?;
    record_line_settings(log, "before")?;
    let status = run_child(options, log)?;
    log.record(json!({"kind": "child_exit", "exit_code": status.code()}))?;
    record_line_settings(log, "after")?;
    record_terminal_state(log, "after")?;
    log.record(json!({"kind": "supervised"}))?;

    // With every mode off, the terminal adds nothing to what is typed here.
    let mut line = String::new();
    io::stdin().read_line(&mut line)?;
    log.record(json!({"kind": "line_after_exit", "text": line.trim_end_matches(['\r', '\n'])}))?;
    let exit_code = status.code().and_then(|code| u8::try_from(code).ok());
    Ok(exit_code.map_or(ExitCode::FAILURE, ExitCode::from))
}

fn run_child(options: &LabOptions, log: &Log) -> io::Result<ExitStatus> {
    let mut command = Command::new(std::env::current_exe()?);
    // The message of a panic has to stay on the screen.
    command
        .args(&options.child_arguments)
        .env("RUST_BACKTRACE", "0");
    if !options.should_redirect_stdout {
        return command.status();
    }
    let result_path = log.path_with(".stdout");
    let status = command
        .stdout(Stdio::from(File::create(&result_path)?))
        .status()?;
    let text = std::fs::read_to_string(&result_path)?;
    log.record(json!({"kind": "redirected_stdout", "text": text}))?;
    Ok(status)
}
```

Create `crates/avandar-tui-term/examples/term_lab/terminal_state.rs`:

```rust
//! What the terminal and its line settings are, asked from inside.

use std::io;

use serde_json::{Value, json};

use super::log::Log;

#[cfg(unix)]
#[path = "terminal_state/unix.rs"]
mod platform;
#[cfg(windows)]
#[path = "terminal_state/windows.rs"]
mod platform;

/// Whether typed text is echoed and collected into lines.
pub struct LineSettings {
    pub is_echo: bool,
    pub is_line_mode: bool,
    /// All of them, to compare one time with another.
    pub every_setting: String,
}

/// Logs the line settings of the terminal.
pub fn record_line_settings(log: &Log, phase: &str) -> io::Result<()> {
    let settings = platform::read_line_settings()?;
    log.record(json!({
        "kind": "line_settings",
        "phase": phase,
        "is_echo": settings.is_echo,
        "is_line_mode": settings.is_line_mode,
        "every_setting": settings.every_setting,
    }))
}

/// Asks the terminal for every mode the guard sets, and logs the answers. Only
/// while nothing is being typed, because the answers arrive as input. On
/// Windows nothing is asked: the console does not pass such questions on.
pub fn record_terminal_state(log: &Log, phase: &str) -> io::Result<()> {
    let answers = platform::ask_terminal()?;
    let modes: serde_json::Map<String, Value> = answers
        .modes
        .iter()
        .map(|(mode, state)| (mode.to_string(), json!(state)))
        .collect();
    log.record(json!({
        "kind": "terminal_state",
        "phase": phase,
        "modes": modes,
        "keyboard_flags": answers.keyboard_flags,
    }))
}

/// What a terminal answered. A question without an answer has no entry.
#[derive(Debug, Default)]
pub struct TerminalAnswers {
    /// Each mode with its state: 1 for on, 2 for off, 3 and 4 for one that
    /// never changes, 0 for one it does not know.
    pub modes: Vec<(u16, u8)>,
    pub keyboard_flags: Option<u8>,
}
```

Create `crates/avandar-tui-term/examples/term_lab/terminal_state/unix.rs`:

```rust
//! Questions to the controlling terminal, with nothing else reading it.

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::time::{Duration, Instant};

use rustix::termios::{
    LocalModes, OptionalActions, SpecialCodeIndex, Termios, tcgetattr, tcsetattr,
};

use super::{LineSettings, TerminalAnswers};

/// Everything the guard sets, and the mouse mode that nothing here sets.
const MODES: [u16; 8] = [25, 1000, 1002, 1003, 1004, 1006, 1049, 2004];
/// Every terminal answers this one, so its answer ends the wait.
const LAST_QUESTION: &str = "\x1b[c";
const LONGEST_WAIT: Duration = Duration::from_secs(10);

pub fn read_line_settings() -> io::Result<LineSettings> {
    let settings = tcgetattr(open_terminal()?)?;
    // The system's own mark for input it still has to look at again.
    let local_modes = settings.local_modes - LocalModes::PENDIN;
    Ok(LineSettings {
        is_echo: local_modes.contains(LocalModes::ECHO),
        is_line_mode: local_modes.contains(LocalModes::ICANON),
        every_setting: format!(
            "{:?} {:?} {:?} {:?}",
            settings.input_modes, settings.output_modes, settings.control_modes, local_modes
        ),
    })
}

pub fn ask_terminal() -> io::Result<TerminalAnswers> {
    let mut terminal = open_terminal()?;
    let previous_settings = tcgetattr(&terminal)?;
    tcsetattr(
        &terminal,
        OptionalActions::Now,
        &create_reply_settings(&previous_settings),
    )?;
    let reply = ask_and_read(&mut terminal);
    tcsetattr(&terminal, OptionalActions::Now, &previous_settings)?;
    Ok(parse_reply(&reply?))
}

fn open_terminal() -> io::Result<File> {
    OpenOptions::new().read(true).write(true).open("/dev/tty")
}

/// Raw, and a read returns after a tenth of a second with nothing to read.
fn create_reply_settings(settings: &Termios) -> Termios {
    let mut settings = settings.clone();
    settings.make_raw();
    settings.special_codes[SpecialCodeIndex::VMIN] = 0;
    settings.special_codes[SpecialCodeIndex::VTIME] = 1;
    settings
}

fn ask_and_read(terminal: &mut File) -> io::Result<String> {
    let questions = MODES.map(|mode| format!("\x1b[?{mode}$p")).concat();
    terminal.write_all(format!("{questions}\x1b[?u{LAST_QUESTION}").as_bytes())?;
    let deadline = Instant::now() + LONGEST_WAIT;
    let mut reply = Vec::new();
    while Instant::now() < deadline {
        let mut buffer = [0; 1024];
        let num_read = terminal.read(&mut buffer)?;
        reply.extend_from_slice(&buffer[..num_read]);
        let text = String::from_utf8_lossy(&reply);
        if list_answers(&text).any(|answer| answer.ends_with('c')) {
            return Ok(text.into_owned());
        }
    }
    Err(io::Error::other("the terminal did not say what it is"))
}

/// The answers in `reply`, each without its `ESC [ ?`.
fn list_answers(reply: &str) -> impl Iterator<Item = &str> {
    reply.split("\x1b[?").skip(1)
}

fn parse_reply(reply: &str) -> TerminalAnswers {
    let mut answers = TerminalAnswers::default();
    for answer in list_answers(reply) {
        if let Some((mode, state)) = answer
            .strip_suffix("$y")
            .and_then(|numbers| numbers.split_once(';'))
        {
            let mode = mode.parse().ok().filter(|mode| MODES.contains(mode));
            answers.modes.extend(mode.zip(state.parse().ok()));
        } else if let Some(flags) = answer.strip_suffix('u') {
            answers.keyboard_flags = flags.parse().ok();
        }
    }
    answers
}
```

Create `crates/avandar-tui-term/examples/term_lab/terminal_state/windows.rs`:

```rust
//! The console's input mode, which stands in for both the line settings and the
//! modes of a terminal.

use std::io;

use crossterm_winapi::{ConsoleMode, Handle};

use super::{LineSettings, TerminalAnswers};

const ENABLE_LINE_INPUT: u32 = 0x0002;
const ENABLE_ECHO_INPUT: u32 = 0x0004;

pub fn read_line_settings() -> io::Result<LineSettings> {
    let mode = ConsoleMode::from(Handle::current_in_handle()?).mode()?;
    Ok(LineSettings {
        is_echo: mode & ENABLE_ECHO_INPUT != 0,
        is_line_mode: mode & ENABLE_LINE_INPUT != 0,
        every_setting: format!("{mode:#06x}"),
    })
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "matches the other platforms, where asking can fail"
)]
pub fn ask_terminal() -> io::Result<TerminalAnswers> {
    Ok(TerminalAnswers::default())
}
```

- [ ] **Step 8: See one scenario pass**

Run: `just xterm term_lab exit-clean`

Expected: PASS. One JSON line with `"run":"exit-clean","exitCode":0`, then a check mark with `term_lab`. In `Cargo.lock` the package depends on `ratatui`, `rustix` and `serde_json` too.

- [ ] **Step 9: See all of them pass, without tmux and in it**

Run: `just xterm term_lab`, then `just xterm-tmux stock term_lab`, then `just xterm-tmux full term_lab`

Expected: PASS, three times, with 14 scenarios and 21 runs each.

Run: `cargo clippy -p avandar-tui-term --all-targets --all-features --target x86_64-pc-windows-msvc -- -D warnings`

Expected: PASS.

- [ ] **Step 10: Commit**

```sh
git add Cargo.lock crates/avandar-tui-term rig/xterm
git commit -m "test(term): prove setup and restore in a real terminal"
```

- [ ] **Step 11: Prove both pending proofs on CI**

```sh
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: every job succeeds. CI runs every lab in every configuration of its runners, so nothing has to be added to the workflow.

| Pending proof | It holds when | If it does not |
| --- | --- | --- |
| Raw mode holds and text outside ASCII is whole while drawing goes to `CONOUT$` | `redirected` passes in the Windows job. Its run `redirected-tty` presses `x` with no Enter and compares every row with `é界 ─ü🦀`. | In `ConsoleSink::open` in `screen/windows.rs`, set bits `0x0001` and `0x0004` (processed output and terminal sequences) on the drawing handle through `crossterm_winapi::ConsoleMode::from(handle)`. Then prove it again. |
| Text another thread prints in the middle of a frame leaves nothing after a repaint | `panic-background` passes in all three jobs, with and without tmux. The worker's panic prints right after a write that ends in the middle of an escape sequence. | Repaint with `restore`, `resume` and then `Terminal::resize`, which leaves and enters the alternate screen: in the lab's `repaint_after_background_panics`, in the docs of `take_background_panics`, and in the guide of Task 12. Then prove it again. |

One that still does not hold stops this slice: that requirement waits until the spec is changed for it. A note in the docs never stands in for a proof. The Orca and iTerm2 half of the second one is in Task 12.

Other scenarios that see Windows here for the first time read the console's own mode, the outer terminal and the frame. When one fails, `just windows` fetches the lab's log, whose records say what the console answered.

### Task 10: The same scenarios in Orca

**Files:**

- Create: `rig/orca/labs/term_lab.mjs`, `rig/orca/labs/term_lab/orca_driver.mjs`
- Test: `rig/orca/test/term_lab.test.mjs`

- [ ] **Step 1: The failing test**

Create `rig/orca/test/term_lab.test.mjs`:

```js
import assert from 'node:assert/strict';
import { appendFileSync, writeFileSync } from 'node:fs';
import test from 'node:test';

import {
  createRecordsAfterExit, createRecordsUntilReady, FRAME_ROWS, LINE_AFTER_EXIT,
} from '../../xterm/test/fixtures/term_lab_evidence.mjs';
import { TEXTS } from '../../xterm/src/labs/term_lab/runs.mjs';
import termLab from '../labs/term_lab.mjs';

/** The paths the session put into the command it asked Orca to run. */
function readCommandPaths(command) {
  const [, logPath] = command.match(/'--log' '([^']+)'/);
  const [, exitPath] = command.match(/> '([^']+)'; exit$/);
  return { logPath, exitPath };
}

/** A terminal that behaves like the laboratory, whose last line is `lastLine`. */
function createFakeDriver(calls, lastLine) {
  let paths = null;
  let rows = [...FRAME_ROWS];
  const record = (values) => values.forEach(
    (value) => appendFileSync(paths.logPath, `${JSON.stringify(value)}\n`));
  return {
    async create(command) {
      calls.push(['create', command]);
      paths = readCommandPaths(command);
      record(createRecordsUntilReady());
      writeFileSync(`${paths.logPath}.ready`, 'ready');
      return 'term_test';
    },
    readRows: async () => rows,
    async send(handle, text) {
      calls.push(['send', text]);
      if (text === 'q') {
        rows = ['$ lab', TEXTS.result];
        record(createRecordsAfterExit(0));
      }
      if (text === '\r') {
        record([lastLine]);
        writeFileSync(paths.exitPath, '0');
      }
    },
    async waitExit() { calls.push(['exit']); },
    async close() { calls.push(['close']); },
  };
}

function runScenario(scenarioName, calls, lastLine = LINE_AFTER_EXIT) {
  return termLab.scenarios[scenarioName].run({
    program: 'term_lab', binaryPath: '/bin/term_lab', programArgs: ['--extra'],
    tmuxMode: null, timeoutMs: 10_000, driver: createFakeDriver(calls, lastLine),
  });
}

test('a run is typed into the terminal, checked and closed', async () => {
  const calls = [];
  const report = await runScenario('exit-clean', calls);
  assert.deepEqual(report.runs.map(({ run, exitCode }) => [run, exitCode]), [['exit-clean', 0]]);
  assert.match(calls[0][1], /'--extra' '--supervise'/);
  assert.deepEqual(calls.slice(1), [
    ['send', 'q'], ['send', TEXTS.afterExit], ['send', '\r'], ['exit'], ['close'],
  ]);
});

test('a run whose evidence does not hold fails, and its terminal is closed', async () => {
  const calls = [];
  await assert.rejects(
    runScenario('exit-clean', calls, { ...LINE_AFTER_EXIT, text: 'more than was typed' }),
    /exit-clean: what the shell reads afterwards/);
  assert.deepEqual(calls.at(-1), ['close']);
});
```

- [ ] **Step 2: See it fail**

Run: `node --test "rig/orca/test/*.test.mjs"`

Expected: FAIL, one file, with `ERR_MODULE_NOT_FOUND` for `rig/orca/labs/term_lab.mjs`.

- [ ] **Step 3: The lab file and its driver**

Orca's command line sends text and reads the screen. It has no pointer and cannot take the focus away, so `runs.mjs` asks it for neither.

Create `rig/orca/labs/term_lab.mjs`:

```js
/** The terminal laboratory in live Orca, driven by text only. */

import { runTermScenario } from '../../xterm/src/labs/term_lab/run_scenario.mjs';
import { SCENARIO_SUMMARIES } from '../../xterm/src/labs/term_lab/runs.mjs';
import { createOrcaTermDriver } from './term_lab/orca_driver.mjs';

function createScenario(scenarioName) {
  return {
    summary: SCENARIO_SUMMARIES[scenarioName],
    isInAll: true,
    tmux: ['none', 'stock', 'full'],
    run: (runtime) => runTermScenario(createOrcaTermDriver(runtime), scenarioName),
  };
}

export default Object.freeze({
  summary: 'Setup and cleanup after an exit, an error and a panic',
  defaultScenario: 'all',
  scenarios: Object.fromEntries(
    Object.keys(SCENARIO_SUMMARIES).map((scenarioName) => [scenarioName, createScenario(scenarioName)]),
  ),
});
```

Create `rig/orca/labs/term_lab/orca_driver.mjs`:

```js
/** The terminal laboratory in live Orca, alone or with tmux in between. */

import { createConfiguration } from '../../../xterm/src/lab_registry.mjs';
import { readMeasured } from '../../../xterm/src/labs/support/measured.mjs';
import { withOrcaSession } from '../support/terminal_session.mjs';

const KEY_BYTES = Object.freeze({ Enter: '\r', F2: '\x1bOQ' });

function createActions(session) {
  return {
    press: ({ value }) => session.send(KEY_BYTES[value] ?? value),
    // Typed and not pasted. The modes are asked for, and nothing here can paste.
    paste: ({ value }) => session.send(value),
    // Orca's command line has no pointer and cannot take the focus away.
    click: async () => {},
    blur: async () => {},
    focus: async () => {},
  };
}

function createSession(session, timeoutMs) {
  const actions = createActions(session);
  return {
    ...session,
    timeoutMs,
    act: (step) => actions[step.action](step),
    look: async () => ({ rows: await session.getScreenRows(), terminalState: null, paneFlags: null }),
  };
}

/** Creates the driver for the configuration of `runtime`. */
export function createOrcaTermDriver(runtime) {
  const configuration = { terminal: 'orca', ...createConfiguration(runtime.tmuxMode) };
  return {
    configuration,
    measured: readMeasured(configuration),
    // A person's extra arguments come first, so that a run can still be varied.
    runLab: (run, useSession) => withOrcaSession(
      runtime, [...runtime.programArgs, ...run.args],
      (session) => useSession(createSession(session, runtime.timeoutMs))),
  };
}
```

- [ ] **Step 4: See it pass**

Run: `node --test "rig/orca/test/*.test.mjs"`

Expected: PASS, including both new Orca scenario tests and all six signal checks.

- [ ] **Step 5: Commit**

```sh
git add rig/orca
git commit -m "test(term): run the terminal laboratory in Orca"
```

### Task 11: The same scenarios in iTerm2

**Files:**

- Create: `rig/iterm2/driver/labs/term_lab.py`, `rig/iterm2/driver/labs/term_scenarios/__init__.py`, `rig/iterm2/driver/labs/term_scenarios/lab_session.py`
- Test: `rig/iterm2/tests/term_scenarios/__init__.py`, `rig/iterm2/tests/term_scenarios/test_lab_session.py`, `rig/iterm2/tests/term_scenarios/test_run_term_scenario.py`

- [ ] **Step 1: The failing tests**

Create `rig/iterm2/tests/term_scenarios/__init__.py`:

```python
"""Unit tests of driver.labs.term_scenarios, one file per submodule it holds."""
```

Create `rig/iterm2/tests/term_scenarios/test_lab_session.py`:

```python
"""What each step of a run does to the terminal, and what it waits for."""

from __future__ import annotations

import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))

from driver.cli_args import DriverRuntimeError  # noqa: E402
from driver.labs.term_scenarios import lab_session  # noqa: E402
from driver.labs.term_scenarios.lab_session import LabSession, is_shown, matches_pattern  # noqa: E402
from driver.vnc_input import WindowGeometry  # noqa: E402

GEOMETRY = WindowGeometry(
    window_x_pt=0, window_y_pt=0, window_width_pt=800, window_height_pt=600, cols=80, rows=24,
    cell_width_pt=10, cell_height_pt=20,
)


class LabSessionTests(unittest.TestCase):
    def setUp(self) -> None:
        temporary_directory = tempfile.TemporaryDirectory()
        self.addCleanup(temporary_directory.cleanup)
        directory = Path(temporary_directory.name)
        self.log_path = directory / "lab.jsonl"
        self.log_path.touch()
        self.context = mock.Mock(timeout_seconds=0.2)
        self.context.vnc.calibrate_modifiers.return_value = mock.Mock(command_key="super", shift_key="shift")
        handle = mock.Mock(host_log_path=self.log_path, host_exit_path=directory / "exit", guest_tmux_socket="/s")
        self.session = LabSession(self.context, handle, GEOMETRY)

    def _record(self, *records: dict[str, object]) -> None:
        with self.log_path.open("a", encoding="utf-8") as log_file:
            log_file.writelines(json.dumps(record) + "\n" for record in records)

    def _get_sent_tokens(self) -> list[list[str]]:
        return [call.args[0] for call in self.context.vnc.run_tokens.call_args_list]

    def test_keys_go_through_vnc_and_a_paste_through_the_guest_clipboard(self) -> None:
        for key in ("q", "Enter", "Shift+Enter", "!"):
            self.session.take_step({"action": "press", "value": key, "until": None})
        self.session.take_step({"action": "paste", "value": "é界"})
        self.context.vm.write_guest_clipboard.assert_called_once_with("é界")
        plain, enter, shift_enter, exclamation, paste = self._get_sent_tokens()
        self.assertEqual((plain, enter), (["key", "q"], ["key", "enter"]))
        self.assertEqual(shift_enter, lab_session.build_chord_tokens("enter", ("shift",)))
        self.assertEqual(exclamation, lab_session.build_chord_tokens("1", ("shift",)))
        self.assertEqual(paste, lab_session.build_chord_tokens("v", ("super",)))

    def test_a_step_waits_for_a_record_that_comes_after_it(self) -> None:
        self._record({"kind": "event", "event": {"code": "Enter"}})
        step = {"action": "press", "value": "Enter", "until": {"kind": "event", "event": {"code": "Enter"}}}
        with self.assertRaises(DriverRuntimeError):
            self.session.take_step(step)
        answer = {"kind": "event", "event": {"code": "Enter", "kind": "Key"}}
        self.context.vnc.run_tokens.side_effect = lambda _tokens: self._record(answer)
        self.session.take_step(step)

    def test_a_wait_ends_as_soon_as_the_lab_has(self) -> None:
        self.context.timeout_seconds = 60.0
        self.session.session.host_exit_path.touch()
        with self.assertRaisesRegex(DriverRuntimeError, "ended before"):
            self.session.wait_for_record({"kind": "ready"}, 0)

    def test_a_look_keeps_the_rows_also_when_they_are_not_the_expected_ones(self) -> None:
        self._record({"kind": "frame", "rows": ["first"]}, {"kind": "frame", "rows": ["a", "b"]})
        with mock.patch.object(lab_session, "read_tmux_rows", side_effect=[["$"], ["a ", "b"]]):
            self.session.take_step({"action": "look", "value": "entered"})
        self.assertEqual(self.session.looks["entered"]["rows"], ["a ", "b"])
        with mock.patch.object(lab_session, "read_tmux_rows", return_value=["$"]):
            self.session.look_at_text("after", "a result")
        self.assertEqual(self.session.looks["after"]["rows"], ["$"])


class PatternTests(unittest.TestCase):
    def test_a_pattern_matches_a_record_that_has_at_least_its_fields(self) -> None:
        record = {"kind": "event", "event": {"kind": "Key", "code": "Enter"}}
        self.assertTrue(matches_pattern(record, {"kind": "event", "event": {"code": "Enter"}}))
        self.assertFalse(matches_pattern(record, {"event": {"code": "F(2)"}}))
        self.assertFalse(matches_pattern({"kind": "event"}, {"event": {"code": "Enter"}}))

    def test_a_frame_fills_the_screen_and_a_prompt_is_one_of_its_rows(self) -> None:
        self.assertTrue(is_shown(["a ", "b"], ["a", "b", ""], None))
        self.assertFalse(is_shown(["a", "b", "c"], ["a", "b"], None))
        self.assertTrue(is_shown(["$ x", "prompt", ""], ["prompt"], None))
        self.assertTrue(is_shown(["$ the result"], None, "result"))
        self.assertTrue(is_shown(None, None, "rows that cannot be read"))


if __name__ == "__main__":
    unittest.main()
```

Create `rig/iterm2/tests/term_scenarios/test_run_term_scenario.py`:

```python
"""The shared scenarios and checks, reached from Python."""

from __future__ import annotations

import json
from pathlib import Path
import sys
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))

from driver.cli_args import DriverRuntimeError  # noqa: E402
from driver.labs import term_lab, term_scenarios  # noqa: E402

CONFIGURATION = {"terminal": "iterm2", "platform": "macos", "tmux": "none"}


class RunTermScenarioTests(unittest.TestCase):
    def test_every_scenario_of_the_lab_file_has_runs(self) -> None:
        for scenario in term_lab.IN_ALL:
            plan = json.loads(term_scenarios.run_check_script(["runs", scenario, json.dumps(CONFIGURATION)]))
            self.assertTrue(plan["runs"], scenario)
            self.assertEqual(plan["stepsAfterExit"][-1]["until"], {"kind": "line_after_exit"})

    def test_each_run_is_checked_and_the_guest_clipboard_comes_back(self) -> None:
        context = mock.Mock(program="term_lab", tmux_mode=None)
        context.vm.read_guest_clipboard.return_value = "kept"
        evidence = {"records": [], "looks": {}, "exitCode": 1}
        with (
            mock.patch.object(term_scenarios, "_collect_evidence", return_value=evidence),
            self.assertRaisesRegex(DriverRuntimeError, "^exit-error: "),
        ):
            term_scenarios.run_term_scenario(context, scenario="exit-error")
        context.vm.write_guest_clipboard.assert_called_once_with("kept")


if __name__ == "__main__":
    unittest.main()
```

- [ ] **Step 2: See them fail**

Run: `python3 -m unittest discover -s rig/iterm2/tests -p 'test_*.py'`

Expected: FAIL with two errors: ``No module named 'driver.labs.term_scenarios'`` and ``cannot import name 'term_lab' from 'driver.labs'``.

- [ ] **Step 3: Keys, looks and evidence from Python**

The package is inside `labs/` because it names the lab, and nothing outside that directory may.

Create `rig/iterm2/driver/labs/term_scenarios/lab_session.py`:

```python
"""One running terminal laboratory: its input, its log and its screen."""

from __future__ import annotations

from collections.abc import Callable, Mapping
from typing import TYPE_CHECKING

from driver.cli_args import DriverRuntimeError
from driver.interactive_steps import ensure_iterm_window_focused
from driver.iterm_window import GuestItermSession, query_frontmost_app_name
from driver.labs.support import read_tmux_rows
from driver.vnc_input import (
    WindowGeometry,
    build_chord_tokens,
    build_click_tokens,
    cell_center_to_vnc_pixels,
    outside_focus_point_vnc_pixels,
)
from driver.wait_helpers import poll_until, read_complete_jsonl_records

if TYPE_CHECKING:
    from driver.scenarios.runtime_context import ScenarioRuntimeContext

NAMED_KEYS = {"Enter": "enter", "F2": "f2"}


def matches_pattern(value: object, pattern: object) -> bool:
    """Checks whether `value` has every field of `pattern`, at any depth."""
    if not isinstance(pattern, Mapping):
        return value == pattern
    return isinstance(value, Mapping) and all(
        matches_pattern(value.get(key), expected) for key, expected in pattern.items()
    )


def is_shown(rows: list[str] | None, frame_rows: list[str] | None, text: str | None) -> bool:
    """Checks for the whole last frame, or one text. Rows that cannot be read show it."""
    if rows is None:
        return True
    trimmed = [row.rstrip() for row in rows]
    if text is not None:
        return any(text in row for row in trimmed)
    if frame_rows is None:
        return True
    if len(frame_rows) == 1:
        return frame_rows[0] in trimmed
    # A prompt is one row somewhere on the screen, and a frame is all of it.
    missing_rows = [""] * (len(frame_rows) - len(trimmed))
    return trimmed + missing_rows == frame_rows


class LabSession:
    """Does what a run's steps say, and keeps each look at the screen by name."""

    def __init__(
        self, context: ScenarioRuntimeContext, session: GuestItermSession, geometry: WindowGeometry
    ) -> None:
        self.context, self.session, self.geometry = context, session, geometry
        self.looks: dict[str, dict[str, object]] = {}

    def read_records(self) -> list[dict[str, object]]:
        """Returns every whole record the lab has logged."""
        return read_complete_jsonl_records(self.session.host_log_path)

    def wait_for_record(self, pattern: Mapping[str, object], num_skipped: int) -> dict[str, object]:
        """Waits for a record like `pattern` after the first `num_skipped`."""

        def find() -> dict[str, object] | None:
            for record in self.read_records()[num_skipped:]:
                if matches_pattern(record, pattern):
                    return record
            if self.session.host_exit_path.is_file():
                raise DriverRuntimeError(f"The lab ended before {dict(pattern)}.", "Inspect the archived lab log.")
            return None

        return poll_until(find, self.context.timeout_seconds, f"a record like {dict(pattern)}")

    def look_at_frame(self, name: str) -> None:
        """Waits until the last frame is on the screen, and keeps what is seen."""

        def is_frame_shown(rows: list[str] | None) -> bool:
            frames = [record["rows"] for record in self.read_records() if record["kind"] == "frame"]
            return is_shown(rows, frames[-1] if frames else None, None)  # type: ignore[arg-type]

        self._look(name, is_frame_shown)

    def look_at_text(self, name: str, text: str | None) -> None:
        """Waits until `text` is on the screen, and keeps what is seen."""
        self._look(name, lambda rows: is_shown(rows, None, text))

    def _look(self, name: str, is_expected: Callable[[list[str] | None], bool]) -> None:
        """Keeps the last look either way."""

        def read_when_shown() -> bool | None:
            rows = read_tmux_rows(self.context.vm, self.session)
            self.looks[name] = {"rows": rows, "terminalState": None, "paneFlags": None}
            return is_expected(rows) or None

        try:
            poll_until(read_when_shown, self.context.timeout_seconds, f"the screen of '{name}'")
        except DriverRuntimeError:
            # The checks say what is missing, with the rows at hand.
            if name not in self.looks:
                raise

    def take_step(self, step: Mapping[str, object]) -> None:
        """Does one step, and waits for the record it leads to."""
        if step["action"] == "look":
            self.look_at_frame(str(step["value"]))
            return
        num_records = len(self.read_records())
        getattr(self, f"_{step['action']}")(step.get("value"))
        if step.get("until"):
            self.wait_for_record(step["until"], num_records)  # type: ignore[arg-type]

    def _press(self, key: str) -> None:
        shift_key = self.context.vnc.calibrate_modifiers(self.context.vm).shift_key
        if key == "Shift+Enter":
            tokens = build_chord_tokens("enter", (shift_key,))
        elif key == "!":
            # The VNC server maps the symbol to the key without its Shift.
            tokens = build_chord_tokens("1", (shift_key,))
        else:
            tokens = ["key", NAMED_KEYS.get(key, key)]
        self.context.vnc.run_tokens(tokens)

    def _paste(self, text: str) -> None:
        command_key = self.context.vnc.calibrate_modifiers(self.context.vm).command_key
        self.context.vm.write_guest_clipboard(text)
        self.context.vnc.run_tokens(build_chord_tokens("v", (command_key,)))

    def _click(self, cell: Mapping[str, int]) -> None:
        pixels = cell_center_to_vnc_pixels(self.geometry, cell["column"], cell["row"])
        self.context.vnc.run_tokens(build_click_tokens(*pixels))

    def _blur(self, _value: object) -> None:
        self.context.vnc.run_tokens(build_click_tokens(*outside_focus_point_vnc_pixels(self.geometry)))
        poll_until(
            lambda: query_frontmost_app_name(self.context.vm) != "iTerm2" or None,
            self.context.timeout_seconds,
            "another app in front of iTerm2",
        )

    def _focus(self, _value: object) -> None:
        ensure_iterm_window_focused(
            self.context.vm, self.context.vnc, self.geometry, self.context.timeout_seconds
        )
```

Create `rig/iterm2/driver/labs/term_scenarios/__init__.py`:

```python
"""The terminal laboratory's scenarios in the prepared macOS VM.

What a scenario runs and what it asserts is written once, in JavaScript, for
every terminal. This package presses the keys, collects the evidence, and hands
it back to those checks through their command line.
"""

from __future__ import annotations

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
from typing import TYPE_CHECKING

from driver.cli_args import DriverRuntimeError
from driver.interactive_steps import ensure_iterm_window_focused, wait_for_session_exit_and_teardown
from driver.iterm_window import SessionLaunchSpec, launch_iterm_session, resolve_session_geometry
from driver.labs.support import REPOSITORY_ROOT, read_measured
from driver.tart_vm.host_tools import resolve_host_binary
from driver.labs.term_scenarios.lab_session import LabSession
from driver.wait_helpers import read_all_jsonl_records, wait_for_probe_ready

if TYPE_CHECKING:
    from driver.scenarios.runtime_context import ScenarioRuntimeContext

# Prints the runs of a scenario, and checks the evidence of one.
CHECK_SCRIPT = REPOSITORY_ROOT / "rig" / "xterm" / "src" / "labs" / "term_lab" / "cli.mjs"


def run_check_script(arguments: list[str]) -> str:
    """Runs the shared scenario script and returns what it printed, or raises its reason."""
    command = [resolve_host_binary("node", os.environ), str(CHECK_SCRIPT), *arguments]
    completed = subprocess.run(command, capture_output=True, text=True, check=False)
    if completed.returncode != 0:
        raise DriverRuntimeError(completed.stderr.strip(), "Inspect the archived lab log and the VM screenshot.")
    return completed.stdout


def _collect_evidence(
    context: ScenarioRuntimeContext, run: dict[str, object], steps_after_exit: list[dict[str, object]]
) -> dict[str, object]:
    """Launches one run, does its steps, and returns what there is to check."""
    label = context.next_session_id(str(run["name"]))
    session = launch_iterm_session(context.vm, SessionLaunchSpec(
        label,
        context.guest_program_path,
        [*context.extra_args, *run["args"]],  # type: ignore[misc]
        context.tmux_mode,
        context.get_guest_tmux_config_path_from_mode(context.tmux_mode),
    ))
    try:
        if run["isReadyExpected"]:
            wait_for_probe_ready(session.host_log_path, context.timeout_seconds, session.host_exit_path)
        geometry = resolve_session_geometry(context.vm, session, context.timeout_seconds)
        ensure_iterm_window_focused(context.vm, context.vnc, geometry, context.timeout_seconds)
        lab = LabSession(context, session, geometry)
        for step in run["steps"]:  # type: ignore[union-attr]
            lab.take_step(step)
        lab.wait_for_record({"kind": "supervised"}, 0)
        lab.look_at_text("after", run["finalText"])  # type: ignore[arg-type]
        for step in steps_after_exit:
            lab.take_step(step)
        exit_outcome = wait_for_session_exit_and_teardown(session, context.timeout_seconds)
        return {
            "records": read_all_jsonl_records(session.host_log_path),
            "looks": lab.looks,
            "exitCode": exit_outcome["exitCode"],
        }
    finally:
        if context.artifact_dir and session.host_log_path.is_file():
            context.artifact_dir.mkdir(parents=True, exist_ok=True)
            shutil.copy2(session.host_log_path, context.artifact_dir / f"{label}.jsonl")


def _check_evidence(scenario: str, evidence: dict[str, object]) -> None:
    with tempfile.TemporaryDirectory(prefix="tuikit-term-") as directory:
        evidence_path = Path(directory) / "evidence.json"
        evidence_path.write_text(json.dumps(evidence), encoding="utf-8")
        run_check_script(["check", scenario, str(evidence_path)])


def run_term_scenario(context: ScenarioRuntimeContext, scenario: str) -> dict[str, object]:
    """Runs every run of a scenario in the active tmux mode and checks each one."""
    configuration = {"terminal": "iterm2", "platform": "macos", "tmux": context.tmux_mode or "none"}
    plan = json.loads(run_check_script(["runs", scenario, json.dumps(configuration)]))
    measured = read_measured(context.tmux_mode)
    clipboard = context.vm.read_guest_clipboard()
    reports = []
    try:
        for run in plan["runs"]:
            sys.stderr.write(f"==> {context.program} {run['name']} (tmux={configuration['tmux']})\n")
            evidence = _collect_evidence(context, run, plan["stepsAfterExit"])
            _check_evidence(scenario, {"run": run, "configuration": configuration, "measured": measured, **evidence})
            reports.append({"run": run["name"], "exitCode": evidence["exitCode"]})
    finally:
        context.vm.write_guest_clipboard(clipboard)
    return {"scenario": scenario, "runs": reports}
```

Create `rig/iterm2/driver/labs/term_lab.py`:

```python
"""The terminal laboratory in iTerm2: borrowing the terminal and giving it back."""

from __future__ import annotations

from functools import partial

from driver.labs.term_scenarios import run_term_scenario

DEFAULT_SCENARIO = "all"
IN_ALL = (
    "exit-clean",
    "exit-error",
    "exit-panic",
    "setup-fails",
    "redirected",
    "inline",
    "child-program",
    "panic-background",
    "panic-other-thread",
    "app-step",
    "paste-switch",
    "mouse",
    "focus",
    "keyboard-flags",
)
SCENARIOS = {name: partial(run_term_scenario, scenario=name) for name in IN_ALL}
```

- [ ] **Step 4: See them pass**

Run: `python3 -m unittest discover -s rig/iterm2/tests -p 'test_*.py'`

Expected: PASS, including all eight new terminal scenario tests.

- [ ] **Step 5: Commit**

```sh
git add rig/iterm2
git commit -m "test(term): run the terminal laboratory in iTerm2"
```

### Task 11a: Restore reliable color answers before input work (ATK-30)

**Files:** Follow the two paths below. Change only the components that
cause the loss and their regression tests. Keep the existing baselines.

- [ ] **Step 1. Locate each missing answer.**

Use the first failed reports from the width run if available. Compare a
single run with the loaded run below, recording the revision, versions,
private tmux socket, terminal readiness, query write, response bytes and
read deadline for each session. Keep traces outside the source tree.

| Path | Where to trace | What must be explained |
| --- | --- | --- |
| Orca, tmux, batch | `rig/orca/labs/support/terminal_session.mjs`, `rig/probe/src/probe_sections/mod.rs` and `rig/probe/src/armed_color.rs` | Which boundary loses the OSC 11 background answer when terminals start together |
| iTerm2 VM, full tmux | `rig/iterm2/driver/guest_scripts.py`, `driver/scenarios/__init__.py` and `driver/wait_helpers.py` under `rig/iterm2` | Where the OSC 4 palette round trip before or after the clipboard operation stalls |

Establish each cause separately. If either is unknown, keep ATK-30 open
and stop the handoff. Twenty lucky passes cannot explain a missed answer.

- [ ] **Step 2. Reproduce the observed order, then repair it.**

Capture that order as a deterministic test at the responsible boundary.
For example, drive the session with a fake terminal that records when the
reader is armed and when the answer arrives. For the guest, script the
two palette replies on opposite sides of the clipboard write. Require
the correct reply for each request and an error if the reply never comes.
Use the affected suites below, adding the test to the suite that owns the
failure. See the test fail for the recorded reason before changing the
implementation. Fix the first demonstrated loss, then run the tests again.

```sh
node --test rig/orca/test/terminal_session.test.mjs
cargo test --locked -p rig-probe
python3 -B -m unittest discover -s rig/iterm2/tests -p 'test_outer_terminal_fence_unit.py'
python3 -B -m unittest discover -s rig/iterm2/tests -p 'test_*.py'
```

All must pass. Keep deadlines bounded. Do not add fixed waits, rerun a failed probe automatically or make
answers optional. Commit the tested changes, including new test files,
and run the proof on that clean revision.

```sh
git add -u rig/orca rig/probe rig/iterm2
git diff --cached --stat
git commit -m "fix(rig): preserve color replies under tmux"
```

- [ ] **Step 3. Verify 20 loaded Orca runs and 20 full tmux VM runs.**

Reserve four background Orca terminals and the iTerm2 VM. Each concurrent
build has its own target (ATK-31). Warm each target before starting the
four runners together. Run the complete VM scenarios one at a time so
the palette queries actually run. Keep the reports and diagnostics.

```sh
python3 -B - <<'PY'
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import os
import subprocess
import tempfile
import threading

proof = Path(tempfile.mkdtemp(prefix="atk-30-", dir="target")).resolve()
print(proof, flush=True)
(proof / "revision").write_bytes(subprocess.check_output(["git", "rev-parse", "HEAD"]))
lanes = [dict(os.environ, CARGO_TARGET_DIR=str(proof / f"build-{i}")) for i in range(4)]
for env in lanes:
    subprocess.run(["cargo", "build", "--locked", "-p", "rig-probe",
                    "--example", "capability_probe"], env=env, check=True)

def measure(name, command, baseline, env):
    report = proof / name
    with report.open("wb") as output, (proof / (name + ".log")).open("wb") as errors:
        subprocess.run(command, env=env, stdout=output, stderr=errors, check=True)
        subprocess.run(["node", "rig/xterm/src/expected_compare.mjs", report,
                        "rig/expected/" + baseline], stderr=errors, check=True)

def loaded_probe(index, barrier):
    barrier.wait(timeout=60)
    measure(f"orca-{index}.jsonl", ["./rig/orca/run.sh", "--tmux", "full",
            "capability_probe"], "orca-tmux.json", lanes[index % 4])

with ThreadPoolExecutor(max_workers=4) as pool:
    for start in range(0, 20, 4):
        group = threading.Barrier(4)
        jobs = [pool.submit(loaded_probe, start + lane, group) for lane in range(4)]
        for job in jobs:
            job.result()
for index in range(20):
    measure(f"iterm2-{index}.json", ["./rig/iterm2/run.sh", "capability_probe",
            "--tmux", "full"], "iterm2-tmux-full.json", os.environ)
PY
```

Require 40 successful comparisons and positive evidence of each color
answer, including both guest fences around the clipboard operation. Verify the Orca sessions overlapped.
Preserve any first failure and return to Step 1. Record the causes, fix
revision, regression tests, counts and report locations with ATK-30.
Only a complete clean series on the repaired revision opens the gate
for `m3-term-input`.

### Task 12: Finish

**Files:**

- Create: `docs/term.md`
- Modify: `docs/architecture.md`, `docs/terminals.md`
- Delete: `docs/plans/m3-term-guard.md`

- [ ] **Step 1: Docs**

Create `docs/term.md`:

````markdown
# Borrowing the terminal

`avandar-tui-term` takes the terminal for an app and gives it back. This page
says how its parts fit together and why they are as they are. Signatures and
contracts are in the crate's rustdoc.

crossterm has a command for every mode, and `ratatui::init` sets up a simple
full-screen app in one call. The crate is for what lies around them: a setup
that fails halfway, a program the app starts in the same terminal, a panic on
another thread, and drawing somewhere other than standard output.

| Module | What it answers |
| --- | --- |
| `environment` | What the environment says about the terminal, read once |
| `screen` | Where the app draws, and a writer for it |
| `keyboard` | Keyboard flags, whole pastes and focus events, one function each |
| `guard` | Which modes the app holds, and how they are undone |
| `panic` | What a panic does to a terminal that is held |

None of them owns the event loop, draws, reads a key or starts a thread.

## Where the app draws

`ScreenChoice` names standard output, standard error or the controlling
terminal, and `TerminalOutput` writes to it. An app that prints a result draws
on standard error, so that `app > file` keeps the result clean. One that has to
work with all its streams redirected draws on the controlling terminal.
crossterm reads keys from standard input when it is a terminal and from the
controlling terminal otherwise, so neither needs anything special for input.

On Windows the controlling terminal is `CONOUT$`. A plain file handle to it
passes bytes through the console's code page and garbles everything outside
ASCII, so `screen/windows.rs` writes UTF-16 through `crossterm_winapi`.
`screen/whole_text.rs` holds back a character that arrives in two writes until
the rest is there. It is compiled for tests on every platform.

## The guard

`TerminalSettings` is a set of steps, built from one of two presets:

| Preset | Steps |
| --- | --- |
| `full_screen()` | Raw mode, the alternate screen, a hidden cursor, whole pastes |
| `inline_prompt()` | Raw mode and whole pastes, on the lines the shell is using |

There is no default: which of the two is right depends on the app, and taking
the wrong one by accident would clear someone's screen. An app adds and removes
steps, and there are three more: focus events, keyboard flags and, with the
`mouse` feature, mouse reporting.

**The order is fixed.** Steps are taken in the order of `TerminalStep` and
undone in its exact reverse. Two of them depend on it:

- On Windows crossterm saves the console mode when mouse input starts and puts
  it back when it stops. The saved mode is a raw one, so raw mode has to be
  undone after the mouse.
- Keyboard flags are on a stack that each screen has for itself, so they are
  taken off before the alternate screen is left.

**A step counts from before it writes.** A write that failed may have reached
the terminal in part, so that step is undone like the others. There are two
exceptions. One pop too many of the keyboard flags would take an entry that
belongs to someone else, and turning the mouse off on Windows is an error when
it was never on.

**What a platform lacks is skipped and listed.** `report()` says what is in
force and what was skipped, with the reason. On Windows those are keyboard flags
and whole pastes, which its console does not have, and focus events, which it
always sends. A terminal that refuses the keyboard flags does not stop an app
either: they improve keys, and no binding may depend on them.

**A restore tries everything.** Each step that cannot be undone is in the error,
and the next `restore`, or the drop, tries only those again. The cursor is shown
whether the guard hid it or not, because ratatui hides it while drawing.

The guard never asks the terminal a question. An answer arrives on the same
input as the keys, and could take the app's next key with it.

### Around a child program

`restore`, run the program, `resume`, then ratatui's `Terminal::resize` with the
current size. `resize` draws everything again. `Terminal::clear` would do so too,
but it asks for the cursor's position first. ratatui's inline viewport always
asks, so an app that uses one draws its prompt again from scratch.

### A step of the app's own

`with_app_step` adds a mode this crate does not have, as two plain functions. The
first runs after every other step and the second before any is undone, so both
can rely on everything else. The second one:

- may run twice, and after a first one that did not finish,
- may run in the panic hook, where it must not panic and must not wait for a
  lock the app may hold.

That is why they are functions and not closures: nothing they captured can be
locked, borrowed or half changed when a panic calls them.

An app that sets up the mouse itself does it here, and then does not use
`TerminalStep::Mouse`: mouse reporting is one setting with one owner.

## Panics

Rust runs the panic hook on the thread that panicked, before `catch_unwind` or a
join turns the panic into a value. A hook that always gave the terminal back
would take a live screen away for a panic that the app is about to handle. So
`install_panic_hook` looks at which thread it was:

| Guard | The thread that panicked | What the hook does |
| --- | --- | --- |
| Active | The one that owns the terminal | Restores, then calls the previous hook |
| Active | Another one | Keeps a `BackgroundPanic`, then calls the previous hook |
| None | Any | Calls the previous hook |

An app installs it after its own hooks and before it enters the guard. Its hooks
then log and print on a normal screen.

**A background panic's text may land in the frame.** Rust's own hook prints to
standard error at once. The app learns of it from `take_background_panics`,
repaints with `Terminal::resize`, and tells the user in its own way. Holding the
text back would be worse: a hook cannot keep what it was given, so the app's log
would never see the panic.

**The owner is a thread.** It is the one that called `enter` or `resume`, until
another calls `claim_terminal_for_current_thread`. An app whose interface runs
on another thread than the one that holds the guard claims it there. Without
that, a panic of the interface counts as a background one, and the terminal
comes back only when the guard is dropped.

| Runtime | What follows |
| --- | --- |
| The interface is the future given to `block_on` | Nothing special. It stays on the calling thread, and spawned tasks run on others. |
| A current-thread runtime | A spawned task's panic restores, because it runs on the interface's thread. The app looks at `is_active` and calls `resume`. |
| The interface is itself a spawned task | It may move between threads. Avoid it, or claim the terminal at the top of every pass. |

**Two locks.** `guard/active.rs` keeps the active session behind one lock, which
the hook tries and never waits for. The owning thread and the kept panics are
behind another, under which nothing writes to a terminal and no code of the app
runs. So a background thread can always tell whose terminal it is, and a panic
inside the guard's own work ends in the drop and not in a deadlock.

`ratatui::init` installs a hook that restores for every thread and stays for
good. A process uses that or this guard, never both.

## What is not covered

- `SIGKILL`, `abort` and `std::process::exit` run no restore. An app that ends
  with `exit` calls `restore` first. A build with `panic = "abort"` restores
  from the hook, so only for the thread that owns the terminal.
- Two processes that share a terminal do not know of each other.

## The laboratory

`term_lab` is the example that proves all this in real terminals:

```sh
cargo run -p avandar-tui-term --example term_lab --features mouse -- --log /tmp/term_lab.jsonl
```

It fills the screen, or shows a one-line prompt with `--profile inline`, and
does one thing per key:

| Key | What it does |
| --- | --- |
| `q` | Ends normally |
| `e` | Ends with an error |
| `!` | Panics on the interface's thread |
| `t` | Panics on another thread while a frame is being drawn |
| `s` | Runs another program in the same terminal and comes back |
| `p` | Turns whole pastes on, and off again |
| `F2` | Writes a numbered fence to the log |

`--help` lists the options, which choose the screen, the steps and what fails.
With `--supervise` the lab runs itself as a child, and records the line settings
and the terminal's own mode reports from before and after, so a test compares
the terminal with itself. Every scenario then types a line, clicks and changes
the focus after the lab has ended, and reads what a shell would have read: only
the line may be there.

The scenarios are plain data in `rig/xterm/src/labs/term_lab/runs.mjs`, and the
checks are in `checks.mjs` beside it. The browser harness, Orca and iTerm2 only
bring the keys and collect the evidence, so all of them assert the same.
[`testing.md`](testing.md) has the commands of each layer.
````

In `docs/architecture.md`, after:

```markdown
├── avandar-tui-kit/    the umbrella crate: re-exports the others behind features
```

add:

```markdown
├── avandar-tui-term/   the terminal: borrowing it, giving it back, panics
```

In `docs/architecture.md`, before:

```markdown
├── terminals.md        the first-class terminals and platforms, and what each does
```

add:

```markdown
├── term.md             borrowing the terminal: the guard, panics, where to draw
```

In `docs/architecture.md`, after:

```markdown
| `crossterm` | The terminal backend and input event types. Pinned to the version ratatui 0.30 builds against. |
```

add:

```markdown
| `crossterm_winapi` | Writes text outside ASCII to the Windows console output, without unsafe code. Windows only, and already in crossterm's own tree. |
```

In `docs/architecture.md`, before:

```markdown
## avandar-tui-widgets
```

add:

```markdown
## avandar-tui-term

[Borrowing the terminal](term.md): one guard for every mode an app sets, a panic
hook that knows whose terminal it is, and a writer for the output the app draws
on. It has no default features. `mouse` adds the guard's mouse step.

| Dependency | Term crate use |
| --- | --- |
| `crossterm` | The commands for each mode, and raw mode |
| `crossterm_winapi` | On Windows, the console output an app draws on when it chose the controlling terminal |
| `ratatui-mouse` | Behind `mouse`: the sequences that turn mouse reporting on and off |

Its laboratory uses `ratatui` and `serde_json`, and on Unix `rustix`, to compare
the line settings and the terminal's mode reports from before and after a run.

It is not published and not in the umbrella until its laboratory has passed in
every configuration of [`terminals.md`](terminals.md).

```

In `docs/terminals.md`, replace:

```markdown
and cleanup. Its local Unix, VM and Windows runtime matrices pass. See [testing](testing.md) for the distinction and release gates.
```

with:

```markdown
and cleanup. Its local Unix, VM and Windows runtime matrices pass. See [testing](testing.md) for the distinction and release gates.
`term_lab` asserts that an app takes the terminal and gives it back whole, however
it ends ([guide](term.md#the-laboratory)).
```

In `docs/terminals.md`, replace:

```markdown
  [`specs/architecture.md`](specs/architecture.md) has the rules.
```

with:

```markdown
  [`specs/architecture.md`](specs/architecture.md) has the rules.

- **A repaint covers foreign text.** When another thread prints in the middle of
  a frame, its text lands wherever the cursor is, and stays there because
  ratatui does not know of it. ratatui's `Terminal::resize` with the same size
  clears and draws every cell again, without asking for the cursor's position,
  and nothing of the text is left. The `panic-background` scenario of `term_lab`
  compares every row.
```

In `docs/terminals.md`, replace:

```markdown
| Mouse modes and `DECRQM` | One-slot rule holds in both; clean or panic teardown resets outer mouse tracking. `tmux 3.8` answers `DECRQM` (`?Pm$p`), with present state `0` for unsupported legacy formats 9, 1015, and 1016. State `0` is neither an absent reply nor a reset observation; `tmux 3.3a` leaves `DECRQM` unanswered | Same |
```

with:

```markdown
| Mouse modes and `DECRQM` | One-slot rule holds in both; clean or panic teardown resets outer mouse tracking. `tmux 3.8` answers `DECRQM` (`?Pm$p`), with present state `0` for unsupported legacy formats 9, 1015, and 1016. It answers for the cursor (`25`), the alternate screen (`1049`), focus (`1004`) and paste (`2004`) too. State `0` is neither an absent reply nor a reset observation; `tmux 3.3a` leaves `DECRQM` unanswered | Same |
```

The first page of the crate is not in the root `README.md` yet: a crate gets its row there when it joins the umbrella, in `m3-term-labs`.

Commit them:

```sh
git add docs
git commit -m "docs: explain borrowing the terminal"
```

- [ ] **Step 2: Mechanical checks**

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps
just lint-targets
./scripts/ci/check-features.sh
npm --prefix rig/xterm test
```

Expected: every command exits 0. The new crate has 57 tests and 3 documentation tests. CI's Linux job lints with Rust 1.88, so run the second command once more as `cargo +1.88.0 clippy` with the same arguments. Fix what they report, then run all of them again.

- [ ] **Step 3: Terminal layers**

Layers 3 and 4, on the machine and in the Linux floor container, where tmux 3.3a answers no question about its modes:

```sh
just xterm term_lab
just xterm-tmux stock term_lab
just xterm-tmux full term_lab
just linux ./rig/xterm/run.sh term_lab
just linux ./rig/xterm/run-tmux.sh stock term_lab
just linux ./rig/xterm/run-tmux.sh full term_lab
```

Layer 5, on a Mac where Orca is open:

```sh
just orca term_lab
just orca --tmux stock term_lab
just orca --tmux full term_lab
```

Layer 6, on the machine with the `tuikit-macos` virtual machine:

```sh
just iterm2 term_lab
just iterm2 --tmux stock term_lab
just iterm2 --tmux full term_lab
just iterm2 --tmux cc-stock term_lab
just iterm2 --tmux cc-full term_lab
```

Each passes when it exits 0 and its report lists the 14 scenarios. That includes `panic-background`, which completes the second pending proof. Layer 7 is CI, in Step 5.

`checks.mjs` asks for an answer about every mode where the terminal was measured to answer about pastes. iTerm2 was never asked about modes 25 and 1049 before. If one has no answer there, the error says ``mode 25 of 'hidden-cursor' has no answer``: read the archived log, record the fact in `docs/terminals.md`, and leave that one mode out for iTerm2 in `state_checks.mjs`. Without tmux the rows of iTerm2 cannot be read, so there the modes and the line after the exit are the evidence.

- [ ] **Step 4: Remove this plan**

```sh
git rm docs/plans/m3-term-guard.md
git commit -m "docs: remove the finished m3-term-guard plan"
```

- [ ] **Step 5: Push and wait for CI**

```sh
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: every job succeeds. The slice has landed when `main` has these commits.
