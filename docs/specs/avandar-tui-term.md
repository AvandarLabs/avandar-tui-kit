# `avandar-tui-term` spec

Borrowing the terminal and giving it back: one guard for every mode an app
sets, a panic hook that restores before the message prints, input that arrives
whole, the terminal's background color, and the clipboard.

It follows [`architecture.md`](architecture.md) for conventions and
[`roadmap.md`](roadmap.md) for what crosses a crate boundary. Its first users
are dif (`AvandarLabs/avandar`, under `apps/difit-wrapper/`) and
huckleberry-cli (`jpsyx/huckleberry-cli`), then brain (`jpsyx/brain`). It is
built in three slices:

| Slice | Delivers |
| --- | --- |
| `m3-term-guard` | The crate, with `publish = false`: `error`, `environment`, `screen`, `keyboard`, `guard`, `panic`, and the guard's mouse step |
| `m3-term-input` | `input`, `colors`, `clipboard` |
| `m3-term-labs` | `capability_probe` moved here, `term_lab` through layers 3 to 7, labs described by files, `rig/probe` gone, the umbrella's `term` feature, `publish = false` removed |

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
| `screen` | Which output to draw on, and a writer for it | `screen.rs`, `screen/{unix,windows,tests}.rs` |
| `keyboard` | Keyboard flags, paste and focus reporting | `keyboard.rs`, `keyboard/{platform,tests}.rs` |
| `guard` | Settings, steps, the guard | `guard.rs`, `guard/{settings,plan,session,operations,active,tests}.rs` |
| `panic` | The hook and background panics | `panic.rs`, `panic/{response,records,tests}.rs` |
| `input` | The reader, paste bursts, draining | `input.rs`, `input/{source,reader,burst,tests}.rs` |
| `colors` | The background query and its reply | `colors.rs`, `colors/{reply,listener,tests}.rs` |
| `clipboard` | Routes, OSC 52, the runner | `clipboard.rs`, `clipboard/{routes,osc52,runner,tmux,tests}.rs` |

Every file stays under 400 lines and every function under 45. Items are public
through their module only: the crate root re-exports nothing, so each has one
path. Every public type is `Debug`. Every settings struct, error enum and
report is `#[non_exhaustive]`.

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
/// read again. An empty variable counts as absent.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct TerminalEnvironment {
    pub host: HostSystem,
    /// `TERM`.
    pub term: Option<String>,
    /// `TERM_PROGRAM` and `TERM_PROGRAM_VERSION`. For logs, not decisions.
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
- If raw mode does not hold with `CONOUT$` (a
  [pending proof](#pending-proofs)), opening it there returns
  `Unsupported { what: "drawing on the controlling terminal" }`.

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
}

/// Which steps a guard takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalSettings { /* private */ }

impl TerminalSettings {
    /// Raw mode, the alternate screen, a hidden cursor and whole pastes.
    pub const fn full_screen() -> Self;

    /// Raw mode and whole pastes, on the lines the shell is already using.
    pub const fn inline_prompt() -> Self;

    #[must_use]
    pub const fn with_step(self, step: TerminalStep) -> Self;

    #[must_use]
    pub const fn without_step(self, step: TerminalStep) -> Self;

    /// Adds [`TerminalStep::KeyboardFlags`] with these flags. `with_step`
    /// alone uses [`DEFAULT_KEYBOARD_FLAGS`].
    #[must_use]
    pub const fn with_keyboard_flags(self, flags: KeyboardEnhancementFlags) -> Self;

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
    /// - [`TermError::AlreadyActive`] while another guard holds steps.
    /// - [`TermError::Enter`] when a step fails.
    pub fn enter(choice: ScreenChoice, settings: &TerminalSettings) -> Result<Self, TermError>;

    /// The same over a writer the app made. It is not checked for being a
    /// terminal.
    pub fn enter_with(
        writer: impl Write + Send + 'static,
        settings: &TerminalSettings,
    ) -> Result<Self, TermError>;

    /// A guard that holds nothing and never will, for an app's own tests.
    pub fn inactive() -> Self;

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
| 7 | Mouse | `enable_mouse_reporting` | `disable_mouse_reporting`, first |

- **Undoing is the exact reverse.** Two steps depend on it. On Windows
  crossterm saves the console mode when mouse capture starts and puts it back
  when it stops: with raw mode already on, that saved mode is a raw one, so
  raw mode must be turned off after it. And keyboard flags have a separate
  stack per screen, so they are popped before the alternate screen is left.
- **The cursor is always shown**, because ratatui hides it while drawing.
- **A step counts as in force from before it writes**, so a write that failed
  halfway is still undone. The exceptions are the keyboard flags, where an
  extra pop would take an entry that belongs to someone else, and the mouse on
  Windows, where turning it off without turning it on is an error.
- **A failed restore leaves its steps in force.** Another `restore`, or the
  drop, tries them again. `resume` does not take a step twice.

### Rules

| # | Rule |
| --- | --- |
| G1 | One guard is active in a process. A restored guard does not count, so a prompt may enter its own while a session is restored. |
| G2 | A step fails: the earlier ones are undone in reverse, and the first error is returned with what could not be undone. |
| G3 | The guard never reads input and never asks where the cursor is. |
| G4 | A step the platform lacks is skipped and listed: `KeyboardFlags` and `Paste` on Windows as `Unsupported`, `Focus` there as `AlwaysOn`. |
| G5 | Inline settings never write mode 1049 and never move the cursor. |
| G6 | An app that ends with `std::process::exit` calls `restore()` first, because nothing is dropped. |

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
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct BackgroundPanic {
    pub thread_name: Option<String>,
    /// `file:line:column`.
    pub location: Option<String>,
    /// The panic's text, when it had any. At most 4,096 bytes are kept.
    pub message: Option<String>,
}

impl Display for BackgroundPanic { /* one line, for a log or a notice */ }

/// The most panics kept until they are taken. Later ones are chained but not
/// kept.
pub const MAX_BACKGROUND_PANICS: usize = 16;

/// Takes the background panics so far, oldest first. When it is not empty the
/// frame has foreign text in it: repaint with `terminal.resize(area)`.
/// Works after the guard is gone too.
pub fn take_background_panics() -> Vec<BackgroundPanic>;
```

### What the hook does

The guard records its thread in `enter` and in `resume`.

| Guard | Panicking thread | The hook |
| --- | --- | --- |
| active | the owner | Restores, then calls the previous hook. The message lands on the normal screen. |
| active | any other | Keeps a `BackgroundPanic`, then calls the previous hook. Writes nothing to the terminal itself. |
| none active | any | Calls the previous hook. |

The previous hook runs exactly once in every row.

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
  the guard, which restores, and can then print `take_background_panics()` on
  the normal screen. With `panic = "abort"` nothing is dropped and the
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

/// What a person typed or pasted.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum KeyOrPaste {
    /// A press or a repeat, never a release.
    Key(KeyEvent),
    /// Line breaks are `\n` on every platform.
    Paste(String),
}

pub struct InputReader<S = CrosstermEvents> { /* private */ }

impl InputReader { pub fn new() -> Self; }
impl Default for InputReader { /* the same as `new` */ }

impl<S: EventSource> InputReader<S> {
    pub fn with_source(source: S, settings: InputSettings) -> Self;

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
    pub fn take_late_background(&mut self) -> Option<BackgroundColor>;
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
| I7 | Inside a paste, a character that arrives only as a release counts, because the Windows console delivers characters missing from the keyboard layout that way. Ctrl+J counts as a line break. |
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

/// Writes the query and flushes.
pub fn write_background_query(writer: &mut impl Write) -> Result<(), TermError>;

/// Picks the answer out of an app's own event loop. [`InputReader`] has one
/// inside.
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
    pub fn take_color(&mut self) -> Option<BackgroundColor>;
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
| B5 | After an answer or the window, everything passes. A new query needs a new listener, and `request_background` makes one. |

- An app asks once, after `enter` and before its first frame, and only when
  color is not disabled. `None` is its unknown palette. It may ask again, for
  example after `resume`.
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
pub enum ClipboardRoute { Pbcopy, WlCopy, Xclip, Xsel, ClipExe, Osc52(Osc52Form) }

/// What tmux does with a clipboard sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TmuxClipboard {
    /// `allow-passthrough` is `on` or `all`.
    pub is_passthrough_allowed: bool,
    /// `set-clipboard` is `on`. With `external` tmux ignores what an app inside sends.
    pub is_set_clipboard_on: bool,
}

/// Asks tmux for both options. `None` when it does not answer in `timeout`.
pub fn probe_tmux_clipboard(timeout: Duration) -> Option<TmuxClipboard>;

/// The routes to try, best first. Never empty.
///
/// # Errors
///
/// [`ClipboardError::NoRoute`] with why nothing can work.
pub fn choose_clipboard_routes(
    environment: &TerminalEnvironment,
    tmux: Option<TmuxClipboard>,
) -> Result<Vec<ClipboardRoute>, ClipboardError>;

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ClipboardSettings {
    /// How long one tool may take before it is ended. 2 s.
    pub command_timeout: Duration,
    /// The most text OSC 52 carries, before encoding. 74,000 bytes.
    pub max_osc52_bytes: usize,
}

/// Tries `routes` in order until one works. `writer` is the terminal, used
/// only by OSC 52. Blocks for at most `command_timeout` per tool.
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

/// How a copy went.
#[derive(Debug)]
#[non_exhaustive]
pub struct ClipboardReport {
    pub route: ClipboardRoute,
    /// A tool said so. Never true for OSC 52: no terminal confirms it.
    pub is_confirmed: bool,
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
    /// Both tmux options are off and no local tool.
    BlockedByTmux,
}
```

| Session | Routes, in order |
| --- | --- |
| Local macOS | `Pbcopy`, OSC 52 |
| Local Linux | `WlCopy` with Wayland, `Xclip` and `Xsel` with X11, OSC 52 |
| WSL | `ClipExe`, then the Linux tools, OSC 52 |
| Local Windows | `ClipExe`, OSC 52 |
| Over SSH, any host | OSC 52 only: a tool there would fill the wrong clipboard |

| OSC 52 form | When |
| --- | --- |
| `Plain` | Not in tmux, or only `set-clipboard` is on |
| `TmuxPassthrough` | Only passthrough is allowed |
| `PlainAndPassthrough` | Both, or tmux did not say |
| No OSC 52 route | tmux allows neither, or `TERM=dumb` |

- **A local tool comes first inside tmux too**: stock tmux drops OSC 52.
- **Any failure moves on to the next route** and is listed. An empty `routes`
  is `AllRoutesFailed` with no failures.
- **Text is written from a helper thread**, so a tool that reads nothing cannot
  hold the app past the timeout. A tool that runs out of time is ended and
  collected. Its output streams are closed off from the start, because `xclip`
  leaves a process behind that would keep them open.
- **`clip.exe` gets UTF-16, low byte first.** Every other tool gets UTF-8.
- **Base64 is a small private function**, so no crate is added for it.
- An app with its own policy passes its own list of routes.

## Platform split

Every difference is in the rules above: G4 for the guard, I4 to I7 for pastes,
`screen` for the controlling terminal, and the two clipboard tables. In code it
is one small `#[cfg]` module per concern: `screen/{unix,windows}.rs`,
`keyboard/platform.rs`, and one `const` table of steps per platform in
`guard/plan.rs`, which tests read for both platforms on either.

## Labs described by files

Today a new lab is added to a scenario list, a build special case, a test list
and three CI jobs. After `m3-term-labs`, a lab is **one file**, and later labs
(`pane_lab`, `widget_lab`) edit no shared list.

`rig/xterm/src/labs/<program>.mjs` has one default export:

```js
export default Object.freeze({
  package: 'avandar-tui-term',            // cargo package with the example
  features: ['mouse'],                    // cargo features it needs
  summary: 'Setup, teardown, input, color and clipboard',
  defaultScenario: 'all',                 // a key of `scenarios`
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
| `rig/xterm/src/lab_registry.mjs`, new | Reads the directory, imports each file, checks every field, returns the labs sorted by name. A bad file is an error that names the file and the field. |
| `args.mjs` | `parseHarnessArgs(argv, labs)` takes scenario names and defaults from the registry. `passthrough` still runs a program that has no file. |
| `harness.mjs` | `buildCargoExampleArgs` uses `package` and `features`. The help text lists every lab and scenario. |
| `rig/xterm/src/describe_lab.mjs`, new | Prints one lab's `package`, `features` and `defaultScenario` as JSON. `rig/orca/run.sh` and `rig/iterm2/run.sh` build from it. |
| `rig/xterm/src/run_labs.mjs`, new | `run_labs.mjs [--tmux stock\|full] --log-dir <dir>` runs the `ci` entry of every lab for this platform, one after another, keeps each log and compares each baseline. It runs all of them and then fails if any failed. |
| `package.json` | `test` becomes `node --test --test-concurrency=1 "test/**/*.test.mjs"`, so a lab's unit tests are found too. |
| `ci.yml` | Each job calls `run_labs.mjs` once, and once per tmux configuration on Linux and macOS. No lab is named in it. |

The iTerm2 driver finds `rig/iterm2/driver/labs/<program>.py` in the same way:
each has `DEFAULT_SCENARIO` and `SCENARIOS`, a dictionary from name to
function. A lab with no such file is refused there with a clear message.

`mouse_lab` and `capability_probe` become the first two files with no change
in what they check. A test asserts that no file outside `labs/` names a lab.

### What becomes of `rig/probe`

| Part | Goes to |
| --- | --- |
| The probe program, its sections, JSON output and raw query reader | `crates/avandar-tui-term/examples/capability_probe/` |
| Reply parser, burst joining, OSC 52, sequences, session guard | Replaced by this crate's own parts |
| Width samples and their test, with the ones `m4-style` added | With the probe |
| Runner, baseline and docs tests, the `.cmd` measurement | `rig/checks`, a small workspace member with `publish = false` and only tests |

The probe's options, exit key and panic key stay, and its output still matches
all 13 files in `rig/expected`. CI's `-p rig-probe cmd_shim` becomes
`-p rig-checks cmd_shim`, until M8 asserts the same thing with toolkit code.

## `term_lab`

`crates/avandar-tui-term/examples/term_lab/`, with `mouse` required. It draws
its settings and the last event, and follows the lab rules in
[`testing.md`](../testing.md): `--log <path>` writes JSON lines, and `ready`
appears only after every mode is written.

| Option | Meaning |
| --- | --- |
| `--profile full\|inline` | Which settings. `full` adds focus, mouse and keyboard flags. |
| `--screen stdout\|stderr\|tty` | Where it draws |
| `--without <step>` | Leaves one step out, repeatable |
| `--fail-after <step>` | Its writer fails after that step |
| `--ask-background` | Asks before the first frame |
| `--ui-thread same\|other\|other-claimed` | Runs the interface on the thread that has the guard, on another, or on another that claims it |

| Key | Does |
| --- | --- |
| `q` | Restores and exits with 0 |
| `e` | Returns an error through `main` |
| `!` | Panics on the interface's thread |
| `t` | Panics on a background thread, joins it, repaints, and goes on |
| `s` | Restores, runs a child that prints a line, resumes |
| `d` | Waits for the harness's marker file, then discards what was typed. Ctrl+Q in it quits. |
| `b` | Asks for the background again |
| `c` | Copies a known text by the chosen routes. `C` copies one that is over the limit. |
| `F2` | Writes a numbered fence to the log |

The lab installs a hook of its own before the toolkit's. It logs each call with
whether a guard was active, which is how a test sees order and count. The
harness's bridge gains `getScreenRows()`, the text of each visible row.

| Scenario | Asserts | Where |
| --- | --- | --- |
| `exit-clean`, `exit-error`, `exit-panic` | Every mode off in the emulator, cursor shown, normal screen, exit code. For the panic, the message on the normal screen and the app's hook called once, after the restore. | everywhere |
| `setup-fails` | Earlier modes off again, the first error reported | Unix |
| `panic-background` | Every mode still on, the app's hook called once with a guard active, the record logged with thread, place and text, keys still work, and after the repaint no part of the message is on any row | everywhere |
| `panic-other-thread` | `other`: the modes go off when the holder drops the guard, and the message is printed after. `other-claimed`: they are off before the app's hook runs. | everywhere |
| `child-program` | The child's line on the normal screen, every mode back, a whole frame with no cursor query | everywhere |
| `inline` | No mode 1049, no `CSI 6n` | everywhere |
| `paste` | One paste for short and long, one and many lines, and text outside ASCII. Eight typed keys stay keys. | everywhere |
| `focus`, `keyboard-flags` | Events and keys arrive, or the step is listed as skipped | per configuration |
| `drain` | Keys typed ahead never reach the next frame. Ctrl+Q among them quits. | everywhere |
| `background` | Answered at once, answered late, never answered, and Esc typed while waiting: the right color or none, and every typed key in order | xterm.js holds the answer back. Others assert their recorded answer. |
| `clipboard` | Each route's bytes, both forms in tmux, and too much text refused | xterm.js, tmux |
| `redirected` | Draws on stderr and on the controlling terminal with stdout in a file, which holds only the result | everywhere |

## Test plan

| Layer | What | Slice |
| --- | --- | --- |
| 1 | `environment/tests.rs`: every variable present, empty and absent; WSL; `NO_COLOR` | guard |
| 1 | `screen/tests.rs`: no terminal is `NoTerminal`; on Windows, a character split at every byte arrives whole | guard |
| 1 | `keyboard/tests.rs`: exact bytes; on Windows, `Unsupported` and nothing written | guard |
| 1 | `guard/tests.rs` over recorded steps: the order and its reverse for both profiles and platforms; a failure at each step; a failing rollback; a failing restore goes on, and a second one retries only that; twice is nothing; `resume` takes no step twice; a second guard is refused, and allowed after `restore`; inline never writes 1049 or `6n` | guard |
| 1 | `panic/tests.rs`, below | guard |
| 1 | `input/tests.rs` over a scripted source and clock: I1 to I8, one case each; held events come first; a wait that spans skipped releases | input |
| 1 | `colors/tests.rs`: every ending, digit count and split; B1 to B5; an Esc alone comes back within 50 ms; luminance of black, white, `#757575` (dark) and `#767676` (light) | input |
| 1 | `clipboard/tests.rs`: every row of both tables for every host; exact OSC 52 bytes; the limit and one byte more; a stub tool that is missing, fails, reads nothing or never ends | input |
| 1 | Umbrella `tests/palette_agreement.rs`: `is_dark` agrees with `Theme::from_background` | labs |
| 1 | `rig/checks`, and the harness's own tests for the registry and `run_labs` | labs |
| 2 | Lint for Windows and Linux targets, with and without `mouse` | all |
| 3, 4 | `term_lab all` and `capability_probe` in xterm.js and both tmux configurations | labs |
| 5 | Both in a live Orca, with its baselines | labs |
| 6 | Both in iTerm2 alone, in tmux and in control mode | labs |
| 7 | Layers 1 and 3 on the Windows runner. `clip.exe` is read back there. | labs |

`panic/tests.rs` proves the thread rule. The decision is a pure function of
the owner, the panicking thread and whether a guard is active. The rest runs
the real hook body over recorded steps, one test at a time under a lock,
because the hook belongs to the whole process:

- The owner panics: steps undone, then the previous hook, once.
- A thread panics and is joined, and one panics inside `catch_unwind`: no step
  undone, the previous hook once, one record with name, place and text. A
  `String`, a `&str` and another payload all work.
- Seventeen background panics: sixteen records and seventeen chained calls.
- The guard is entered on one thread and the interface panics on another:
  without a claim, a record and then a restore by the drop. With a claim, a
  restore before the previous hook, and a panic on the first thread is then a
  background one.
- A claim that moves from thread to thread, as a moving task would make it:
  only the latest counts.
- The owner panics and the app catches it: `is_active` is false, and `resume`
  takes every step again.
- The writer panics during a restore: no deadlock, and the drop finishes.
- No guard: the previous hook only, and no record.

## Adoptions

### dif, in `m3-dif-term`

| Today | After |
| --- | --- |
| `src/tui/terminal.rs`: setup, teardown, its own hook | `TerminalGuard::enter(ScreenChoice::Stdout, &TerminalSettings::full_screen().without_step(Paste).with_step(Mouse))`. `with_terminal` keeps its name and shape. |
| A hook that restores only for the owning thread and is removed afterwards | `install_panic_hook()`, once. It does nothing without an active guard. |
| `src/tui/event_loop.rs`: crossterm's `poll` and `read` | `InputReader::next_event` with the same wait. `paste_burst` is `None` until M7. |
| `src/clipboard.rs` | `choose_clipboard_routes` and `copy_to_clipboard`, behind the copy function that tests already inject |

- Paste stays off until M7, when the embedded agent pane can take one.
- A repaint follows a non-empty `take_background_panics()`.
- Two copies behave differently on purpose. Over SSH only OSC 52 is used, so
  the remote Mac's clipboard is no longer filled. Text over 74,000 bytes is
  refused with a message there and not sent in part.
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
| `src/tui/runtime/terminal.rs` | `ScreenChoice::ControllingTerminal` with `full_screen().without_step(Paste).with_step(Mouse).with_keyboard_flags(..)`. `report()` feeds its log. |
| Recorded steps and `noop_for_test` | `enter_with` over a shared buffer, and `inactive()` |
| The two light guards for the checklist and the log viewer | The same guard with fewer steps. `NoTerminal` becomes the checklist's `Ok(None)`. |
| No restore after a crash | `install_panic_hook()` after its logging hook: restore, log, print |

- Restoring stays the last thing it does, after its agents have shut down.
- Its clipboard stays its own until it chooses to pass its routes to
  `copy_to_clipboard`. The one difference is that it prefers OSC 52 in tmux.
- If the maintainer decides against drag reporting (U1 in the roadmap),
  `with_step(Mouse)` is left out and nothing else changes.

## Limits

- `SIGKILL`, `abort()` and `process::exit` skip every restore. A build with
  `panic = "abort"` restores from the hook, for the owning thread only.
- A short paste on Windows arrives key by key, and eight or more scripted keys
  in one write look like a paste.
- A tmux session started locally and later attached over SSH still looks
  local, so a tool on the first machine gets the text.
- Two processes that share one terminal do not know of each other.

## Pending proofs

| What | Proved in | If it fails |
| --- | --- | --- |
| Raw mode holds, and wide text is whole, while drawing goes to `CONOUT$` | `m3-term-guard`, on the Windows runner | `ControllingTerminal` is `Unsupported` there |
| Many lines, long text and text outside ASCII arrive on Windows as I4 to I7 say. One short line is already measured. | `m3-term-labs` | The rule changes to what is measured, or the case is documented as arriving key by key |
| A background answer crosses the Windows pseudo-console. It did not when it was first measured. | `m3-term-labs`, as an assertion of what is measured | The unknown palette is the documented result there |
| `clip.exe` reads UTF-16 with no mark, down to one character | `m3-term-labs`, read back on the runner | A byte order mark is added |
| Text from another thread in the middle of a frame leaves nothing after a repaint | `m3-term-labs`, `panic-background` | The repaint also leaves and enters the alternate screen |

## Decisions made in this spec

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

## Open questions

| Question | Recommendation |
| --- | --- |
| Whether to skip the background query on Windows, where nothing has answered yet | Keep asking. It costs 200 ms once, and a later Windows may answer. An app can skip it with one condition on `host`. |
| Whether eight characters is the right smallest paste on Windows | Keep it until `term_lab` has numbers from the runner. It is a setting. |
