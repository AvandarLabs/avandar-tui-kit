# `m3-dif-term` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** dif takes the terminal, gives it back, reports panics, reads input
and sets the clipboard with `avandar-tui-term` instead of its own code.

**Architecture:** `src/tui/terminal.rs` keeps `with_terminal` and holds the
toolkit's guard behind it. The event loop asks an `InputReader` for events.
`src/clipboard.rs` picks a route with the toolkit and turns the result into the
status line's words, behind the copy function that the tests already inject.

**Tech Stack:** Rust edition 2024, ratatui 0.30, crossterm 0.29,
`avandar-tui-term` (feature `mouse`) and `ratatui-mouse` (feature `vt100`) from
one commit of `AvandarLabs/avandar-tui-kit`.

**Repository:** `AvandarLabs/avandar`, from `develop`. Every path is relative to
the repository's root, and the app is in `apps/difit-wrapper/`.

**Specs:** [roadmap, M3](../specs/roadmap.md#m3-avandar-tui-term),
[behavior that changes on purpose](../specs/roadmap.md#behavior-that-changes-on-purpose),
[how apps depend on the toolkit](../specs/roadmap.md#how-apps-depend-on-the-toolkit),
[the adoption](../specs/avandar-tui-term.md#dif-in-m3-dif-term),
[`guard`](../specs/avandar-tui-term.md#guard),
[`panic`](../specs/avandar-tui-term.md#panic),
[`input`](../specs/avandar-tui-term.md#input) and
[`clipboard`](../specs/avandar-tui-term.md#clipboard).

---

## Before you start

Work on a branch from `develop`, for example `feat/dif-toolkit-terminal`.

| Needs | Command | Expected |
| --- | --- | --- |
| `m3-term-labs`, on the toolkit's `main` | `git clone --quiet --depth 1 https://github.com/AvandarLabs/avandar-tui-kit "$TOOLKIT" && ls "$TOOLKIT/crates/avandar-tui-term/examples"`, after `export TOOLKIT="$(mktemp -d)/avandar-tui-kit"` | `capability_probe` and `term_lab` |
| dif at its base passes | `cargo test` in `apps/difit-wrapper` | Every suite passes. See the two notes below. |

Two things on a developer's machine make dif's own tests fail, before this slice
as after it:

- Tests that run a program in a pane start `$SHELL -ic` and wait 5 seconds. A
  slow shell profile fails them. With zsh, `export ZDOTDIR="$(mktemp -d)"` gives
  the tests an empty profile.
- `tests/web_shell.rs` picks free ports in parallel, and on macOS two tests can
  pick the same one: `Address already in use`. Run that file alone with
  `cargo test --test web_shell -- --test-threads=1`.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| The items under [Consumes](#consumes) exist with these signatures, in these modules and with no re-export at the crate's root | Read the module files in `$TOOLKIT/crates/avandar-tui-term/src/` | Use the name the crate has. A missing item or another meaning is a toolkit change: stop and say so. |
| `TerminalSettings::full_screen()`, `with_step` and `without_step` are `const` | The same files | Make `SETTINGS` in `terminal.rs` a function that returns the settings |
| The guard undoes its steps in reverse: mouse, cursor, alternate screen, raw mode | `docs/term.md` in the toolkit | Stop. The order is what `terminal_tests` asserts. |
| `ratatui-mouse` at that commit has the same API as its tag `v0.1.0` | Task 1, step 4: dif compiles with no other change to its mouse code | Read the crate's changelog and change the call it names |

## Interfaces

### Consumes

```rust
// avandar_tui_term::guard
pub enum TerminalStep { RawMode, AlternateScreen, HiddenCursor, Paste, Focus, KeyboardFlags, Mouse, App }
impl TerminalSettings {
    pub const fn full_screen() -> Self;
    pub const fn with_step(self, step: TerminalStep) -> Self;
    pub const fn without_step(self, step: TerminalStep) -> Self;
}
impl TerminalGuard {
    pub fn enter(choice: ScreenChoice, settings: &TerminalSettings) -> Result<Self, TermError>;
    pub fn restore(&mut self) -> Result<(), TermError>;
}
// avandar_tui_term::screen
pub enum ScreenChoice { Stdout, Stderr, ControllingTerminal }
// avandar_tui_term::panic
pub fn install_panic_hook();
pub fn take_background_panics() -> Vec<BackgroundPanic>; // Display: the thread and the place
// avandar_tui_term::input
impl InputReader { pub fn new() -> Self; }
impl<S: EventSource> InputReader<S> {
    pub const fn settings_mut(&mut self) -> &mut InputSettings; // paste_burst: Option<PasteBurstSettings>
    pub fn next_event(&mut self, wait: Duration) -> Result<Option<Event>, TermError>;
}
// avandar_tui_term::environment
impl TerminalEnvironment {
    pub fn detect() -> Self;
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<OsString>) -> Self;
}
// avandar_tui_term::clipboard
pub fn probe_tmux_clipboard(timeout: Duration) -> Option<TmuxClipboard>;
pub fn choose_clipboard_routes(
    environment: &TerminalEnvironment,
    tmux: Option<TmuxClipboard>,
    preference: ClipboardPreference,
) -> Result<Vec<ClipboardRoute>, ClipboardError>;
pub fn copy_to_clipboard(
    text: &str,
    routes: &[ClipboardRoute],
    writer: &mut impl Write,
    settings: &ClipboardSettings,
) -> Result<ClipboardReport, ClipboardError>;
pub enum CopyDelivery { Confirmed, SentUnconfirmed }
```

### Produces

```rust
// src/tui/terminal.rs
pub(super) type DrawingTerminal = Terminal<CrosstermBackend<Stdout>>;
pub(super) fn with_terminal(run: impl FnOnce(&mut DrawingTerminal) -> Result<()>) -> Result<()>;
pub(super) fn repaint_after_background_panic(
    terminal: &mut DrawingTerminal,
) -> Result<Option<String>>;
// src/clipboard.rs
pub fn copy(text: &str) -> Result<CopyDelivery>;
pub fn copy_notice(text: &str, result: &Result<CopyDelivery>) -> String;
// src/tui/event_loop.rs
pub(super) fn dispatch_input(
    app: &mut App,
    event: &Event,
    now: Instant,
    copy: &mut impl FnMut(&str) -> Result<CopyDelivery>,
);
```

## Files

| File, under `apps/difit-wrapper/` | Create, change or delete | What it holds |
| --- | --- | --- |
| `Cargo.toml`, `Cargo.lock` | Change | The two toolkit crates, pinned to one commit |
| `src/tui/terminal.rs` | Change, almost all of it | The guard, and the repaint after a background panic. Its own hook and restore go. |
| `src/tui/terminal_tests.rs` | Change | Order of restoring, paste stays off, a panic on another thread |
| `src/tui/app/background_tests.rs` | Create | The status line after a background thread failed, with and without a name |
| `src/tui/event_loop.rs` | Change | `InputReader` in place of crossterm's `poll` and `read` |
| `src/clipboard.rs` | Change, almost all of it | Routes from the toolkit, dif's words for the result. `osc52` and `base64` go with their tests: the toolkit has them. |
| `src/clipboard_tests.rs` | Create | Four sessions over SSH: sent, too long, blocked by tmux, no clipboard |
| `src/tui/app/select.rs`, `select_tests.rs`, `forward_tests.rs` | Change | The injected copy function says how a copy was delivered |
| `src/tui/app/mod.rs` | Change | One line for the new tests |
| `docs/architecture.md`, `docs/testing.md`, `docs/keybindings.md`, `docs/features.md` | Change | What copying and leaving the terminal do now |

## Rules for this slice

- The rules are in the repository's `AGENTS.md` and in
  `apps/difit-wrapper/AGENTS.md`. Comments never mention a plan or an earlier
  version of the code.
- Two test files are close to the app's limit of 400 lines. Do not add tests to
  `select_tests.rs` or `forward_tests.rs`.
- No toolkit code is patched here. If the crate has to change, stop and say so.

## Tasks

Commands run in `apps/difit-wrapper` unless a step says otherwise.

### Task 1: The terminal and its input

**Files:** `src/tui/terminal_tests.rs`, `src/tui/app/background_tests.rs`,
`src/tui/app/mod.rs`, `src/tui/app/select.rs`, `src/tui/app/select_tests.rs`,
`Cargo.toml`, `Cargo.lock`, `src/tui/terminal.rs`, `src/tui/event_loop.rs`

- [ ] **Step 1: Write the failing tests**

The existing test also checks the order now, and that bracketed paste stays off.
The new one lets a worker thread panic over a drawn frame.

Replace all of `apps/difit-wrapper/src/tui/terminal_tests.rs` with:

```rust
//! Exercise dif's terminal lifecycle on an actual PTY in a separate process.

use std::io::{Read, Write, stdout};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc;
use std::time::Duration;

use anyhow::{Result, bail};
use crossterm::terminal::is_raw_mode_enabled;
use portable_pty::{CommandBuilder, PtySize, native_pty_system};

use super::terminal::{DrawingTerminal, repaint_after_background_panic, with_terminal};

/// Names the scenario for the test that runs in the child.
pub(in crate::tui) const SCENARIO: &str = "DIF_TEST_TERMINAL_SCENARIO";

#[test]
fn terminal_child() {
    let Ok(scenario) = std::env::var(SCENARIO) else {
        return;
    };
    let result = catch_unwind(AssertUnwindSafe(|| {
        with_terminal(|terminal| {
            assert!(is_raw_mode_enabled()?);
            match scenario.as_str() {
                "error" => bail!("input failed"),
                "panic" => panic!("intentional terminal panic"),
                "background" => panic_on_another_thread(terminal),
                _ => Ok(()),
            }
        })
    }));
    assert!(!is_raw_mode_enabled().unwrap());
    stdout().write_all(b"raw mode restored\n").unwrap();
    match scenario.as_str() {
        "error" => assert_eq!(result.unwrap().unwrap_err().to_string(), "input failed"),
        "panic" => assert!(result.is_err()),
        _ => result.unwrap().unwrap(),
    }
}

/// Draw one frame, let a worker thread panic over it, and draw it again.
fn panic_on_another_thread(terminal: &mut DrawingTerminal) -> Result<()> {
    terminal.draw(|frame| frame.render_widget("dif-frame", frame.area()))?;
    assert_eq!(repaint_after_background_panic(terminal)?, None);
    let worker = std::thread::Builder::new()
        .name("poller".into())
        .spawn(|| panic!("intentional worker panic"))?;
    assert!(worker.join().is_err());
    let notice = repaint_after_background_panic(terminal)?.expect("the panic was kept");
    assert!(notice.contains("poller"), "{notice}");
    assert!(!notice.contains("intentional"), "{notice}");
    terminal.draw(|frame| frame.render_widget("dif-frame", frame.area()))?;
    Ok(())
}

fn run_terminal_child(scenario: &str) -> String {
    run_on_terminal("tui::terminal_tests::terminal_child", scenario)
}

/// Run the test `name` alone in a process with a terminal of its own, and
/// return every byte it wrote.
pub(in crate::tui) fn run_on_terminal(name: &str, scenario: &str) -> String {
    let pair = native_pty_system().openpty(PtySize::default()).unwrap();
    let mut command = CommandBuilder::new(std::env::current_exe().unwrap());
    command.args(["--exact", name, "--nocapture"]);
    command.env(SCENARIO, scenario);
    let mut child = pair.slave.spawn_command(command).unwrap();
    drop(pair.slave);
    let mut reader = pair.master.try_clone_reader().unwrap();
    let (send, recv) = mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = reader.read_to_end(&mut bytes);
        let _ = send.send(String::from_utf8_lossy(&bytes).into_owned());
    });
    let output = recv
        .recv_timeout(Duration::from_secs(10))
        .unwrap_or_else(|error| {
            let _ = child.kill();
            panic!("terminal child did not finish: {error}");
        });
    assert!(child.wait().unwrap().success(), "{output}");
    output
}

#[test]
fn gives_the_terminal_back_on_normal_exit_error_and_panic() {
    for scenario in ["success", "error", "panic"] {
        let output = run_terminal_child(scenario);
        let mut searched = 0;
        for modes in [
            "\x1b[?1049h",
            "\x1b[?1000h\x1b[?1002h\x1b[?1006h",
            "\x1b[?9l\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1005l\x1b[?1006l\x1b[?1015l\x1b[?1016l",
            "\x1b[?25h",
            "\x1b[?1049l",
            "raw mode restored",
        ] {
            let found = output[searched..].find(modes);
            assert!(found.is_some(), "{scenario}: {modes:?} in {output:?}");
            searched += found.unwrap() + modes.len();
        }
        assert!(!output.contains("\x1b[?2004h"), "{scenario}: {output:?}");
        if scenario == "panic" {
            assert!(
                output.find("\x1b[?1049l").unwrap()
                    < output.find("intentional terminal panic").unwrap()
            );
        }
    }
}

#[test]
fn a_panic_on_another_thread_keeps_the_screen_and_repaints_it() {
    let output = run_terminal_child("background");
    let message = output.find("intentional worker panic").unwrap();
    let left = output.find("\x1b[?1049l").unwrap();
    assert!(message < left, "{output:?}");
    let repainted = &output[message..left];
    assert!(repainted.contains("dif-frame"), "{output:?}");
}
```

One more test runs the event loop itself after such a panic, with an app from
`select_tests.rs`, and reads the status line.

Create `apps/difit-wrapper/src/tui/app/background_tests.rs`:

```rust
//! What the status line says of a background thread that failed, on a terminal.

use std::thread;

use super::select::tests::fixture;
use crate::tui::event_loop::run_event_loop;
use crate::tui::terminal::with_terminal;
use crate::tui::terminal_tests::{SCENARIO, run_on_terminal};

/// Let a thread with the scenario's name panic, then draw one frame.
#[test]
fn event_loop_child() {
    let Ok(scenario) = std::env::var(SCENARIO) else {
        return;
    };
    let (_dir, mut app) = fixture();
    app.quit();
    with_terminal(|terminal| {
        let worker = match scenario.as_str() {
            "" => thread::Builder::new(),
            name => thread::Builder::new().name(name.into()),
        };
        let worker = worker.spawn(|| panic!("intentional worker panic"))?;
        assert!(worker.join().is_err());
        run_event_loop(terminal, &mut app)
    })
    .unwrap();
}

#[test]
fn the_status_line_names_a_background_thread_that_failed_and_reports_one_without_a_name() {
    for (name, expected) in [
        (
            "poller",
            "Background failure: Thread 'poller' panicked at src",
        ),
        ("", "Background failure: A thread panicked at src"),
    ] {
        let output = run_on_terminal("tui::app::background_tests::event_loop_child", name);
        let message = output.find("intentional worker panic").unwrap();
        let left = output.find("\x1b[?1049l").unwrap();
        let frame = output.get(message..left);
        let has_notice = frame.is_some_and(|frame| frame.contains(expected));
        assert!(has_notice, "{expected:?} in {output:?}");
    }
}
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust

mod diff_settlement;
```

with:

```rust

#[cfg(all(test, unix))]
mod background_tests;
mod diff_settlement;
```

In `apps/difit-wrapper/src/tui/app/select.rs`, replace:

```rust
mod tests;
```

with:

```rust
pub(super) mod tests;
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
fn fixture() -> (TempDir, App) {
```

with:

```rust
pub(in crate::tui::app) fn fixture() -> (TempDir, App) {
```

- [ ] **Step 2: Run them**

Run:

```sh
cargo test --lib tui::terminal_tests
```

Expected: FAIL to compile, with
``unresolved import `super::terminal::repaint_after_background_panic` `` and
``type alias `DrawingTerminal` is private``.

- [ ] **Step 3: Depend on the crates**

In `apps/difit-wrapper/Cargo.toml`, replace:

```toml
anyhow = "1"
```

with:

```toml
anyhow = "1"
# Taking the terminal and giving it back, the panic hook, reading input and
# setting the clipboard.
avandar-tui-term = { git = "https://github.com/AvandarLabs/avandar-tui-kit", rev = "0000000000000000000000000000000000000000", features = [
  "mouse",
] }
```

In `apps/difit-wrapper/Cargo.toml`, replace:

```toml
ratatui-mouse = { git = "https://github.com/AvandarLabs/avandar-tui-kit", tag = "v0.1.0", features = [
```

with:

```toml
ratatui-mouse = { git = "https://github.com/AvandarLabs/avandar-tui-kit", rev = "0000000000000000000000000000000000000000", features = [
```

- [ ] **Step 4: Pin them to the newest commit of the toolkit's `main`**

Run:

```sh
TOOLKIT_REV="$(git ls-remote https://github.com/AvandarLabs/avandar-tui-kit refs/heads/main | cut -f1)"
TOOLKIT_REV="$TOOLKIT_REV" perl -pi -e 's/(avandar-tui-kit", rev = ")[0-9a-f]{40}/$1$ENV{TOOLKIT_REV}/' Cargo.toml
cargo update -p ratatui-mouse
git diff Cargo.toml Cargo.lock
```

Expected: both `rev` values are the same 40 characters. In the lockfile
`avandar-tui-term` is new, `ratatui-mouse` has the new commit, and no other
package changes its version.

- [ ] **Step 5: Hold the terminal with the guard**

`Terminal` keeps drawing on standard output, as before. The guard writes the
modes. `guard.restore()` runs before its result is used, so that an error in the
loop never keeps the terminal.

Replace all of `apps/difit-wrapper/src/tui/terminal.rs` with:

```rust
//! The terminal dif draws on: taking it, and giving it back whatever happens.

use std::io::{Stdout, stdout};

use anyhow::{Context, Result};
use avandar_tui_term::guard::{TerminalGuard, TerminalSettings, TerminalStep};
use avandar_tui_term::panic::{install_panic_hook, take_background_panics};
use avandar_tui_term::screen::ScreenChoice;
use ratatui::layout::{Position, Rect};
use ratatui::{Terminal, backend::CrosstermBackend};

/// The terminal dif draws its frames on.
pub(super) type DrawingTerminal = Terminal<CrosstermBackend<Stdout>>;

/// The whole screen with the mouse. Bracketed paste stays off: the agent pane
/// takes keys only, so a paste has to arrive as keys.
const SETTINGS: TerminalSettings = TerminalSettings::full_screen()
    .without_step(TerminalStep::Paste)
    .with_step(TerminalStep::Mouse);

/// Take the terminal, run the event loop on it, and give it back before
/// returning, or before a panic on this thread is reported.
pub(super) fn with_terminal(run: impl FnOnce(&mut DrawingTerminal) -> Result<()>) -> Result<()> {
    install_panic_hook();
    let mut guard =
        TerminalGuard::enter(ScreenChoice::Stdout, &SETTINGS).context("taking the terminal")?;
    let result = Terminal::new(CrosstermBackend::new(stdout()))
        .context("creating terminal")
        .and_then(|mut terminal| run(&mut terminal));
    let restored = guard.restore().context("giving the terminal back");
    result.and(restored)
}

/// Repaint the whole frame after a panic on another thread, whose message
/// landed on top of it. Returns the status line's text for the last one.
pub(super) fn repaint_after_background_panic(
    terminal: &mut DrawingTerminal,
) -> Result<Option<String>> {
    let Some(panic) = take_background_panics().pop() else {
        return Ok(None);
    };
    let size = terminal.size().context("reading the terminal's size")?;
    terminal
        .resize(Rect::from((Position::ORIGIN, size)))
        .context("repainting after a background failure")?;
    Ok(Some(format!("Background failure: {panic}")))
}
```

- [ ] **Step 6: Read input through the reader**

In `apps/difit-wrapper/src/tui/event_loop.rs`, delete:

```rust
use std::io::Stdout;
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, replace:

```rust
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
```

with:

```rust
use avandar_tui_term::input::InputReader;
use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, replace:

```rust
use super::start_review::handle_start_review_key;
```

with:

```rust
use super::start_review::handle_start_review_key;
use super::terminal::{DrawingTerminal, repaint_after_background_panic};
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, replace:

```rust
pub fn run_event_loop(
    terminal: &mut Terminal<CrosstermBackend<Stdout>>,
    app: &mut App,
) -> Result<()> {
    loop {
        app.reap_llm();
```

with:

```rust
pub(super) fn run_event_loop(terminal: &mut DrawingTerminal, app: &mut App) -> Result<()> {
    let mut input = InputReader::new();
    // Pasted text reaches the agent pane as keys, so keys are never joined.
    input.settings_mut().paste_burst = None;
    loop {
        app.reap_llm();
        if let Some(notice) = repaint_after_background_panic(terminal)? {
            app.notice = Some((notice, Instant::now()));
        }
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, replace:

```rust
        let poll = input_wait(now, app.mouse.next_deadline());
        if event::poll(poll)? {
            dispatch_input(
                app,
                &event::read()?,
                Instant::now(),
                &mut crate::clipboard::copy,
            );
```

with:

```rust
        let wait = input_wait(now, app.mouse.next_deadline());
        if let Some(event) = input.next_event(wait)? {
            dispatch_input(app, &event, Instant::now(), &mut crate::clipboard::copy);
```

- [ ] **Step 7: Run the tests**

Run:

```sh
cargo test --lib tui::
```

Expected: PASS, 121 tests. Three of them are in `tui::terminal_tests` and two in
`tui::app::background_tests`. One test of each file does nothing by itself: the
others start it as a program on a terminal of its own.

- [ ] **Step 8: Commit**

```sh
git add Cargo.toml Cargo.lock src/tui
git commit -m "refactor(difit-wrapper): hold the terminal with avandar-tui-term"
```

### Task 2: The clipboard

**Files:** `src/clipboard_tests.rs`, `src/clipboard.rs`, `src/tui/event_loop.rs`,
`src/tui/app/select.rs`, `src/tui/app/select_tests.rs`,
`src/tui/app/forward_tests.rs`

- [ ] **Step 1: Write the failing tests**

Each session is described by a lookup, so nothing reads this machine's
environment and no clipboard is touched.

Create `apps/difit-wrapper/src/clipboard_tests.rs`:

```rust
use std::ffi::OsString;

use avandar_tui_term::clipboard::{CopyDelivery, TmuxClipboard};
use avandar_tui_term::environment::{HostSystem, TerminalEnvironment};

use super::{copy_in_session, copy_notice};

/// A session on a Mac that someone reached over SSH.
fn ssh_session(variables: &[(&str, &str)]) -> TerminalEnvironment {
    let mut environment = TerminalEnvironment::from_lookup(|name| {
        variables
            .iter()
            .chain(&[("SSH_CONNECTION", "client"), ("TERM", "xterm-256color")])
            .find(|(key, _)| *key == name)
            .map(|(_, value)| OsString::from(value))
    });
    environment.host = HostSystem::MacOs;
    environment
}

#[test]
fn over_ssh_only_the_terminal_gets_the_text_and_the_copy_is_unconfirmed() {
    let mut written = Vec::new();
    let result = copy_in_session("hi", &ssh_session(&[]), None, &mut written);
    assert_eq!(written, b"\x1b]52;c;aGk=\x07");
    assert_eq!(
        result.as_ref().ok(),
        Some(&CopyDelivery::SentUnconfirmed),
        "{result:?}"
    );
    assert_eq!(
        copy_notice("hi", &result),
        "Sent 2 characters to the terminal, not confirmed"
    );
}

#[test]
fn over_ssh_a_text_over_the_limit_is_refused_and_nothing_is_sent() {
    let text = "x".repeat(74_001);
    let mut written = Vec::new();
    let result = copy_in_session(&text, &ssh_session(&[]), None, &mut written);
    assert!(written.is_empty());
    assert_eq!(
        copy_notice(&text, &result),
        "Copy failed: 74001 bytes, and at most 74000 fit"
    );
}

#[test]
fn a_blocked_route_is_refused_with_the_way_to_allow_it() {
    let environment = ssh_session(&[("TMUX", "socket")]);
    let mut written = Vec::new();
    let result = copy_in_session("hi", &environment, Some(TmuxClipboard::new()), &mut written);
    assert!(written.is_empty());
    assert_eq!(
        copy_notice("hi", &result),
        "Copy failed: tmux needs: set -g set-clipboard on"
    );
}

#[test]
fn a_terminal_without_a_clipboard_is_refused() {
    let environment = ssh_session(&[("TERM", "dumb")]);
    let mut written = Vec::new();
    let result = copy_in_session("hi", &environment, None, &mut written);
    assert!(written.is_empty());
    assert_eq!(
        copy_notice("hi", &result),
        "Copy failed: this terminal has no clipboard"
    );
}
```

In `apps/difit-wrapper/src/clipboard.rs`, replace:

```rust
        );
    }
}
```

with:

```rust
        );
    }
}

#[cfg(test)]
#[path = "clipboard_tests.rs"]
mod session_tests;
```

- [ ] **Step 2: Run them**

Run:

```sh
cargo test --lib clipboard
```

Expected: FAIL to compile, with
``unresolved imports `super::copy_in_session`, `super::copy_notice` ``.

- [ ] **Step 3: Copy through the toolkit's routes**

The tests move to the name `tests`, and the old ones go with the code they
tested.

Replace all of `apps/difit-wrapper/src/clipboard.rs` with:

```rust
//! Copying text to the clipboard of the person at the terminal.
//!
//! In a local session that is the system's own tool, then an OSC 52 sequence.
//! Over SSH it is OSC 52 only: a tool there would fill the clipboard of the
//! remote machine. A copy that cannot work is refused with the reason, and
//! nothing is sent.

use std::io::{Write, stdout};
use std::time::Duration;

use anyhow::{Result, anyhow};
use avandar_tui_term::clipboard::{
    ClipboardError, ClipboardPreference, ClipboardSettings, CopyDelivery, NoRouteReason,
    RouteFailureKind, TmuxClipboard, choose_clipboard_routes, copy_to_clipboard,
    probe_tmux_clipboard,
};
use avandar_tui_term::environment::TerminalEnvironment;

/// How long tmux gets to say what it does with a clipboard sequence.
const TMUX_ANSWER_TIMEOUT: Duration = Duration::from_millis(500);

/// Copy `text` and say what is known about the copy. Blocks for at most a few
/// seconds, and only when the clipboard tool or tmux does not answer.
pub fn copy(text: &str) -> Result<CopyDelivery> {
    let environment = TerminalEnvironment::detect();
    let tmux = environment
        .is_tmux
        .then(|| probe_tmux_clipboard(TMUX_ANSWER_TIMEOUT))
        .flatten();
    copy_in_session(text, &environment, tmux, &mut stdout())
}

/// [`copy`] for a session described by `environment` and `tmux`, writing any
/// terminal sequence to `writer`.
fn copy_in_session(
    text: &str,
    environment: &TerminalEnvironment,
    tmux: Option<TmuxClipboard>,
    writer: &mut impl Write,
) -> Result<CopyDelivery> {
    let settings = ClipboardSettings::default();
    choose_clipboard_routes(environment, tmux, ClipboardPreference::LocalTool)
        .and_then(|routes| copy_to_clipboard(text, &routes, writer, &settings))
        .map(|report| report.delivery)
        .map_err(|error| anyhow!(refusal_text(&error)))
}

/// Why nothing was copied, short enough for the status line.
fn refusal_text(error: &ClipboardError) -> String {
    match error {
        ClipboardError::NoRoute {
            reason: NoRouteReason::BlockedByTmux,
        } => "tmux needs: set -g set-clipboard on".into(),
        ClipboardError::NoRoute {
            reason: NoRouteReason::DumbTerminal,
        } => "this terminal has no clipboard".into(),
        ClipboardError::AllRoutesFailed { failures } => failures
            .iter()
            .find_map(|failure| match failure.kind {
                RouteFailureKind::TooLarge { bytes, limit } => {
                    Some(format!("{bytes} bytes, and at most {limit} fit"))
                }
                _ => None,
            })
            .unwrap_or_else(|| error.to_string()),
        _ => error.to_string(),
    }
}

/// What the status line says about a copy of `text`.
#[must_use]
pub fn copy_notice(text: &str, result: &Result<CopyDelivery>) -> String {
    let characters = text.chars().count();
    match result {
        Ok(CopyDelivery::Confirmed) => format!("Copied {characters} characters"),
        Ok(CopyDelivery::SentUnconfirmed) => {
            format!("Sent {characters} characters to the terminal, not confirmed")
        }
        Err(error) => format!("Copy failed: {error:#}"),
    }
}

#[cfg(test)]
#[path = "clipboard_tests.rs"]
mod tests;
```

- [ ] **Step 4: Pass the delivery to the status line**

In `apps/difit-wrapper/src/tui/event_loop.rs`, replace:

```rust
use anyhow::Result;
```

with:

```rust
use anyhow::Result;
use avandar_tui_term::clipboard::CopyDelivery;
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, replace:

```rust
    copy: &mut impl FnMut(&str) -> Result<()>,
```

with:

```rust
    copy: &mut impl FnMut(&str) -> Result<CopyDelivery>,
```

In `apps/difit-wrapper/src/tui/app/select.rs`, replace:

```rust

use crossterm::event::{Event, MouseButton};
```

with:

```rust

use avandar_tui_term::clipboard::CopyDelivery;
use crossterm::event::{Event, MouseButton};
```

In `apps/difit-wrapper/src/tui/app/select.rs`, replace:

```rust

use crate::tui::{main_diff_view::MainDiffView, mouse::Target};
```

with:

```rust

use crate::clipboard::copy_notice;
use crate::tui::{main_diff_view::MainDiffView, mouse::Target};
```

In `apps/difit-wrapper/src/tui/app/select.rs`, replace:

```rust
        now: Instant,
        copy: &mut impl FnMut(&str) -> anyhow::Result<()>,
    ) -> bool {
```

with:

```rust
        now: Instant,
        copy: &mut impl FnMut(&str) -> anyhow::Result<CopyDelivery>,
    ) -> bool {
```

In `apps/difit-wrapper/src/tui/app/select.rs`, replace:

```rust
        now: Instant,
        copy: &mut impl FnMut(&str) -> anyhow::Result<()>,
    ) {
```

with:

```rust
        now: Instant,
        copy: &mut impl FnMut(&str) -> anyhow::Result<CopyDelivery>,
    ) {
```

In `apps/difit-wrapper/src/tui/app/select.rs`, replace:

```rust
                let notice = match copy(&text) {
                    Ok(()) => format!("Copied {} characters", text.chars().count()),
                    Err(e) => format!("Copy failed: {e:#}"),
                };
                self.notice = Some((notice, now));
```

with:

```rust
                let result = copy(&text);
                self.notice = Some((copy_notice(&text, &result), now));
```

- [ ] **Step 5: Let the tests' copy functions confirm**

Run:

```sh
perl -pi -e 's/Ok\(\(\)\)(;?)$/Ok(CopyDelivery::Confirmed)$1/; s/^(use crossterm::event::\{)$/use avandar_tui_term::clipboard::CopyDelivery;\n$1/' src/tui/app/select_tests.rs src/tui/app/forward_tests.rs
git diff --stat src/tui/app
```

Expected: `select_tests.rs` has 5 changed lines and one new one, and
`forward_tests.rs` 4 and one.

- [ ] **Step 6: Run the tests**

Run:

```sh
cargo test --lib -- clipboard tui::
```

Expected: PASS, 125 tests.

- [ ] **Step 7: Commit**

```sh
git add src/clipboard.rs src/clipboard_tests.rs src/tui/event_loop.rs src/tui/app/select.rs src/tui/app/select_tests.rs src/tui/app/forward_tests.rs
git commit -m "feat(difit-wrapper): say when a copy cannot be confirmed"
```

### Task 3: Finish

**Files:** `docs/architecture.md`, `docs/testing.md`, `docs/keybindings.md`,
`docs/features.md`

- [ ] **Step 1: Update the app's docs**

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
│   └── cli.rs         `dif config` list (with the file path), get, set, and the /dev/tty prompt
```

with:

```markdown
│   └── cli.rs         `dif config` list (with the file path), get, set, and the /dev/tty prompt
├── clipboard.rs       copying to the clipboard of the person at the terminal, and what is known about it
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
    ├── terminal.rs    terminal setup and teardown, including on panic
```

with:

```markdown
    ├── terminal.rs    taking the terminal and giving it back; the repaint after a background panic
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
The tagged `ratatui-mouse` dependency handles gestures, text ranges, and
```

with:

```markdown
The `ratatui-mouse` dependency handles gestures, text ranges, and
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
Cleanup resets all tracking and coordinate modes on the drawing stream, leaves
the alternate screen, shows the cursor, and restores raw mode. The same
cleanup runs after an input or draw error and before a panic is reported.

The clipboard is written with `pbcopy`. Over SSH (`SSH_CONNECTION` /
`SSH_TTY`), `dif` also emits an OSC 52 escape so the user's own terminal sets
its clipboard. Inside tmux it sends the escape both plain (accepted with
`set-clipboard on`) and wrapped in a DCS passthrough (forwarded with
`allow-passthrough on`); with neither option set, tmux drops it. The base64 for
OSC 52 is a few lines in `clipboard.rs` rather than a new dependency.
```

with:

```markdown

The terminal itself is held by a guard from `avandar-tui-term` (`terminal.rs`):
raw mode, the alternate screen, a hidden cursor and the mouse modes. It undoes
them in reverse order on a normal exit, after an input or draw error, and before
a panic on the drawing thread is reported. A panic on another thread keeps the
screen: its message lands on the frame, so the loop repaints everything and
names the thread in the statusline. Bracketed paste is off, because the agent
pane takes keys only.

`clipboard.rs` picks the route for a copy from the environment and from what
tmux answers:

- **A local session** uses the system's own tool (`pbcopy` on macOS), then an
  OSC 52 escape if the tool fails.
- **Over SSH** (`SSH_CONNECTION`, `SSH_CLIENT` or `SSH_TTY`) it uses OSC 52
  only. The escape reaches the terminal in front of the person, while a tool
  would fill the clipboard of the remote machine.
- **Inside tmux** the escape is sent plain with `set-clipboard on`, wrapped with
  `allow-passthrough on`, and in both forms when both are on or tmux does not
  answer.

Nothing answers an OSC 52 escape, so the statusline says that such a copy was
sent and is not confirmed. A copy with no route, or with more than 74,000 bytes
for OSC 52, is refused with the reason, and nothing is sent.
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown

- `regex` provides Unicode decimal digit matching for review protocol origin ports.
```

with:

```markdown

- `avandar-tui-term` and `ratatui-mouse` come from one commit of
  [avandar-tui-kit](https://github.com/AvandarLabs/avandar-tui-kit), pinned in
  `Cargo.toml` by its full SHA. The first takes the terminal and gives it back,
  handles panics, reads input and sets the clipboard. The second turns mouse
  events into gestures and selections. Both pins move together.
- `regex` provides Unicode decimal digit matching for review protocol origin ports.
```

In `apps/difit-wrapper/docs/testing.md`, replace:

```markdown
- `tui::terminal_tests`: a real PTY checks the full mouse reset sequence,
  alternate-screen exit, cursor restore, and raw-mode restore on success, an
  input error, and a panic. The tagged mouse crate covers the underlying
  gesture, word, soft-wrap, and cell-range rules.
- `clipboard`: base64 against the RFC 4648 vectors and the OSC 52 escape,
  plain and for tmux. `pbcopy` itself is not unit-tested.
```

with:

```markdown
- `tui::app::background_tests`: the event loop on a real PTY. The status line
  names a background thread that failed, and says that one failed when it has no
  name.
- `tui::terminal_tests`: a real PTY checks the full mouse reset sequence,
  cursor restore, alternate-screen exit, and raw-mode restore, in that order, on
  success, an input error, and a panic, and that bracketed paste stays off. A
  panic on another thread keeps the screen, and the frame is drawn again over
  its message. The mouse crate covers the underlying gesture, word, soft-wrap,
  and cell-range rules.
- `clipboard`: over SSH only the OSC 52 escape is written and the statusline
  says it is not confirmed. Too much text, a tmux that blocks the escape, and a
  terminal without a clipboard are refused with a reason and write nothing. The
  toolkit covers the routes and escapes themselves. `pbcopy` is not unit-tested.
```

In `apps/difit-wrapper/docs/keybindings.md`, replace:

```markdown
| release | copy the selection to the clipboard. The statusline shows `Copied N characters`, and the highlight stays until the next click or key |
```

with:

```markdown
| release | copy the selection to the clipboard. The statusline shows `Copied N characters`, or over SSH that they were sent and are not confirmed. The highlight stays until the next click or key |
```

In `apps/difit-wrapper/docs/keybindings.md`, replace:

```markdown
joined and trailing blanks trimmed. Over SSH the copy also reaches your local
clipboard through OSC 52; in iTerm2 that needs **Settings > General >
Selection > Applications in terminal may access clipboard**, and inside tmux
it needs `set -g set-clipboard on` (or `allow-passthrough on`). The keyboard
scrolls (`Alt+U` / `Alt+D`, `Alt+K` / `Alt+J`) still work without the mouse.
```

with:

```markdown
joined and trailing blanks trimmed. Over SSH the copy goes to your local
clipboard through OSC 52 and not to the remote machine's. In iTerm2 that needs
**Settings > General > Selection > Applications in terminal may access
clipboard**, and inside tmux it needs `set -g set-clipboard on` (or
`allow-passthrough on`). No terminal answers such a copy, so the statusline says
`Sent N characters to the terminal, not confirmed`. If tmux allows neither, or
the selection is over 74,000 bytes, nothing is sent and the statusline says why.
The keyboard scrolls (`Alt+U` / `Alt+D`, `Alt+K` / `Alt+J`) still work without
the mouse.
```

In `apps/difit-wrapper/docs/features.md`, replace:

```markdown
shows `Copied N characters`. A double-click copies the word under the pointer
```

with:

```markdown
shows `Copied N characters`. Over SSH the text goes to the clipboard of the
machine in front of you, and the statusline says it was sent and is not
confirmed. A double-click copies the word under the pointer
```

- [ ] **Step 2: Run every check of the app, once**

Run:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Expected: no output from the first, no warning from the second, and every suite
passes. The library has 601 tests. Fix what they report, then run all three
again.

- [ ] **Step 3: Check what is gone**

Run:

```sh
grep -rnE 'set_hook|take_hook|enable_raw_mode|base64|osc52|event::(poll|read)' src/clipboard.rs src/tui
```

Expected: no line.

- [ ] **Step 4: Commit and push the branch**

```sh
git add docs/architecture.md docs/testing.md docs/keybindings.md docs/features.md
git commit -m "docs(difit-wrapper): describe the terminal guard and the clipboard routes"
git push -u origin HEAD
```

- [ ] **Step 5: Hand over the pull request's text**

Whoever owns the slice opens the pull request into `develop`. Merging needs the
maintainer's approval, and the next dif slice may build on this branch until
then.

Title: `feat(difit-wrapper): take the terminal and the clipboard from avandar-tui-kit`

```markdown
dif now takes the terminal, gives it back, reads input and copies with
`avandar-tui-term`, pinned to one commit of `AvandarLabs/avandar-tui-kit`
together with `ratatui-mouse`. dif's own panic hook, teardown, OSC 52 and
base64 code is deleted.

What a person sees:

- Over SSH a copy goes only to the clipboard of the machine in front of them.
  The remote machine's clipboard is no longer filled. The status line says
  `Sent N characters to the terminal, not confirmed`, because no terminal
  answers.
- When tmux blocks the copy, or it is over 74,000 bytes over SSH, nothing is
  sent and the status line says why.
- A failure on a background thread no longer leaves its message in the frame:
  dif repaints, and the status line names the thread or says that one without a
  name failed.

Bracketed paste stays off.

Checks: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and
`cargo test` in `apps/difit-wrapper`.
```

- [ ] **Step 6: Read the checks once the pull request is open**

They run on pull requests, not on pushed branches.

Run:

```sh
gh pr checks --watch
```

Expected: `difit-wrapper` and `lint-pr-title` succeed, and no job fails.

The slice has landed when that pull request is merged into `develop`. This plan
is deleted in the toolkit's repository by a docs change after that.
