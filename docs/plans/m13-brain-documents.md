# `m13-brain-documents` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** brain's logs, copies, links and openers run on the toolkit's parts, and
in the sync log a step up from the newest line moves.

**Architecture:** The log views keep their frames and titles, and hold a
`LogState`. `src/logging/export.rs` reads a log's end with `LogTail`.
`src/clipboard.rs` keeps two things: the choice to ask the terminal inside tmux,
and brain's words for how a copy went. `src/open_target.rs` keeps the editor tab
as an `Opener` of its own, and everything else opens through the toolkit's.

**Tech Stack:** Rust 1.88 (edition 2024), ratatui 0.30, crossterm 0.29,
`avandar-tui-kit` with `document`, `term` and `widgets`.

**Repository:** `jpsyx/brain`, from `main`.

**Specs:** [`avandar-tui-document`, brain's adoption](../specs/avandar-tui-document.md#brain-m13-brain-documents),
[the log view](../specs/avandar-tui-document.md#logs),
[openers](../specs/avandar-tui-document.md#opening),
[`avandar-tui-term`, the clipboard](../specs/avandar-tui-term.md#clipboard),
[roadmap, M13](../specs/roadmap.md#m13-brain) and
[what changes on purpose](../specs/roadmap.md#behavior-that-changes-on-purpose),
[inventory](../inventory/brain.md).

---

## Before you start

Follow the [Brain checks](README.md#brain-checks) in the plan index first.

`m13-brain-inputs` is on brain's `main`, and `m9a-document-open` is on the
toolkit's.

```sh
rg -n 'avandar-tui-kit' Cargo.toml
curl -s https://raw.githubusercontent.com/AvandarLabs/avandar-tui-kit/main/crates/avandar-tui-kit/Cargo.toml | grep -E '^(document|term|widgets) = '
```

Expected: one line that names the toolkit's features, `widgets` among them, and
one line each for `document`, `term` and `widgets`.

Require the MS-9 toolkit repair ATK-85 on the exact revision used for
strict log export. Set `ATK85_FIX` to the full toolkit landing commit.
Keep the checkout and revision through Task 2.

```sh
export TOOLKIT="$(mktemp -d)/avandar-tui-kit"
git clone --quiet --branch main https://github.com/AvandarLabs/avandar-tui-kit "$TOOLKIT"
export TOOLKIT_REV="$(git -C "$TOOLKIT" rev-parse HEAD)"
(
set -eu
cd "$TOOLKIT"
git merge-base --is-ancestor "${ATK85_FIX:?}" "$TOOLKIT_REV"
cargo test --locked -p avandar-tui-document --all-features --test log_tail
)
```

Check the passing regressions in `tests/log_tail.rs` under the document
crate. With `max_bytes = 4` run both `LogTail::read` on a file and
`LogTail::from_bytes` on the same full bytes with `has_earlier_content = false`.

| Input | Required `is_lossy` |
| --- | --- |
| `"éabc"` and `"€abc"`, split only at the limit | `false` |
| `b"A\x80abc"` and `b"A\xffabc"`, invalid at the cut | `true` |
| `b"\xc3\xa9\x80ab"`, stray continuation immediately after the split | `true` |

A missing case or mismatch holds adoption. Keep Task 2's strict check.
The Finder behavior in Task 4 is macOS only. The fake openers test
routing. Windows file reveal remains unsupported.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| The umbrella re-exports the document crate flat, as `avandar_tui_kit::document`, and the clipboard is `avandar_tui_kit::term::clipboard` | `docs/document.md` and `docs/term.md` in the toolkit | Change the `use` lines |
| A log follows its newest line until the reader steps up, also when nothing was drawn since `scroll_to_end` | Task 1's test about the step up | The fix is a slice in the toolkit |
| With `LineOverflow::Scroll` a long line is cut at the right edge and not wrapped | The sync log in Task 5's look at it | The same |
| Inside tmux `ClipboardPreference::TmuxRoute` gives OSC 52 alone, and `NoRouteReason::BlockedByTmux` means that tmux is known to drop it | Task 3's tests in `src/clipboard/tests.rs` | The same |
| `CommandLine::run` gives the program none of the terminal's streams | `docs/document.md` in the toolkit | Leave the editor tab on the standard library |

## Interfaces

### Consumes

From `avandar_tui_kit::document`:

```rust
LogState::new(LogSettings)                                     // settings.overflow: LineOverflow::{Wrap, Scroll}
LogState::replace_lines(&mut self, impl IntoIterator<Item = String>)
LogState::{scroll_by, scroll_to_start, scroll_to_end, scroll_offset, num_lines, page_rows, to_widget_mut}
LogTail::read(&Path, &TailSettings) -> Result<LogTail, DocumentError>     // .text, .is_truncated, .is_lossy
find_urls(&str) -> Vec<&str>
trait Opener { fn open(&self, &Target) -> Result<(), DocumentError>; }
SystemOpener, RevealOpener, CommandLine::new(..).run(), Target::{Path(PathTarget), Url}
```

From `avandar_tui_kit::term`:

```rust
clipboard::{choose_clipboard_routes, copy_to_clipboard, probe_tmux_clipboard}
clipboard::{ClipboardPreference::TmuxRoute, ClipboardError, NoRouteReason, RouteFailure, RouteFailureKind}
environment::TerminalEnvironment::{detect, from_lookup}
screen::TerminalOutput::open(ScreenChoice::ControllingTerminal)
```

From `avandar_tui_kit::widgets`: `Theme`.

### Produces

```rust
// brain::clipboard
pub enum CopyReport { Confirmed { tool: &'static str }, Sent }
impl CopyReport { pub fn describe(self, what: &str) -> String; }
pub fn copy_path(path: &Path) -> Result<CopyReport>;
pub fn copy_text(text: &str) -> Result<CopyReport>;

// brain::open_target
pub struct EditorTabOpener<'a> { pub protection: Option<&'a EditProtection> }
impl Opener for EditorTabOpener<'_> {}
pub fn open_path(path: &Path, protection: Option<&EditProtection>) -> Result<()>;
pub fn reveal_path(path: &Path) -> Result<()>;

// inside brain
App::{open_sync_log, tick_sync_log};
LogsView::from_text(kind: LogKind, text: &str) -> LogsView;     // .log: LogState
```

`select_clipboard_backend`, `ClipboardEnv`, the OSC 52 encoders,
`open_target::{copy_to_clipboard, copy_text_to_clipboard, open_in_editor_tab, open_with_system}`,
`tail_scroll` and `extract_urls` are gone.

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/tui/app_brain/tests/sync_log.rs` | create | The sync log as a person uses it |
| `src/clipboard.rs` | rewrite | brain's choice of route, and its words |
| `src/clipboard/tests.rs` | create | What is refused, asked and said |
| `tests/clipboard.rs` | delete | It tested the chooser and the encoders, which are the toolkit's now |
| `src/tui/draw_sync_log.rs`, `src/tui/logs_view.rs` | change | Frames around a `LogState` |
| `src/tui/sync_engine/app.rs`, `src/tui/runtime/tick.rs`, `src/tui/draw/mod.rs` | change | The tick reads the sync's log, and drawing reads no file |
| `src/tui/modal_state.rs`, `src/tui/overlay/mod.rs`, `src/tui/handlers/overlay.rs`, `src/tui/app_actions/global.rs` | change | The modal's state and keys |
| `src/tui/state/shell.rs` | change | Scrolling the Logs view |
| `src/logging/export.rs` | change | The end of a log through `LogTail` |
| `src/command/logs/`, `src/tui/app_actions/logs.rs`, `src/tui/app_actions/entry_commands.rs`, `src/tui/draw_modals/log_path.rs`, `src/tui/share/` | change | How a copy went |
| `src/open_target.rs`, `src/tui/search_view.rs`, `src/tui/shell.rs` | change | The openers |
| `src/tui/links.rs`, `src/tui/state/tasks/links.rs` | change | Links found by the toolkit |
| `src/tui/app_brain/tests/{mod,panel_geometry,short_lists}.rs`, `src/tui/tests/{links,log_modals}.rs`, `tests/log_export.rs`, `tests/log_export_process.rs` | change | The new names, and what is new |
| `Cargo.toml`, `Cargo.lock` | change | The `document` feature |
| 6 files in `docs/` | change | Logs, copies, links and openers |

What becomes of the tests that go: the 12 of `tests/clipboard.rs` and the one
about backend names, the 3 about the sync log's scroll limit and the 3 about
finding links describe parts the toolkit has now, with its own tests for each.
brain keeps the tests about its own part, and gains the ones above.

## Rules for this slice

- Every commit bumps brain's patch version, as its `AGENTS.md` asks.
- Inside tmux brain asks the terminal and runs no tool of this machine, as it
  does today: whoever is attached may sit at another one.
- A copy that tmux is known to drop is refused with the setting that allows it,
  and nothing is sent. brain changes no setting. A tmux that gives no answer, and
  one with a client in control mode, are not a block. Every other copy through
  the terminal is reported as sent and not confirmed.
- These change on purpose too. Nothing else changes for a person:
  - `k` in the sync log moves at once after it followed the newest line.
  - `Ctrl+Enter` shows a file selected in Finder. A directory still opens itself.
  - A local Linux terminal with `TERM=dumb` and no display is refused, where brain
    sent it a sequence it cannot read. A tool that can do the copy is used whatever
    `TERM` says.
  - A failed copy says why, in the shell and in `brain logs`.
  - The verbose log names the tool that failed and its exit code, and no longer
    what the tool wrote to its standard error.
  - In a task's notes only a whole `http` or `https` address is a link.
    `git+https://` is none, nor is the address inside it, and a backtick at the end
    is not part of one. The note itself stays as it is.
- No test starts a real opener or writes to a real clipboard. The process tests
  put their own programs first on `PATH` and run with `TERM=dumb`, so that a copy
  cannot reach the terminal they were started from.
- Do not run `cargo fmt` over the repository: many files of `main` are not in
  rustfmt's form. Format the files this plan creates.
- If the toolkit is wrong, the fix is a slice there. Never patch it from here.

### Task 1: The sync log on a `LogState`

**Files:** Create `src/tui/app_brain/tests/sync_log.rs`. Change
`src/tui/app_brain/tests/mod.rs`, `src/tui/sync_engine/app.rs`,
`src/tui/modal_state.rs`, `src/tui/draw_sync_log.rs`, `src/tui/draw/mod.rs`,
`src/tui/runtime/tick.rs`, `src/tui/handlers/overlay.rs`,
`src/tui/overlay/mod.rs`, `src/tui/app_actions/global.rs`, `Cargo.toml` and three
docs.

- [ ] **Step 1: Write the failing tests**

They need a place where new lines arrive. An empty one is enough to see them
fail.

Create `src/tui/app_brain/tests/sync_log.rs`:

```rust
//! The sync-status modal: what it shows while a sync writes, and scrolling it.

use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use ratatui::{Terminal, backend::TestBackend};

use super::*;
use crate::sync::current::Reporter;
use crate::tui::action::GlobalAction;
use crate::tui::draw::draw;
use crate::tui::event_loop::update_application;

const NUM_LINES: usize = 60;

/// An app with the modal open over a sync that has written some lines.
struct OpenedModal {
    app: App,
    sync: Reporter,
    terminal: Terminal<TestBackend>,
}

impl OpenedModal {
    fn open(temporary: &tempfile::TempDir) -> Self {
        let cli = Cli::parse_from(["tasks"]);
        let app = test_app(temporary, &cli, AgentKind::Claude);
        let paths = app.context.workspace().paths().clone();
        let sync = Reporter::begin(&paths, "pull", "2026-12-20T00:00:00Z", std::process::id());
        for index in 0..NUM_LINES {
            sync.line(&format!("moved file {index}."));
        }
        let terminal = Terminal::new(TestBackend::new(100, 24)).expect("test terminal");
        let mut modal = Self {
            app,
            sync,
            terminal,
        };
        modal
            .app
            .execute_global_action(GlobalAction::ShowSyncStatus);
        modal
    }

    fn press(&mut self, code: KeyCode) {
        let key = KeyEvent::new(code, KeyModifiers::NONE);
        update_application(&mut self.app, &Event::Key(key));
    }

    /// What is on the screen after one more turn of the event loop.
    fn screen(&mut self) -> String {
        self.app.tick_sync_log();
        self.draw()
    }

    fn draw(&mut self) -> String {
        self.terminal
            .draw(|frame| draw(frame, &mut self.app))
            .expect("draw the modal");
        self.terminal.backend().to_string()
    }
}

fn line(index: usize) -> String {
    format!("moved file {index}.")
}

#[test]
fn the_modal_opens_at_the_newest_line_and_follows_the_sync() {
    let temporary = tempfile::tempdir().unwrap();
    let mut modal = OpenedModal::open(&temporary);

    assert!(modal.screen().contains(&line(NUM_LINES - 1)));

    modal.sync.line("all files are in place.");
    assert!(modal.screen().contains("all files are in place."));
}

#[test]
fn stepping_up_from_the_newest_line_moves_the_view() {
    let temporary = tempfile::tempdir().unwrap();
    for to_end in [None, Some(KeyCode::Char('G')), Some(KeyCode::End)] {
        let mut modal = OpenedModal::open(&temporary);
        modal.screen();
        if let Some(to_end) = to_end {
            modal.press(to_end);
        }
        modal.press(KeyCode::Char('k'));

        let screen = modal.screen();
        assert!(
            !screen.contains(&line(NUM_LINES - 1)),
            "{to_end:?}: {screen}"
        );
        assert!(
            screen.contains(&line(NUM_LINES - 2)),
            "{to_end:?}: {screen}"
        );
    }
}

#[test]
fn a_reader_who_stepped_up_stays_there_while_the_sync_writes() {
    let temporary = tempfile::tempdir().unwrap();
    let mut modal = OpenedModal::open(&temporary);
    modal.screen();
    modal.press(KeyCode::Char('k'));
    let before = modal.screen();

    modal.sync.line("all files are in place.");
    assert_eq!(modal.screen(), before);

    modal.press(KeyCode::Char('G'));
    assert!(modal.screen().contains("all files are in place."));
}

#[test]
fn drawing_the_modal_reads_no_file() {
    let temporary = tempfile::tempdir().unwrap();
    let mut modal = OpenedModal::open(&temporary);
    let before = modal.screen();

    let log = modal.app.context.workspace().paths().sync_current_log();
    std::fs::write(log, "another text\n").unwrap();
    assert_eq!(modal.draw(), before);
}
```

In `src/tui/app_brain/tests/mod.rs`, replace:

```rust
mod sync_engine;
```

with:

```rust
mod sync_engine;
mod sync_log;
```

In `src/tui/sync_engine/app.rs`, replace:

```rust

    /// The "Show sync status" modal's body for a v2 workspace.
```

with:

```rust

    /// Reads what the open sync-status modal shows.
    pub(crate) fn tick_sync_log(&mut self) {}

    /// The "Show sync status" modal's body for a v2 workspace.
```

- [ ] **Step 2: Run them**

Run: `cargo test --profile fast-test --lib -- tests::sync_log`

Expected: FAIL, three of four. `stepping_up_from_the_newest_line_moves_the_view`
shows the bug: the state counted rows past the end, so a step up changed a number
and not the view. The other two fail because drawing read the file.

- [ ] **Step 3: Add the toolkit's `document`**

Use the same `TOOLKIT_REV` checked for ATK-85. Repeat the checks if it changes.

```sh
test "${TOOLKIT_REV:?}" = "$(git -C "$TOOLKIT" rev-parse HEAD)" || exit 1
perl -pi -e 's/(avandar-tui-kit", rev = ")[0-9a-f]{40}(", features = \[[^\]]*"agent", )/$1$ENV{TOOLKIT_REV}$2"document", /' Cargo.toml
cargo metadata --format-version 1 > /dev/null
grep -F "#$TOOLKIT_REV" Cargo.lock
git diff --stat Cargo.lock
```

Expected: `Cargo.lock` gains `avandar-tui-document` and what it needs.

- [ ] **Step 4: Give the modal a `LogState`, and read on the tick**

A transcript lines its counts up, so its lines are cut and not wrapped.

In `src/tui/modal_state.rs`, replace:

```rust

use avandar_tui_kit::widgets::input::{ComposeState, TextFieldState};
```

with:

```rust

use avandar_tui_kit::document::{LineOverflow, LogSettings, LogState};
use avandar_tui_kit::widgets::input::{ComposeState, TextFieldState};
```

In `src/tui/modal_state.rs`, replace:

```rust
/// Holds only the scroll position; the body is re-read from the running sync's
/// `current.log` on every frame, so the modal tails a sync in progress instead
/// of showing a snapshot. When no sync is running it says exactly that — an
/// earlier run's transcript is deliberately not offered.
pub(crate) struct SyncLogState {
    pub(crate) scroll: u16,
```

with:

```rust
/// The tick replaces its lines while the modal is open, so it tails a sync in
/// progress instead of showing a snapshot. It follows the newest line until
/// the reader scrolls up. When no sync is running it says exactly that: an
/// earlier run's transcript is deliberately not offered.
pub(crate) struct SyncLogState {
    pub(crate) log: LogState,
}

impl SyncLogState {
    /// The modal with `lines`, at the newest one.
    pub(crate) fn new(lines: Vec<String>) -> Self {
        let mut settings = LogSettings::default();
        // A transcript lines its counts up. Wrapping would break the columns.
        settings.overflow = LineOverflow::Scroll;
        let mut log = LogState::new(settings);
        log.replace_lines(lines);
        Self { log }
    }
```

In `src/tui/sync_engine/app.rs`, replace:

```rust
use crate::tui::modal_state::FlashKind;
```

with:

```rust
use crate::tui::draw_sync_log::sync_log_body;
use crate::tui::modal_state::{FlashKind, SyncLogState};
```

In `src/tui/sync_engine/app.rs`, replace:

```rust
    /// Reads what the open sync-status modal shows.
    pub(crate) fn tick_sync_log(&mut self) {}
```

with:

```rust
    /// "Show sync status": what the sync says now.
    pub(crate) fn open_sync_log(&mut self) {
        let lines = self.sync_log_lines();
        let _ = self
            .overlay
            .open(Overlay::SyncLog(SyncLogState::new(lines)));
    }

    /// Reads what the open sync-status modal shows, so that it follows the
    /// sync. Drawing reads nothing.
    pub(crate) fn tick_sync_log(&mut self) {
        if !matches!(self.overlay.modal(), Some(Overlay::SyncLog(_))) {
            return;
        }
        let lines = self.sync_log_lines();
        if let Some(Overlay::SyncLog(state)) = self.overlay.modal_mut() {
            state.log.replace_lines(lines);
        }
    }

    /// The status report on a v2 workspace, else the running sync's transcript.
    fn sync_log_lines(&self) -> Vec<String> {
        if self.services.sync_engine_bound() {
            return self.sync_engine_status_lines();
        }
        let live = crate::sync::current::live_log(self.context.workspace().paths());
        sync_log_body(live.as_deref())
    }
```

In `src/tui/sync_engine/app.rs`, replace:

```rust
    pub(crate) fn sync_engine_status_lines(&self) -> Vec<String> {
```

with:

```rust
    fn sync_engine_status_lines(&self) -> Vec<String> {
```

In `src/tui/runtime/tick.rs`, replace:

```rust
            RecurringStage::TickTriageGateAndRefreshTasks => app.tick_triage_gate(),
        }
    }
}

```

with:

```rust
            RecurringStage::TickTriageGateAndRefreshTasks => app.tick_triage_gate(),
        }
    }
    app.tick_sync_log();
}

```

In `src/tui/draw/mod.rs`, replace:

```rust
use crate::tui::draw_sync_log::{draw_sync_log, sync_log_body};
```

with:

```rust
use crate::tui::draw_sync_log::draw_sync_log;
```

In `src/tui/draw/mod.rs`, delete:

```rust
    // Re-read every frame so the sync-log modal tails a running sync. Read
    // before the overlay borrow so the two don't overlap.
    let sync_log = matches!(app.overlay.modal(), Some(Overlay::SyncLog(_))).then(|| {
        if app.services.sync_engine_bound() {
            app.sync_engine_status_lines()
        } else {
            sync_log_body(
                crate::sync::current::live_log(app.context.workspace().paths()).as_deref(),
            )
        }
    });
```

In `src/tui/draw/mod.rs`, replace:

```rust
        Some(Overlay::SyncLog(state)) => {
            draw_sync_log(f, theme, state, sync_log.unwrap_or_default(), area);
        }
```

with:

```rust
        Some(Overlay::SyncLog(state)) => draw_sync_log(f, theme, state, area),
```

In `src/tui/handlers/overlay.rs`, replace:

```rust
use crate::tui::modal_state::{SessionClosePickerState, SessionRenamePickerState};
```

with:

```rust
use crate::tui::modal_state::{SessionClosePickerState, SessionRenamePickerState, SyncLogState};
```

In `src/tui/handlers/overlay.rs`, replace:

```rust
/// The modal follows the tail by default (`scroll: u16::MAX` is clamped to the
/// last page when drawn), so `k` steps back through history and `G` returns to
/// following.
pub(crate) fn handle_sync_log_key(app: &mut App, k: &crossterm::event::KeyEvent) {
    let Some(Overlay::SyncLog(log)) = app.overlay.modal_mut() else {
```

with:

```rust
/// The modal follows the newest line. `k` steps back through what came before,
/// and `G` returns to following.
pub(crate) fn handle_sync_log_key(app: &mut App, k: &crossterm::event::KeyEvent) {
    let Some(Overlay::SyncLog(SyncLogState { log })) = app.overlay.modal_mut() else {
```

In `src/tui/handlers/overlay.rs`, replace:

```rust
        KeyCode::Char('j') | KeyCode::Down => log.scroll = log.scroll.saturating_add(1),
        KeyCode::Char('k') | KeyCode::Up => log.scroll = log.scroll.saturating_sub(1),
        KeyCode::Char('g') | KeyCode::Home => log.scroll = 0,
        KeyCode::Char('G') | KeyCode::End => log.scroll = u16::MAX,
        KeyCode::PageDown => log.scroll = log.scroll.saturating_add(10),
        KeyCode::PageUp => log.scroll = log.scroll.saturating_sub(10),
```

with:

```rust
        KeyCode::Char('g') | KeyCode::Home => log.scroll_to_start(),
        KeyCode::Char('G') | KeyCode::End => log.scroll_to_end(),
        KeyCode::Char('j') | KeyCode::Down => {
            log.scroll_by(1);
        }
        KeyCode::Char('k') | KeyCode::Up => {
            log.scroll_by(-1);
        }
        KeyCode::PageDown => {
            log.scroll_by(10);
        }
        KeyCode::PageUp => {
            log.scroll_by(-10);
        }
```

In `src/tui/app_actions/global.rs`, replace:

```rust
use crate::tui::modal_state::{AssigneeFilterState, FlashKind, SyncLogState};
```

with:

```rust
use crate::tui::modal_state::{AssigneeFilterState, FlashKind};
```

In `src/tui/app_actions/global.rs`, replace:

```rust
                let _ = self
                    .overlay
                    .open(Overlay::SyncLog(SyncLogState { scroll: u16::MAX }));
```

with:

```rust
                self.open_sync_log();
```

In `src/tui/overlay/mod.rs`, replace:

```rust
                Overlay::SyncLog(SyncLogState { scroll: 0 }),
```

with:

```rust
                Overlay::SyncLog(SyncLogState::new(Vec::new())),
```

Update the sync log case in `src/tui/app_brain/tests/screen_surfaces.rs`.
Keep the body with the tab. Construct `let mut state = SyncLogState::new(body);`
and pass `frame`, the dark theme, `&mut state` and `frame.area()` to
`draw_sync_log`. Assert the rendered row still contains `sync here`.
Convert the tab at the drawing boundary if needed. Preserve the original
log body. Run `cargo test --profile fast-test --lib -- screen_surfaces:: sync_log`
before and after the switch.

Replace all of `src/tui/draw_sync_log.rs` with:

```rust
//! The live sync-log modal (palette: "Show sync status").
//!
//! On a v2 workspace the body is the `brain sync status` report (plan unit
//! M5.4); otherwise it is the legacy transcript below. The tick reads it again
//! while the modal is open, so the modal tails a sync in progress rather than
//! showing a snapshot taken when it opened.
//!
//! With no sync running it says so and offers nothing else: an earlier run's
//! transcript looks like an answer to "what is happening now?" while answering a
//! different question.

use avandar_tui_kit::widgets::layout::centered_rect;
use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::Frame;
use ratatui::layout::{Rect, Size};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear};

use super::modal_state::SyncLogState;

/// What the modal shows for a workspace, given the live log. Pure.
#[must_use]
pub(crate) fn sync_log_body(live: Option<&str>) -> Vec<String> {
    live.map_or_else(
        || vec!["No sync is running right now.".to_owned()],
        |log| {
            let lines: Vec<String> = log.lines().map(str::to_owned).collect();
            if lines.is_empty() {
                vec!["A sync just started; waiting for its first line…".to_owned()]
            } else {
                lines
            }
        },
    )
}

pub(crate) fn draw_sync_log(f: &mut Frame, theme: &Theme, state: &mut SyncLogState, area: Rect) {
    let width = 90.min(area.width);
    let height = area.height.saturating_sub(4).max(6);
    let modal = centered_rect(area, Size::new(width, height));
    f.render_widget(Clear, modal);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.style(Role::Info))
        .title(Line::from(vec![
            Span::raw(" "),
            Span::styled("Sync status", theme.style(Role::Heading)),
            Span::raw(" "),
        ]))
        .title_bottom(Line::from(Span::styled(
            " j/k scroll · Esc closes ",
            theme.style(Role::Muted),
        )));
    let inner = block.inner(modal);
    f.render_widget(block, modal);
    f.render_widget(state.log.to_widget_mut(theme), inner);
}

#[cfg(test)]
mod tests {
    use super::sync_log_body;

    #[test]
    fn with_no_running_sync_the_modal_says_exactly_that() {
        assert_eq!(
            sync_log_body(None),
            ["No sync is running right now.".to_owned()]
        );
    }

    #[test]
    fn a_running_sync_shows_its_transcript_line_by_line() {
        assert_eq!(
            sync_log_body(Some("syncing now (pull)\n\nProbing…\n  found: nothing\n")),
            [
                "syncing now (pull)".to_owned(),
                String::new(),
                "Probing…".to_owned(),
                "  found: nothing".to_owned(),
            ]
        );
    }

    #[test]
    fn a_sync_with_no_lines_yet_says_it_is_starting() {
        assert_eq!(
            sync_log_body(Some("")),
            ["A sync just started; waiting for its first line…".to_owned()]
        );
    }
}
```


- [ ] **Step 5: Run the tests**

Run: `cargo test --profile fast-test --lib -- sync_log overlay sync_engine`

Expected: PASS.

- [ ] **Step 6: Update the docs**

In `docs/architecture.md`, replace:

```markdown
  `widgets`): borrows the terminal and gives it back, also after a crash, reads
  directories, matches names, runs each agent in a pane, knows how each agent is
  started and typed to and which of its sessions can be resumed, and holds the parts
  of the screen that are not about brain: roles, widths and wrapping. It is built on
```

with:

```markdown
  `document`, `widgets`): borrows the terminal and gives it back, also after a crash,
  reads directories, matches names, runs each agent in a pane, knows how each agent is
  started and typed to and which of its sessions can be resumed, reads and shows logs,
  copies, finds links and opens files, and holds the parts of the screen that are not
  about brain: roles, widths and wrapping. It is built on
```

In `docs/decisions.md`, replace:

```markdown
over the running sync's `current.log`, re-read every frame so it tails rather
than snapshots.
```

with:

```markdown
over the running sync's `current.log`, read again on every tick so it tails
rather than snapshots. The tick reads and drawing only draws, so a slow disk
never holds a frame.
```

In `docs/decisions.md`, replace:

```markdown
`brain sync status` report, re-read every frame.
```

with:

```markdown
`brain sync status` report, read again on every tick.
```

In `docs/keybindings.md`, replace:

```markdown
  transcript, re-read every frame. Says "No sync is running right now." when
  there is none; an earlier run's log is not shown. `j`/`k` scroll, `g` jumps to
  the start, `G` returns to following the tail, `PgUp`/`PgDn` page, `q`/`Esc`
  close. Captive over every modal except help. On a protocol 2 workspace it
  shows the `brain sync status` report, re-read every frame, with the same
  keys.
```

with:

```markdown
  transcript, read again on every tick while it is open. Says "No sync is
  running right now." when there is none; an earlier run's log is not shown.
  `j`/`k` scroll, `g` jumps to the start, `G` returns to following the tail,
  `PgUp`/`PgDn` page, `q`/`Esc` close. A step up from the newest line stops the
  following at once and moves by one row. Captive over every modal except help. On a
  protocol 2 workspace it shows the `brain sync status` report, read again on every
  tick, with the same keys.
```

- [ ] **Step 7: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add Cargo.toml Cargo.lock src docs
git commit -m "fix: step up from the newest line of the sync log (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 2: The Logs view and the end of a log

**Files:** Change `src/logging/export.rs`, `src/tui/logs_view.rs`,
`src/tui/state/shell.rs`, `src/tui/app_brain/tests/panel_geometry.rs`,
`src/tui/tests/log_modals.rs`, `tests/log_export.rs` and `docs/architecture.md`.

- [ ] **Step 1: Pin down what the exporter refuses**

In `tests/log_export.rs`, replace:

```rust
    assert!(recent_logs(&path).is_err());
}
```

with:

```rust
    assert!(recent_logs(&path).is_err());
    assert!(recent_logs(temp.path()).is_err());
}

#[test]
fn recent_logs_refuse_a_file_that_is_not_text() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("run.log");
    std::fs::write(&path, b"event 1\n\xff\xfe\n").unwrap();
    let error = recent_logs(&path).unwrap_err();
    assert_eq!(error.to_string(), "log file is not UTF-8 text");
}
```

- [ ] **Step 2: Run them**

Run: `cargo test --profile fast-test --test log_export`

Expected: PASS, six tests, before and after this task: a file that is not text
and a directory stay refused.

- [ ] **Step 3: Read the end of a log with `LogTail`**

Replace all of `src/logging/export.rs` with:

```rust
//! Bounded diagnostic excerpts shared by the TUI and CLI.

use std::path::Path;

use anyhow::{Context, Result, ensure};
use avandar_tui_kit::document::{LogTail, TailSettings};

/// Read the most recent log context without loading a days-long run into memory.
pub fn recent_logs(path: &Path) -> Result<String> {
    let mut settings = TailSettings::default();
    settings.max_bytes = 256 * 1024;
    settings.max_lines = 2_000;
    let tail = LogTail::read(path, &settings).context("read brain log file")?;
    ensure!(!tail.is_lossy, "log file is not UTF-8 text");
    ensure!(!tail.text.is_empty(), "the log file has no entries yet");
    let notice = if tail.is_truncated {
        "Older log content omitted; open the source file for the full history."
    } else {
        "Complete log content as read."
    };
    Ok(format!(
        "Brain version: {} (exporter)\nLog source: {}\nRecent log context (up to 2,000 lines / 256 KiB).\n{notice}\n\n{}",
        env!("CARGO_PKG_VERSION"),
        path.display(),
        tail.text
    ))
}
```


- [ ] **Step 4: Put the Logs view on a `LogState`**

The test of what the receiver view leaves out ran on a copy of the code. It runs
on the code now.

In `src/tui/logs_view.rs`, replace:

```rust

use avandar_tui_kit::widgets::style::{Role, Theme};
```

with:

```rust

use avandar_tui_kit::document::{LogSettings, LogState};
use avandar_tui_kit::widgets::style::{Role, Theme};
```

In `src/tui/logs_view.rs`, replace:

```rust
    widgets::{Block, Borders, Paragraph, Wrap},
```

with:

```rust
    widgets::{Block, Borders},
```

In `src/tui/logs_view.rs`, replace:

```rust
    fn title(self) -> &'static str {
```

with:

```rust
    const fn title(self) -> &'static str {
```

In `src/tui/logs_view.rs`, replace:

```rust
}

pub(crate) struct LogsView {
    pub(crate) kind: LogKind,
    pub(crate) text: String,
    pub(crate) scroll: u16,
}

fn load_text(kind: LogKind, path: &Path) -> Option<String> {
    // Both kinds read through the bounded tail exporter, so a days-long run
    // never loads whole into memory.
    let content = crate::logging::export::recent_logs(path).ok()?;
    Some(match kind {
        LogKind::Brain => content,
        LogKind::Receiver => content
            .lines()
            .filter(|line| line.contains("receiver"))
            .collect::<Vec<_>>()
            .join("\n"),
    })
```

with:

```rust

    /// The part of an exported log this view shows.
    fn filter(self, content: String) -> String {
        match self {
            Self::Brain => content,
            Self::Receiver => content
                .lines()
                .filter(|line| line.contains("receiver"))
                .collect::<Vec<_>>()
                .join("\n"),
        }
    }
}

/// A log file read once, with the place the reader is at.
pub(crate) struct LogsView {
    /// Names the kind and, when known, the displayed file.
    title: String,
    pub(crate) log: LogState,
```

In `src/tui/logs_view.rs`, replace:

```rust
        let text = path
            .and_then(|path| load_text(kind, path))
            .filter(|content| !content.is_empty())
            .unwrap_or_else(|| "No log entries are available for this brain run yet.".to_owned());
        Self {
            kind,
            text,
            scroll: u16::MAX,
        }
```

with:

```rust
        // Both kinds read through the bounded tail exporter, so a days-long
        // run never loads whole into memory.
        let text = path
            .and_then(|path| crate::logging::export::recent_logs(path).ok())
            .map(|content| kind.filter(content))
            .filter(|content| !content.is_empty())
            .unwrap_or_else(|| "No log entries are available for this brain run yet.".to_owned());
        Self::from_text(kind, &text)
```

In `src/tui/logs_view.rs`, replace:

```rust
    /// Border title naming the kind and, when known, the displayed file.
    pub(crate) fn title(&self) -> String {
        source_filename(&self.text).map_or_else(
            || self.kind.title().to_owned(),
            |filename| format!("{} \u{b7} {filename}", self.kind.title()),
        )
    }

    pub(crate) fn scroll_by(&mut self, amount: i16) {
        if amount.is_negative() {
            self.scroll = self.scroll.saturating_sub(amount.unsigned_abs());
        } else {
            self.scroll = self.scroll.saturating_add(amount.unsigned_abs());
        }
```

with:

```rust
    /// The view of `text`, at its newest line.
    pub(crate) fn from_text(kind: LogKind, text: &str) -> Self {
        let title = source_filename(text).map_or_else(
            || kind.title().to_owned(),
            |filename| format!("{} \u{b7} {filename}", kind.title()),
        );
        let mut log = LogState::new(LogSettings::default());
        log.replace_lines(text.lines().map(str::to_owned));
        Self { title, log }
```

In `src/tui/logs_view.rs`, replace:

```rust
        .title(logs.title());
    let inner = block.inner(area);
    f.render_widget(block, area);
    let paragraph = Paragraph::new(logs.text.as_str()).wrap(Wrap { trim: false });
    let last_page = paragraph
        .line_count(inner.width)
        .saturating_sub(usize::from(inner.height));
    logs.scroll = logs
        .scroll
        .min(u16::try_from(last_page).unwrap_or(u16::MAX));
    f.render_widget(paragraph.scroll((logs.scroll, 0)), inner);
```

with:

```rust
        .title(logs.title.as_str());
    let inner = block.inner(area);
    f.render_widget(block, area);
    f.render_widget(logs.log.to_widget_mut(theme), inner);
```

In `src/tui/logs_view.rs`, replace:

```rust
        let filtered = content
            .lines()
            .filter(|line| line.contains("receiver"))
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(filtered, "receiver server started\nreceiver request sms");
```

with:

```rust
        assert_eq!(
            super::LogKind::Receiver.filter(content.to_owned()),
            "receiver server started\nreceiver request sms"
        );
```

In `src/tui/state/shell.rs`, replace:

```rust
            logs.scroll_by(amount);
```

with:

```rust
            logs.log.scroll_by(i32::from(amount));
```

In `src/tui/state/shell.rs`, replace:

```rust
            logs.scroll = 0;
```

with:

```rust
            logs.log.scroll_to_start();
```

In `src/tui/state/shell.rs`, replace:

```rust
            logs.scroll = u16::MAX;
```

with:

```rust
            logs.log.scroll_to_end();
```

In `src/tui/state/shell.rs`, replace:

```rust
    }

    #[test]
    fn construction_owns_main_view_focus_layout_search_and_logs() {
```

with:

```rust
    }

    fn first_log_row(state: &ShellState) -> Option<usize> {
        state.logs_view().map(|logs| logs.log.scroll_offset().row)
    }

    #[test]
    fn construction_owns_main_view_focus_layout_search_and_logs() {
```

In `src/tui/state/shell.rs`, replace:

```rust
        state.show_logs(LogsView {
            kind: LogKind::Brain,
            text: "one\ntwo".to_owned(),
            scroll: 0,
        });
        state.scroll_logs(1);
```

with:

```rust
        state.show_logs(LogsView::from_text(LogKind::Brain, "one\ntwo\nthree"));
        let theme = avandar_tui_kit::widgets::Theme::from_background(None, false);
        let logs = state.logs_view_mut().expect("a log was shown");
        logs.log.lay_out(ratatui::layout::Size::new(20, 1), &theme);
        state.scroll_logs(-1);
```

In `src/tui/state/shell.rs`, replace:

```rust
        assert_eq!(state.logs_view().map(|logs| logs.scroll), Some(1));
```

with:

```rust
        assert_eq!(first_log_row(&state), Some(1));
```

In `src/tui/app_brain/tests/panel_geometry.rs`, replace:

```rust
use crate::tui::logs_view::LogKind;
```

with:

```rust
use crate::tui::logs_view::{LogKind, LogsView};
```

In `src/tui/app_brain/tests/panel_geometry.rs`, replace:

```rust
use crate::tui::state::BrainDirView;
```

with:

```rust
use crate::tui::state::BrainDirView;

/// The first row of the log that is in view.
fn first_log_row(app: &App) -> usize {
    app.shell.logs_view().expect("logs").log.scroll_offset().row
}
```

In `src/tui/app_brain/tests/panel_geometry.rs`, replace:

```rust
    app.shell.show_logs(crate::tui::logs_view::LogsView {
        kind: LogKind::Brain,
        text: lines,
        scroll: u16::MAX,
    });
    assert_eq!(app.shell.main_view(), MainView::Logs);
    terminal.draw(|f| draw(f, &mut app)).expect("draw logs");
    let scroll_at_bottom = app.shell.logs_view().expect("logs").scroll;
```

with:

```rust
    app.shell
        .show_logs(LogsView::from_text(LogKind::Brain, &lines));
    assert_eq!(app.shell.main_view(), MainView::Logs);
    terminal.draw(|f| draw(f, &mut app)).expect("draw logs");
    let scroll_at_bottom = first_log_row(&app);
```

In `src/tui/app_brain/tests/panel_geometry.rs`, replace:

```rust
        app.shell.logs_view().expect("logs").scroll < scroll_at_bottom,
        "wheel over Logs must scroll Logs"
    );
    let after_wheel = app.shell.logs_view().expect("logs").scroll;
    app.scroll_focused_half_page(true);
    assert!(
        app.shell.logs_view().expect("logs").scroll < after_wheel,
```

with:

```rust
        first_log_row(&app) < scroll_at_bottom,
        "wheel over Logs must scroll Logs"
    );
    let after_wheel = first_log_row(&app);
    app.scroll_focused_half_page(true);
    assert!(
        first_log_row(&app) < after_wheel,
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
    let logs = LogsView::load(LogKind::Receiver, Some(&path));
    assert!(
        logs.text.contains("receiver request handled"),
        "{}",
        logs.text
    );
    assert!(!logs.text.contains("unrelated noisy line"), "{}", logs.text);
    // Bounded tail: far below the 50,000-line source.
    assert!(
        logs.text.lines().count() <= 2_005,
        "{}",
        logs.text.lines().count()
    );
```

with:

```rust
    let mut logs = LogsView::load(LogKind::Receiver, Some(&path));
    let screen = screen_text(100, 10, |frame| {
        draw_logs(frame, &create_dark_theme(), Some(&mut logs), frame.area());
    });
    assert!(screen.contains("receiver request handled"), "{screen}");
    assert!(!screen.contains("unrelated noisy line"), "{screen}");
    // Bounded tail: far below the 50,000-line source.
    assert!(logs.log.num_lines() <= 2_005, "{}", logs.log.num_lines());
```

- [ ] **Step 5: Run the tests**

Run: `cargo test --profile fast-test --lib --test log_export -- log panel_geometry state::shell`

Expected: PASS.

- [ ] **Step 6: Update the docs**

In `docs/architecture.md`, replace:

```markdown
(`format_error_chain`) and the central `redact_argv`. `export` owns the
bounded 2,000-line / 256 KiB recent-log exporter, and `receiver_lifecycle`
```

with:

```markdown
(`format_error_chain`) and the central `redact_argv`. `export` reads the
newest 2,000 lines / 256 KiB of a log with the toolkit's `LogTail` and puts
brain's header above them, and `receiver_lifecycle`
```

In `docs/architecture.md`, replace:

```markdown
feedback from complete per-run diagnostics. `tui/logs_view` clamps scrolling to
the wrapped content's last page, including on initial opening and resizing.
```

with:

```markdown
feedback from complete per-run diagnostics. `tui/logs_view` holds the title and
the text; the toolkit's `LogState` wraps it, scrolls it, and stays at the newest
line until the reader steps up. The sync-log modal uses the same state, and
`App::tick_sync_log` gives it new text: drawing reads no file.
```

- [ ] **Step 7: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add Cargo.toml Cargo.lock src docs tests
git commit -m "refactor: read and scroll logs with the toolkit (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 3: Say honestly how a copy went

**Files:** Rewrite `src/clipboard.rs`. Create `src/clipboard/tests.rs`. Delete
`tests/clipboard.rs`. Change `src/open_target.rs`, `src/command/logs/mod.rs`,
`src/command/logs/path.rs`, `src/command/logs/interactive/mod.rs`,
`src/tui/app_actions/logs.rs`, `src/tui/app_actions/entry_commands.rs`,
`src/tui/modal_state.rs`, `src/tui/draw_modals/log_path.rs`,
`src/tui/share/{mod,form,link,tests}.rs`, `src/tui/tests/log_modals.rs`,
`src/tui/app_brain/tests/short_lists.rs`, `tests/log_export_process.rs` and six
docs.

- [ ] **Step 1: Write the failing test**

It runs the program with a `tmux` that answers with tmux's own defaults. The
other changes are about a tool that fails: its exit code is in the message and in
the verbose log, and what it wrote to its standard error is in neither.

In `tests/log_export_process.rs`, replace:

```rust
        .env("NO_COLOR", "1")
```

with:

```rust
        .env("NO_COLOR", "1")
        // Nothing may be copied through the terminal these tests run in.
        .env("TERM", "dumb")
        .env("DISPLAY", ":0")
```

In `tests/log_export_process.rs`, replace:

```rust
    executable(
        &bin.join("pbcopy"),
        "#!/bin/sh\n/bin/cat > \"$EXPORT_COPY\"\necho native-clipboard-output\necho native-clipboard-diagnostic >&2\nif [ \"$EXPORT_EXIT\" = 7 ]; then exit 7; fi\nexit 0\n",
    );
```

with:

```rust
    for tool in ["pbcopy", "xclip", "xsel"] {
        executable(
            &bin.join(tool),
            "#!/bin/sh\n/bin/cat > \"$EXPORT_COPY\"\necho native-clipboard-output\necho native-clipboard-diagnostic >&2\nif [ \"$EXPORT_EXIT\" = 7 ]; then exit 7; fi\nexit 0\n",
        );
    }
```

In `tests/log_export_process.rs`, replace:

```rust
    assert!(error.contains("Could not export"), "{error}");
```

with:

```rust
    assert!(error.contains("Could not export"), "{error}");
    assert!(error.contains("ended with exit code 7"), "{error}");
```

In `tests/log_export_process.rs`, replace:

```rust
    assert!(String::from_utf8_lossy(&output.stdout).contains("native-clipboard-diagnostic"));
```

with:

```rust
    let verbose = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let tool = if cfg!(target_os = "macos") {
        "pbcopy"
    } else {
        "xclip"
    };
    let reason = format!("{tool} ended with exit code 7");
    assert!(verbose.contains(&reason), "{verbose}");
    assert!(
        !verbose.contains("native-clipboard-diagnostic"),
        "{verbose}"
    );
}

#[test]
fn a_copy_tmux_drops_is_refused_with_the_setting_that_allows_it() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let bin = home.join("bin");
    std::fs::create_dir(&bin).unwrap();
    // tmux's defaults, and no client in control mode.
    executable(
        &bin.join("tmux"),
        "#!/bin/sh\necho 'off|external'\necho 0\n",
    );
    let log = home.join("run.log");
    std::fs::write(&log, "one line\n").unwrap();

    let output = command(home, &bin)
        .env("TMUX", "/tmp/tmux/default,1,0")
        .env("TERM", "tmux-256color")
        .args(["logs", "open"])
        .arg(&log)
        .arg("--copy")
        .output()
        .unwrap();

    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("tmux blocked the copy"), "{error}");
    assert!(error.contains("set-clipboard on"), "{error}");
```

- [ ] **Step 2: Run it**

Run: `cargo test --profile fast-test --test log_export_process`

Expected: FAIL. `a_copy_tmux_drops_is_refused_with_the_setting_that_allows_it`
fails at its first assertion or at its message: brain asked `tmux show-options`,
took `external` for a yes, and said the copy was done. The other changed test
fails too, because the reason has other words.

- [ ] **Step 3: Copy with the toolkit**

Replace all of `src/clipboard.rs` with:

```rust
//! Copying to the clipboard, and saying honestly how it went.
//!
//! The toolkit finds the way and does the copy: a tool of the system locally,
//! OSC 52 over SSH. Inside tmux brain uses OSC 52 alone, because whoever is
//! attached may sit at another machine. Where tmux is known to drop a copy
//! nothing is sent. This module holds that choice and brain's words.

use std::io::{self, Write};
use std::path::Path;
use std::time::Duration;

use anyhow::{Context as _, Result, anyhow};
use avandar_tui_kit::term::clipboard::{
    ClipboardError, ClipboardPreference, ClipboardRoute, ClipboardSettings, NoRouteReason,
    RouteFailure, RouteFailureKind, TmuxClipboard, choose_clipboard_routes, copy_to_clipboard,
    probe_tmux_clipboard,
};
use avandar_tui_kit::term::environment::TerminalEnvironment;
use avandar_tui_kit::term::screen::{ScreenChoice, TerminalOutput};

/// How long tmux may take to say what it does with a copy.
const TMUX_ANSWER_TIMEOUT: Duration = Duration::from_secs(1);

/// A copy that went out, as far as brain can know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyReport {
    /// This tool took the text.
    Confirmed { tool: &'static str },
    /// The terminal was asked. Whether it did it cannot be known.
    Sent,
}

impl CopyReport {
    /// One line for a person about the copy of `what`.
    #[must_use]
    pub fn describe(self, what: &str) -> String {
        match self {
            Self::Confirmed { tool } => format!("✓ Copied {what} via {tool}"),
            Self::Sent => format!("Sent {what} to the terminal, not confirmed"),
        }
    }
}

/// Copies a path.
pub fn copy_path(path: &Path) -> Result<CopyReport> {
    copy_text(path.to_str().context("the path is not UTF-8 text")?)
}

/// Copies a text.
pub fn copy_text(text: &str) -> Result<CopyReport> {
    let environment = TerminalEnvironment::detect();
    let tmux = environment
        .is_tmux
        .then(|| probe_tmux_clipboard(TMUX_ANSWER_TIMEOUT))
        .flatten();
    copy_text_in(
        &environment,
        tmux,
        text,
        &mut ControllingTerminal::default(),
    )
}

/// The same with an environment, tmux's answer and a terminal.
fn copy_text_in(
    environment: &TerminalEnvironment,
    tmux: Option<TmuxClipboard>,
    text: &str,
    terminal: &mut impl Write,
) -> Result<CopyReport> {
    let settings = ClipboardSettings::default();
    choose_clipboard_routes(environment, tmux, ClipboardPreference::TmuxRoute)
        .and_then(|routes| copy_to_clipboard(text, &routes, terminal, &settings))
        .map(|report| to_copy_report(report.route))
        .map_err(explain)
}

const fn to_copy_report(route: ClipboardRoute) -> CopyReport {
    let tool = match route {
        ClipboardRoute::Pbcopy => "pbcopy",
        ClipboardRoute::WlCopy => "wl-copy",
        ClipboardRoute::Xclip => "xclip",
        ClipboardRoute::Xsel => "xsel",
        // Only the terminal is left on the systems brain runs on.
        _ => return CopyReport::Sent,
    };
    CopyReport::Confirmed { tool }
}

/// What went wrong, with what a person can do about it.
fn explain(error: ClipboardError) -> anyhow::Error {
    match error {
        ClipboardError::NoRoute {
            reason: NoRouteReason::BlockedByTmux,
        } => anyhow!("tmux blocked the copy; `set -g set-clipboard on` in tmux.conf allows it"),
        ClipboardError::AllRoutesFailed { failures } if !failures.is_empty() => {
            let failures: Vec<String> = failures.iter().map(describe_failure).collect();
            anyhow!(failures.join(", "))
        }
        _ => error.into(),
    }
}

fn describe_failure(failure: &RouteFailure) -> String {
    match &failure.kind {
        RouteFailureKind::TooLarge { bytes, limit } => format!(
            "the text has {bytes} bytes and a terminal takes {limit}; \
             copy the log path instead or open the log as a text file"
        ),
        RouteFailureKind::Failed { source } => format!("{failure}: {source}"),
        _ => failure.to_string(),
    }
}

/// The controlling terminal, opened by the first write: a copy through a tool
/// needs none.
#[derive(Default)]
struct ControllingTerminal(Option<TerminalOutput>);

impl ControllingTerminal {
    fn output(&mut self) -> io::Result<&mut TerminalOutput> {
        if self.0.is_none() {
            let output = TerminalOutput::open(ScreenChoice::ControllingTerminal);
            self.0 = Some(output.map_err(io::Error::other)?);
        }
        self.0
            .as_mut()
            .ok_or_else(|| io::Error::other("the terminal is closed"))
    }
}

impl Write for ControllingTerminal {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.output()?.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.output()?.flush()
    }
}

#[cfg(test)]
mod tests;
```


Create `src/clipboard/tests.rs`:

```rust
use std::ffi::OsString;

use avandar_tui_kit::term::environment::HostSystem;

use super::*;

fn environment(variables: &[(&str, &str)]) -> TerminalEnvironment {
    TerminalEnvironment::from_lookup(|name| {
        let found = variables.iter().find(|(variable, _)| *variable == name);
        found.map(|(_, value)| OsString::from(value))
    })
}

fn inside_tmux() -> TerminalEnvironment {
    environment(&[("TMUX", "/tmp/tmux/default,1,0"), ("TERM", "tmux-256color")])
}

#[test]
fn a_copy_tmux_drops_is_refused_and_names_the_setting() {
    let mut terminal = Vec::new();
    let error = copy_text_in(
        &inside_tmux(),
        Some(TmuxClipboard::new()),
        "notes",
        &mut terminal,
    )
    .unwrap_err();

    let message = error.to_string();
    assert!(message.contains("tmux blocked the copy"), "{message}");
    assert!(message.contains("set-clipboard on"), "{message}");
    assert!(terminal.is_empty(), "nothing may be sent: {terminal:?}");
}

#[test]
fn a_dumb_terminal_with_no_tool_to_use_is_refused_and_sent_nothing() {
    let mut without_display = environment(&[("TERM", "dumb")]);
    without_display.host = HostSystem::Linux;
    let over_ssh = environment(&[
        ("TERM", "dumb"),
        ("SSH_TTY", "/dev/pts/3"),
        ("DISPLAY", ":10"),
    ]);
    for environment in [without_display, over_ssh] {
        let mut terminal = Vec::new();
        let error = copy_text_in(&environment, None, "notes", &mut terminal).unwrap_err();

        assert_eq!(error.to_string(), "This terminal cannot set the clipboard");
        assert!(terminal.is_empty(), "nothing may be sent: {terminal:?}");
    }
}

#[test]
fn inside_tmux_the_terminal_is_asked_and_no_tool_of_this_machine() {
    let answers = [
        None,
        Some(TmuxClipboard::new().with_set_clipboard_on(true)),
        Some(TmuxClipboard::new().with_passthrough_allowed(true)),
        Some(TmuxClipboard::new().with_control_client(true)),
    ];
    for tmux in answers {
        let mut terminal = Vec::new();
        let report = copy_text_in(&inside_tmux(), tmux, "notes", &mut terminal).unwrap();

        assert_eq!(report, CopyReport::Sent, "{tmux:?}");
        let sent = String::from_utf8(terminal).unwrap();
        assert!(sent.contains("]52;c;bm90ZXM="), "{tmux:?}: {sent:?}");
    }
}

#[test]
fn a_text_too_long_for_a_terminal_is_refused_with_another_way() {
    let mut terminal = Vec::new();
    let ssh = environment(&[("SSH_TTY", "/dev/pts/3")]);
    let error = copy_text_in(&ssh, None, &"x".repeat(74_001), &mut terminal).unwrap_err();

    assert_eq!(
        error.to_string(),
        "the text has 74001 bytes and a terminal takes 74000; \
         copy the log path instead or open the log as a text file"
    );
    assert!(terminal.is_empty());
}

#[test]
fn a_report_says_whether_the_copy_is_known_to_have_arrived() {
    let confirmed = CopyReport::Confirmed { tool: "pbcopy" };
    assert_eq!(confirmed.describe("a.log"), "✓ Copied a.log via pbcopy");
    assert_eq!(
        CopyReport::Sent.describe("a.log"),
        "Sent a.log to the terminal, not confirmed"
    );
}

#[test]
fn a_path_that_is_not_text_is_refused() {
    use std::os::unix::ffi::OsStrExt as _;

    let path = Path::new(std::ffi::OsStr::from_bytes(b"/tmp/\xff.log"));
    let error = copy_path(path).unwrap_err();
    assert_eq!(error.to_string(), "the path is not UTF-8 text");
}
```

Delete `tests/clipboard.rs`.

In `src/open_target.rs`, delete:

```rust
}

/// Copy an absolute path to the clipboard without shell interpolation.
///
/// Delegates to the smart clipboard: native tools locally, OSC 52 over
/// SSH and tmux.
pub fn copy_to_clipboard(path: &Path) -> Result<()> {
    crate::clipboard::copy_path(path).map(|_| ())
}

/// Copy text without treating it as a path or interpolating a shell command.
pub fn copy_text_to_clipboard(text: &str) -> Result<()> {
    crate::clipboard::copy_text(text).map(|_| ())
```

- [ ] **Step 4: Tell every caller's reader how it went**

In `src/command/logs/mod.rs`, replace:

```rust
use crate::cli::LogsArgs;
```

with:

```rust
use crate::cli::LogsArgs;
use crate::clipboard::CopyReport;
```

In `src/command/logs/mod.rs`, replace:

```rust
        crate::logging::export::recent_logs(path)
            .and_then(|text| crate::open_target::copy_text_to_clipboard(&text))
    } else {
        crate::open_target::open_text_file(path)
    };
    if let Err(error) = result {
        crate::logging::log(format!("log export failed: {error:#}"));
        anyhow::bail!(
            "{}\n  {}",
            theme.error("❌ Could not export the brain log."),
            theme.warning(
                "⚠️ Check the file path and text editor or clipboard availability, then retry."
            )
        );
    }
    eprintln!(
        "{}",
        theme.success(if copy {
            "✓ Recent brain logs copied to clipboard"
        } else {
            "✓ Opened brain log file"
        })
    );
    Ok(())
```

with:

```rust
        copy_recent_logs(path)
    } else {
        crate::open_target::open_text_file(path).map(|()| "✓ Opened brain log file".to_owned())
    };
    match result {
        Ok(message) => {
            eprintln!("{}", theme.success(&message));
            Ok(())
        }
        Err(error) => {
            crate::logging::log(format!("log export failed: {error:#}"));
            Err(themed_error(
                theme,
                &format!("❌ Could not export the brain log: {error}."),
                "⚠️ Check the file path and text editor or clipboard availability, then retry.",
            ))
        }
    }
}

fn copy_recent_logs(path: &Path) -> Result<String> {
    let text = crate::logging::export::recent_logs(path)?;
    Ok(match crate::clipboard::copy_text(&text)? {
        CopyReport::Confirmed { .. } => "✓ Recent brain logs copied to clipboard".to_owned(),
        CopyReport::Sent => CopyReport::Sent.describe("recent brain logs"),
    })
```

In `src/command/logs/path.rs`, replace:

```rust
            eprintln!(
                "{}",
                theme.success(&format!(
                    "✓ Copied {} via {}",
                    primary.display(),
                    report.detail
                ))
            );
```

with:

```rust
            let shown = primary.display().to_string();
            eprintln!("{}", theme.success(&report.describe(&shown)));
```

In `src/command/logs/interactive/mod.rs`, replace:

```rust
                    Ok(report) => {
                        format!("✓ Copied {} via {}", path.display(), report.detail)
                    }
```

with:

```rust
                    Ok(report) => report.describe(&path.display().to_string()),
```

In `src/tui/app_actions/logs.rs`, replace:

```rust

use crate::logging::{ProcessRole, SessionLogFile};
```

with:

```rust

use crate::clipboard::CopyReport;
use crate::logging::{ProcessRole, SessionLogFile};
```

In `src/tui/app_actions/logs.rs`, replace:

```rust
        let result: Result<()> = (|| {
```

with:

```rust
        let result: Result<String> = (|| {
```

In `src/tui/app_actions/logs.rs`, replace:

```rust
                crate::open_target::copy_text_to_clipboard(&text)
            } else {
                crate::logging::log("open brain log as text file requested");
                crate::open_target::open_text_file(path)
```

with:

```rust
                Ok(match crate::clipboard::copy_text(&text)? {
                    CopyReport::Confirmed { .. } => {
                        "✓ Copied recent brain logs (up to 2,000 lines)".to_owned()
                    }
                    CopyReport::Sent => CopyReport::Sent.describe("recent brain logs"),
                })
            } else {
                crate::logging::log("open brain log as text file requested");
                crate::open_target::open_text_file(path)?;
                Ok("✓ Opened brain log file in a text editor".to_owned())
```

In `src/tui/app_actions/logs.rs`, replace:

```rust
            Ok(()) => self.status.set_flash(FlashKind::Info(if copy {
                "✓ Copied recent brain logs (up to 2,000 lines)".to_owned()
            } else {
                "✓ Opened brain log file in a text editor".to_owned()
            })),
```

with:

```rust
            Ok(message) => self.status.set_flash(FlashKind::Info(message)),
```

In `src/tui/app_actions/logs.rs`, replace:

```rust
                    "Could not copy logs. Check clipboard access; choose 'Show brain logs' for details.".to_owned()
```

with:

```rust
                    format!("Could not copy logs: {error}. Choose 'Show brain logs' for details.")
```

In `src/tui/app_actions/entry_commands.rs`, replace:

```rust

use crate::open_target;
```

with:

```rust

use crate::clipboard::{self, CopyReport};
use crate::open_target;
```

In `src/tui/app_actions/entry_commands.rs`, replace:

```rust
        let flash = match open_target::copy_to_clipboard(path) {
            Ok(()) => FlashKind::Info(format!("✓ copied {}", path.display())),
```

with:

```rust
        let shown = path.display().to_string();
        let flash = match clipboard::copy_path(path) {
            Ok(CopyReport::Confirmed { .. }) => FlashKind::Info(format!("✓ copied {shown}")),
            Ok(CopyReport::Sent) => FlashKind::Info(CopyReport::Sent.describe(&shown)),
```

In `src/tui/modal_state.rs`, replace:

```rust

use crate::logging::SessionLogFile;
```

with:

```rust

use crate::clipboard::CopyReport;
use crate::logging::SessionLogFile;
```

In `src/tui/modal_state.rs`, replace:

```rust
    Copied { detail: String },
```

with:

```rust
    Done(CopyReport),
```

In `src/tui/modal_state.rs`, replace:

```rust
            Ok(report) => Self::Copied {
                detail: report.detail,
            },
```

with:

```rust
            Ok(report) => Self::Done(report),
```

In `src/tui/modal_state.rs`, replace:

```rust
            Self::Copied { detail } => format!("Copied via {detail}"),
```

with:

```rust
            Self::Done(CopyReport::Confirmed { tool }) => format!("Copied via {tool}"),
            Self::Done(CopyReport::Sent) => "Sent to the terminal, not confirmed".to_owned(),
```

In `src/tui/draw_modals/log_path.rs`, replace:

```rust

use crate::logging::SessionLogFile;
```

with:

```rust

use crate::clipboard::CopyReport;
use crate::logging::SessionLogFile;
```

In `src/tui/draw_modals/log_path.rs`, replace:

```rust
        LogCopyStatus::Copied { .. } => Role::Success,
```

with:

```rust
        LogCopyStatus::Done(CopyReport::Confirmed { .. }) => Role::Success,
        LogCopyStatus::Done(CopyReport::Sent) => Role::Value,
```

In `src/tui/share/mod.rs`, replace:

```rust
                    copy: |url| crate::open_target::copy_to_clipboard(Path::new(url)),
```

with:

```rust
                    copy: crate::clipboard::copy_text,
```

In `src/tui/share/form.rs`, replace:

```rust
use super::worker::Worker;
```

with:

```rust
use super::worker::Worker;
use crate::clipboard::CopyReport;
```

In `src/tui/share/form.rs`, replace:

```rust
    pub(super) copy: fn(&str) -> Result<()>,
```

with:

```rust
    pub(super) copy: fn(&str) -> Result<CopyReport>,
```

In `src/tui/share/form.rs`, replace:

```rust
    pub(super) fn copy_link(&self, url: &str) -> Result<()> {
        (self.copy)(url).context("Could not copy download link")
```

with:

```rust
    pub(super) fn copy_link(&self, url: &str) -> Result<CopyReport> {
        (self.copy)(url).context("Could not copy the download link")
```

In `src/tui/share/link.rs`, replace:

```rust
use super::form::{ShareAnswer, ShareContext};
```

with:

```rust
use super::form::{ShareAnswer, ShareContext};
use crate::clipboard::CopyReport;
```

In `src/tui/share/link.rs`, replace:

```rust
    copy: Result<(), String>,
```

with:

```rust
    copy: Result<CopyReport, String>,
```

In `src/tui/share/link.rs`, replace:

```rust
fn copy(result: &ShareResult, context: &ShareContext) -> Result<(), String> {
```

with:

```rust
fn copy(result: &ShareResult, context: &ShareContext) -> Result<CopyReport, String> {
```

In `src/tui/share/link.rs`, replace:

```rust
            Ok(()) => "Download link copied to clipboard",
```

with:

```rust
            Ok(CopyReport::Confirmed { .. }) => "Download link copied to clipboard",
            Ok(CopyReport::Sent) => "Download link sent to the terminal, not confirmed",
```

In `src/tui/share/tests.rs`, replace:

```rust
use super::{ShareState, handle_paste};
```

with:

```rust
use super::{ShareState, handle_paste};
use crate::clipboard::CopyReport;
```

In `src/tui/share/tests.rs`, replace:

```rust
type Copy = fn(&str) -> Result<()>;
```

with:

```rust
type Copy = fn(&str) -> Result<CopyReport>;
```

In `src/tui/share/tests.rs`, replace:

```rust
    Ok(())
};
```

with:

```rust
    Ok(CopyReport::Confirmed { tool: "pbcopy" })
};
const SEND: Copy = |_| Ok(CopyReport::Sent);
```

In `src/tui/share/tests.rs`, replace:

```rust
#[test]
fn a_copy_that_fails_leaves_the_link_on_the_screen() {
```

with:

```rust
#[test]
fn a_link_that_was_only_sent_is_not_called_copied() {
    let mut sharing = Sharing::new(FINISH, SEND);
    sharing.share("");

    let screen = sharing.screen();
    assert!(
        screen.contains("sent to the terminal, not confirmed"),
        "{screen}"
    );
    assert!(!screen.contains("copied"), "{screen}");
}

#[test]
fn a_copy_that_fails_leaves_the_link_on_the_screen() {
```

In `src/tui/tests/log_modals.rs`, replace:

```rust

use crate::logging::index::LogFileEntry;
```

with:

```rust

use crate::clipboard::CopyReport;
use crate::logging::index::LogFileEntry;
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
        ],
        LogCopyStatus::Copied {
            detail: "pbcopy".to_owned(),
        },
```

with:

```rust
        ],
        LogCopyStatus::Done(CopyReport::Confirmed { tool: "pbcopy" }),
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
        vec![session_file(path, ProcessRole::Tui, true)],
        LogCopyStatus::Copied {
            detail: "pbcopy".to_owned(),
        },
```

with:

```rust
        vec![session_file(path, ProcessRole::Tui, true)],
        LogCopyStatus::Done(CopyReport::Confirmed { tool: "pbcopy" }),
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
            reason: "pbcopy is not available".to_owned(),
        },
    );
    let screen = screen_text(140, 16, |frame| {
        draw_log_path(frame, &create_dark_theme(), &mut failed, frame.area());
    });
    assert!(screen.contains("Could not copy"), "{screen}");
    assert!(screen.contains("pbcopy is not available"), "{screen}");
```

with:

```rust
            reason: "tmux blocked the copy; `set -g set-clipboard on` allows it".to_owned(),
        },
    );
    for width in [140, 50] {
        let screen = screen_text(width, 16, |frame| {
            draw_log_path(frame, &create_dark_theme(), &mut failed, frame.area());
        });
        for expected in [
            "Could not copy",
            "tmux blocked the copy",
            "set-clipboard on",
        ] {
            assert!(screen.contains(expected), "{screen}");
        }
    }
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
        LogCopyStatus::Copied {
            detail: "OSC 52".to_owned(),
        },
```

with:

```rust
        LogCopyStatus::Done(CopyReport::Sent),
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
    });
    assert!(screen.contains("[current]"), "{screen}");
```

with:

```rust
    });
    assert!(
        screen.contains("Sent to the terminal, not confirmed"),
        "{screen}"
    );
    assert!(screen.contains("[current]"), "{screen}");
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
        vec![session_file(&path, ProcessRole::Tui, true)],
        LogCopyStatus::Copied {
            detail: "pbcopy".to_owned(),
        },
```

with:

```rust
        vec![session_file(&path, ProcessRole::Tui, true)],
        LogCopyStatus::Done(CopyReport::Confirmed { tool: "pbcopy" }),
```

In `src/tui/app_brain/tests/short_lists.rs`, replace:

```rust
use super::*;
```

with:

```rust
use super::*;
use crate::clipboard::CopyReport;
```

In `src/tui/app_brain/tests/short_lists.rs`, replace:

```rust
    let status = LogCopyStatus::Copied {
        detail: "a test".to_owned(),
    };
```

with:

```rust
    let status = LogCopyStatus::Done(CopyReport::Confirmed { tool: "a test" });
```

- [ ] **Step 5: Run the tests**

Run: `cargo test --profile fast-test --lib --test log_export_process -- clipboard log share short_lists`

Expected: PASS.

- [ ] **Step 6: Update the docs**

In `docs/architecture.md`, replace:

```markdown
`src/clipboard.rs` owns the environment-aware clipboard used by log export,
log-path copy, and file-path copy. A pure classifier
(`select_clipboard_backend`) reads `ClipboardEnv` (`SSH_CONNECTION`,
`SSH_TTY`, `TMUX`, `TERM`, `WAYLAND_DISPLAY`, `DISPLAY`, OS) plus probed
tmux options (`allow-passthrough`, `set-clipboard`) and picks `pbcopy` on
local macOS, `wl-copy` / `xclip` / `xsel` on local Linux, or OSC 52 over
`/dev/tty` for SSH and tmux sessions (direct, tmux DCS passthrough, or tmux
clipboard, with an honest unavailable result when tmux disables both or
`TERM` is `dumb`). OSC 52 payloads are capped at 74,000 raw bytes; an
oversized recent-logs excerpt over SSH or tmux fails honestly and points at
`Copy current log path` or `Open brain logs as text file` instead.
`open_target` keeps compatible `copy_to_clipboard` and
`copy_text_to_clipboard` wrappers that delegate to this module.
```

with:

```markdown
`src/clipboard.rs` is brain's side of the toolkit's clipboard, used by every
copy: log text, paths and share links. The toolkit reads the environment, asks
tmux what it does with a copy, chooses the way and does the copy. brain chooses
`ClipboardPreference::TmuxRoute` (inside tmux the terminal is asked and no local
tool runs), opens `/dev/tty` only when a sequence has to be written, and words
the result: `CopyReport::Confirmed` when a tool took the text, `CopyReport::Sent`
when a terminal was asked and nothing more can be known. A copy that tmux is
known to drop is refused with the setting that allows it. See
[integrations.md](integrations.md) for the table.
```

In `docs/architecture.md`, replace:

```markdown
M5.8; see integrations.md). The
thin `copy_to_clipboard` and `copy_text_to_clipboard` wrappers delegate to
`crate::clipboard` without shell interpolation: `pbcopy` locally on macOS,
`wl-copy` / `xclip` / `xsel` on local Linux, and OSC 52 over `/dev/tty` for
SSH and tmux sessions (see "`logging/` and `clipboard.rs`").
```

with:

```markdown
M5.8; see integrations.md).
```

In `docs/decisions.md`, replace:

```markdown
Copies use `pbcopy` locally on macOS and `wl-copy` / `xclip` / `xsel`
locally on Linux, and OSC 52 over `/dev/tty` in SSH sessions
(`SSH_CONNECTION` or `SSH_TTY`) and inside tmux (`TMUX`). Inside tmux the
choice probes `allow-passthrough` and `set-clipboard`: passthrough `on` or
`all` uses the tmux DCS passthrough sequence, `set-clipboard` `on` or
`external` uses the tmux clipboard, both explicitly `off` (or `TERM=dumb`,
or no `/dev/tty`) copies nothing and says why, and an unprobeable tmux
attempts passthrough while saying options could not be verified. Always
```

with:

```markdown
Copies go through the toolkit's clipboard: a tool of the system locally, and
OSC 52 over `/dev/tty` in SSH sessions (`SSH_CONNECTION` or `SSH_TTY`) and
inside tmux (`TMUX`). Inside tmux brain keeps to OSC 52 although a local tool
may exist, because whoever is attached may sit at another machine. A copy that
tmux is known to drop is not sent: brain says so and names the setting that
allows it, and changes no setting. `set-clipboard external` counts as a drop,
because tmux then ignores what a program inside it sends; brain used to report
such a copy as done. A tmux that gives no answer, or that has a client in
control mode, is not a block. Any other OSC 52 copy is reported as sent and not
confirmed, because no terminal answers it. Always
```

In `docs/features.md`, replace:

```markdown
path of the highlighted file in the footer. Path copies from both modals use
the environment-aware clipboard: `pbcopy` locally on macOS, native tools on
local Linux, and OSC 52 over SSH and inside tmux, with an honest failure
message when no clipboard is available instead of a silent success.
```

with:

```markdown
path of the highlighted file in the footer. Both modals say how a copy went:
which tool took the path, that the terminal was asked and nothing confirms it
(over SSH and inside tmux), or why nothing was copied. Where tmux would drop a
copy, the message names the tmux setting that allows it.
```

In `docs/features.md`, replace:

```markdown
`pbcopy` locally on macOS (native tools on local Linux) and OSC 52 over SSH
and inside tmux, and report honestly when copying is unavailable or an
excerpt is too large for OSC 52.
```

with:

```markdown
`pbcopy` locally on macOS (native tools on local Linux) and ask the terminal
over SSH and inside tmux, where at most 74,000 bytes fit. brain says when a copy
was not possible, and when nothing can confirm it.
```

In `docs/features.md`, replace:

```markdown
TUI. Success shows the exact expiry and copies the URL to the macOS clipboard;
```

with:

```markdown
TUI. Success shows the exact expiry and copies the URL to the clipboard;
```

In `docs/integrations.md`, replace:

```markdown
recent excerpt through the environment-aware clipboard (`pbcopy` locally on
macOS, `wl-copy` / `xclip` / `xsel` on local Linux, and OSC 52 over SSH or
inside tmux; see the clipboard handoff below) and checks the outcome
honestly. `install.sh` writes an owner-only installer log
```

with:

```markdown
recent excerpt to the clipboard (see the clipboard handoff below) and says
how it went. `install.sh` writes an owner-only installer log
```

In `docs/integrations.md`, replace:

```markdown
excerpt, `brain logs path --copy`, and the `Copy current log path` and
`Search brain logs` modals) goes through `src/clipboard.rs`;
`open_target::copy_to_clipboard` and `copy_text_to_clipboard` are compatible
wrappers that delegate to it without shell interpolation. The backend is
chosen by a pure classifier over the ambient environment:

| Environment | Backend |
| --- | --- |
| Local macOS (no `SSH_CONNECTION` or `SSH_TTY`, no `TMUX`) | `pbcopy` over stdin, exit status checked |
| Local Linux with `WAYLAND_DISPLAY` | `wl-copy` (with `xclip` / `xsel` fallbacks where configured) |
| Local Linux with `DISPLAY` | `xclip` (with `xsel` fallback) |
| SSH session (`SSH_CONNECTION` or `SSH_TTY` set), no tmux | OSC 52 direct (`ESC ] 52 ; c ; <base64> BEL`) written to `/dev/tty` |
| Inside tmux (`TMUX` set) with `allow-passthrough` `on` or `all` | OSC 52 wrapped in a tmux DCS passthrough sequence written to `/dev/tty` |
| Inside tmux with `set-clipboard` `on` or `external` | OSC 52 direct through the tmux clipboard, written to `/dev/tty` |
| Inside tmux with both options explicitly `off`, or `TERM=dumb` over SSH or tmux, or no `/dev/tty` | No copy: the caller reports the reason honestly (including which tmux option to enable) instead of claiming success |
| Inside tmux when options cannot be probed | Attempts DCS passthrough and reports that tmux options could not be verified |

The tmux probe reads `allow-passthrough` and `set-clipboard` with a bounded
`tmux show-options` call before choosing. OSC 52 payloads are limited to
74,000 raw bytes (about 98.7 KiB base64). Log paths always fit; a 256 KiB
recent-logs excerpt over SSH or tmux that exceeds the limit fails with a
message pointing at **Copy current log path** or **Open brain logs as text
file** instead of truncating silently. Results carry the backend label
(`pbcopy`, `OSC 52`, `OSC 52 (tmux passthrough)`, `OSC 52 (tmux clipboard)`)
so the TUI, the modals, and `brain logs path --copy` can state exactly what
happened.
```

with:

```markdown
excerpt, a share link, `brain logs path --copy`, and the `Copy current log
path` and `Search brain logs` modals) goes through `src/clipboard.rs`, which
gives the text to the toolkit. The toolkit chooses the way:

| Environment | What happens |
| --- | --- |
| Local macOS, outside tmux | `pbcopy`, its exit status checked. If it fails, the terminal is asked with OSC 52. |
| Local Linux with `WAYLAND_DISPLAY` or `DISPLAY`, outside tmux | `wl-copy`, then `xclip`, then `xsel`, then OSC 52 |
| SSH session (`SSH_CONNECTION` or `SSH_TTY` set) | OSC 52, written to `/dev/tty` |
| Inside tmux | OSC 52 in the form tmux lets through: its own `set-clipboard on`, `allow-passthrough on` or `all`, or both. No local tool runs, because whoever is attached may sit at another machine. |
| Inside tmux when neither option allows it, `set-clipboard external` included | Nothing is sent. The message says that tmux blocked the copy and that `set -g set-clipboard on` allows it. brain changes no setting. |
| Inside tmux when tmux gives no answer within a second, or a client is in control mode | OSC 52: neither is a block |
| `TERM=dumb`, or no `/dev/tty`, where no local tool can be used | Nothing is sent, and the message says why. With a tool the terminal is not needed. |

A copy is confirmed only when a tool took the text: `✓ Copied path via pbcopy`.
A terminal never answers OSC 52, so such a copy is reported as sent and not
confirmed: `Sent path to the terminal, not confirmed`. OSC 52 takes at most
74,000 bytes. A recent-logs excerpt that is longer fails with a message that
points at **Copy current log path** or **Open brain logs as text file**, and
nothing is cut. When a tool fails, the message and the verbose log name it and its
exit code. What it wrote to its standard error is left out, because it can hold
the text that was copied.
```

In `docs/keybindings.md`, replace:

```markdown
path right away, showing the honest clipboard result. Its keys are:
```

with:

```markdown
path right away. Its status line says which tool took it, that the terminal was
asked and nothing confirms it, or why nothing was copied. Its keys are:
```

In `docs/testing.md`, replace:

```markdown
| `tests/clipboard.rs` | Pure clipboard classifier (`select_clipboard_backend`) across local macOS, `SSH_CONNECTION`, `SSH_TTY`, tmux with `allow-passthrough=on`/`all`, `set-clipboard=on`/`external`, both `off`, probe-unavailable, and `TERM=dumb`; exact OSC 52 direct and tmux DCS passthrough bytes; 74,000-byte OSC 52 limit and honest failure reporting. |
| `tests/log_cli.rs` | `brain logs` CLI parity through the compiled binary: `path` over PID-verified `active-logs.json` / `server/active-log.json` / `sync-v2/active-log.json` with finished-log fallback, `--all`, `--role`, `--copy`, `--json`; `list` (alias `ls`) and `search` filtering by date/time/role/workspace/filename with `--days`, `--limit`, `--json`, clean stdout, and exit 1 on no matches; side-effect-free `--help` for every form. |
| `tests/log_export.rs` | Bounded recent-log export (`logging::export::recent_logs`): newest 2,000 lines / 256 KiB with version, source path, and omission notice, chronological order, and large-line bounding. |
| `tests/log_export_process.rs` | `brain logs [FILE] [--copy]` and `brain logs open` through the compiled binary with isolated `HOME` and fake opener/clipboard tools: backwards-compatible open and copy behavior, local `pbcopy` contract, and error reporting without a ready workspace. |
```

with:

```markdown
| `tests/log_cli.rs` | `brain logs` CLI parity through the compiled binary: `path` over PID-verified `active-logs.json` / `server/active-log.json` / `sync-v2/active-log.json` with finished-log fallback, `--all`, `--role`, `--copy`, `--json`; `list` (alias `ls`) and `search` filtering by date/time/role/workspace/filename with `--days`, `--limit`, `--json`, clean stdout, and exit 1 on no matches; side-effect-free `--help` for every form. |
| `tests/log_export.rs` | Bounded recent-log export (`logging::export::recent_logs`): newest 2,000 lines / 256 KiB with version, source path, and omission notice, chronological order, and large-line bounding. |
| `tests/log_export_process.rs` | `brain logs [FILE] [--copy]` and `brain logs open` through the compiled binary with isolated `HOME` and fake opener/clipboard tools: backwards-compatible open and copy behavior, local `pbcopy` contract, the refusal of a copy that tmux drops, and error reporting without a ready workspace. |
```

- [ ] **Step 7: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add -A Cargo.toml Cargo.lock src docs tests
git commit -m "fix: refuse a copy that tmux drops, and claim no other (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 4: Links and openers

**Files:** Change `src/open_target.rs`, `src/tui/search_view.rs`,
`src/tui/shell.rs`, `src/tui/links.rs`, `src/tui/state/tasks/links.rs`,
`src/tui/tests/links.rs` and four docs.

- [ ] **Step 1: Write the failing test**

In `src/tui/state/tasks/links.rs`, replace:

```rust
    #[test]
    fn classification_distinguishes_each_palette_label_policy() {
```

with:

```rust
    #[test]
    fn only_a_whole_web_address_is_a_link() {
        let mut task = test_task("T4", "not_started");
        task.see_also = "https://a.example/plan".to_owned();
        task.notes = concat!(
            "Read `https://b.example/code` first, then http://c.example/old. ",
            "Install git+https://d.example/tool.git or ssh://e.example/tool. ",
            "Again https://a.example/plan."
        )
        .to_owned();

        let links = links_for(&task, LINEAR_BASE);

        let urls: Vec<&str> = links.iter().map(|link| link.url.as_str()).collect();
        assert_eq!(
            urls,
            [
                "https://a.example/plan",
                "https://b.example/code",
                "http://c.example/old"
            ]
        );
    }

    #[test]
    fn classification_distinguishes_each_palette_label_policy() {
```

- [ ] **Step 2: Run it**

Run: `cargo test --profile fast-test --lib -- links`

Expected: FAIL. `only_a_whole_web_address_is_a_link` finds
`` https://b.example/code` `` with its backtick, and the address inside
`git+https://`.

- [ ] **Step 3: Find links with the toolkit**

In `src/tui/links.rs`, replace:

```rust
//! Link effect types plus URL extraction. `TasksState` owns the selected-task
//! link policy; the App only executes its resulting open-or-choose plan.

use std::collections::HashSet;
use std::sync::OnceLock;

use regex::Regex;

/// One openable destination. `label` is what the picker shows; `url` is
/// what gets handed to `/usr/bin/open`.
```

with:

```rust
//! Link effect types. `TasksState` owns the selected-task link policy; the App
//! only executes its resulting open-or-choose plan.

/// One openable destination. `label` is what the picker shows; `url` is
/// what the system opens.
```

In `src/tui/links.rs`, delete:

```rust

fn url_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    // Greedy run of non-space, non-bracket chars after the scheme. Trailing
    // punctuation is trimmed separately so a URL at the end of a sentence
    // doesn't swallow the period.
    RE.get_or_init(|| Regex::new(r"https?://[^\s<>()\[\]{}|\\^]+").expect("static URL regex"))
}

/// Trailing characters that are almost always sentence punctuation rather
/// than part of the URL.
fn trim_url_tail(s: &str) -> &str {
    s.trim_end_matches(['.', ',', ';', ':', '!', '?', '"', '\'', '»', '…'])
}

/// Extract `http(s)` URLs from `text` in document order, de-duplicated
/// (first occurrence wins).
#[must_use]
pub(crate) fn extract_urls(text: &str) -> Vec<String> {
    let mut seen: HashSet<&str> = HashSet::new();
    let mut out: Vec<String> = Vec::new();
    for m in url_regex().find_iter(text) {
        let url = trim_url_tail(m.as_str());
        if url.is_empty() {
            continue;
        }
        if seen.insert(url) {
            out.push(url.to_owned());
        }
    }
    out
}
```

In `src/tui/state/tasks/links.rs`, replace:

```rust
use super::TasksState;
use crate::tasks::task::Task;
use crate::tui::links::{Link, LinkKind, extract_urls};
```

with:

```rust
use avandar_tui_kit::document::find_urls;

use super::TasksState;
use crate::tasks::task::Task;
use crate::tui::links::{Link, LinkKind};
```

In `src/tui/state/tasks/links.rs`, replace:

```rust
    let detail_urls = extract_urls(&task.see_also)
        .into_iter()
        .chain(extract_urls(&task.notes));
    for url in detail_urls {
```

with:

```rust
    for url in [&task.see_also, &task.notes]
        .into_iter()
        .flat_map(|text| find_urls(text))
    {
```

In `src/tui/state/tasks/links.rs`, replace:

```rust
            label: url.clone(),
            url,
```

with:

```rust
            label: url.to_owned(),
            url: url.to_owned(),
```

In `src/tui/tests/links.rs`, replace:

```rust
//! Tests for finding links and opening them.

use crate::tui::links::extract_urls;
```

with:

```rust
//! Tests for opening a link.

```

In `src/tui/tests/links.rs`, delete:

```rust

// --- extract_urls ---

#[test]
fn extract_urls_finds_in_order_and_dedups() {
    let text = "see https://a.com and http://b.org then https://a.com again";
    assert_eq!(
        extract_urls(text),
        vec!["https://a.com".to_owned(), "http://b.org".to_owned()]
    );
}

#[test]
fn extract_urls_trims_trailing_punctuation() {
    assert_eq!(
        extract_urls("docs at https://a.com/page."),
        vec!["https://a.com/page".to_owned()]
    );
    // Parenthetical: the closing paren is not part of the URL.
    assert_eq!(
        extract_urls("(https://a.com/p)"),
        vec!["https://a.com/p".to_owned()]
    );
}

#[test]
fn extract_urls_empty_when_no_urls() {
    assert_eq!(extract_urls("just some plain notes, no links").len(), 0);
}
```

- [ ] **Step 4: Open with the toolkit's openers**

The editor tab keeps its script. `open_text_file` stays as it is, because its
error shows the program's own words. Two tests in the first file are new: one pins
the command of the editor tab, the other says which opener a file and a directory
get.

In `src/open_target.rs`, replace:

```rust
//!   - `finder_target`: a file reveals its *parent* directory in Finder;
//!     a directory reveals itself.
```

with:

```rust
//!   - `finder_target`: the directory a file is in, or the directory itself.
```

In `src/open_target.rs`, replace:

```rust
//! The thin impure spawners (`open_in_editor_tab`, `open_with_system`) shell
//! out fire-and-forget so the persistent brain TUI is never torn down to
//! open a file — a text file opens in a fresh terminal tab, everything else
//! hands off to the system `open`.
```

with:

```rust
//! The rest opens through the toolkit's openers, which give the program none
//! of brain's own terminal: a text file in a fresh terminal tab with
//! [`EditorTabOpener`], everything else with the system's program for it. The
//! persistent brain TUI is never torn down to open a file.
```

In `src/open_target.rs`, replace:

```rust
use avandar_tui_kit::agent::quote_for_user_shell;
```

with:

```rust
use avandar_tui_kit::agent::quote_for_user_shell;
use avandar_tui_kit::document::{
    CommandLine, DocumentError, Opener, PathTarget, RevealOpener, SystemOpener, Target,
};
```

In `src/open_target.rs`, replace:

```rust
/// The directory to reveal in Finder for a given selection. Files resolve
/// to their parent directory (mirrors the previous zsh `_brain_pick`); a
/// path with no parent (e.g. `/`) reveals itself.
```

with:

```rust
/// The directory a selection stands for: a file's parent, or the directory
/// itself. A path with no parent (e.g. `/`) stands for itself.
```

In `src/open_target.rs`, replace:

```rust
/// Open a text file in a new iTerm2 tab.
///
/// The tab cd's to the file's directory, then runs the editor. Falls back to
/// the system `open` on non-iTerm2 terminals, where we can't reliably spawn a
/// tab. Fire-and-forget: the caller's TUI keeps running. Only the editor
/// tab registers `protection`; the system opener gets none.
pub fn open_in_editor_tab(file: &Path, protection: Option<&EditProtection>) -> Result<()> {
    let dir = file.parent().unwrap_or(file);
    if is_iterm() {
        let script = iterm_new_tab_applescript(&edit_shell_command(dir, file, protection));
        let status = Command::new("osascript").arg("-e").arg(&script).status()?;
        if !status.success() {
            bail!("osascript exited with status {status}");
        }
        Ok(())
    } else {
        open_with_system(file)
    }
```

with:

```rust
/// Opens a text file in a new iTerm2 tab.
///
/// The tab cd's to the file's directory, then runs the editor. Falls back to
/// the system's program on non-iTerm2 terminals, where we can't reliably spawn
/// a tab. Only the editor tab registers `protection`.
pub struct EditorTabOpener<'a> {
    pub protection: Option<&'a EditProtection>,
}

impl EditorTabOpener<'_> {
    /// The command that opens the tab.
    #[must_use]
    pub fn to_command_line(&self, file: &Path) -> CommandLine {
        let directory = file.parent().unwrap_or(file);
        let shell_command = edit_shell_command(directory, file, self.protection);
        CommandLine::new(
            "osascript",
            ["-e".to_owned(), iterm_new_tab_applescript(&shell_command)],
        )
    }
}

impl Opener for EditorTabOpener<'_> {
    fn open(&self, target: &Target) -> Result<(), DocumentError> {
        match target {
            Target::Path(target) if is_iterm() => self.to_command_line(&target.path).run(),
            _ => SystemOpener.open(target),
        }
    }
}

/// Opens a picked path: a directory in Finder, a text file in an editor tab,
/// and anything else with the system's program for it.
pub fn open_path(path: &Path, protection: Option<&EditProtection>) -> Result<()> {
    let target = path_target(path);
    if is_textlike(path) && !path.is_dir() {
        EditorTabOpener { protection }.open(&target)?;
    } else {
        SystemOpener.open(&target)?;
    }
    Ok(())
}

/// Shows a path in Finder: a file selected in its directory, a directory open.
pub fn reveal_path(path: &Path) -> Result<()> {
    reveal_with(path, &SystemOpener, &RevealOpener)
}

/// The same with an opener for a directory and one for a file.
fn reveal_with(path: &Path, directory: &impl Opener, file: &impl Opener) -> Result<()> {
    let target = path_target(path);
    if path.is_dir() {
        directory.open(&target)?;
    } else {
        file.open(&target)?;
    }
    Ok(())
}

fn path_target(path: &Path) -> Target {
    Target::Path(PathTarget {
        path: path.to_owned(),
        line: None,
    })
```

In `src/open_target.rs`, delete:

```rust
    }
    Ok(())
}

/// Hand a path to the system `open` (default app for files, Finder for
/// directories / reveals). Fire-and-forget.
pub fn open_with_system(path: &Path) -> Result<()> {
    let status = Command::new("open").arg(path).status()?;
    if !status.success() {
        bail!("open exited with status {status}");
```

In `src/open_target.rs`, replace:

```rust
    #[test]
    fn applescript_escapes_double_quotes_and_backslashes() {
```

with:

```rust
    #[test]
    fn the_editor_tab_runs_one_script_with_the_edit_command() {
        let command = EditorTabOpener { protection: None }.to_command_line(Path::new("/x/n.md"));
        let script = iterm_new_tab_applescript("cd '/x' && ${VISUAL:-${EDITOR:-nvim}} '/x/n.md'");
        assert_eq!(
            command,
            CommandLine::new("osascript", ["-e".to_owned(), script])
        );
    }

    /// Remembers what it was asked to open, and opens nothing.
    #[derive(Default)]
    struct Recorder(std::cell::RefCell<Vec<PathBuf>>);

    impl Opener for Recorder {
        fn open(&self, target: &Target) -> Result<(), DocumentError> {
            if let Target::Path(target) = target {
                self.0.borrow_mut().push(target.path.clone());
            }
            Ok(())
        }
    }

    #[test]
    fn a_file_is_revealed_and_a_directory_opens_itself() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("note.md");
        std::fs::write(&file, "# Note").unwrap();
        let (opens, reveals) = (Recorder::default(), Recorder::default());

        reveal_with(&file, &opens, &reveals).unwrap();
        reveal_with(directory.path(), &opens, &reveals).unwrap();

        assert_eq!(reveals.0.take(), [file]);
        assert_eq!(opens.0.take(), [directory.path()]);
    }

    #[test]
    fn applescript_escapes_double_quotes_and_backslashes() {
```

In `src/tui/search_view.rs`, replace:

```rust
            if let Err(error) = open_target::open_with_system(&pdf) {
                crate::logging::log(format!(
                    "brain directory PDF open failed error={}",
                    crate::logging::format_error_chain(error.as_ref())
                ));
            }
```

with:

```rust
            log_open_result("PDF open", open_target::open_path(&pdf, None));
```

In `src/tui/search_view.rs`, replace:

```rust
/// Open a picked path without tearing down the shell: directories reveal in
/// Finder, text files open in a new iTerm2 tab, everything else hands off to
/// the system `open`. Best-effort — a failed spawn is logged. An
/// editor tab registers `protection` for its file (a v2 workspace).
pub(crate) fn open_selection(path: &Path, protection: Option<&open_target::EditProtection>) {
    if path.is_dir() {
        log_open_result("open", open_target::open_with_system(path));
    } else if open_target::is_textlike(path) {
        log_open_result(
            "editor open",
            open_target::open_in_editor_tab(path, protection),
        );
    } else {
        log_open_result("open", open_target::open_with_system(path));
    }
```

with:

```rust
/// Open a picked path without tearing down the shell. Best-effort: a failure
/// is logged. An editor tab registers `protection` for its file (a v2
/// workspace).
pub(crate) fn open_selection(path: &Path, protection: Option<&open_target::EditProtection>) {
    log_open_result("open", open_target::open_path(path, protection));
```

In `src/tui/search_view.rs`, replace:

```rust
    let target = open_target::finder_target(path, path.is_file());
    log_open_result("Finder reveal", open_target::open_with_system(target));
```

with:

```rust
    log_open_result("Finder reveal", open_target::reveal_path(path));
```

In `src/tui/shell.rs`, replace:

```rust
use anyhow::{Context, Result};
```

with:

```rust
use anyhow::{Context, Result};
use avandar_tui_kit::document::{Opener as _, SystemOpener, Target};
```

In `src/tui/shell.rs`, replace:

```rust
    /// Open a URL in the user's default handler. Default impl shells out to
    /// macOS `/usr/bin/open <url>` (output discarded; we only care about the
    /// exit status). Lives on `ShellRunner` so the "open link" action
    /// uses the same injectable boundary as the agenda / habits shell-outs —
    /// a test fake records the URL it was asked to open.
    fn open(&self, url: &str) -> Result<()> {
        let status = std::process::Command::new("/usr/bin/open")
            .arg(url)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .with_context(|| format!("running `/usr/bin/open {url}`"))?;
        if !status.success() {
            anyhow::bail!("/usr/bin/open {url} exited {status}");
        }
```

with:

```rust
    /// Open a URL in the user's default handler. Lives on `ShellRunner` so
    /// the "open link" action uses the same injectable boundary as the agenda
    /// / habits shell-outs: a test fake records the URL it was asked to open.
    fn open(&self, url: &str) -> Result<()> {
        SystemOpener.open(&Target::Url(url.to_owned()))?;
```

- [ ] **Step 5: Run the tests**

Run: `cargo test --profile fast-test --lib -- links open_target search_view shell`

Expected: PASS.

- [ ] **Step 6: Update the docs**

In `docs/architecture.md`, replace:

```markdown
Pure decisions about acting on a picked path: `is_textlike` (extension
allowlist; extensionless files count as text) and `finder_target` (a file
reveals its parent dir, a directory reveals itself). It also holds the
new-tab opener: pure builders (`edit_shell_command`,
`iterm_new_tab_applescript`) plus thin impure spawners (`open_in_editor_tab`,
`open_with_system`) the persistent shell uses to open files without tearing
itself down — text → a new iTerm2 tab, everything else → system `open`.
```

with:

```markdown
Decisions about acting on a picked path: `is_textlike` (extension allowlist;
extensionless files count as text) and `finder_target` (the directory a file is
in, or the directory itself). `open_path` and `reveal_path` go through the
toolkit's openers, which start a program with none of brain's terminal and
report a failure with its reason. `EditorTabOpener` is brain's own: text goes to
a new iTerm2 tab (`edit_shell_command`, `iterm_new_tab_applescript`), everything
else to the system's program for it.
```

In `docs/features.md`, replace:

```markdown
  - `Ctrl-Enter` → **reveal in Finder**. Files resolve to their parent
```

with:

```markdown
  - `Ctrl-Enter` → **reveal in Finder**. A file is shown selected in its
```

In `docs/integrations.md`, replace:

```markdown
The search view opens files from inside the running TUI, via `open_target`'s
impure spawners; the brain panel never closes. A text file →
`open_in_editor_tab`, which runs `osascript` to open a **new iTerm2 tab**
(`iterm_new_tab_applescript` over `edit_shell_command` = `cd <dir> &&
${VISUAL:-${EDITOR:-nvim}} <file>`); a blob or directory → `open_with_system`
(`open <path>`); a Finder reveal (`Ctrl-Enter`) resolves to the parent dir
(`open_target::finder_target`) and calls `open` on it. Whether a file is text
or a blob is decided by `open_target::is_textlike`. On a non-iTerm2 terminal
the editor path falls back to `open <file>`. Nothing is emitted to stdout; the
shell stays up throughout.

**Editor protection (sync protocol 2).** On a workspace the
v2 engine syncs, the TUI passes `open_in_editor_tab` an
```

with:

```markdown
The search view opens files from inside the running TUI, via
`open_target::open_path`; the brain panel never closes. A text file goes to
`EditorTabOpener`, which runs `osascript` to open a **new iTerm2 tab**
(`iterm_new_tab_applescript` over `edit_shell_command` = `cd <dir> &&
${VISUAL:-${EDITOR:-nvim}} <file>`); a blob or directory goes to the toolkit's
`SystemOpener` (`open` on macOS). `open_target::reveal_path` (`Ctrl-Enter`)
shows a file selected in its directory with the toolkit's `RevealOpener`, and a
directory open. Whether a file is text or a blob is decided by
`open_target::is_textlike`. On a non-iTerm2 terminal the editor path falls back
to the system's program. The programs get none of brain's terminal; the shell
stays up throughout, and a failure is shown with its reason.

**Editor protection (sync protocol 2).** On a workspace the
v2 engine syncs, the TUI gives `EditorTabOpener` an
```

In `docs/integrations.md`, replace:

```markdown
  to `open_target::open_with_system` (`open <pdf>`) — the brain shell stays up.
```

with:

```markdown
  to `open_target::open_path` (`open <pdf>`), so the brain shell stays up.
```

In `docs/keybindings.md`, replace:

```markdown
| `Ctrl+O` | Open the selected entry's links (Linear issue + notes URLs) |
```

with:

```markdown
| `Ctrl+O` | Open the selected entry's links (Linear issue + the `http` and `https` addresses in *see also* and the notes; a `git+https` one is no link) |
```

- [ ] **Step 7: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add Cargo.toml Cargo.lock src docs
git commit -m "refactor: find links and open files with the toolkit (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 5: Finish

**Files:** none.

- [ ] **Step 1: Check what is left**

```sh
rg -n 'select_clipboard_backend|copy_text_to_clipboard|open_with_system|open_in_editor_tab|extract_urls|tail_scroll' src tests docs --glob '!docs/{superpowers,product-manager,code-walkthroughs,investigations}/**'
rg -n '52;c' src --glob '!**/tests.rs'
cargo tree -d --depth 0 -e normal | grep -E '^(ratatui|crossterm) '
```

Expected: nothing from all three.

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
cargo run --release -- logs path --copy
cargo run --release -- logs open --copy
```

Expected, directly: `✓ Copied … via pbcopy`, and a paste gives the path. Inside
tmux with its defaults, where no client is in control mode: an error that names
`set-clipboard on`, and the clipboard is as it was. After
`tmux set -g set-clipboard on`: `Sent … to the terminal, not confirmed`, and in
iTerm2, once its clipboard access is allowed, a paste gives the path.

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
  --supported-dir "$SUPPORTED" --results "$RESULTS/toolkit-documents-m1.jsonl"
python3 -B scripts/check_m2_sessions.py --matrix all --brain target/release/brain \
  --lease-brain target/test-leases/fast-test/brain \
  --supported-dir "$SUPPORTED" --results "$RESULTS/toolkit-documents-m2.jsonl"
```

Expected: every case `PASS`. For one flaky case, `--cases <name>` runs it alone.

- [ ] **Step 5: Push**

```sh
git push -u origin HEAD
git log --oneline origin/main..HEAD
```

Expected: four commits, each with its version. The repository has no CI
workflow, so Steps 2 and 4 are the checks.

Landing means brain has no log scrolling, clipboard chooser, OSC 52 encoder or
link pattern of its own, and `m13-brain-background` can put its workers on the
toolkit.
