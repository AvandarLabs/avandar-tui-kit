# `avandar-tui-pty` spec

A child program in a pane of a ratatui app: start it, type to it, draw it,
scroll it, select in it, and end it with nothing left behind.

It follows [`architecture.md`](architecture.md) for conventions and
[`roadmap.md`](roadmap.md) for the signatures crates share.
[`../terminals.md`](../terminals.md) is the source of every claim about a
terminal. The first two apps are dif (`AvandarLabs/avandar`, paths below are
under its `apps/difit-wrapper/`) and brain (`jpsyx/brain`). The third user is
the `pty` feature of [`avandar-tui-agent.md`](avandar-tui-agent.md).

## Goals

1. **A child sees a real terminal.** Keys, pastes, sizes, colors and answers
   to its questions arrive as a terminal would send them.
2. **Input is never mixed up.** Two sequences never interleave, and each write
   waits its own settle time.
3. **Nothing is left behind.** Ending a pane ends the child and what it
   started. A shutdown that could not finish says so and can be called again.
4. **Nothing leaks.** By default a child gets a short list of variables.
   Arguments and values never show in `Debug` or in an error.
5. **Failures are values.** A failed read or write reaches the app, and the
   library never panics on a child's output.
6. **Parts, not a framework.** The app keeps its loop, focus and wording.

## Non-goals

- What to type into a coding agent, how to launch one, and what counts as a
  refused resume. Those are the agent crate's.
- Writing a new terminal emulator. `vt100` is the emulator.
- Passing a child's escape sequences to the outer terminal. Its clipboard
  requests, titles, images and hyperlinks stop at the pane.
- Focus events, the kitty keyboard protocol and synchronized output for the
  child. `vt100` does not track them.
- Rewrapping old lines when the pane changes width.
- Children without a terminal. Those are the tasks crate's.

## What makes it different

| Alternative | What it covers | What is missing for this job |
| --- | --- | --- |
| `portable-pty` | Opens a pseudo-terminal and starts a child on every platform | No screen, no pacing, no group shutdown, and a missing directory silently becomes the home directory |
| `vt100` | Turns output into a screen | No process, no answers to queries, and it panics on some zero sizes |
| `tui-term` | Draws a `vt100` screen in ratatui | Drawing only |
| `ratatui-mouse` | Selection and mouse forwarding | Needs a surface to work on |

The README says this plainly: an app that only runs a command and shows its
output needs `avandar-tui-tasks`, not this crate.

## Dependencies and features

| Dependency | When | Why |
| --- | --- | --- |
| `ratatui`, `crossterm` | always | Cells, styles, text and the key event |
| `vt100` 0.16 | always, private | The emulator |
| `portable-pty` 0.9 | always, private | Pseudo-terminals and ConPTY |
| `nix` 0.28 with `signal` | always on Unix, private | Signals a process group without `unsafe` |
| `rustix` 1 with `process` | always on Unix, private | `waitid`, which sees an exit without collecting it. `nix` 0.28 does not offer it on macOS. Already in the workspace. |
| `tui-term` 0.3 | always, private, from `m7-pty-render` | Draws the screen |
| `avandar-tui-widgets`, no features | always, from `m7-pty-render` | `style`: widths and the portable-text rewrite |
| `ratatui-mouse` with `vt100` | `mouse` | The surface |

One feature, `mouse`, and no default. The umbrella re-exports the crate as
`avandar_tui_kit::pty` behind `pty`, and `mouse` with `pty` turns on
`avandar-tui-pty/mouse`. `m7-pty-pane` creates the crate with
`publish = false`, and `m7-pty-render` removes that line.

No public signature names a type of `vt100`, `portable-pty`, `nix`, `rustix`
or `tui-term`.

## Modules

Every item is re-exported from the crate root. Files stay under 400 lines and
functions under 45.

```text
crates/avandar-tui-pty/
├── src/
│   ├── lib.rs             docs, re-exports
│   ├── error.rs           PtyError
│   ├── pane/
│   │   ├── mod.rs         Pane: state, spawn, status, errors
│   │   ├── input.rs       Pane: write, write_key, write_paste
│   │   ├── view.rs        Pane: size, scrolling, screen access, app text
│   │   ├── settings.rs    PaneSettings, PaneColors
│   │   ├── command.rs     PaneCommand
│   │   ├── lookup.rs      PATH and PATHEXT, pure
│   │   ├── cmd_shim.rs    the cmd.exe line, pure
│   │   ├── child.rs       the only file that calls portable-pty
│   │   ├── reader.rs      reader thread
│   │   ├── writer.rs      the queue, pure, and its thread
│   │   └── observer.rs    PaneStatus, PaneExit, the waiting thread
│   ├── env.rs             PaneEnvironment
│   ├── env/defaults.rs    the lists per platform
│   ├── keys.rs            key_to_bytes
│   ├── paste.rs           paste_to_bytes
│   ├── queries.rs         the output scanner and the replies, private
│   ├── screen.rs          PaneScreen, PaneCell, PaneModes
│   ├── screen/emulator.rs the only file that calls vt100, besides render
│   ├── shutdown.rs        settings, report, the stage plan, pure
│   ├── shutdown/unix.rs   signals and the group check
│   ├── shutdown/windows.rs closing the pseudo-console
│   ├── supervise.rs       PaneSupervisor
│   ├── render.rs          PaneView
│   └── surface.rs         PaneSurface, behind `mouse`
├── examples/
│   ├── echo_input.rs      the child used by the tests and the lab
│   ├── pane_lab.rs
│   └── pane_lab/          args.rs, app.rs, draw.rs, log.rs, session.rs
└── tests/                 lifecycle.rs, input.rs, shutdown.rs, windows.rs, support/
```

| Slice | Lands |
| --- | --- |
| `m7-pty-pane` | Everything except the row below, with `echo_input` as the child its tests start |
| `m7-pty-render` | `render.rs`, `surface.rs`, `pane_lab`, the widgets dependency and the umbrella's features |

`m7-pty-pane` does not depend on the widgets crate: the two slices that
create them run side by side.

## The pane

```rust
/// One child program, its screen, and what the user scrolled to.
///
/// A pane exists before its first child and after its last one, with the same
/// screen throughout. `Pane` is `Send`.
pub struct Pane { /* private */ }

/// Shows the status, the size and the counts. Never text, arguments or values.
impl fmt::Debug for Pane { /* ... */ }

impl Pane {
    /// A pane with an empty screen and no child. Starts no thread.
    #[must_use]
    pub fn new(settings: PaneSettings) -> Self;

    /// Starts `command` in this pane's screen and returns as soon as it runs.
    ///
    /// After an earlier child, the new one continues below its output, with
    /// the modes that child had set turned off. Late output of the earlier
    /// child is dropped. The view moves to the live screen.
    ///
    /// # Errors
    ///
    /// Nothing is started, and the screen is unchanged, on any of these:
    ///
    /// - [`PtyError::StillRunning`] while an earlier child, or anything left in
    ///   its process group, may be alive. Call [`Pane::shutdown`] first.
    /// - [`PtyError::MissingDirectory`] and [`PtyError::ProgramNotFound`].
    /// - [`PtyError::Unsupported`] for arguments this platform cannot pass.
    /// - [`PtyError::OpenTerminal`] and [`PtyError::Spawn`].
    pub fn spawn(&mut self, command: &PaneCommand) -> Result<(), PtyError>;

    /// What is known about the latest child. `None` before the first one.
    #[must_use]
    pub fn status(&self) -> Option<PaneStatus>;

    /// The latest child's process id, until it has ended and been collected.
    #[must_use]
    pub fn child_pid(&self) -> Option<u32>;

    /// The oldest failure a background thread met and nobody has taken yet.
    /// At most one of each kind is kept per child.
    pub fn take_error(&mut self) -> Option<PtyError>;

    /// Ends the child and everything in its process group, in stages, and
    /// confirms it. Blocks for at most the budget in [`ShutdownSettings`].
    /// `Ok` at once when there is nothing to end.
    ///
    /// # Errors
    ///
    /// [`PtyError::ShutdownIncomplete`] when a process may still be alive.
    /// The pane keeps what it needs to try again: call it again.
    pub fn shutdown(&mut self) -> Result<ShutdownReport, PtyError>;
}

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
    /// How a child is ended.
    pub shutdown: ShutdownSettings,
}

impl Default for PaneSettings { /* the defaults above */ }

/// The colors to report to a child. Only [`Color::Rgb`] can be reported: a
/// question about any other value goes unanswered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PaneColors {
    /// The answer to `OSC 10 ; ?`.
    pub foreground: Option<Color>,
    /// The answer to `OSC 11 ; ?`.
    pub background: Option<Color>,
}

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
    pub const fn is_success(&self) -> bool;
}
```

### What to start

```rust
/// A program, its arguments, its directory and its environment.
#[derive(Clone, PartialEq, Eq)]
pub struct PaneCommand { /* private */ }

/// Shows how many arguments and variables there are. Nothing else.
impl fmt::Debug for PaneCommand { /* ... */ }

impl PaneCommand {
    /// `program` with no arguments, in the app's own directory, with the
    /// default [`PaneEnvironment`]. A name without a separator is looked up in
    /// the child's `PATH`. Any other relative path starts at the child's
    /// directory.
    #[must_use]
    pub fn new(program: impl Into<OsString>) -> Self;

    /// Adds arguments. They are never quoted by the caller: each arrives in
    /// the child exactly as given.
    #[must_use]
    pub fn with_arguments<I>(self, arguments: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<OsString>;

    /// The directory the child starts in.
    #[must_use]
    pub fn with_directory(self, directory: impl Into<PathBuf>) -> Self;

    /// The environment the child gets.
    #[must_use]
    pub fn with_environment(self, environment: PaneEnvironment) -> Self;
}
```

There is no shell mode. A shell is a program like any other: dif starts
`$SHELL` with `-ic` and its line, and `launch` in the agent crate decides that
for agents. This crate's share of the
[platform row](architecture.md#platform-policy) is finding the program and running a
`.cmd`.

`spawn` checks the directory and finds the program itself, because
`portable-pty` replaces a missing directory with the home directory and
reports a missing program only as text. The search reads the `PATH` the child
will have, skips empty and relative entries, and hands an absolute path on. On
Windows it tries the name as given when it has an extension, then each
extension in `PATHEXT` (`.COM;.EXE;.BAT;.CMD` when unset).

### Launching in two phases

An app such as brain prepares a launch, writes a grant, starts the child, and
checks again that nothing changed. The pane makes room for that by doing
nothing the app cannot see:

- Building a `PaneCommand` starts, reads and writes nothing.
- `spawn` starts exactly that command. It never tries a second one.
- It returns before the child has said anything, with `child_pid` known.
- If the later check fails, `shutdown` ends the child like any other.

### Threads

| Thread | Does | Ends when |
| --- | --- | --- |
| Reader | Reads output, updates the screen, queues query replies | The output ends, or its child was replaced |
| Writer | Waits out each settle time, then writes | The group is confirmed empty |
| Observer | Waits for the exit without collecting it, then for the group to empty, then collects | The child is collected |

- Each child has its own three threads and its own channel. Nothing is shared
  between two children but the screen.
- The reader checks, under the screen's lock, that its child is still the
  latest one. A replaced child's reader drops what it read and ends.
- No call joins a thread without a time limit. A process that moved to its own
  session can hold the terminal open for as long as it likes, and the reader
  then ends whenever that process does.
- The writer is kept until the group is empty. On Unix, `portable-pty` types a
  newline and an end-of-file when its writer is dropped, and a program that is
  still alive would take that newline as the user's Enter.
- An app must not collect children it did not start. If something else collects
  a pane's child, its group id is no longer safe to signal: the status is
  `Unknown`, and shutdown reports `ShutdownIncomplete`.

## Input

```rust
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

impl PaneWrite {
    /// A write with no wait.
    #[must_use]
    pub fn new(bytes: impl Into<Vec<u8>>) -> Self;
}

/// When a write reached the child's terminal.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaneWriteRecord {
    /// Counts the app's writes to this child, from 0.
    pub index: u64,
    /// When the write finished.
    pub at: Instant,
    /// How many bytes it had.
    pub byte_count: usize,
}

impl Pane {
    /// Queues `writes` as one sequence and returns at once. Nothing written
    /// later lands between them. Does not move the view.
    ///
    /// # Errors
    ///
    /// [`PtyError::NotRunning`] when there is no child to write to. Nothing
    /// was queued.
    pub fn write(&self, writes: impl IntoIterator<Item = PaneWrite>) -> Result<(), PtyError>;

    /// Writes a key as the child expects it now, and moves the view to the
    /// live screen. `false` for a key that has no bytes: see [`key_to_bytes`].
    ///
    /// # Errors
    ///
    /// Those of [`Pane::write`].
    pub fn write_key(&mut self, key: &KeyEvent) -> Result<bool, PtyError>;

    /// Writes a paste as the child expects it now, and moves the view to the
    /// live screen. See [`paste_to_bytes`].
    ///
    /// # Errors
    ///
    /// Those of [`Pane::write`].
    pub fn write_paste(&mut self, text: &str) -> Result<(), PtyError>;

    /// The latest writes to this child, oldest first, at most 64. Query
    /// replies are not among them.
    #[must_use]
    pub fn recent_writes(&self) -> Vec<PaneWriteRecord>;
}
```

| # | Rule |
| --- | --- |
| W1 | The queue holds sequences, not bytes. The writer finishes one before it looks at the next. |
| W2 | A key, a paste, a forwarded mouse event and a query reply are each a sequence of one write with no wait. Typed during a sequence, they arrive after it. |
| W3 | Settle time is waited in the writer's thread, never in the caller's. A shutdown or an exit interrupts it. |
| W4 | An empty sequence does nothing. An empty write still waits its settle time. |
| W5 | When the child ends with writes waiting, they are dropped and `take_error` returns `WritesDropped`. |
| W6 | A failed write drops the rest of the queue. `take_error` returns `Write` with the cause. |
| W7 | The queue has no limit in the crate. A child that stops reading blocks only the writer's thread. |

What the writer does next is a pure function of the queue and `now`, so
pacing is tested with made-up times.

### Keys

```rust
/// What the child asked its terminal for.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PaneModes {
    /// Arrow keys, Home and End are sent as `SS3` (`DECCKM`).
    pub is_application_cursor: bool,
    /// Pastes are marked (mode 2004).
    pub is_bracketed_paste: bool,
}

/// The bytes a terminal sends for `key`. `None` for a key release and for a
/// key that has no bytes. The app can then handle the key itself.
#[must_use]
pub fn key_to_bytes(key: &KeyEvent, modes: PaneModes) -> Option<Vec<u8>>;
```

The encoding is xterm's. `m` is 1, plus 1 for Shift, 2 for Alt and 4 for
Control.

| Key | Plain | With modifiers |
| --- | --- | --- |
| A character | Its UTF-8 | Alt puts `ESC` first. Shift with a lowercase ASCII letter sends the capital. |
| Control with a character | `a` to `z`: 1 to 26. Space, `@`, `2`: 0. `[`, `3`: 27. `\`, `4`: 28. `]`, `5`: 29. `^`, `~`, `6`: 30. `_`, `/`, `7`: 31. `?`, `8`: 127. | Alt puts `ESC` first. Any other character is `None`. |
| Enter | `CR` | Alt: `ESC CR`. Shift and Control change nothing. |
| Tab, BackTab | `HT`, `CSI Z` | Shift+Tab: `CSI Z`. Alt puts `ESC` first. |
| Backspace | 127 | Control: 8. Alt puts `ESC` first. |
| Escape | `ESC` | Alt: `ESC ESC` |
| Up, Down, Right, Left, Home, End | `CSI` and `A` `B` `C` `D` `H` `F`, or `SS3` in application cursor mode | `CSI 1 ; m` and the letter, in both modes |
| Keypad 5 without Num Lock | `CSI E`, or `SS3 E` in application cursor mode | `CSI 1 ; m E` |
| Insert, Delete, PageUp, PageDown | `CSI 2 ~`, `3`, `5`, `6` | `CSI n ; m ~` |
| F1 to F4 | `SS3` and `P` `Q` `R` `S` | `CSI 1 ; m` and the letter |
| F5 to F12 | `CSI n ~` with 15, 17, 18, 19, 20, 21, 23, 24 | `CSI n ; m ~` |
| F13 to F20 | `CSI n ~` with 25, 26, 28, 29, 31, 32, 33, 34 | `CSI n ; m ~` |
| Null | 0 | The same |
| F21 and up, lock, media and modifier keys, Print Screen, Pause, Menu | `None` | `None` |

- crossterm reads the control bytes 28 to 31 as Control with `4` to `7`, which
  is why digits are in the table.
- A key with Super, Hyper or Meta is `None`. Typing its letter would turn an
  app shortcut into text.
- On Windows, AltGr arrives as Control with Alt. There, Control+Alt with a
  character that is not an ASCII letter, a digit or a space sends the
  character itself, so `@`, `{` and `€` can be typed on a German keyboard. The
  rule is a parameter of a private function, so it is tested everywhere.
- A repeat is a press. Application keypad mode is ignored: crossterm reports
  keypad digits as characters, and they are sent as such.

### Paste

```rust
/// The bytes a terminal sends for a paste.
///
/// Line breaks become `CR`: `CRLF`, `LF` and a lone `CR` each count as one.
/// Tabs stay. Every other control character is removed, C1 included. When
/// `modes` has bracketed paste, the text goes between `CSI 200 ~` and
/// `CSI 201 ~`, and nothing in it can end the paste early.
///
/// Empty when nothing is left to paste.
#[must_use]
pub fn paste_to_bytes(text: &str, modes: PaneModes) -> Vec<u8>;
```

Removing the escape character is what keeps a paste closed: a marker inside
the text arrives as the harmless characters `[201~`. Without bracketed paste a
line break is the Enter key, as in any terminal. For a coding agent, where that
would submit each line, the agent crate types a line break the agent's
composer accepts.

## Environment

```rust
/// Which variables a child gets.
#[derive(Clone, PartialEq, Eq)]
pub struct PaneEnvironment { /* private */ }

/// Shows the kind and how many names, prefixes and variables were given.
impl fmt::Debug for PaneEnvironment { /* ... */ }

/// The same as [`PaneEnvironment::cleared`].
impl Default for PaneEnvironment { /* ... */ }

impl PaneEnvironment {
    /// Nothing but the platform's default names: see
    /// [`DEFAULT_ENVIRONMENT_NAMES`].
    #[must_use]
    pub fn cleared() -> Self;

    /// Everything the app has. Secrets included, so an app asks for it by
    /// name, and leaves variables out with
    /// [`PaneEnvironment::with_excluded_names`].
    #[must_use]
    pub fn inherited() -> Self;

    /// Lets more names through. Changes nothing when inherited.
    #[must_use]
    pub fn with_allowed_names<I>(self, names: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<OsString>;

    /// Lets through every name that starts with one of these. An empty prefix
    /// is ignored. Changes nothing when inherited.
    #[must_use]
    pub fn with_allowed_prefixes<I>(self, prefixes: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<OsString>;

    /// Keeps these names out, even when they are allowed.
    #[must_use]
    pub fn with_excluded_names<I>(self, names: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<OsString>;

    /// Sets a variable. Wins over everything else, and the last value given
    /// for a name wins.
    #[must_use]
    pub fn with_variable(self, name: impl Into<OsString>, value: impl Into<OsString>) -> Self;

    /// The child's variables when the app has `parent`. Pure, sorted by name.
    /// `spawn` calls it with the process's own environment.
    #[must_use]
    pub fn resolve<I>(&self, parent: I) -> Vec<(OsString, OsString)>
    where
        I: IntoIterator<Item = (OsString, OsString)>;
}

/// What a cleared environment lets through on this platform.
pub const DEFAULT_ENVIRONMENT_NAMES: &[&str];
/// The prefixes it lets through on this platform.
pub const DEFAULT_ENVIRONMENT_PREFIXES: &[&str];
```

| | macOS and Linux | Windows |
| --- | --- | --- |
| Names | `HOME`, `PATH`, `SHELL`, `LANG`, `USER`, `TMPDIR` | `SystemRoot`, `PATH`, `PATHEXT`, `COMSPEC`, `USERPROFILE`, `APPDATA`, `LOCALAPPDATA`, `TEMP`, `TMP`, `USERNAME` |
| Prefixes | `LC_` | none |
| Always set | `TERM=xterm-256color` | nothing |
| Names compare | Exactly | Ignoring ASCII case |

- `TERM` describes the pane, not the terminal the app runs in, so the app's
  own value never reaches the child in either mode. `with_variable` can still
  change it.
- `portable-pty` adds `SHELL` on Unix even when it was left out. That is
  documented, not fought.
- The child gets exactly the resolved list. On Windows the crate clears what
  `portable-pty` would add from the registry.
- `NUL` in a name, a value or an argument is `Unsupported`. So is `=` in a
  name or an empty name.

## The screen

```rust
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

/// One cell of a screen.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaneCell<'a> {
    /// Its text. Empty for a blank cell.
    pub text: &'a str,
    /// Its colors and attributes.
    pub style: Style,
    /// The cells it covers: 1, or 2 for a wide character, or 0 for the second
    /// half of one.
    pub columns: u16,
}

impl<'a> PaneCell<'a> {
    #[must_use]
    pub const fn new(text: &'a str, style: Style, columns: u16) -> Self;
}

impl Pane {
    /// Reads the screen. Output waits meanwhile, so copy what you need and
    /// return. Calling this pane from inside `read` can wait forever.
    pub fn with_screen<R>(&self, read: impl FnOnce(&dyn PaneScreen) -> R) -> R;

    /// The live screen as text, wherever the user has scrolled.
    #[must_use]
    pub fn live_text(&self) -> String;

    /// What the child asked for. All `false` while no child runs.
    #[must_use]
    pub fn modes(&self) -> PaneModes;

    /// Grows each time output of the current child has reached the screen.
    /// Compare it with the value you saw last: to redraw, or to clear a
    /// selection. The app's own text does not count.
    #[must_use]
    pub fn output_count(&self) -> u64;

    /// Writes the app's own text below what is there, on a fresh row, with
    /// its styles. Control characters are removed.
    pub fn write_to_screen(&mut self, text: &Text<'_>);

    /// Changes the colors a child is told about.
    pub fn set_colors(&mut self, colors: PaneColors);

    /// The size, in cells.
    #[must_use]
    pub fn size(&self) -> Size;

    /// Changes the size of the screen and tells the child. `false` when the
    /// size was already this one, so it can be called on every frame. Less
    /// than 2 columns or 1 row counts as 2 and 1.
    ///
    /// # Errors
    ///
    /// [`PtyError::Resize`] when the child could not be told.
    pub fn resize(&mut self, size: Size) -> Result<bool, PtyError>;

    /// Moves the view. Negative is toward the oldest row. Returns the rows
    /// moved, 0 on the alternate screen.
    pub fn scroll_by(&mut self, rows: i32) -> i32;
    /// Moves the view to the oldest row kept.
    pub fn scroll_to_start(&mut self);
    /// Moves the view to the live screen.
    pub fn scroll_to_end(&mut self);
    /// The rows a page key moves: one less than the height, at least 1.
    #[must_use]
    pub fn page_rows(&self) -> u16;
}
```

- **The view stays put.** While it is scrolled back, new output does not move
  what the user reads. Typing and pasting return it to the live screen.
  `write` does not, since a queued prompt is not the user typing.
- **Smallest size.** `vt100` subtracts 1 and 2 from rows and columns without a
  check, so a zero size, or a wide character in one column, would panic inside
  the reader's thread. The limit is applied in one function.
- **Order of a resize.** The screen changes first, then the child is told,
  outside the screen's lock. On Windows, telling the console can wait for
  output to be read, and the reader needs that lock.
- **App text and half a sequence.** If the child's output stopped in the middle
  of an escape sequence or a character, app text waits until that ends, or
  until the child does. Written at once, it would corrupt both.
- **A new child in the same screen.** The rows and the history stay. The
  alternate screen is left, and modes, styles, the scroll region and any half
  sequence are reset. The next output starts on a fresh row.
- **A poisoned lock is used as it is.** The screen holds text, and showing
  slightly wrong text is better than ending the app.

### Queries

Some programs ask their terminal a question at startup and wait. The pane is
their terminal, so it answers.

| Question | Answer |
| --- | --- |
| `CSI 6 n` | `CSI row ; column R`, from 1: where the cursor was when the question came |
| `CSI c`, `CSI 0 c` | `CSI ? 62 ; c` |
| `OSC 10 ; ?` ended by `BEL` or `ST` | `OSC 10 ; rgb:RRRR/GGGG/BBBB ST` from `PaneColors::foreground`, or nothing |
| `OSC 11 ; ?` ended by `BEL` or `ST` | The same, from `PaneColors::background` |
| Anything else | Nothing |

- The scanner is a small state machine over the output. It keeps its place
  between reads, so a question may arrive in any number of pieces. It holds at
  most 32 bytes of an unfinished sequence, however long that sequence gets.
- Output up to and including the question is applied to the screen before the
  answer is built, so the position is the right one.
- At most 64 answers wait to be written. A child that asks without reading
  gets no more.
- Position reports cannot be turned off: the Windows console asks one when it
  starts and shows nothing until it is answered.
- On Windows, questions about colors stay in the console and are never seen.

## Shutdown

```rust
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

impl Default for ShutdownSettings { /* the defaults above */ }

impl ShutdownSettings {
    /// The longest a shutdown can block.
    #[must_use]
    pub const fn budget(&self) -> Duration;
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

| Stage | macOS and Linux | Windows |
| --- | --- | --- |
| Hang up | `SIGHUP` to the process group | The pseudo-console is closed, which tells every attached process to end |
| Terminate | `SIGTERM` to the group | Nothing more is sent. The time is the console's. |
| Kill | `SIGKILL` to the group | The child is terminated |
| Finished when | The child's exit was seen, and no live member of its group is left | The child's exit was seen, and the console's output ended |

A stage ends as soon as everything is finished. A second call after
`ShutdownIncomplete` starts again at the first stage with the whole budget.
Writes that still wait when it starts are dropped (rule W5).

### Unix: never signal a stranger

A process id, and so a group id, can be given to a new process once the old
one is collected and its group is empty. The order prevents that:

1. The observer sees the exit with `waitid` and `WNOWAIT`, which leaves the
   ended child in place. Its id stays taken.
2. While any member of its group is alive, the child stays uncollected and the
   group can be signalled safely. The observer looks again every 15 ms during a
   shutdown, and otherwise less and less often, down to once a second.
3. Only when the group is empty is the child collected. After that the crate
   never signals that id again.

The check, once the child's exit was seen:

| Signal 0 to the group | macOS | Linux |
| --- | --- | --- |
| Says "no such process" | Empty | Empty |
| Says "not permitted" | Empty: only the ended child is left | Not empty: a member belongs to another user |
| Succeeds | Not empty | Undecided: Linux says so for an ended child too. `/proc` decides: empty when no process in the group is alive. |

Before the exit was seen, no answer counts as empty. Any other failure of the
check is not an empty group either. A group id of 0 or 1 is never signalled. On
macOS a last member that runs as another user looks like an empty group, and
the docs say so.

### `Unknown`

`Unknown` means the observer could not learn the state. A shutdown from there
still sends its signals, since the child is still uncollected, but it succeeds
only on the evidence in the table above, never because `Unknown` was the last
answer. No code in the crate treats it as an exit.

### Windows

- Closing the console can wait until all output has been read, so it happens
  on a thread of its own while the reader keeps reading.
- The console reports its end by ending the output. That is the evidence that
  no attached process is left, since Windows has no group to ask.
- `portable-pty` reports success and failure of a kill the wrong way round.
  The crate ignores that answer and waits for the exit.

### Dropping a pane

A drop does the same with less patience: hang up, wait up to 50 ms, kill the
group. It never blocks longer than that. Collecting is left to the observer's
thread. On Windows the console is closed on its thread, and the child is
terminated after the same 50 ms.

A process that started its own session, or detached from the console, has left
the pane on purpose. Neither a shutdown nor a drop looks for it, and the docs
say so.

## Supervision

Pure decisions about a child that ended. No clock, no process, no pane.

```rust
/// When a child counts as started, and what follows an ordinary end.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SupervisorSettings {
    /// How long a child must be seen running to count as started. Default: 5 s.
    pub startup_grace: Duration,
    /// Whether a started child that ended is started again. Default: `false`.
    pub should_relaunch: bool,
}

impl Default for SupervisorSettings { /* the defaults above */ }

/// Watches one pane. `Id` names a conversation that can be resumed. An app
/// that resumes nothing uses `()`.
#[derive(Debug, Clone)]
pub struct PaneSupervisor<Id> { /* private */ }

impl<Id: Clone + Eq + Hash> PaneSupervisor<Id> {
    #[must_use]
    pub fn new(settings: SupervisorSettings) -> Self;

    /// A child was started. `resumed` is the conversation it was asked to
    /// continue.
    pub fn note_spawned(&mut self, resumed: Option<Id>, now: Instant);

    /// Something was submitted to the child. From here on its output can hold
    /// the user's own words, so no refusal is believed.
    pub fn note_submitted(&mut self);

    /// The app ended the child itself. There is nothing to decide.
    pub fn note_stopped(&mut self);

    /// What to do now. Each end is reported once. `is_refusal_proven` says
    /// that something besides the exit shows the child refused to resume.
    pub fn observe(
        &mut self,
        status: Option<&PaneStatus>,
        is_refusal_proven: bool,
        now: Instant,
    ) -> Option<PaneEnding<Id>>;

    /// When a starting child will count as started.
    #[must_use]
    pub fn next_deadline(&self) -> Option<Instant>;

    /// Remembers that `id` cannot be resumed.
    pub fn refuse(&mut self, id: Id);

    /// Whether `id` was refused before.
    #[must_use]
    pub fn was_refused(&self, id: &Id) -> bool;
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
}
```

| State | Status | Decision |
| --- | --- | --- |
| Starting | `Running` for the whole grace | None: it is started now |
| Starting | Ended with success | `Close` |
| Starting | Failed, was resuming, refusal proven, nothing submitted | `RelaunchFresh` |
| Starting | Failed, anything else | `StartupFailed` |
| Started | Ended | `Relaunch` or `Close`, by the setting |
| Any | `Unknown`, or no child | None |

An early failure alone never means a refusal, or a broken installation would
throw away every saved conversation. A child that fails at startup is never
started again by itself, so nothing loops.

## Drawing

```rust
/// Draws a pane's screen. The state receives where the cursor goes.
#[derive(Debug, Clone)]
pub struct PaneView<'a> { /* private */ }

impl<'a> PaneView<'a> {
    #[must_use]
    pub const fn new(pane: &'a Pane) -> Self;

    /// Whether the pane has the keyboard. Default: `false`. Only a focused
    /// pane with a running child gets a cursor.
    #[must_use]
    pub const fn focused(self, is_focused: bool) -> Self;

    /// Drawn instead of the screen before the first child.
    #[must_use]
    pub fn dormant_text(self, text: impl Into<Text<'a>>) -> Self;

    /// Drawn instead of the screen once the child has ended. Without it, the
    /// last screen stays.
    #[must_use]
    pub fn ended_text(self, text: impl Into<Text<'a>>) -> Self;
}

impl StatefulWidget for PaneView<'_> {
    type State = PaneViewState;
}

/// What the last drawing produced.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PaneViewState { /* private */ }

impl PaneViewState {
    /// Where the app puts the real cursor, with `Frame::set_cursor_position`.
    /// `None` when there should be none.
    #[must_use]
    pub const fn cursor(&self) -> Option<Position>;
}
```

- One lock covers the cells and the cursor, so they belong together. Only the
  part of the screen that fits the area is drawn.
- `tui-term` draws with its own cursor turned off. Both apps draw that block
  and the real cursor today, on top of each other.
- **Every cell goes through `text_to_portable`**, one cell at a time: a cluster
  that `vt100` spread over several cells, such as a flag, is rewritten in its
  parts.
- **A cell never changes its width.** A rewrite narrower than the cell is
  padded with a space, and a wider one is replaced by spaces. The cell behind a
  wide character is left blank. A wide character cut by the area's right edge
  is drawn as a space.
- The child's colors are drawn as they are. Themes and `NO_COLOR` apply to the
  app's own text, which arrives styled.
- Placeholders are wrapped to the area from its top left, and are never shown
  for `Unknown`. The crate has no wording of its own.
- Drawing does not resize. An app calls `Pane::resize` with the pane's area
  before it draws.

## Mouse

Behind `mouse`.

```rust
/// A pane as something the mouse can select in.
///
/// Holds the screen while it exists: make one for each controller call, and
/// drop it before the next use of the pane.
pub struct PaneSurface<'a> { /* private */ }

impl Pane {
    /// The surface for this pane, drawn at its current scroll position.
    #[must_use]
    pub fn surface(&mut self) -> PaneSurface<'_>;
}

impl PaneSurface<'_> {
    /// The same surface for a pane whose child never gets the mouse, whatever
    /// it asks for.
    #[must_use]
    pub fn selection_only(self) -> Self;
}

impl SelectableSurface for PaneSurface<'_> { /* over Vt100Surface */ }
```

- It wraps `ratatui_mouse::Vt100Surface` and adds two rules: `pane_request` is
  `None` while no child runs, so an ended pane can still be selected in, and
  `None` for `selection_only`.
- `MouseOutcome::Forward { bytes, .. }` goes to the child with
  `pane.write([PaneWrite::new(bytes)])`. It does not move the view.
- After `spawn`, an app calls `MouseController::forget_target` for the pane: a
  gesture meant for the old child must not reach the new one.
- `surface` borrows the pane mutably, so the compiler rules out using the pane
  while its screen is held.
- When output should clear a selection is the app's choice, made with
  `output_count`.

## A `.cmd` or `.bat` on Windows

Many command-line tools on Windows are installed as a small `.cmd` script that
passes `%*` on to a program. Only `cmd.exe` can run it, with its own quoting.
The quoting is measured in [`../terminals.md`](../terminals.md), but that
measurement wrote the command line itself. `portable-pty` does not allow that:
it quotes every argument it is given, which destroys quotes meant for
`cmd.exe`.

So the command line does not travel as an argument:

1. The program is found, and its extension is `.cmd` or `.bat`.
2. The crate builds the line: the script's path and each argument in double
   quotes, backslashes doubled before a quote and at the end, a quote inside an
   argument as `"\^^^""`.
3. The line goes into the child's environment as `AVANDAR_TUI_PTY_COMMAND`.
4. `portable-pty` starts `System32\cmd.exe` under `SystemRoot`, with `/D`,
   `/V:OFF`, `/S`, `/C` and `%AVANDAR_TUI_PTY_COMMAND%`. None of these has a
   space or a quote, so nothing is added to them.

`cmd.exe` replaces the variable once and does not look for variables in the
result, so a percent sign needs no escaping here. `/V:OFF` keeps `!` literal
even where the registry turned delayed expansion on.

| Argument | Result |
| --- | --- |
| Empty, spaces, quotes, `%NAME%`, `!`, `^`, `&`, `\|`, `<`, `>`, parentheses, a trailing backslash | Arrives as given |
| A line break or a `NUL` | `Unsupported`. `cmd.exe` cannot carry one, and dropping it would change the text silently. |
| Text that is not valid Unicode | `Unsupported` |
| A line over 8,191 UTF-16 units | `Unsupported`: that is where `cmd.exe` stops |

The variable is visible to the child, which already has the same text as its
arguments. This route is the first [pending proof](#pending-proofs).

## Errors

```rust
/// What went wrong with a pane. No variant and no message holds a program, an
/// argument, a directory, a variable or typed text.
#[non_exhaustive]
#[derive(Debug)]
pub enum PtyError {
    /// The system gave no pseudo-terminal.
    OpenTerminal { source: Option<io::Error> },
    /// The directory to start in does not exist or is not a directory.
    MissingDirectory,
    /// The program is not in the child's `PATH`, or not at the path given.
    ProgramNotFound,
    /// The program was found and could not be started.
    Spawn { source: Option<io::Error> },
    /// An earlier child, or something it started, may still be alive.
    StillRunning,
    /// There is no child to write to.
    NotRunning,
    /// The child ended while writes were waiting.
    WritesDropped {
        /// How many never reached it.
        count: usize,
    },
    /// Reading the child's output failed.
    Read { source: io::Error },
    /// Writing to the child failed.
    Write { source: io::Error },
    /// The child could not be told its new size.
    Resize { source: Option<io::Error> },
    /// The budget ended and a process may still be alive.
    ShutdownIncomplete,
    /// This platform cannot do it.
    Unsupported {
        /// What, in a few words.
        what: &'static str,
    },
}

impl fmt::Display for PtyError { /* one sentence each */ }
impl std::error::Error for PtyError { /* `source` where there is one */ }
```

`portable-pty` reports failures as text, and on Windows that text contains the
whole command line. The crate keeps the system's error when there is one
underneath, and drops the text. That is why some sources are optional.

`take_error` returns `Read`, `Write` and `WritesDropped`. The end of a child's
output is not an error.

## Example programs

Both follow the rules in [`../testing.md`](../testing.md): `--log <path>` with
one JSON object per line, a `ready` line and `<path>.ready` once the modes are
written, a documented key to exit and one to panic, and no clock in decisions.

### `echo_input`

A child that records what reaches it. It lands in `m7-pty-pane`, because the
real-child tests need it.

| Option | Does |
| --- | --- |
| `--modes <list>` | Asks for any of `bracketed-paste`, `application-cursor`, `mouse`, `alternate` before `ready` |
| `--ask` | Sends each query, one of them in two writes, and logs the answers |
| `--connect <address>` | Holds a connection open for as long as it lives, so a test sees the moment it ends |
| `--spawn-child` | Starts a second `echo_input` in the same group, with the same address |
| `--exit <code>` | Ends at once |

- Its log holds its arguments, the names of its variables, its size at the
  start and after each change, and every read as hexadecimal.
- It shows the last bytes on its screen too, for a person.
- Ctrl+D ends it. Ctrl+\ panics.
- On Windows a program gets key and mouse records from the console, not bytes.
  There it logs the crossterm events, and tests compare those.

### `pane_lab`

One pane in a frame with a status line, and `echo_input` beside the lab's own
file as the default child.

| Option | Does |
| --- | --- |
| `--log <path>` | The log |
| `--writes <path>` | A file of writes. One JSON object per line: `{"settle_ms":400,"hex":"0d"}` |
| `--child <program> [arguments]` | The child. Everything after it belongs to the child. |
| `--inherit` | Gives the child the lab's whole environment |

Every key goes to the child except Ctrl+], which makes the next key a command.
On macOS and Linux crossterm reports it as Control with `5`, so the lab takes
both.

| Key | Command |
| --- | --- |
| `q` | Shut down, log the report, exit |
| `!` | Panic |
| `w` | Queue the file of writes as one sequence |
| `r` | Shut down and start the child again in the same screen |
| `k` | Shut down and stay |
| `t` | Write a line of app text into the screen |
| `m` | Switch between the full surface and `selection_only` |
| PageUp, PageDown, Home, End | Scroll |
| Ctrl+] | Send Ctrl+] itself |

It logs each outer event, the bytes made from it, every sequence it queued,
every `PaneWriteRecord` with its milliseconds since the log began, status
changes with the process id, sizes, errors and shutdown reports. In the harness
the lab is one file, `rig/xterm/src/labs/pane_lab.mjs`.

## Test plan

Every wait is for a log line, a status, an output count or the end of a
connection, with a time limit that only means failure. Tests find `echo_input`
in the build's `examples` directory.

### Layer 1: `cargo test` on macOS, Linux and Windows

| Area | Proves |
| --- | --- |
| Keys | Every row of the table, every modifier, both cursor modes, releases, Super, AltGr on and off. |
| Paste | Three kinds of line break, tabs, C0, C1 and `DEL`, a marker inside the text in both forms, empty text, no marker without the mode |
| Environment | Both kinds, names, prefixes, exclusions, variables that win, Windows casing, `TERM`, sorted output |
| Lookup | A map of files: separators, relative entries, extensions in `PATHEXT` order, a name that already has one, a directory with the program's name |
| Command line for `cmd.exe` | Each row of its table through a simulated double pass, the length limit |
| Queries | Each question split at every byte, two in one read, one after a cursor move, a sequence of 1 MB that never ends, more than 64 unanswered |
| Queue | With made-up times: order, waits, an interrupted wait, keys behind a sequence, W1 to W7 |
| Screen | 0 by 0, 1 by 1 and wide characters at the edge never panic. Random bytes and random sizes never panic. App text held back behind half a sequence. |
| Respawn | A reader of a replaced child, fed late output by the test, changes nothing |
| Drawing | `TestBackend` buffers: wide characters, each cluster in `terminals.md` whose width differs, an area smaller and larger than the screen, both placeholders, the cursor in each state |
| Supervision | Every row of its table, each end reported once |
| Redaction | A marker as every argument, value and typed byte never shows in the `Debug` of a pane, a command or an environment, nor in the `Debug` of a `PaneWrite`, nor in the `Debug` or `Display` of any error |
| Shutdown plan | The stage for every combination of exit, group check and elapsed time. `Unknown` never finishes one. |

With real children, on all three platforms:

| Area | Proves |
| --- | --- |
| Lifecycle | A start, an exit code, a second child in the same screen with the first one's rows above it, `StillRunning`, a missing directory, a missing program |
| Input | A sequence with a wait and a key typed during it arrive in order. The wait is checked on `recent_writes`. A child that ends early gives `WritesDropped`, then `NotRunning`. |
| Size | `echo_input` logs the new size. An unchanged size returns `false` and logs nothing. |
| Shutdown | Every connection ends: the child, and one it started. The report names the stage. |
| Drop | The same connections end after a plain drop |

Only on Unix: a child started through `sh` with the hang-up and terminate
signals ignored (`trap "" HUP TERM; exec "$0" "$@"`) reaches the kill stage. A
child that ended while its own child lives stays uncollected, checked with
`waitid`. A child ended by a signal reports it. `ShutdownIncomplete` and the
second call that succeeds are tested with scripted group checks: with a real
child they would be a race.

Only on Windows: the pending proofs, and a `.cmd` in a directory with a space
in its name that passes `%*` to `echo_input`, with each row of the table.

### Layer 2: cross-target lint

Both platform branches of `child`, `observer`, `shutdown` and `cmd_shim` lint
for the Windows and Linux targets. CI checks no features, `mouse`, and all.

### Layers 3, 4, 6 and 7: `pane_lab`

Layer 3 runs all of these, layer 4 runs them through tmux with both
configurations, layer 6 through iTerm2, and layer 7 on Windows.

| # | Scenario | Asserts |
| --- | --- | --- |
| P1 | Letters, Ctrl+C, arrows, Home, F5, Ctrl+Right | `echo_input` logs the bytes in the table |
| P2 | Arrows with `application-cursor` | `SS3` forms |
| P3 | A paste of two lines, with and without `bracketed-paste` | One marked paste, or two lines typed |
| P4 | `--ask` | Each answer arrives, the split one too |
| P5 | The window changes size | The child logs the new size, once |
| P6 | Clicks, a drag and the wheel with `mouse` | The child logs forwarded bytes at the pane's own coordinates |
| P7 | A drag without `mouse`, and with the lab's `m` | A selection, and nothing in the child's log |
| P8 | `--writes` with a 400 ms wait, and a key typed meanwhile | Two records at least 400 ms apart, then the key |
| P9 | `r` | The first child's rows are still there, the second logs `ready` |
| P10 | `q` and `!` | Every connection ends, and the outer terminal's modes are back |

- On Windows P1, P2, P3 and P6 compare events, as `echo_input` logs them, and
  the bytes are asserted in the lab's log.
- The outer terminal may keep some keys and mouse gestures to itself.
  [`../terminals.md`](../terminals.md) lists them, and those cases are left out
  there.
- The agent crate drives the same lab with its own child and file of writes.
- Whether scrolling feels right is a person's check before a release.

## First adoptions

### `m7-dif-panes`

| Goes away in dif | Replaced by |
| --- | --- |
| `src/pty_pane.rs` | `Pane`. The command stays `$SHELL -ic`. |
| Its list of cleared Git variables, as code | The same list, given to `PaneEnvironment::inherited().with_excluded_names(...)` |
| `render_pane` in `src/tui/draw.rs`, and its text for an ended session | `PaneView` with `ended_text`. The words stay dif's. |
| `key_to_bytes` in `src/tui/keymap.rs` | `Pane::write_key` |
| Escape codes in the status lines of `src/tui/app/llm.rs` and `src/tui/change_alert.rs` | Styled text for `write_to_screen` |
| The kill and respawn in `src/tui/app/review_surface.rs` | `shutdown`, then `spawn`. The wait for the server's port stays between them. |
| The surfaces in `src/tui/app/select/surfaces.rs` | `Pane::surface`, with `selection_only` for the log pane |
| Scrolling in `src/tui/app/scroll.rs` | The pane's four scroll methods |

It also turns on the terminal guard's paste step and forwards pastes with
`write_paste`. `send_prompt_to_pty` stays until `m8-dif-agent` and writes a
`PaneWrite` sequence in place of its thread.

What changes for a user of dif: a pasted text of several lines no longer
submits at each one, function keys and modified arrows work, and closing dif
ends programs that ignored a hang-up.

### `m13-brain-pane`

| Goes away in brain | Replaced by |
| --- | --- |
| `src/pty_pane.rs` and `src/pty_pane/shutdown.rs` | `Pane` and its shutdown, with the same stages and times |
| Its list of variables | `PaneEnvironment::cleared()` with brain's extra names and prefixes: `LOGNAME`, `SSH_AUTH_SOCK`, the four `XDG_*_HOME` names, each agent's prefix |
| `key_to_bytes` in `src/tui/keymap.rs` | `Pane::write_key`, and `write_paste` for pastes |
| `src/tui/app_brain/launch/arrival.rs` | `PaneSupervisor`, with the proof brain already computes |
| The terminal part of `src/tui/draw/brain_panel.rs` | `PaneView`. "Starting…" and "unavailable" stay brain's. |

brain's agent controller, its grants and its checks around a start keep their
shape. What changes: a multi-line paste arrives as one, a started session whose
state is `Unknown` no longer closes its pane, dropping a pane ends its whole
group, and failed reads and writes are reported.

### The agent crate's `pty` feature

| Its need | Met by |
| --- | --- |
| P1 write type and status | `PaneWrite`, `PaneStatus`, `PaneExit::is_success`, `PaneExit::code` |
| P2 a sized pane before and between children | `PaneSettings::size`, `Pane::new`, `Pane::spawn` |
| P3 program, arguments, directory, environment, `Send` | `PaneCommand`. A test asserts that `Pane` is `Send`. |
| P4 lookup and `.cmd` | `Pane::spawn` and `PtyError::Unsupported` |
| P5 both environments | `PaneEnvironment` and its `with_` methods |
| P6 one unit per call | `Pane::write`, `PtyError::NotRunning` |
| P7 shutdown | `Pane::shutdown`, `PtyError::ShutdownIncomplete` |
| P8 the rest of its trait | `resize`, the four scroll methods, `live_text`, `child_pid` |
| P9 bracketed paste | `Pane::modes().is_bracketed_paste`. On Windows it depends on a pending proof. |
| P10 the lab | `--child`, `--writes`, and write times from `recent_writes` |

## Pending proofs

In this order, the first tasks of `m7-pty-pane`, on the Windows runner. Each
answer goes into [`../terminals.md`](../terminals.md).

| # | Proof | If it fails |
| --- | --- | --- |
| 1 | A child's request for bracketed paste reaches the pane through the Windows console, and the markers reach the child | `is_bracketed_paste` stays `false` there. A paste is typed, a line break as Enter. The agent crate types its prompts by its own rule for that case. |
| 2 | A `.cmd` started through the environment variable gets every argument in the table | Arguments with white space, quotes or any of ``% ! ^ & \| < > ( )`` are `Unsupported` for a `.cmd`. The rest still work, and the agent spec lists the failing ones. |
| 3 | After the console is closed, the end of its output means that no attached process is left | The child is terminated as well before a shutdown reports success, and a process it started is documented as possibly surviving. The tasks crate's job object is the design to look at next. |
| 4 | A child's requests for the mouse and for application cursor keys reach the pane | Without the first, the mouse selects and is never forwarded. The second has no effect there: the console translates arrow keys itself. |
| 5 | The default Windows names are enough to start a `.cmd` that runs a program from `PATH` | The missing name joins the list here and in `architecture.md` |

Proof 1 uses `echo_input --modes`, which writes the request itself, because
crossterm refuses to on Windows. Measured before this spec, on macOS and
Linux: `waitid` with `WNOWAIT` sees an exit without collecting it, and the
answers in the group table for a group with only its ended child left.

## Decisions made in this spec

| Decision | Rejected | Why |
| --- | --- | --- |
| `status` is an `Option` | A `NotStarted` variant | The shared enum has three variants, and "never started" is a fact about the pane |
| One `spawn`, no resolved launch type | A public `prepare` step | Everything an app must check is in the command it built. A resolved type would show its values. |
| No shell mode | `PaneCommand::from_shell_line` | Two crates would then choose shell flags |
| Shutdown blocks within its budget | A state to poll | `Pane` is `Send`, so an app that must keep drawing runs it on a thread. A half-finished shutdown is one more state to get wrong. |
| `write_key` and `write_paste`, not `handle_` | The handler names | A handler never sends to a child. Here sending is the point, and the name says so. |
| Output is a counter | A flag that reading clears, or a callback | Redrawing and clearing a selection both ask, and neither may use up the other's answer |
| App text is ratatui `Text` | A string of escape codes | It cannot turn on a mode or move the cursor in the child's screen |
| A key without bytes returns `None` | Sending the bare letter | Cmd+C must not type a `c` |
| Shift+Enter is Enter | `ESC CR` | A terminal does that, and which line break a composer takes is the agent crate's knowledge |
| Write times are kept for the last 64 writes | A log callback | Pacing is checked on the writer's own clock, and bytes stay out of it |
| Query replies wait their turn in the queue | Overtaking a waiting sequence | An answer in the middle of a paste would corrupt it |
| `rustix` watches, `nix` signals | `kqueue` through `nix` on macOS | A child that ended before the watch began would lose its exit code |
| The `.cmd` line travels in the child's environment | A temporary script file | Nothing to write, protect or delete |
| The directory is not in the error | Naming it | The app knows what it asked for, and errors end up in logs |
| Colors without a value go unanswered | White on black | A wrong answer makes a child unreadable, and brain can still pass those two |

## Open questions

None blocks a slice. The recommendation is what the plans use.

1. **Should a dropped pane wait longer than 50 ms before it kills?** A child
   that saves on hang-up may need more. *Recommendation: no.* An app that cares
   calls `shutdown`, which gives a full second before the kill.
2. **Should `NO_COLOR` be in the default names?** A cleared environment hides
   the user's wish from the child. *Recommendation: not in the first release.*
   The list is the one in `architecture.md`, and an app adds a name in one
   line.
3. **Should a child's window title be readable?** Neither app shows it.
   *Recommendation: wait for one that does.* Adding a method breaks nothing.
4. **Should other questions be answered, such as `CSI 5 n`?**
   *Recommendation: only when a child is seen waiting for one.*
