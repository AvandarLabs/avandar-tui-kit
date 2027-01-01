# `m13-brain-guard` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** brain borrows the terminal through the toolkit's guard, and a crash
gives it back before the message prints.

**Architecture:** One new file, `src/full_screen.rs`, turns the guard into what
brain needs: a ratatui terminal on the controlling terminal, and `None` where
there is none. The shell, the checklist of `brain config set` and the
`brain logs` browser all use it. The shell adds the keyboard flags and brain's
own mouse setup, whose sequences stay byte for byte what they are.

**Tech Stack:** Rust 1.88 (edition 2024), ratatui 0.30, crossterm 0.29,
`avandar-tui-kit` with `term`, portable-pty in tests.

**Repository:** `jpsyx/brain`, from `main`.

**Specs:** [`avandar-tui-term`, brain's adoption](../specs/avandar-tui-term.md#brain-in-m13-brain-guard),
[its guard](../specs/avandar-tui-term.md#guard),
[its panic hook](../specs/avandar-tui-term.md#panic),
[roadmap, M13](../specs/roadmap.md#m13-brain),
[inventory](../inventory/brain.md).

---

## Before you start

Follow the [Brain checks](README.md#brain-checks) in the plan index first.

`brain-ratatui-030` is on brain's `main`, and `m7-pty-render` is on the
toolkit's `main`. Only the toolkit's `term` feature is used here.

```sh
git merge-base --is-ancestor 5328e1736854ddf2f6352fdd8809f8d823095c12 HEAD || exit 1
grep -E '^(rust-version|ratatui|crossterm) ' Cargo.toml
grep '^rust-version ' crates/brain-sync/Cargo.toml
cargo test --locked --profile fast-test --lib -- a_tab_keeps_its_column screen_text::tests || exit 1
curl -s https://raw.githubusercontent.com/AvandarLabs/avandar-tui-kit/main/crates/avandar-tui-kit/Cargo.toml | grep -E '^(term|pty) '
```

Require Rust 1.88 in both manifests, crossterm 0.29, ratatui 0.30
with `unstable-rendered-line-info` and one line each for `term` and
`pty`. Verify the tab and frame tests run and pass on the upgraded base.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| The umbrella re-exports the term crate as `avandar_tui_kit::term`, and each item has one path, through its module | `docs/term.md` in the toolkit names `term::guard::TerminalGuard` | Change the `use` lines |
| `ScreenChoice::ControllingTerminal` answers `TermError::NoTerminal` when `/dev/tty` cannot be opened | Task 2's test `without_a_terminal_nothing_is_drawn_and_nothing_is_chosen` | The toolkit is wrong: fix it there, in a slice of its own |
| The keyboard flags are pushed as `CSI > 1 u` by default | Task 1's test of the bytes | Ask for `KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES` with `with_keyboard_flags` |
| Four files call `enable_raw_mode`: the three this slice moves, and `src/command/configuration.rs` | `rg -l enable_raw_mode src -g "!**/tests.rs"` | Move a new full screen the same way, in Task 2 |

## Interfaces

### Consumes

From `avandar_tui_kit::term`:

```rust
// guard
TerminalSettings::full_screen() -> TerminalSettings            // const, as are the next four
TerminalSettings::with_step(self, TerminalStep) -> TerminalSettings
TerminalSettings::without_step(self, TerminalStep) -> TerminalSettings
TerminalSettings::with_app_step(self, AppStepFunction, AppStepFunction) -> TerminalSettings
pub type AppStepFunction = fn(&mut dyn Write) -> io::Result<()>;
TerminalGuard::enter(ScreenChoice, &TerminalSettings) -> Result<TerminalGuard, TermError>
TerminalGuard::enter_with(impl Write + Send + 'static, &TerminalSettings) -> Result<TerminalGuard, TermError>
TerminalGuard::inactive() -> TerminalGuard
TerminalGuard::restore(&mut self) -> Result<(), TermError>
TerminalGuard::report(&self) -> GuardReport                    // .skipped_steps: Vec<SkippedStep { step, reason }>
// panic
install_panic_hook()
// screen
ScreenChoice::ControllingTerminal
TerminalOutput::open(ScreenChoice) -> Result<TerminalOutput, TermError>   // impl Write
// error
TermError::NoTerminal { .. }
```

### Produces

Inside brain, for `m13-brain-pane` and later slices:

```rust
// src/full_screen.rs
pub(crate) type ScreenTerminal = Terminal<CrosstermBackend<TerminalOutput>>;
pub(crate) struct FullScreen { pub(crate) terminal: ScreenTerminal, pub(crate) guard: TerminalGuard }
impl FullScreen { pub(crate) fn open(settings: &TerminalSettings) -> Result<Option<Self>>; }
// src/full_screen/child_terminal.rs, in tests only
pub(crate) enum ChildTerminal { WithKeys(&'static [u8]), Missing }
pub(crate) struct ChildRun { output: String, is_line_mode_restored: bool, is_success: bool }
pub(crate) fn run_test_on_a_terminal(test: &str, marker: &str, terminal: &ChildTerminal) -> ChildRun;
// src/tui/runtime/terminal.rs
const fn shell_settings() -> TerminalSettings;   // m13-brain-pane turns pastes on here, m13-brain-mouse the mouse
```

`TerminalSession` keeps its name and its methods.

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/full_screen.rs` | create | Borrowing the terminal for a full screen |
| `src/full_screen/child_terminal.rs` | create | Test support: a test run again on a terminal of its own |
| `src/tui/runtime/terminal.rs` | change | The shell's modes, over `FullScreen`. The recorded steps go away. |
| `src/tui/runtime/terminal/tests.rs` | change | The bytes, and the crash |
| `src/personalization/checklist/run.rs`, `run/tests.rs` | change, create | The checklist on the same guard |
| `src/command/logs/interactive/mod.rs`, `terminal_tests.rs` | change, create | The log browser on the same guard |
| `src/lib.rs`, `src/tui/mod.rs` | change | The module, and one line of the crate's docs |
| `Cargo.toml`, `Cargo.lock` | change | The toolkit, pinned to one commit |
| `docs/architecture.md`, `docs/decisions.md`, `docs/testing.md` | change | What borrows the terminal, and why the order changed |

Two places keep opening the terminal themselves. `src/clipboard.rs` moves in
`m13-brain-documents`. `prompt_masked_line` in `src/command/configuration.rs`
reads one hidden line on the shell's own screen: `m13-brain-inputs` replaces it
with the toolkit's masked field.

## Rules for this slice

- Every commit bumps brain's patch version, as its `AGENTS.md` asks. The commit
  steps do it with one command, so the numbers follow `main`.
- brain's mouse setup does not change: buttons and the wheel are asked for, and
  drags are left to the terminal. Whether that changes is `m13-brain-mouse`.
- Bracketed paste stays off in all three places. Nothing in brain can take a
  paste before `m13-brain-pane`.
- Restoring stays the last stage of `src/tui/runtime/shutdown.rs`, after the
  agents have ended. That file does not change.
- A test that takes a terminal runs in a child process. The guard is one for the
  whole process, and `cargo test` runs tests side by side in one.
- If the toolkit is wrong, the fix is a slice there. Never patch it from here.

### Task 1: A crash gives the terminal back

**Files:** Create `src/full_screen.rs`, `src/full_screen/child_terminal.rs`.
Change `src/tui/runtime/terminal.rs`, `src/tui/runtime/terminal/tests.rs`,
`src/lib.rs`, `src/tui/mod.rs`, `Cargo.toml` and three docs.

- [ ] **Step 1: Write the failing test**

It starts this test binary again as a child process on a pseudo-terminal, lets it
crash while the shell holds the terminal, and reads what the terminal got.

Create `src/full_screen.rs`:

```rust
//! How brain takes over the terminal and gives it back.

#[cfg(test)]
pub(crate) mod child_terminal;
```

Create `src/full_screen/child_terminal.rs`:

```rust
//! Test support: runs one test of this binary again as a child process, on a
//! terminal of its own, and records what the child did to it.

use std::io::{Read as _, Write as _};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use portable_pty::{CommandBuilder, PtySize, native_pty_system};

const DEADLINE: Duration = Duration::from_secs(120);

/// What the child gets for a terminal, and what is typed into it.
pub(crate) enum ChildTerminal {
    /// A terminal. `keys` are typed as soon as the alternate screen is up.
    WithKeys(&'static [u8]),
    /// No controlling terminal, as in a script or a CI job.
    Missing,
}

/// What the child left behind.
pub(crate) struct ChildRun {
    /// Everything it wrote, escape codes included.
    pub(crate) output: String,
    /// Whether line editing and echo are what they were before it started.
    pub(crate) is_line_mode_restored: bool,
    pub(crate) is_success: bool,
}

impl ChildRun {
    /// Where `text` starts in the output. Fails the test when it is absent.
    pub(crate) fn position(&self, text: &str) -> usize {
        self.output
            .find(text)
            .unwrap_or_else(|| panic!("{text:?} is missing from {:?}", self.output))
    }
}

/// Runs the test called `test` with `marker` set, so that it can tell it is the
/// child.
pub(crate) fn run_test_on_a_terminal(
    test: &str,
    marker: &str,
    terminal: &ChildTerminal,
) -> ChildRun {
    let pair = native_pty_system()
        .openpty(PtySize {
            rows: 24,
            cols: 80,
            pixel_width: 0,
            pixel_height: 0,
        })
        .expect("open a pseudo-terminal");
    let line_mode = pair.master.get_termios();
    let mut command = CommandBuilder::new(std::env::current_exe().expect("test binary"));
    command.args([test, "--exact", "--nocapture", "--test-threads=1"]);
    command.env(marker, "1");
    command.set_controlling_tty(!matches!(terminal, ChildTerminal::Missing));

    let mut reader = pair.master.try_clone_reader().expect("read the terminal");
    let written = Arc::new(Mutex::new(Vec::new()));
    let collected = Arc::clone(&written);
    let collector = thread::spawn(move || {
        let mut chunk = [0_u8; 4096];
        while let Ok(count @ 1..) = reader.read(&mut chunk) {
            collected.lock().unwrap().extend_from_slice(&chunk[..count]);
        }
    });
    let mut child = pair.slave.spawn_command(command).expect("start the child");
    if let ChildTerminal::WithKeys(keys) = terminal {
        wait_for(&written, b"\x1b[?1049h");
        let mut writer = pair.master.take_writer().expect("type into the terminal");
        writer.write_all(keys).expect("type the keys");
    }
    let is_success = child.wait().expect("the child ends").success();
    let is_line_mode_restored = pair.master.get_termios() == line_mode;
    drop(pair.slave);
    collector.join().expect("the collector ends");
    let output = String::from_utf8_lossy(&written.lock().unwrap()).into_owned();
    ChildRun {
        output,
        is_line_mode_restored,
        is_success,
    }
}

fn wait_for(written: &Mutex<Vec<u8>>, expected: &[u8]) {
    let started = Instant::now();
    loop {
        let has_arrived = written
            .lock()
            .unwrap()
            .windows(expected.len())
            .any(|window| window == expected);
        if has_arrived {
            return;
        }
        assert!(started.elapsed() < DEADLINE, "the child drew nothing");
        thread::sleep(Duration::from_millis(5));
    }
}
```

In `src/lib.rs`, replace:

```rust
pub mod env;
```

with:

```rust
pub mod env;
mod full_screen;
```

In `src/tui/runtime/terminal/tests.rs`, replace:

```rust
use super::{ManagedTerminal, TerminalOps, restore_after_event_loop};
```

with:

```rust
use super::{ManagedTerminal, TerminalOps, TerminalSession, restore_after_event_loop};
use crate::full_screen::child_terminal::{ChildTerminal, run_test_on_a_terminal};
```

In `src/tui/runtime/terminal/tests.rs`, replace:

```rust
    assert!(result.is_ok());
    assert_eq!(
        *operations.borrow(),
        [
            Operation::PopKeyboard,
            Operation::DisableRaw,
            Operation::DisableMouseAndLeaveAlternateScreen,
            Operation::ShowCursor,
        ]
    );
}
```

with:

```rust
    assert!(result.is_ok());
    assert_eq!(
        *operations.borrow(),
        [
            Operation::PopKeyboard,
            Operation::DisableRaw,
            Operation::DisableMouseAndLeaveAlternateScreen,
            Operation::ShowCursor,
        ]
    );
}

#[test]
fn a_crash_gives_the_terminal_back_before_its_message_prints() {
    const CHILD: &str = "BRAIN_TERMINAL_CRASH_CHILD";
    if std::env::var_os(CHILD).is_some() {
        let _session = TerminalSession::acquire().expect("the child has a terminal");
        panic!("the interface crashed");
    }

    let run = run_test_on_a_terminal(
        "tui::runtime::terminal::tests::a_crash_gives_the_terminal_back_before_its_message_prints",
        CHILD,
        &ChildTerminal::WithKeys(b""),
    );

    assert!(!run.is_success, "the child was meant to crash");
    assert!(run.is_line_mode_restored);
    assert!(run.position("\x1b[?1049l") < run.position("the interface crashed"));
}
```

- [ ] **Step 2: Run it**

Run: `cargo test --profile fast-test --lib a_crash_gives_the_terminal_back`

Expected: FAIL at the last assertion. Today the message prints first, into the
alternate screen, and only then is the screen left.

- [ ] **Step 3: Add the toolkit**

In `Cargo.toml`, replace:

```toml
anyhow = "1"
```

with:

```toml
anyhow = "1"
# How brain borrows the terminal and gives it back, also after a crash. Pinned to
# one commit, and moved on purpose. See docs/architecture.md, "Dependencies".
avandar-tui-kit = { git = "https://github.com/AvandarLabs/avandar-tui-kit", rev = "0000000000000000000000000000000000000000", features = ["term"] }
```

- [ ] **Step 4: Pin it to the toolkit's newest commit**

```sh
TOOLKIT_REV="$(git ls-remote https://github.com/AvandarLabs/avandar-tui-kit refs/heads/main | cut -f1)"
TOOLKIT_REV="$TOOLKIT_REV" perl -pi -e 's/(avandar-tui-kit", rev = ")[0-9a-f]{40}/$1$ENV{TOOLKIT_REV}/' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git diff --stat Cargo.lock
```

Expected: `Cargo.lock` gains `avandar-tui-kit`, `avandar-tui-term` and
`avandar-tui-widgets` if the term crate uses it, all from this commit, and no
second version of ratatui or crossterm.

- [ ] **Step 5: Write how brain borrows the terminal**

Replace all of `src/full_screen.rs` with:

```rust
//! How brain takes over the terminal and gives it back: one place for the
//! shell, the checklist and the log browser.
//!
//! All three draw on the controlling terminal and never on stdout, which stays
//! free for a command's own output. The toolkit's guard gives the terminal back
//! on every way out. In a crash its panic hook does so before the message
//! prints, so the message lands on the normal screen and in the log.

use anyhow::{Context as _, Result};
use avandar_tui_kit::term::error::TermError;
use avandar_tui_kit::term::guard::{TerminalGuard, TerminalSettings};
use avandar_tui_kit::term::panic::install_panic_hook;
use avandar_tui_kit::term::screen::{ScreenChoice, TerminalOutput};
use ratatui::{Terminal, backend::CrosstermBackend};

#[cfg(test)]
pub(crate) mod child_terminal;

/// The terminal every full-screen part of brain draws on.
pub(crate) type ScreenTerminal = Terminal<CrosstermBackend<TerminalOutput>>;

/// The terminal while brain holds it. Dropping it gives the terminal back.
#[must_use = "dropping the screen gives the terminal back"]
pub(crate) struct FullScreen {
    // Dropped before the guard, so that nothing is written after the terminal
    // is back.
    pub(crate) terminal: ScreenTerminal,
    pub(crate) guard: TerminalGuard,
}

impl FullScreen {
    /// Takes the controlling terminal. `None` when the process has none, as in
    /// a script or a CI job.
    pub(crate) fn open(settings: &TerminalSettings) -> Result<Option<Self>> {
        install_panic_hook();
        let guard = match TerminalGuard::enter(ScreenChoice::ControllingTerminal, settings) {
            Ok(guard) => guard,
            Err(TermError::NoTerminal { .. }) => return Ok(None),
            Err(error) => return Err(error).context("take over the terminal"),
        };
        let output = TerminalOutput::open(ScreenChoice::ControllingTerminal)
            .context("open the terminal for drawing")?;
        let terminal = Terminal::new(CrosstermBackend::new(output))
            .context("prepare the terminal for drawing")?;
        Ok(Some(Self { terminal, guard }))
    }
}
```

- [ ] **Step 6: Put the shell on it**

Replace all of `src/tui/runtime/terminal.rs` with:

```rust
//! The shell's hold on the terminal: the modes it takes, and the terminal it
//! draws on. The toolkit's guard takes them and gives them back.

use std::io::{self, Write};

use anyhow::{Context as _, Result};
use avandar_tui_kit::term::guard::{TerminalGuard, TerminalSettings, TerminalStep};
use crossterm::ExecutableCommand as _;
use crossterm::event::{DisableMouseCapture, EnableMouseCapture};

use crate::full_screen::{FullScreen, ScreenTerminal};

/// Everything a full screen needs, the keyboard flags that tell Ctrl+Enter from
/// Enter, and brain's own mouse setup. Pastes still arrive as plain keys.
const fn shell_settings() -> TerminalSettings {
    TerminalSettings::full_screen()
        .without_step(TerminalStep::Paste)
        .with_step(TerminalStep::KeyboardFlags)
        .with_app_step(enter_mouse, leave_mouse)
}

/// Asks for buttons and the wheel, and leaves drags and motion to the terminal,
/// so that its own links keep working. See docs/decisions.md.
fn enter_mouse(writer: &mut dyn Write) -> io::Result<()> {
    writer.execute(EnableMouseCapture)?;
    writer.write_all(b"\x1b[?1002l\x1b[?1003l")?;
    writer.flush()
}

fn leave_mouse(writer: &mut dyn Write) -> io::Result<()> {
    writer.execute(DisableMouseCapture).map(|_| ())
}

#[must_use = "dropping the terminal session gives the terminal back"]
pub(crate) struct TerminalSession {
    // Dropped before the guard, like `FullScreen::terminal`.
    terminal: Option<ScreenTerminal>,
    guard: TerminalGuard,
}

impl TerminalSession {
    pub(crate) fn acquire() -> Result<Self> {
        match Self::open() {
            Ok(session) => {
                crate::logging::log("terminal acquired");
                Ok(session)
            }
            Err(error) => {
                crate::logging::log(format!(
                    "terminal acquire failed error={}",
                    crate::logging::format_error_chain(error.as_ref())
                ));
                Err(error)
            }
        }
    }

    fn open() -> Result<Self> {
        let FullScreen { terminal, guard } = FullScreen::open(&shell_settings())?
            .context("brain's shell needs a terminal, and this process has none")?;
        for skipped in guard.report().skipped_steps {
            crate::logging::log(format!(
                "terminal step skipped step={:?} reason={:?}",
                skipped.step, skipped.reason
            ));
        }
        Ok(Self {
            terminal: Some(terminal),
            guard,
        })
    }

    pub(crate) fn terminal_mut(&mut self) -> &mut ScreenTerminal {
        self.terminal
            .as_mut()
            .expect("a session acquired outside a test owns a terminal")
    }

    /// Gives the terminal back. Repeating it tries again only what failed.
    pub(crate) fn restore(&mut self) -> Result<()> {
        Ok(self.guard.restore()?)
    }

    #[cfg(test)]
    pub(crate) fn noop_for_test() -> Self {
        Self {
            terminal: None,
            guard: TerminalGuard::inactive(),
        }
    }
}

#[cfg(test)]
pub(crate) fn restore_after_event_loop(
    event_loop_result: Result<()>,
    restore: impl FnOnce() -> Result<()>,
) -> Result<()> {
    restore()?;
    event_loop_result
}

#[cfg(test)]
mod tests;
```

`noop_for_test` and `restore_after_event_loop` stay: other tests use them.

- [ ] **Step 7: Replace the tests of the old steps**

The tests of the recorded steps go with them: how a failed step is undone is
tested in the toolkit. What stays brain's is which bytes the shell writes. This
is the whole file now, with the test of Step 1 in it.

Replace all of `src/tui/runtime/terminal/tests.rs` with:

```rust
use std::io::{self, Write};
use std::sync::{Arc, Mutex};

use avandar_tui_kit::term::guard::{TerminalGuard, TerminalStep};

use super::{TerminalSession, shell_settings};
use crate::full_screen::child_terminal::{ChildTerminal, run_test_on_a_terminal};

/// A writer the test can read back.
#[derive(Clone, Default)]
struct SharedBuffer(Arc<Mutex<Vec<u8>>>);

impl SharedBuffer {
    fn take(&self) -> String {
        String::from_utf8(std::mem::take(&mut *self.0.lock().unwrap())).unwrap()
    }
}

impl Write for SharedBuffer {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn the_shell_takes_the_modes_it_always_took_and_undoes_them_in_reverse() {
    let screen = SharedBuffer::default();
    // Raw mode belongs to a real terminal: the crash test below has one.
    let settings = shell_settings().without_step(TerminalStep::RawMode);

    let mut guard = TerminalGuard::enter_with(screen.clone(), &settings).unwrap();
    assert_eq!(
        screen.take(),
        concat!(
            "\x1b[?1049h",                                             // the alternate screen
            "\x1b[?25l",                                               // no cursor
            "\x1b[>1u",                                                // keyboard flags
            "\x1b[?1000h\x1b[?1002h\x1b[?1003h\x1b[?1015h\x1b[?1006h", // the mouse,
            "\x1b[?1002l\x1b[?1003l",                                  // without drags and motion
        ),
    );

    guard.restore().unwrap();
    assert_eq!(
        screen.take(),
        concat!(
            "\x1b[?1006l\x1b[?1015l\x1b[?1003l\x1b[?1002l\x1b[?1000l",
            "\x1b[<1u",
            "\x1b[?25h",
            "\x1b[?1049l",
        ),
    );
}

#[test]
fn a_crash_gives_the_terminal_back_before_its_message_prints() {
    const CHILD: &str = "BRAIN_TERMINAL_CRASH_CHILD";
    if std::env::var_os(CHILD).is_some() {
        let _session = TerminalSession::acquire().expect("the child has a terminal");
        panic!("the interface crashed");
    }

    let run = run_test_on_a_terminal(
        "tui::runtime::terminal::tests::a_crash_gives_the_terminal_back_before_its_message_prints",
        CHILD,
        &ChildTerminal::WithKeys(b""),
    );

    assert!(!run.is_success, "the child was meant to crash");
    assert!(run.is_line_mode_restored);
    assert!(run.position("\x1b[?1049l") < run.position("the interface crashed"));
}
```

- [ ] **Step 8: Run the tests**

Run: `cargo test --profile fast-test --lib -- tui::runtime tui::event_loop::setup`

Expected: PASS. The compiler warns that `Missing` is never constructed: Task 2
uses it.

- [ ] **Step 9: Update the docs**

In `src/tui/mod.rs`, replace:

```rust
//! - `runtime/terminal.rs` owns `/dev/tty`, terminal modes, and restoration;
```

with:

```rust
//! - `runtime/terminal.rs` owns the terminal modes and their restoration;
```

In `docs/architecture.md`, replace:

```markdown
| TUI | `tui/runtime/mod.rs` and focused state/coordinator modules | `runtime/builder.rs` owns ordered startup acquisition and application assembly; `runtime/mod.rs` owns process-lifetime execution and resources; `state/tasks.rs` owns task-list view, query, selection, and layout state; `state/shell.rs` owns main-view, focus, search, logs, layout, and active-tab navigation, with `state/shell/tree.rs` holding its brain-directory sub-view surface; `runtime/tick.rs` owns the sole recurring receiver-consumer call; `runtime/shutdown.rs` pins acquisition and teardown state; `runtime/terminal.rs` owns `/dev/tty`, ratatui, and terminal-mode restoration; `receiver/runtime.rs` owns bounded effects for the durably authorized run, never endpoint or queue authority; `app_brain/launch/session.rs` owns Main selection and prompt queueing; `app_manual_session/launch.rs` owns shared Manual launch; `app_actions/triage/decision.rs` owns pure triage decisions; `palette/command/catalog.rs` owns the command catalog |
```

with:

```markdown
| TUI | `tui/runtime/mod.rs` and focused state/coordinator modules | `runtime/builder.rs` owns ordered startup acquisition and application assembly; `runtime/mod.rs` owns process-lifetime execution and resources; `state/tasks.rs` owns task-list view, query, selection, and layout state; `state/shell.rs` owns main-view, focus, search, logs, layout, and active-tab navigation, with `state/shell/tree.rs` holding its brain-directory sub-view surface; `runtime/tick.rs` owns the sole recurring receiver-consumer call; `runtime/shutdown.rs` pins acquisition and teardown state; `runtime/terminal.rs` owns the shell's terminal modes and the ratatui terminal on `/dev/tty`, over the guard in `full_screen.rs`; `receiver/runtime.rs` owns bounded effects for the durably authorized run, never endpoint or queue authority; `app_brain/launch/session.rs` owns Main selection and prompt queueing; `app_manual_session/launch.rs` owns shared Manual launch; `app_actions/triage/decision.rs` owns pure triage decisions; `palette/command/catalog.rs` owns the command catalog |
```

In `docs/architecture.md`, replace:

```markdown

### `search/`
```

with:

```markdown

### `full_screen.rs`
How a full-screen part of brain borrows the terminal. `FullScreen::open` installs
the toolkit's panic hook, takes the modes it is asked for through
`avandar-tui-kit`'s guard, and opens the ratatui terminal on the controlling
terminal, never on stdout. It answers `None` when the process has no terminal.
Dropping it gives the terminal back. `child_terminal.rs` is test support: it runs
one test again as a child process on a terminal of its own, so a test can see
what a crash leaves behind.

### `search/`
```

In `docs/architecture.md`, replace:

```markdown
Before opening the state DB, `TerminalSession::acquire` opens `/dev/tty`, builds
the ratatui terminal, and records raw mode, alternate screen, mouse capture,
mouse-motion adjustment, optional keyboard enhancement, and cursor-restoration
ownership in one guard. A later startup or event-loop error therefore restores
the terminal through the same path as an orderly return. Acquisition failure
rolls back every mode that may already have been enabled. Explicit restoration
is idempotent. An optional keyboard-pop failure is logged and retained for a
best-effort retry without replacing an event-loop or required-cleanup result;
`Drop` retries every remaining capability and logs required cleanup failure
without panicking.
```

with:

```markdown
Before opening the state DB, `TerminalSession::acquire` borrows the controlling
terminal through `full_screen.rs`, a thin layer over the terminal guard of
`avandar-tui-kit`. The guard takes raw mode, the alternate screen, the hidden
cursor, the keyboard flags, and last brain's own mouse setup (`enter_mouse`),
and undoes them in reverse. That happens on an orderly return, on a later
startup or event-loop error, on drop, and in a crash: its panic hook gives the
terminal back before the logging hook records the panic and the message prints.
A step that fails while entering undoes the steps before it. Restoring twice is
harmless, and a step that could not be undone is tried again on drop.
```

In `docs/architecture.md`, replace:

```markdown
  hook; `bundled` avoids a system libsqlite dependency.
```

with:

```markdown
  hook; `bundled` avoids a system libsqlite dependency.
- `avandar-tui-kit` (`term`): borrows the terminal and gives it back, also after
  a crash. It is ratatui's and crossterm's ecosystem in the versions brain
  already uses, so it adds no second copy of either. The manifest pins one
  commit of its repository, and the pin moves on purpose, in a change that says
  what it brings.
```

In `docs/decisions.md`, replace:

```markdown
## Why terminal cleanup keeps the established safe order

`TerminalSession` is the sole owner of `/dev/tty`, the ratatui terminal, and
the terminal modes Brain changes. Acquisition records each successful or
possibly partial capability before proceeding, so a later setup failure can
run the same restoration used by orderly shutdown. Explicit restoration is
idempotent, and `Drop` retries remaining best-effort cleanup while logging any
failure without panicking.

The release plan intentionally preserves Brain's existing externally visible
order: pop keyboard enhancement when it was pushed, disable raw mode, disable
mouse capture and leave the alternate screen, then show the cursor. This is a
dependency-safe release of acquired capabilities, not a mechanical reversal
that would reorder established terminal commands during an architecture-only
refactor. If the paired alternate-screen and mouse-capture write fails partway,
both harmless inverse commands are already armed. Tests pin this order through
a headless terminal-operations seam; production still writes the same commands
to `/dev/tty` and adds no capability probe.

Keyboard enhancement remains optional in teardown as well as setup. A failed
pop is logged and stays armed for a later explicit or `Drop` retry, but it is
never returned in place of an event-loop error or a required cleanup failure.
Required cleanup continues through every armed capability, returns its first
error, clears each successful capability, and retries only failures. When both
the event loop and required cleanup fail, the required cleanup error retains
the pre-refactor precedence established by the teardown `?` sequence.
```

with:

```markdown
## Why the terminal is given back in the reverse order

`TerminalSession` owns the shell's hold on the terminal, and the guard of
`avandar-tui-kit` does the work. Every mode is recorded before it is written, so
a failure halfway through is undone like a finished one, and restoring is the
exact reverse of taking: brain's mouse setup, the keyboard flags, the cursor, the
alternate screen, raw mode. Two of those orders matter. The keyboard flags have a
separate stack for each screen, so they are popped before the alternate screen is
left. Raw mode goes last, so nothing is echoed into the shell while the other
steps run.

Before this, brain turned raw mode off right after the flags, and a crash
restored nothing until the panic message was already drawn into the alternate
screen and lost with it. The guard's panic hook now runs first, so the message
lands on the normal screen and in the log.

A step that cannot be undone is reported with the others and tried again on
drop. That includes the keyboard flags, which used to be logged only. When the
event loop and the restore both fail, the restore's error is the one returned.
```

In `docs/decisions.md`, replace:

```markdown
a raw `\x1b[?1002l\x1b[?1003l\x1b[?1007l` (see
`tui::disable_mouse_motion_reporting`):
```

with:

```markdown
a raw `\x1b[?1002l\x1b[?1003l` (see `enter_mouse` in
`src/tui/runtime/terminal.rs`; the reset of `1007` below is no longer sent):
```

In `docs/testing.md`, replace:

```markdown
- **Terminal lifecycle ownership.** `tui::runtime::terminal` drives the real
  acquisition and restoration state machine through a headless recording
  operations seam. Failure injection covers rollback at every fallible setup
  boundary, including a possibly partial alternate-screen/mouse write. The
  tests pin normal cleanup order, optional keyboard-pop omission, cursor
  restoration, and idempotent repeated restoration. Scripted fail-once cleanup
  failures prove restoration continues through every armed step, returns the
  first required error, clears successes, and retries only failed capabilities.
  They also prove optional keyboard-pop failure stays best-effort and cannot
  replace an event-loop error, required cleanup retains its prior precedence
  when both paths fail, and `Drop` completes without panicking. None opens
  `/dev/tty`.
```

with:

```markdown
- **Terminal lifecycle ownership.** `tui::runtime::terminal` pins every byte the
  shell writes when it takes the terminal and when it gives it back, over a
  buffer. A second test crashes a child process on a pseudo-terminal of its own
  and checks that line editing and the normal screen are back before the panic
  message prints. The helper is `full_screen::child_terminal`. How a failed step
  is undone is the toolkit's to test. None opens the terminal the tests run in.
```

In `docs/testing.md`, replace:

```markdown
  terminal or sleep. We test the terminal lifecycle through
  injected headless operations, and the pure
```

with:

```markdown
  terminal or sleep. We test the terminal lifecycle over a buffer
  and in a child process, and the pure
```

In `docs/testing.md`, replace:

```markdown
- **One focused seam for terminal lifecycle.** A recording operations
  implementation verifies Brain's acquisition and restoration decisions. It
  does not emulate crossterm or a terminal. Navigation and matching remain pure
  (`handle_key`, `App`), and only `TerminalSession::acquire` touches
  `/dev/tty`.
```

with:

```markdown
- **No mock for the terminal.** The guard writes to any writer, so a test reads
  its bytes from a buffer, and a test that needs a real terminal gives one to a
  child process. Navigation and matching remain pure (`handle_key`, `App`), and
  only `FullScreen::open` touches `/dev/tty`.
```

- [ ] **Step 10: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add Cargo.toml Cargo.lock src/full_screen.rs src/full_screen/child_terminal.rs src/lib.rs \
  src/tui/mod.rs src/tui/runtime/terminal.rs src/tui/runtime/terminal/tests.rs \
  docs/architecture.md docs/decisions.md docs/testing.md
git commit -m "fix: give the terminal back before a crash prints its message (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 2: The checklist and the log browser use the same guard

Nothing changes on their normal ways out, so these tests pass before and after
the change. What is new for both is that a crash gives the terminal back first,
which Task 1 already tests.

**Files:** Change `src/personalization/checklist/run.rs`,
`src/command/logs/interactive/mod.rs`, `docs/architecture.md`. Create
`src/personalization/checklist/run/tests.rs`,
`src/command/logs/interactive/terminal_tests.rs`.

- [ ] **Step 1: Pin down what they do today**

In `src/personalization/checklist/run.rs`, keep the inline test
`a_tab_keeps_its_column_in_the_checklist` and change only its module
name from `tests` to `screen_tests`. Add a sibling module at file scope.

```rust
#[cfg(test)]
mod tests;
```

Create `src/personalization/checklist/run/tests.rs`:

```rust
use super::run_checklist;
use crate::full_screen::child_terminal::{ChildTerminal, run_test_on_a_terminal};
use crate::personalization::checklist::Checklist;

const CHILD: &str = "BRAIN_CHECKLIST_CHILD";

/// Runs the checklist when this is the child. `false` in the test itself.
fn choose_in_the_child() -> bool {
    if std::env::var_os(CHILD).is_none() {
        return false;
    }
    let rows = ["alpha".to_owned(), "beta".to_owned()];
    let checklist = Checklist::new("Areas", &rows, |label| Some(label.to_owned()));
    let chosen = run_checklist(checklist).expect("the checklist runs");
    println!("chosen: {chosen:?}");
    true
}

#[test]
fn enter_gives_back_the_terminal_and_then_the_choice() {
    if choose_in_the_child() {
        return;
    }

    let run = run_test_on_a_terminal(
        "personalization::checklist::run::tests::enter_gives_back_the_terminal_and_then_the_choice",
        CHILD,
        &ChildTerminal::WithKeys(b"\r"),
    );

    assert!(run.is_success);
    assert!(run.is_line_mode_restored);
    let choice = run.position(r#"chosen: Some(["alpha", "beta"])"#);
    assert!(run.position("\x1b[?1049l") < choice);
}

#[test]
fn without_a_terminal_nothing_is_drawn_and_nothing_is_chosen() {
    if choose_in_the_child() {
        return;
    }

    let run = run_test_on_a_terminal(
        "personalization::checklist::run::tests::without_a_terminal_nothing_is_drawn_and_nothing_is_chosen",
        CHILD,
        &ChildTerminal::Missing,
    );

    assert!(run.is_success);
    assert!(run.output.contains("chosen: None"));
    assert!(!run.output.contains("\x1b[?1049h"));
}
```

In `src/command/logs/interactive/mod.rs`, replace:

```rust
        assert!(details.contains("Role:      tui"), "{details}");
    }
}
```

with:

```rust
        assert!(details.contains("Role:      tui"), "{details}");
    }
}

#[cfg(test)]
mod terminal_tests;
```

Create `src/command/logs/interactive/terminal_tests.rs`:

```rust
use super::run;
use crate::full_screen::child_terminal::{ChildTerminal, run_test_on_a_terminal};

#[test]
fn quitting_the_browser_gives_the_terminal_back() {
    const CHILD: &str = "BRAIN_LOG_BROWSER_CHILD";
    if std::env::var_os(CHILD).is_some() {
        run(Vec::new(), false).expect("the browser runs");
        println!("the browser ended");
        return;
    }

    let run = run_test_on_a_terminal(
        "command::logs::interactive::terminal_tests::quitting_the_browser_gives_the_terminal_back",
        CHILD,
        &ChildTerminal::WithKeys(b"q"),
    );

    assert!(run.is_success);
    assert!(run.is_line_mode_restored);
    assert!(run.position("\x1b[?1049l") < run.position("the browser ended"));
}
```

- [ ] **Step 2: Run them**

Run: `cargo test --profile fast-test --lib -- checklist::run logs::interactive::terminal_tests`

Require the three new terminal tests and the existing checklist tab test to pass.

- [ ] **Step 3: Move the checklist**

In `src/personalization/checklist/run.rs`, replace:

```rust
//! The `/dev/tty` shell around the pure [`Checklist`](super::Checklist).
//!
//! Sets up raw mode + a ratatui terminal on `/dev/tty` (like the main TUI and
//! the picker), draws the checklist, feeds key presses to the pure state
//! machine, and restores the terminal on the way out. Returns the confirmed
//! selection, `None` on cancel, and `None` when there is no controlling
//! terminal (headless/CI) so callers fall back gracefully. Kept thin: no
//! decision logic lives here.

use crate::screen_text;
use std::fs::{File, OpenOptions};

use anyhow::Result;
use crossterm::{
    event::{self, Event, KeyEventKind},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{
    Terminal,
    backend::CrosstermBackend,
```

with:

```rust
//! The full-screen shell around the pure [`Checklist`](super::Checklist).
//!
//! Draws the checklist on the controlling terminal, feeds key presses to the
//! pure state machine, and gives the terminal back on the way out. Returns the
//! confirmed selection, `None` on cancel, and `None` when there is no
//! controlling terminal (headless/CI) so callers fall back gracefully. Kept
//! thin: no decision logic lives here.

use crate::screen_text;
use anyhow::Result;
use avandar_tui_kit::term::guard::{TerminalSettings, TerminalStep};
use crossterm::event::{self, Event, KeyEventKind};
use ratatui::{
```

In `src/personalization/checklist/run.rs`, replace:

```rust

/// Run the checklist interactively on `/dev/tty`. `Ok(Some(selection))` on
/// confirm, `Ok(None)` on cancel or when no terminal is available.
pub fn run_checklist(mut cl: Checklist) -> Result<Option<Vec<String>>> {
    let Ok(tty) = OpenOptions::new().write(true).open("/dev/tty") else {
        return Ok(None); // headless: no interactive selection possible
    };
    enable_raw_mode()?;
    let mut out = tty;
    execute!(out, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(out);
    let mut terminal = Terminal::new(backend)?;

    let result = run_loop(&mut terminal, &mut cl);

    // Always restore, even if the loop errored.
    let _ = disable_raw_mode();
    let _ = execute!(terminal.backend_mut(), LeaveAlternateScreen);
    result
}

fn run_loop(
    terminal: &mut Terminal<CrosstermBackend<File>>,
    cl: &mut Checklist,
) -> Result<Option<Vec<String>>> {
```

with:

```rust
use crate::full_screen::{FullScreen, ScreenTerminal};

/// Run the checklist interactively. `Ok(Some(selection))` on confirm,
/// `Ok(None)` on cancel or when no terminal is available.
pub fn run_checklist(mut cl: Checklist) -> Result<Option<Vec<String>>> {
    let settings = TerminalSettings::full_screen().without_step(TerminalStep::Paste);
    let Some(mut screen) = FullScreen::open(&settings)? else {
        return Ok(None); // headless: no interactive selection possible
    };
    run_loop(&mut screen.terminal, &mut cl)
}

fn run_loop(terminal: &mut ScreenTerminal, cl: &mut Checklist) -> Result<Option<Vec<String>>> {
```

- [ ] **Step 4: Move the log browser**

In `src/command/logs/interactive/mod.rs`, replace:

```rust
//! Renders on `/dev/tty` so stdout is never claimed, and always restores
//! the terminal on the way out.

use std::fs::File;
```

with:

```rust
//! Draws on the controlling terminal so stdout is never claimed, and always
//! gives the terminal back on the way out.

```

In `src/command/logs/interactive/mod.rs`, replace:

```rust
use chrono::{Local, NaiveDate};
use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
```

with:

```rust
use avandar_tui_kit::term::guard::{TerminalSettings, TerminalStep};
use chrono::{Local, NaiveDate};
use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
```

In `src/command/logs/interactive/mod.rs`, replace:

```rust

use crate::logging::index::{LogFileEntry, matches_query};
```

with:

```rust

use crate::full_screen::{FullScreen, ScreenTerminal};
use crate::logging::index::{LogFileEntry, matches_query};
```

In `src/command/logs/interactive/mod.rs`, delete:

```rust
/// Restores raw mode and the main screen on every exit path, including
/// setup failures after raw mode or the alternate screen was entered.
struct TerminalRestore {
    tty: Option<File>,
    entered: bool,
}

impl Drop for TerminalRestore {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        if self.entered
            && let Some(mut tty) = self.tty.take()
        {
            let _ = execute!(tty, LeaveAlternateScreen);
        }
    }
}

```

In `src/command/logs/interactive/mod.rs`, replace:

```rust
    enable_raw_mode().context("enable terminal raw mode for the log browser")?;
    let mut restore = TerminalRestore {
        tty: None,
        entered: false,
    };
    let mut tty = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/tty")
        .context("open /dev/tty for the log browser")?;
    restore.tty = tty.try_clone().ok();
    execute!(tty, EnterAlternateScreen).context("enter the log browser screen")?;
    restore.entered = true;
    let backend_file = tty.try_clone().context("clone /dev/tty for rendering")?;
    let mut terminal = Terminal::new(CrosstermBackend::new(backend_file))
        .context("create the log browser terminal")?;
    let mut state = PickerState::new(entries, start_in_filter, Local::now().date_naive());
    let loop_result = run_loop(&mut terminal, &mut state);
    let _ = terminal.show_cursor();
    drop(restore);
    loop_result
}

fn run_loop(
    terminal: &mut Terminal<CrosstermBackend<File>>,
    state: &mut PickerState,
) -> Result<()> {
```

with:

```rust
    let settings = TerminalSettings::full_screen().without_step(TerminalStep::Paste);
    let mut screen = FullScreen::open(&settings)?
        .context("the log browser needs a terminal, and there is none")?;
    let mut state = PickerState::new(entries, start_in_filter, Local::now().date_naive());
    run_loop(&mut screen.terminal, &mut state)
}

fn run_loop(terminal: &mut ScreenTerminal, state: &mut PickerState) -> Result<()> {
```

- [ ] **Step 5: Run the tests again**

Run: `cargo test --profile fast-test --lib -- checklist::run logs::interactive tui::runtime::terminal`

Require the guard, checklist and browser tests to pass without warnings, including both tab tests. Retain `screen_text::restore` at the end of each draw.

- [ ] **Step 6: Say it in the docs**

In `docs/architecture.md`, replace:

```markdown
Dropping it gives the terminal back. `child_terminal.rs` is test support: it runs
```

with:

```markdown
Dropping it gives the terminal back. The shell, the checklist of
`brain config set` and the `brain logs` browser all borrow it through here.
`child_terminal.rs` is test support: it runs
```

- [ ] **Step 7: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add Cargo.toml Cargo.lock src/personalization/checklist src/command/logs/interactive docs/architecture.md
git commit -m "refactor: borrow the terminal in one way everywhere (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 3: Finish

**Files:** none.

- [ ] **Step 1: Check what is left**

```sh
rg -l 'enable_raw_mode|EnterAlternateScreen|PushKeyboardEnhancementFlags' src
cargo tree -d --depth 0 | grep -E '^(ratatui|crossterm) '
```

Expected: `src/command/configuration.rs` alone, then nothing.

- [ ] **Step 2: Run the repository's checks, once**

```sh
cargo clippy --release --all-targets -- -D warnings
cargo test --profile fast-test
```

Expected: both succeed. Fix what they report, then run both again.

- [ ] **Step 3: See it in a terminal**

No agent and no signed-in session is needed. In iTerm2, and in the terminal of
Orca or VS Code, each once directly and once inside tmux. Use the virtual machine
that the toolkit's [`docs/testing.md`](../testing.md) describes, never the
development machine's own desktop.

```sh
cargo run --release -- logs
```

Expected: the browser opens on its own screen. `q` brings the shell's lines back
as they were, with the cursor visible, and typing echoes.

- [ ] **Step 4: Run the live matrices**

They drive the whole shell with real agent programs against local model servers
in throwaway homes, with no signed-in session. Read "The milestone gate" in
brain's `docs/testing.md` first. `$SUPPORTED` is a directory outside the
repository that holds a `claude` (2.1.345 or later) and a `codex` (0.178.0 or
later) program, and `$RESULTS` one for the reports.

```sh
cargo build --release --locked --bin brain --example m2_screen
cargo build --profile fast-test --locked --bin brain --features test-leases --target-dir target/test-leases
python3 -B scripts/check_m1_trust.py --matrix all --brain target/release/brain \
  --lease-brain target/test-leases/fast-test/brain \
  --supported-dir "$SUPPORTED" --results "$RESULTS/toolkit-guard-m1.jsonl"
python3 -B scripts/check_m2_sessions.py --matrix all --brain target/release/brain \
  --lease-brain target/test-leases/fast-test/brain \
  --supported-dir "$SUPPORTED" --results "$RESULTS/toolkit-guard-m2.jsonl"
```

Expected: every case `PASS`. For one flaky case, `--cases <name>` runs it alone.

- [ ] **Step 5: Push**

```sh
git push -u origin HEAD
git log --oneline origin/main..HEAD
```

Expected: two commits, each with its version. The repository has no CI
workflow, so Steps 2 and 4 are the checks.

Landing means a crash in brain leaves a usable terminal with the message on it,
and the pane slice can turn pastes on in one place.
