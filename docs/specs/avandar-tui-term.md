# `avandar-tui-term` spec

Borrowing the terminal and giving it back: one guard for every mode an app
sets, a panic hook that restores before the message prints, input that arrives
whole, the terminal's background color, and the clipboard.

It follows [`architecture.md`](architecture.md) for conventions and
[`roadmap.md`](roadmap.md) for what crosses a crate boundary. Its first users
are dif (`AvandarLabs/avandar`, under `apps/difit-wrapper/`) and
huckleberry-cli (`jpsyx/huckleberry-cli`), then brain (`jpsyx/brain`). It is
built in three slices, after one that prepares the test harness:

| Slice | Needs | Delivers |
| --- | --- | --- |
| `m3-lab-files` | `m2-publish-ready` | [Labs described by files](#labs-described-by-files). No part of this crate. |
| `m3-term-guard` | `m3-lab-files`, `m4-style` | The crate: `error`, `environment`, `screen`, `keyboard`, `guard`, `panic`, the guard's mouse and app steps, and a minimal `term_lab` with its guard scenarios in layers 3 to 7 |
| `m3-term-input` | `m3-term-guard` | `input`, `colors`, `clipboard`, and the paste, drain, background and clipboard scenarios in layers 3 to 7 |
| `m3-term-labs` | `m3-term-input` | `capability_probe` moved here, `rig/probe` gone, the full matrix, the umbrella's `term` feature with its mouse glue |

**Nothing that reads or writes the terminal lands on unit tests alone.** Each
slice proves what it adds in every configuration it applies to, as listed in
[Which slice proves what](#which-slice-proves-what). The crate has
`publish = false` and stays out of the umbrella until `m3-term-labs`, which is
where its first complete capability has passed everything.

## Goals

1. **The terminal is always given back.** After a clean exit, an error or a
   panic, no mode this crate set is still on.
2. **Every step is known.** Setup is a list of recorded steps. A setup that
   fails halfway undoes what worked, and restoring never stops at the first
   failure.
3. **A background panic never takes the screen down.**
4. **Input is never lost or invented.** What the crate reads and does not use
   comes back in order.
5. **Decisions are pure.** Which steps run, which clipboard routes to try and
   how a reply parses are functions of their arguments.

## Non-goals

- An event loop, drawing, or a type that owns the app's `Terminal`.
- Handling signals. In raw mode Ctrl+C and Ctrl+Z arrive as keys. An app that
  handles `SIGTERM` calls `restore()` itself.
- Theme roles or palettes. This crate returns a color, and the app picks.
- Reading the clipboard.
- Guessing a terminal's capabilities by its name.
- Backends other than crossterm.

## Dependencies and features

| Dependency | When | Why |
| --- | --- | --- |
| `ratatui` 0.30, no default features | always | `style::Color` |
| `crossterm` 0.29 | always | Raw mode, events, mode commands |
| `ratatui-mouse` | `mouse` | `enable_mouse_reporting` and `disable_mouse_reporting` |
| `crossterm_winapi` 0.9 | Windows only | Writing UTF-8 to `CONOUT$` with no `unsafe` here. Already in crossterm's tree. |
| `rustix` 1 | Linux only | Counting queued input and rewriting unchanged line settings, with no `unsafe` here |

`mouse` is the only feature and there is no default feature. Examples and
tests also use `serde`, `serde_json`, `rustix` (Unix) and ratatui's
`crossterm` feature, all as dev-dependencies.

In the umbrella, `term` turns the crate on as `avandar_tui_kit::term`, and
`mouse` adds `avandar-tui-term?/mouse`.

## Modules

| Module | Holds | Files |
| --- | --- | --- |
| `error` | `TermError`, `StepFailure` | `error.rs` |
| `environment` | What the environment says about the terminal | `environment.rs`, `environment/tests.rs` |
| `screen` | Which output to draw on, and a writer for it | `screen.rs`, `screen/{unix,windows,whole_text,tests}.rs`. `whole_text.rs` keeps a character split across writes whole. |
| `keyboard` | Keyboard flags, paste and focus reporting | `keyboard.rs`, `keyboard/{platform,tests}.rs` |
| `guard` | Settings, steps, the guard | `guard.rs`, `guard/{settings,plan,session,operations,active,recording}.rs`, `guard/tests/`. `recording.rs` is for tests only. |
| `panic` | The hook and background panics | `panic.rs`, `panic/{response,records,tests}.rs` |
| `input` | The reader, paste bursts, draining | `input.rs`, `input/{source,reader,burst,tests}.rs` |
| `colors` | The background query and its reply | `colors.rs`, `colors/{reply,listener,tests}.rs` |
| `clipboard` | Routes, OSC 52, reports and errors, the system's tools, tmux | `clipboard.rs`, `clipboard/{routes,osc52,report,tools,tmux,tests}.rs` |

Every file stays under 400 lines and every function under 45. Items are public
through their module only: the crate root re-exports nothing, so each has one
path. Every settings struct, error enum and report is `#[non_exhaustive]`.
`docs/term.md` explains the crate in prose, begun in `m3-term-guard` and
extended by the other two slices.

**Defaults.** An app cannot write out a `#[non_exhaustive]` struct, so each
settings struct implements `Default` with the values given in its field docs,
and an app changes the fields it wants. `TerminalSettings` is the deliberate
exception: it has no `Default`, and is built from `full_screen()` or
`inline_prompt()`. Which of the two is right depends on the app, and taking the
wrong one by accident would clear someone's screen.

**What `Debug` shows.** Every public type is `Debug`, and none of them shows
typed or pasted text, a panic's message or the value of an environment
variable. Those types write their own `Debug`, with counts, lengths and names
instead, and each has a test that formats it with a marker inside and looks for
the marker. The crate adds no typed or pasted text, panic message or
environment value to errors. An app's writer or step can supply its own error
text. `Debug` can show it, `source()` exposes the cause (the first failure for
restore), and `SkipReason::Refused` retains the writer's message for a refused
keyboard push. `TermError`'s own `Display` omits the cause text. Apps must keep
private text out of errors they supply, including when a logger prints the
source chain. crossterm's own
`Event` does show a paste, so an app does not log what `next_event` returns.

## `error`

```rust
/// Why borrowing, reading or giving back the terminal failed.
#[derive(Debug)]
#[non_exhaustive]
pub enum TermError {
    /// The chosen output is not a terminal, or there is no terminal to open.
    /// An app usually treats this as "not interactive".
    NoTerminal { choice: ScreenChoice, source: Option<io::Error> },
    /// Another guard in this process has the terminal.
    AlreadyActive,
    /// A setup step failed. Every step before it was undone, in reverse.
    /// `rollback_failures` lists the ones that could not be.
    Enter { step: TerminalStep, source: io::Error, rollback_failures: Vec<StepFailure> },
    /// Some steps could not be undone. Every other step was. Never empty.
    Restore { failures: Vec<StepFailure> },
    /// Reading an event failed.
    Read { source: io::Error },
    /// Writing a query or a mode failed.
    Write { source: io::Error },
    /// This platform has no way to do it.
    Unsupported { what: &'static str },
}

/// One step that could not be undone.
#[derive(Debug)]
#[non_exhaustive]
pub struct StepFailure {
    pub step: TerminalStep,
    pub source: io::Error,
}
```

`Display` names the step in plain words. `Error::source` returns the first
inner error. `clipboard` has its own [`ClipboardError`](#clipboard).

## `environment`

```rust
/// `NO_COLOR` is present and not empty.
pub fn is_color_disabled(no_color: Option<&OsStr>) -> bool;

/// The system the app runs on, as far as terminals and clipboards differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum HostSystem { MacOs, Linux, Wsl, Windows, OtherUnix }

/// Which standard streams are terminals.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct TerminalStreams {
    pub is_stdin_terminal: bool,
    pub is_stdout_terminal: bool,
    pub is_stderr_terminal: bool,
}

/// Which display servers the environment names.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DisplayServers {
    pub has_wayland: bool,
    pub has_x11: bool,
}

/// What the environment says about the terminal. A snapshot: nothing here is
/// read again. An empty variable counts as absent. `Debug` shows the flags,
/// and for the three texts only whether they are set.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct TerminalEnvironment {
    pub host: HostSystem,
    /// `TERM`.
    pub term: Option<String>,
    /// `TERM_PROGRAM` and `TERM_PROGRAM_VERSION`. Nothing here decides by them.
    pub term_program: Option<String>,
    pub term_program_version: Option<String>,
    /// `TMUX` is set.
    pub is_tmux: bool,
    /// `SSH_CONNECTION`, `SSH_CLIENT` or `SSH_TTY` is set.
    pub is_ssh: bool,
    pub is_color_disabled: bool,
    pub displays: DisplayServers,
    pub streams: TerminalStreams,
}

impl TerminalEnvironment {
    /// Reads the process's environment and standard streams.
    pub fn detect() -> Self;

    /// The same decisions over any lookup, with every stream not a terminal.
    /// `host` is the build's own system, or `Wsl` on Linux when
    /// `WSL_DISTRO_NAME` is set.
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<OsString>) -> Self;

    /// `TERM` is `dumb`.
    pub fn is_dumb(&self) -> bool;
}
```

A test sets `host`, `displays` or `streams` on the value it got, so one
machine covers every system.

## `screen`

```rust
/// Where the app draws.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ScreenChoice {
    #[default]
    Stdout,
    /// Leaves stdout free for the app's result.
    Stderr,
    /// `/dev/tty`, or `CONOUT$` on Windows, whatever the streams point at.
    ControllingTerminal,
}

/// A writer for one screen. The guard has one, the app's ratatui backend has
/// another, and a third can write a clipboard sequence while drawing.
pub struct TerminalOutput { /* private */ }

impl TerminalOutput {
    /// Opens `choice` for writing.
    ///
    /// # Errors
    ///
    /// [`TermError::NoTerminal`] when there is no controlling terminal.
    pub fn open(choice: ScreenChoice) -> Result<Self, TermError>;

    /// Another writer for the same screen.
    ///
    /// # Errors
    ///
    /// [`TermError::NoTerminal`] when the system refuses a second handle.
    pub fn try_clone(&self) -> Result<Self, TermError>;

    pub const fn choice(&self) -> ScreenChoice;

    /// Whether what is written reaches a terminal and not a file or a pipe.
    pub fn is_terminal(&self) -> bool;
}

impl Write for TerminalOutput { /* writes go straight through */ }
```

- An app draws with `Terminal::new(CrosstermBackend::new(output))`.
- crossterm reads keys from stdin when it is a terminal and from the
  controlling terminal otherwise, so a piped stdin or stdout does not stop an
  app that draws on stderr or on the controlling terminal.
- On Windows a plain file handle to `CONOUT$` would pass UTF-8 through the
  console code page and garble it. `screen/windows.rs` converts through
  `crossterm_winapi` instead, and keeps a character split across two writes
  until the rest arrives. A write of bytes that can never be UTF-8 is an
  `InvalidData` error.
- Raw mode holds while drawing goes to `CONOUT$`:
  `m3-term-guard` [proved it](#pending-proofs).

## `keyboard`

```rust
/// Keys that share a byte become different keys, for example Esc and Alt.
pub const DEFAULT_KEYBOARD_FLAGS: KeyboardEnhancementFlags; // DISAMBIGUATE_ESCAPE_CODES

/// Pushes `flags` on the terminal's stack for the current screen.
/// `Unsupported` on Windows.
pub fn push_keyboard_flags(
    writer: &mut impl Write,
    flags: KeyboardEnhancementFlags,
) -> Result<(), TermError>;

/// Takes one entry off that stack. `Unsupported` on Windows.
pub fn pop_keyboard_flags(writer: &mut impl Write) -> Result<(), TermError>;

/// Asks for pastes as one event. `Unsupported` on Windows, where
/// [`InputReader`] joins a paste from its keys.
pub fn enable_paste_reporting(writer: &mut impl Write) -> Result<(), TermError>;
pub fn disable_paste_reporting(writer: &mut impl Write) -> Result<(), TermError>;

/// Asks for focus events. Writes nothing on Windows, where the console always
/// reports them.
pub fn enable_focus_reporting(writer: &mut impl Write) -> Result<(), TermError>;
pub fn disable_focus_reporting(writer: &mut impl Write) -> Result<(), TermError>;
```

Each function has an `# Errors` section naming `Write` and, where it applies,
`Unsupported`. Each flushes. The guard uses them, and so does an app that owns
its own modes. The functions that report `Unsupported` write nothing first:
crossterm's own paste command would write its sequence on Windows.

## `guard`

```rust
/// One thing the guard changes, in the order it changes them.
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
    /// The app's own, from [`TerminalSettings::with_app_step`].
    App,
}

/// One half of an app's own step. It writes to the guard's writer.
pub type AppStepFunction = fn(&mut dyn Write) -> io::Result<()>;

/// Which steps a guard takes. Built from one of the two presets.
#[derive(Debug, Clone, Copy)]
pub struct TerminalSettings { /* private */ }

impl TerminalSettings {
    /// Raw mode, the alternate screen, a hidden cursor and whole pastes.
    pub const fn full_screen() -> Self;

    /// Raw mode and whole pastes, on the lines the shell is already using.
    pub const fn inline_prompt() -> Self;

    /// Adds `step`. [`TerminalStep::App`] needs `with_app_step` instead, and
    /// does nothing here.
    #[must_use]
    pub const fn with_step(self, step: TerminalStep) -> Self;

    #[must_use]
    pub const fn without_step(self, step: TerminalStep) -> Self;

    /// Adds [`TerminalStep::KeyboardFlags`] with these flags. `with_step`
    /// alone uses [`DEFAULT_KEYBOARD_FLAGS`].
    #[must_use]
    pub const fn with_keyboard_flags(self, flags: KeyboardEnhancementFlags) -> Self;

    /// Adds [`TerminalStep::App`]: a mode this crate does not have, or one the
    /// app sets its own way. It is taken last and undone first. `leave` must
    /// be safe to run twice, and after an `enter` that did not finish. A
    /// second call replaces the first.
    #[must_use]
    pub const fn with_app_step(self, enter: AppStepFunction, leave: AppStepFunction) -> Self;

    pub const fn has_step(&self, step: TerminalStep) -> bool;
}

/// Why a step the app asked for was not taken.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SkipReason {
    /// This platform has no such mode.
    Unsupported,
    /// The platform always behaves this way.
    AlwaysOn,
    /// The keyboard flags could not be pushed. Never fatal.
    Refused { message: String },
}

/// A step that was asked for and skipped.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SkippedStep {
    pub step: TerminalStep,
    pub reason: SkipReason,
}

/// What a guard is holding.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct GuardReport {
    /// Steps in force now, in the order they were taken.
    pub active_steps: Vec<TerminalStep>,
    pub skipped_steps: Vec<SkippedStep>,
}

/// Holds the terminal, and gives it back on `restore`, on drop, and from the
/// panic hook. `Send`, so an app may hold it on any thread.
#[must_use = "dropping the guard gives the terminal back"]
pub struct TerminalGuard { /* private */ }

impl TerminalGuard {
    /// Opens `choice` and takes every step in `settings`. The calling thread
    /// becomes the one whose panic restores the terminal.
    ///
    /// # Errors
    ///
    /// - [`TermError::NoTerminal`] when `choice` is not a terminal.
    /// - [`TermError::AlreadyActive`] while another guard is held (entered or resumed, and not restored since).
    /// - [`TermError::Enter`] when a step fails.
    pub fn enter(choice: ScreenChoice, settings: &TerminalSettings) -> Result<Self, TermError>;

    /// The same over a writer the app made. It is not checked for being a
    /// terminal.
    pub fn enter_with(
        writer: impl Write + Send + 'static,
        settings: &TerminalSettings,
    ) -> Result<Self, TermError>;

    /// A guard that holds nothing and never will, for an app's own tests.
    pub const fn inactive() -> Self;

    /// Undoes every step in reverse. Every step is tried. Calling it again
    /// tries only what failed, and does nothing when nothing did.
    ///
    /// # Errors
    ///
    /// [`TermError::Restore`] with every step that could not be undone.
    pub fn restore(&mut self) -> Result<(), TermError>;

    /// Takes the same steps again after `restore`, or after the panic hook
    /// restored for a panic the app caught. Does nothing while they are in
    /// force. The calling thread becomes the owner, as in `enter`.
    ///
    /// # Errors
    ///
    /// The same as [`TerminalGuard::enter`].
    pub fn resume(&mut self) -> Result<(), TermError>;

    /// Turns [`TerminalStep::Paste`] on or off while the guard is held, and
    /// remembers it for `resume`. The guard undoes it like any other step.
    ///
    /// # Errors
    ///
    /// [`TermError::Write`]. Turning it on counts as in force even then, so
    /// that `restore` still turns it off.
    pub fn set_paste_enabled(&mut self, is_enabled: bool) -> Result<(), TermError>;

    /// Whether any step is in force.
    pub fn is_active(&self) -> bool;

    pub fn report(&self) -> GuardReport;
}

impl Drop for TerminalGuard { /* restores, and ignores failures */ }
```

### Order

| # | Step | Taken | Undone |
| --- | --- | --- | --- |
| 1 | Raw mode | first | last |
| 2 | Alternate screen | `CSI ?1049h` | `CSI ?1049l` |
| 3 | Hidden cursor | `CSI ?25l` | `CSI ?25h`, always, asked for or not |
| 4 | Paste | mode 2004 | mode 2004 off |
| 5 | Focus | mode 1004 | mode 1004 off |
| 6 | Keyboard flags | pushed | popped |
| 7 | Mouse | `enable_mouse_reporting` | `disable_mouse_reporting` |
| 8 | App | the app's `enter`, last | the app's `leave`, first |

- **Undoing is the exact reverse of this table**, whenever a step was taken.
  Two steps depend on it. On Windows
  crossterm saves the console mode when mouse capture starts and puts it back
  when it stops: with raw mode already on, that saved mode is a raw one, so
  raw mode must be turned off after it. And keyboard flags have a separate
  stack per screen, so they are popped before the alternate screen is left.
- **The cursor is always shown**, because ratatui hides it while drawing.
- **A step counts as in force from before it writes**, so a write that failed
  halfway is still undone. The exceptions are the keyboard flags, where an
  extra pop would take an entry that belongs to someone else, and the mouse on
  Windows, where turning it off without turning it on is an error.
- **The guard counts a keyboard push or pop when the writer accepts the whole
  sequence.** It still tries to flush. A failure confined to that flush leaves
  one pop due for an accepted push and no retry due for an accepted pop, because
  otherwise a buffered writer could leave a setting behind or pop someone else's
  entry. A later operation can report its own error, but the flush failure may
  never surface. `report()` can list flags still in the writer's buffer. The
  public push and pop functions still report flush errors. A refused push gets
  no pop. A failed pop write is retried only on its original screen.
- **A failed restore leaves its steps in force.** Another `restore`, or the
  drop, tries them again. `resume` does not take a step twice. The exception is
  the keyboard flags: once the alternate screen was left, a failed pop is
  reported and not tried again, because it would take an entry from the main
  screen's stack. On Windows, raw mode is undone again whenever the mouse is
  turned off or the app's `leave` runs after raw mode was undone, because
  either may write back a console mode saved while raw.

### Rules

| # | Rule |
| --- | --- |
| G1 | One guard is active in a process. A restored guard does not count, so a prompt may enter its own while a session is restored. |
| G2 | A step fails: it is undone itself if it may have written something, then the earlier ones in reverse. The first error is returned with what could not be undone. |
| G3 | The guard never reads input and never asks where the cursor is. |
| G4 | A step the platform lacks is skipped and listed: `KeyboardFlags` and `Paste` on Windows as `Unsupported`, `Focus` there as `AlwaysOn`. |
| G5 | Inline settings never write mode 1049 and never move the cursor. |
| G6 | An app that ends with `std::process::exit` calls `restore()` first, because nothing is dropped. |
| G7 | `set_paste_enabled(true)` writes mode 2004 at once and adds the step to `report()`. While the guard is restored it writes nothing, and `resume` takes the step. Asking for what is already so writes nothing. A guard with no other step, entered or resumed and not restored since, counts as held: pastes turn on at once, and `restore` shows the cursor. On Windows it lists the step as skipped. |

### The app's own step

For an app that keeps its own mouse setup, for example crossterm's capture
without motion reports:

```rust
// `ExecutableCommand` is crossterm's trait. Its `execute!` macro does not
// take a `dyn Write`.
fn enter_mouse(writer: &mut dyn Write) -> io::Result<()> {
    writer.execute(EnableMouseCapture)?;
    writer.write_all(b"\x1b[?1002l\x1b[?1003l")?;
    writer.flush()
}

fn leave_mouse(writer: &mut dyn Write) -> io::Result<()> {
    writer.execute(DisableMouseCapture).map(|_| ())
}

let settings = TerminalSettings::full_screen().with_app_step(enter_mouse, leave_mouse);
```

This shows the shape and does not recommend the sequence: the last two resets
switch all mouse reporting off in the measured terminals (rule M4 in
[`ratatui-mouse`](../archive/ratatui-mouse.md)). An app uses its own mouse step
or `TerminalStep::Mouse`, never both.

| # | Rule |
| --- | --- |
| A1 | The guard calls `enter` last. On restore or rollback it calls `leave` before undoing the other steps. On a retry, some or all of those steps may already be undone, so `leave` must not need them. |
| A2 | When `enter` fails, `leave` runs, then every other step is undone. The error is `TermError::Enter` with `TerminalStep::App`. |
| A3 | When `leave` fails, the other steps are still undone. The failure is in `TermError::Restore`, and the next `restore` or the drop runs `leave` again. This, and a panic inside `leave`, are the two ways it runs twice. |
| A4 | After a panic on the owning thread, the hook runs `leave` first, before the previous hook. There it must not panic, because Rust ends the process for a panic inside a hook, and must not wait for a lock the app may hold. |
| A5 | `restore` and `resume` around a child program run `leave` and `enter` again. |
| A6 | They are plain functions with no captured values, so nothing of the app's can be locked, borrowed or half changed when `leave` runs in a panic. |

**Around a child program:** `restore()`, run it, `resume()`, then
`terminal.resize(area)` with the current size. `Terminal::clear` asks the
terminal for the cursor position, which can take the app's next key or time
out. `resize` repaints everything without asking, for a full-screen or fixed
viewport. ratatui's inline viewport always asks, so an app that uses one draws
its prompt again from scratch instead.

## `panic`

Rust runs the panic hook on the thread that panicked, before `catch_unwind` or
a `JoinHandle` turns the panic into a value. A hook that always restored would
tear down a live screen for a background panic the app is about to handle, and
`avandar-tui-tasks` turns every worker's panic into such a value. So the hook
looks at **which thread** panicked.

```rust
/// Installs the hook. Later calls do nothing. Call it after the app's own
/// hooks and before the first [`TerminalGuard::enter`]: it then restores,
/// and the app's hooks log and print on a normal screen.
pub fn install_panic_hook();

/// Makes the calling thread the one whose panic restores the terminal.
/// Returns whether a guard is active. For an app that enters the guard on
/// one thread and runs its interface on another.
pub fn claim_terminal_for_current_thread() -> bool;

/// A panic on a thread that did not own the terminal while a guard was active.
/// `Debug` gives the message's length only, because a panic may quote anything.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct BackgroundPanic {
    pub thread_name: Option<String>,
    /// `file:line:column`.
    pub location: Option<String>,
    /// The panic's text, when it had any. At most 4,096 bytes are kept.
    pub message: Option<String>,
}

/// The thread and the place, on one line, without the message.
impl Display for BackgroundPanic { /* ... */ }

/// The most panics kept until they are taken. Later ones are chained but not
/// kept.
pub const MAX_BACKGROUND_PANICS: usize = 16;

/// Takes the background panics so far, in the order they were queued. When it
/// is not empty the frame has foreign text in it: repaint with
/// `terminal.resize(area)`.
/// Works after the guard is gone too.
pub fn take_background_panics() -> Vec<BackgroundPanic>;
```

### What the hook does

The guard records its thread in `enter` and in `resume`.

| Guard | Panicking thread | The hook |
| --- | --- | --- |
| active | the owner | Restores, then calls the previous hook. The message lands on the normal screen. |
| active | any other | Calls the previous hook, then keeps a `BackgroundPanic`. Writes nothing to the terminal itself. |
| none active | any | Calls the previous hook. |

The previous hook runs exactly once in every row.

- **The notice comes after the text.** Ownership is decided at the moment of the
  panic. On a background thread, call the previous hook once without a crate
  lock and queue the notice after it returns, even if the guard was restored
  meanwhile. An earlier notice could trigger the only repaint before the hook
  finished printing. A slow hook delays its own notice; a hook that never
  returns leaves none. `take_background_panics()` returns records in queue
  order; concurrent hooks can return and enqueue in different orders. Keep at
  most 16 records and always chain the hook. An owner panic still restores
  before chaining. With no guard, only the previous hook runs.

- **A background panic's message.** The previous hook runs at once, so with
  Rust's default hook the text goes to stderr and, when that is the terminal
  being drawn on, into the frame. The app sees it on its next pass through
  `take_background_panics`, repaints everything, and shows the failure its own
  way. The text can therefore be on screen for as long as the app waits for
  input, so an app with background work keeps that wait short. This is chosen
  over holding the message back: what a hook receives cannot be stored and
  passed on later, so holding would hide the panic from the app's own logging
  hook, and lose it altogether if the app then hung or was killed.
- **The interface's thread panics while another thread holds the guard.** The
  hook sees a background panic. If the holder waits for that thread, it drops
  the guard, which restores, and can then print what `take_background_panics()`
  gives, messages included, on the normal screen. With `panic = "abort"` nothing is dropped and the
  terminal stays borrowed. So the interface's thread calls
  `claim_terminal_for_current_thread()` first, or better, enters the guard
  itself. A claim takes effect until another claim, `enter` or `resume`.
- **A panic the app catches on the owning thread** has already given the
  terminal back. `is_active()` is false, and `resume()` takes it again.
- **A panic while the guard is working**, for example in the app's writer: the
  hook cannot get the guard's lock, does not wait for it, and calls the
  previous hook. The drop that follows restores.
- **`ratatui::init` installs its own hook**, which restores for every thread
  and stays for good. A process that uses this guard does not also call it.

### Async runtimes

A thread owns the terminal, not a task.

- **The interface as the future given to `block_on`:** the runtime polls it on
  the calling thread for its whole life, on a multi-thread runtime too. Tasks
  started with `spawn` run on other threads, so their panics are background
  panics. Nothing special is needed. huckleberry-cli works this way: `main`
  builds a multi-thread runtime and calls `block_on` on the main thread, the
  session loop is awaited from there, and only its commands, readings and
  version check are spawned.
- **A current-thread runtime** runs spawned tasks on the interface's thread, so
  their panics restore. The app checks `is_active()` when it collects a failed
  task, and calls `resume()` if it goes on.
- **An interface that is itself spawned** on a multi-thread runtime may change
  threads at every `await`. This is not recommended. If an app must, it claims
  the terminal at the top of every pass, after the last `await`. Another
  task's panic on that worker between two passes can still restore early, and
  the app repairs it with `resume()`.

### How it is held together

`guard/active.rs` has two process-wide values. The active session is behind
one lock, which the hook only tries. The owning thread and the kept panics are
behind a second one, under which no terminal write and no app code ever runs,
so a background thread can always tell whose terminal it is. Whichever of the
hook and the drop comes first takes the steps, and the other finds none left,
so keyboard flags are never popped twice.

## `input`

```rust
/// Where events come from. Tests give a scripted one.
pub trait EventSource {
    /// Whether an event is ready within `wait`.
    fn poll(&mut self, wait: Duration) -> io::Result<bool>;
    /// The next event. Called only after `poll` said yes.
    fn read(&mut self) -> io::Result<Event>;
    /// The clock the reader's waits use.
    fn now(&self) -> Instant { Instant::now() }
}

/// crossterm's events.
#[derive(Debug, Clone, Copy, Default)]
pub struct CrosstermEvents;

impl EventSource for CrosstermEvents { /* ... */ }

// On Linux, crossterm 0.29 reads 1,024 bytes for one wakeup and leaves the
// rest unread until more input comes. `CrosstermEvents` wakes it: after a zero
// poll found nothing, if input is queued on the terminal crossterm reads and
// that terminal is raw and in the foreground, it writes the line settings back
// unchanged and polls once more. A queue that does not shrink is an error.
// Code that calls crossterm directly keeps the limit.
// Open (ATK-91): crossterm waits for the rest of an incomplete character or
// escape sequence, past any wait given here, so this does not land yet.

/// How keys that arrive faster than typing become a paste.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PasteBurstSettings {
    /// The fewest characters that count as a paste. 8.
    pub min_characters: usize,
    /// How long a long paste may pause. 10 ms.
    pub max_gap: Duration,
    /// Where one paste is cut and the next begins. 1,000,000.
    pub max_characters: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct InputSettings {
    /// `Some` on Windows and `None` elsewhere. Set it to `None` in an app
    /// that wants no pastes.
    pub paste_burst: Option<PasteBurstSettings>,
}

impl Default for InputSettings { /* ... */ }
impl Default for PasteBurstSettings { /* ... */ }

/// What a person typed or pasted. `Debug` names a key that is not a character
/// and its modifiers, says "a character" for the others, and gives a paste's
/// length.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum KeyOrPaste {
    /// A press or a repeat, never a release.
    Key(KeyEvent),
    /// Line breaks are `\n` on every platform.
    Paste(String),
}

/// `Debug` says how many events are held, and not which.
pub struct InputReader<S = CrosstermEvents> { /* private */ }

impl InputReader { pub fn new() -> Self; }
impl Default for InputReader { /* the same as `new` */ }

impl<S: EventSource> InputReader<S> {
    pub fn with_source(source: S, settings: InputSettings) -> Self;

    /// The settings, to change them while running. An app that turns pastes
    /// on later sets `paste_burst` here and calls
    /// [`TerminalGuard::set_paste_enabled`].
    pub const fn settings_mut(&mut self) -> &mut InputSettings;

    /// The next event within `wait`, or `None`. Events held back earlier come
    /// first, in order. A burst arrives as one `Event::Paste`. An awaited
    /// color reply does not arrive at all.
    pub fn next_event(&mut self, wait: Duration) -> Result<Option<Event>, TermError>;

    /// The next key or paste within `wait`. `None` for the end of the wait
    /// and at once for a resize or any other event: draw, and call again.
    pub fn next_input(&mut self, wait: Duration) -> Result<Option<KeyOrPaste>, TermError>;

    /// Throws away everything typed so far, without waiting for more, and
    /// says whether any key in it asked to quit. `is_force_quit` sees every
    /// press thrown away.
    pub fn discard_pending(
        &mut self,
        is_force_quit: impl FnMut(&KeyEvent) -> bool,
    ) -> Result<bool, TermError>;

    /// Writes the background query and waits up to `settings.wait` for the
    /// answer. Everything else read meanwhile comes back from the next
    /// calls. After a `None`, a late answer is still caught for the rest of
    /// `settings.listen_window`.
    pub fn request_background(
        &mut self,
        writer: &mut impl Write,
        settings: &BackgroundSettings,
    ) -> Result<Option<BackgroundColor>, TermError>;

    /// The color a late answer brought, once.
    pub const fn take_late_background(&mut self) -> Option<BackgroundColor>;
}
```

Every method that returns a `Result` fails with `TermError::Read`, and
`request_background` also with `Write`.

| # | Rule |
| --- | --- |
| I1 | `next_input` skips key releases and goes on waiting for what is left of `wait`. `next_event` passes them on. |
| I2 | `discard_pending` also empties what the reader held back. It does not stop at the key that asks to quit: the rest is thrown away too. |
| I3 | A single typed key is never delayed. Burst joining looks only at events that are already there. |
| I4 | A burst is a run of presses of characters, Enter or Tab, ignoring the releases between them. Shift is allowed. Ctrl and Alt together are allowed, because that is AltGr. Ctrl or Alt alone, or any other event, ends it and is kept for the next call. |
| I5 | A run becomes a paste at `min_characters`, unless every key in it is the same one, which is a held key. Only then does the reader wait up to `max_gap` for more. |
| I6 | A shorter run comes back key by key, unchanged and with its releases. |
| I7 | Inside a paste, a character that arrives only as a release counts, because the Windows console delivers characters missing from the keyboard layout that way. Ctrl+J and Ctrl+Enter count as a line break: the console turns a line feed into either. |
| I8 | `\r\n` and `\r` become `\n` in every paste, on every platform. |

An app that has its own loop calls `next_event` where it called crossterm's
`poll` and `read`. The wait it passes already takes other deadlines into
account, for example a mouse controller's `next_deadline`.

## `colors`

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BackgroundColor { pub red: u8, pub green: u8, pub blue: u8 }

impl BackgroundColor {
    /// WCAG relative luminance, 0.0 to 1.0.
    pub fn luminance(self) -> f64;
    /// Whether the luminance is below 0.179.
    pub fn is_dark(self) -> bool;
}

impl From<BackgroundColor> for ratatui::style::Color; // Color::Rgb

/// `OSC 11 ; ?`, ended with BEL.
pub const BACKGROUND_QUERY: &[u8];

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct BackgroundSettings {
    /// How long `request_background` waits. 200 ms.
    pub wait: Duration,
    /// How long after the query an answer is still recognized. 2 s.
    pub listen_window: Duration,
    /// How long keys that might start an answer are held. 50 ms.
    pub max_hold: Duration,
}

impl Default for BackgroundSettings { /* ... */ }

/// Writes the query and flushes.
pub fn write_background_query(writer: &mut impl Write) -> Result<(), TermError>;

/// Picks the answer out of an app's own event loop. [`InputReader`] has one
/// inside. `Debug` says how many events are held, and not which.
pub struct BackgroundListener { /* private */ }

impl BackgroundListener {
    /// Starts listening. `now` is when the query was written.
    pub fn new(now: Instant, settings: &BackgroundSettings) -> Self;

    /// Takes one event and returns the ones the app should handle now, in
    /// order. Usually that is the same event.
    #[must_use]
    pub fn filter_event(&mut self, event: Event, now: Instant) -> Vec<Event>;

    /// Returns events that were held too long.
    #[must_use]
    pub fn tick(&mut self, now: Instant) -> Vec<Event>;

    /// When to call `tick` next. `None` when nothing is held.
    pub fn next_deadline(&self) -> Option<Instant>;

    /// Whether an answer would still be recognized.
    pub fn is_listening(&self, now: Instant) -> bool;

    /// The color that arrived, once.
    pub const fn take_color(&mut self) -> Option<BackgroundColor>;
}
```

crossterm turns the answer into keys: Alt+`]`, or Esc and `]` when the bytes
came apart, then `11;rgb:` and three channels of one to four hex digits, then
Ctrl+G, or Alt+`\`, or Esc and `\`.

| # | Rule |
| --- | --- |
| B1 | Until `11;rgb:` is complete, held keys may be a person's. A key that does not fit, or `max_hold`, gives them all back in order. |
| B2 | Once it is complete it is an answer. It is swallowed whole, and a part that never finishes is dropped when the window ends. A malformed one is dropped and is no color. |
| B3 | Mouse, resize and focus events pass through at once and do not break a match. Releases of held keys are held with them. |
| B4 | Hex digits count in either case, with or without Shift. A channel scales to 8 bits by its own width. |
| B5 | After an answer or the window, everything passes. A new query needs a new listener. `request_background` makes one, or goes on with the one it has while an earlier answer is still due, so that both are caught. |

- With color enabled, an app asks once after `enter` and before its first
  frame. On `None` it draws with the unknown palette. A slow answer can
  still reach `take_late_background`.
- tmux 3.8 drops a query made before the attached terminal reports its
  background. A dropped query gets no late answer. To get the color after
  a dropped query, the app must explicitly ask again once the terminal is
  ready, for example after `resume`. The reader never retries on its own.
- An answer that arrives after the window, or after the app has exited, looks
  like typing. An app does not exit inside `wait`.
- tmux in control mode can answer `#000000` while it is still attaching. An
  app that asks again later gets the real color.

## `clipboard`

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Osc52Form {
    Plain,
    /// Wrapped so that tmux passes it on without reading it.
    TmuxPassthrough,
    PlainAndPassthrough,
}

/// One way to set the clipboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ClipboardRoute { Pbcopy, WlCopy, Xclip, Xsel, PowerShell, Osc52(Osc52Form) }

/// What tmux does with a clipboard sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct TmuxClipboard {
    /// `allow-passthrough` is `on` or `all`.
    pub is_passthrough_allowed: bool,
    /// `set-clipboard` is `on`. With `external` tmux ignores what an app inside sends.
    pub is_set_clipboard_on: bool,
    /// A client in control mode is attached, which is how iTerm2 shows tmux
    /// windows as its own. It gets every byte an app writes, whatever the two
    /// options say.
    pub has_control_client: bool,
}

impl TmuxClipboard {
    /// Neither option is on and no client is in control mode.
    pub const fn new() -> Self;
    pub const fn with_passthrough_allowed(self, is_allowed: bool) -> Self;
    pub const fn with_set_clipboard_on(self, is_on: bool) -> Self;
    pub const fn with_control_client(self, has_control_client: bool) -> Self;
}

impl Default for TmuxClipboard { /* the same as `new` */ }

/// Asks tmux for both options and for its clients. `None` when it does not
/// answer in `timeout`, which is not the same as a block.
pub fn probe_tmux_clipboard(timeout: Duration) -> Option<TmuxClipboard>;

/// What comes first in a local session.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ClipboardPreference {
    /// The system's own tool, inside tmux too, then OSC 52.
    #[default]
    LocalTool,
    /// Inside tmux, OSC 52 only: whoever is attached may sit at another
    /// machine. Outside tmux the same as `LocalTool`.
    TmuxRoute,
}

/// The routes to try, best first. Never empty. Over SSH, OSC 52 only,
/// whatever the preference.
///
/// # Errors
///
/// [`ClipboardError::NoRoute`] with why nothing can work.
pub fn choose_clipboard_routes(
    environment: &TerminalEnvironment,
    tmux: Option<TmuxClipboard>,
    preference: ClipboardPreference,
) -> Result<Vec<ClipboardRoute>, ClipboardError>;

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ClipboardSettings {
    /// How long one tool may take before it is ended. 2 s.
    pub command_timeout: Duration,
    /// The most text OSC 52 carries, before encoding. 74,000 bytes.
    pub max_osc52_bytes: usize,
}

impl Default for ClipboardSettings { /* ... */ }

/// Tries `routes` in order until a tool confirms the copy or an OSC 52
/// sequence has been written. `writer` is the terminal, used only by OSC 52.
/// Blocks for at most `command_timeout` per tool. Text over `max_osc52_bytes`
/// is refused for an OSC 52 route before its first byte is written.
///
/// # Errors
///
/// [`ClipboardError::AllRoutesFailed`] with every failure, in order.
pub fn copy_to_clipboard(
    text: &str,
    routes: &[ClipboardRoute],
    writer: &mut impl Write,
    settings: &ClipboardSettings,
) -> Result<ClipboardReport, ClipboardError>;

/// The bytes that set the clipboard to `text`, with no size limit.
pub fn build_osc52(text: &str, form: Osc52Form) -> Vec<u8>;

/// What is known about a copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CopyDelivery {
    /// The system's tool took the text and ended without an error.
    Confirmed,
    /// An OSC 52 sequence was written. Whether a terminal or tmux acted on it
    /// cannot be known. The most OSC 52 ever gets, over SSH or not.
    SentUnconfirmed,
}

/// How a copy went.
#[derive(Debug)]
#[non_exhaustive]
pub struct ClipboardReport {
    pub route: ClipboardRoute,
    pub delivery: CopyDelivery,
    /// Routes tried before this one.
    pub failures: Vec<RouteFailure>,
}

#[derive(Debug)]
#[non_exhaustive]
pub struct RouteFailure { pub route: ClipboardRoute, pub kind: RouteFailureKind }

#[derive(Debug)]
#[non_exhaustive]
pub enum RouteFailureKind {
    NotInstalled,
    Failed { source: io::Error },
    /// The tool ended with this code, or by a signal.
    Exit { code: Option<i32> },
    TimedOut,
    TooLarge { bytes: usize, limit: usize },
}

#[derive(Debug)]
#[non_exhaustive]
pub enum ClipboardError {
    NoRoute { reason: NoRouteReason },
    AllRoutesFailed { failures: Vec<RouteFailure> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum NoRouteReason {
    /// `TERM=dumb` and no local tool.
    DumbTerminal,
    /// tmux answered that it passes neither form on, no client is in control
    /// mode, and no local tool may be used. An app can name `set-clipboard on`
    /// as a way to allow it. The toolkit changes no setting.
    BlockedByTmux,
}
```

| Session | Routes, in order |
| --- | --- |
| Local macOS | `Pbcopy`, OSC 52 |
| Local Linux | `WlCopy` with Wayland, `Xclip` and `Xsel` with X11, OSC 52 |
| WSL | `PowerShell`, then the Linux tools, OSC 52 |
| Local Windows | `PowerShell`, OSC 52 |
| Local, inside tmux, with `TmuxRoute` | OSC 52 only |
| Over SSH, any host | OSC 52 only: a tool there would fill the wrong clipboard |

| OSC 52 form | When |
| --- | --- |
| `Plain` | Not in tmux, or only `set-clipboard` is on, or tmux allows neither and a client is in control mode |
| `TmuxPassthrough` | Only passthrough is allowed |
| `PlainAndPassthrough` | Both, or tmux did not say |
| No OSC 52 route | tmux allows neither and no client is in control mode, or `TERM=dumb` |

- **By default a local tool comes first inside tmux too**: stock tmux drops
  OSC 52. `TmuxRoute` is for an app that would rather follow whoever is
  attached. An app with another policy passes its own list of routes.
- **Unknown is not blocked.** Only an answer from tmux makes a route blocked. No
  answer means both forms are sent, and nothing is claimed.
- **Refused means nothing was written.** With no route that can work,
  `choose_clipboard_routes` fails. With text over the limit and only OSC 52
  left, `copy_to_clipboard` fails with `TooLarge`. Neither writes one byte.
- **An app says what is known**: "copied" for `Confirmed`, "sent to the
  terminal, not confirmed" for `SentUnconfirmed`.
- **Any failure moves on to the next route** and is listed. An empty `routes`
  is `AllRoutesFailed` with no failures.
- **Text is written from a helper thread**, so a tool that reads nothing cannot
  hold the app past the timeout. A tool that runs out of time is ended and
  collected. Its output streams are closed off from the start, because `xclip`
  leaves a process behind that would keep them open.
- **Windows and WSL use Windows PowerShell** (`powershell.exe`), started with a
  fixed command, no profile and no prompts. The base64 of the unchanged UTF-8
  text goes to its input, which is then closed, and the text is never part of the
  command, an argument, a variable or an error. PowerShell decodes it once and
  hands it to `Set-Clipboard` as one value, and ends with an error if that
  fails. No line break, mark or character is added or taken away. A PowerShell 7
  module path is kept from the child only. Every other tool gets UTF-8.
  An empty text is expected to fail `Set-Clipboard` on Windows PowerShell 5.1,
  so the next route is tried (not tested). If an administrator enables
  PowerShell module logging, Windows records the value given to `Set-Clipboard`.
- **A text with a NUL character fails the PowerShell route** before anything is
  started or written, because a Windows text value would end there. The next
  route is tried.
- **Base64 is a small private function**, so no crate is added for it.

## Platform split

Every difference is in the rules above: G4 for the guard, I4 to I7 for pastes,
`screen` for the controlling terminal, and the two clipboard tables. In code it
is one small `#[cfg]` module per concern: `screen/{unix,windows}.rs`,
`keyboard/platform.rs`, and one `const` table of steps per platform in
`guard/plan.rs`, which tests read for both platforms on either.

## Labs described by files

`m3-lab-files` established **one file per driver** for each lab, plus its
scenario files. New labs supply these files without changing CI's list
of commands. The drivers share the build description. Each driver decides
which scenarios it supports.

`rig/xterm/src/labs/<program>.mjs` has one default export:

```js
export default Object.freeze({
  package: 'avandar-tui-term',            // cargo package with the example
  features: ['mouse'],                    // cargo features it needs
  summary: 'Setup, teardown, input, color and clipboard',
  defaultScenario: 'all',                 // built-in group or a key of `scenarios`
  timeoutMs: 20000,                       // per condition
  scenarios: {
    'exit-clean': {
      summary: 'No mode is left on after q',
      isInAll: true,                      // run by `all`
      tmux: ['none', 'stock', 'full'],    // where it applies
      platforms: ['linux', 'macos', 'windows'],
      run: async (runtime) => { /* asserts, returns a JSON-ready object */ },
    },
  },
  ci: { scenario: 'all', tmux: ['none', 'stock', 'full'] },
  // Optional. The normalized answers to compare with, or null.
  baselineFor: ({ platform, tmux }) => null,
});
```

The program's name is the file's name. `run` gets the runtime that scenarios
get today and uses `withManagedSession`. `all` is built in and runs, in file
order, every scenario with `isInAll` that applies. Shared helpers go in
`rig/xterm/src/labs/support/`, which is not read as a lab.

| Reader | What it does with the files |
| --- | --- |
| `rig/xterm/src/lab_registry.mjs` | Reads the directory, imports each file, checks every field, returns the labs sorted by name. A bad file is an error that names the file and the field. |
| `args.mjs` | `parseHarnessArgs(argv, labs)` takes scenario names and defaults from the registry. `passthrough` still runs a program that has no file. |
| `harness.mjs` | `buildCargoExampleArgs` uses `package` and `features`. The help text lists every lab and scenario. |
| `rig/xterm/src/describe_lab.mjs` | Prints `package`, `features` and `defaultScenario` as JSON. Orca and iTerm2 use `--cargo-args` to obtain the arguments from `buildCargoExampleArgs`, one per line. |
| `rig/xterm/src/run_labs.mjs` | `run_labs.mjs [--tmux stock\|full] --log-dir <dir>` runs the `ci` entry of every lab for this platform, one after another, keeps each log and compares each baseline. It logs skipped labs and fails if no lab applies or any run fails. The registry rejects a requested tmux configuration that no CI job can run. |
| `package.json` | `test` runs `node --test --test-concurrency=1 "test/**/*.test.mjs"`, so a lab's unit tests are found too. |
| `ci.yml` | Seven calls run the suite directly on all three platforms and in stock and full tmux on Linux and macOS. No lab is named in it. |

The iTerm2 driver finds `rig/iterm2/driver/labs/<program>.py` in the same way,
each with `DEFAULT_SCENARIO` and `SCENARIOS`, a dictionary from name to
function. Its `all` exists only with `IN_ALL` and requires a mode allowed
by every named scenario in `TMUX_MODES`. The default for `mouse_lab` is
`mouse`. Orca loads `rig/orca/labs/<program>.mjs` and filters `all` by
`isInAll` and the selected tmux mode. Its `mouse_lab` uses `keyboard`
directly. Programs without a lab can use `passthrough`.

The shared harness provides these facilities for the term scenarios.

- `bridge.getScreenRows()`, the text of each visible row. The other drivers get
  the same from tmux's `capture-pane` and from Orca's command line. In iTerm2
  without tmux no rows are read, and a scenario asserts the rest.
- `bridge.holdBackgroundReply(milliseconds)`, which delays xterm.js's answer to
  the color query.
- `readMeasured(configuration)`, the entry of `rig/expected/` for the
  configuration a scenario runs in.
- `rig/checks`, an unpublished workspace member with shared test support,
  runner tests, baseline checks, documentation checks and the Windows
  `.cmd` measurement. CI runs `-p rig-checks cmd_shim`.

The first two labs are `mouse_lab` and `capability_probe`. The lab name
check excludes lab and test directories so tests can name real examples.

### Preconditions for the probe move

| Slice | Required evidence and timing |
| --- | --- |
| `m3-term-guard` | Landed with the early-exit regression (ATK-25) and registry descriptions (ATK-33). Keep the status and diagnostic checks from `m6-tasks-process` (ATK-38). |
| `m3-term-input`, before Task 1 | The rig prerequisite landed at `5f0eda3`. On a fresh branch verify the guard, ATK-68 complete color gate, separate missing-start and missing-status cases and runner suites. Tasks 1 through 13a may then proceed with the original probe still runnable. |
| Before Task 13 | Prove each iTerm2 session reads its own preferences as clipboard access changes (ATK-74). Keep frame and clipboard evidence tied to the triggering key. |
| Task 13a (ATK-32) | Trace both the missing plain drag endpoints and the misplaced full tmux drag in the VM. Document both traces, require the strict drag check with its negative tests and repair every demonstrated cause with a failing then passing test. Require 20 consecutive complete runs in each mode on one clean commit, with press, held motion and release in one step at the expected cells. |
| Before Task 14, input landing or any labs work | After the rig repairs meet the [completion bar](../tmux-color-answers.md#completion-bar) with the original probe. The full tmux VM series may also count for the drag on the same clean revision if it passes every check for both. Plain runs are separate. ATK-32 stays open until its causes are explained and repaired, due before acceptance or any first release. |
| `m3-term-labs`, before starting | Verify input landed, the proof revision is an ancestor and intervening changes preserve the evidence. Repeat affected proof after relevant changes. Keep the pinned original probe, traces, diagnostics and negative tests available through migration. |
| `m3-term-labs`, before removing `publish = false` | On Windows each guard must restore the exact console input mode it found, including a late retry and a caller already in raw mode (ATK-69). This also gates the first release. |

The proof uses one clean commit and unchanged baselines. Trace the iTerm2
batch background miss before counting runs. If it is the attach race,
require a complete background reply with a bounded wait before starting
that batch. Rig synchronization changes no app query policy. Five full
tmux Orca groups each need four distinct gated sessions at one bounded
release and evidence of four probes running at once. Require each run's
own start, report, zero status and terminal exit. Compare every report,
including all 20 consecutive serial full tmux VM runs. Require 40 positive
OSC 11 replies and, per VM clipboard form, two matched OSC 4 replies
before the write and one after.

The input owner keeps ATK-30 and ATK-72 open for diagnosis. Neither
historical explanation gates starting the series. A recurrence stops
affected work immediately. Keep the first failure and reproduce and
repair it before restarting the whole series. The roadmap retains both
issues after input. Before acceptance or any first release, whichever
comes first, require demonstrated causes, deterministic regressions that
failed before the repairs and now pass, and the full proof on the ATK-30
repair. Repeat loaded verification after a launch repair. Missing causes
at that boundary require a new decision. See [PX101 through PX104](roadmap.md#made-for-the-user-not-by-them).

Carry the regression tests and fixes through the move. Keep the measured
width catalog, the `rig/checks/src` scan and the package and feature checks
in both xterm.js and Orca.

### What becomes of `rig/probe`

In `m3-term-labs`:

| Part | Goes to |
| --- | --- |
| The probe program, its sections, JSON output, raw query reader and width samples | `crates/avandar-tui-term/examples/capability_probe/` |
| Reply parser, burst joining, OSC 52, sequences, session guard | Replaced by this crate's own parts |

The probe's options, exit key and panic key stay, and its output still matches
all 13 files in `rig/expected`. Two things that nothing read are gone:
`channels` in the record of the background color, and the records of what the
guard wrote. Its lab file changes two lines, the package and the features.
`rig/checks` reads the width samples from their new path and has their tests,
because a published crate has no `rig/` beside it. The slice updates the
sentences in `docs/architecture.md`, `docs/terminals.md`, `docs/testing.md` and
`docs/widgets.md` that name `rig/probe`.

## `term_lab`

`crates/avandar-tui-term/examples/term_lab/`, with `mouse` required. It draws
its settings and the last event, and follows the lab rules in
[`testing.md`](../testing.md): `--log <path>` writes JSON lines, and `ready`
appears only after every mode is written. In `m3-term-guard` it reads
crossterm's events itself. `m3-term-input` puts `InputReader` in that place.

| Option | Meaning | Slice |
| --- | --- | --- |
| `--profile full\|inline` | Which settings. `full` adds focus, mouse and keyboard flags. | guard |
| `--screen stdout\|stderr\|tty` | Where it draws | guard |
| `--without <step>` | Leaves one step out, repeatable | guard |
| `--app-step` | Uses the app step from [the example](#the-apps-own-step) in place of the mouse step. `--app-step=fail` makes its `enter` fail, and `--app-step=fail-leave` its first `leave`. | guard |
| `--fail-after <step>` | Its writer fails after that step | guard |
| `--ui-thread same\|other\|other-claimed` | Runs the interface on the thread that has the guard, on another, or on another that claims it | guard |
| `--supervise` | Runs itself with the other options as a child in the same terminal, waits for it, then asks the terminal for every mode, reads its line settings (echo and line mode), and logs both | guard |
| `--log-output`, `--redirect-stdout` | Logs every byte it writes. With `--supervise`, sends the child's standard output to a file and logs that. | guard |
| `--ask-background` | Asks before the first frame | input |
| `--background-wait <ms>`, `--paste-gap <ms>`, `--drain-after <n>` | How long it waits for the color, the longest gap inside a paste, and how many keys `d` waits for | input |
| `--clipboard-text lines\|accent\|letter` | What `c` copies | input |
| `--environment <name>=<value>`, `--stub-tools` | With `--supervise`: a variable for the child, and stubs in place of the system's clipboard tools | input |
| `--clipboard-preference <name>` | Which preference `c` uses | input |

`--supervise` is how a scenario learns what was left on after a panic, in Orca
and iTerm2 too, whose state cannot be read from outside. Two configurations do
not answer mode queries. On Windows the scenario reads the outer xterm.js and
the console's own mode. In tmux 3.3a it reads tmux's `alternate_on`,
`cursor_flag` and mouse flags, and shows that pastes and focus are off by
sending both after the exit: they arrive with no markers.

| Key | Does | Slice |
| --- | --- | --- |
| `q` | Restores and exits with 0 | guard |
| `e` | Returns an error through `main` | guard |
| `!` | Panics on the interface's thread | guard |
| `t` | Panics on a background thread, joins it, repaints, and goes on | guard |
| `s` | Restores, runs a child that prints a line, resumes | guard |
| `p` | Turns whole pastes on, and off again | guard |
| `F2` | Writes a numbered fence to the log | guard |
| `d` | Waits until `--drain-after` keys were typed, then discards them. Ctrl+Q in it quits. | input |
| `b` | Asks for the background again | input |
| `c` | Copies a known text by the chosen routes. `C` copies one that is over the limit. | input |

The lab installs a hook of its own before the toolkit's. It logs each call with
whether a guard was active, which is how a test sees order and count.

### Which slice proves what

The configurations are the 13 of `rig/expected`:

| Short name | Configurations | Layer |
| --- | --- | --- |
| X | Standalone xterm.js on macOS and Linux | 3 |
| W | xterm.js on Windows, through the pseudo-console | 3 and 7 |
| T | xterm.js with tmux: 3.8 on macOS and 3.3a on Linux, each stock and full | 4 |
| O | Live Orca, alone and with tmux 3.8 | 5 |
| I | iTerm2 alone, with tmux 3.8 stock and full, and in control mode | 6 |

**In `m3-term-guard`:**

| Scenario | Asserts | Where |
| --- | --- | --- |
| `exit-clean`, `exit-error`, `exit-panic` | No mode left on, line settings as before, cursor shown, normal screen, exit code. For the panic, the message on the normal screen, and the app's hook called once and after the restore. | X W T O I |
| `setup-fails` | Earlier modes off again, the first error reported | X W T O I |
| `redirected` | Raw mode holds and the frame is whole, with characters outside ASCII, while it draws on stderr and on the controlling terminal with stdout in a file. The file holds only the result. | X W T O I |
| `inline` | No mode 1049, no `CSI 6n` | X W T O I |
| `child-program` | The child's line on the normal screen, every mode back, a whole frame with no cursor query | X W T O I |
| `panic-background` | Every mode still on, the app's hook called once with a guard active, the record logged with thread, place and text, keys still work, and after the repaint no part of the message is on any row | X W T O I |
| `panic-other-thread` | `other`: the modes go off when the holder drops the guard, and the message is printed after. `other-claimed`: they are off before the app's hook runs. | X W T O I |
| `app-step` | `enter` after every other step and `leave` before them, in the bytes and in the log. The same after a panic. A failing `enter` leaves nothing on. A failing `leave` runs again and leaves nothing on. | X W T O I |
| `paste-switch` | Mode 2004 off at the start, on after `p`, off after a clean exit and after a panic. On Windows the step is listed as skipped and the outer mode never goes on. | X W T O I |
| `mouse` | A click arrives, and none does after the exit | X W T I. In O the modes only: nothing there can move a pointer. |
| `focus` | Losing and gaining focus arrives in X, in W, where the step is listed as `AlwaysOn`, in full tmux, and in iTerm2 alone and in control mode. Stock tmux drops it, and the scenario asserts that. | X W T I. In O the mode only. |
| `keyboard-flags` | Pushed and popped in iTerm2 alone and in Orca alone. Elsewhere Shift+Enter stays Enter and nothing is left behind. On Windows the step is listed as skipped. | X W T O I |

**In `m3-term-input`:**

| Scenario | Asserts | Where |
| --- | --- | --- |
| `paste` | [As measured](#colors-and-pastes-as-measured): one `Paste` with `\n` for short and long, one and many lines, and text outside ASCII. Seven characters typed quickly stay keys. | X W T I |
| `resize` | A new size of the outer terminal arrives as a `Resize` event, and the frame is drawn again. | X T, on macOS and Linux |
| `drain` | Keys typed ahead never reach the next frame. Ctrl+Q among them quits. The `drained` look waits for the frame drawn for `i` or a later frame. | X W T O I |
| `background` | As measured: a color, or `None` when the 200 ms wait ends, and no part of an answer among the keys | X W T O I |
| `background-typing` | Esc and letters typed while waiting all arrive, in order. O and I cannot hold the answer back, so they only check that keys typed after a question arrive in order. | X W T O I |
| `background-late` | An answer held back for 500 ms is swallowed and reported late | X |
| `clipboard` | Each route's bytes. X and W: the text reaches the outer terminal. T: with the full configuration tmux's buffer and the outer terminal both have it, and with the stock one the route is refused. I: the clipboard is unchanged until iTerm2's setting allows it, and is then read back. O: only inside stock tmux, where the route is refused, because Orca writes a copy that reaches it to the host clipboard. | X W T O I |
| `clipboard-refused` | With `SSH_TTY` set: 74,001 bytes everywhere, and a short text in stock tmux. Each gives its error, and no clipboard sequence reaches the terminal. | X T |
| `clipboard-tools` | Tools are stubs on `PATH`, so that no run touches the clipboard of the machine it runs on. The real PowerShell is read back on the Windows runner, under the default limit of 2 s and with each copy's time logged, and the real `pbcopy` in the iTerm2 virtual machine. | X W I |

For `copied`, wait for the frame drawn for the last key before the look
(`c`, `C` or `b`) or a later frame, with the expected clipboard values in
the same sample. Both the wait and the saved evidence check must reject a
screen stuck on the first frame for `drained` and `copied`. Only direct
iTerm2 can lack readable rows. It still needs the logged frame.

**In `m3-term-labs`:** `capability_probe` over the crate's parts against all 13
baselines, then every scenario above again, `mouse_lab` included, in all of
them. This is the full matrix that lets the crate be published.

### Colors and pastes, as measured

Terminals differ here, so no scenario expects one answer everywhere. A scenario
reads what to expect from `readMeasured`, the same files that the tables in
[`terminals.md`](../terminals.md) record.

| Configuration | Background answer | Paste |
| --- | --- | --- |
| Standalone xterm.js on macOS and Linux | Answered, dark (`#122738`) | One paste event, mode 2004 seen on and then off |
| The same in tmux 3.8, stock and full | Answered, dark | One paste event, mode 2004 seen on and then off |
| The same in tmux 3.3a, stock and full | Not answered: `None` at the end of the wait | One paste event. No mode query is answered, so a paste after the exit shows that the mode is off. |
| Orca, alone and with tmux 3.8 | Answered, dark | Mode 2004 on and then off. No paste was measured there. |
| iTerm2, alone and with tmux 3.8 | Answered, light (`#fafafa`) | One paste event, mode 2004 on and then off |
| iTerm2 in control mode | Answered. The first answer may be `#000000` while tmux attaches, so the scenario asks again after the window has attached and expects light. | One paste event, mode 2004 on and then off |
| Windows | Not answered: `None` at the end of the wait | Mode 2004 stays off. Ten characters were measured as one burst of presses and releases, which the reader joins. |

A terminal that starts to answer, or stops, makes its scenario fail. The table,
the file in `rig/expected` and `terminals.md` then change together, on purpose.

## Test plan

| Layer | What | Slice |
| --- | --- | --- |
| 1 | `environment/tests.rs`: every variable present, empty and absent; WSL; `NO_COLOR` | guard |
| 1 | `screen/tests.rs`: no terminal is `NoTerminal`; on Windows, a character split at every byte arrives whole | guard |
| 1 | `keyboard/tests.rs`: exact bytes; on Windows, `Unsupported` and nothing written | guard |
| 1 | `guard/tests.rs` over recorded steps: the order and its reverse for both profiles and platforms; a failure at each step; a failing rollback; a failing restore goes on, and a second one retries only that; twice is nothing; `resume` takes no step twice; a second guard is refused, and allowed after `restore`; inline never writes 1049 or `6n`; A1 to A6 and G7, one case each, with a `leave` that runs twice | guard |
| 1 | `panic/tests.rs`, below | guard |
| 1 | `input/tests.rs` over a scripted source and clock: I1 to I8, one case each; held events come first; a wait that spans skipped releases; pastes turned on while running | input |
| 1 | `colors/tests.rs`: every ending, digit count and split; B1 to B5; an Esc alone comes back within 50 ms; luminance of black, white, `#757575` (dark) and `#767676` (light) | input |
| 1 | `clipboard/tests.rs`: every row of both tables for every host and both preferences; exact OSC 52 bytes; the limit, and one byte more with nothing written; OSC 52 is never `Confirmed`; a stub tool that is missing, fails, reads nothing or never ends | input |
| 1 | A marker in every type and error that touches text, formatted with `Debug` and `Display`: `KeyOrPaste`, `InputReader`, `BackgroundListener`, `BackgroundPanic`, `TerminalEnvironment`, `ClipboardReport`, `ClipboardError`; `TermError` with `Display` only | the type's own |
| 1 | Every settings struct built from `Default` in a test outside the crate | the type's own |
| 1 | Umbrella `tests/palette_agreement.rs`: `is_dark` agrees with `Theme::from_background` | labs |
| 1 | Script a lost first query and a successful second one. No late color or typed keys appear. Separately deliver a delayed reply and consume it once. | input |
| 7 | In one Windows process, compare all input mode bits before and after each guard, first raw plus mouse, then mouse alone. Repeat from raw input and after a failed restore and retry. | labs |
| 1 | The harness's own tests for the registry, `run_labs` and the two bridge additions, and `rig/checks` | `m3-lab-files` |
| 2 | Lint for Windows and Linux targets, with and without `mouse` | all |
| 3 to 7 | The scenarios of [Which slice proves what](#which-slice-proves-what) | each its own, then all of them in labs |

`panic/tests.rs` proves the thread rule. The decision is a pure function of
the owner, the panicking thread and whether a guard is active. The rest runs
the real hook body over recorded steps, one test at a time under a lock,
because the hook belongs to the whole process:

- The owner panics: steps undone, then the previous hook, once.
- A thread panics and is joined, and one panics inside `catch_unwind`: no step
  undone, the previous hook once, one record with name, place and text. A
  `String`, a `&str` and another payload all work.
- Seventeen background panics: sixteen records and seventeen chained calls.
- An app that looks while the previous hook is still printing is told nothing,
  and is told after it.
- The guard is entered on one thread and the interface panics on another:
  without a claim, a record and then a restore by the drop. With a claim, a
  restore before the previous hook, and a panic on the first thread is then a
  background one.
- A claim that moves from thread to thread, as a moving task would make it:
  only the latest counts.
- The owner panics and the app catches it: `is_active` is false, and `resume`
  takes every step again.
- The writer panics during a restore: no deadlock, and the drop finishes.
- The owner panics with an app step in force: `leave` first, then the other
  steps, then the previous hook. With a `leave` that fails there, the drop runs
  it a second time and the rest only once.
- No guard: the previous hook only, and no record.

## Adoptions

### dif, in `m3-dif-term`

| Today | After |
| --- | --- |
| `src/tui/terminal.rs`: setup, teardown, its own hook | `TerminalGuard::enter(ScreenChoice::Stdout, &TerminalSettings::full_screen().without_step(Paste).with_step(Mouse))`. `with_terminal` keeps its name and shape. |
| A hook that restores only for the owning thread and is removed afterwards | `install_panic_hook()`, once. It does nothing without an active guard. |
| `src/tui/event_loop.rs`: crossterm's `poll` and `read` | `InputReader::next_event` with the same wait. `paste_burst` is `None` until M7. |
| `src/clipboard.rs` | `choose_clipboard_routes` and `copy_to_clipboard`, behind the copy function that tests already inject |

- Paste stays off until `m7-dif-panes`, when the embedded agent pane can take
  one.
- A repaint follows a non-empty `take_background_panics()`.
- Copying changes on purpose over detected SSH. Only OSC 52 is used, so the
  remote Mac's clipboard is no longer filled, and the message says that the
  text was sent to the terminal and is not confirmed. With no usable route, or
  more than 74,000 bytes, it is refused with a message and no part is sent.
- It uses the single crates, not the umbrella.

### huckleberry-cli, in `m3-huckleberry-term`

| Today | After |
| --- | --- |
| `src/tui/shell.rs`: `Shell` | Keeps its methods. Holds a guard on `Stderr` with `full_screen()`. `leave()` calls `restore()` so that a failure is reported. |
| Its panic hook, which restores for every thread | `install_panic_hook()`. A command that panics on a worker no longer takes the session's screen away. |
| `src/prompt/terminal.rs`: `TerminalGuard { enter, restore }` | The same name and shape over `inline_prompt()` |
| `next_input` and `discard_pending_input` | `InputReader`, with `KeyOrPaste` turned into the app's `Input` |

- Drawing on stderr, a free stdout, the message on the normal screen, whole
  pastes, Ctrl+Q while draining and no cursor query all stay as they are.
- The loop's wait is 30 ms while a command runs, so a background message is on
  screen for about that long. The new test is a spawned command that panics:
  the session stays, repaints and reports the failure.
- `dash`, `listing` and `summary` keep `ratatui::init` when they run alone.
  `listing` and `summary` already draw through the session while one is open.
  The slice checks that `dash` never starts inside one, because the hook that
  `ratatui::init` installs would stay.
- The declared Rust version becomes 1.88.

### brain, in `m13-brain-guard`

| Today | After |
| --- | --- |
| `src/tui/runtime/terminal.rs` | `ScreenChoice::ControllingTerminal` with `full_screen()`, without `Paste`, with keyboard flags and with an app step that writes today's mouse sequences unchanged. `report()` feeds its log. |
| Recorded steps and `noop_for_test` | `enter_with` over a shared buffer, and `inactive()` |
| The two light guards for the checklist and the log viewer | The same guard with fewer steps. `NoTerminal` becomes the checklist's `Ok(None)`. |
| No restore after a crash | `install_panic_hook()` after its logging hook: restore, log, print |

- Restoring stays the last thing it does, after its agents have shut down.
- `m13-brain-pane` turns whole pastes on, once the pane can pass one along. The
  guard undoes them from then on.
- `m13-brain-mouse` replaces the app step with `TerminalStep::Mouse`, if the
  user decides so (U1 in the roadmap). Until then its mouse behaves as today.
- Its clipboard moves in `m13-brain-documents`, with
  `ClipboardPreference::TmuxRoute`: inside tmux it goes on using OSC 52 and no
  local tool, in both forms where tmux allows both. One case differs. With
  `allow-passthrough` off and `set-clipboard external`, tmux's defaults, it
  reports a copy today that tmux was measured to drop. Now nothing is sent, and
  brain says that tmux blocked the copy and names `set-clipboard on`. A client in
  control mode and a tmux that did not answer are not a block, and what is sent
  is reported as sent and not confirmed.

Windows behavior in this spec is the toolkit's. No adoption here adds a system
to the ones an app supports today.

## Limits

- `SIGKILL`, `abort()` and `process::exit` skip every restore. A build with
  `panic = "abort"` restores from the hook, for the owning thread only.
- A short paste on Windows arrives key by key, and eight or more scripted keys
  in one write look like a paste.
- A tmux session started locally and later attached over SSH still looks
  local, so a tool on the first machine gets the text.
- Two processes that share one terminal do not know of each other.
- On Windows, use raw mode from the guard or have the app manage it around the
  guard. crossterm saves the console input mode the first time mouse capture
  starts in the process; if it saved a raw mode, a later mouse-only guard can
  leave echo and line input off.
- On macOS and Linux, a key that arrives in the same moment as a new window size
  is read together with the next key. crossterm 0.29 hands over the size and
  looks at the keys again only when another one comes.

## Pending proofs

Each is proved in the slice named, before it lands. One that does not hold is
fixed and proved again, or that one requirement is held until this spec is
changed for it. A note in the docs never stands in for a proof.

`m3-term-guard` landed its two proofs, and both passed on CI on Windows, macOS
and Linux: raw mode holds, and characters outside ASCII are whole, while
drawing goes to `CONOUT$` (`redirected`), and text from another thread in the
middle of a frame leaves nothing after a repaint (`panic-background`).

| What | Proved in | First thing to try if it does not hold |
| --- | --- | --- |
| Many lines, long text and text outside ASCII arrive on Windows as I4 to I7 say | `m3-term-input`, `paste` on the Windows runner | Record the events that arrive, and correct the rule that misreads them |
| Windows PowerShell sets the exact text, down to one character, within the default 2 s. Shown on CI on Windows; WSL is not measured. | `m3-term-input`, `clipboard-tools` on the Windows runner | Record the times and what comes back, and rule anew on the route |

## Decisions

### Made in this spec

| Decision | Instead of | Because |
| --- | --- | --- |
| The hook restores only for the thread that owns the terminal | Every thread | A background panic is often caught, and the interface would go on drawing into a restored terminal |
| A background message is chained at once, recorded, and painted over | Holding it, or dropping it | A hook's information cannot be kept and passed on, and the app's log must not miss it |
| A thread is the owner, and it can be claimed | Following a task | A panic hook can only see the thread |
| The hook is installed by a call | By `enter` | Its place among the app's own hooks matters |
| `restore` and `resume` | A separate `suspend` | They would do the same thing |
| Steps are an enum and settings a set of them | One `bool` per mode | One vocabulary for settings, reports and errors, and room for more |
| The guard has no type parameter | `TerminalGuard<W>` | The hook must reach it, and apps store it in their own types |
| Raw mode is undone last | First, as two of the apps do | crossterm's saved console mode on Windows |
| One active guard | A stack of them | Two could undo each other's modes |
| Keyboard flags never fail a setup | Failing it | They improve keys and nothing depends on them |
| Writes are not buffered | A buffer in `TerminalOutput` | Apps draw this way today, and one can add a `BufWriter` |
| `crossterm_winapi` on Windows | `unsafe` calls, or no controlling terminal | It is already compiled there |
| Runner tests move to `rig/checks` | Into this crate | They test the repository, and a published crate should not carry them |
| The app's step is one pair of plain functions, taken last | Closures, or a place the app chooses | `leave` can run in a panic hook, where captured state is a risk, and `enter` may rely on the other steps the guard took |
| Only the paste step can change while the guard is held | Any step | It is the only one an app needs to change, and moving the screen or raw mode would break the order |
| A tmux preference with two values, beside a plain list of routes | A list only | The one app with such a rule keeps it without rebuilding the rest of the table |

### Made for the user, not by them

| ID | What it settles here |
| --- | --- |
| [PX7](roadmap.md#made-for-the-user-not-by-them) | huckleberry-cli's color detection uses this crate's background query and `is_color_disabled`, and this crate still names no palette. |
| [PX13](roadmap.md#made-for-the-user-not-by-them) | No slice of this crate waits for a judgment by eye: every scenario asserts by itself, and what only an eye can judge goes on the release checklist. |
| [PX14](roadmap.md#made-for-the-user-not-by-them) | This crate's borders and its Rust floor of 1.88 are the basis for writing this spec, and its platform proofs stay pending. |
| [PX17](roadmap.md#made-for-the-user-not-by-them) | Over detected SSH a copy uses OSC 52 only, is reported as sent and not confirmed, and is refused before the first byte with no usable route or more than 74,000 bytes. |
| [PX19](roadmap.md#made-for-the-user-not-by-them) | The crate has `publish = false` and stays out of the umbrella until `m3-term-labs` has passed the full matrix. |
| [PX20](roadmap.md#made-for-the-user-not-by-them) | The first version of this spec was sent back for changes, which this version has. |
| [PX22](roadmap.md#made-for-the-user-not-by-them) | A tmux that allows neither form and has no client in control mode is a known block: `choose_clipboard_routes` fails with `BlockedByTmux` before a byte is written, and an app can name `set-clipboard on`. A tmux that did not answer is not a block, and an OSC 52 copy is always `SentUnconfirmed`. |
| [PX24](roadmap.md#made-for-the-user-not-by-them) | This version was approved for the user as the basis for the plans. Its platform proofs stay pending. |

## Open questions

| Question | Recommendation |
| --- | --- |
| Whether to skip the background query on Windows, where nothing has answered yet | Keep asking. It costs 200 ms once, and a later Windows may answer. An app can skip it with one condition on `host`. |
| Whether eight characters is the right smallest paste on Windows | Keep it until `term_lab` has numbers from the runner. It is a setting. |
