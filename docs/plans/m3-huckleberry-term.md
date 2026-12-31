# `m3-huckleberry-term` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** huckleberry-cli takes the terminal, gives it back, handles panics and
waits for keys and pastes with the toolkit's `term` instead of its own code.

**Architecture:** `src/tui/shell.rs` keeps `Shell` and its methods and holds the
toolkit's guard and input reader. `src/prompt/terminal.rs` keeps the name and
shape of its guard over the toolkit's inline settings, and gains the wait that
two prompts did by hand. Drawing does not change.

**Tech Stack:** Rust edition 2024, ratatui 0.30, crossterm 0.29, tokio 1, and
`avandar-tui-kit` with feature `term`, from one commit.

**Repository:** `jpsyx/huckleberry-cli`, from the branch `feat/toolkit`, which
this slice creates from `main`. Every path is relative to that repository.

**Specs:** [roadmap, M3](../specs/roadmap.md#m3-avandar-tui-term),
[how apps depend on the toolkit](../specs/roadmap.md#how-apps-depend-on-the-toolkit),
[the adoption](../specs/avandar-tui-term.md#huckleberry-cli-in-m3-huckleberry-term),
[`guard`](../specs/avandar-tui-term.md#guard),
[`panic`](../specs/avandar-tui-term.md#panic) and
[`input`](../specs/avandar-tui-term.md#input).

---

## Before you start

| Needs | Command | Expected |
| --- | --- | --- |
| `m3-term-labs`, on the toolkit's `main` | `git clone --quiet --depth 1 https://github.com/AvandarLabs/avandar-tui-kit "$TOOLKIT" && grep -n '^term' "$TOOLKIT/crates/avandar-tui-kit/Cargo.toml"`, after `export TOOLKIT="$(mktemp -d)/avandar-tui-kit"` | One line that starts with `term = [` |
| The app passes at its base | `cargo test --locked` | 1,454 tests pass |
| The toolchain that the app's checks use | `rustup toolchain install 1.95.0 --profile minimal --component rustfmt --component clippy` | Installed. The version is `RUST_TOOLCHAIN` in `.github/workflows/release.yml`. |

Create the branch that every toolkit slice of this app lands on, and work on a
branch from it. The app's `main` does not move, because every push there
publishes a release. A push to another branch runs nothing.

```sh
git fetch origin
git push origin origin/main:refs/heads/feat/toolkit
git fetch origin
git switch -c feat/toolkit-term origin/feat/toolkit
```

**The interactive journeys** in `tests/support/interactive_pty.py` run in a
pseudo-terminal with made-up data and `--offline`. They reach no account and no
network. They need Python 3.9 or newer, and they look for the build's parts in
`target/debug/deps`. So run them with `CARGO_TARGET_DIR` unset and with
`RUSTUP_TOOLCHAIN=1.95.0`: newer versions of cargo keep those files elsewhere.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| The umbrella's feature `term` gives `avandar_tui_kit::term`, with the items under [Consumes](#consumes) in these modules | Read `src/` in `$TOOLKIT/crates/avandar-tui-term` | Use the name the crate has. A missing item or another meaning is a toolkit change: stop and say so. |
| `TerminalGuard::enter` fails before it changes anything when the output is not a terminal | `$TOOLKIT/docs/term.md` | Stop. Nothing here checks for it again. |

## Interfaces

### Consumes

```rust
// avandar_tui_kit::term::screen
pub enum ScreenChoice { Stdout, Stderr, ControllingTerminal } // non_exhaustive
// avandar_tui_kit::term::guard
impl TerminalSettings {
    pub const fn full_screen() -> Self;
    pub const fn inline_prompt() -> Self;
}
impl TerminalGuard {
    pub fn enter(choice: ScreenChoice, settings: &TerminalSettings) -> Result<Self, TermError>;
    pub fn restore(&mut self) -> Result<(), TermError>;
}
// avandar_tui_kit::term::panic
pub fn install_panic_hook();
pub fn take_background_panics() -> Vec<BackgroundPanic>;
// avandar_tui_kit::term::input
pub enum KeyOrPaste { Key(KeyEvent), Paste(String) } // non_exhaustive
impl InputReader { pub fn new() -> Self; }
impl<S: EventSource> InputReader<S> {
    pub fn next_input(&mut self, wait: Duration) -> Result<Option<KeyOrPaste>, TermError>;
    pub fn discard_pending(
        &mut self,
        is_force_quit: impl FnMut(&KeyEvent) -> bool,
    ) -> Result<bool, TermError>;
}
```

### Produces

```rust
// src/prompt/host.rs
impl Input {
    pub fn from_key_or_paste(input: KeyOrPaste) -> Option<Self>;
}
// src/prompt/terminal.rs
impl TerminalGuard {
    pub fn enter() -> Result<Self>;                         // unchanged
    pub fn next_input(&mut self) -> Result<Option<Input>>;  // new
    pub fn restore(&mut self) -> Result<()>;                // unchanged
}
// src/tui/shell.rs: every public method of `Shell` keeps its signature
```

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `Cargo.toml`, `Cargo.lock` | change | The pinned toolkit, and Rust 1.88 as the declared version |
| `src/tui/shell.rs` | change | `Shell` over the toolkit's guard and reader. Its own setup, teardown and panic hook go away. |
| `src/prompt/host.rs` | change | The conversion from the reader's input to the app's |
| `src/prompt/terminal.rs` | change | The guard for one prompt outside the shell, and its wait |
| `src/prompt/text.rs`, `src/prompt/flow/runner.rs` | change | Ask that guard for a key or a paste |
| `crates/huckleberry-api/src/macros.rs`, `src/credentials.rs`, `src/domain/types.rs`, `src/interactive/session_menu.rs`, `src/prompt/dial/wheel.rs`, `src/tui/job.rs` | change | What clippy asks for once the declared version is 1.88. No behavior. |
| `tests/support/interactive_pty.py`, `tests/support/prompt_driver.rs` | change | A step that no longer matched the menu, a helper that loses no key, the journey of a command that panics, and a pasted answer |
| `README.md`, `docs/architecture.md`, `docs/decisions.md` | change | The version, the dependency and the decision |

Modules of [the inventory](../inventory/huckleberry-cli.md#terminal) that this
slice covers: the terminal session owner on stderr and the scoped raw-mode
guard. Both are replaced, and nothing of theirs is left over.

## Rules for this slice

- The app's own rules are in its `AGENTS.md`, `docs/rules/rust.md` and
  `docs/tui.md`.
- Never edit the app's version. Its release job does that.
- `h dash`, a list and a summary that run alone keep `ratatui::init`. The hook it
  installs stays for the whole process, so none of them may start while the
  shell is open. Task 3 checks it.
- Code that reads only keys (`src/prompt/select/`, `src/prompt/dial/`,
  `src/commands/dash.rs`, `src/listing/`, `src/summary.rs`) keeps reading them
  from crossterm.

---

### Task 1: The journeys pass at the base

One step of the session journey no longer matches the menu: Home's sixth row was
a chart that asks how a day is counted, and is now the log, which never asks.
The journeys are this slice's proof, so they have to pass before anything
changes.

They can also fail for a reason that is not the app's. The helper `ui` resizes
the terminal after each key. When a program wakes up to a resize and a key at
once, crossterm hands over the resize and hears of the key again only with the
next one. So the helper now resizes only after the program has read its keys,
and it returns only after the program has answered the resize.

**Files:**

- Change: `tests/support/interactive_pty.py`

- [ ] **Step 1: Run the journeys at the base**

Run:

```sh
RUSTUP_TOOLCHAIN=1.95.0 python3 tests/support/interactive_pty.py --scenario all
```

Expected: FAIL after about a minute with
`AssertionError: UI timeout for 'What time does a day start?'`, from the line
that sends `6`.

- [ ] **Step 2: Lose no key, and reach a chart through its submenu**

In `tests/support/interactive_pty.py`, replace:

```python
        os.write(self.master, value.encode())
```

with:

```python
        os.write(self.master, value.encode())

    def receive(self):
        """Takes what the program has written. A program whose output nobody takes stops."""
        readable, _, _ = select.select([self.master], [], [], 0.1)
        if readable:
            chunk = os.read(self.master, 65536)
            self.buffer += chunk
            self.transcript += chunk

    def wait_until_read(self):
        """Waits until the program has taken every key that was sent."""
        deadline = time.monotonic() + 15
        while struct.unpack("i", fcntl.ioctl(self.slave, termios.FIONREAD, bytes(4)))[0]:
            if time.monotonic() >= deadline:
                raise AssertionError("the program does not read its keys")
            self.receive()

    def resize(self):
        """Asks for a complete frame, which starts with a cleared screen."""
        self.buffer = b""
        self.ui_rows = 25 if getattr(self, "ui_rows", 24) == 24 else 24
        fcntl.ioctl(self.slave, termios.TIOCSWINSZ, struct.pack("HHHH", self.ui_rows, 110, 0, 0))
        self.process.send_signal(signal.SIGWINCH)
```

In `tests/support/interactive_pty.py`, replace:

```python
    """Force a complete frame on resize so assertions also see unchanged cells."""
```

with:

```python
    """Force a complete frame on resize so assertions also see unchanged cells.

    A program that finds a key and a resize at the same moment can miss the key.
    So a resize waits until the keys were read, and this returns, for the next
    key, only when the program has answered the last resize.
    """
```

In `tests/support/interactive_pty.py`, replace:

```python
    terminal.buffer = b""
    rows = getattr(terminal, "ui_rows", 24)
    terminal.ui_rows = 25 if rows == 24 else 24
    fcntl.ioctl(terminal.slave, termios.TIOCSWINSZ, struct.pack("HHHH", terminal.ui_rows, 110, 0, 0))
    terminal.process.send_signal(signal.SIGWINCH)
```

with:

```python
        terminal.wait_until_read()
    terminal.resize()
```

In `tests/support/interactive_pty.py`, replace:

```python
        ready, _, _ = select.select([terminal.master], [], [], 0.1)
        if ready:
            chunk = os.read(terminal.master, 65536)
            terminal.buffer += chunk
            terminal.transcript += chunk
        latest = terminal.buffer.rsplit(b"\x1b[2J", 1)[-1]
        plain = re.sub(rb"\x1b\[[0-?]*[ -/]*[@-~]", b"", latest).decode("utf-8", errors="replace")
        if time.monotonic() >= earliest and re.sub(r"\s+", "", text) in re.sub(r"\s+", "", plain):
```

with:

```python
        terminal.receive()
        _, is_answered, latest = terminal.buffer.rpartition(b"\x1b[2J")
        plain = re.sub(rb"\x1b\[[0-?]*[ -/]*[@-~]", b"", latest).decode("utf-8", errors="replace")
        if is_answered and time.monotonic() >= earliest and re.sub(r"\s+", "", text) in re.sub(r"\s+", "", plain):
```

In `tests/support/interactive_pty.py`, replace:

```python
        if time.monotonic() - refreshed > 0.3:
            terminal.ui_rows = 25 if terminal.ui_rows == 24 else 24
            fcntl.ioctl(terminal.slave, termios.TIOCSWINSZ, struct.pack("HHHH", terminal.ui_rows, 110, 0, 0))
            terminal.process.send_signal(signal.SIGWINCH)
```

with:

```python
        # Without an answer the program had not started to listen.
        if time.monotonic() - refreshed > (0.3 if is_answered else 3):
            terminal.resize()
```

In `tests/support/interactive_pty.py`, replace:

```python
            ui(terminal, "What time does a day start?", "6\r")
```

with:

```python
            # A chart of days still asks for what startup was not told.
            ui(terminal, "Home › Visualizations", "5\r")
            ui(terminal, "What time does a day start?", "2\r")
```

- [ ] **Step 3: Run the journeys again**

Run:

```sh
RUSTUP_TOOLCHAIN=1.95.0 python3 tests/support/interactive_pty.py --scenario all
```

Expected: PASS, `PTY checks passed`.

- [ ] **Step 4: Commit**

```sh
git add tests/support/interactive_pty.py
git commit -m "test: lose no key, and reach a chart through the menu it moved to"
```

### Task 2: Rust 1.88 is the declared version

The code already needs it: `src/commands/dash.rs` uses a language feature that
1.88 brought. Raising the number also turns on lints that wait for it, and the
six other edits are what they ask for.

**Files:**

- Change: `Cargo.toml`, `crates/huckleberry-api/src/macros.rs`,
  `src/credentials.rs`, `src/domain/types.rs`,
  `src/interactive/session_menu.rs`, `src/prompt/dial/wheel.rs`,
  `src/tui/job.rs`

- [ ] **Step 1: Declare the version and follow its lints**

In `Cargo.toml`, replace:

```toml
rust-version = "1.85"
```

with:

```toml
rust-version = "1.88"
```

In `crates/huckleberry-api/src/macros.rs`, replace:

```rust
            pub fn as_str(&self) -> &str {
```

with:

```rust
            pub const fn as_str(&self) -> &str {
```

In `src/credentials.rs`, replace:

```rust
    pub fn is_empty(&self) -> bool {
```

with:

```rust
    pub const fn is_empty(&self) -> bool {
```

In `src/domain/types.rs`, replace:

```rust
    pub fn is_empty(&self) -> bool {
```

with:

```rust
    pub const fn is_empty(&self) -> bool {
```

In `src/interactive/session_menu.rs`, replace:

```rust
        if let Err(error) = result {
            if !prompt::is_cancelled(&error) {
                crate::render::note(&format!("{error:#}"));
            }
```

with:

```rust
        if let Err(error) = result
            && !prompt::is_cancelled(&error)
        {
            crate::render::note(&format!("{error:#}"));
```

In `src/prompt/dial/wheel.rs`, replace:

```rust
    pub fn count(&self) -> usize {
```

with:

```rust
    pub const fn count(&self) -> usize {
```

In `src/tui/job.rs`, replace:

```rust
        if let Some(forms) = self.forms.as_mut() {
            if forms.phase() == Phase::Executing {
                forms.apply(input.clone(), now, host::size());
                if self.reply.is_none() {
                    return;
                }
```

with:

```rust
        if let Some(forms) = self.forms.as_mut()
            && forms.phase() == Phase::Executing
        {
            forms.apply(input.clone(), now, host::size());
            if self.reply.is_none() {
                return;
```

- [ ] **Step 2: Run the tests**

Run: `cargo test --locked`

Expected: PASS, 1,454 tests. No behavior changed, so there is no new one.

- [ ] **Step 3: Commit**

```sh
git add Cargo.toml crates/huckleberry-api/src/macros.rs src/credentials.rs src/domain/types.rs src/interactive/session_menu.rs src/prompt/dial/wheel.rs src/tui/job.rs
git commit -m "build: declare Rust 1.88"
```

### Task 3: The shell's session is the toolkit's

**Files:**

- Change: `tests/support/prompt_driver.rs`, `tests/support/interactive_pty.py`,
  `Cargo.toml`, `Cargo.lock`, `src/prompt/host.rs`, `src/tui/shell.rs`

- [ ] **Step 1: Write the failing journey**

A command runs on a thread of its own. When it panics, the session must stay on
screen, draw everything again and report the failure. The driver uses the real
shell and the real job around a command that does nothing but panic.

In `tests/support/prompt_driver.rs`, replace:

```rust
        return retained();
```

with:

```rust
        return retained();
    } else if mode == "panicking" {
        return panicking();
```

In `tests/support/prompt_driver.rs`, replace:

```rust
    println!("RETAINED_WRITES={}", total.load(Ordering::SeqCst));
    Ok(())
}
```

with:

```rust
    println!("RETAINED_WRITES={}", total.load(Ordering::SeqCst));
    Ok(())
}

fn broken() -> anyhow::Result<app::commands::prepared::CommandProgress> {
    panic!("synthetic command panic")
}

// The real shell and job around a command that panics on its own thread.
fn panicking() -> anyhow::Result<()> {
    use app::{
        commands::{prepared::PreparedCommand, utility_form::ReadyForm},
        interactive::catalog::CommandPath,
        prompt::host::Input,
        tui::{
            App,
            forms::Forms,
            job::{Job, Landing},
            shell::Shell,
        },
    };
    tokio::runtime::Runtime::new()?.block_on(async {
        let mut app = App::new();
        let mut shell = Shell::enter()?;
        let command =
            PreparedCommand::create_prepared(ReadyForm, 10000.0, |()| async { broken() })?;
        let forms = Forms::create_forms(CommandPath(vec!["diaper".into()]), command);
        let mut job = Some(Job::resume(forms, Theme::dark(false)));
        loop {
            if let Some(job) = job.as_mut() {
                job.collect(10000.0).await;
            }
            shell.draw_with(&mut app, job.as_ref(), 10000.0)?;
            if job.as_ref().is_some_and(Job::finished) {
                assert_eq!(job.take().unwrap().finish().0, Landing::Failed);
                app.set_status("The command failed.");
                continue;
            }
            match shell.next_input(app::tui::shell::WORKING)? {
                Some(Input::Key(key)) if app::tui::keys::forces_quit(key) => break,
                _ => {}
            }
        }
        shell.leave()
    })?;
    println!("SESSION_SURVIVED");
    Ok(())
}
```

In `tests/support/interactive_pty.py`, replace:

```python
        retained(driver)
```

with:

```python
        retained(driver)
        panicking(driver)
```

In `tests/support/interactive_pty.py`, replace:

```python

if __name__ == "__main__":
```

with:

```python

def panicking(driver):
    """A command's panic leaves the session on screen, repainted, and reported."""
    terminal = Terminal([driver, "panicking"])
    try:
        terminal.expect("synthetic command panic")
        assert b"\x1b[?1049l" not in terminal.transcript, "the panic took the session's screen away"
        # Nothing resized, so only the shell itself can have asked for this.
        terminal.expect("\x1b[2J")
        ui(terminal, "The command failed.")
        terminal.send("\x11")
        terminal.expect("\x1b[?1049l")
        terminal.expect("SESSION_SURVIVED")
        terminal.finish()
    finally:
        terminal.close()


if __name__ == "__main__":
```

- [ ] **Step 2: Run it**

Run:

```sh
RUSTUP_TOOLCHAIN=1.95.0 python3 tests/support/interactive_pty.py --scenario prompts
```

Expected: FAIL with `AssertionError: the panic took the session's screen away`.

- [ ] **Step 3: Add the toolkit**

In `Cargo.toml`, replace:

```toml
anyhow = "1"
```

with:

```toml
anyhow = "1"
# The shell's terminal session, its panic hook, and the waits for a key or a
# whole paste. One commit, written out: moving it is a change like any other.
avandar-tui-kit = { git = "https://github.com/AvandarLabs/avandar-tui-kit", rev = "0000000000000000000000000000000000000000", features = ["term"] }
```

Run:

```sh
TOOLKIT_REV="$(git ls-remote https://github.com/AvandarLabs/avandar-tui-kit refs/heads/main | cut -f1)"
TOOLKIT_REV="$TOOLKIT_REV" perl -pi -e 's/(avandar-tui-kit", rev = ")[0-9a-f]{40}/$1$ENV{TOOLKIT_REV}/' Cargo.toml
cargo check
git diff Cargo.toml Cargo.lock
```

Expected: `Cargo.toml` names a full commit, and `Cargo.lock` gains
`avandar-tui-kit`, `avandar-tui-term` and what they bring. No other package
changes. `cargo check` writes the lockfile here, because `cargo update` also
picks another `windows-sys` for packages that have nothing to do with this.

- [ ] **Step 4: Turn the reader's input into the app's**

In `src/prompt/host.rs`, replace:

```rust
use anyhow::Result;
```

with:

```rust
use anyhow::Result;
use avandar_tui_kit::term::input::KeyOrPaste;
```

In `src/prompt/host.rs`, replace:

```rust
    Pasted(String),
```

with:

```rust
    Pasted(String),
}

impl Input {
    /// What the terminal reader brought, in this tool's own words. `None` is a
    /// kind of input nothing here has a use for.
    #[must_use]
    pub fn from_key_or_paste(input: KeyOrPaste) -> Option<Self> {
        match input {
            KeyOrPaste::Key(key) => Some(Self::Key(key)),
            KeyOrPaste::Paste(text) => Some(Self::Pasted(text)),
            _ => None,
        }
    }
```

- [ ] **Step 5: Hold the toolkit's guard**

`TICK`, `WORKING`, `draw`, `next_motion` and the text of the two waits stay as
they are. `suspend`, `open_screen`, `take_screen`, `release_screen` and the
app's own `install_panic_hook` go away.

In `src/tui/shell.rs`, replace:

```rust
//! The alternate screen, and stepping out of it.
//!
//! This is the only file in `tui/` that touches a terminal, and it holds no
//! decision worth asserting.
```

with:

```rust
//! The alternate screen, and the keyboard that goes with it.
//!
//! This is the only file in `tui/` that touches a terminal, and it holds no
//! decision worth asserting. Taking the terminal, giving it back, and the
//! panic hook are `avandar_tui_kit::term`; what is here is this shell's choice
//! of screen and its words for what was typed.
```

In `src/tui/shell.rs`, replace:

```rust
//!
//! [`Shell::suspend`] is what lets the shell keep every existing command
//! without rewriting one: the full screen steps aside, the handler asks its
//! questions and prints its receipt exactly as it does from the command line,
//! and the menu comes back afterwards. Panels replace those one at a time
//! later; nothing has to wait for them.

use anyhow::{Context, Result};
use crossterm::{cursor, execute, terminal};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use std::io::{Stderr, stderr};
use std::sync::Once;
```

with:

```rust

use anyhow::{Context, Result};
use avandar_tui_kit::term::{
    guard::{TerminalGuard, TerminalSettings},
    input::InputReader,
    panic::{install_panic_hook, take_background_panics},
    screen::ScreenChoice,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Position, Rect};
use std::io::{Stderr, stderr};
```

In `src/tui/shell.rs`, replace:

```rust
pub struct Shell {
    screen: Screen,
    showing: bool,
```

with:

```rust
///
/// Dropping it gives the terminal back, because the guard does.
pub struct Shell {
    screen: Screen,
    guard: TerminalGuard,
    input: InputReader,
```

In `src/tui/shell.rs`, replace:

```rust
    /// Takes the screen, installing the panic hook exactly once.
    pub fn enter() -> Result<Self> {
        install_panic_hook();
        take_screen()?;
        Ok(Self {
            screen: open_screen()?,
            showing: true,
```

with:

```rust
    /// Takes the screen, installing the panic hook first.
    pub fn enter() -> Result<Self> {
        install_panic_hook();
        let guard = TerminalGuard::enter(ScreenChoice::Stderr, &TerminalSettings::full_screen())
            .context("opening the full-screen menu")?;
        let screen = Terminal::new(CrosstermBackend::new(stderr()))
            .context("opening the full-screen menu")?;
        Ok(Self {
            screen,
            guard,
            input: InputReader::new(),
```

In `src/tui/shell.rs`, replace:

```rust
    ) -> Result<usize> {
```

with:

```rust
    ) -> Result<usize> {
        self.repaint_after_panics()?;
```

In `src/tui/shell.rs`, replace:

```rust
        Ok(super::draw::viewport(frame.area, app, at))
```

with:

```rust
        Ok(super::draw::viewport(frame.area, app, at))
    }

    /// Draws everything again once a command's panic has written into the frame.
    ///
    /// A command runs on its own thread, so its panic does not end the session:
    /// the message lands on the screen, and the command is reported as failed
    /// like any other. Resizing to the size it already has repaints every cell
    /// without asking the terminal where the cursor is, which would take the
    /// next key.
    fn repaint_after_panics(&mut self) -> Result<()> {
        if take_background_panics().is_empty() {
            return Ok(());
        }
        let size = self.screen.size().context("measuring the screen")?;
        self.screen
            .resize(Rect::from((Position::ORIGIN, size)))
            .context("repainting the menu")
```

In `src/tui/shell.rs`, replace:

```rust
        if !crossterm::event::poll(wait).context("waiting for a keystroke")? {
            return Ok(None);
        }
        match crossterm::event::read().context("reading a keystroke")? {
            crossterm::event::Event::Key(key) => Ok(Some(Input::Key(key))),
            crossterm::event::Event::Paste(text) => Ok(Some(Input::Pasted(text))),
            _ => Ok(None),
        }
```

with:

```rust
        let typed = self
            .input
            .next_input(wait)
            .context("waiting for a keystroke")?;
        Ok(typed.and_then(Input::from_key_or_paste))
```

In `src/tui/shell.rs`, replace:

```rust
        let mut should_quit = false;
        while crossterm::event::poll(Duration::ZERO).context("checking pending input")? {
            if let crossterm::event::Event::Key(key) =
                crossterm::event::read().context("clearing pending input")?
            {
                should_quit |= super::keys::forces_quit(key);
            }
        }
        Ok(should_quit)
    }

    /// Gives the terminal back.
    ///
    /// Nothing steps aside any more: every command runs in the panel where the
    /// menu was. This is how the shell ends, and [`Self::leave`] is its only
    /// caller.
    fn suspend(&mut self) -> Result<()> {
        if self.showing {
            self.showing = false;
            release_screen()?;
        }
        Ok(())
```

with:

```rust
        self.input
            .discard_pending(|key| super::keys::forces_quit(*key))
            .context("clearing pending input")
```

In `src/tui/shell.rs`, replace:

```rust
    pub fn leave(&mut self) -> Result<()> {
        self.suspend()
    }
}

impl Drop for Shell {
    fn drop(&mut self) {
        let _ = self.leave();
    }
}

/// A terminal over stderr, with nothing drawn on it yet.
fn open_screen() -> Result<Screen> {
    Terminal::new(CrosstermBackend::new(stderr())).context("opening the full-screen menu")
}

/// Raw mode and the alternate screen, on stderr.
fn take_screen() -> Result<()> {
    terminal::enable_raw_mode().context("enabling keyboard input")?;
    execute!(
        stderr(),
        terminal::EnterAlternateScreen,
        crossterm::event::EnableBracketedPaste,
        cursor::Hide
    )
    .context("opening the full-screen menu")
}

/// The inverse, in the order that leaves a usable shell behind: raw mode first,
/// because it has the wider effect.
fn release_screen() -> Result<()> {
    let raw = terminal::disable_raw_mode();
    let screen = execute!(
        stderr(),
        crossterm::event::DisableBracketedPaste,
        terminal::LeaveAlternateScreen,
        cursor::Show
    );
    raw.context("restoring terminal input")?;
    screen.context("restoring the terminal")
}

/// Restores the terminal before a panic prints, so a crash does not leave
/// somebody typing blind into a raw-mode shell.
///
/// Installed once for the process: `ratatui::init` wraps the hook on every
/// call, and this session enters and leaves the full screen once per command.
fn install_panic_hook() {
    static INSTALLED: Once = Once::new();
    INSTALLED.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let _ = release_screen();
            previous(info);
        }));
    });
}
```

with:

```rust
    ///
    /// Nothing steps aside: every command runs in the panel where the menu was,
    /// so this is only how the shell ends. A failure is worth reporting, which
    /// dropping the shell could not do.
    pub fn leave(&mut self) -> Result<()> {
        self.guard.restore().context("restoring the terminal")
    }
}
```

- [ ] **Step 6: Run the journeys and the tests**

Run:

```sh
RUSTUP_TOOLCHAIN=1.95.0 python3 tests/support/interactive_pty.py --scenario all
cargo test --locked
```

Expected: PASS. `PTY checks passed`, and 1,454 tests.

- [ ] **Step 7: Check that no full-screen view starts inside the shell**

Run:

```sh
grep -rn "ratatui::init()" src
cargo test --locked --test tui_shell the_dashboard
```

Expected: three calls, in `src/commands/dash.rs`, `src/listing/mod.rs` and
`src/summary.rs`, and three tests pass. One of them,
`the_dashboard_opens_in_the_panel_rather_than_taking_the_screen`, is what keeps
`dash` out. Then read the two other files: each asks `host::hosted()` before it
calls `ratatui::init`, and returns through the host when it is.

- [ ] **Step 8: Commit**

```sh
git add Cargo.toml Cargo.lock src/prompt/host.rs src/tui/shell.rs tests/support/prompt_driver.rs tests/support/interactive_pty.py
git commit -m "feat: keep the shell on screen when a command panics"
```

### Task 4: Prompts outside the shell use the same guard

Nothing changes for a person, so the journey comes first and passes on both
sides of the change.

**Files:**

- Change: `tests/support/interactive_pty.py`, `src/prompt/terminal.rs`,
  `src/prompt/text.rs`, `src/prompt/flow/runner.rs`

- [ ] **Step 1: Cover a pasted answer**

In `tests/support/interactive_pty.py`, replace:

```python
            terminal.send("40 minutes ago.\r")
```

with:

```python
            # A paste is one answer: the line break inside it submits nothing.
            terminal.send("\x1b[200~40 minutes\r ago\x1b[201~.\r")
```

- [ ] **Step 2: Run it on the old guard**

Run:

```sh
RUSTUP_TOOLCHAIN=1.95.0 python3 tests/support/interactive_pty.py --scenario prompts
```

Expected: PASS, `PTY checks passed`.

- [ ] **Step 3: Replace the guard and the two waits**

The text prompt's own copy of the key handling goes away: `typing` and `paste`
already hold the same rules for a prompt inside the shell.

In `src/prompt/terminal.rs`, replace:

```rust
//! Scoped terminal ownership shared by selection and text input.
use anyhow::{Context, Result};
use crossterm::event::{DisableBracketedPaste, EnableBracketedPaste};
use crossterm::{cursor, execute, terminal};

/// Restores raw mode and cursor on normal and error returns.
pub struct TerminalGuard {
    active: bool,
```

with:

```rust
//! The terminal for one prompt outside the shell: raw keys and whole pastes, on
//! the lines the terminal is already using.
use super::host::Input;
use anyhow::{Context, Result};
use avandar_tui_kit::term::{
    guard::{self, TerminalSettings},
    input::InputReader,
    screen::ScreenChoice,
};
use core::time::Duration;

/// How long one wait lasts before it starts again.
///
/// A prompt has no clock of its own to keep, so nothing depends on this: it
/// only has to be long enough that nobody sees the redraw.
const UNHURRIED: Duration = Duration::from_secs(60 * 60);

/// Holds raw mode for one prompt, and gives it back on normal and error returns.
pub struct TerminalGuard {
    session: guard::TerminalGuard,
    input: InputReader,
```

In `src/prompt/terminal.rs`, replace:

```rust
        terminal::enable_raw_mode().context("enabling keyboard input")?;
        let guard = Self { active: true };
        execute!(std::io::stderr(), EnableBracketedPaste).context("enabling pasted input")?;
        Ok(guard)
```

with:

```rust
        let session =
            guard::TerminalGuard::enter(ScreenChoice::Stderr, &TerminalSettings::inline_prompt())
                .context("enabling keyboard input")?;
        Ok(Self {
            session,
            input: InputReader::new(),
        })
    }

    /// Waits for a key or a whole paste. `None` says to draw again, which is
    /// what a resize asks for.
    pub fn next_input(&mut self) -> Result<Option<Input>> {
        let typed = self
            .input
            .next_input(UNHURRIED)
            .context("reading an answer")?;
        Ok(typed.and_then(Input::from_key_or_paste))
```

In `src/prompt/terminal.rs`, replace:

```rust
        if self.active {
            self.active = false;
            let shown = execute!(std::io::stderr(), cursor::Show, DisableBracketedPaste);
            let restored = terminal::disable_raw_mode();
            shown.context("restoring cursor")?;
            restored.context("restoring terminal input")?;
        }
        Ok(())
    }
}
impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}
```

with:

```rust
        self.session.restore().context("restoring terminal input")
    }
}
```

In `src/prompt/text.rs`, replace:

```rust
use super::{Cancelled, Question, terminal::TerminalGuard};
```

with:

```rust
use super::{Cancelled, Question, host::Input, terminal::TerminalGuard};
```

In `src/prompt/text.rs`, replace:

```rust
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
```

with:

```rust
    event::{KeyCode, KeyEventKind, KeyModifiers},
```

In `src/prompt/text.rs`, replace:

```rust
    let result = collect(question, theme, secret);
```

with:

```rust
    let result = collect(question, &mut guard, theme, secret);
```

In `src/prompt/text.rs`, replace:

```rust
fn collect(question: &Question<'_>, theme: Theme, secret: bool) -> Result<String> {
```

with:

```rust
fn collect(
    question: &Question<'_>,
    guard: &mut TerminalGuard,
    theme: Theme,
    secret: bool,
) -> Result<String> {
```

In `src/prompt/text.rs`, replace:

```rust
        match event::read().context("reading text")? {
            Event::Paste(text) => {
                typed.extend(text.chars().filter(|character| !character.is_control()));
            }
            Event::Key(key) if key.kind == KeyEventKind::Press => {
                if key.modifiers.contains(KeyModifiers::CONTROL) {
                    match key.code {
                        KeyCode::Char('c' | 'd') => return Err(Cancelled.into()),
                        KeyCode::Char('u') => typed.clear(),
                        _ => {}
                    }
                } else {
                    match key.code {
                        KeyCode::Enter => return Ok(typed),
                        KeyCode::Esc => return Err(Cancelled.into()),
                        KeyCode::Backspace => {
                            typed.pop();
                        }
                        KeyCode::Char(character) => typed.push(character),
                        _ => {}
                    }
                }
            }
            _ => {}
```

with:

```rust
        match guard.next_input()? {
            Some(Input::Pasted(text)) => paste(&mut typed, &text),
            Some(Input::Key(key)) => match typing(key, &mut typed) {
                Typing::Stay => {}
                Typing::Done => return Ok(typed),
                Typing::Cancel => return Err(Cancelled.into()),
            },
            None => {}
```

In `src/prompt/flow/runner.rs`, replace:

```rust
    prompt::{
        self,
        host::{self, Input},
        terminal::TerminalGuard,
    },
```

with:

```rust
    prompt::{self, host, terminal::TerminalGuard},
```

In `src/prompt/flow/runner.rs`, replace:

```rust
use crossterm::{
    event::{self, Event},
    terminal,
};
```

with:

```rust
use crossterm::terminal;
```

In `src/prompt/flow/runner.rs`, replace:

```rust
    let result = collect_terminal(form, theme);
```

with:

```rust
    let result = collect_terminal(form, &mut guard, theme);
```

In `src/prompt/flow/runner.rs`, replace:

```rust
fn collect_terminal<Form: FormModel>(
    form: &mut FormState<Form>,
    theme: Theme,
```

with:

```rust
fn collect_terminal<Form: FormModel>(
    form: &mut FormState<Form>,
    guard: &mut TerminalGuard,
    theme: Theme,
```

In `src/prompt/flow/runner.rs`, replace:

```rust
        let input = match event::read()? {
            Event::Key(key) => Input::Key(key),
            Event::Paste(text) => Input::Pasted(text),
            _ => continue,
```

with:

```rust
        let Some(input) = guard.next_input()? else {
            continue;
```

- [ ] **Step 4: Run it on the new one**

Run:

```sh
RUSTUP_TOOLCHAIN=1.95.0 python3 tests/support/interactive_pty.py --scenario all
```

Expected: PASS, `PTY checks passed`. The `failure` mode in it proves that an
error on the way still gives the terminal back.

- [ ] **Step 5: Commit**

```sh
git add src/prompt/terminal.rs src/prompt/text.rs src/prompt/flow/runner.rs tests/support/interactive_pty.py
git commit -m "refactor: read answers through the shared terminal guard"
```

### Task 5: Finish

**Files:**

- Change: `README.md`, `docs/architecture.md`, `docs/decisions.md`

- [ ] **Step 1: Docs**

In `README.md`, replace:

```markdown
A Rust toolchain is the only prerequisite ([rustup.rs](https://rustup.rs)).
```

with:

```markdown
A Rust toolchain, 1.88 or newer, is the only prerequisite
([rustup.rs](https://rustup.rs)).
```

In `docs/architecture.md`, replace:

```markdown
| `tui/shell.rs` | the alternate screen, and the event loop's keyboard. |
```

with:

```markdown
| `tui/shell.rs` | which screen the shell takes, and the event loop's keyboard. Taking the terminal and giving it back is `avandar-tui-kit`'s. |
```

In `docs/architecture.md`, replace:

```markdown
| `anyhow` | One error type across the program, with a `.context(...)` chain the binary prints as the failure message. |
```

with:

```markdown
| `anyhow` | One error type across the program, with a `.context(...)` chain the binary prints as the failure message. |
| `avandar-tui-kit` (`term`) | Taking the terminal and giving it back, after a crash too, and waiting for a key or a whole paste. Pinned to one commit. |
```

In `docs/decisions.md`, replace:

```markdown
that survive restarting the application. Neither is part of this change.
```

with:

```markdown
that survive restarting the application. Neither is part of this change.

## The terminal is taken and given back by a shared toolkit

**Decision.** The shell's session, the raw mode of a prompt outside it, the
panic hook and the wait for a key or a paste come from the `term` part of
`avandar-tui-kit`, pinned to one commit. `tui/shell.rs` keeps the choice of
screen, and `prompt/terminal.rs` keeps its name and its shape.

**Why.** Two files here did the same steps by hand, in their own order and with
their own idea of what to do when one fails. Neither could be tested without a
terminal, and the toolkit's are, on every platform it supports. The declared
Rust version becomes 1.88, which is what it needs.

**Consequences.** A command that panics no longer takes the shell's screen
away. It runs on its own thread, so the session stays, draws everything again
over the message, and reports the command as failed. A panic in the shell itself
still gives the terminal back before its message prints. `h dash` and the lists
that run alone keep `ratatui::init`, whose panic hook stays for good, so none of
them may start while the shell is open.

**Revisit when.** The full-screen views that run alone need a session of their
own.
```

- [ ] **Step 2: Checks**

Run:

```sh
export RUSTUP_TOOLCHAIN=1.95.0
just check
cargo test --locked
python3 tests/support/interactive_pty.py --scenario all
cargo +1.88.0 check --locked --all-targets
grep -rn "enable_raw_mode\|EnterAlternateScreen\|EnableBracketedPaste\|set_hook" src
```

Expected: everything passes, the journeys end in `PTY checks passed`, and the
last command prints nothing. Fix what they report, then run all of them again.
`just check` is `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
`cargo test` and the release scripts' own tests.

- [ ] **Step 3: Commit and push**

```sh
git add README.md docs/architecture.md docs/decisions.md
git commit -m "docs: record the shared terminal session"
git push -u origin HEAD
```

The app has no checks that run on a branch, so step 2 is what counts. Landing
means that `feat/toolkit` holds these commits. The app's `main` does not move
and nothing is published.
