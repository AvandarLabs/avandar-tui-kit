# `avandar-tui-pty` spec

A child program in a pane of a ratatui app: start it, type to it, draw it,
scroll it, select in it, and end it with nothing left behind unnoticed.

It follows [`architecture.md`](architecture.md) for conventions and
[`roadmap.md`](roadmap.md) for the signatures crates share.
[`../terminals.md`](../terminals.md) is the source of every claim about a
terminal. The first two apps are dif (`AvandarLabs/avandar`, paths below are
under its `apps/difit-wrapper/`) and brain (`jpsyx/brain`). The third user is
the `pty` feature of [`avandar-tui-agent.md`](avandar-tui-agent.md).

## Goals

1. **A child sees a real terminal.** Keys, pastes, sizes, colors and answers
   to its questions arrive as a terminal would send them.
2. **Input is never mixed up, and its fate is known.** Two sequences never
   interleave, each write waits its own settle time, and a tracked sequence
   always gets a result.
3. **Nothing is left behind unnoticed.** Ending a pane ends the child and what
   it started on its terminal. Success needs evidence. Anything else is an
   error that can be tried again.
4. **Nothing leaks.** By default a child gets a short list of variables.
   Arguments, values and typed text never show in `Debug` or in an error.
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
- Starting a process that should outlive the app. That is
  [another pattern](avandar-tui-tasks.md#detached-processes), and a pane never
  counts or signals such a process.
- Unix systems other than macOS and Linux. `spawn` returns `Unsupported` there.

## What makes it different

| Alternative | What it covers | What is missing for this job |
| --- | --- | --- |
| `portable-pty` | Opens a pseudo-terminal and starts a child on every platform | No screen, no pacing, no cleanup beyond the child, and a missing directory silently becomes the home directory |
| `vt100` | Turns output into a screen | No process, no answers to queries, and it panics on some zero sizes |
| `tui-term` | Draws a `vt100` screen in ratatui | Drawing only, and each cell as it is: joined characters would need a second pass over all of them |
| `ratatui-mouse` | Selection and mouse forwarding | Needs a surface to work on |

The README says this plainly: an app that only runs a command and shows its
output needs `avandar-tui-tasks`, not this crate.

## Dependencies and features

| Dependency | When | Why |
| --- | --- | --- |
| `ratatui`, `crossterm` | always | Cells, styles, text and the key event |
| `avandar-tui-widgets`, no features | always | `style`: widths and the portable-text rewrite |
| `unicode-segmentation` | always, private | Finds the characters that take several cells |
| `vt100` 0.16 | always, private | The emulator |
| `portable-pty` 0.9 | always, private, from `m7-pty-pane` | Pseudo-terminals and ConPTY |
| `rustix` 1 with `process` | Unix, private, from `m7-pty-pane` | Every direct system call: seeing an exit without collecting it, a process's session, testing and signalling a group |
| `win32job` 2.1 | Windows, private, from `m7-pty-pane` | A job object, with no `unsafe` in this repository |
| `ratatui-mouse` with `vt100` | `mouse` | The surface |

- `nix` is no direct dependency. Version 0.28, which `portable-pty` brings,
  cannot see an exit without collecting it on macOS.
- `win32job` is under MIT or Apache-2.0 and names no minimum Rust version. The
  `windows` crate below it, 0.62, names 1.82. `rustix` names 1.65. CI builds the
  crate at the workspace's 1.88 with every feature.
- The labs also use `avandar-tui-term` for the outer terminal, and on Windows
  `crossterm_winapi`, which crossterm already brings.

One feature, `mouse`, and no default. No public signature names a type of
`vt100`, `portable-pty`, `rustix` or `win32job`.

The crate has `publish = false` and is not in the umbrella until
`m7-pty-render` has passed the full matrix. That slice then adds
`avandar_tui_kit::pty` behind `pty`, and lets `mouse` with `pty` turn on
`avandar-tui-pty/mouse`.

## Modules

Every item is re-exported from the crate root. Files stay under 400 lines and
functions under 45.

```text
crates/avandar-tui-pty/
├── src/
│   ├── lib.rs             docs, re-exports
│   ├── error.rs           PtyError                                  encoding
│   ├── env.rs             PaneEnvironment                           encoding
│   ├── env/defaults.rs    the lists per platform                    encoding
│   ├── keys.rs            key_to_bytes                              encoding
│   ├── paste.rs           paste_to_bytes                            encoding
│   ├── screen.rs          PaneScreen, PaneCell, PaneModes           encoding
│   ├── screen/emulator.rs the only file that feeds vt100            encoding
│   ├── screen/clusters.rs characters that take several cells        encoding
│   ├── screen/scanner.rs  cuts output into whole pieces, finds the
│   │                      questions                                 encoding
│   ├── screen/view.rs     the emulator's screen as a PaneScreen     encoding
│   ├── screen/app_text.rs the app's text as output                  encoding
│   ├── queries.rs         PaneColors, the questions, their replies  encoding
│   ├── status.rs          PaneStatus, PaneExit                      encoding
│   ├── supervise.rs       PaneSupervisor                            encoding
│   ├── lookup.rs          PATH, PATHEXT, a program's kind           encoding
│   ├── lookup/cmd_shim.rs the cmd.exe line                          encoding
│   ├── lookup/windows_programs.rs  extensions, scripts and program
│   │                      headers, compiled on Windows and in tests encoding
│   ├── pane.rs            Pane: state, spawn, status, errors        pane
│   ├── pane/
│   │   ├── threads.rs     the three threads and what they get       pane
│   │   ├── launch.rs      from a command to what the system is asked pane
│   │   ├── terminal.rs    the app's end of the terminal             pane
│   │   ├── shared.rs      screen and queue under their locks        pane
│   │   ├── writes.rs      PaneWrite and what becomes of it          pane
│   │   ├── input.rs       Pane: writes, results, write_key, _paste  pane
│   │   ├── view.rs        Pane: size, scrolling, screen, app text   pane
│   │   ├── settings.rs    PaneSettings                              pane
│   │   ├── command.rs     PaneCommand                               pane
│   │   ├── child.rs       the only file that calls portable-pty     pane
│   │   ├── child/windows.rs  into the jobs before the first answer  pane
│   │   ├── reader.rs      reader thread                             pane
│   │   ├── queue.rs       what the writer does next, pure           pane
│   │   ├── writer.rs      writer thread                             pane
│   │   └── observer.rs    the observer thread                       pane
│   ├── shutdown.rs        settings, report, the stage plan, pure    pane
│   ├── shutdown/ownership.rs  the one lock                          pane
│   ├── shutdown/ownership/stages.rs  shutdown, drop, observer       pane
│   ├── shutdown/system.rs what a platform must be able to do        pane
│   ├── shutdown/unix.rs   signals and sessions                      pane
│   ├── shutdown/unix/process_list.rs  with ps.rs and proc_files.rs  pane
│   ├── shutdown/windows.rs    the jobs and the console              pane
│   ├── render.rs          PaneView                                  render
│   ├── render/cells.rs    the screen's cells in a buffer            render
│   ├── surface.rs         PaneSurface, behind `mouse`               render
│   └── surface/rows.rs    copies of the rows around a point         render
├── examples/
│   ├── echo_input/        the child of the tests and the lab        pane
│   └── pane_lab/          main, args, app, draw, log, session       pane, render
└── tests/                 lifecycle, input, shutdown, unix, support/
```

The crate's prose is `docs/pty.md`, and each slice writes its part. What the
Windows proofs measure about the console goes into
[`../terminals.md`](../terminals.md), in the order the roadmap gives.

## Slices

| Slice | Lands | Needs | Proved in |
| --- | --- | --- | --- |
| `m7-pty-encoding` | The crate, with the files marked `encoding`. No child is started and nothing is written to a terminal. | `m4-style` | Layers 1 and 2 |
| `m7-pty-pane` | [The Windows proofs](#windows-proofs), then the files marked `pane`, `echo_input`, and a minimal `pane_lab` that shows the screen as plain rows | `m7-pty-encoding`, `m3-term-labs` | Layers 1, 2, and its [scenarios](#scenarios) in every configuration they name |
| `m7-pty-render` | `PaneView`, `PaneSurface`, the remaining scenarios, the umbrella's features. The crate can be published from here on. | `m7-pty-pane` | The full matrix: every scenario again |
| `m7-dif-panes`, `m13-brain-pane` | [The adoptions](#first-adoptions) | `m7-pty-render` and each app's slice before it | The app's own suite |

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
    pub fn spawn(&mut self, command: &PaneCommand) -> Result<(), PtyError>;

    /// What is known about the latest child. `None` before the first one.
    #[must_use]
    pub fn status(&self) -> Option<PaneStatus>;

    /// The latest child's process id, for as long as the pane owns it.
    #[must_use]
    pub fn child_pid(&self) -> Option<u32>;

    /// The oldest failure a background thread met and nobody has taken yet.
    /// At most one of each kind is kept per child.
    pub fn take_error(&mut self) -> Option<PtyError>;

    /// Ends the child and everything it left on its terminal, in stages, and
    /// confirms it. Blocks for at most the budget in [`ShutdownSettings`] and
    /// 100 ms. `Ok` at once when there is nothing to end.
    ///
    /// # Errors
    ///
    /// - [`PtyError::StillRunning`] when a process is still alive after the
    ///   last stage. The pane still owns the child: call this again.
    /// - [`PtyError::CleanupUncertain`] when the system gave no clear answer.
    ///   The same holds.
    /// - [`PtyError::ChildLost`] when something else collected the child.
    ///   Calling again changes nothing.
    pub fn shutdown(&mut self) -> Result<ShutdownReport, PtyError>;

    /// Ends the pane as a drop does, for a caller that still wants to know
    /// what became of its writes. Says nothing about processes: for that, call
    /// [`Pane::shutdown`] first.
    pub fn close(self) -> Vec<WriteResult>;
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
    /// How long after its start a child may still ask for bracketed paste
    /// before a paste is typed without it. Default: 5 s.
    pub bracketed_paste_wait: Duration,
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
    /// An end with this exit code or signal.
    #[must_use]
    pub const fn new(code: Option<u32>, signal: Option<i32>) -> Self;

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
[platform row](architecture.md#platform-policy) is finding the program and
running a `.cmd`.

For `m7-pty-pane`, resolve the child directory to an absolute path before
looking up the program. Return `MissingDirectory` if it remains relative,
including drive-relative paths on Windows.

`spawn` checks the directory and finds the program itself, because
`portable-pty` replaces a missing directory with the home directory and
reports a missing program only as text. The search reads the `PATH` the child
will have, skips empty and relative entries, and hands an absolute path on. On
Windows it tries the name as given when it has an extension, then each
extension in `PATHEXT` (`.COM;.EXE;.BAT;.CMD` if no extension is supplied or usable). There it also reads
in the file's header whether the program is one for a console. One that is not,
or whose header cannot be read, is `Unsupported`:
[containment](#windows-a-job-before-the-first-instruction) depends on it.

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
| Writer | Waits out each settle time, then writes | Nothing the child left is alive |
| Observer | Sees the exit without collecting it, then waits until nothing is left, then collects. After a drop it goes on as the [reaper](#dropping-a-pane). | The child is collected or lost |

- Each child has its own three threads and its own queue. Nothing is shared
  between two children but the screen.
- The reader checks, under the screen's lock, that its child is still the
  latest one. A replaced child's reader drops what it read and ends.
- No call joins a thread without a time limit.
- The writer is kept until nothing is left. On Unix, `portable-pty` types a
  newline and an end-of-file when its writer is dropped, and a program that is
  still alive would take that newline as the user's Enter.
- An app must not collect children it did not start. If something else collects
  a pane's child, that child is `Lost`.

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

impl fmt::Debug for PaneWrite { /* ... */ }

impl PaneWrite {
    /// A write with no wait.
    #[must_use]
    pub fn new(bytes: impl Into<Vec<u8>>) -> Self;
}

/// Names one tracked sequence. Counts up within one pane, across all its
/// children: a new child never brings an old number back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WriteId(/* private */);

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

impl Pane {
    /// Queues writes that nobody waits for, as one sequence, and returns at
    /// once. Nothing written later lands between them. Does not move the view.
    ///
    /// # Errors
    ///
    /// [`PtyError::NotRunning`] when there is no child to write to. Nothing
    /// was queued.
    pub fn write(&mut self, writes: &[PaneWrite]) -> Result<(), PtyError>;

    /// Queues one sequence and names it, so its result can be told apart.
    ///
    /// # Errors
    ///
    /// Those of [`Pane::write`]. Then there is no result to wait for.
    pub fn write_tracked(&mut self, writes: &[PaneWrite]) -> Result<WriteId, PtyError>;

    /// Results since the last call, in the order they were queued. Those of
    /// earlier children are among them until they are taken.
    pub fn take_write_results(&mut self) -> Vec<WriteResult>;

    /// Writes a key as the child expects it now, and moves the view to the
    /// live screen. `false` for a key that has no bytes: see [`key_to_bytes`].
    ///
    /// # Errors
    ///
    /// Those of [`Pane::write`].
    pub fn write_key(&mut self, key: &KeyEvent) -> Result<bool, PtyError>;

    /// Queues a paste, and moves the view to the live screen. Its form is
    /// chosen when its turn comes: see [Paste](#paste).
    ///
    /// # Errors
    ///
    /// Those of [`Pane::write`].
    pub fn write_paste(&mut self, text: &str) -> Result<(), PtyError>;

    /// Until when a paste waits for the child to ask for bracketed paste.
    /// `None` once it asked, once the wait is over, and without a child.
    #[must_use]
    pub fn bracketed_paste_deadline(&self, now: Instant) -> Option<Instant>;

    /// The latest writes to this child, oldest first, at most 64. Query
    /// replies are not among them.
    #[must_use]
    pub fn recent_writes(&self) -> Vec<PaneWriteRecord>;
}
```

| # | Rule |
| --- | --- |
| W1 | The queue holds sequences, not bytes. The writer finishes one before it looks at the next. |
| W2 | A key, a paste, a forwarded mouse event and a query reply are each a sequence of one write with no settle time. Typed during a sequence, they arrive after it. |
| W3 | Settle time is waited in the writer's thread, never in the caller's. The child's end, a shutdown and a drop interrupt it at once. |
| W4 | An empty tracked sequence is `Written` when its turn comes. An empty write still waits its settle time. |
| W5 | Every tracked sequence gets exactly one result, whatever happens to the child or the pane. |
| W6 | A failed write settles its own sequence, and every sequence behind it as `NotSent`. `take_error` returns `Write` with the cause. |
| W7 | Untracked sequences that did not get through are counted, and `take_error` returns `WritesDropped`. |
| W8 | The queue has no limit in the crate. A child that stops reading blocks only the writer's thread. |

The reader of an older child goes on reading and drops what it reads, so its
output never reaches the next child's screen. The crate's own answers to a
child's questions never count as dropped writes.

Queued, written and read are three different facts. The crate reports the
first two. It never claims the third.

| When the child ends, or a shutdown, a close or a drop begins | Result |
| --- | --- |
| The sequence is still in the queue | `NotSent` |
| It waits for its first settle time | `NotSent` |
| It waits for a later one | `PartlySent` |
| A write was handed to the system and has not come back | `PartlySent`: nobody can say how much was taken |
| Its last write came back complete | `Written` |

A result waits until it is taken: after the child has ended, after a shutdown,
and after the next child was started. After a drop nobody can ask, so an app
that needs the results calls `close`, which settles every sequence and returns
them.

What the writer does next is a pure function of the queue, the child's modes
and `now`, so pacing is tested with made-up times.

The pane has no settle time of its own. How long a prompt and the key that
submits it are kept apart, 400 ms in both apps, is a value its caller puts in
the second `PaneWrite`.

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
the text arrives as the harmless characters `[201~`.

A program asks for bracketed paste when its input line is ready, which can be a
while after its start. So a paste that comes to the front of the queue:

| The child | The paste |
| --- | --- |
| Has asked | Goes out marked, at once |
| Has not asked, and started less than `bracketed_paste_wait` ago | Waits. What was typed after it waits behind it. |
| Asks during that wait | Goes out marked, at that moment |
| Has not asked when the wait ends, or any time later | Is typed: no markers, and a line break is the Enter key, as in any terminal |

The wait is counted once, from the child's start, so a program that never asks
delays only pastes made in its first seconds. An app whose child is a coding
agent, where typed line breaks would submit each line, sends the text through
the agent crate, which has a line break the agent's input accepts.
`bracketed_paste_deadline` and `modes` tell such a caller the same facts.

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

    /// Inherits the parent environment, including secrets, subject to the
    /// pane’s reserved names and [`PaneEnvironment::with_excluded_names`].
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

/// What a cleared environment lets through on this platform. A name that is
/// empty or has `=` never passes, and neither does the app's own `TERM`.
pub const DEFAULT_ENVIRONMENT_NAMES: &[&str];
/// The prefixes it lets through: none, on every platform. An app adds its own
/// with [`PaneEnvironment::with_allowed_prefixes`].
pub const DEFAULT_ENVIRONMENT_PREFIXES: &[&str];
```

| | macOS and Linux | Windows |
| --- | --- | --- |
| Names | `HOME`, `PATH`, `SHELL`, `LANG`, `LC_ALL`, `LC_COLLATE`, `LC_CTYPE`, `LC_MESSAGES`, `LC_MONETARY`, `LC_NUMERIC`, `LC_TIME`, `LC_ADDRESS`, `LC_IDENTIFICATION`, `LC_MEASUREMENT`, `LC_NAME`, `LC_PAPER`, `LC_TELEPHONE`, `USER`, `TMPDIR` | `SystemRoot`, `PATH`, `PATHEXT`, `COMSPEC`, `USERPROFILE`, `APPDATA`, `LOCALAPPDATA`, `TEMP`, `TMP`, `USERNAME` |
| Prefixes | none | none |
| Always set | `TERM=xterm-256color` | nothing |
| Names compare | Exactly | Ignoring ASCII case |

- `TERM` describes the pane, not the terminal the app runs in, so the app's
  own value never reaches the child in either mode. `with_variable` can still
  change it.
- A child is told about the pane, not the outer terminal, and only the standard
  locale variables pass by default. Another name that starts with `LC_`, such
  as `LC_TERMINAL`, passes only when the app allows it.
- `portable-pty` adds `SHELL` on Unix even when it was left out. The
  docs say so.
- In `m7-pty-pane`, `resolve` leaves out parent names beginning with
  `AVANDAR_TUI_PTY_` in either mode, even when allowed explicitly.
  Apply the platform comparison above. Values the app sets with
  `with_variable` still take precedence. A launch replaces only the
  transport names it actually uses.
- On Windows start with the resolved list, clear registry additions and
  apply the script rules below when applicable. Descendants can inherit
  the resulting values.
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

impl fmt::Debug for PaneCell<'_> { /* ... */ }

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

    /// Changes the screen size and tells the child. Returns `false` for
    /// an unchanged size with no pending notification. Less
    /// than 2 columns or 2 rows counts as 2.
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
  check, so a zero size, a wide character in one column, or a line that wraps on
  a screen of one row would panic inside the reader's thread. So the smallest
  screen is 2 by 2, applied in one function. A pane one row high shows the row
  with the cursor.
- **Order of a resize.** The screen changes first, then the child is told,
  outside the screen's lock. On Windows, telling the console can wait for
  output to be read, and the reader needs that lock. If notification
  fails, keep it pending for this child. Retry even on an equal size.
  Once it succeeds, the next equal size returns `false` without another
  notification. A new child never inherits this pending work.
- **Narrowing across a wide character.** Check the new edge on live rows of
  both grids, including the one hidden by mode 47 or 1049. Clear only a wide
  lead whose second cell would be cut off. Use a temporary decoder with the
  same screen for the grid switches and absolute row and column commands.
  Restore the active grid and scrollback before resizing. Keep the child's
  decoder, styles, origin mode, scroll region and saved cursors intact.
  With no cut, the last retained column and cursors follow ordinary resizing.
- **App text and half a sequence.** If the child's output stopped in the middle
  of an escape sequence or a character, that half stays in the scanner and never
  reaches the emulator. So app text and a new size may come at any time, and the
  rest of the sequence is applied after them.
- **A new child in the same screen.** The rows and the history stay. The
  alternate screen is left, and modes, styles, the scroll region and any half
  sequence are reset. The next output starts on a fresh row.
- **A poisoned lock is used as it is.** The screen holds text, and showing
  slightly wrong text is better than ending the app.

### Characters that take several cells

`vt100` gives every code point its own cells and adds what takes no cell to the
cell before. What a reader sees as one character can therefore cover several
cells:

| Printed in 12 columns | Cells |
| --- | --- |
| `a👨‍👩‍👧b` | `a`, the man with a joiner (2), the woman with a joiner (2), the girl (2), `b` |
| `👍🏽x` | the thumb (2), the skin tone (2), `x` |
| `🏳️‍🌈x` | the flag with its joiner (1), the rainbow (2), `x` |
| `🇺🇸x` | two letters (1 each), `x` |

The child laid out its line for these cells or for others: that is between the
child and its terminal, and the pane never moves one. `clusters.rs` reads a row
as one line, across styles, and says which cells form one character. It goes on
to the next row when the first is wrapped into it, and also when a row ends in
a joiner and the next begins with an emoji. Drawing and copying both use it.

**Soft wraps.** `vt100` marks a row as wrapped only when its last cell is
filled. When a wide character does not fit in the last column, the column
stays empty and the mark is missing, so a copy would get a line break in the
middle of the text. The emulator file closes this gap: just before such a
character it puts U+10FFFE, which Unicode reserves as never being text, into
the empty column. That sets the mark, and the filler scrolls and disappears
with its row. A filler is blank in `PaneScreen`, in drawing and in every copied
text, and one printed by a child is dropped. Measured with `vt100` 0.16.2: with
the filler, the examples in [Copying](#copying) come back whole.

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
  most 256 bytes of an unfinished sequence, however long that sequence gets: one
  that sets 32 colors is longer than 32 bytes and must reach the emulator whole.
- The scanner drops titles, clipboard requests, hyperlinks, images, every other
  control string and the 8-bit control characters. Valid UTF-8 split between
  reads stays intact. A malformed or interrupted character, a literal U+FFFD
  or the three-column U+17D8 occupies one cell. `vt100` 0.16 skips U+FFFD,
  so the scanner sends the reserved U+FDD0 for that cell. `ScreenView`
  exposes U+FFFD, including for a child-supplied U+FDD0. The next character
  keeps its column. Drawing, snapshots and copying use the same conversion.
  U+10FFFE still denotes only the invisible wrap filler.
- Output up to and including the question is applied to the screen before the
  answer is built, so the position is the right one.
- At most 64 answers wait to be written. A child that asks without reading
  gets no more.
- Position and device reports cannot be turned off: the Windows console asks
  for both when it starts and holds the child until they are answered. The pane
  [uses that](#windows-a-job-before-the-first-instruction).
- On Windows, questions about colors stay in the console and are never seen.

## Process life

### What is known

| Knowledge | `PaneStatus` | The pane owns the child | Signals | `shutdown` |
| --- | --- | --- | --- | --- |
| Alive | `Running` | Yes | Allowed | Ends it |
| Ended and still ours: seen to exit, not collected | `Exited` | Yes | Allowed for what it left | Ends what it left |
| Uncertain: the system gave no answer | `Unknown` | Yes | Allowed | Tries. It succeeds only on new evidence. |
| Collected by the pane, with nothing left | `Exited` | No longer needed | Never again | `Ok` at once |
| Lost: something else collected it | `Lost` | No | Never again | `ChildLost` |

`Unknown` is never treated as an exit by any code in the crate. A lost child
has ended, but how, and what it left behind, cannot be found out any more:
its id may belong to a stranger. The pane then only closes its own end of the
terminal.

### What belongs to a pane

**macOS and Linux: every process in the child's session.** `portable-pty`
starts the child as the leader of a new session, whose id is the child's id.
The process group alone is not enough. An interactive shell gives each command
its own group, and dif starts its agent through one. Measured on macOS with
`zsh -ic` and `bash -ic` and on Linux with `bash -ic`: after a kill of the
shell's group, the group check says that nothing is left, while a command that
ignores the hang-up is still running.

**Windows: every process in the pane's job.** Nothing the child starts can
leave it, also not by detaching from the console. What a system service starts
on request, such as the task scheduler, was never the child's.

On Unix a process that starts a session of its own has left the pane on
purpose. It is not counted and not signalled, and the docs say so.

### One lock

One value holds what the pane owns: the child, whether it was seen to end, and
on Windows the jobs. It is behind one lock, and three things happen only while
holding it:

- sending a signal, or ending the job,
- looking for what is left,
- collecting the child, which gives the ownership up.

So a signal can never follow the collection. The observer waits for the exit
without the lock, since that wait collects nothing.

### macOS and Linux

A process id, and so a session and a group id, can be given to a new process
once the old one is collected and nothing uses the id. The order prevents a
signal to a stranger:

1. The observer sees the exit with `waitid` and `NOWAIT`, which leaves the ended
   child in place. Its id stays taken.
2. Before every signal, `waitid` is asked again without waiting. "No such
   child" means lost: nothing is sent, now or later.
3. A signal goes to the child's group and to every other group with a live
   member in the session. Such a group is checked against the session
   immediately before its signal. Between that check and the signal lies one
   system call: this is the only id the child's own does not protect.
4. The child is collected only on evidence that nothing is left.

A **look** answers "what is left?" with two sources:

| Source | macOS | Linux |
| --- | --- | --- |
| The process list | `/bin/ps -A -o pid=,pgid=,stat=` with an empty environment, and `getsid` for each process | `/proc/<pid>/stat`: state, group and session |
| The group test, signal 0 to the child's group | "Not permitted" means that no member can be signalled: only the ended child is left, or members of another user | Succeeds for an ended child alone, so it proves nothing |

For a complete Linux list require a readable session leader and PID 1.
For visibility across users, accept a different owner of PID 1 or an
effective UID of zero. Otherwise inspect the last mount for `/proc` in
`/proc/self/mounts`. Absent `hidepid`, `0`, `off`, `1` and `noaccess`
allow enumeration. For `2` or `invisible` require the mount's exempt
group (default 0) among the effective or supplementary groups and a
full identity map in `/proc/self/gid_map`. An unknown setting or missing
required evidence means uncertain. Only a vanished entry can be skipped.
An unreadable live entry or an expired deadline is uncertain even if
enumeration was allowed. The pane keeps the two looks and group check,
including after drop.

| What a look finds, once the child was seen to end | Means |
| --- | --- |
| The list has a live process in the session | Something is left |
| The list has none, twice in a row at least 15 ms apart, and the group test does not contradict it (on macOS, success would) | Nothing is left |
| The list cannot be read, cannot be understood, or takes longer than the look may: 100 ms, in a shutdown the rest of its stage, in a start one second, after a drop five seconds. Or it hides something: the child itself, or on Linux the system's first process. Or list and group test contradict each other. | Uncertain |

- So neither the "not permitted" of macOS nor the success of Linux is ever
  enough alone. The list also shows processes of other users.
- An ended process that nobody collected yet is not a live one.
- Two looks, because a list is not read in one instant: a process can start
  another one behind the reader's back and end.
- A look costs about 25 ms on macOS, measured, because of `ps`. The observer
  looks every 15 ms during a shutdown. Otherwise it looks less and less often,
  down to once in 5 seconds, and stops when the child is collected.
- An id of 0 or 1 is never signalled.

### Windows: a job before the first instruction

`portable-pty` starts the child itself, running, and cannot put it into a job at
birth. A process that the child starts before it is in the job would never be
in it. The time between is short, but a busy machine can stretch it, so it is
closed instead of hoped away:

1. `spawn` makes two jobs, an outer one with no limits and an inner one that
   ends its processes when its last handle closes.
2. `portable-pty` starts the child. The child connects to its console before
   any of its own code runs, and the console answers the first connection only
   after its terminal has answered two startup questions: the cursor position
   and the device attributes. `portable-pty` asks for that behavior.
3. The pane is that terminal, and it holds both answers back. It puts the child
   into the outer job, then into the inner one, and only then starts its reader,
   which answers.
4. If this was not done 500 ms after `spawn` began, or a job refuses, the child
   is ended and `spawn` returns `Contain`.

From then on everything the child starts is in both jobs, also what detaches
from the console.

The evidence for step 2 is the console's published source
(`microsoft/terminal`, `src/host/VtIo.cpp` and `src/server/IoDispatchers.cpp`):
up to 1.21 it waits without a limit, 1.22 waits up to 3 seconds and the current
one up to 1 second. The limit in step 4 stays below all of them. A program that
is not for a console never connects, and [lookup](#what-to-start) refuses it.
It is source, not a measurement: [Windows proof 1](#windows-proofs) measures it
on the runner, before any other code of that slice.

- **Nothing is left** means: the outer job counts no active process, and the
  child's exit was seen. The end of the console's output proves neither and is
  not used.
- The inner job exists because `win32job` has no call that ends a job.
  Closing its only handle does that, and the outer one can still be asked.
- If the app dies in any way, both handles close and the child ends with it. On
  Unix the terminal hangs up instead, and a process that ignores that lives on.
- Closing the console can wait until all output has been read, so it happens
  on a thread of its own while the reader keeps reading.
- `portable-pty` reports success and failure of a kill the wrong way round. The
  crate does not use that call.

### Stages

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
    /// The sum of the three.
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
| Hang up | `SIGHUP` to every group in the session | The pseudo-console is closed, which tells every attached process to end |
| Terminate | `SIGTERM` to every group that is left | Nothing more is sent. The time is the processes'. |
| Kill | `SIGKILL` to every group that is left, repeated at each look | The inner job is closed, which ends every process in it |

- A stage ends as soon as the child was seen to end and nothing is left.
- After the last stage there are two answers besides success. A live process
  is `StillRunning`. No usable answer is `CleanupUncertain`. Both keep the
  ownership, the writer and the observer.
- A second call starts again at the first stage with the whole budget. On
  Windows a closed console and a closed job stay closed, and the call waits for
  the evidence.
- Sequences that still wait when a shutdown starts are settled first
  ([Input](#input)).

### Dropping a pane

A drop is bounded: 250 ms at most. It makes no claim about success.

1. It settles the queue and closes the screen to the reader.
2. It hangs up, and waits up to 50 ms for the child and what it left.
3. It kills what is left. On Windows it closes the inner job. This happens
   before the drop returns, so it also holds for an app that exits next.
4. What cannot be confirmed by then goes to the reaper: the pane's observer,
   which keeps the ownership and the lock and goes on by the same rules. It
   looks, kills again what is still there, and collects at the end. It stops
   without a signal if the child is lost.

`close` does the same and returns the results of the writes. An app that wants
to know that nothing is left calls `shutdown` before either.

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
    /// Something else collected it, so how it ended is not known. Tell the
    /// user, and do not start it again by itself.
    Lost,
}
```

| State | Status | Decision |
| --- | --- | --- |
| Starting | `Running` for the whole grace | None: it is started now |
| Starting | Ended with success | `Close` |
| Starting | Failed, was resuming, refusal proven, nothing submitted | `RelaunchFresh` |
| Starting | Failed, anything else | `StartupFailed` |
| Started | Ended | `Relaunch` or `Close`, by the setting |
| Any | `Lost` | `Lost` |
| Any | `Unknown`, or no child | None: the pane stays open |

An early failure alone never means a refusal, or a broken installation would
throw away every saved conversation. A child that fails at startup is never
started again by itself, so nothing loops.

## Drawing

```rust
/// Draws a pane's screen. The state receives where the cursor goes.
#[derive(Clone)]
pub struct PaneView<'a> { /* private */ }

/// Shows the pane and whether it is focused, without any text.
impl fmt::Debug for PaneView<'_> { /* ... */ }

impl<'a> PaneView<'a> {
    #[must_use]
    pub const fn new(pane: &'a Pane) -> Self;

    /// Whether the pane has the keyboard. Default: `false`. Only a focused
    /// pane whose child may still run gets a cursor.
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
- The view draws the cells itself and paints no cursor. Both apps paint a block
  in every pane today, also below the real cursor. The terminal's own cursor
  alone shows where typing goes, so a pane without the focus has none.
- **Every cell stays where the child put it.** A character in one cell is
  drawn as `text_to_portable` makes it. If that is narrower than the cell, a
  space fills up. If it is wider, spaces replace it. The voiced mark of
  half-width katakana (U+FF9E, U+FF9F) is part of the character before it, so
  its cell is blank and a copy has it.
- Each cell is reset before it is drawn, so a default color is the terminal's.
  An area of one row shows the row with the cursor.
- **A joined family is drawn as its first person**, in that person's cells.
  The cells of the others are blank, in their own background color, also on the
  next row after a wrap. The same holds for every
  [character over several cells](#characters-that-take-several-cells) that
  `text_to_portable` changes: a technologist becomes the person, a skin tone and
  a rainbow become blank cells.
- Such a character that `text_to_portable` leaves alone is drawn cell by cell.
  That covers flags, and scripts whose letters use a joiner.
- A wide character cut by the area's right edge is drawn as a space.
- The child's colors are drawn as they are. Themes and `NO_COLOR` apply to the
  app's own text, which arrives styled.
- Placeholders are wrapped to the area from its top left, and are never shown
  for `Unknown`. The crate has no wording of its own.
- Drawing does not resize. An app calls `Pane::resize` with the pane's area
  before it draws.

## Mouse and copying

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
    pub const fn selection_only(self) -> Self;
}

impl SelectableSurface for PaneSurface<'_> { /* over Vt100Surface */ }
```

- `pane_request` is `None` when no child may run, so an ended pane can still be
  selected in, and `None` for `selection_only`. A child in the state `Unknown`
  may run.
- The surface counts rows from the top of the screen. A pane drawn in an area of
  one row may show another row there.
- `MouseOutcome::Forward { bytes, .. }` goes to the child with
  `pane.write(&[PaneWrite::new(bytes)])`. It does not move the view.
- After `spawn`, an app calls `MouseController::forget_target` for the pane: a
  gesture meant for the old child must not reach the new one.
- `surface` borrows the pane mutably, so the compiler rules out using the pane
  while its screen is held.
- When output should clear a selection is the app's choice, made with
  `output_count`.

### Copying

Copied text comes from the screen, never from what was drawn. The surface wraps
`ratatui_mouse::Vt100Surface` and changes two answers: `character_at` returns
the whole character, over all its cells and rows, and `text` widens its range
to whole characters and leaves out fillers.

| # | Child prints | Columns | Selected | Copied, exactly |
| --- | --- | --- | --- | --- |
| C1 | `a👨‍👩‍👧b` | 12 | The row | `a👨‍👩‍👧b` |
| C2 | `a👨‍👩‍👧b` | 12 | Each one of the family's six cells, one at a time | `👨‍👩‍👧` |
| C3 | `a👨‍👩‍👧b` | 12 | From the girl's cell to `b` | `👨‍👩‍👧b` |
| C4 | `abc👨‍👩‍👧b` | 6, wrapping inside the family | Both rows | `abc👨‍👩‍👧b` |
| C5 | `abc👨‍👩‍👧b` | 6 | The first cell of the second row, which is blank | `👨‍👩‍👧` |
| C6 | `abcde👨‍👩‍👧z` | 6, wrapping before the family | All rows | `abcde👨‍👩‍👧z` |
| C7 | `abc中文字z` | 6 | Both rows | `abc中文字z` |
| C8 | `abcde`, a line break, `中z` | 6 | Both rows | Two lines, as printed |
| C9 | `a👨‍👩‍👧b` with another color for each person | 12 | The row | `a👨‍👩‍👧b` |
| C10 | `👨‍👩‍👧👨‍👩‍👧` | 14 | The first cell | One family |
| C11 | `👩‍💻x`, `🏳️‍🌈x`, `👍🏽x`, `🇺🇸x`, `क्‍षx` | 12 | The row | Each as printed |
| C12 | C4 and ten more lines, scrolled back to it | 6 | Both rows | `abc👨‍👩‍👧b` |

These run at layer 1 on every platform, with the text fed to the emulator, and
C1, C4 and C6 again with a real child in the terminals.

## A `.cmd` or `.bat` on Windows

Many command-line tools on Windows are installed as a small `.cmd` script that
passes `%*` on to a program. Only `cmd.exe` can run it, with its own quoting.
The quoting is measured in [`../terminals.md`](../terminals.md), but that
measurement wrote the command line itself. `portable-pty` does not allow that:
it quotes every argument it is given, which destroys quotes meant for
`cmd.exe`.

For scripts, convert a verbatim local drive path to its ordinary
absolute form only when both identify the same object. Check both the
script and its working directory. Return `Unsupported` before spawning
for a lossy conversion or a working directory still beginning with `\\`.

Add `NoDefaultCurrentDirectoryInExePath=1` to a script's environment
only when the name is absent under Windows comparison. Preserve existing
values, including `0`. Its presence skips implicit current-directory
lookup in `cmd.exe`. An explicit `.\` or an entry in `PATH` still applies.
This default is inherited by descendants and does not apply to direct
native launches.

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
even where the registry turned delayed expansion on. These rules cover
delivery to the script. The script can reparse `%*`, including in
`set ARGS=%*`, or replace `!NAME!` if it enables delayed expansion.

| Argument | Result |
| --- | --- |
| Empty, spaces, `say "hello & world"`, `a\"b`, a trailing backslash, `%PATH%`, `100%`, `%1`, `!PATH!`, `^`, `&`, `\|`, `<`, `>`, `(`, `)`, CJK and emoji text, and one with all of them | Arrives as given |
| A line break or a `NUL` | `Unsupported`. `cmd.exe` cannot carry one, and dropping it would change the text silently. |
| Text that is not valid Unicode | `Unsupported` |
| A line over 8,191 UTF-16 units | `Unsupported`: that is where `cmd.exe` stops |

The variable is visible to the child, which already has the same text as its
arguments. This route is [Windows proof 4](#windows-proofs).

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
    /// The child could not be put under the pane's control in time. It was
    /// ended before it ran.
    Contain { source: Option<io::Error> },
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
    Read { source: io::Error },
    /// Writing to the child failed.
    Write { source: io::Error },
    /// The child could not be told its new size.
    Resize { source: Option<io::Error> },
    /// This platform cannot do it.
    Unsupported {
        /// What, in a few words.
        what: &'static str,
    },
}

impl fmt::Display for PtyError { /* one sentence each */ }
impl std::error::Error for PtyError { /* `source` where there is one */ }
```

| Returned by | Variants |
| --- | --- |
| `spawn` | The first five, `StillRunning`, `CleanupUncertain`, `Unsupported` |
| `shutdown` | `StillRunning`, `CleanupUncertain`, `ChildLost` |
| `write`, `write_tracked`, `write_key`, `write_paste` | `NotRunning` |
| `resize` | `Resize` |
| `take_error` | `Read`, `Write`, `WritesDropped` |

`portable-pty` reports failures as text, and on Windows that text contains the
whole command line. The crate keeps the system's error when there is one
underneath, and drops the text. That is why some sources are optional. The end
of a child's output is not an error.

### What is never printed

| Type | `Debug` shows |
| --- | --- |
| `Pane` | Status, size, counts of rows, output and waiting sequences |
| `PaneCommand` | How many arguments and variables |
| `PaneEnvironment` | Its kind, and how many names, prefixes and variables |
| `PaneWrite` | Its wait and its length |
| `PaneCell` | Its style and its columns |
| `PaneView` | Its pane, and whether it is focused |
| `PtyError`, also `Display` | The variant, its counts and the system's error |

Each has a test that puts a marker in every text it holds, formats it, and
finds no marker. The other types hold no text, except that a supervisor and its
`RelaunchFresh` show the app's own `Id` as that type shows itself.

`portable-pty` itself writes the command line to the `log` crate when Windows
refuses to start a program, and registry variables at the lowest level. This
crate cannot take that back. Its docs tell an app with a logger to turn the
target `portable_pty` off.

## Example programs

Both follow the rules in [`../testing.md`](../testing.md): `--log <path>` with
one JSON object per line, a `ready` line and `<path>.ready` once the modes are
written, a documented key to exit and one to panic, and no clock in decisions.

### `echo_input`

A child that records what reaches it, for the tests and the lab.

| Option | Does |
| --- | --- |
| `--modes <list>` | Asks for any of `bracketed-paste`, `application-cursor`, `mouse`, `alternate` before `ready` |
| `--ask` | Sends each query, one of them in two writes, and logs the answers |
| `--connect <address>` | Holds a connection open for as long as it lives, after sending its role and its process id. A test so sees the end of each process by itself. |
| `--as-grandchild <address>` | What a second `echo_input` is started with |
| `--spawn-child <how>` | First of all, starts a second `echo_input` with a connection of its own: `attached`, in its `own-group`, or `detached` from the console (Windows) |
| `--print <path>` | Prints a file |
| `--deaf` | Never reads |
| `--exit <code>` | Ends at once, or after its first read with `--exit-on-input` |

- Its log holds its arguments, the names of its variables, its size at the
  start and after each change, and every read as hexadecimal.
- It shows the last bytes on its screen too, for a person.
- Ctrl+D ends it. Ctrl+\ panics.
- On Windows it reads the way it was asked to: with `--modes` as a program that
  takes escape sequences, and otherwise as one that takes key events. It logs
  the bytes or the events.

### `pane_lab`

A status line and one pane below it, so that rows of the screen and rows of the
pane differ, with `echo_input` beside the lab's own file as the
default child. It uses the terminal crate for the outer terminal, so a paste
arrives as one there on every platform.

| Option | Does |
| --- | --- |
| `--log <path>` | The log |
| `--writes <path>` | A file of writes. One JSON object per line: `{"settle_ms":400,"hex":"0d"}` |
| `--paste-wait <ms>` | `bracketed_paste_wait` |
| `--inherit` | Gives the child the lab's whole environment |
| `--child <program> [arguments]` | The child. Everything after it belongs to the child. Its variable `PANE_LAB_CHILD_LOG` holds the path `<path of the log>.child-1`. |

Every key goes to the child except Ctrl+], which makes the next key a command.
On macOS and Linux crossterm reports it as Control with `5`, so the lab takes
both.

| Key | Command | From |
| --- | --- | --- |
| `q` | Shut down, log the report, exit | pane |
| `!` | Panic | pane |
| `w` | Queue the file of writes as one tracked sequence | pane |
| `r` | Shut down and start the child again in the same screen | pane |
| `s` | Start the child again without a shutdown, and log the answer | pane |
| `k` | Shut down and stay | pane |
| `d` | Drop the pane and make a new one | pane |
| `t` | Write a line of app text into the screen | pane |
| Ctrl+] | Send Ctrl+] itself | pane |
| `m` | Switch between the full surface and `selection_only` | render |
| `c` | Copy all visible rows into the log | render |
| `f` | Take the focus from the pane, or give it back | render |
| `p` | Ask the terminal where the cursor and each drawn mark are, and log that beside where the pane has them | render |
| PageUp, PageDown, Home, End | Scroll | render |

It logs each outer event, the bytes made from it, every queued sequence with
its id, every `PaneWriteRecord` with its milliseconds since the log began, every
`WriteResult`, status changes with the process id, sizes, errors and shutdown
reports. In `m7-pty-pane` it shows `PaneScreen::text` as plain rows.
`m7-pty-render` puts `PaneView` in that place.

The lab is described by `rig/xterm/src/labs/pane_lab.mjs`,
`rig/iterm2/driver/labs/pane_lab.py` and `rig/orca/labs/pane_lab.mjs`. No shared
list changes.

## Test plan

Every wait is for a log line, a status, an output count or the end of a
connection, with a time limit that only means failure. Tests find `echo_input`
in the build's `examples` directory.

### Layer 1, pure

| Area | Proves | Slice |
| --- | --- | --- |
| Keys | Every row of the table, every modifier, both cursor modes, releases, Super, AltGr on and off | encoding |
| Paste | Three kinds of line break, tabs, C0, C1 and `DEL`, a marker inside the text in both forms, empty text, no marker without the mode | encoding |
| Environment | Both kinds, names, prefixes, exclusions, variables that win, Windows casing, `TERM`, sorted output | encoding |
| Lookup | A map of files: separators, relative entries, extensions in `PATHEXT` order, a name that already has one, a directory with the program's name. File headers: console, not console, cut short, not a program. | encoding |
| Command line for `cmd.exe` | Each row of its table through a simulated double pass, the length limit | encoding |
| Queries | Each question split at every byte, two in one read, one after a cursor move, a sequence of 1 MB that never ends | encoding |
| Screen | 0 by 0, 1 by 1 and wide characters at the edge never panic. Random bytes and random sizes never panic. App text and a resize in the middle of a sequence. Fillers: set, scrolled away, printed by a child, never in any text. | encoding |
| Replacements | Feed `a\xffb`, `a\xe4\xb8b`, `a�b` and `a\u{17d8}b` at every byte split through the emulator. Read `a�b`, with `b` at column 2 counting from zero. The same cells appear in copies and drawings. | encoding, render |
| Narrowing | Cut a wide cell with either screen active or hidden. Erase, overwrite and delete at the edge, then read later output. Check a split command, origin-relative positioning, attributes, history, both cursors and an intact last column without a cut. | encoding |
| Characters over cells | Each row of their table, a wrap at each cell of a family, two families side by side, a cluster in several colors, scripts that use a joiner | encoding |
| Supervision | Every row of its table, each end reported once | encoding |
| Redaction | The marker test of each type in [the table](#what-is-never-printed) | with the type |
| Queue | With made-up times: order, waits, W1 to W8, each row of the result table, two overlapping tracked sequences with keys and a reply between them, each settled once and in order | pane |
| Paste wait | With made-up times: the child has asked, asks during the wait, never asks. Exactly at the end. Keys behind a waiting paste. The end of the child during the wait. | pane |
| Ownership | A scripted system: every combination of exit, list and group test. `Unknown` never ends a shutdown. Two looks are needed. After a loss or a collection no signal is sent, also when both race with a shutdown on another thread. `StillRunning`, `CleanupUncertain` and `ChildLost`, each followed by a second call. | pane |
| Drawing | `TestBackend` buffers: the characters over several cells with a neighbor on each side, an area smaller and larger than the screen, both placeholders, the cursor in each state | render |
| Copying | C1 to C12 | render |

### Layer 1, with real children on macOS, Linux and Windows

All in `m7-pty-pane`. "Root" and "grandchild" are always two connections, each
asserted by itself.

| Area | Proves |
| --- | --- |
| Lifecycle | A start, an exit code, a second child in the same screen with the first one's rows above it, `StillRunning`, a missing directory, a missing program |
| Writes | A sequence with a wait and a key typed during it arrive in order, and the wait shows in `recent_writes`. The child ends during the first settle time (`NotSent`) and during the second (`PartlySent`). The same for a shutdown and for `close`. A `--deaf` child and a write larger than its buffer: `PartlySent`. |
| Results over children | Results of the first child are still there after a shutdown and a second start. No id comes twice. |
| Paste wait | With 1000 ms, counted from the child's start: a child that never asks gets the plain form, one that asks late gets the marked one from then on |
| Size | `echo_input` logs the new size. An unchanged size returns `false` and logs nothing. |
| Normal exit, something left | The root ends, the grandchild keeps the terminal: `Exited`, then `StillRunning` from `spawn`, then a shutdown ends the grandchild |
| Terminate, drop, close | Root and grandchild end after each. After a drop the test only waits for the connections. |
| Retry | The first call's looks are made to find something left, so it returns `StillRunning`. The second call is real and succeeds. |

| Only on | Proves |
| --- | --- |
| macOS and Linux | `sh -ic` and `bash -ic` with a command that ignores the hang-up: it is in a group of its own, and ends. The same through `$SHELL -ic`, as dif starts it. |
| macOS and Linux | A child started with the hang-up and terminate signals ignored reaches the kill stage. One that ended by a signal reports it. An ended child stays uncollected while a grandchild lives, checked with `waitid`. A child the test collects itself is `Lost`, and nothing is signalled. |
| macOS | A look with only the ended child left: the group test answers "not permitted", and it is not taken as proof alone |
| Windows | The [proofs](#windows-proofs), and each row of the `.cmd` table, through the crate's own start with the least that can stand in for a pane. They come before `Pane`, so they are in `src/pane/child/tests/`. |

### Layer 2: cross-target lint

Both platform branches of `child`, `observer`, `shutdown` and `lookup` lint for
the Windows and Linux targets. CI checks no features, `mouse`, and all.

### Scenarios

| Set | Configurations |
| --- | --- |
| X | xterm.js on macOS and on Linux (layer 3) |
| T | The same through tmux, with its stock and its full configuration (layer 4) |
| O | Orca (layer 5) |
| I | iTerm2, alone and through tmux with both configurations (layer 6) |
| W | Windows, xterm.js through the console (layers 3 and 7) |

| # | Slice | Scenario | Asserts | Sets |
| --- | --- | --- | --- | --- |
| P1 | pane | Letters, Ctrl+C, arrows, Home, F5, Ctrl+Right (not in iTerm2, where macOS keeps Control with an arrow) | `echo_input` logs the bytes in the table | X T O I W |
| P2 | pane | Arrows with `application-cursor` | `SS3` forms. On Windows either form, and the report says which. | X T I W |
| P3 | pane | A paste of two lines, with `bracketed-paste` | One marked paste with both lines, and nothing outside the markers | X T O I W |
| P4 | pane | The same with a child that never asks, and `--paste-wait 1000`, 10 s in iTerm2, measured from the `start` record | Nothing until the wait is over, then both lines typed | X T O I W |
| P5 | pane | `--ask` | Each answer arrives, the split one too. On Windows only position and device: the console keeps the color questions. | X W |
| P6 | pane | The window changes size | The child logs the new size, once for each change of the window. Check the final size in iTerm2 after intermediate changes. On a height reduction keep the cursor row visible and append displaced rows once, in order, to history. Record the console's post-resize output on Windows. | X T I W |
| P7 | pane | `w` with a 400 ms wait, `w` again and a key typed meanwhile | The records of each sequence at least 400 ms apart, the second sequence after the first, the key last, two results `Written` | X W |
| P8 | pane | `w`, and the child ends during the wait | One `PartlySent`, one `NotSent` for the sequence behind it | X W |
| P9 | pane | `r` | The first child's rows are still there, the second logs `ready` | X W |
| P10 | pane | `q` and `!`, with a grandchild | Both connections end, and the outer terminal's modes are back | X T O I W |
| P11 | pane | The child exits, its grandchild stays. `s`, then `k`. | `StillRunning`, then a report, and the grandchild's connection ends | X W |
| P12 | pane | `d`, with a grandchild | Both connections end, and the lab goes on | X W |
| P13 | pane | Both shims of [proof 4](#windows-proofs), with every argument of the table | `echo_input` logs exactly those arguments | W |
| P14 | render | `--print` of families, wide text, flags and skin tones between marks. On Windows without flags: the console counts one as four cells. | Every mark is in the column the emulator gives it, and a family shows as its first person | X T O I W |
| P15 | render | Focus on and off, a hidden cursor, scrolled back | The real cursor is where the child's is, or off | X T O I W |
| P16 | render | Clicks, a drag and the wheel with `mouse` | The child logs forwarded bytes at the pane's own coordinates | X T I W |
| P17 | render | A drag without `mouse`, and with the lab's `m` | A selection, and nothing in the child's log | X T I W |
| P18 | render | `c` over a printed family: in a row, wrapped inside, wrapped before it | C1, C4 and C6, exactly | X T O I W |
| P19 | render | Page keys while output goes on | The view stays, and typing returns it | X T I W |

- Every scenario passes in all its sets before its slice lands.
  `m7-pty-render` runs P1 to P19 again.
- Where a terminal keeps a key or a gesture to itself, or a console does not
  pass an answer on, the scenario asserts what
  [`../terminals.md`](../terminals.md) measured for that configuration.
- On Windows P1 and P2 compare events, as `echo_input` logs them, and the bytes
  are asserted in the lab's log.
- Orca's command line sends keys and reads the screen but moves no pointer.
- The agent crate drives the same lab with its own child and files.
- Whether scrolling feels right is a person's check before a release.

## Windows proofs

Nothing here has run yet. Proofs 1 to 5 are the first tasks of `m7-pty-pane`,
in this order, and 6 and 7 the first of `m7-pty-render`, all on the Windows
runner. A proof that fails is answered with the next route, which is proved by
the same criterion. If no route meets it, that requirement is held: the slice
stops there, this spec is changed openly, and nothing claims the behavior.

| # | It has passed when | The next route |
| --- | --- | --- |
| 1, containment | `echo_input --spawn-child` starts its grandchild as its first act. In 200 starts in a row, and 200 more on a runner kept busy, both are in the outer job every time. A start that comes too late on the busy runner is refused, has run nothing and is started again. Under one in ten may be: the log says how many, and a person or an agent who reads it decides, because no test fails over the speed of a machine. With the assignment held back for 300 ms by the test, the child has run nothing until then. Held back for 600 ms, `spawn` returns `Contain` and no process is left. | The pane starts `cmd.exe`, which waits for a key (`pause`) before it starts the program. The pane presses it once the job holds `cmd.exe`. |
| 2, lifetime | Root and grandchild, each by its own connection, are gone and the outer job counts none, after: a normal exit of the root while an attached grandchild holds the console's stream, the same with a detached grandchild, a shutdown that needs the kill stage, a drop, a retried shutdown, and a kill of the app's process | The job of another library, or a small crate of our own with a reviewed safe interface |
| 3, paste | A child that asks for bracketed paste makes `modes` say so, and gets a paste of two lines as one start marker, both lines and one end marker. A child that never asks gets the lines typed after the wait. | The markers are sent as the key records the console asks for |
| 4, `.cmd` | Every row of the [table](#a-cmd-or-bat-on-windows) comes out as it says, through a one-line shim and through one that npm itself wrote, each found by its bare name and by its path, in a directory with a space in its name. After a shutdown neither `cmd.exe` nor the program below it is alive. | One variable per argument in the line |
| 5, variables | The default names are enough to start a `.cmd` that runs a program from `PATH` | The missing name joins the list here and in `architecture.md` |
| 6, modes | A child that asked for the mouse gets clicks, a drag and the wheel at its own coordinates. Arrow keys arrive as arrows with and without application cursor mode. | None is known: the console's own form for injected input has fields for a key and none for a pointer. Handing the mouse on is then held on Windows. `pane_request` is `None` there, so a drag selects and the wheel scrolls, and the docs say so. |
| 7, copying | C1, C4 and C6 come back exactly from what the console sends for a joined family | Rows the console broke at a joiner are joined from the start. If C6 comes back with a space, a single space in the last column before a wide character that wraps becomes a filler on Windows. A copy then loses one a child printed there itself. |

What is known before the runner: the console's published source passes on a
request for bracketed paste, and hands sequences it does not know to a program
that reads escape sequences. Step 2 of
[containment](#windows-a-job-before-the-first-instruction) rests on the same
source.

Measured for this spec, on macOS 15 and on Linux, with `rustix` 1.1 and
`portable-pty` 0.9: an exit is seen without being collected, with its code. The
group test answers as in the table of sources. A job of an interactive shell
survives a kill of the shell's group and is found and ended through the
session. A child collected elsewhere answers "no such child".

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
`PaneWrite` sequence in place of its thread, with the wait it has today.
`m8-dif-agent` makes that 400 ms.

What changes for a user of dif: a pasted text of several lines no longer
submits at each one, function keys and modified arrows work, an emoji family
no longer moves what follows it, copying one returns it whole, and closing dif
ends programs that ignored a hang-up, also those in a group of their own. The
[roadmap's list](roadmap.md#behavior-that-changes-on-purpose) has the rest: more
keys, where a paste goes, the one cursor, and where a failed start is reported.

### `m13-brain-pane`

| Goes away in brain | Replaced by |
| --- | --- |
| `src/pty_pane.rs` and `src/pty_pane/shutdown.rs` | `Pane` and its shutdown, with the same stages and times |
| Its list of variables | `PaneEnvironment::cleared()` with `LOGNAME`, `SSH_AUTH_SOCK` and the four `XDG_*_HOME` names. Add only the selected frontend's exact selector (`CLAUDE_CONFIG_DIR`, `CODEX_HOME` or none). Keep variables belonging to a running session out of a new one. |
| `key_to_bytes` in `src/tui/keymap.rs` | `Pane::write_key`, and `write_paste` for pastes |
| `src/tui/app_brain/launch/arrival.rs` | `PaneSupervisor`, with the proof brain already computes |
| The terminal part of `src/tui/draw/brain_panel.rs` | `PaneView`. "Starting…" and "unavailable" stay brain's. |

This slice turns on the guard's paste step, which `m13-brain-guard` left off,
because only now something can take a paste.

Carry the upgrade's screen checks through the switch. The panel and reply
snapshot show the same replacement and following column. A real program can
return to a retained alternate screen after a shrink and still produce a
reply. The toolkit owns the byte-split and hidden-grid cases.

brain's agent controller, its grants and its checks around a start keep their
shape. What changes: a multi-line paste arrives as one, a started session whose
state is `Unknown` no longer closes its pane, dropping a pane ends everything
in its session, failed reads and writes are reported, and the painted cursor
block is gone.

### The agent crate's `pty` feature

| Its need | Met by |
| --- | --- |
| P1 write type and status | `PaneWrite`, the four `PaneStatus` values, `PaneExit::is_success`, `PaneExit::code` |
| P2 a sized pane before and between children | `PaneSettings::size`, `Pane::new`, `Pane::spawn`, also after a lost child |
| P3 program, arguments, directory, environment, `Send` | `PaneCommand`. A test asserts that `Pane` is `Send`. |
| P4 lookup and `.cmd` | `Pane::spawn` and `PtyError::Unsupported` |
| P5 both environments | `PaneEnvironment` and its `with_` methods |
| P6 one unit per call, one result per tracked one | `Pane::write`, `write_tracked`, `take_write_results`, `PtyError::NotRunning`. Ids and results carry on across children. |
| P7 shutdown, and a start that comes too early | `Pane::shutdown`. `StillRunning` and `CleanupUncertain` from it and from `spawn` mean that a shutdown is due. `ChildLost` means that there is nothing left to wait for. |
| P8 the rest of its trait | `resize`, the four scroll methods, `live_text`, `child_pid` |
| P9 bracketed paste | `Pane::modes().is_bracketed_paste` |
| P10 the lab | `--child`, `--writes`, and write times from `recent_writes` |

## Decisions

### Made in this spec

| Decision | Rejected | Why |
| --- | --- | --- |
| A pane is a session on Unix | The child's process group | Measured: a job of an interactive shell is outside the group, and a group check then reports success with it alive |
| macOS asks `ps` | A crate for the process list | The one that offers it, `libproc`, generates its bindings at build time and needs a C toolchain for that. `ps` is always there and sees every user's processes. |
| The console's startup questions hold the child until its job does | Assigning first and looking for stray processes afterwards | A process that started another and ended cannot be traced back. Holding the child leaves no such time. |
| Two jobs, one inside the other | Closing one job and trusting it | Success needs an answer, and a closed job cannot be asked |
| A program that is not for a console is refused on Windows | Starting it uncontained | It never connects to the console, so it cannot be held |
| A lost child does not block the pane | Refusing the next start | The pane owns nothing any more, and nothing would ever change that |
| `close` returns results | A result nobody can read | After a drop there is nobody to ask |
| A write that has not come back is `PartlySent` | `NotSent` | A wrong "not sent" would send a prompt twice |
| A paste waits in the queue | An error while the child starts | Its place among the keys is kept, and the app needs no second path |
| A filler marks a wrap the emulator leaves unmarked | Copying a line break into the text | Measured for families and for any wide text |
| `status` is an `Option` | A `NotStarted` variant | "Never started" is a fact about the pane, not about a child |
| One `spawn`, no resolved launch type | A public `prepare` step | Everything an app must check is in the command it built. A resolved type would show its values. |
| No shell mode | `PaneCommand::from_shell_line` | Two crates would then choose shell flags |
| Shutdown blocks within its budget | A state to poll | `Pane` is `Send`, so an app that must keep drawing runs it on a thread |
| `write_key` and `write_paste`, not `handle_` | The handler names | A handler never sends to a child. Here sending is the point, and the name says so. |
| Output is a counter | A flag that reading clears, or a callback | Redrawing and clearing a selection both ask, and neither may use up the other's answer |
| App text is ratatui `Text` | A string of escape codes | It cannot turn on a mode or move the cursor in the child's screen |
| A key without bytes returns `None` | Sending the bare letter | Cmd+C must not type a `c` |
| Shift+Enter is Enter | `ESC CR` | A terminal does that, and which line break an agent takes is the agent crate's knowledge |
| Write times are kept for the last 64 writes | A log callback | Pacing is checked on the writer's own clock, and bytes stay out of it |
| Query replies wait their turn in the queue | Overtaking a waiting sequence | An answer in the middle of a paste would corrupt it |
| The standard locale variables are default names | The prefix `LC_` | Some terminals describe themselves in other names with that prefix, and a child is told about the pane |
| The `.cmd` line travels in the child's environment | A temporary script file | Nothing to write, protect or delete |
| The directory is not in the error | Naming it | The app knows what it asked for, and errors end up in logs |
| Colors without a value go unanswered | White on black | A wrong answer makes a child unreadable, and brain can still pass those two |

### Made for the user, not by them

| ID | What it settles here |
| --- | --- |
| [PX9](roadmap.md#made-for-the-user-not-by-them) | This crate has bounded query replies, a cleared and an inherited environment with name prefixes, and a staged shutdown that can be tried again and keeps an ended child uncollected until nothing it left is alive. |
| [PX10](roadmap.md#made-for-the-user-not-by-them) | `vt100` stays at 0.16, and the direct `nix` 0.28 it named for this crate is replaced by PX15. |
| [PX14](roadmap.md#made-for-the-user-not-by-them) | This crate's borders and its Rust floor of 1.88 are the basis for writing this spec, and its Windows proofs stay pending. |
| [PX15](roadmap.md#made-for-the-user-not-by-them) | Every direct Unix call goes through `rustix` 1: seeing an exit without collecting it, finding a session's processes, testing a group and signalling it. |
| [PX16](roadmap.md#made-for-the-user-not-by-them) | A joined family is drawn as its first person with the other cells blank, no cell moves, and copying returns the whole original, also across soft wraps. |
| [PX17](roadmap.md#made-for-the-user-not-by-them) | The 400 ms between a prompt and its submission are a settle time the caller passes, a paste of several lines arrives as one, and a pane whose child is `Unknown` stays open. |
| [PX19](roadmap.md#made-for-the-user-not-by-them) | The crate has `publish = false` and stays out of the umbrella until `m7-pty-render` has passed the full matrix. |
| [PX20](roadmap.md#made-for-the-user-not-by-them) | The first version of this spec was sent back for changes, which this version has. |
| [PX23](roadmap.md#made-for-the-user-not-by-them) | `win32job` 2.1 holds a pane's child on Windows, private to the crate, because `portable-pty` starts it. The child is contained before it can run, and a closed console alone proves no cleanup. |
| [PX24](roadmap.md#made-for-the-user-not-by-them) | This version was approved for the user as the basis for the plans. Its Windows proofs stay pending. |
| [PX27](roadmap.md#made-for-the-user-not-by-them) | A pane paints no cursor block. The terminal's own cursor is in the focused pane, and `m7-dif-panes` and `m13-brain-pane` name the difference in a test. |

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
