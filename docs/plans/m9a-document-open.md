# `m9a-document-open` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** `avandar-tui-document` shows logs that follow their end, says which
file or address a text names, and opens it on three platforms. With that,
reading is complete, and the crate becomes publishable and joins the umbrella.

**Architecture:** A `LogState` reuses the document's layout, its rows and its
`RowWindow`, and wraps only the lines that came. A `Target` is read from a token
by pure functions. An `Opener` turns a target into a `CommandLine`, a value the
tests compare for every platform on every platform, and only its `run` starts a
program. The `open` crate does the system handler's part.

**Tech Stack:** Rust 1.88, edition 2024, ratatui 0.30, crossterm 0.29,
unicode-segmentation 1, `open` 5, `ratatui-mouse` behind `mouse`.

**Repository:** `AvandarLabs/avandar-tui-kit`, from `main`.

**Specs:** [roadmap, M9.a](../specs/roadmap.md#m9a-avandar-tui-document-viewing-and-opening),
its [pending proofs](../specs/roadmap.md#pending-proofs), and the document
spec: [what it is, honestly](../specs/avandar-tui-document.md#what-it-is-honestly),
[logs](../specs/avandar-tui-document.md#logs),
[targets](../specs/avandar-tui-document.md#targets),
[opening](../specs/avandar-tui-document.md#opening),
[errors](../specs/avandar-tui-document.md#errors),
[what `Debug` shows](../specs/avandar-tui-document.md#what-debug-shows),
[test plan](../specs/avandar-tui-document.md#test-plan).

---

## Before you start

Follow the [toolkit checks](README.md#toolkit-checks) on the reviewed base.
This slice needs `m9a-document-view`. Both commands show that it has landed:

```sh
grep -c 'pub struct RowWindow' crates/avandar-tui-document/src/row_window.rs   # 1
grep -c '`m9a-document-open` removes this line' crates/avandar-tui-document/Cargo.toml   # 1
```

Run `cargo test --locked -p avandar-tui-document --all-features` on
the untouched base. Record the passing tests by suite, including doc tests.
Keep those tests passing as each task adds the checks listed below.
Check `rustup target list --installed` for the Windows
target and `gh workflow view ci.yml` for the hosted workflow. Cross-checking
on the Mac cannot prove which file Explorer selects on Windows.

Task 4 owns ATK-77 and ATK-82 (MS-9). A whole record keeps the
leading tab for an empty first cell. A triple click copies one logical
record through all its wraps. Selecting a generated label or a border
alone copies nothing. Check these cases against
[the selection rules](../specs/avandar-tui-document.md#selecting-text)
before Task 8 removes `publish = false`. PX99 applies PX21 to the same
source range. A drag across a stack with records starts with the body.

Keep the ATK-37 range contract in the log. Combine raw endpoints first,
then call `snap_range` once on the source. The mouse surface calls
`snap_offset` at the two outer ends of the last layout before trimming.
Run the flag-copy regression through the document and log surface,
including a soft wrap and a line dropped since the last layout.
Keep the three-cell renderer check on the shared `row_window`.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `RowWindow` has the methods and fields under [Consumes](#consumes), and `lay_out_line` lays out one line by itself | `grep -n 'pub fn\|pub const fn' crates/avandar-tui-document/src/row_window.rs crates/avandar-tui-document/src/document/layout.rs` | Use the names it has now. If the rows of a line can no longer be made without its neighbours, stop: a log rests on that. |
| `DocumentSurface` asks a private trait, `SurfaceSource`, for rows and text | `grep -n 'trait SurfaceSource' crates/avandar-tui-document/src/surface.rs` | Give the log what the surface asks for now, in Task 4 |
| `snap_range` and `join_lines` take a slice of logical lines | `grep -n 'pub fn' crates/avandar-tui-document/src/document/source.rs` | Change the two calls in `log/mod.rs` |
| The umbrella has one feature per crate, named for the block, and a test file per feature | `grep -A5 '^\[features\]' crates/avandar-tui-kit/Cargo.toml` | Follow the names it uses now |
| The root `README.md` has a crate table with a row for `ratatui-mouse` | `grep -n '^. \[' README.md` | Add the row of Task 8 to that table by hand |
| The Linux image has tmux, and the macOS job installs it | `grep -n tmux rig/linux/Dockerfile .github/workflows/ci.yml` | Install it there: the test in Task 6 skips itself without tmux, which must not happen in CI |

## Interfaces

### Consumes

Private parts of this crate, from `m9a-document-view`:

```rust
impl RowWindow {
    pub fn rows(&self) -> &[DocumentRow];
    pub const fn first(&self) -> DocumentCell;
    pub const fn size(&self) -> Size;
    pub fn set_rows(&mut self, rows: Vec<DocumentRow>);
    pub fn resize(&mut self, size: Size);
    pub fn scroll_by(&mut self, rows: i32) -> i32;
    pub fn scroll_sideways(&mut self, columns: i32);
    pub fn scroll_to_row(&mut self, row: usize);
    pub fn last_first_row(&self) -> usize;
    pub fn visible_lines(&self) -> Vec<Line<'static>>;
    pub fn positions_between(&self, first: DocumentCell, last: DocumentCell) -> Range<DocumentPosition>;
}
pub fn lay_out_line(line: &LogicalLine, document_line: usize, rules: LayoutRules<'_>) -> Vec<DocumentRow>;
pub fn render_lines(lines: &[Line<'static>], area: Rect, buffer: &mut Buffer);
pub fn snap_range(lines: &[LogicalLine], range: Range<DocumentPosition>) -> Option<Range<DocumentPosition>>;
pub fn join_lines(lines: &[LogicalLine], range: Range<DocumentPosition>) -> Cow<'_, str>;
```

From `avandar_tui_widgets::style`: `cell_width`, `text_to_portable` and `Theme`.
From the `open` crate: `that_detached`, and `commands` in a test.

### Produces

Every item is re-exported from the crate root, and the modules are private.
`#[must_use]` attributes are left out here.

Logs:

```rust
/// How a [`LogState`] behaves.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogSettings {
    /// The most lines kept. The oldest go first. Default: 10,000.
    pub max_lines: usize,
    /// What happens to a wide line. Default: `Wrap`.
    pub overflow: LineOverflow,
}

impl Default for LogSettings { /* the defaults above */ }

/// A log that shows its newest lines until the reader scrolls away. `Debug`
/// shows counts and no text.
#[derive(Clone)]
pub struct LogState { /* private */ }

impl LogState {
    /// An empty log that follows its end.
    pub fn new(settings: LogSettings) -> Self;

    /// Adds a line at the end.
    pub fn push_line(&mut self, line: impl Into<Line<'static>>);
    /// Shows these lines instead, for a log that was read again. Whether it
    /// follows, and otherwise the first line in view, stay as they were.
    pub fn replace_lines<L: Into<Line<'static>>>(&mut self, lines: impl IntoIterator<Item = L>);
    /// Removes every line and follows again.
    pub fn clear(&mut self);

    /// How many lines are kept.
    pub const fn num_lines(&self) -> usize;
    /// Whether no line is kept.
    pub const fn is_empty(&self) -> bool;
    /// Whether the view stays at the end as lines arrive.
    pub const fn is_following(&self) -> bool;

    /// Lays the log out for a view of `size` and records its height as the
    /// page size. Drawing does this, and a host that uses only lines calls it.
    pub fn lay_out(&mut self, size: Size, theme: &Theme);
    /// The rows inside a view of `size`: exactly what [`LogView`] draws.
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
    /// Every row of the last layout.
    pub fn rows(&self) -> &[DocumentRow];
    /// The cell shown at the top left of the view.
    pub const fn scroll_offset(&self) -> DocumentCell;
    /// The same as [`DocumentState::positions_between`]. Lines are counted
    /// from the oldest one kept.
    pub fn positions_between(
        &self,
        first: DocumentCell,
        last: DocumentCell,
    ) -> Range<DocumentPosition>;
    /// The same as [`Document::source_text`].
    pub fn source_text(&self, range: Range<DocumentPosition>) -> Cow<'_, str>;
    /// The log as something text can be selected in.
    #[cfg(feature = "mouse")]
    pub fn to_surface_mut(&mut self) -> DocumentSurface<'_>;

    /// Up, Down, PageUp, PageDown, Home and End. Every other key is ignored.
    pub fn handle_key(&mut self, key: &KeyEvent) -> LogOutcome;
    /// Scrolls by `rows` and returns the rows moved. Moving up stops
    /// following. Reaching the last row starts it again.
    pub fn scroll_by(&mut self, rows: i32) -> i32;
    /// Scrolls sideways by `columns` cells, up to the widest row. Lines are
    /// wider than the view only with `LineOverflow::Scroll`.
    pub fn scroll_sideways(&mut self, columns: i32);
    /// Shows the first row and stops following, unless the log fits the view.
    pub fn scroll_to_start(&mut self);
    /// Shows the last row and follows.
    pub fn scroll_to_end(&mut self);
    /// The height given to the last layout. 0 before the first.
    pub const fn page_rows(&self) -> u16;
}

/// What a log did with a key.
#[non_exhaustive]
#[must_use]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogOutcome {
    /// Not for the log. The app handles it.
    Ignored,
    /// Handled. There is nothing for the app to do.
    Consumed,
}

/// Draws a [`LogState`]. Made by [`LogState::to_widget_mut`].
#[derive(Debug)]
pub struct LogView<'a> { /* private */ }

impl LogState {
    /// The view, drawn with `theme`. Drawing keeps the layout it made.
    pub const fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> LogView<'a>;
}

impl Widget for LogView<'_> { /* the same way */ }
```

The end of a log's file:

```rust
/// How much of a file's end is read.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailSettings {
    /// Default: 262,144.
    pub max_bytes: u64,
    /// Default: 2,000.
    pub max_lines: usize,
}

impl Default for TailSettings { /* the defaults above */ }

/// The end of a text file. `Debug` shows the number of bytes and the two
/// flags.
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq)]
pub struct LogTail {
    /// Whole lines, except when one line is longer than `max_bytes`.
    pub text: String,
    /// Whether earlier content was left out.
    pub is_truncated: bool,
    /// Whether bytes that are not UTF-8 were replaced.
    pub is_lossy: bool,
}

impl LogTail {
    /// Reads the end of the file at `path`. An empty file gives empty text.
    ///
    /// # Errors
    ///
    /// [`DocumentError::NotAFile`] for anything but a regular file, which is
    /// checked before it is opened, and [`DocumentError::ReadLog`] when
    /// reading fails.
    pub fn read(path: &Path, settings: &TailSettings) -> Result<Self, DocumentError>;

    /// The end of `bytes`. `has_earlier_content` says that they start in the
    /// middle of a file, so a first partial line, or the rest of a broken
    /// character, is dropped.
    pub fn from_bytes(bytes: &[u8], has_earlier_content: bool, settings: &TailSettings) -> Self;
}
```

What a text names:

```rust
/// What a token in a text names. `Debug` shows its kind, length and line.
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Target {
    /// An `http` or `https` address.
    Url(String),
    /// A file or directory. Nothing has checked that it exists.
    Path(PathTarget),
}

/// A path, with the line a reference names. `Debug` shows its length and line.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct PathTarget {
    /// The path as written, without its line reference.
    pub path: PathBuf,
    /// The line, from 1.
    pub line: Option<u32>,
}

/// Which system's paths a text holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathStyle {
    /// `/` separates.
    Posix,
    /// `\` and `/` separate, and a path may start with a drive.
    Windows,
}

impl PathStyle {
    /// The style of the system this was built for.
    pub const fn native() -> Self;
}

impl Target {
    /// Reads a token. `None` for a word that is neither a URL nor like a
    /// path.
    pub fn from_token(token: &str, path_style: PathStyle) -> Option<Self>;

    /// The same target with a relative path joined to `base_directory`.
    pub fn resolved_against(self, base_directory: &Path) -> Self;
}

/// The token in `line` that covers `column`, in cells, without the
/// punctuation around it. `None` on whitespace or past the end.
pub fn token_at(line: &str, column: u32) -> Option<&str>;

/// The addresses in `text`, in order, each once.
pub fn find_urls(text: &str) -> Vec<&str>;
```

```rust
impl DocumentState {
    /// The whitespace-delimited token under the cursor, trimmed as
    /// [`token_at`] trims it. A token broken over two rows is whole, and so
    /// is one in a table cell that was cut. Use the logical position before
    /// layout and the displayed character when a header is hidden.
    pub fn token_under_cursor(&self) -> Option<&str>;
    /// What the token under the cursor names.
    pub fn target_under_cursor(&self, path_style: PathStyle) -> Option<Target>;
}
```

Opening:

```rust
/// Opens what a target names. An app adds its own way, such as a new tab in
/// its terminal, by implementing this.
pub trait Opener {
    /// Opens `target` without taking over this terminal.
    ///
    /// # Errors
    ///
    /// [`DocumentError::Unsupported`] when this opener cannot open that kind
    /// of target, and [`DocumentError::Open`] or
    /// [`DocumentError::CommandFailed`] when trying failed.
    fn open(&self, target: &Target) -> Result<(), DocumentError>;
}

/// The program the system uses for the file or address. A line is ignored.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemOpener;

/// Shows a file in the system's file manager. An address is unsupported.
#[derive(Debug, Clone, Copy, Default)]
pub struct RevealOpener;

/// Opens a file in an editor in a new tmux window. An address is unsupported.
///
/// The window starts in the app's own directory. For use inside tmux: the app
/// checks that before it chooses this opener.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TmuxWindowOpener { /* private */ }

impl TmuxWindowOpener {
    /// Opens files with `editor`.
    pub const fn new(editor: EditorCommand) -> Self;
}

/// Runs a command line the app builds from the target.
pub struct CommandOpener<F> { /* private */ }

impl<F: Fn(&Target) -> CommandLine> CommandOpener<F> {
    /// `to_command_line` is called once for each target opened.
    pub const fn new(to_command_line: F) -> Self;
}

impl Opener for SystemOpener { /* ... */ }
impl Opener for RevealOpener { /* ... */ }
impl Opener for TmuxWindowOpener { /* ... */ }
impl<F: Fn(&Target) -> CommandLine> Opener for CommandOpener<F> { /* ... */ }

/// A program and its arguments. Building one runs nothing. `Debug` shows the
/// program and the number of arguments.
#[derive(Clone, PartialEq, Eq)]
pub struct CommandLine {
    /// The program, found through `PATH` unless it is a path.
    pub program: OsString,
    /// Each argument, unquoted.
    pub arguments: Vec<OsString>,
}

impl CommandLine {
    /// A command line of a program and its arguments.
    pub fn new<A: Into<OsString>>(
        program: impl Into<OsString>,
        arguments: impl IntoIterator<Item = A>,
    ) -> Self;

    /// An editor in a new tmux window, started in the app's own directory.
    pub fn from_tmux_window(editor: &EditorCommand, path: &Path, line: Option<u32>) -> Self;

    /// Runs it with no input or output, and waits for it to end.
    ///
    /// # Errors
    ///
    /// [`DocumentError::Open`] when it did not start, and
    /// [`DocumentError::CommandFailed`] when it reported a failure.
    pub fn run(&self) -> Result<(), DocumentError>;
}

/// A terminal editor and its fixed arguments. `Debug` shows the program and
/// the number of arguments.
#[derive(Clone, PartialEq, Eq)]
pub struct EditorCommand { /* private */ }

impl EditorCommand {
    /// An editor that takes a line as `+12`, as vi, vim, nvim, nano, emacs
    /// and micro do.
    pub fn new(program: impl Into<OsString>) -> Self;

    /// The first of the two values that is not blank, split at whitespace.
    /// Pass the values of `VISUAL` and `EDITOR`.
    pub fn from_environment_values(visual: Option<&str>, editor: Option<&str>) -> Option<Self>;

    /// Adds a fixed argument.
    pub fn with_argument(self, argument: impl Into<OsString>) -> Self;

    /// Never passes a line, for an editor that does not take `+12`.
    pub const fn without_line_argument(self) -> Self;

    /// The editor on `path`, at `line`.
    pub fn to_command_line(&self, path: &Path, line: Option<u32>) -> CommandLine;
}

/// The systems whose commands this crate knows.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform { MacOs, Linux, Windows }

impl Platform {
    /// The system this was built for. Any other Unix counts as Linux.
    pub const fn current() -> Self;
}

/// How a file is revealed. `Debug` shows the kind and no path.
#[derive(Clone, PartialEq, Eq)]
pub enum RevealAction {
    /// Run this. Its exit status says nothing on Windows.
    Run(CommandLine),
    /// Open this directory with the system handler.
    OpenDirectory(PathBuf),
}

impl RevealAction {
    /// How `platform` reveals `path`.
    pub fn from_path(platform: Platform, path: &Path) -> Self;
}

/// Whether the bytes at the start of a file look like text: a byte order
/// mark, or no zero byte.
pub fn is_probably_text(bytes: &[u8]) -> bool;

/// Whether an editor should open `path`. A missing, empty or unreadable file
/// counts as text, and a directory does not. Reads at most 8 KiB.
pub fn is_text_file(path: &Path) -> bool;
```

Errors:

```rust
/// Why reading or opening failed.
#[non_exhaustive]
#[derive(Debug)]
pub enum DocumentError {
    /// The end of a log could not be read.
    ReadLog { path: PathBuf, source: std::io::Error },
    /// The path is a directory, a pipe or a device.
    NotAFile { path: PathBuf },
    /// Nothing could be started to open the target.
    Open { program: Option<OsString>, source: std::io::Error },
    /// The command ran and reported a failure.
    CommandFailed { program: OsString, status: std::process::ExitStatus },
    /// This opener cannot do that.
    Unsupported { what: &'static str },
}

impl std::fmt::Display for DocumentError { /* one sentence */ }
impl std::error::Error for DocumentError { /* `source` where there is one */ }
```

In the umbrella, `document` exposes `avandar_tui_kit::document` and
`widgets`, including the theme needed for drawing. The other feature is
`markdown`, which turns on `document` and this crate's `markdown`. The umbrella's
`mouse` does not turn on this crate's: that entry comes with `m10-widget-lab`.

## Files

Paths without a directory of their own start at `crates/avandar-tui-document/`.

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/error.rs` | Create | `DocumentError` |
| `src/target/mod.rs` | Create | `Target`, `PathTarget`, `PathStyle` |
| `src/target/token.rs`, `src/target/line_reference.rs`, `src/target/urls.rs` | Create | The token under a column, the line after a path (private), addresses in a text |
| `src/log/mod.rs`, `src/log/view.rs`, `src/log/tests.rs` | Create | `LogState`, its settings and outcome, `LogView`, and the count of wrapped lines |
| `src/log/lines.rs` | Create | Private: the lines kept, and dropping old ones |
| `src/log/tail.rs` | Create | `LogTail`, `TailSettings` |
| `src/open/mod.rs`, `src/open/tests.rs` | Create | `Opener`, `SystemOpener`, `CommandOpener`, and tests of the layer over `open` |
| `src/open/command_line.rs` | Create | `CommandLine`, running one, and what tmux needs escaped |
| `src/open/editor.rs` | Create | `EditorCommand`, `TmuxWindowOpener` |
| `src/open/reveal.rs` | Create | `RevealAction`, `RevealOpener` |
| `src/open/platform.rs` | Create | `Platform`: the only question about the system in this crate |
| `src/open/text_file.rs` | Create | Whether a file is text |
| `src/row_window.rs`, `src/document/row.rs` | Change | Rows that come at the end and go at the start |
| `src/document/state.rs` | Change | Register selection helpers and recognize a full record when mapping a range |
| `src/document/state/selection.rs` | Create | Logical and displayed targets, whole-record extents |
| `src/surface.rs` | Change | A log as something text can be selected in |
| `src/lib.rs`, `Cargo.toml`, the root `Cargo.toml` | Change | Exports, crate docs, the dependency on `open`, and no more `publish = false` |
| `README.md` | Create | The crate's page |
| `tests/` | Create or change | One file per area |
| `crates/avandar-tui-kit/Cargo.toml`, `src/lib.rs`, `tests/document.rs`, `tests/markdown.rs` there | Change, create | The umbrella's two features |
| The root `README.md` | Change | A row in the crate table |
| `docs/document.md`, `docs/architecture.md` | Change | Logs, targets and opening, and the new dependency |

## Rules for this slice

- The code style is in [the Rust rules](../rules/rust.md) and
  [the TUI rules](../rules/tui.md).
- **A path or an address from a text is data.** It is one argument of a program,
  never a part of a script or a quoted line, and never an option.
- **No error and no `Debug` shows a target, an argument or a line of a log.**
- **No test starts a program that opens a window on a developer's desktop.** The
  command lines are compared as values. The one test that shows a window runs on
  the hosted Windows runner.
- `Platform::current` is the only place that asks what the crate was built for.
  A test may ask with `cfg!`.
- No type of the `open` crate in a public signature.

## Tasks

In the lists of files, `src/` and `tests/` are those of
`crates/avandar-tui-document/`, unless they name another crate.

### Task 1: Does Explorer select the file it is told to reveal?

This is a [pending proof](../specs/roadmap.md#pending-proofs). It comes first,
because its answer decides what `RevealOpener` does on Windows.

**Files:**

- Test: `tests/reveal_on_windows.rs`

- [x] **Step 1: Write the test**

It runs the command itself, because the opener does not exist yet. Then it asks
the Windows shell which item each open window has selected, until one of them has
the file, and closes that window.

Create `crates/avandar-tui-document/tests/reveal_on_windows.rs`:

```rust
//! Explorer selects the file it is told to reveal.
#![cfg(windows)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs, process};

/// Waits until a window of Explorer has `EXPECTED_PATH` selected, and closes
/// it. Otherwise prints what the open windows have selected, and fails.
const WAIT_FOR_SELECTION: &str = r#"
$shell = New-Object -ComObject Shell.Application
function Get-Selection($window) { @($window.Document.SelectedItems() | ForEach-Object { $_.Path }) }
$deadline = (Get-Date).AddSeconds(90)
while ((Get-Date) -lt $deadline) {
    foreach ($window in @($shell.Windows())) {
        if ((Get-Selection $window) -contains $env:EXPECTED_PATH) { $window.Quit(); exit 0 }
    }
    Start-Sleep -Milliseconds 200
}
foreach ($window in @($shell.Windows())) { "$($window.LocationURL) has: $(Get-Selection $window)" }
exit 1
"#;

/// A new file in a directory whose name has a space.
fn create_file() -> PathBuf {
    let directory = env::temp_dir().join(format!("reveal this {}", process::id()));
    fs::create_dir_all(&directory).unwrap();
    // Explorer names files by their long names, which the variable for the
    // temporary directory may not.
    let directory = directory.canonicalize().unwrap();
    let directory = directory.to_str().unwrap().trim_start_matches(r"\\?\");
    let path = Path::new(directory).join("the file.txt");
    fs::write(&path, "text").unwrap();
    path
}

#[test]
fn explorer_selects_the_revealed_file() {
    let path = create_file();
    // Explorer reports a failure after it did what it was asked.
    Command::new("explorer.exe")
        .arg("/select,")
        .arg(&path)
        .status()
        .unwrap();
    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            WAIT_FOR_SELECTION,
        ])
        .env("EXPECTED_PATH", &path)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
}
```

- [x] **Step 2: Check it for Windows from here**

Run: `cargo clippy -p avandar-tui-document --tests --target x86_64-pc-windows-msvc -- -D warnings`

Expected: succeeds. On macOS and Linux the file has no test.

- [ ] **Step 3: Commit and push, and read the Windows job**

```sh
git add crates/avandar-tui-document/tests/reveal_on_windows.rs
git commit -m "test(document): ask Explorer which file it selected"
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
gh run view "$run" --log | grep 'explorer_selects_the_revealed_file'
```

Expected: PASS. The Windows job runs its tests on Rust 1.88 and on stable, so the
last command prints `explorer_selects_the_revealed_file ... ok` for each.

- [ ] **Step 4: Run the Windows job once more**

```sh
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run rerun "$run"
until [ "$(gh run view "$run" --json status --jq '.status')" != completed ]; do sleep 2; done
gh run watch "$run" --exit-status
gh run view "$run" --log | grep 'explorer_selects_the_revealed_file'
```

Expected: the same two lines again.

**Pass criterion:** the test is `ok` in every one of these runs. Then go on with
Task 2 and leave the rest of this task out.

**If it fails,** the output of the test lists each open window of Explorer with
its directory and what it has selected:

| The output shows | Do this |
| --- | --- |
| A window at the right directory with nothing or another file selected | Explorer read the path differently. In the test, pass `/select,` and the path as one argument, `format!("/select,{}", path.display())`, and measure again. If that passes, build the same single argument in `RevealAction::from_path` in Task 6 and in its test. If not, hold revealing on Windows, below. |
| No window at all | The runner's session shows none. Hold revealing on Windows. |
| It passes in one run and not in another | Hold revealing on Windows. The test is not run again until it passes. |

**Holding revealing on Windows** changes four things in the later tasks, and
nothing else:

1. In Task 7, `RevealOpener::open` starts with this check, and the arm that
   ignores a failure on Windows goes:

   ```rust
   if Platform::current() == Platform::Windows {
       return Err(DocumentError::Unsupported {
           what: "revealing a file on Windows",
       });
   }
   ```

2. In Task 7, `tests/reveal_on_windows.rs` holds one test instead: on Windows,
   `RevealOpener.open` of a path is `Unsupported` with that phrase.
3. In Tasks 8 and 9, the README's limits and `docs/document.md` say that a file is
   not revealed on Windows yet.
4. `docs/specs/roadmap.md` keeps the proof in its table of pending proofs, with a
   link to the run that failed. Revealing on Windows does not count as done.

### Task 2: What a token names

**Files:**

- Create: `src/target/mod.rs`, `src/target/token.rs`,
  `src/target/line_reference.rs`, `src/target/urls.rs`, `src/open/mod.rs`,
  `src/open/platform.rs`, `src/document/state/selection.rs`
- Change: `src/lib.rs`, `src/document/state.rs`
- Test: `tests/targets.rs`, `tests/redaction.rs`

- [x] **Step 1: Write the failing tests**

Create `crates/avandar-tui-document/tests/targets.rs`:

```rust
//! What a token names, and where a token starts and ends.

mod common;

use std::path::{Path, PathBuf};

use avandar_tui_document::{
    Document, DocumentMotion, PathStyle, PathTarget, Target, find_urls, token_at,
};
use common::create_view;

fn path_target(path: &str, line: Option<u32>) -> Target {
    Target::Path(PathTarget {
        path: PathBuf::from(path),
        line,
    })
}

fn url_target(url: &str) -> Target {
    Target::Url(url.to_owned())
}

#[test]
fn a_line_reference_gives_its_first_line() {
    for (token, path, line) in [
        ("src/main.rs", "src/main.rs", None),
        ("src/main.rs:12", "src/main.rs", Some(12)),
        ("src/main.rs:L12", "src/main.rs", Some(12)),
        ("src/main.rs:L1-L6", "src/main.rs", Some(1)),
        ("src/main.rs:L3-6", "src/main.rs", Some(3)),
        ("src/main.rs:12-20", "src/main.rs", Some(12)),
        ("src/main.rs:12:5", "src/main.rs", Some(12)),
        ("src/main.rs:0", "src/main.rs", Some(1)),
        ("a.rs:99999999999", "a.rs", Some(u32::MAX)),
        ("a.rs:twelve", "a.rs:twelve", None),
        ("a.rs:12:five", "a.rs:12:five", None),
        ("a:b/c.rs:7", "a:b/c.rs", Some(7)),
    ] {
        for style in [PathStyle::Posix, PathStyle::Windows] {
            let target = Target::from_token(token, style);
            assert_eq!(target, Some(path_target(path, line)), "{token}");
        }
    }
}

#[test]
fn a_windows_path_keeps_its_drive_and_its_share() {
    for (token, path, line) in [
        (r"C:\a.rs", r"C:\a.rs", None),
        (r"C:\a.rs:12", r"C:\a.rs", Some(12)),
        ("C:/a.rs:12:5", "C:/a.rs", Some(12)),
        (r"\\server\share", r"\\server\share", None),
        (r"\\server\share\a.rs:3", r"\\server\share\a.rs", Some(3)),
        (r"src\main", r"src\main", None),
    ] {
        let target = Target::from_token(token, PathStyle::Windows);
        assert_eq!(target, Some(path_target(path, line)), "{token}");
    }
    assert_eq!(Target::from_token(r"src\main", PathStyle::Posix), None);
}

#[test]
fn punctuation_around_a_token_is_dropped() {
    for token in [
        "`a/b.rs:12`",
        "(a/b.rs:12),",
        "[a/b.rs:12]:",
        "<a/b.rs:12>;",
        "\"a/b.rs:12\".",
        "'a/b.rs:12'",
        "**a/b.rs:12**",
        "a/b.rs:12:",
    ] {
        let target = Target::from_token(token, PathStyle::Posix);
        assert_eq!(target, Some(path_target("a/b.rs", Some(12))), "{token}");
    }
}

#[test]
fn an_address_is_http_or_https_and_nothing_else() {
    for (token, url) in [
        ("https://example.com/a?b=c#d", "https://example.com/a?b=c#d"),
        ("(http://example.com).", "http://example.com"),
        ("[docs](https://example.com/a)", "https://example.com/a"),
    ] {
        let target = Target::from_token(token, PathStyle::Posix);
        assert_eq!(target, Some(url_target(url)), "{token}");
    }
    for token in [
        "ftp://example.com/a",
        "file:///etc/passwd",
        "git+https://example.com/a.git",
        "https://",
        "word",
        "12:30:45",
        "...",
        "",
    ] {
        assert_eq!(Target::from_token(token, PathStyle::Posix), None, "{token}");
    }
}

#[test]
fn a_relative_path_is_joined_to_a_directory() {
    let base = Path::new("/work");
    let resolve = |token| {
        Target::from_token(token, PathStyle::Posix)
            .unwrap()
            .resolved_against(base)
    };
    let expected = Target::Path(PathTarget {
        path: base.join("src/a.rs"),
        line: Some(3),
    });
    assert_eq!(resolve("src/a.rs:3"), expected);
    assert_eq!(resolve("/etc/hosts"), path_target("/etc/hosts", None));
    assert_eq!(
        resolve("https://example.com"),
        url_target("https://example.com")
    );
}

#[test]
fn the_path_style_is_that_of_the_system() {
    let expected = if cfg!(windows) {
        PathStyle::Windows
    } else {
        PathStyle::Posix
    };
    assert_eq!(PathStyle::native(), expected);
}

#[test]
fn a_token_is_found_from_each_of_its_cells() {
    let line = "in 漢字/a.rs, now";
    for column in 0..2 {
        assert_eq!(token_at(line, column), Some("in"));
    }
    assert_eq!(token_at(line, 2), None);
    // Both halves of a wide character, and the comma after the path.
    for column in 3..13 {
        assert_eq!(token_at(line, column), Some("漢字/a.rs"), "{column}");
    }
    assert_eq!(token_at(line, 13), None);
    for column in 14..17 {
        assert_eq!(token_at(line, column), Some("now"));
    }
    assert_eq!(token_at(line, 17), None);
    assert_eq!(token_at("", 0), None);
    assert_eq!(token_at("a ,, b", 2), None);
}

#[test]
fn the_cursor_finds_a_token_that_two_rows_share() {
    let text = "see src/document/state.rs:12 now";
    let mut state = create_view(Document::from_text(text), 12, 9);
    assert_eq!(state.token_under_cursor(), Some("see"));
    assert_eq!(state.target_under_cursor(PathStyle::Posix), None);
    for num_down in 1..=2 {
        let _ = state.apply(DocumentMotion::Down(1));
        assert_eq!(
            state.target_under_cursor(PathStyle::Posix),
            Some(path_target("src/document/state.rs", Some(12))),
            "{num_down}"
        );
    }
    let _ = state.apply(DocumentMotion::Down(1));
    assert_eq!(state.token_under_cursor(), Some("now"));
}

#[test]
fn the_logical_cursor_names_a_target_before_layout() {
    let document = Document::from_text("src/main.rs:12");
    let state = avandar_tui_document::DocumentState::new(document, avandar_tui_document::DocumentSettings::default());
    assert_eq!(state.cursor(), Some(common::position(0, 0)));
    assert_eq!(state.cursor_cell(), None);
    assert_eq!(state.token_under_cursor(), Some("src/main.rs:12"));
    assert_eq!(
        state.target_under_cursor(PathStyle::Posix),
        Some(path_target("src/main.rs", Some(12)))
    );
}

#[test]
fn a_view_without_a_cursor_has_no_token() {
    let state = common::create_view_without_cursor(Document::from_text("a/b"), 12, 9);
    assert_eq!(state.token_under_cursor(), None);
    assert_eq!(state.target_under_cursor(PathStyle::Posix), None);
}

#[cfg(feature = "markdown")]
#[test]
fn a_hidden_header_does_not_open_its_file() {
    let table = "| src/hidden.rs | B |\n|-|-|\n| src/shown.rs | x |";
    let document = Document::from_markdown(table, avandar_tui_document::MarkdownSettings::default());
    let mut state = create_view(document, 40, 10);
    let saved = state.cursor();
    for (width, path) in [(40, "src/hidden.rs"), (8, "src/shown.rs"), (40, "src/hidden.rs")] {
        state.lay_out(ratatui::layout::Size::new(width, 10), &common::dark_theme());
        assert_eq!(state.cursor(), saved);
        assert_eq!(state.token_under_cursor(), Some(path));
        assert_eq!(state.target_under_cursor(PathStyle::Posix), Some(path_target(path, None)));
    }
    let empty = "| src/hidden.rs | B |\n|-|-|\n| | |";
    let document = Document::from_markdown(empty, avandar_tui_document::MarkdownSettings::default());
    let state = create_view(document, 8, 10);
    assert_eq!(state.target_under_cursor(PathStyle::Posix), None);
}

#[cfg(feature = "markdown")]
#[test]
fn a_cut_table_cell_still_names_its_whole_path() {
    let markdown = "| File |\n| --- |\n| src/document/state.rs |";
    let settings = avandar_tui_document::MarkdownSettings::default();
    let mut state = create_view(Document::from_markdown(markdown, settings), 12, 9);
    let _ = state.apply(DocumentMotion::End);
    assert_eq!(
        state.target_under_cursor(PathStyle::Posix),
        Some(path_target("src/document/state.rs", None))
    );
}

#[test]
fn addresses_are_found_in_order_and_once() {
    let text = "https://b.example, (http://a.example/x) and https://b.example!\n\
        See [it](https://c.example/a_(b)) \"https://d.example/?q=1&r=2\" «https://e.example…»";
    assert_eq!(
        find_urls(text),
        [
            "https://b.example",
            "http://a.example/x",
            "https://c.example/a_",
            "https://d.example/?q=1&r=2",
            "https://e.example"
        ]
    );
}

#[test]
fn what_only_looks_like_an_address_is_left_out() {
    for text in [
        "http://",
        "https://...",
        "shttp://a.example",
        "git+https://a.example",
        "http:/a.example",
        "https",
        "",
    ] {
        assert!(find_urls(text).is_empty(), "{text}");
    }
    assert_eq!(find_urls("`https://a.example`"), ["https://a.example"]);
    assert_eq!(
        find_urls("\u{ab}https://é.example\u{bb}"),
        ["https://é.example"]
    );
}
```

In `crates/avandar-tui-document/tests/redaction.rs`, replace:

```rust
use avandar_tui_document::{Document, DocumentMotion, DocumentOutcome};
```

with:

```rust
use avandar_tui_document::{Document, DocumentMotion, DocumentOutcome, PathStyle, Target};
```

In `crates/avandar-tui-document/tests/redaction.rs`, replace:

```rust
    ));
}
```

with:

```rust
    ));
}

#[test]
fn a_target_shows_no_path() {
    for token in [
        format!("/{MARKER}/a.rs:12"),
        format!("https://{MARKER}.example"),
    ] {
        let target = Target::from_token(&token, PathStyle::Posix).unwrap();
        assert_no_marker(&target);
        if let Target::Path(target) = &target {
            assert_no_marker(target);
        }
    }
}
```

- [x] **Step 2: Run them**

Run: `cargo test -p avandar-tui-document --all-features --test targets`

Expected: FAIL, does not compile: "unresolved imports
`avandar_tui_document::PathStyle`, `avandar_tui_document::PathTarget`,
`avandar_tui_document::Target`, `avandar_tui_document::find_urls`,
`avandar_tui_document::token_at`" and "no method named `token_under_cursor`".

- [x] **Step 3: Write the parser**

`token_under_cursor` reads the line's own text and not a row, so a token is whole
where the view wraps or cuts it. An address is looked for first, and any other
`scheme://` ends the search.

Create `crates/avandar-tui-document/src/target/urls.rs`:

```rust
//! Addresses in a text.

use std::collections::HashSet;

const SCHEMES: [&str; 2] = ["http://", "https://"];
/// What ends an address, besides whitespace.
const TERMINATORS: [char; 11] = ['<', '>', '(', ')', '[', ']', '{', '}', '|', '\\', '^'];
/// What does not belong to an address at its end.
const TRAILING: [char; 11] = ['.', ',', ';', ':', '!', '?', '"', '\'', '»', '…', '`'];

/// The addresses in `text`, in order, each once.
///
/// An address starts with `http://` or `https://`. Any other scheme is left
/// out, so that text on screen cannot start an arbitrary handler.
///
/// ```
/// use avandar_tui_document::find_urls;
///
/// let text = "See <https://example.com/a>, or https://example.com/b.";
/// assert_eq!(find_urls(text), ["https://example.com/a", "https://example.com/b"]);
/// ```
#[must_use]
pub fn find_urls(text: &str) -> Vec<&str> {
    let mut found = HashSet::new();
    let mut urls = Vec::new();
    let mut start = 0;
    while let Some(offset) = text[start..].find("http") {
        start += offset;
        let rest = &text[start..];
        let Some(url) = read_url(rest).filter(|_| !ends_with_scheme_character(&text[..start]))
        else {
            start += "http".len();
            continue;
        };
        if found.insert(url) {
            urls.push(url);
        }
        start += url.len();
    }
    urls
}

/// The address `text` starts with.
fn read_url(text: &str) -> Option<&str> {
    let scheme = SCHEMES.iter().find(|scheme| text.starts_with(**scheme))?;
    let end = text
        .find(|character: char| character.is_whitespace() || TERMINATORS.contains(&character))
        .unwrap_or(text.len());
    let url = text[..end].trim_end_matches(TRAILING);
    (url.len() > scheme.len()).then_some(url)
}

/// Whether what follows is the rest of another scheme, as in `git+https://`.
fn ends_with_scheme_character(text: &str) -> bool {
    text.ends_with(|character: char| {
        character.is_ascii_alphanumeric() || matches!(character, '+' | '-' | '.')
    })
}
```

Create `crates/avandar-tui-document/src/target/token.rs`:

```rust
//! The word under a place in a line.

use avandar_tui_widgets::style::{cell_width, text_to_portable};
use unicode_segmentation::UnicodeSegmentation;

/// Punctuation that opens something around a token.
const LEADING: [char; 7] = ['`', '(', '[', '<', '"', '\'', '*'];
/// Punctuation that closes something around a token or ends a sentence.
const TRAILING: [char; 11] = ['`', ')', ']', '>', '"', '\'', ',', ';', '.', '*', ':'];

/// The token in `line` that covers `column`, in cells, without the
/// punctuation around it. `None` on whitespace or past the end.
///
/// Cells are counted as `text_to_portable` draws them, so a tab is one cell.
/// In a [`DocumentState`](crate::DocumentState), where a tab is wider and a
/// line wraps, use
/// [`token_under_cursor`](crate::DocumentState::token_under_cursor).
///
/// ```
/// use avandar_tui_document::token_at;
///
/// let line = "see (src/main.rs:12), then go on";
/// assert_eq!(token_at(line, 6), Some("src/main.rs:12"));
/// assert_eq!(token_at(line, 3), None);
/// ```
#[must_use]
pub fn token_at(line: &str, column: u32) -> Option<&str> {
    let column = usize::try_from(column).ok()?;
    let mut end = 0;
    let (offset, _) = line.grapheme_indices(true).find(|(_, cluster)| {
        end += cell_width(&text_to_portable(cluster));
        end > column
    })?;
    token_around(line, offset)
}

/// The token of `text` that holds `offset`, without the punctuation around it.
pub fn token_around(text: &str, offset: usize) -> Option<&str> {
    let is_on_text = !text.get(offset..)?.chars().next()?.is_whitespace();
    if !is_on_text {
        return None;
    }
    let start = text[..offset]
        .char_indices()
        .rev()
        .find(|(_, character)| character.is_whitespace())
        .map_or(0, |(start, character)| start + character.len_utf8());
    let end = text[offset..]
        .find(char::is_whitespace)
        .map_or(text.len(), |end| offset + end);
    let token = trim_token(&text[start..end]);
    (!token.is_empty()).then_some(token)
}

/// A token without the punctuation around it. A colon goes when nothing
/// follows it.
pub fn trim_token(token: &str) -> &str {
    token.trim_start_matches(LEADING).trim_end_matches(TRAILING)
}
```

Create `crates/avandar-tui-document/src/target/line_reference.rs`:

```rust
//! The line that follows a path: `:12`, `:L12`, `:L1-L6`, `:12:5`, `:12-20`.

use super::PathStyle;

/// A token without its line reference, and the first line it names. Line 0
/// becomes 1. A column is dropped.
pub fn split_line_reference(token: &str, path_style: PathStyle) -> (&str, Option<u32>) {
    let first = if path_style == PathStyle::Windows && starts_with_drive(token) {
        2
    } else {
        0
    };
    for (colon, _) in token[first..].match_indices(':') {
        let colon = first + colon;
        if let Some(line) = read_line(&token[colon + 1..]) {
            return (&token[..colon], Some(line));
        }
    }
    (token, None)
}

/// Whether a token starts with `C:\` or `C:/`.
const fn starts_with_drive(token: &str) -> bool {
    matches!(token.as_bytes(), [letter, b':', b'\\' | b'/', ..] if letter.is_ascii_alphabetic())
}

/// The first line of a reference, or `None` when `reference` is something
/// else.
fn read_line(reference: &str) -> Option<u32> {
    let (lines, column) = reference
        .split_once(':')
        .map_or((reference, None), |(lines, column)| (lines, Some(column)));
    if let Some(column) = column {
        read_number(column)?;
    }
    let (first, last) = lines
        .split_once('-')
        .map_or((lines, None), |(first, last)| (first, Some(last)));
    if let Some(last) = last {
        read_number(last.strip_prefix('L').unwrap_or(last))?;
    }
    read_number(first.strip_prefix('L').unwrap_or(first)).map(|line| line.max(1))
}

/// A number of ASCII digits. One that is too large is the largest there is.
fn read_number(digits: &str) -> Option<u32> {
    let is_number = !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit());
    is_number.then(|| digits.parse().unwrap_or(u32::MAX))
}
```

Create `crates/avandar-tui-document/src/target/mod.rs`:

```rust
//! What a token on screen names: an address, or a file with a line.

use std::fmt;
use std::path::{Path, PathBuf};

mod line_reference;
pub mod token;
pub mod urls;

use crate::open::platform::Platform;
use line_reference::split_line_reference;
use token::trim_token;
use urls::find_urls;

/// What a token in a text names. `Debug` shows its kind, length and line.
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Target {
    /// An `http` or `https` address.
    Url(String),
    /// A file or directory. Nothing has checked that it exists.
    Path(PathTarget),
}

/// A path, with the line a reference names. `Debug` shows its length and line.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct PathTarget {
    /// The path as written, without its line reference.
    pub path: PathBuf,
    /// The line, from 1.
    pub line: Option<u32>,
}

/// Which system's paths a text holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathStyle {
    /// `/` separates.
    Posix,
    /// `\` and `/` separate, and a path may start with a drive.
    Windows,
}

impl PathStyle {
    /// The style of the system this was built for.
    #[must_use]
    pub const fn native() -> Self {
        match Platform::current() {
            Platform::Windows => Self::Windows,
            Platform::MacOs | Platform::Linux => Self::Posix,
        }
    }
}

impl Target {
    /// Reads a token. `None` for a word that is neither a URL nor like a
    /// path.
    ///
    /// An address is one that [`find_urls`] finds in the token. A path holds a
    /// `.` or a `/`, or a `\` in the Windows style. A path with spaces is not
    /// recognized, because a token has none.
    ///
    /// ```
    /// use avandar_tui_document::{PathStyle, Target};
    ///
    /// let Some(Target::Path(target)) = Target::from_token("src/main.rs:12:5", PathStyle::Posix)
    /// else {
    ///     panic!("a path")
    /// };
    /// assert_eq!(target.path.to_str(), Some("src/main.rs"));
    /// assert_eq!(target.line, Some(12));
    /// assert_eq!(Target::from_token("word", PathStyle::Posix), None);
    /// ```
    #[must_use]
    pub fn from_token(token: &str, path_style: PathStyle) -> Option<Self> {
        let token = trim_token(token);
        if let Some(url) = find_urls(token).first() {
            return Some(Self::Url((*url).to_owned()));
        }
        if token.contains("://") {
            return None;
        }
        let (path, line) = split_line_reference(token, path_style);
        let is_like_a_path =
            path.contains(['.', '/']) || (path_style == PathStyle::Windows && path.contains('\\'));
        is_like_a_path.then(|| {
            Self::Path(PathTarget {
                path: PathBuf::from(path),
                line,
            })
        })
    }

    /// The same target with a relative path joined to `base_directory`.
    #[must_use]
    pub fn resolved_against(self, base_directory: &Path) -> Self {
        match self {
            Self::Url(_) => self,
            Self::Path(target) => Self::Path(PathTarget {
                path: base_directory.join(target.path),
                line: target.line,
            }),
        }
    }
}

impl fmt::Debug for Target {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Url(url) => formatter
                .debug_struct("Url")
                .field("num_bytes", &url.len())
                .finish_non_exhaustive(),
            Self::Path(target) => target.fmt(formatter),
        }
    }
}

impl fmt::Debug for PathTarget {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PathTarget")
            .field("num_bytes", &self.path.as_os_str().len())
            .field("line", &self.line)
            .finish_non_exhaustive()
    }
}
```

Create `crates/avandar-tui-document/src/open/platform.rs`:

```rust
//! The system this was built for. The only place in this crate that asks.

/// The systems whose commands this crate knows.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    /// macOS.
    MacOs,
    /// Linux, and any other Unix.
    Linux,
    /// Windows.
    Windows,
}

impl Platform {
    /// The system this was built for. Any other Unix counts as Linux.
    #[must_use]
    pub const fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else {
            Self::Linux
        }
    }
}
```

Create `crates/avandar-tui-document/src/open/mod.rs`:

```rust
//! Opening what a target names, without taking over the terminal.

pub mod platform;
```

Before layout the logical cursor is sufficient. Once rows exist, a
hidden header may borrow a different line's cell. Look up the original
token at that cell's source offset and leave the saved position intact.
A layout with no text under the replacement cursor has no target.

In `crates/avandar-tui-document/src/document/state.rs`, after:

```rust
use crate::row_window::{RowWindow, rows_moved};
```

add:

```rust

mod selection;
```

Create `crates/avandar-tui-document/src/document/state/selection.rs`:

```rust
//! The text under a cursor or a selection in the last layout.

use super::DocumentState;
use crate::document::DocumentPosition;
use crate::target::token::token_around;
use crate::target::{PathStyle, Target};

impl DocumentState {
    /// The whitespace-delimited token under the cursor, trimmed as
    /// [`token_at`](crate::token_at) trims it. A token broken over two rows is
    /// whole, and so is one in a table cell that was cut. Before layout
    /// the logical position determines the token. A hidden table header
    /// gives way to the character shown in its place.
    #[must_use]
    pub fn token_under_cursor(&self) -> Option<&str> {
        let position = self.token_position()?;
        token_around(self.document.line_text(position.line)?, position.offset)
    }

    /// The saved place, unless the last layout substituted another line.
    fn token_position(&self) -> Option<DocumentPosition> {
        let saved = self.cursor()?;
        if self.layout_key.is_none() {
            return Some(saved);
        }
        let cell = self.cursor_cell()?;
        let row = self.rows().get(cell.row)?;
        let line = row.document_line();
        if line == saved.line {
            return Some(saved);
        }
        let offset = row.source_at(cell.column)?.start;
        Some(DocumentPosition { line, offset })
    }

    /// What the token under the cursor names.
    #[must_use]
    pub fn target_under_cursor(&self, path_style: PathStyle) -> Option<Target> {
        Target::from_token(self.token_under_cursor()?, path_style)
    }
}
```

In `crates/avandar-tui-document/src/lib.rs`, replace:

```rust
mod markdown;
```

with:

```rust
mod markdown;
mod open;
```

In `crates/avandar-tui-document/src/lib.rs`, replace:

```rust
mod surface;
```

with:

```rust
mod surface;
mod target;
```

In `crates/avandar-tui-document/src/lib.rs`, replace:

```rust
#[cfg(feature = "mouse")]
pub use surface::DocumentSurface;
```

with:

```rust
pub use open::platform::Platform;
#[cfg(feature = "mouse")]
pub use surface::DocumentSurface;
pub use target::token::token_at;
pub use target::urls::find_urls;
pub use target::{PathStyle, PathTarget, Target};
```

- [x] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-document --all-features`

Expected: PASS. New are 14 in `targets`, 1 in
`redaction` and 3 doc tests.

- [x] **Step 5: Commit**

```sh
git add crates/avandar-tui-document
git commit -m "feat(document): read files, lines and addresses from a text"
```

### Task 3: A log that follows its end

**Files:**

- Create: `src/log/mod.rs`, `src/log/lines.rs`, `src/log/view.rs`,
  `src/log/tests.rs`
- Change: `src/lib.rs`, `src/row_window.rs`, `src/document/row.rs`
- Test: `tests/log.rs`, `tests/rows_as_lines.rs`, `tests/settings.rs`,
  `tests/redaction.rs`

- [x] **Step 1: Write the failing tests**

Create `crates/avandar-tui-document/tests/log.rs`:

```rust
//! A log follows its end until the reader scrolls away.

mod common;

use avandar_tui_document::{LineOverflow, LogOutcome, LogSettings, LogState};
use common::{cell, dark_theme, lines_to_text, position};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::Size;

const SIZE: Size = Size::new(20, 3);

fn number_lines(numbers: std::ops::Range<usize>) -> Vec<String> {
    numbers.map(|number| format!("line {number}")).collect()
}

fn create_log(max_lines: usize, num_lines: usize) -> LogState {
    let mut settings = LogSettings::default();
    settings.max_lines = max_lines;
    let mut log = LogState::new(settings);
    push_lines(&mut log, 0..num_lines);
    log.lay_out(SIZE, &dark_theme());
    log
}

fn push_lines(log: &mut LogState, numbers: std::ops::Range<usize>) {
    for line in number_lines(numbers) {
        log.push_line(line);
    }
}

/// What the view shows now.
fn shown(log: &LogState) -> Vec<String> {
    lines_to_text(&log.to_lines(SIZE, &dark_theme()))
}

#[test]
fn a_new_log_follows_its_end() {
    let mut log = create_log(100, 0);
    assert!(log.is_empty() && log.is_following());
    assert_eq!(shown(&log), [""; 0]);
    push_lines(&mut log, 0..5);
    assert_eq!(shown(&log), number_lines(2..5));
    push_lines(&mut log, 5..9);
    assert_eq!(shown(&log), number_lines(6..9));
    assert_eq!(log.num_lines(), 9);
}

#[test]
fn one_row_up_from_the_end_moves_at_once() {
    let mut log = create_log(100, 9);
    assert_eq!(log.scroll_by(-1), -1);
    assert!(!log.is_following());
    assert_eq!(shown(&log), number_lines(5..8));
    push_lines(&mut log, 9..12);
    assert_eq!(shown(&log), number_lines(5..8));
}

#[test]
fn reaching_the_last_row_follows_again() {
    let mut log = create_log(100, 9);
    log.scroll_by(-4);
    assert_eq!(log.scroll_by(3), 3);
    assert!(!log.is_following());
    assert_eq!(log.scroll_by(9), 1);
    assert!(log.is_following());
    push_lines(&mut log, 9..10);
    assert_eq!(shown(&log), number_lines(7..10));
}

#[test]
fn the_start_and_the_end_are_one_call_away() {
    let mut log = create_log(100, 9);
    push_lines(&mut log, 9..12);
    log.scroll_to_start();
    assert!(!log.is_following());
    assert_eq!(shown(&log), number_lines(0..3));
    log.scroll_to_end();
    assert!(log.is_following());
    assert_eq!(shown(&log), number_lines(9..12));
}

#[test]
fn a_log_can_start_at_its_first_line() {
    let mut log = LogState::new(LogSettings::default());
    push_lines(&mut log, 0..9);
    log.scroll_to_start();
    log.lay_out(SIZE, &dark_theme());
    assert_eq!(shown(&log), number_lines(0..3));
    assert!(!log.is_following());
}

#[test]
fn a_log_that_fits_keeps_following() {
    let mut log = create_log(100, 3);
    assert_eq!(log.scroll_by(-1), 0);
    log.scroll_to_start();
    assert!(log.is_following());
    push_lines(&mut log, 3..4);
    assert_eq!(shown(&log), number_lines(1..4));
}

#[test]
fn the_text_in_view_stays_when_old_lines_go() {
    let mut log = create_log(10, 10);
    log.scroll_by(-3);
    assert_eq!(shown(&log), number_lines(4..7));
    push_lines(&mut log, 10..13);
    assert_eq!(log.num_lines(), 10);
    assert_eq!(shown(&log), number_lines(4..7));
    log.lay_out(SIZE, &dark_theme());
    assert_eq!(log.scroll_offset(), cell(1, 0));
    // The text in view goes, so the oldest line left is shown.
    push_lines(&mut log, 13..19);
    assert_eq!(shown(&log), number_lines(9..12));
    // All of the laid out lines go at once.
    log.lay_out(SIZE, &dark_theme());
    push_lines(&mut log, 19..50);
    assert_eq!(shown(&log), number_lines(40..43));
    assert!(!log.is_following());
}

#[test]
fn a_following_log_shows_its_end_when_old_lines_go() {
    let mut log = create_log(10, 10);
    push_lines(&mut log, 10..15);
    assert_eq!(shown(&log), number_lines(12..15));
    log.lay_out(SIZE, &dark_theme());
    assert_eq!(log.rows().len(), 10);
    assert_eq!(log.rows()[0].document_line(), 0);
}

#[test]
fn a_wrapped_line_stays_in_view_at_another_width() {
    let mut log = LogState::new(LogSettings::default());
    for _ in 0..4 {
        log.push_line("one two three four five six");
    }
    log.lay_out(Size::new(9, 2), &dark_theme());
    log.scroll_by(-4);
    let first_words = |log: &LogState, width| {
        lines_to_text(&log.to_lines(Size::new(width, 2), &dark_theme()))[0].clone()
    };
    assert_eq!(first_words(&log, 9), "four five");
    assert_eq!(first_words(&log, 14), "four five six");
    log.lay_out(Size::new(0, 0), &dark_theme());
    assert_eq!(first_words(&log, 9), "four five");
}

#[test]
fn replaced_lines_keep_the_place_and_the_following() {
    let mut log = create_log(100, 9);
    log.replace_lines(number_lines(0..12));
    assert!(log.is_following());
    assert_eq!(shown(&log), number_lines(9..12));
    log.scroll_by(-5);
    for num_lines in [12, 20] {
        log.replace_lines(number_lines(0..num_lines));
        assert!(!log.is_following());
        assert_eq!(shown(&log), number_lines(4..7));
    }
    log.replace_lines(number_lines(0..5));
    assert_eq!(shown(&log), number_lines(2..5));
    log.clear();
    assert!(log.is_empty() && log.is_following() && log.rows().is_empty());
}

#[test]
fn replaced_lines_are_cut_to_the_most_kept() {
    let mut log = create_log(4, 9);
    log.replace_lines(number_lines(0..12));
    assert_eq!(log.num_lines(), 4);
    assert_eq!(shown(&log), number_lines(9..12));
    let mut log = create_log(0, 9);
    assert!(log.is_empty());
    log.replace_lines(number_lines(0..2));
    assert!(log.is_empty());
}

#[test]
fn a_long_log_scrolls_past_65535_rows() {
    let mut log = create_log(100_000, 70_000);
    assert_eq!(log.scroll_offset(), cell(69_997, 0));
    assert_eq!(log.scroll_by(-10), -10);
    assert_eq!(shown(&log), number_lines(69_987..69_990));
}

#[test]
fn wide_lines_wrap_or_scroll_sideways() {
    let mut log = LogState::new(LogSettings::default());
    log.push_line("a long line of a log, in rows");
    assert_eq!(shown(&log), ["a long line of a", "log, in rows"]);
    let mut settings = LogSettings::default();
    settings.overflow = LineOverflow::Scroll;
    let mut log = LogState::new(settings);
    log.push_line("a long line of a log, in rows");
    log.push_line("short");
    log.lay_out(SIZE, &dark_theme());
    assert_eq!(shown(&log), ["a long line of a log", "short"]);
    log.scroll_sideways(100);
    assert_eq!(log.scroll_offset(), cell(0, 9));
    assert_eq!(shown(&log), ["ine of a log, in rows".get(1..).unwrap(), ""]);
}

#[test]
fn the_keys_scroll_by_rows_pages_and_to_the_ends() {
    let mut log = create_log(100, 20);
    assert_eq!(log.page_rows(), 3);
    for (code, first) in [
        (KeyCode::Up, 16),
        (KeyCode::PageUp, 13),
        (KeyCode::Down, 14),
        (KeyCode::PageDown, 17),
        (KeyCode::Home, 0),
        (KeyCode::End, 17),
    ] {
        assert_eq!(log.handle_key(&KeyEvent::from(code)), LogOutcome::Consumed);
        assert_eq!(log.scroll_offset().row, first, "{code}");
        assert_eq!(log.is_following(), first == 17);
    }
}

#[test]
fn every_other_key_is_left_to_the_app() {
    let mut log = create_log(100, 20);
    let release = KeyEvent::new_with_kind(KeyCode::Up, KeyModifiers::NONE, KeyEventKind::Release);
    for key in [
        release,
        KeyEvent::new(KeyCode::Up, KeyModifiers::ALT),
        KeyEvent::new(KeyCode::Home, KeyModifiers::CONTROL),
        KeyEvent::from(KeyCode::Left),
        KeyEvent::from(KeyCode::Char('k')),
    ] {
        assert_eq!(log.handle_key(&key), LogOutcome::Ignored, "{key:?}");
    }
    assert!(log.is_following());
}

#[test]
fn text_is_read_from_the_lines_kept() {
    let mut log = LogState::new(LogSettings::default());
    log.push_line("one two  three");
    log.push_line("four");
    log.lay_out(Size::new(8, 3), &dark_theme());
    let range = log.positions_between(cell(0, 4), cell(2, 1));
    assert_eq!(range, position(0, 4)..position(1, 2));
    assert_eq!(log.source_text(range), "two  three\nfo");
    assert_eq!(log.source_text(position(1, 0)..position(9, 0)), "four");
    assert_eq!(log.source_text(position(1, 0)..position(0, 3)), "");
}

#[test]
fn positions_count_from_the_oldest_line_kept() {
    let mut log = create_log(3, 3);
    let first_word = (cell(1, 0), cell(1, 5));
    push_lines(&mut log, 3..4);
    let range = log.positions_between(first_word.0, first_word.1);
    assert_eq!(range, position(0, 0)..position(0, 6));
    assert_eq!(log.source_text(range), "line 1");
    push_lines(&mut log, 4..5);
    let range = log.positions_between(first_word.0, first_word.1);
    assert_eq!(log.source_text(range), "");
}
```

In `crates/avandar-tui-document/tests/rows_as_lines.rs`, replace:

```rust
    Document, DocumentMotion, DocumentOutcome, DocumentSettings, DocumentState, LineOverflow,
```

with:

```rust
    Document, DocumentMotion, DocumentOutcome, DocumentSettings, DocumentState, LineOverflow,
    LogSettings, LogState,
```

In `crates/avandar-tui-document/tests/rows_as_lines.rs`, replace:

```rust
    Document::from_lines([
```

with:

```rust
    Document::from_lines(styled_lines())
}

fn styled_lines() -> [Line<'static>; 5] {
    [
```

In `crates/avandar-tui-document/tests/rows_as_lines.rs`, replace:

```rust
    ])
```

with:

```rust
    ]
```

In `crates/avandar-tui-document/tests/rows_as_lines.rs`, replace:

```rust
#[test]
fn a_size_without_cells_gives_no_rows_and_forgets_nothing() {
```

with:

```rust
#[test]
fn a_log_draws_its_lines_at_every_size() {
    let theme = dark_theme();
    for (overflow, rows) in [(LineOverflow::Wrap, 0), (LineOverflow::Scroll, -2)] {
        for width in 0..=40 {
            for height in 0..=12 {
                let size = Size::new(width, height);
                let mut settings = LogSettings::default();
                settings.overflow = overflow;
                let mut log = LogState::new(settings);
                log.replace_lines(styled_lines());
                log.lay_out(size, &theme);
                log.scroll_by(rows);
                log.push_line("one more line");
                let lines = log.to_lines(size, &theme);
                let mut buffer = Buffer::empty(Rect::from((Position::ORIGIN, size)));
                log.to_widget_mut(&theme).render(buffer.area, &mut buffer);
                assert_eq!(buffer, draw_lines(&lines, size), "at {size}");
                assert_eq!(log.to_lines(size, &theme), lines, "after drawing at {size}");
                assert_eq!(log.page_rows(), height);
            }
        }
    }
}

#[test]
fn a_size_without_cells_gives_no_rows_and_forgets_nothing() {
```

In `crates/avandar-tui-document/tests/settings.rs`, replace:

```rust
use avandar_tui_document::{DocumentSettings, LineOverflow};
```

with:

```rust
use avandar_tui_document::{DocumentSettings, LineOverflow, LogSettings};
```

In `crates/avandar-tui-document/tests/settings.rs`, replace:

```rust
    assert_ne!(settings, avandar_tui_document::MarkdownSettings::default());
}
```

with:

```rust
    assert_ne!(settings, avandar_tui_document::MarkdownSettings::default());
}

#[test]
fn log_settings_can_be_changed_field_by_field() {
    let mut settings = LogSettings::default();
    assert_eq!(settings.max_lines, 10_000);
    assert_eq!(settings.overflow, LineOverflow::Wrap);
    settings.max_lines = 5;
    settings.overflow = LineOverflow::Scroll;
    assert_ne!(settings, LogSettings::default());
}
```

In `crates/avandar-tui-document/tests/redaction.rs`, replace:

```rust
use avandar_tui_document::{Document, DocumentMotion, DocumentOutcome, PathStyle, Target};
use common::{create_view, dark_theme};
```

with:

```rust
use avandar_tui_document::{
    Document, DocumentMotion, DocumentOutcome, LogSettings, LogState, PathStyle, Target,
};
use common::{create_view, dark_theme};
use ratatui::layout::Size;
```

In `crates/avandar-tui-document/tests/redaction.rs`, replace:

```rust
#[test]
fn a_target_shows_no_path() {
```

with:

```rust
#[test]
fn a_log_shows_no_text() {
    let mut log = LogState::new(LogSettings::default());
    log.push_line(format!("a line with {MARKER}"));
    log.lay_out(Size::new(20, 5), &dark_theme());
    assert_no_marker(&log);
    assert_no_marker(&log.rows()[0]);
    assert_no_marker(&log.to_widget_mut(&dark_theme()));
}

#[test]
fn a_target_shows_no_path() {
```

- [x] **Step 2: Run them**

Run: `cargo test -p avandar-tui-document --test log`

Expected: FAIL, does not compile: "unresolved imports
`avandar_tui_document::LogOutcome`, `avandar_tui_document::LogSettings`,
`avandar_tui_document::LogState`".

- [x] **Step 3: Write the log**

Pushing a line only stores it and counts how many went. The next layout takes the
rows of those out, wraps what came, and goes to the last page when the log
follows. A scroll works on the rows the reader sees, so one row up from the end is
one row, even when lines came since.

Create `crates/avandar-tui-document/src/log/lines.rs`:

```rust
//! The lines a log keeps.

use crate::document::logical_line::LogicalLine;

/// Lines that go from the front as others come at the end, and stay next to
/// each other in memory.
#[derive(Clone, Default)]
pub struct LineBuffer {
    lines: Vec<LogicalLine>,
    /// How many of them are gone. They are removed many at a time.
    num_gone: usize,
}

impl LineBuffer {
    /// The lines kept, from the oldest.
    pub fn as_slice(&self) -> &[LogicalLine] {
        &self.lines[self.num_gone..]
    }

    /// How many lines are kept.
    pub const fn len(&self) -> usize {
        self.lines.len() - self.num_gone
    }

    /// Adds a line at the end.
    pub fn push(&mut self, line: LogicalLine) {
        self.lines.push(line);
    }

    /// Drops the oldest lines past `max_lines` and returns how many went.
    pub fn keep_last(&mut self, max_lines: usize) -> usize {
        let num_dropped = self.len().saturating_sub(max_lines);
        self.num_gone += num_dropped;
        if self.num_gone > self.len() {
            self.lines.drain(..self.num_gone);
            self.num_gone = 0;
        }
        num_dropped
    }
}

impl FromIterator<LogicalLine> for LineBuffer {
    fn from_iter<I: IntoIterator<Item = LogicalLine>>(lines: I) -> Self {
        Self {
            lines: lines.into_iter().collect(),
            num_gone: 0,
        }
    }
}
```

Create `crates/avandar-tui-document/src/log/mod.rs`:

```rust
//! A log that shows its newest lines until the reader scrolls away.

use std::borrow::Cow;
use std::fmt;
use std::ops::Range;

use avandar_tui_widgets::style::Theme;
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::Size;
use ratatui::text::Line;

mod lines;
pub mod view;

#[cfg(test)]
mod tests;

use crate::document::layout::{LayoutRules, lay_out_line};
use crate::document::logical_line::LogicalLine;
use crate::document::source::{join_lines, snap_range};
use crate::document::{
    DocumentCell, DocumentPosition, DocumentRow, DocumentSettings, LineOverflow,
};
use crate::row_window::RowWindow;
use lines::LineBuffer;

/// How a [`LogState`] behaves.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogSettings {
    /// The most lines kept. The oldest go first. Default: 10,000.
    pub max_lines: usize,
    /// What happens to a wide line. Default: `Wrap`.
    pub overflow: LineOverflow,
}

impl Default for LogSettings {
    fn default() -> Self {
        Self {
            max_lines: 10_000,
            overflow: LineOverflow::Wrap,
        }
    }
}

/// What a log did with a key.
#[non_exhaustive]
#[must_use]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogOutcome {
    /// Not for the log. The app handles it.
    Ignored,
    /// Handled. There is nothing for the app to do.
    Consumed,
}

/// A log that shows its newest lines until the reader scrolls away. `Debug`
/// shows counts and no text.
///
/// ```
/// use avandar_tui_document::{LogSettings, LogState};
/// use avandar_tui_widgets::Theme;
/// use ratatui::layout::Size;
///
/// let mut log = LogState::new(LogSettings::default());
/// let (size, theme) = (Size::new(20, 2), Theme::from_background(None, false));
/// for line in ["one", "two", "three"] {
///     log.push_line(line);
/// }
/// log.lay_out(size, &theme);
/// assert_eq!(log.to_lines(size, &theme)[1].to_string(), "three");
///
/// log.scroll_by(-1);
/// log.push_line("four");
/// assert!(!log.is_following());
/// assert_eq!(log.to_lines(size, &theme)[1].to_string(), "two");
/// ```
#[derive(Clone)]
pub struct LogState {
    settings: LogSettings,
    lines: LineBuffer,
    /// The oldest lines that went since the last layout.
    num_dropped: usize,
    /// How many lines the last layout had. Later ones have no rows yet.
    num_laid_out: usize,
    window: RowWindow,
    /// The width and theme the rows were laid out for.
    layout_key: Option<(u16, Theme)>,
    is_following: bool,
    #[cfg(test)]
    num_lines_wrapped: usize,
}

impl LogState {
    /// An empty log that follows its end.
    #[must_use]
    pub fn new(settings: LogSettings) -> Self {
        Self {
            settings,
            lines: LineBuffer::default(),
            num_dropped: 0,
            num_laid_out: 0,
            window: RowWindow::default(),
            layout_key: None,
            is_following: true,
            #[cfg(test)]
            num_lines_wrapped: 0,
        }
    }

    /// Adds a line at the end.
    pub fn push_line(&mut self, line: impl Into<Line<'static>>) {
        self.lines.push(LogicalLine::from_styled_line(&line.into()));
        self.num_dropped += self.lines.keep_last(self.settings.max_lines);
    }

    /// Shows these lines instead, for a log that was read again. Whether it
    /// follows, and otherwise the first line in view, stay as they were.
    pub fn replace_lines<L: Into<Line<'static>>>(&mut self, lines: impl IntoIterator<Item = L>) {
        self.forget_dropped_lines();
        self.lines = lines
            .into_iter()
            .map(|line| LogicalLine::from_styled_line(&line.into()))
            .collect();
        self.lines.keep_last(self.settings.max_lines);
        if let Some((_, theme)) = self.layout_key.take() {
            self.lay_out(self.window.size(), &theme);
        }
    }

    /// Removes every line and follows again.
    pub fn clear(&mut self) {
        self.replace_lines([""; 0]);
        self.scroll_to_end();
    }

    /// How many lines are kept.
    #[must_use]
    pub const fn num_lines(&self) -> usize {
        self.lines.len()
    }

    /// Whether no line is kept.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.num_lines() == 0
    }

    /// Whether the view stays at the end as lines arrive.
    #[must_use]
    pub const fn is_following(&self) -> bool {
        self.is_following
    }

    /// Lays the log out for a view of `size` and records its height as the
    /// page size. Drawing does this, and a host that uses only lines calls it.
    /// Only lines that came since the last time are wrapped, unless the width
    /// or the theme is another.
    pub fn lay_out(&mut self, size: Size, theme: &Theme) {
        self.forget_dropped_lines();
        let has_cells = size.width > 0 && size.height > 0;
        let key = has_cells.then_some((size.width, *theme));
        let width = if has_cells { size.width } else { 0 };
        let is_new = key.is_none() || self.layout_key != key;
        let first = if is_new { 0 } else { self.num_laid_out };
        let rows = self.wrap_lines_from(first, width, theme);
        #[cfg(test)]
        {
            self.num_lines_wrapped += self.num_lines() - first;
        }
        if is_new {
            self.window.set_rows(rows);
            self.layout_key = key;
        } else {
            self.window.push_rows(rows);
        }
        self.num_laid_out = self.lines.len();
        self.window.resize(size);
        if self.is_following && has_cells {
            self.window.scroll_to_row(self.window.last_first_row());
        }
    }

    /// Takes the rows of lines that went out of the layout.
    fn forget_dropped_lines(&mut self) {
        self.window.drop_lines(self.num_dropped);
        self.num_laid_out = self.num_laid_out.saturating_sub(self.num_dropped);
        self.num_dropped = 0;
    }

    fn wrap_lines_from(&self, first: usize, width: u16, theme: &Theme) -> Vec<DocumentRow> {
        let settings = DocumentSettings {
            text_overflow: self.settings.overflow,
            ..DocumentSettings::default()
        };
        let rules = LayoutRules {
            width,
            theme,
            settings: &settings,
        };
        let lines = self.lines.as_slice().iter().enumerate();
        lines
            .skip(first)
            .flat_map(|(index, line)| lay_out_line(line, index, rules))
            .collect()
    }

    /// The rows inside a view of `size`: exactly what
    /// [`LogView`](crate::LogView) draws.
    #[must_use]
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>> {
        let is_current = self.layout_key == Some((size.width, *theme))
            && self.window.size() == size
            && self.num_dropped == 0
            && self.num_laid_out == self.lines.len();
        if is_current {
            return self.window.visible_lines();
        }
        let mut state = self.clone();
        state.lay_out(size, theme);
        state.window.visible_lines()
    }

    /// Every row of the last layout.
    #[must_use]
    pub fn rows(&self) -> &[DocumentRow] {
        self.window.rows()
    }

    /// The cell shown at the top left of the view.
    #[must_use]
    pub const fn scroll_offset(&self) -> DocumentCell {
        self.window.first()
    }

    /// The text between two cells of the last layout, both included, as
    /// positions for [`LogState::source_text`]. Lines are counted from the
    /// oldest one kept.
    #[must_use]
    pub fn positions_between(
        &self,
        first: DocumentCell,
        last: DocumentCell,
    ) -> Range<DocumentPosition> {
        let positions = self.window.positions_between(first, last);
        self.to_kept_position(positions.start)..self.to_kept_position(positions.end)
    }

    /// A position of the last layout, counted from the oldest line kept.
    fn to_kept_position(&self, position: DocumentPosition) -> DocumentPosition {
        position
            .line
            .checked_sub(self.num_dropped)
            .map_or_else(DocumentPosition::default, |line| DocumentPosition {
                line,
                offset: position.offset,
            })
    }

    /// The text from one position to another, its lines joined with `\n`. The
    /// same as [`Document::source_text`](crate::Document::source_text).
    #[must_use]
    pub fn source_text(&self, range: Range<DocumentPosition>) -> Cow<'_, str> {
        let lines = self.lines.as_slice();
        snap_range(lines, range).map_or(Cow::Borrowed(""), |range| join_lines(lines, range))
    }

    /// Up, Down, PageUp, PageDown, Home and End. Every other key is ignored.
    pub fn handle_key(&mut self, key: &KeyEvent) -> LogOutcome {
        if key.kind == KeyEventKind::Release || key.modifiers != KeyModifiers::NONE {
            return LogOutcome::Ignored;
        }
        let page_rows = i32::from(self.page_rows());
        match key.code {
            KeyCode::Up => self.scroll_by(-1),
            KeyCode::Down => self.scroll_by(1),
            KeyCode::PageUp => self.scroll_by(-page_rows),
            KeyCode::PageDown => self.scroll_by(page_rows),
            KeyCode::Home => {
                self.scroll_to_start();
                0
            }
            KeyCode::End => {
                self.scroll_to_end();
                0
            }
            _ => return LogOutcome::Ignored,
        };
        LogOutcome::Consumed
    }

    /// Scrolls by `rows` and returns the rows moved. Moving up stops
    /// following. Reaching the last row starts it again.
    pub fn scroll_by(&mut self, rows: i32) -> i32 {
        let moved = self.window.scroll_by(rows);
        self.is_following = self.window.first().row == self.window.last_first_row();
        moved
    }

    /// Scrolls sideways by `columns` cells, up to the widest row. Lines are
    /// wider than the view only with [`LineOverflow::Scroll`].
    pub fn scroll_sideways(&mut self, columns: i32) {
        self.window.scroll_sideways(columns);
    }

    /// Shows the first row and stops following, unless the log fits the view.
    pub fn scroll_to_start(&mut self) {
        if let Some((_, theme)) = self.layout_key {
            self.lay_out(self.window.size(), &theme);
        }
        self.window.scroll_to_row(0);
        self.is_following = self.layout_key.is_some() && self.window.last_first_row() == 0;
    }

    /// Shows the last row and follows.
    pub fn scroll_to_end(&mut self) {
        self.window.scroll_to_row(self.window.last_first_row());
        self.is_following = true;
    }

    /// The height given to the last layout. 0 before the first.
    #[must_use]
    pub const fn page_rows(&self) -> u16 {
        self.window.size().height
    }
}

impl fmt::Debug for LogState {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LogState")
            .field("settings", &self.settings)
            .field("num_lines", &self.num_lines())
            .field("num_rows", &self.rows().len())
            .field("is_following", &self.is_following)
            .field("scroll_offset", &self.scroll_offset())
            .finish_non_exhaustive()
    }
}
```

Create `crates/avandar-tui-document/src/log/view.rs`:

```rust
//! Drawing a log.

use avandar_tui_widgets::style::Theme;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

use super::LogState;
use crate::row_window::render_lines;

/// Draws a [`LogState`]. Made by [`LogState::to_widget_mut`]. `Debug` shows
/// what the state's does.
#[derive(Debug)]
pub struct LogView<'a> {
    state: &'a mut LogState,
    theme: &'a Theme,
}

impl LogState {
    /// The view, drawn with `theme`. Drawing keeps the layout it made.
    pub const fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> LogView<'a> {
        LogView { state: self, theme }
    }
}

impl Widget for LogView<'_> {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let area = area.intersection(buffer.area);
        self.state.lay_out(area.as_size(), self.theme);
        let lines = self.state.to_lines(area.as_size(), self.theme);
        render_lines(&lines, area, buffer);
    }
}
```

Create `crates/avandar-tui-document/src/log/tests.rs`:

```rust
//! How many lines a log wraps.

use avandar_tui_widgets::style::{Palette, Theme};
use ratatui::layout::Size;

use super::{LogSettings, LogState};

const DARK: Theme = Theme::from_palette(Palette::Dark);

#[test]
fn a_new_line_wraps_that_line_only() {
    let settings = LogSettings {
        max_lines: 50,
        ..LogSettings::default()
    };
    let mut log = LogState::new(settings);
    log.replace_lines(["one two three"; 50]);
    let size = Size::new(8, 4);
    log.lay_out(size, &DARK);
    assert_eq!(log.num_lines_wrapped, 50);
    log.push_line("four five six");
    log.lay_out(size, &DARK);
    log.lay_out(Size::new(8, 9), &DARK);
    log.scroll_by(-3);
    assert_eq!(log.num_lines_wrapped, 51);
    log.lay_out(Size::new(9, 4), &DARK);
    log.lay_out(Size::new(9, 4), &Theme::from_palette(Palette::Light));
    assert_eq!(log.num_lines_wrapped, 151);
}
```

In `crates/avandar-tui-document/src/row_window.rs`, replace:

```rust
        self.wanted_row = self.row_of(self.anchor);
```

with:

```rust
        self.wanted_row = self.row_of(self.anchor);
    }

    /// Adds the rows of lines that came at the end.
    pub fn push_rows(&mut self, rows: Vec<DocumentRow>) {
        let widest_row = rows.iter().map(DocumentRow::num_cells).max().unwrap_or(0);
        self.widest_row = self.widest_row.max(widest_row);
        self.rows.extend(rows);
    }

    /// Takes the first `num_lines` lines out and counts the others from 0.
    /// The text in view stays in view, or the first row that is left.
    pub fn drop_lines(&mut self, num_lines: usize) {
        if num_lines == 0 {
            return;
        }
        let num_rows = rows_of_line(&self.rows, num_lines).start;
        self.rows.drain(..num_rows);
        self.widest_row = 0;
        for row in &mut self.rows {
            row.move_to_line(row.document_line() - num_lines);
            self.widest_row = self.widest_row.max(row.num_cells());
        }
        self.first.row = self.first.row.saturating_sub(num_rows);
        self.wanted_row = self.wanted_row.saturating_sub(num_rows);
        let line = self.anchor.position.line.checked_sub(num_lines);
        self.anchor = line.map_or_else(RowAnchor::default, |line| {
            let mut anchor = self.anchor;
            anchor.position.line = line;
            anchor
        });
```

In `crates/avandar-tui-document/src/document/row.rs`, replace:

```rust
            .map_or(self.num_cells, |drawn| drawn.column)
```

with:

```rust
            .map_or(self.num_cells, |drawn| drawn.column)
    }

    /// Says which line the row belongs to after earlier lines went.
    pub(crate) const fn move_to_line(&mut self, document_line: usize) {
        self.document_line = document_line;
```

In `crates/avandar-tui-document/src/lib.rs`, after:

```rust
mod document;
```

add:

```rust
mod log;
```

In `crates/avandar-tui-document/src/lib.rs`, before:

```rust
#[cfg(feature = "markdown")]
pub use markdown::{MarkdownSettings, markdown_to_lines};
```

add:

```rust
pub use log::view::LogView;
pub use log::{LogOutcome, LogSettings, LogState};
```

- [x] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-document --all-features`

Expected: PASS. New are 17 in `log`, 1 in the crate, 1 in
`rows_as_lines`, 1 in `settings`, 1 in `redaction` and 1 doc test.

- [x] **Step 5: Commit**

```sh
git add crates/avandar-tui-document
git commit -m "feat(document): show a log that follows its end"
```

### Task 4: Select log lines and copy table records (ATK-77 and ATK-82)

**Files:**

- Change: `src/surface.rs`, `src/log/mod.rs`, `src/row_window.rs`,
  `src/document/state.rs`, `src/document/state/selection.rs`
- Test: `tests/surface.rs`, `tests/redaction.rs`, `tests/copying.rs`

- [x] **Step 1: Write the failing tests**

First isolate the copy cases while the document still builds without log
selection. Use the existing helpers. `assert_copies` also checks both
directions through `positions_between` without a mouse.

Append to `crates/avandar-tui-document/tests/copying.rs`:

```rust

fn assert_drag(state: &mut DocumentState, start: Cell, end: Cell, expected: &str) {
    let end = last_cell(state, end);
    assert_copies(state, start, end, expected);
    assert_eq!(copy(state, end, start), expected);
}

#[test]
fn whole_records_keep_an_empty_first_column() {
    let table = "| File | Why |\n|-|-|\n| | one |\n| | two |\n| | end |";
    for width in [8, 14, 60] {
        let mut state = markdown(table, width);
        for (index, expected) in ["\tone", "\ttwo", "\tend"].into_iter().enumerate() {
            let row = state.rows().iter()
                .position(|row| row.document_line() == index + 1).unwrap();
            let mut surface = state.to_surface_mut();
            let range = surface.line_at(i64::try_from(row).unwrap());
            assert_eq!(surface.text(range), expected, "at {width}, record {index}");
            let backward = ContentRange::new(range.end, range.start);
            assert_eq!(surface.text(backward), expected);
            let cell_of = |point: ContentPoint| (usize::try_from(point.line).unwrap(), point.column);
            assert_drag(&mut state, cell_of(range.start), cell_of(range.end), expected);
        }
    }
    let mut grid = markdown(table, 60);
    assert_drag(&mut grid, (4, 1), (4, 10), "tw");
    let mut stack = markdown(table, 8);
    assert_drag(&mut stack, (0, 0), END, "\tone\n\ttwo\n\tend");
}

#[test]
fn only_a_selected_source_header_is_copied() {
    let header = "| File | Status |\n|-|-|";
    let one = format!("{header}\n| a.rs | done |");
    let many = format!("{one}\n| b.rs | next |");
    for (table, records) in [(&one, "a.rs\tdone"), (&many, "a.rs\tdone\nb.rs\tnext")] {
        let mut grid = markdown(table, 30);
        assert_drag(&mut grid, (0, 0), END, &format!("File\tStatus\n{records}"));
        assert_drag(&mut grid, (2, 0), END, records);
        assert_drag(&mut grid, (0, 0), (0, 16), "");
        let mut stack = markdown(table, 8);
        assert_drag(&mut stack, (0, 0), END, records);
        assert_drag(&mut stack, (0, 0), (0, 4), "");
        assert_drag(&mut stack, (1, 0), (1, 1), "a.");
        let mut surface = stack.to_surface_mut();
        let first = surface.line_at(1);
        assert_eq!(surface.text(first), "a.rs\tdone");
        for width in [8, 30] {
            let mut crossed = markdown(&format!("intro\n\n{table}"), width);
            assert_drag(&mut crossed, (0, 0), END, &format!("intro\n\nFile\tStatus\n{records}"));
        }
    }
    for width in [8, 30] {
        assert_drag(&mut markdown(header, width), (0, 0), END, "File\tStatus");
    }
    assert_drag(&mut markdown(SHORT_ROW, 8), (0, 0), END, "a.rs\nb.rs\tdone");
    let mut trailing = markdown("| A | B |\n|-|-|\n| x | |", 8);
    assert_eq!(copy(&mut trailing, (0, 0), END), "x");
}
```

Run `cargo test -p avandar-tui-document --all-features --test copying`.
Expect ATK-77 to fail on a missing tab. ATK-82 pins the existing stacked
layout, including the one-record case. The two gestures can select
identical cells. Do not add a second header, infer a gesture from the
number of records, or give repeated labels source bytes.

In `crates/avandar-tui-document/tests/surface.rs`, replace:

```rust
use avandar_tui_document::{Document, DocumentRow};
use common::{FAMILY, create_view, create_view_without_cursor};
```

with:

```rust
use avandar_tui_document::{Document, DocumentRow, LogSettings, LogState};
use common::{FAMILY, create_view, create_view_without_cursor, dark_theme};
use ratatui::layout::Size;
```

In `crates/avandar-tui-document/tests/surface.rs`, replace:

```rust
    assert_eq!(surface.scroll_by(1), 0);
}
```

with:

```rust
    assert_eq!(surface.scroll_by(1), 0);
}

fn create_log(max_lines: usize, lines: &str) -> LogState {
    let mut settings = LogSettings::default();
    settings.max_lines = max_lines;
    let mut log = LogState::new(settings);
    for line in lines.lines() {
        log.push_line(line.to_owned());
    }
    log
}

#[test]
fn log_copies_use_the_last_layout_and_snap_once() {
    let source = "\u{1F1FA}\u{200B}\u{1F1F8}\u{1F1E8}x";
    let mut log = create_log(2, &format!("a\n{source}"));
    let size = Size::new(2, 4);
    log.lay_out(size, &dark_theme());
    let range = ContentRange::new(create_point(1, 1), create_point(2, 0));
    assert_eq!(log.to_surface_mut().text(range), &source[..15]);
    log.push_line("b");
    assert_eq!(log.to_surface_mut().text(range), &source[..15]);
    log.lay_out(size, &dark_theme());
    assert_eq!(log.to_surface_mut().text(range), &source[..15]);
}

#[test]
fn a_log_follows_the_shared_contract() {
    let mut log = create_log(100, &fixture_text());
    log.scroll_to_start();
    log.lay_out(Size::new(WIDTH, VISIBLE_ROWS), &dark_theme());
    log.scroll_by(1);
    assert_surface_contract(&mut log.to_surface_mut());
}

#[test]
fn a_selection_in_a_log_stays_on_its_text_while_old_lines_go() {
    let size = Size::new(12, 3);
    let mut log = create_log(4, "zero\none two three four\nfive\nsix");
    log.lay_out(size, &dark_theme());
    // From "three" on the second row of its line to the line after it.
    let range = ContentRange::new(create_point(2, 0), create_point(3, 1));
    let selected = "three four\nfi";
    assert_eq!(log.to_surface_mut().text(range), selected);
    // The first line goes. The rows are the same until the next layout.
    log.push_line("seven");
    assert_eq!(log.to_surface_mut().text(range), selected);
    log.lay_out(size, &dark_theme());
    assert_eq!(log.to_surface_mut().line_bounds(), 1..=5);
    assert_eq!(log.to_surface_mut().text(range), selected);
    assert_eq!(log.to_surface_mut().origin(), create_point(3, 0));
    // A part of the selection goes, and then all of it.
    log.push_line("eight");
    log.lay_out(size, &dark_theme());
    assert_eq!(log.to_surface_mut().text(range), "fi");
    log.push_line("nine");
    log.lay_out(size, &dark_theme());
    let mut surface = log.to_surface_mut();
    assert_eq!(surface.line_bounds(), 4..=7);
    assert_eq!(surface.text(range), "");
    assert_eq!(
        surface.line_at(3),
        ContentRange::new(create_point(3, 0), create_point(3, 0))
    );
    // Lines read again are numbered from 0.
    log.replace_lines(["ten", "eleven"]);
    assert_eq!(log.to_surface_mut().line_bounds(), 0..=1);
}
```

In `crates/avandar-tui-document/tests/redaction.rs`, replace:

```rust
    assert_no_marker(&log.to_widget_mut(&dark_theme()));
```

with:

```rust
    assert_no_marker(&log.to_widget_mut(&dark_theme()));
    #[cfg(feature = "mouse")]
    assert_no_marker(&log.to_surface_mut());
```

- [x] **Step 2: Run them**

Run: `cargo test -p avandar-tui-document --all-features --test surface`

Expected: FAIL, does not compile: "no method named `to_surface_mut` found for
struct `LogState`".

- [x] **Step 3: Give the surface a log**

Keep the common `RowWindow` cell rules for ordinary selections. Only
the document knows whether a logical line is a table record. Restore
its leading separators if the first record is covered in full, using
the same extents as `line_at`. This keeps the public source range and
the mouse copy in agreement without changing logs or plain text.

In `crates/avandar-tui-document/src/document/state.rs`, replace:

```rust
        self.window.positions_between(first, last)
```

with:

```rust
        let positions = self.window.positions_between(first, last);
        #[cfg(feature = "markdown")]
        if positions.start.offset > 0
            && self.covers_record(first.min(last), first.max(last), positions.start.line)
        {
            let start = DocumentPosition { line: positions.start.line, offset: 0 };
            return start..positions.end;
        }
        positions
```

Append to `crates/avandar-tui-document/src/document/state/selection.rs`:

```rust

#[cfg(feature = "markdown")]
use crate::document::DocumentCell;

#[cfg(feature = "markdown")]
impl DocumentState {
    /// Whether the selected cells include this record from its first
    /// column through the last cell of its last row.
    pub(super) fn covers_record(&self, start: DocumentCell, end: DocumentCell, line: usize) -> bool {
        use crate::document::logical_line::LineKind;
        use crate::row_window::rows_of_line;

        let Some(record) = self.document.lines.get(line) else {
            return false;
        };
        if start.column != 0 || !matches!(record.kind, LineKind::TableRow(_))
            || !record.text.starts_with('\t')
        {
            return false;
        }
        let rows = rows_of_line(self.rows(), line);
        if rows.is_empty() || start.row != rows.start {
            return false;
        }
        let last = rows.end - 1;
        let column = self.rows()[last].num_cells().saturating_sub(1);
        end >= DocumentCell { row: last, column }
    }
}
```

The log counts the rows that went since every line was laid out. The surface adds
that number to its rows, so a selection made before keeps its text. Both the rows
and the text it reads are those of the last layout, because that is what the
reader sees.

In `crates/avandar-tui-document/src/row_window.rs`, replace:

```rust
    /// The text in view stays in view, or the first row that is left.
    pub fn drop_lines(&mut self, num_lines: usize) {
        if num_lines == 0 {
            return;
```

with:

```rust
    /// The text in view stays in view, or the first row that is left. Returns
    /// how many rows went.
    pub fn drop_lines(&mut self, num_lines: usize) -> usize {
        if num_lines == 0 {
            return 0;
```

In `crates/avandar-tui-document/src/row_window.rs`, replace:

```rust
            anchor.position.line = line;
            anchor
        });
```

with:

```rust
            anchor.position.line = line;
            anchor
        });
        num_rows
```

Only `drop_lines` gains `num_rows`. Leave `row_of` unchanged.

In `crates/avandar-tui-document/src/log/mod.rs`, replace:

```rust
    is_following: bool,
```

with:

```rust
    is_following: bool,
    /// How many rows went from the front since every line was laid out.
    num_rows_gone: i64,
```

In `crates/avandar-tui-document/src/log/mod.rs`, replace:

```rust
            is_following: true,
```

with:

```rust
            is_following: true,
            num_rows_gone: 0,
```

In `crates/avandar-tui-document/src/log/mod.rs`, replace:

```rust
            self.window.set_rows(rows);
```

with:

```rust
            self.window.set_rows(rows);
            self.num_rows_gone = 0;
```

In `crates/avandar-tui-document/src/log/mod.rs`, replace:

```rust
        self.window.drop_lines(self.num_dropped);
```

with:

```rust
        let num_rows = self.window.drop_lines(self.num_dropped);
        let num_rows = i64::try_from(num_rows).unwrap_or(i64::MAX);
        self.num_rows_gone = self.num_rows_gone.saturating_add(num_rows);
```

In `crates/avandar-tui-document/src/log/mod.rs`, replace:

```rust
        self.window.size().height
    }
}
```

with:

```rust
        self.window.size().height
    }

    /// One line of the last layout. `None` when it is gone.
    #[cfg(feature = "mouse")]
    pub(crate) fn laid_out_line_text(&self, line: usize) -> Option<&str> {
        let line = line.checked_sub(self.num_dropped)?;
        self.lines
            .as_slice()
            .get(line)
            .map(|line| line.text.as_str())
    }

    /// The text between two cells, with lines counted as the last layout did.
    #[cfg(feature = "mouse")]
    pub(crate) fn laid_out_positions_between(
        &self,
        first: DocumentCell,
        last: DocumentCell,
    ) -> Range<DocumentPosition> {
        self.window.positions_between(first, last)
    }

    /// How many rows went from the front since every line was laid out.
    #[cfg(feature = "mouse")]
    pub(crate) const fn num_rows_gone(&self) -> i64 {
        self.num_rows_gone
    }
}
```

In `crates/avandar-tui-document/src/surface.rs`, replace:

```rust
use crate::document::{DocumentCell, DocumentPosition, DocumentRow, DocumentState};
```

with:

```rust
use crate::document::{DocumentCell, DocumentPosition, DocumentRow, DocumentState};
use crate::log::LogState;
```

In `crates/avandar-tui-document/src/surface.rs`, replace:

```rust
/// A document as something text can be selected in. Made by
/// [`DocumentState::to_surface_mut`]. `Debug` shows counts and no text.
///
/// A content line is a row of the last layout, not a logical line of the
/// document. There is nothing to select before [`DocumentState::lay_out`].
/// The points of a selection go stale when the width, the theme or the
/// document changes, which can make other rows.
```

with:

```rust
/// Lines and rows are those of the last layout, so that a selection stays on
/// its text while lines come and go.
impl SurfaceSource for LogState {
    fn rows(&self) -> &[DocumentRow] {
        Self::rows(self)
    }

    fn first_row(&self) -> i64 {
        self.num_rows_gone()
    }

    fn scroll_offset(&self) -> DocumentCell {
        Self::scroll_offset(self)
    }

    fn positions_between(
        &self,
        first: DocumentCell,
        last: DocumentCell,
    ) -> Range<DocumentPosition> {
        self.laid_out_positions_between(first, last)
    }

    fn line_text(&self, line: usize) -> Option<&str> {
        self.laid_out_line_text(line)
    }

    fn scroll_by(&mut self, rows: i32) -> i32 {
        Self::scroll_by(self, rows)
    }
}

/// A document or a log as something text can be selected in. Made by
/// [`DocumentState::to_surface_mut`] and [`LogState::to_surface_mut`].
/// `Debug` shows counts and no text.
///
/// A content line is a row of the last layout. Drop document selections
/// on width, theme or content changes. Log points survive eviction of
/// older lines until a new layout renumbers the rows, as described on
/// [`LogState::to_surface_mut`].
```

In `crates/avandar-tui-document/src/surface.rs`, replace:

```rust
    /// The document as something text can be selected in.
    ///
    /// A content line is a row of the last layout, so there is nothing to
    /// select before [`DocumentState::lay_out`]. The points of a selection go
    /// stale when the width, the theme or the document changes: drop the
    /// selection then.
```

with:

```rust
    /// The document as something text can be selected in.
    ///
    /// A content line is a row of the last layout, so there is nothing to
    /// select before [`DocumentState::lay_out`]. The points of a selection go
    /// stale when the width, the theme or the document changes: drop the
    /// selection then.
    pub fn to_surface_mut(&mut self) -> DocumentSurface<'_> {
        DocumentSurface { source: self }
    }
}

impl LogState {
    /// The log as something text can be selected in. Its rows are numbered
    /// from the first line the log held, so a selection stays on its text when
    /// old lines go. Drop the selection after [`LogState::replace_lines`]
    /// or a fresh layout that renumbers rows, including a change of width
    /// or theme. A selection with no remaining rows copies nothing.
```

When both endpoints have gone, clamping them to the first surviving
cell would copy an unrelated character. Check the ordered end first.

In `crates/avandar-tui-document/src/surface.rs`, replace:

```rust
    fn text(&mut self, range: ContentRange) -> String {
```

with:

```rust
    fn text(&mut self, range: ContentRange) -> String {
        if range.end.line < self.source.first_row() {
            return String::new();
        }
```

- [x] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-document --all-features`

Expected: PASS, including both new `copying` cases and three new
`surface` cases. Also run `cargo test -p avandar-tui-document --features mouse --test surface`
and `cargo test -p avandar-tui-document --features markdown`. Check the
original cut-cell, absent-cell, wrapping and trailing-blank tests too.

- [x] **Step 5: Commit**

```sh
git add crates/avandar-tui-document
git commit -m "feat(document): select log lines and keep table columns in whole records"
```

### Task 5: The end of a log file

**Files:**

- Create: `src/error.rs`, `src/log/tail.rs`
- Change: `src/lib.rs`, `src/log/mod.rs`
- Test: `tests/log_tail.rs`, `tests/errors.rs`, `tests/settings.rs`,
  `tests/redaction.rs`

- [x] **Step 1: Write the failing tests**

Create `crates/avandar-tui-document/tests/log_tail.rs`:

```rust
//! The end of a log file, in whole lines.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::{env, fs, process};

use avandar_tui_document::{DocumentError, LogTail, TailSettings};

fn create_settings(max_bytes: u64, max_lines: usize) -> TailSettings {
    let mut settings = TailSettings::default();
    settings.max_bytes = max_bytes;
    settings.max_lines = max_lines;
    settings
}

/// The text, `is_truncated` and `is_lossy` of the end of `bytes`.
fn read_tail(
    bytes: &[u8],
    has_earlier_content: bool,
    settings: &TailSettings,
) -> (String, bool, bool) {
    let tail = LogTail::from_bytes(bytes, has_earlier_content, settings);
    (tail.text, tail.is_truncated, tail.is_lossy)
}

fn expected(text: &str, is_truncated: bool, is_lossy: bool) -> (String, bool, bool) {
    (text.to_owned(), is_truncated, is_lossy)
}

/// A directory of one test, removed at its end.
struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new(name: &str) -> Self {
        let path = env::temp_dir().join(format!("document-{name}-{}", process::id()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, bytes).unwrap();
        path
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn what_fits_is_whole() {
    let settings = TailSettings::default();
    for text in ["", "one", "one\n", "one\r\n\ntwo\n"] {
        let tail = read_tail(text.as_bytes(), false, &settings);
        assert_eq!(tail, expected(text, false, false));
    }
}

#[test]
fn a_cut_inside_a_line_drops_the_line() {
    let settings = create_settings(6, 100);
    for (bytes, text) in [
        ("one\ntwo\n", "two\n"),
        // The cut is at the start of a line.
        ("one\ntwo\nab\n", "ab\n"),
        ("zero\nab\ncd\n", "ab\ncd\n"),
    ] {
        let tail = read_tail(bytes.as_bytes(), false, &settings);
        assert_eq!(tail, expected(text, true, false), "{bytes}");
    }
    let tail = read_tail(b"rtial\none\n", true, &TailSettings::default());
    assert_eq!(tail, expected("one\n", true, false));
}

#[test]
fn a_line_longer_than_the_limit_keeps_its_end() {
    let settings = create_settings(5, 100);
    let tail = read_tail(b"one\nabcdefgh\n", false, &settings);
    assert_eq!(tail, expected("efgh\n", true, false));
    // The cut is inside a character of three bytes.
    let tail = read_tail("漢字漢字".as_bytes(), false, &settings);
    assert_eq!(tail, expected("字", true, false));
}

#[test]
fn the_last_lines_are_kept() {
    let text = "one\ntwo\n\nfour\n";
    for (max_lines, kept, is_truncated) in [
        (4, text, false),
        (3, "two\n\nfour\n", true),
        (1, "four\n", true),
        (0, "", true),
    ] {
        let tail = read_tail(text.as_bytes(), false, &create_settings(100, max_lines));
        assert_eq!(tail, expected(kept, is_truncated, false));
    }
    let tail = read_tail(b"one\ntwo", false, &create_settings(100, 1));
    assert_eq!(tail, expected("two", true, false));
}

#[test]
fn bytes_that_are_not_text_are_replaced() {
    let tail = read_tail(b"on\xFFe\ntwo\n", false, &TailSettings::default());
    assert_eq!(tail, expected("on\u{FFFD}e\ntwo\n", false, true));
}

#[test]
fn a_file_is_read_from_its_end() {
    let directory = TestDirectory::new("tail");
    let lines: Vec<String> = (0..5_000)
        .map(|number| format!("line {number}\n"))
        .collect();
    let text = lines.concat();
    let path = directory.write("app.log", text.as_bytes());
    let tail = LogTail::read(&path, &TailSettings::default()).unwrap();
    assert!(tail.is_truncated && !tail.is_lossy);
    assert_eq!(tail.text.lines().count(), 2_000);
    assert!(tail.text.starts_with("line 3000\n") && tail.text.ends_with("line 4999\n"));
    // "line 4998" starts exactly at the limit, and then one byte after it.
    for (max_bytes, first) in [(20, "line 4998\n"), (19, "line 4999\n")] {
        let tail = LogTail::read(&path, &create_settings(max_bytes, 100)).unwrap();
        assert!(tail.text.starts_with(first), "{max_bytes}");
    }
    let whole = LogTail::read(&path, &create_settings(u64::MAX, usize::MAX)).unwrap();
    assert_eq!(whole.text, text);
    assert!(!whole.is_truncated);
    let empty = directory.write("empty.log", b"");
    let tail = LogTail::read(&empty, &TailSettings::default()).unwrap();
    assert!(tail.text.is_empty() && !tail.is_truncated);
}

#[test]
fn what_is_no_file_is_an_error() {
    let directory = TestDirectory::new("no-tail");
    let read = |path: &Path| LogTail::read(path, &TailSettings::default()).unwrap_err();
    let error = read(&directory.0);
    assert!(matches!(&error, DocumentError::NotAFile { path } if *path == directory.0));
    let error = read(&directory.0.join("missing.log"));
    assert!(matches!(&error, DocumentError::ReadLog { .. }));
    assert!(error.source().is_some());
}
```

Create `crates/avandar-tui-document/tests/errors.rs`:

```rust
//! One sentence for each error, and the cause where there is one.

use std::error::Error;
use std::io;
use std::path::PathBuf;

use avandar_tui_document::DocumentError;

#[test]
fn each_error_says_what_failed() {
    let source = || io::Error::from(io::ErrorKind::PermissionDenied);
    for (error, sentence, has_source) in [
        (
            DocumentError::ReadLog {
                path: PathBuf::from("app.log"),
                source: source(),
            },
            "could not read the log app.log",
            true,
        ),
        (
            DocumentError::NotAFile {
                path: PathBuf::from("logs"),
            },
            "logs is not a file",
            false,
        ),
        (
            DocumentError::Open {
                program: Some("tmux".into()),
                source: source(),
            },
            "could not start tmux",
            true,
        ),
        (
            DocumentError::Open {
                program: None,
                source: source(),
            },
            "the system could not open the target",
            true,
        ),
        (
            DocumentError::Unsupported {
                what: "revealing an address",
            },
            "revealing an address is not supported here",
            false,
        ),
    ] {
        assert_eq!(error.to_string(), sentence);
        assert_eq!(error.source().is_some(), has_source, "{sentence}");
    }
}
```

In `crates/avandar-tui-document/tests/settings.rs`, replace:

```rust
use avandar_tui_document::{DocumentSettings, LineOverflow, LogSettings};
```

with:

```rust
use avandar_tui_document::{DocumentSettings, LineOverflow, LogSettings, TailSettings};
```

In `crates/avandar-tui-document/tests/settings.rs`, replace:

```rust
    assert_ne!(settings, LogSettings::default());
}
```

with:

```rust
    assert_ne!(settings, LogSettings::default());
}

#[test]
fn tail_settings_can_be_changed_field_by_field() {
    let mut settings = TailSettings::default();
    assert_eq!((settings.max_bytes, settings.max_lines), (262_144, 2_000));
    settings.max_bytes = 100;
    settings.max_lines = 5;
    assert_ne!(settings, TailSettings::default());
}
```

In `crates/avandar-tui-document/tests/redaction.rs`, replace:

```rust
    Document, DocumentMotion, DocumentOutcome, LogSettings, LogState, PathStyle, Target,
```

with:

```rust
    Document, DocumentMotion, DocumentOutcome, LogSettings, LogState, LogTail, PathStyle,
    TailSettings, Target,
```

In `crates/avandar-tui-document/tests/redaction.rs`, replace:

```rust
    assert_no_marker(&log.to_surface_mut());
```

with:

```rust
    assert_no_marker(&log.to_surface_mut());
    let settings = TailSettings::default();
    assert_no_marker(&LogTail::from_bytes(MARKER.as_bytes(), false, &settings));
```

- [x] **Step 2: Run them**

Run: `cargo test -p avandar-tui-document --test log_tail`

Expected: FAIL, does not compile: "unresolved imports
`avandar_tui_document::DocumentError`, `avandar_tui_document::LogTail`,
`avandar_tui_document::TailSettings`".

- [x] **Step 3: Write the errors and the tail**

`read` takes one byte more than the limit. That byte says whether the first line is
whole, so a cut that falls exactly between two lines loses neither. The metadata is
looked at before the file is opened, because opening a pipe waits for its writer.

Create `crates/avandar-tui-document/src/error.rs`:

```rust
//! What can go wrong when a log is read or a target is opened.

use std::error::Error;
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitStatus;
use std::{fmt, io};

/// Why reading or opening failed.
///
/// An error names a program, or the log file the app asked for. It never holds
/// a target, an argument or a line of text.
#[non_exhaustive]
#[derive(Debug)]
pub enum DocumentError {
    /// The end of a log could not be read.
    ReadLog {
        /// The file.
        path: PathBuf,
        /// Why it could not be read.
        source: io::Error,
    },
    /// The path is a directory, a pipe or a device.
    NotAFile {
        /// The path.
        path: PathBuf,
    },
    /// Nothing could be started to open the target.
    Open {
        /// The program that did not start. `None` for the system handler.
        program: Option<OsString>,
        /// Why it did not start.
        source: io::Error,
    },
    /// The command ran and reported a failure.
    CommandFailed {
        /// The program.
        program: OsString,
        /// What it reported.
        status: ExitStatus,
    },
    /// This opener cannot do that.
    Unsupported {
        /// What it cannot do, as a noun phrase.
        what: &'static str,
    },
}

impl fmt::Display for DocumentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ReadLog { path, .. } => {
                write!(formatter, "could not read the log {}", path.display())
            }
            Self::NotAFile { path } => write!(formatter, "{} is not a file", path.display()),
            Self::Open {
                program: Some(program),
                ..
            } => write!(formatter, "could not start {}", program.display()),
            Self::Open { program: None, .. } => {
                formatter.write_str("the system could not open the target")
            }
            Self::CommandFailed { program, status } => {
                write!(formatter, "{} failed: {status}", program.display())
            }
            Self::Unsupported { what } => write!(formatter, "{what} is not supported here"),
        }
    }
}

impl Error for DocumentError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::ReadLog { source, .. } | Self::Open { source, .. } => Some(source),
            Self::NotAFile { .. } | Self::CommandFailed { .. } | Self::Unsupported { .. } => None,
        }
    }
}
```

Create `crates/avandar-tui-document/src/log/tail.rs`:

```rust
//! The end of a log file.

use std::borrow::Cow;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

use crate::error::DocumentError;

/// How much of a file's end is read.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailSettings {
    /// Default: 262,144.
    pub max_bytes: u64,
    /// Default: 2,000.
    pub max_lines: usize,
}

impl Default for TailSettings {
    fn default() -> Self {
        Self {
            max_bytes: 262_144,
            max_lines: 2_000,
        }
    }
}

/// The end of a text file. `Debug` shows the number of bytes and the two
/// flags.
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq)]
pub struct LogTail {
    /// Whole lines, except when one line is longer than `max_bytes`.
    pub text: String,
    /// Whether earlier content was left out.
    pub is_truncated: bool,
    /// Whether bytes that are not UTF-8 were replaced.
    pub is_lossy: bool,
}

impl LogTail {
    /// Reads the end of the file at `path`. An empty file gives empty text.
    ///
    /// # Errors
    ///
    /// [`DocumentError::NotAFile`] for anything but a regular file, which is
    /// checked before it is opened, and [`DocumentError::ReadLog`] when
    /// reading fails.
    pub fn read(path: &Path, settings: &TailSettings) -> Result<Self, DocumentError> {
        let to_error = |source| DocumentError::ReadLog {
            path: path.to_owned(),
            source,
        };
        if !fs::metadata(path).map_err(to_error)?.is_file() {
            return Err(DocumentError::NotAFile {
                path: path.to_owned(),
            });
        }
        let (bytes, has_earlier_content) = read_end(path, settings.max_bytes).map_err(to_error)?;
        Ok(Self::from_bytes(&bytes, has_earlier_content, settings))
    }

    /// The end of `bytes`. `has_earlier_content` says that they start in the
    /// middle of a file, so a first partial line, or the rest of a broken
    /// character, is dropped.
    ///
    /// ```
    /// use avandar_tui_document::{LogTail, TailSettings};
    ///
    /// let tail = LogTail::from_bytes(b"rtial\none\ntwo\n", true, &TailSettings::default());
    /// assert_eq!(tail.text, "one\ntwo\n");
    /// assert!(tail.is_truncated);
    /// ```
    #[must_use]
    pub fn from_bytes(bytes: &[u8], has_earlier_content: bool, settings: &TailSettings) -> Self {
        let max_bytes = usize::try_from(settings.max_bytes).unwrap_or(usize::MAX);
        let start = bytes.len().saturating_sub(max_bytes);
        let is_cut = has_earlier_content || start > 0;
        let is_line_start = start > 0 && bytes[start - 1] == b'\n';
        let mut end_bytes = &bytes[start..];
        if is_cut && !is_line_start {
            end_bytes = drop_partial_line(end_bytes);
        }
        let last_lines = keep_last_lines(end_bytes, settings.max_lines);
        let text = String::from_utf8_lossy(last_lines);
        Self {
            is_truncated: is_cut || last_lines.len() < end_bytes.len(),
            is_lossy: matches!(text, Cow::Owned(_)),
            text: text.into_owned(),
        }
    }
}

impl fmt::Debug for LogTail {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LogTail")
            .field("num_bytes", &self.text.len())
            .field("is_truncated", &self.is_truncated)
            .field("is_lossy", &self.is_lossy)
            .finish_non_exhaustive()
    }
}

/// The last `max_bytes` of a file, with the byte before them when there is
/// one, and whether more came earlier.
fn read_end(path: &Path, max_bytes: u64) -> io::Result<(Vec<u8>, bool)> {
    let mut file = File::open(path)?;
    let max_read = max_bytes.saturating_add(1);
    let start = file.metadata()?.len().saturating_sub(max_read);
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    file.take(max_read).read_to_end(&mut bytes)?;
    Ok((bytes, start > 0))
}

/// `bytes` from their second line on. When there is none, all of it but the
/// rest of a broken character.
fn drop_partial_line(bytes: &[u8]) -> &[u8] {
    let line_end = bytes.iter().position(|byte| *byte == b'\n');
    match line_end.map(|end| &bytes[end + 1..]) {
        Some(rest) if !rest.is_empty() => rest,
        _ => {
            let is_continuation = |byte: &&u8| **byte & 0b1100_0000 == 0b1000_0000;
            let num_broken = bytes.iter().take(3).take_while(is_continuation).count();
            &bytes[num_broken..]
        }
    }
}

fn keep_last_lines(bytes: &[u8], max_lines: usize) -> &[u8] {
    if max_lines == 0 {
        return &[];
    }
    let without_last_ending = bytes.strip_suffix(b"\n").unwrap_or(bytes);
    let line_ends = without_last_ending.iter().enumerate().rev();
    let start = line_ends
        .filter(|(_, byte)| **byte == b'\n')
        .nth(max_lines - 1)
        .map_or(0, |(end, _)| end + 1);
    &bytes[start..]
}
```

In `crates/avandar-tui-document/src/log/mod.rs`, replace:

```rust
mod lines;
```

with:

```rust
mod lines;
pub mod tail;
```

In `crates/avandar-tui-document/src/lib.rs`, after:

```rust
mod document;
```

add:

```rust
mod error;
```

In `crates/avandar-tui-document/src/lib.rs`, before:

```rust
pub use log::view::LogView;
```

add:

```rust
pub use error::DocumentError;
pub use log::tail::{LogTail, TailSettings};
```

- [x] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-document --all-features`

Expected: PASS. New are 7 in `log_tail`, 1 in `errors`, 1 in
`settings` and 1 doc test.

- [x] **Step 5: Commit**

```sh
git add crates/avandar-tui-document
git commit -m "feat(document): read the end of a log file in whole lines"
```

### Task 6: Command lines

**Files:**

- Create: `src/open/command_line.rs`, `src/open/editor.rs`,
  `src/open/reveal.rs`, `src/open/text_file.rs`
- Change: `src/lib.rs`, `src/open/mod.rs`
- Test: `tests/openers.rs`, `tests/command_runs.rs`, `tests/tmux_window.rs`,
  `tests/text_files.rs`, `tests/redaction.rs`

- [ ] **Step 1: Write the failing tests**

`tests/tmux_window.rs` starts a tmux server of its own on a socket in a temporary
directory, with a script as the editor, and stops it at the end. The person's own
tmux is not touched.

Create `crates/avandar-tui-document/tests/openers.rs`:

```rust
//! What would be run to open a target, for every platform and on every
//! platform. Nothing is started here.

use std::path::{Path, PathBuf};

use avandar_tui_document::{CommandLine, EditorCommand, Platform, RevealAction};

fn tmux(arguments: &[&str]) -> CommandLine {
    CommandLine::new("tmux", arguments.iter().copied())
}

#[test]
fn an_editor_gets_its_arguments_the_line_and_the_path() {
    let path = Path::new("/work/it's a file.rs");
    let editor = EditorCommand::new("emacs").with_argument("-nw");
    assert_eq!(
        editor.to_command_line(path, Some(12)),
        CommandLine::new("emacs", ["-nw", "+12", "/work/it's a file.rs"])
    );
    assert_eq!(
        editor.to_command_line(path, None),
        CommandLine::new("emacs", ["-nw", "/work/it's a file.rs"])
    );
    let editor = editor.without_line_argument();
    assert_eq!(
        editor.to_command_line(path, Some(12)),
        CommandLine::new("emacs", ["-nw", "/work/it's a file.rs"])
    );
}

#[test]
fn a_path_is_never_an_option_of_the_editor() {
    let editor = EditorCommand::new("vim");
    for name in ["-c", "+!touch", "+12"] {
        let command = editor.to_command_line(Path::new(name), None);
        let expected = Path::new(".").join(name);
        assert_eq!(command, CommandLine::new("vim", [expected]));
    }
}

#[test]
fn the_editor_of_the_environment_is_the_first_that_is_not_blank() {
    let read = EditorCommand::from_environment_values;
    let vim = || Some(EditorCommand::new("vim"));
    assert_eq!(read(Some("vim"), Some("nano")), vim());
    assert_eq!(read(Some("  "), Some("vim")), vim());
    assert_eq!(read(None, Some(" vim ")), vim());
    assert_eq!(read(None, None), None);
    assert_eq!(read(Some(""), Some("\t")), None);
    let expected = EditorCommand::new("code")
        .with_argument("--wait")
        .with_argument("-n");
    assert_eq!(read(Some("code --wait  -n"), None), Some(expected));
}

#[test]
fn a_tmux_window_is_given_no_directory() {
    let editor = EditorCommand::new("nvim");
    for path in ["/work/my notes/it's.md", "a.md"] {
        assert_eq!(
            CommandLine::from_tmux_window(&editor, Path::new(path), Some(3)),
            tmux(&["new-window", "--", "nvim", "+3", path])
        );
    }
}

#[test]
fn what_tmux_would_read_itself_is_escaped() {
    let editor = EditorCommand::new("vim").with_argument("a;b;");
    let command = CommandLine::from_tmux_window(&editor, Path::new("/c#/d;/e#f;"), None);
    assert_eq!(
        command,
        tmux(&["new-window", "--", "vim", "a;b\\;", "/c#/d;/e#f\\;"])
    );
}

#[test]
fn each_platform_reveals_a_file_its_own_way() {
    let path = Path::new("/work/my notes/a.md");
    let reveal = |platform| RevealAction::from_path(platform, path);
    assert_eq!(
        reveal(Platform::MacOs),
        RevealAction::Run(CommandLine::new("open", ["-R", "/work/my notes/a.md"]))
    );
    assert_eq!(
        reveal(Platform::Linux),
        RevealAction::OpenDirectory(PathBuf::from("/work/my notes"))
    );
    // Explorer reads no other separator there.
    assert_eq!(
        reveal(Platform::Windows),
        RevealAction::Run(CommandLine::new(
            "explorer.exe",
            ["/select,", r"\work\my notes\a.md"]
        ))
    );
}

#[test]
fn a_directory_without_a_parent_is_opened() {
    let root = Path::new("/");
    for platform in [Platform::MacOs, Platform::Linux, Platform::Windows] {
        assert_eq!(
            RevealAction::from_path(platform, root),
            RevealAction::OpenDirectory(root.to_owned())
        );
    }
}

#[test]
fn a_bare_name_is_revealed_in_the_working_directory() {
    let reveal = |platform| RevealAction::from_path(platform, Path::new("-a.md"));
    let name = Path::new(".").join("-a.md").into_os_string();
    assert_eq!(
        reveal(Platform::MacOs),
        RevealAction::Run(CommandLine::new("open", ["-R".into(), name]))
    );
    assert_eq!(
        reveal(Platform::Linux),
        RevealAction::OpenDirectory(PathBuf::from("."))
    );
}

#[test]
fn the_platform_is_the_one_this_was_built_for() {
    let expected = if cfg!(windows) {
        Platform::Windows
    } else if cfg!(target_os = "macos") {
        Platform::MacOs
    } else {
        Platform::Linux
    };
    assert_eq!(Platform::current(), expected);
}
```

Create `crates/avandar-tui-document/tests/command_runs.rs`:

```rust
//! Running a command, with this test program as the command.

use std::env;
use std::error::Error;
use std::ffi::OsString;

use avandar_tui_document::{CommandLine, DocumentError};

/// This program, listing its tests or refusing an option it does not know.
fn create_command(argument: &str) -> CommandLine {
    CommandLine::new(env::current_exe().unwrap(), [argument])
}

#[test]
fn a_command_that_succeeds_is_no_error() {
    create_command("--list").run().unwrap();
}

#[test]
fn a_command_that_fails_gives_its_status() {
    let command = create_command("--no-such-option");
    let error = command.run().unwrap_err();
    let DocumentError::CommandFailed { program, status } = &error else {
        panic!("{error:?}")
    };
    assert_eq!(*program, command.program);
    assert!(!status.success());
    assert!(error.to_string().contains(" failed: "));
}

#[test]
fn a_program_that_does_not_exist_does_not_start() {
    let program = OsString::from("no-such-program-anywhere");
    let error = CommandLine::new(program.clone(), ["argument"])
        .run()
        .unwrap_err();
    assert!(error.source().is_some());
    assert!(matches!(error, DocumentError::Open { program: Some(name), .. } if name == program));
}
```

Create `crates/avandar-tui-document/tests/tmux_window.rs`:

```rust
//! tmux hands an editor its arguments unchanged, and starts it in the directory
//! of the app. In a private tmux server.
#![cfg(unix)]

use std::ffi::OsString;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant};
use std::{env, fs, process, thread};

use avandar_tui_document::{CommandLine, EditorCommand};

/// Writes its directory and its arguments, one per line, and then says so.
const EDITOR: &str = "#!/bin/sh\n\
    here=$(dirname \"$0\")\n\
    { pwd -P; printf '%s\\n' \"$@\"; } > \"$here/arguments\"\n\
    mv \"$here/arguments\" \"$here/arguments.done\"\n";

/// A tmux server of this test alone, stopped at its end.
struct TmuxServer {
    directory: PathBuf,
}

impl TmuxServer {
    fn start() -> Self {
        let directory = env::temp_dir().join(format!("tmux-window-{}", process::id()));
        fs::create_dir_all(&directory).unwrap();
        let directory = directory.canonicalize().unwrap();
        let server = Self { directory };
        let new_session = ["-f", "/dev/null", "new-session", "-d", "cat"].map(OsString::from);
        let output = server.run_in(&server.directory, new_session);
        assert!(output.status.success(), "{output:?}");
        server
    }

    /// Runs tmux as an app whose own directory is `directory`.
    fn run_in(&self, directory: &Path, arguments: impl IntoIterator<Item = OsString>) -> Output {
        Command::new("tmux")
            .current_dir(directory)
            .arg("-S")
            .arg(self.directory.join("socket"))
            .args(arguments)
            .env_remove("TMUX")
            .output()
            .unwrap()
    }
}

impl Drop for TmuxServer {
    fn drop(&mut self) {
        self.run_in(&self.directory, [OsString::from("kill-server")]);
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn has_tmux() -> bool {
    Command::new("tmux").arg("-V").output().is_ok()
}

/// Reads the file at `path` once the editor has written it.
fn wait_for_file(path: &Path) -> String {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if let Ok(text) = fs::read_to_string(path) {
            return text;
        }
        assert!(Instant::now() < deadline, "the editor did not run");
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn an_editor_in_a_tmux_window_gets_its_arguments_unchanged() {
    if !has_tmux() {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let server = TmuxServer::start();
    let program = server.directory.join("editor");
    fs::write(&program, EDITOR).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let editor = EditorCommand::new(program).with_argument("a fixed;");
    // Neither the directory of the session nor that of a file.
    let app_directory = server.directory.join("app");
    fs::create_dir_all(&app_directory).unwrap();
    for name in [
        "with space/it's.md",
        "pane #{pane_id} #S/#{pane_id}.md",
        "ends;/with;",
        "$(date)/`date`\"x\".md",
        "slash\\/back\\;",
        "%H/%%.md",
    ] {
        let path = server.directory.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let command = CommandLine::from_tmux_window(&editor, &path, Some(12));
        assert_eq!(command.program, "tmux");
        let output = server.run_in(&app_directory, command.arguments);
        assert!(output.status.success(), "{output:?}");
        let done = server.directory.join("arguments.done");
        let expected = [
            app_directory.to_str().unwrap(),
            "a fixed;",
            "+12",
            path.to_str().unwrap(),
        ];
        assert_eq!(wait_for_file(&done).lines().collect::<Vec<_>>(), expected);
        fs::remove_file(done).unwrap();
    }
}
```

Create `crates/avandar-tui-document/tests/text_files.rs`:

```rust
//! Which files an editor should open.

use std::{env, fs, process};

use avandar_tui_document::{is_probably_text, is_text_file};

#[test]
fn text_has_a_byte_order_mark_or_no_zero_byte() {
    for (bytes, is_text) in [
        (b"" as &[u8], true),
        (b"plain text\n", true),
        (b"latin \xE9", true),
        (b"\xEF\xBB\xBFtext", true),
        (b"\xFF\xFEt\0", true),
        (b"\xFE\xFF\0t", true),
        (b"\x7FELF\x02\0", false),
        (b"text\0", false),
    ] {
        assert_eq!(is_probably_text(bytes), is_text, "{bytes:?}");
    }
}

#[test]
fn a_file_is_judged_by_its_start() {
    let directory = env::temp_dir().join(format!("document-text-{}", process::id()));
    fs::create_dir_all(&directory).unwrap();
    let mut long_text = vec![b'a'; 8 * 1024];
    long_text.push(0);
    for (name, bytes, is_text) in [
        ("empty", b"" as &[u8], true),
        ("notes.md", b"# Notes\n", true),
        ("a.png", b"\x89PNG\r\n\x1A\n\0\0", false),
        ("long.txt", &long_text, true),
    ] {
        let path = directory.join(name);
        fs::write(&path, bytes).unwrap();
        assert_eq!(is_text_file(&path), is_text, "{name}");
    }
    assert!(is_text_file(&directory.join("missing")));
    assert!(!is_text_file(&directory));
    fs::remove_dir_all(&directory).unwrap();
}
```

In `crates/avandar-tui-document/tests/redaction.rs`, replace:

```rust

use avandar_tui_document::{
    Document, DocumentMotion, DocumentOutcome, LogSettings, LogState, LogTail, PathStyle,
    TailSettings, Target,
```

with:

```rust
use std::path::Path;

use avandar_tui_document::{
    CommandLine, Document, DocumentMotion, DocumentOutcome, EditorCommand, LogSettings, LogState,
    LogTail, PathStyle, Platform, RevealAction, TailSettings, Target,
```

In `crates/avandar-tui-document/tests/redaction.rs`, replace:

```rust
fn a_target_shows_no_path() {
```

with:

```rust
fn a_target_and_what_opens_it_show_no_path() {
```

In `crates/avandar-tui-document/tests/redaction.rs`, replace:

```rust
        }
    }
}
```

with:

```rust
        }
    }
    let path = Path::new("/").join(MARKER).join("a.rs");
    let editor = EditorCommand::new("vim").with_argument(MARKER);
    assert_no_marker(&editor);
    assert_no_marker(&editor.to_command_line(&path, Some(12)));
    assert_no_marker(&CommandLine::from_tmux_window(&editor, &path, Some(12)));
    for platform in [Platform::MacOs, Platform::Linux, Platform::Windows] {
        assert_no_marker(&RevealAction::from_path(platform, &path));
    }
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-document --test openers`

Expected: FAIL, does not compile: "unresolved imports
`avandar_tui_document::CommandLine`, `avandar_tui_document::EditorCommand`,
`avandar_tui_document::RevealAction`".

- [ ] **Step 3: Write the command lines**

tmux gets no start directory, so the window starts where the app runs. It reads one
thing itself: a `;` at the end of an argument, which starts another command.
Everything else reaches the editor as it is. A path that starts with `-`, or with `+` for an
editor, gets `./` in front: `vim +!command` would run the command.

Create `crates/avandar-tui-document/src/open/command_line.rs`:

```rust
//! A command as a value, and running one.

use std::ffi::OsString;
use std::fmt;
use std::path::Path;
use std::process::{Command, Stdio};

use super::editor::EditorCommand;
use crate::error::DocumentError;

/// A program and its arguments. Building one runs nothing. `Debug` shows the
/// program and the number of arguments.
#[derive(Clone, PartialEq, Eq)]
pub struct CommandLine {
    /// The program, found through `PATH` unless it is a path.
    pub program: OsString,
    /// Each argument, unquoted.
    pub arguments: Vec<OsString>,
}

impl CommandLine {
    /// A command line of a program and its arguments.
    pub fn new<A: Into<OsString>>(
        program: impl Into<OsString>,
        arguments: impl IntoIterator<Item = A>,
    ) -> Self {
        Self {
            program: program.into(),
            arguments: arguments.into_iter().map(Into::into).collect(),
        }
    }

    /// An editor in a new tmux window, started in the app's own directory.
    ///
    /// The editor looks for a relative `path` in that directory too. tmux
    /// starts the editor itself, so no shell reads the path.
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// use avandar_tui_document::{CommandLine, EditorCommand};
    ///
    /// let editor = EditorCommand::new("nvim");
    /// let command = CommandLine::from_tmux_window(&editor, Path::new("/work/a.rs"), Some(12));
    /// let expected = ["new-window", "--", "nvim", "+12", "/work/a.rs"];
    /// assert_eq!(command, CommandLine::new("tmux", expected));
    /// ```
    #[must_use]
    pub fn from_tmux_window(editor: &EditorCommand, path: &Path, line: Option<u32>) -> Self {
        let editor = editor.to_command_line(path, line);
        let mut arguments = vec!["new-window".into(), "--".into(), editor.program];
        arguments.extend(editor.arguments);
        Self::new("tmux", arguments.into_iter().map(escape_final_semicolon))
    }

    /// Runs it with no input or output, and waits for it to end.
    ///
    /// # Errors
    ///
    /// [`DocumentError::Open`] when it did not start, and
    /// [`DocumentError::CommandFailed`] when it reported a failure.
    pub fn run(&self) -> Result<(), DocumentError> {
        let status = Command::new(&self.program)
            .args(&self.arguments)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|source| DocumentError::Open {
                program: Some(self.program.clone()),
                source,
            })?;
        if status.success() {
            Ok(())
        } else {
            Err(DocumentError::CommandFailed {
                program: self.program.clone(),
                status,
            })
        }
    }
}

impl fmt::Debug for CommandLine {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CommandLine")
            .field("program", &self.program)
            .field("num_arguments", &self.arguments.len())
            .finish_non_exhaustive()
    }
}

/// `path` as an argument that no program reads as an option: one that starts
/// with a character of `option_starts` gets `./` in front.
pub fn path_to_argument(path: &Path, option_starts: &[u8]) -> OsString {
    let first_byte = path.as_os_str().as_encoded_bytes().first();
    if first_byte.is_some_and(|byte| option_starts.contains(byte)) {
        Path::new(".").join(path).into_os_string()
    } else {
        path.as_os_str().to_owned()
    }
}

/// An argument as tmux reads it: a `;` at its end would start another tmux
/// command. One that is not UTF-8 stays as it is.
fn escape_final_semicolon(argument: OsString) -> OsString {
    let escaped = argument
        .to_str()
        .and_then(|text| text.strip_suffix(';'))
        .map(|start| format!("{start}\\;"));
    escaped.map_or(argument, OsString::from)
}
```

Create `crates/avandar-tui-document/src/open/editor.rs`:

```rust
//! Editors that run in a terminal.

use std::ffi::OsString;
use std::fmt;
use std::path::Path;

use super::command_line::{CommandLine, path_to_argument};

/// A terminal editor and its fixed arguments. `Debug` shows the program and
/// the number of arguments.
#[derive(Clone, PartialEq, Eq)]
pub struct EditorCommand {
    program: OsString,
    arguments: Vec<OsString>,
    is_line_passed: bool,
}

impl EditorCommand {
    /// An editor that takes a line as `+12`, as vi, vim, nvim, nano, emacs
    /// and micro do.
    pub fn new(program: impl Into<OsString>) -> Self {
        Self {
            program: program.into(),
            arguments: Vec::new(),
            is_line_passed: true,
        }
    }

    /// The first of the two values that is not blank, split at whitespace.
    /// Pass the values of `VISUAL` and `EDITOR`.
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// use avandar_tui_document::{CommandLine, EditorCommand};
    ///
    /// let editor = EditorCommand::from_environment_values(Some(" "), Some("emacs -nw")).unwrap();
    /// let command = editor.to_command_line(Path::new("/work/a.rs"), Some(3));
    /// assert_eq!(command, CommandLine::new("emacs", ["-nw", "+3", "/work/a.rs"]));
    /// ```
    #[must_use]
    pub fn from_environment_values(visual: Option<&str>, editor: Option<&str>) -> Option<Self> {
        [visual, editor].into_iter().flatten().find_map(|value| {
            let mut words = value.split_whitespace();
            let editor = Self::new(words.next()?);
            Some(words.fold(editor, Self::with_argument))
        })
    }

    /// Adds a fixed argument.
    #[must_use]
    pub fn with_argument(mut self, argument: impl Into<OsString>) -> Self {
        self.arguments.push(argument.into());
        self
    }

    /// Never passes a line, for an editor that does not take `+12`.
    #[must_use]
    pub const fn without_line_argument(mut self) -> Self {
        self.is_line_passed = false;
        self
    }

    /// The editor on `path`, at `line`.
    ///
    /// A path that starts with `-` or `+` gets `./` in front, because an
    /// editor would read it as an option or as a command to run.
    #[must_use]
    pub fn to_command_line(&self, path: &Path, line: Option<u32>) -> CommandLine {
        let mut arguments = self.arguments.clone();
        if let Some(line) = line.filter(|_| self.is_line_passed) {
            arguments.push(format!("+{line}").into());
        }
        arguments.push(path_to_argument(path, b"-+"));
        CommandLine {
            program: self.program.clone(),
            arguments,
        }
    }
}

impl fmt::Debug for EditorCommand {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("EditorCommand")
            .field("program", &self.program)
            .field("num_arguments", &self.arguments.len())
            .finish_non_exhaustive()
    }
}
```

Create `crates/avandar-tui-document/src/open/reveal.rs`:

```rust
//! Showing a file in the system's file manager.

use std::fmt;
use std::path::{Path, PathBuf};

use super::command_line::{CommandLine, path_to_argument};
use super::platform::Platform;

/// How a file is revealed. `Debug` shows the kind and no path.
#[derive(Clone, PartialEq, Eq)]
pub enum RevealAction {
    /// Run this. Its exit status says nothing on Windows.
    Run(CommandLine),
    /// Open this directory with the system handler.
    OpenDirectory(PathBuf),
}

impl RevealAction {
    /// How `platform` reveals `path`.
    ///
    /// Linux has no common way to select a file, so its directory is opened. A
    /// directory without a parent is opened itself.
    #[must_use]
    pub fn from_path(platform: Platform, path: &Path) -> Self {
        let Some(parent) = path.parent() else {
            return Self::OpenDirectory(path.to_owned());
        };
        match platform {
            Platform::MacOs => {
                let arguments = ["-R".into(), path_to_argument(path, b"-")];
                Self::Run(CommandLine::new("open", arguments))
            }
            Platform::Windows => {
                let path = path_to_backslashes(path);
                Self::Run(CommandLine::new(
                    "explorer.exe",
                    ["/select,".into(), path.into_os_string()],
                ))
            }
            Platform::Linux if parent.as_os_str().is_empty() => {
                Self::OpenDirectory(PathBuf::from("."))
            }
            Platform::Linux => Self::OpenDirectory(parent.to_owned()),
        }
    }
}

impl fmt::Debug for RevealAction {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Run(command) => formatter.debug_tuple("Run").field(command).finish(),
            Self::OpenDirectory(directory) => formatter
                .debug_struct("OpenDirectory")
                .field("num_bytes", &directory.as_os_str().len())
                .finish_non_exhaustive(),
        }
    }
}

/// The path with the only separator Explorer reads after `/select,`.
fn path_to_backslashes(path: &Path) -> PathBuf {
    path.to_str()
        .map_or_else(|| path.to_owned(), |path| path.replace('/', "\\").into())
}
```

Create `crates/avandar-tui-document/src/open/text_file.rs`:

```rust
//! Whether an editor should open a file.

use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

/// How much of a file is looked at.
const MAX_BYTES: u64 = 8 * 1024;
/// The byte order marks of UTF-8 and of both kinds of UTF-16. The mark of
/// little-endian UTF-32 starts with the last one.
const BYTE_ORDER_MARKS: [&[u8]; 3] = [b"\xEF\xBB\xBF", b"\xFE\xFF", b"\xFF\xFE"];

/// Whether the bytes at the start of a file look like text: a byte order
/// mark, or no zero byte.
#[must_use]
pub fn is_probably_text(bytes: &[u8]) -> bool {
    BYTE_ORDER_MARKS.iter().any(|mark| bytes.starts_with(mark)) || !bytes.contains(&0)
}

/// Whether an editor should open `path`. A missing, empty or unreadable file
/// counts as text, and a directory does not. Reads at most 8 KiB.
#[must_use]
pub fn is_text_file(path: &Path) -> bool {
    let Ok(metadata) = fs::metadata(path) else {
        return true;
    };
    if !metadata.is_file() {
        return false;
    }
    let mut bytes = Vec::new();
    let result = File::open(path).and_then(|file| file.take(MAX_BYTES).read_to_end(&mut bytes));
    result.is_err() || is_probably_text(&bytes)
}
```

In `crates/avandar-tui-document/src/open/mod.rs`, replace:

```rust
pub mod platform;
```

with:

```rust
pub mod command_line;
pub mod editor;
pub mod platform;
pub mod reveal;
pub mod text_file;
```

In `crates/avandar-tui-document/src/lib.rs`, replace:

```rust
pub use open::platform::Platform;
```

with:

```rust
pub use open::command_line::CommandLine;
pub use open::editor::EditorCommand;
pub use open::platform::Platform;
pub use open::reveal::RevealAction;
pub use open::text_file::{is_probably_text, is_text_file};
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-document --all-features`

Expected: PASS on macOS and Linux. New are 9 in `openers`, 3 in
`command_runs`, 1 in `tmux_window`, 2 in `text_files` and 2 doc tests. tmux has to
be installed here: `tmux -V` prints a version. Without it that test proves nothing.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-document
git commit -m "feat(document): build the commands that open and reveal files"
```

### Task 7: Openers

**Files:**

- Create: `src/open/tests.rs`
- Change: the root `Cargo.toml`, `Cargo.toml`, `src/lib.rs`, `src/open/mod.rs`,
  `src/open/editor.rs`, `src/open/reveal.rs`
- Test: `tests/openers.rs`, `tests/command_runs.rs`, `tests/redaction.rs`,
  `tests/reveal_on_windows.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-document/tests/openers.rs`, replace:

```rust
use avandar_tui_document::{CommandLine, EditorCommand, Platform, RevealAction};
```

with:

```rust
use avandar_tui_document::{
    CommandLine, DocumentError, EditorCommand, Opener, Platform, RevealAction, RevealOpener,
    Target, TmuxWindowOpener,
};
```

In `crates/avandar-tui-document/tests/openers.rs`, replace:

```rust
#[test]
fn the_platform_is_the_one_this_was_built_for() {
```

with:

```rust
#[test]
fn an_address_is_for_the_system_handler_only() {
    let target = Target::Url("https://example.com".to_owned());
    let tmux = TmuxWindowOpener::new(EditorCommand::new("vim"));
    for (opener, expected) in [
        (&RevealOpener as &dyn Opener, "revealing an address"),
        (&tmux, "opening an address in an editor"),
    ] {
        let error = opener.open(&target).unwrap_err();
        assert!(matches!(error, DocumentError::Unsupported { what } if what == expected));
    }
}

#[test]
fn the_platform_is_the_one_this_was_built_for() {
```

In `crates/avandar-tui-document/tests/command_runs.rs`, replace:

```rust
use avandar_tui_document::{CommandLine, DocumentError};
```

with:

```rust
use avandar_tui_document::{CommandLine, CommandOpener, DocumentError, Opener, Target};
```

In `crates/avandar-tui-document/tests/command_runs.rs`, replace:

```rust
    assert!(matches!(error, DocumentError::Open { program: Some(name), .. } if name == program));
}
```

with:

```rust
    assert!(matches!(error, DocumentError::Open { program: Some(name), .. } if name == program));
}

#[test]
fn an_app_can_open_with_a_command_of_its_own() {
    let opener = CommandOpener::new(|target: &Target| match target {
        Target::Url(_) => create_command("--list"),
        _ => create_command("--no-such-option"),
    });
    let url = Target::Url("https://example.com".to_owned());
    opener.open(&url).unwrap();
    let path = Target::from_token("a.rs", avandar_tui_document::PathStyle::Posix).unwrap();
    assert!(matches!(
        opener.open(&path),
        Err(DocumentError::CommandFailed { .. })
    ));
}
```

In `crates/avandar-tui-document/tests/redaction.rs`, replace:

```rust

use std::fmt::Debug;
```

with:

```rust

use std::error::Error;
use std::fmt::Debug;
```

In `crates/avandar-tui-document/tests/redaction.rs`, replace:

```rust
    CommandLine, Document, DocumentMotion, DocumentOutcome, EditorCommand, LogSettings, LogState,
    LogTail, PathStyle, Platform, RevealAction, TailSettings, Target,
```

with:

```rust
    CommandLine, CommandOpener, Document, DocumentMotion, DocumentOutcome, EditorCommand,
    LogSettings, LogState, LogTail, Opener, PathStyle, Platform, RevealAction, TailSettings,
    Target, TmuxWindowOpener,
```

In `crates/avandar-tui-document/tests/redaction.rs`, replace:

```rust
    assert_no_marker(&CommandLine::from_tmux_window(&editor, &path, Some(12)));
```

with:

```rust
    assert_no_marker(&CommandLine::from_tmux_window(&editor, &path, Some(12)));
    assert_no_marker(&TmuxWindowOpener::new(editor));
```

In `crates/avandar-tui-document/tests/redaction.rs`, replace:

```rust
        assert_no_marker(&RevealAction::from_path(platform, &path));
    }
}
```

with:

```rust
        assert_no_marker(&RevealAction::from_path(platform, &path));
    }
}

#[test]
fn a_failed_launch_does_not_show_its_target() {
    let opener = CommandOpener::new(|target: &Target| match target {
        Target::Url(url) => CommandLine::new("no-such-program-anywhere", [url]),
        _ => CommandLine::new("no-such-program-anywhere", [""]),
    });
    let target = Target::Url(format!("https://{MARKER}.example"));
    let error = opener.open(&target).unwrap_err();
    assert_no_marker(&error);
    let cause = error.source().unwrap();
    for shown in [error.to_string(), cause.to_string()] {
        assert!(!shown.contains(MARKER), "{shown}");
    }
}
```

In `crates/avandar-tui-document/tests/reveal_on_windows.rs`, replace:

```rust
use std::{env, fs, process};
```

with:

```rust
use std::{env, fs, process};

use avandar_tui_document::{Opener, PathTarget, RevealOpener, Target};
```

In `crates/avandar-tui-document/tests/reveal_on_windows.rs`, replace:

```rust
    // Explorer reports a failure after it did what it was asked.
    Command::new("explorer.exe")
        .arg("/select,")
        .arg(&path)
        .status()
        .unwrap();
```

with:

```rust
    let target = Target::Path(PathTarget {
        path: path.clone(),
        line: None,
    });
    RevealOpener.open(&target).unwrap();
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-document --test openers`

Expected: FAIL, does not compile: "unresolved imports
`avandar_tui_document::Opener`, `avandar_tui_document::RevealOpener`,
`avandar_tui_document::TmuxWindowOpener`".

- [ ] **Step 3: Write the trait and the four openers**

The tests in `src/open/tests.rs` look at the commands of the `open` crate without
running one: the target is one argument, or a variable on Windows, and never a part
of a script. Its error text holds the whole command, so only the kind and the
system's code are kept.

In `Cargo.toml`, replace:

```toml
pulldown-cmark = { version = "0.13", default-features = false }
```

with:

```toml
pulldown-cmark = { version = "0.13", default-features = false }
# The system handler for a file or an address, behind the document crate's opener.
open = "5"
```

In `crates/avandar-tui-document/Cargo.toml`, replace:

```toml
crossterm.workspace = true
```

with:

```toml
crossterm.workspace = true
open.workspace = true
```

In `crates/avandar-tui-document/src/open/mod.rs`, replace:

```rust
//! Opening what a target names, without taking over the terminal.
```

with:

```rust
//! Opening what a target names, without taking over the terminal.

use std::ffi::OsStr;
use std::io;
```

In `crates/avandar-tui-document/src/open/mod.rs`, replace:

```rust
pub mod text_file;
```

with:

```rust
pub mod text_file;

use crate::error::DocumentError;
use crate::target::Target;
use command_line::CommandLine;

/// Opens what a target names. An app adds its own way, such as a new tab in
/// its terminal, by implementing this.
///
/// A path in the target is opened as it is, so an app joins a relative one to
/// its base directory first, with [`Target::resolved_against`].
pub trait Opener {
    /// Opens `target` without taking over this terminal.
    ///
    /// # Errors
    ///
    /// [`DocumentError::Unsupported`] when this opener cannot open that kind
    /// of target, and [`DocumentError::Open`] or
    /// [`DocumentError::CommandFailed`] when trying failed.
    fn open(&self, target: &Target) -> Result<(), DocumentError>;
}

/// The program the system uses for the file or address. A line is ignored.
///
/// A layer over the [`open`](https://docs.rs/open) crate, which chooses the
/// launcher and protects a path that looks like an option. On macOS a call
/// waits for the launcher. On Linux and Windows it watches for a failure for
/// up to a quarter of a second, and a thread of that crate collects the
/// launcher later. An app that cannot spare the pause calls this from a task.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemOpener;

impl Opener for SystemOpener {
    fn open(&self, target: &Target) -> Result<(), DocumentError> {
        match target {
            Target::Url(url) => open_with_system(url.as_ref()),
            Target::Path(target) => open_with_system(target.path.as_os_str()),
        }
    }
}

/// Opens a path or an address with the system handler.
fn open_with_system(target: &OsStr) -> Result<(), DocumentError> {
    ::open::that_detached(target).map_err(|error| DocumentError::Open {
        program: None,
        source: without_text(&error),
    })
}

/// The same error without its text, which holds the whole command that failed.
fn without_text(error: &io::Error) -> io::Error {
    error.raw_os_error().map_or_else(
        || io::Error::from(error.kind()),
        io::Error::from_raw_os_error,
    )
}

/// Runs a command line the app builds from the target.
///
/// ```no_run
/// use avandar_tui_document::{CommandLine, CommandOpener, Opener, Target};
///
/// let opener = CommandOpener::new(|target: &Target| match target {
///     Target::Path(target) => CommandLine::new("bat", [target.path.as_os_str()]),
///     _ => CommandLine::new("true", [""; 0]),
/// });
/// # let target = Target::Url(String::new());
/// opener.open(&target)?;
/// # Ok::<(), avandar_tui_document::DocumentError>(())
/// ```
pub struct CommandOpener<F> {
    to_command_line: F,
}

impl<F: Fn(&Target) -> CommandLine> CommandOpener<F> {
    /// `to_command_line` is called once for each target opened.
    pub const fn new(to_command_line: F) -> Self {
        Self { to_command_line }
    }
}

impl<F: Fn(&Target) -> CommandLine> Opener for CommandOpener<F> {
    fn open(&self, target: &Target) -> Result<(), DocumentError> {
        (self.to_command_line)(target).run()
    }
}

#[cfg(test)]
mod tests;
```

In `crates/avandar-tui-document/src/open/editor.rs`, replace:

```rust
//! Editors that run in a terminal.
```

with:

```rust
//! Editors that run in a terminal, and opening one in a new tmux window.
```

In `crates/avandar-tui-document/src/open/editor.rs`, replace:

```rust
use super::command_line::{CommandLine, path_to_argument};
```

with:

```rust
use super::Opener;
use super::command_line::{CommandLine, path_to_argument};
use crate::error::DocumentError;
use crate::target::Target;
```

In `crates/avandar-tui-document/src/open/editor.rs`, replace:

```rust
            .finish_non_exhaustive()
    }
}
```

with:

```rust
            .finish_non_exhaustive()
    }
}

/// Opens a file in an editor in a new tmux window. An address is unsupported.
///
/// The window starts in the app's own directory. For use inside tmux: the app
/// checks that before it chooses this opener.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TmuxWindowOpener {
    editor: EditorCommand,
}

impl TmuxWindowOpener {
    /// Opens files with `editor`.
    #[must_use]
    pub const fn new(editor: EditorCommand) -> Self {
        Self { editor }
    }
}

impl Opener for TmuxWindowOpener {
    fn open(&self, target: &Target) -> Result<(), DocumentError> {
        match target {
            Target::Url(_) => Err(DocumentError::Unsupported {
                what: "opening an address in an editor",
            }),
            Target::Path(target) => {
                CommandLine::from_tmux_window(&self.editor, &target.path, target.line).run()
            }
        }
    }
}
```

In `crates/avandar-tui-document/src/open/reveal.rs`, replace:

```rust
use super::platform::Platform;
```

with:

```rust
use super::platform::Platform;
use super::{Opener, open_with_system};
use crate::error::DocumentError;
use crate::target::Target;
```

In `crates/avandar-tui-document/src/open/reveal.rs`, replace:

```rust
        .map_or_else(|| path.to_owned(), |path| path.replace('/', "\\").into())
}
```

with:

```rust
        .map_or_else(|| path.to_owned(), |path| path.replace('/', "\\").into())
}

/// Shows a file in the system's file manager. An address is unsupported.
///
/// On macOS and Windows the file is selected. On Linux its directory is
/// opened.
#[derive(Debug, Clone, Copy, Default)]
pub struct RevealOpener;

impl Opener for RevealOpener {
    fn open(&self, target: &Target) -> Result<(), DocumentError> {
        let Target::Path(target) = target else {
            return Err(DocumentError::Unsupported {
                what: "revealing an address",
            });
        };
        let platform = Platform::current();
        match RevealAction::from_path(platform, &target.path) {
            RevealAction::OpenDirectory(directory) => open_with_system(directory.as_os_str()),
            RevealAction::Run(command) => match command.run() {
                // Explorer reports a failure after it did what it was asked.
                Err(DocumentError::CommandFailed { .. }) if platform == Platform::Windows => Ok(()),
                result => result,
            },
        }
    }
}
```

Create `crates/avandar-tui-document/src/open/tests.rs`:

```rust
//! The layer over the `open` crate. Nothing is started here.

use std::error::Error;
use std::ffi::OsStr;
use std::io;

use super::platform::Platform;
use super::without_text;
use crate::DocumentError;

const MARKER: &str = "s3cr3t";

#[test]
fn an_error_of_the_system_handler_loses_its_text() {
    let not_found = io::Error::from_raw_os_error(2);
    for (error, kind, code) in [
        (io::Error::other(MARKER), io::ErrorKind::Other, None),
        (
            io::Error::new(io::ErrorKind::NotFound, MARKER),
            io::ErrorKind::NotFound,
            None,
        ),
        (
            io::Error::from_raw_os_error(2),
            not_found.kind(),
            not_found.raw_os_error(),
        ),
    ] {
        let source = without_text(&error);
        assert_eq!((source.kind(), source.raw_os_error()), (kind, code));
        let error = DocumentError::Open {
            program: None,
            source,
        };
        let cause = error.source().unwrap();
        for shown in [
            error.to_string(),
            format!("{error:?}"),
            cause.to_string(),
            format!("{cause:?}"),
        ] {
            assert!(!shown.contains(MARKER), "{shown}");
        }
    }
}

/// The first launcher gets the target as one argument or in the environment,
/// and never as a part of a script or a quoted command.
#[test]
fn the_system_handler_gets_the_target_as_data() {
    for target in [
        "/work/my file's name; echo $(date) & \"x\".md",
        "https://example.com/?a=1&b=%20;c|d",
    ] {
        let commands = ::open::commands(target);
        let command = &commands[0];
        let target = OsStr::new(target);
        let num_arguments = command
            .get_args()
            .filter(|argument| *argument == target)
            .count();
        let num_variables = command
            .get_envs()
            .filter(|(_, value)| *value == Some(target))
            .count();
        let expected = match Platform::current() {
            Platform::Windows => (0, 1),
            Platform::MacOs | Platform::Linux => (1, 0),
        };
        assert_eq!((num_arguments, num_variables), expected);
        let is_inside_another = command.get_args().any(|argument| {
            argument != target
                && argument
                    .to_string_lossy()
                    .contains(target.to_str().unwrap())
        });
        assert!(!is_inside_another);
    }
}

#[test]
fn an_option_is_a_path_to_the_system_handler() {
    let commands = ::open::commands("-a.md");
    let mut arguments = commands[0].get_args().map(OsStr::to_string_lossy);
    match Platform::current() {
        Platform::MacOs => assert!(arguments.any(|argument| argument == "--")),
        Platform::Linux => assert!(arguments.all(|argument| argument != "-a.md")),
        Platform::Windows => {}
    }
}
```

In `crates/avandar-tui-document/src/lib.rs`, replace:

```rust
pub use open::editor::EditorCommand;
pub use open::platform::Platform;
pub use open::reveal::RevealAction;
pub use open::text_file::{is_probably_text, is_text_file};
```

with:

```rust
pub use open::editor::{EditorCommand, TmuxWindowOpener};
pub use open::platform::Platform;
pub use open::reveal::{RevealAction, RevealOpener};
pub use open::text_file::{is_probably_text, is_text_file};
pub use open::{CommandOpener, Opener, SystemOpener};
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-document --all-features`

Expected: PASS on macOS and Linux. New are 3 in the crate, 1 in
`openers`, 1 in `command_runs`, 1 in `redaction` and 1 doc test. Nothing opened on
the desktop. `Cargo.lock` has gained `open`, `is-docker`, `is-wsl` and `once_cell`:
read its diff.

- [ ] **Step 5: Commit**

```sh
git add Cargo.toml Cargo.lock crates/avandar-tui-document
git commit -m "feat(document): open targets with the system, tmux or a command"
```

### Task 8: The README and the umbrella

Before changing publication settings, run
`cargo test -p avandar-tui-document --all-features --test copying --test surface --test targets`.
Require the Task 4 checks for ATK-77 and ATK-82 and the hidden-header
target check to pass. Keep the crate out of the umbrella until then.

**Files:**

- Create: `README.md`, `crates/avandar-tui-kit/tests/document.rs`,
  `crates/avandar-tui-kit/tests/markdown.rs`
- Change: `Cargo.toml`, `src/lib.rs`, the root `Cargo.toml`,
  `crates/avandar-tui-kit/Cargo.toml`, `crates/avandar-tui-kit/src/lib.rs`, the
  root `README.md`

- [ ] **Step 1: Write the failing tests**

Create `crates/avandar-tui-kit/tests/document.rs`:

```rust
//! The umbrella document feature exposes the standalone document crate.
#![cfg(feature = "document")]

use avandar_tui_kit::{
    document::{Document, DocumentSettings, DocumentState, PathStyle, Target},
    widgets::style::{Palette, Theme, WidthLimit},
};

#[test]
fn a_document_draws_with_the_umbrella_theme() {
    let theme = Theme::from_palette(Palette::NoColor);
    let document = Document::from_text("read");
    let lines = document.to_lines(WidthLimit::Cells(4), &theme);
    assert_eq!(lines[0].to_string(), "read");
}

#[test]
fn umbrella_document_reexport_is_usable() {
    let document = Document::from_text("src/main.rs:12");
    let state = DocumentState::new(document, DocumentSettings::default());
    assert_eq!(state.token_under_cursor(), Some("src/main.rs:12"));
    assert!(matches!(
        state.target_under_cursor(PathStyle::Posix),
        Some(Target::Path(target)) if target.line == Some(12)
    ));
}
```

Create `crates/avandar-tui-kit/tests/markdown.rs`:

```rust
//! The umbrella markdown feature turns on the document crate and its parser.
#![cfg(feature = "markdown")]

use avandar_tui_kit::document::{Document, MarkdownSettings};

#[test]
fn umbrella_markdown_reexport_is_usable() {
    let document = Document::from_markdown("a **b** c", MarkdownSettings::default());
    assert_eq!(document.line_text(0), Some("a b c"));
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-kit --no-default-features --features document`

Expected: FAIL: "the package 'avandar-tui-kit' does not contain this feature:
document".

- [ ] **Step 3: Add the features, the README and the crate docs**

The crate is publishable from here on. Its README says first which parts are thin
layers over other crates, and its examples are compiled and run as doc tests when
`markdown` is on.

Create `crates/avandar-tui-document/README.md`:

````markdown
# avandar-tui-document

Reading for terminal apps built with [ratatui](https://ratatui.rs) and
crossterm: documents with a cursor, markdown, logs that follow their end, and
opening the file or address under the cursor.

Two of its parts are thin layers over other crates. Use those directly when you
need no more than they do:

| Part | A thin layer over | What this crate adds | Use the base crate instead when |
| --- | --- | --- | --- |
| Markdown (`markdown`) | [`pulldown-cmark`](https://docs.rs/pulldown-cmark) | Styled, wrapped terminal rows with tables measured in cells and the toolkit's color roles | You need HTML, or your own layout from the parser's events |
| Opening | [`open`](https://docs.rs/open) | One trait, revealing a file, an editor in a new tmux window, and command lines a test can read | You only open a file or a URL with the system handler |
| Documents, logs, targets | nothing | The view, the following log and the token parser are this crate's own | A plain `Paragraph` with a scroll offset is enough |

If you only want markdown as a ratatui `Text`, without a view, look at
[`tui-markdown`](https://docs.rs/tui-markdown).

There are no default features. `markdown` adds the parser and `mouse` adds
selecting text with `ratatui-mouse`. Rust 1.88, ratatui 0.30 and crossterm 0.29
are required. The `avandar-tui-kit` umbrella has this crate as
`avandar_tui_kit::document`, behind its `document` feature, and its `markdown`
feature turns on this crate's.

## A document

```rust
use avandar_tui_document::{Document, DocumentMotion, DocumentSettings, DocumentState, MarkdownSettings};
use avandar_tui_widgets::Theme;
use ratatui::layout::Size;

let markdown = "# Notes\n\nSee src/main.rs:12 for the **loop**.";
let document = Document::from_markdown(markdown, MarkdownSettings::default());
let mut state = DocumentState::new(document, DocumentSettings::default());

// In a frame: `frame.render_widget(state.to_widget_mut(&theme), area)`.
let (size, theme) = (Size::new(20, 5), Theme::from_background(None, false));
state.lay_out(size, &theme);
let _ = state.apply(DocumentMotion::Down(2));
let _ = state.apply(DocumentMotion::WordForward(1));
assert_eq!(state.token_under_cursor(), Some("src/main.rs:12"));
```

The app reads its own files and handles its own keys. A copy between two cells
returns the text as it was written, never the drawing: a wrapped paragraph is
one line, and an emoji family is whole.

## A log

A log shows its newest lines until the reader scrolls up, and again once the
reader is back at the end. What is in view stays in view while old lines go.

```rust
use avandar_tui_document::{LogSettings, LogState, LogTail, TailSettings};

let mut log = LogState::new(LogSettings::default());
log.push_line("started");
assert!(log.is_following());

// For a file: `LogTail::read(path, &TailSettings::default())`.
let tail = LogTail::from_bytes(b"started\nready\n", false, &TailSettings::default());
log.replace_lines(tail.text.lines().map(str::to_owned));
assert_eq!(log.num_lines(), 2);
```

This crate watches no file and has no timer: the app decides when to read.

## Opening

A token is a path, with the line it names, or an `http` or `https` address.
Every other scheme is left alone, so text on screen cannot start an arbitrary
handler.

```rust
use std::path::Path;

use avandar_tui_document::{CommandLine, EditorCommand, PathStyle, Target};

let target = Target::from_token("src/main.rs:12:5", PathStyle::Posix).unwrap();
let Target::Path(target) = target.resolved_against(Path::new("/work")) else {
    panic!("a path")
};
let editor = EditorCommand::from_environment_values(None, Some("nvim")).unwrap();
let command = CommandLine::from_tmux_window(&editor, &target.path, target.line);
assert_eq!(command.arguments.last().unwrap(), "/work/src/main.rs");
```

`SystemOpener` uses the system's own program, `RevealOpener` shows a file in the
file manager, `TmuxWindowOpener` runs the command above, and `CommandOpener`
runs one your app builds. A line reaches the file only through an editor that
takes one. The openers work on macOS, Linux and Windows.

## Limits

- A path with a space in it is not recognized in a text.
- On Linux a file manager opens the file's directory and does not select it.
- The system handler and the launchers block for a moment. The rustdoc of each
  opener says for how long.

How the parts fit together is in the
[guide](https://github.com/AvandarLabs/avandar-tui-kit/blob/main/docs/document.md).

## License

MIT.
````

In `crates/avandar-tui-document/Cargo.toml`, replace:

```toml
keywords = ["ratatui", "tui", "markdown", "viewer", "pager"]
categories = ["command-line-interface"]
# Reading documents is not complete yet: `m9a-document-open` removes this line.
publish = false
```

with:

```toml
readme = "README.md"
keywords = ["ratatui", "tui", "markdown", "viewer", "pager"]
categories = ["command-line-interface"]
```

In `crates/avandar-tui-document/src/lib.rs`, replace:

```rust
//! Reading documents in a [ratatui](https://ratatui.rs) app: plain text, lines
//! the app styled and markdown in one view that scrolls, with or without a
//! cursor.
```

with:

```rust
//! Reading in a [ratatui](https://ratatui.rs) app: plain text, lines the app
//! styled and markdown in one view that scrolls, logs that follow their end,
//! and opening the file or address a text names.
```

In `crates/avandar-tui-document/src/lib.rs`, replace:

```rust
//! | Documents | nothing | The view, its cursor and the way from a cell back to the text | A plain `Paragraph` with a scroll offset is enough |
```

with:

```rust
//! | Opening | [`open`](https://docs.rs/open) | One trait, revealing a file, an editor in a new tmux window, and command lines a test can read | You only open a file or a URL with the system handler |
//! | Documents, logs, targets | nothing | The view, the following log and the token parser are this crate's own | A plain `Paragraph` with a scroll offset is enough |
```

In `crates/avandar-tui-document/src/lib.rs`, replace:

```rust
//!
//! # What a copy returns
```

with:

```rust
//!
//! # Logs
//!
//! A [`LogState`] is a view over lines that keep coming. It shows the newest
//! until the reader scrolls away. The app pushes lines, or reads the end of a
//! file with [`LogTail::read`] when it wants to and replaces them.
//!
//! # Opening
//!
//! [`DocumentState::target_under_cursor`], [`Target::from_token`] and
//! [`find_urls`] say what a text names. An [`Opener`] opens it:
//! [`SystemOpener`] with the system's program, [`RevealOpener`] in the file
//! manager, [`TmuxWindowOpener`] in an editor, [`CommandOpener`] with a command
//! line the app builds. What would be run is a [`CommandLine`], a value a test
//! can compare.
//!
//! # What a copy returns
```

In `crates/avandar-tui-document/src/lib.rs`, replace:

```rust
//! Both are off by default. None of this starts a thread, reads a file or
//! writes to the terminal.

#![cfg_attr(docsrs, feature(doc_cfg))]
```

with:

```rust
//! Both are off by default. Nothing here writes to the terminal. Files are
//! read by [`LogTail::read`] and [`is_text_file`], and programs are started by
//! the openers and [`CommandLine::run`], when the app calls them.

#![cfg_attr(docsrs, feature(doc_cfg))]

/// Compiles the README's examples.
#[cfg(all(doctest, feature = "markdown"))]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;
```

In `Cargo.toml`, replace:

```toml
avandar-tui-widgets = { path = "crates/avandar-tui-widgets", version = "0.1.0" }
```

with:

```toml
avandar-tui-widgets = { path = "crates/avandar-tui-widgets", version = "0.1.0" }
avandar-tui-document = { path = "crates/avandar-tui-document", version = "0.1.0" }
```

In `crates/avandar-tui-kit/Cargo.toml`, replace:

```toml
default = []
```

with:

```toml
default = []
document = ["dep:avandar-tui-document", "widgets"]
markdown = ["document", "avandar-tui-document/markdown"]
```

In `crates/avandar-tui-kit/Cargo.toml`, replace:

```toml
[dependencies]
```

with:

```toml
[dependencies]
avandar-tui-document = { workspace = true, optional = true }
```

In `crates/avandar-tui-kit/src/lib.rs`, replace:

```rust

/// Mouse reporting, selection, and pane routing.
```

with:

```rust

/// Documents, logs and opening what they name. The `markdown` feature adds the
/// markdown renderer.
#[cfg(feature = "document")]
pub use avandar_tui_document as document;

/// Mouse reporting, selection, and pane routing.
```

In `README.md`, after:

```markdown
| [`ratatui-mouse`](crates/ratatui-mouse/README.md) | `mouse` | Mouse reporting, hit areas, text selection, and mouse input for embedded panes |
```

add:

```markdown
| [`avandar-tui-document`](crates/avandar-tui-document/README.md) | `document`, `markdown` | Documents with a cursor, markdown, logs that follow their end, and opening the file or address a text names |
```

- [ ] **Step 4: Run them again**

Run:

```sh
cargo test -p avandar-tui-document -p avandar-tui-kit --all-features
cargo test -p avandar-tui-kit --no-default-features --features document
cargo test -p avandar-tui-kit --no-default-features --features markdown
```

Expected: PASS. The crate runs all three README examples as doc tests. The
umbrella runs both tests in `document.rs` with `document` alone, including
`a_document_draws_with_the_umbrella_theme`. With `markdown` it runs both
again and the parser test in `markdown.rs`. No other feature or direct
dependency may supply the theme in the test.

- [ ] **Step 5: Commit**

```sh
git add Cargo.toml Cargo.lock README.md crates/avandar-tui-document crates/avandar-tui-kit
git commit -m "feat(document): publish the crate and add it to the umbrella"
```

- [ ] **Step 6: Package every publishable crate together**

Run: `cargo +stable publish --workspace --dry-run`

Expected: succeeds, with `avandar-tui-document` among the packages it verifies.
Nothing is uploaded.

### Task 9: Finish

**Files:**

- Change: `docs/document.md`, `docs/architecture.md`
- Delete: `docs/plans/m9a-document-open.md`

- [ ] **Step 1: Write the docs**

In `docs/document.md`, replace:

```markdown
styled itself, and markdown. Its types and their contracts are in its rustdoc.
This page says how the parts fit together and which rules hold them.
```

with:

```markdown
styled itself, markdown, and logs. It also says what a text names, a file or an
address, and opens it. Its types and their contracts are in its rustdoc. This
page says how the parts fit together and which rules hold them.
```

In `docs/document.md`, after:

```markdown
its own. The header in a stacked label is cut to 32 cells and to 256 bytes.
```

add:

```markdown

A whole record keeps the tab for an empty first field. Selecting every
displayed row of a stack with records copies the body. A selection from
earlier text through the header includes it once, as does selecting the
header in a grid or a table without records. Repeated labels and borders
add nothing. A triple click takes one logical record through all its wraps.
```

In `docs/document.md`, replace:

```markdown

## Tests
```

with:

```markdown

## Logs

A `LogState` holds lines the app pushes, up to a limit, and draws rows from the
same layout as a document. Whether it follows its end is a fact of its own and
no scroll offset, so one row up from the end moves at once. Only a scroll or
`clear` changes it: following stops when the last row is out of view and starts
again when it is back.

Lines may come and go many times between two draws. The next layout catches up:

1. The rows of lines that went are taken out, and the others are counted from 0
   again. The row in view stays in view, or the oldest one left is shown.
2. Lines that came are wrapped. A new width or theme, and `replace_lines`, wrap
   all of them.
3. A log that follows goes to its last page.

A selection counts rows from the first line the log held, so it stays on its
text while old lines go.

`LogTail` reads the end of a file: one look at its metadata, one bounded read,
whole lines. It opens nothing but a regular file, because opening a pipe can
block. There is no watcher and no timer here. The app reads again when it wants
to and calls `replace_lines`.

## What a text names

A token runs between whitespace, without the punctuation around it.
`Target::from_token` reads it:

| Token | Names |
| --- | --- |
| Holds an `http` or `https` address | The address |
| Has any other `scheme://` | Nothing. Text on screen must not start an arbitrary handler. |
| Holds a `.` or a `/`, or a `\` in the Windows style | A path, with the line of `:12`, `:L12`, `:L1-L6`, `:12:5` or `:12-20` |
| Anything else | Nothing |

Nothing checks that the path exists. The app joins a relative path to its own
directory with `resolved_against`, and no opener guesses one. The cursor's token
is read from the line's text, so it is whole where the view wraps or cuts it.
When a resize hides the header, the displayed character determines the
target. Without one there is no target. Widening restores the saved place.

## Opening

An `Opener` opens a target without taking over the terminal. What it would run
is a `CommandLine`, a value that is the same on every platform the tests run on.

| Opener | Runs |
| --- | --- |
| `SystemOpener` | What the `open` crate chooses for this system |
| `RevealOpener` | `open -R` on macOS and `explorer.exe /select,` on Windows. On Linux the system handler on the file's directory. |
| `TmuxWindowOpener` | An `EditorCommand` in a new tmux window, at the line. The window starts in the app's own directory. |
| `CommandOpener` | What the app builds |

A path comes from text on screen, so it is never more than data:

- No command goes through a shell. tmux gets the editor and each argument
  separately, with the one thing it would read itself escaped: a `;` that ends an
  argument.
- A path that starts with `-` gets `./` in front, and for an editor one that
  starts with `+` too, because `+` starts a command there.
- An error names a program and never a target. The `open` crate writes the whole
  command into its error text, so that text is dropped.

Explorer reports a failure after it did its work, so its status is ignored.
`Platform` is the only place in the crate that asks what it was built for.

## Tests
```

In `docs/document.md`, replace:

```markdown
tests put text through every width and compare what comes back with the source.
```

with:

```markdown
tests put text through every width and compare what comes back with the source.

Command lines are compared as values for every platform. Three tests start a
program: the test program itself, an editor in a private tmux server on macOS
and Linux, and Explorer on Windows, which is asked what it has selected.
```

In `docs/architecture.md`, replace:

```text
├── avandar-tui-document/  documents with a cursor and scrolling, markdown
```

with:

```text
├── avandar-tui-document/  documents with a cursor and scrolling, markdown, logs, openers
```

In `docs/architecture.md`, replace:

```text
├── document.md         documents: rows, the way back to the text, cursor, markdown
```

with:

```text
├── document.md         documents: rows, the way back to the text, cursor, markdown, logs, opening
```

In `docs/architecture.md`, after:

```markdown
| `pulldown-cmark` | The markdown parser, behind the document crate's `markdown` feature, without its command-line and HTML features. |
```

add:

```markdown
| `open` | The program each system uses for a file or an address, behind the document crate's `SystemOpener`. |
```

In `docs/architecture.md`, replace:

```markdown
text it stands for, and copying goes through that map.

Modules are private and the crate root re-exports the public items. It is not
published and not in the umbrella until opening files is in it.
```

with:

```markdown
text it stands for, and copying goes through that map. A `LogState` shows lines
that keep coming. A `Target` is the file or address a text names, and an
`Opener` opens it.

Modules are private and the crate root re-exports the public items. The umbrella
exposes it as `document` and enables `widgets` for the drawing theme.
Its `markdown` feature also turns on the crate's parser.
```

In `docs/architecture.md`, after:

```markdown
| `ratatui-mouse` | The surface trait that `DocumentSurface` implements, behind feature `mouse`. |
```

add:

```markdown
| `open` | The system handler. No public signature names its types, and its error text is dropped because it holds the target. |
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

Expected: all succeed. Check the document crate against the starting suite
and the tests added in Tasks 2 through 8 on macOS and Linux. `just lint-targets` is what checks the Windows test and
`open/platform.rs` from here. If one fails, fix what it reports, then run all of
them again.

- [ ] **Step 3: Check what the crate brings**

Run: `cargo tree -p avandar-tui-document -e normal --depth 1`

Expected: `avandar-tui-widgets`, `crossterm`, `open`, `ratatui` and
`unicode-segmentation`, and nothing else.

This slice writes to no terminal and reads from none, so layers 3 to 6 do not
apply. Layer 7 is CI in Step 5, where the same tests run on Windows, with
`reveal_on_windows` in place of `tmux_window`.

- [ ] **Step 4: Delete this plan**

Run: `git rm docs/plans/m9a-document-open.md`

- [ ] **Step 5: Commit, push and read CI**

```sh
git add docs/document.md docs/architecture.md
git commit -m "docs(document): describe logs, targets and openers"
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: every job succeeds. In the Windows job, `explorer_selects_the_revealed_file`
is `ok`, now through `RevealOpener`. In the Linux and macOS jobs,
`an_editor_in_a_tmux_window_gets_its_arguments_unchanged` is `ok` and the log has no
`skipped: tmux is not installed`.

Landing completes reading and opening documents. `m9a-dif-documents`,
`m9a-huckleberry-pager` and `m13-brain-documents` can adopt it, and
`m9b-document-editing` builds on it.
