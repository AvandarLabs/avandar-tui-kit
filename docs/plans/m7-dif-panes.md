# `m7-dif-panes` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** dif's log pane and agent pane are the toolkit's `Pane`, a paste
arrives as one paste, closing dif ends what ran in the panes, and dif depends on
the umbrella crate instead of four single ones.

**Architecture:** `src/shell_pane.rs` turns a command line into a `PaneCommand`
for the user's shell, and `App` holds two `Pane`s for as long as it lives. An
agent that ended leaves its pane behind, and the draw layer shows dif's words in
it. Nothing starts a session there again, as today. Every prompt goes through
one method of `App`.

**Tech Stack:** Rust edition 2024, `avandar-tui-kit` with `mouse`, `pty`,
`tasks`, `term` and `widgets`, from one commit of `AvandarLabs/avandar-tui-kit`.

**Repository:** `AvandarLabs/avandar`. Every path is relative to the
repository's root, and the app is in `apps/difit-wrapper/`.

**Specs:** [roadmap, M7](../specs/roadmap.md#m7-avandar-tui-pty),
[the adoption](../specs/avandar-tui-pty.md#m7-dif-panes),
[the pane](../specs/avandar-tui-pty.md#the-pane),
[input](../specs/avandar-tui-pty.md#input),
[drawing](../specs/avandar-tui-pty.md#drawing),
[mouse and copying](../specs/avandar-tui-pty.md#mouse-and-copying) and
[the umbrella](../specs/architecture.md#the-umbrella-crate).

---

## Before you start

Work on a branch from `develop`, for example `feat/dif-panes`. While the pull
request of `m6-dif-watchers` is open, start from its branch instead, and rebase
when it is merged.

| Needs | Command | Expected |
| --- | --- | --- |
| `m7-pty-render`, on the toolkit's `main` | `git clone --quiet --depth 1 https://github.com/AvandarLabs/avandar-tui-kit "$TOOLKIT" && grep -nE '^(mouse\|pty\|tasks\|term\|widgets) = ' "$TOOLKIT/crates/avandar-tui-kit/Cargo.toml"`, after `export TOOLKIT="$(mktemp -d)/avandar-tui-kit"` | Five lines, and the one of `mouse` names `avandar-tui-pty?/mouse` |
| `m6-dif-watchers` | `grep -rn 'fn watch_signature' apps/difit-wrapper/src/git_watcher.rs` | One line |
| dif at its base passes | `cargo test --lib` in `apps/difit-wrapper` | PASS, 619 tests |

Tests that run a program in a pane start `$SHELL -ic` and wait up to 10 seconds.
A slow shell profile fails them. With zsh, `export ZDOTDIR="$(mktemp -d)"` gives
the tests an empty profile.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| The items under [Consumes](#consumes) exist with these signatures, at the root of `avandar_tui_kit::pty` | Read `$TOOLKIT/crates/avandar-tui-pty/src/lib.rs` and the files it names | Use the name the crate has. A missing item or another meaning is a toolkit change: stop and say so. |
| The umbrella re-exports the crates dif uses as `mouse`, `tasks`, `term` and `widgets`, each whole | `$TOOLKIT/crates/avandar-tui-kit/src/lib.rs` | Stop. The rename in Task 1 depends on it. |
| `write_to_screen` starts on a fresh row and ends on a new one | Its documentation in `$TOOLKIT/crates/avandar-tui-pty/src/pane/view.rs` | `log_lines_keep_their_rows_and_take_the_color_of_their_role` fails. Change `write_log`, not the test. |
| The dif files have the shape `m6-dif-watchers` left | Every edit below finds its text once | Apply the edit by its meaning |

## Interfaces

### Consumes

```rust
// avandar_tui_kit::pty
impl Default for PaneSettings { /* 80 by 24, 10,000 rows above the screen */ }
impl PaneCommand {
    pub fn new(program: impl Into<OsString>) -> Self;
    pub fn with_arguments<I>(self, arguments: I) -> Self;
    pub fn with_directory(self, directory: impl Into<PathBuf>) -> Self;
    pub fn with_environment(self, environment: PaneEnvironment) -> Self;
}
impl PaneEnvironment {
    pub const fn inherited() -> Self;
    pub fn with_excluded_names<I>(self, names: I) -> Self;
}
impl Pane {
    pub fn new(settings: PaneSettings) -> Self;
    pub fn spawn(&mut self, command: &PaneCommand) -> Result<(), PtyError>;
    pub fn status(&self) -> Option<PaneStatus>; // Running, Exited, Unknown, Lost
    pub fn child_pid(&self) -> Option<u32>;
    pub fn shutdown(&mut self) -> Result<ShutdownReport, PtyError>;
    pub fn write(&mut self, writes: &[PaneWrite]) -> Result<(), PtyError>;
    pub fn write_key(&mut self, key: &KeyEvent) -> Result<bool, PtyError>;
    pub fn write_paste(&mut self, text: &str) -> Result<(), PtyError>;
    pub fn write_to_screen(&mut self, text: &Text<'_>);
    pub fn with_screen<R>(&self, read: impl FnOnce(&dyn PaneScreen) -> R) -> R;
    pub fn live_text(&self) -> String;
    pub fn size(&self) -> Size;
    pub fn resize(&mut self, size: Size) -> Result<bool, PtyError>;
    pub fn scroll_by(&mut self, rows: i32) -> i32; // negative is older
    pub fn scroll_to_end(&mut self);
    pub fn surface(&mut self) -> PaneSurface<'_>; // with `mouse`
}
pub struct PaneWrite { pub settle: Duration, pub bytes: Vec<u8> }
impl PaneWrite { pub fn new(bytes: impl Into<Vec<u8>>) -> Self; }
impl PaneSurface<'_> { pub fn selection_only(self) -> Self; }
impl<'a> PaneView<'a> {
    pub const fn new(pane: &'a Pane) -> Self;
    pub const fn focused(self, is_focused: bool) -> Self;
    pub fn dormant_text(self, text: impl Into<Text<'a>>) -> Self;
    pub fn ended_text(self, text: impl Into<Text<'a>>) -> Self;
}
impl StatefulWidget for PaneView<'_> { type State = PaneViewState; }
impl PaneViewState { pub const fn cursor(&self) -> Option<Position>; }
```

### Produces

```rust
// src/shell_pane.rs
pub fn shell_command(command: &str, cwd: &Path) -> PaneCommand;
pub fn create_pane() -> Pane;
pub fn spawn_shell_pane(command: &str, cwd: &Path) -> Result<Pane, PtyError>;
#[cfg(test)]
pub mod tests {
    pub fn wait_until(what: &str, is_done: impl FnMut() -> bool);
    pub fn wait_for_text(pane: &Pane, text: &str);
}
// src/difit/server.rs
pub fn spawn(
    repo_root: &Path,
    comparison: &ComparisonKey,
    port: u16,
    host: &str,
    open_browser: bool,
) -> Result<Pane>;
// src/tui/keymap.rs
pub fn send_prompt_to_pty(pane: &mut Pane, prompt: &str, agent_kind: AgentKind);
// src/tui/app
pub struct App { pub difit: Pane, pub llm: Pane, /* and what it had */ }
impl App {
    pub fn llm_alive(&self) -> bool;
    pub(crate) fn type_prompt(&mut self, prompt: &str);
    pub(crate) fn restart_llm(&mut self, command: &str) -> Result<(), PtyError>;
    pub fn end_panes(&mut self) -> Result<()>;
    pub(crate) fn log(&mut self, role: Role, text: &str);
    pub(crate) fn log_below(&mut self, role: Role, text: &str);
}
pub fn write_log(pane: &mut Pane, theme: &Theme, role: Role, text: &str);
```

## Files

| File, under `apps/difit-wrapper/` | Create, change or delete | What it holds |
| --- | --- | --- |
| `Cargo.toml`, `Cargo.lock` | Change | The umbrella with five features. `tui-term` and `vt100` go, `portable-pty` stays for tests, and the tests turn on `process` in `rustix`, which dif has already. |
| Every file that names a toolkit crate, 39 of them | Change, by one command | `avandar_tui_kit::<part>::` |
| `src/pty_pane.rs` | Delete | The toolkit's pane, with its tests there |
| `src/shell_pane.rs`, `src/lib.rs` | Create, change | `$SHELL -ic <command>` in a directory, without the Git variables that point elsewhere |
| `src/tui/keymap.rs` | Change, almost all of it | Typing a prompt. The key bytes and their tests are the toolkit's. |
| `src/tui/app/log.rs`, `app/llm.rs`, `app/mod.rs`, `app/review_surface.rs`, `app/scroll.rs`, `app/select.rs`, `app/select/surfaces.rs`, `start_review/control.rs`, `startup/mod.rs`, `startup/surface.rs`, `startup/llm_command.rs`, `src/difit/server.rs` | Change | They write to, scroll, select in and restart the panes |
| `src/tui/draw.rs` | Change | `PaneView`, with dif's words for an ended session |
| `src/tui/event_loop.rs`, `src/tui/terminal.rs`, `src/tui/mod.rs` | Change | Keys, pastes, and the end of the panes |
| `src/tui/app/pane_tests.rs`, `app/cursor_tests.rs`, `app/typing_tests.rs`, `app/leaving_tests.rs` | Create | Both panes with real programs, the cursor, what is typed and pasted, and the order of leaving |
| `src/tui/app/select_tests.rs`, `app/color_tests.rs`, `app/llm_tests.rs`, `app/forward_tests.rs`, `src/tui/terminal_tests.rs`, `tests/difit_bridge_live.rs`, `tests/protocol_git_addressing.rs` | Change | The new pane. A program asks for its modes itself. |
| `docs/architecture.md`, `docs/features.md`, `docs/integrations.md`, `docs/keybindings.md`, `docs/testing.md`, `AGENTS.md` | Change | The panes, pasting and leaving |

What becomes of the tests that go: scrolling back, the output that stays across
a restart, late output of an old program and the bytes of each key are tests of
the toolkit's pane.

## Rules for this slice

- The rules are in the repository's `AGENTS.md` and in
  `apps/difit-wrapper/AGENTS.md`. Comments never mention a plan or an earlier
  version of the code.
- Prompt typing stays as it is: `Alt+Enter` for a line break, then the submit
  key 200 ms later. So do the command `$SHELL -ic`, the eight cleared Git
  variables, the words for an ended session and every line in the log.
- A pane draws no cursor. The terminal's own cursor is in the focused pane while
  its program runs, shows its cursor and has it in view. The draw layer places
  it only when `PaneViewState::cursor` says where.
- An old program and its successor never run side by side, and an end that
  failed is said in the log view, or on leaving is the error dif exits with.
- After the agent has ended, the pane takes no key, `Ctrl+N` does nothing, and
  the start-review dialog reports in the log view that no LLM pane is running.
  dif behaves like this today because it drops the pane. Now the pane stays, so
  `new_llm_session` and `resolve_start_review` ask `llm_alive` first.
- `select_tests.rs` is just under the app's limit of 400 lines. New tests go in
  the new files.
- Tests wait for what a pane shows or for a file, with a deadline. None sleeps
  for a result.
- No real agent program is started. The agents in the tests are shell commands.

## Tasks

Commands run in `apps/difit-wrapper` unless a step says otherwise.

### Task 1: One toolkit crate

**Files:** `Cargo.toml`, `Cargo.lock`, and every file under `src/` and `tests/`
that names a toolkit crate

- [ ] **Step 1: Replace the four dependencies**

Run:

```sh
perl -0pi -e 's/# Taking the terminal and giving it back.*?(?=clap = )//s; s/ratatui-mouse = \{.*?\] \}\n//s' Cargo.toml
```

In `apps/difit-wrapper/Cargo.toml`, before:

```toml
clap = { version = "4", features = ["derive", "env"] }
```

add:

```toml
# The terminal, the panes and their programs, the mouse, colors by role, text
# measured in cells, and work on threads of its own.
avandar-tui-kit = { git = "https://github.com/AvandarLabs/avandar-tui-kit", rev = "0000000000000000000000000000000000000000", features = [
  "mouse",
  "pty",
  "tasks",
  "term",
  "widgets",
] }
```

- [ ] **Step 2: Pin it to the newest commit of the toolkit's `main`**

Run:

```sh
TOOLKIT_REV="$(git ls-remote https://github.com/AvandarLabs/avandar-tui-kit refs/heads/main | cut -f1)"
TOOLKIT_REV="$TOOLKIT_REV" perl -pi -e 's/(avandar-tui-kit", rev = ")[0-9a-f]{40}/$1$ENV{TOOLKIT_REV}/' Cargo.toml
cargo update --workspace
git diff Cargo.toml Cargo.lock
```

Expected: one toolkit line in `Cargo.toml`, with 40 characters that are not
zeros. In the lockfile `avandar-tui-kit`, `avandar-tui-pty` and `win32job` are
new, with the `windows` crates that `win32job` needs on Windows. A later toolkit
can list more of its crates and what they need. The other toolkit crates have
the new commit, and no other package changes its version.

- [ ] **Step 3: See what still uses the old names**

Run:

```sh
cargo check
```

Expected: FAIL, with ``unresolved import `avandar_tui_tasks` `` and
``cannot find module or crate `avandar_tui_widgets` in this scope``.

- [ ] **Step 4: Use the umbrella's names**

Run:

```sh
perl -pi -e 's/\bavandar_tui_(tasks|term|widgets)::/avandar_tui_kit::$1::/g; s/\bratatui_mouse::/avandar_tui_kit::mouse::/g' $(grep -rlE 'avandar_tui_(tasks|term|widgets)::|ratatui_mouse::' src tests)
git diff --stat
```

Expected: 39 files under `src/` and `tests/`, and `Cargo.toml` and
`Cargo.lock`.

The longer names belong elsewhere in the sorted imports of three files.

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
use avandar_tui_kit::tasks::{ValueDebounceSettings, ValueDebouncer, Watch};
use avandar_tui_kit::widgets::style::theme::Theme;
use avandar_tui_kit::mouse::{HitAreas, MouseController};
```

with:

```rust
use avandar_tui_kit::mouse::{HitAreas, MouseController};
use avandar_tui_kit::tasks::{ValueDebounceSettings, ValueDebouncer, Watch};
use avandar_tui_kit::widgets::style::theme::Theme;
```

In `apps/difit-wrapper/src/tui/app/select.rs`, replace:

```rust

use avandar_tui_kit::term::clipboard::CopyDelivery;
```

with:

```rust

use avandar_tui_kit::mouse::{
    HighlightRects, HitAreas, MouseController, MouseOutcome, MouseReport, SurfaceSet, Vt100Surface,
};
use avandar_tui_kit::term::clipboard::CopyDelivery;
```

In `apps/difit-wrapper/src/tui/app/select.rs`, replace:

```rust
use ratatui::layout::Position;
use avandar_tui_kit::mouse::{
    HighlightRects, HitAreas, MouseController, MouseOutcome, MouseReport, SurfaceSet, Vt100Surface,
};
```

with:

```rust
use ratatui::layout::Position;
```

In `apps/difit-wrapper/src/tui/app/select/surfaces.rs`, delete:

```rust
use ratatui::layout::Rect;
```

In `apps/difit-wrapper/src/tui/app/select/surfaces.rs`, replace:

```rust
};
```

with:

```rust
};
use ratatui::layout::Rect;
```

- [ ] **Step 5: Run the tests**

Run:

```sh
cargo test --lib && cargo test --test launch_files --test difit_bridge_live
```

Expected: PASS, 619 tests in the library and 8 in the two files, as before.

- [ ] **Step 6: Commit**

```sh
git add Cargo.toml Cargo.lock src tests
git commit -m "refactor(difit-wrapper): depend on the avandar-tui-kit umbrella"
```

### Task 2: The panes

**Files:** `src/tui/app/pane_tests.rs`, `src/tui/app/select_tests.rs`,
`src/tui/app/cursor_tests.rs`, `src/tui/app/color_tests.rs`,
`src/tui/app/llm_tests.rs`, `src/tui/app/forward_tests.rs`,
`tests/difit_bridge_live.rs`,
`tests/protocol_git_addressing.rs`, `src/shell_pane.rs`, `src/pty_pane.rs`,
`src/lib.rs`, `Cargo.toml`, `Cargo.lock`, `src/difit/server.rs`,
`src/tui/keymap.rs`, `src/tui/app/log.rs`, `src/tui/app/mod.rs`,
`src/tui/app/llm.rs`, `src/tui/app/review_surface.rs`,
`src/tui/app/scroll.rs`, `src/tui/app/select.rs`,
`src/tui/app/select/surfaces.rs`, `src/tui/start_review/control.rs`,
`src/tui/startup/mod.rs`, `src/tui/startup/surface.rs`,
`src/tui/startup/llm_command.rs`, `src/tui/draw.rs`, `src/tui/event_loop.rs`

- [ ] **Step 1: Write the failing tests**

An emoji family stays whole, a refresh keeps the log, no program starts beside
the one it replaces, an end or a start that fails is reported, and an agent that
ended takes no input and is not started again. To make an end fail, a test
collects the child of a pane itself, so that the pane cannot learn how it ended.

Create `apps/difit-wrapper/src/tui/app/pane_tests.rs`:

```rust
//! dif's two panes with real programs in them.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Instant;

use avandar_tui_kit::pty::Pane;
use avandar_tui_kit::term::clipboard::CopyDelivery;
use avandar_tui_kit::widgets::style::theme::Role;
use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use rustix::process::{Pid, WaitOptions, waitpid};

use super::super::select::tests::{fixture, frame};
use super::App;
use crate::shell_pane::spawn_shell_pane;
use crate::shell_pane::tests::{wait_for_text, wait_until};
use crate::tui::event_loop::dispatch_input;
use crate::tui::mouse::Target;
use crate::tui::start_review::StartReviewModal;

/// The rows of a frame, 100 columns wide and 12 rows high.
fn frame_rows(app: &mut App) -> Vec<String> {
    let buffer = frame(app).backend().buffer().clone();
    let rows = buffer.area.rows();
    rows.map(|row| row.positions().map(|at| buffer[at].symbol()).collect())
        .collect()
}

#[test]
fn an_emoji_family_is_drawn_as_its_first_person_and_copied_whole() {
    let (_dir, mut app) = fixture();
    let family = "a👨\u{200d}👩\u{200d}👧b";
    app.llm.write_to_screen(&family.into());
    let first_row = frame_rows(&mut app)[1].clone();
    assert!(first_row.contains("│a👨"), "{first_row}");
    assert!(!first_row.contains('👩'), "{first_row}");

    let area = app.hit_areas.area_of(&Target::Agent).unwrap();
    let mut copied = String::new();
    for (kind, column) in [
        (MouseEventKind::Down(MouseButton::Left), 0),
        (MouseEventKind::Drag(MouseButton::Left), 7),
        (MouseEventKind::Up(MouseButton::Left), 7),
    ] {
        let event = Event::Mouse(MouseEvent {
            kind,
            column: area.x + column,
            row: area.y,
            modifiers: KeyModifiers::NONE,
        });
        dispatch_input(&mut app, &event, Instant::now(), &mut |text| {
            text.clone_into(&mut copied);
            Ok(CopyDelivery::Confirmed)
        });
    }
    assert_eq!(copied, family);
}

/// Write a program that `sh` runs.
fn write_program(path: &Path, script: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// Where dif looks for the difit of a repository.
const DIFIT: &str = "node_modules/.bin/difit";

#[test]
fn a_refresh_starts_difit_again_below_the_log() {
    let (dir, mut app) = fixture();
    write_program(&dir.path().join(DIFIT), "echo serving; exec sleep 30");
    let before = app.difit.child_pid();
    app.log(Role::Info, "an earlier line");

    app.restart_difit();

    wait_for_text(&app.difit, "serving");
    assert_ne!(app.difit.child_pid(), before);
    let log = app.difit.live_text();
    let places = ["an earlier line", "stopping", "starting", "serving"]
        .map(|text| log.find(text).unwrap_or_else(|| panic!("{text} in {log}")));
    assert!(places.is_sorted(), "{log}");
}

/// Ends, and leaves a program behind that ignores being told to end.
const LEAVES_A_PROGRAM: &str = "(trap '' HUP TERM; touch left-$$; exec sleep 5) &
    until test -e left-$$; do sleep 0.01; done";

/// Collect the shell of `pane` in its place, so that the pane cannot say how it
/// ended. What the shell left behind has kept the pane waiting.
fn lose_child(pane: &Pane) {
    let shell = i32::try_from(pane.child_pid().unwrap()).unwrap();
    waitpid(Pid::from_raw(shell), WaitOptions::empty()).unwrap();
}

#[test]
fn a_program_that_could_not_be_ended_is_reported_before_the_next_start() {
    let (dir, mut app) = fixture();
    write_program(&dir.path().join(DIFIT), "echo serving; exec sleep 30");
    app.difit = spawn_shell_pane(LEAVES_A_PROGRAM, dir.path()).unwrap();
    lose_child(&app.difit);
    app.restart_llm(LEAVES_A_PROGRAM).unwrap();
    lose_child(&app.llm);

    app.restart_difit();
    app.restart_llm("exec sleep 30").unwrap();

    wait_for_text(&app.difit, "serving");
    assert!(app.llm_alive());
    let log = app.difit.live_text().replace('\n', "");
    for program in ["difit", "the old Claude session"] {
        let report = format!("[dif] Could not end {program}: ");
        assert!(log.contains(&report), "{report} in {log}");
    }
}

/// Ignores being told to end, and says when the one before it still runs.
const STUBBORN: &str = r#"trap '' HUP TERM
if [ -e "$0.pid" ] && kill -0 "$(cat "$0.pid")" 2>&-; then echo together; fi
echo $$ > "$0.pid"
echo started
while :; do sleep 1; done"#;

#[test]
fn a_refresh_and_a_new_session_never_run_beside_the_old_program() {
    let (dir, mut app) = fixture();
    for program in [DIFIT, "agent"] {
        write_program(&dir.path().join(program), STUBBORN);
    }
    app.llm_cmd = "exec ./agent #".into();

    for starts in 1..=2 {
        app.restart_difit();
        app.new_llm_session();
        for pane in [&app.difit, &app.llm] {
            wait_until("the new program", || {
                pane.live_text().matches("started").count() == starts
            });
            let shown = pane.live_text();
            assert!(!shown.contains("together"), "{shown}");
        }
    }
}

/// An app whose agent has ended, and what it shows then.
fn with_ended_session() -> (tempfile::TempDir, App, String) {
    let (dir, mut app) = fixture();
    let saved_id = dir.path().join("session");
    fs::write(&saved_id, "the ended session").unwrap();
    app.session_id_path = Some(saved_id);
    app.llm.shutdown().unwrap();
    let ended = frame_rows(&mut app).join("\n");
    assert!(ended.contains(" Claude session ended "), "{ended}");
    assert!(ended.contains("  The LLM session has ended."), "{ended}");
    assert!(ended.contains("  Press ^Q to quit dif."), "{ended}");
    assert!(app.hit_areas.area_of(&Target::Agent).is_none());
    (dir, app, ended)
}

/// Check that no session was started: none runs, and none was saved.
fn assert_no_new_session(app: &App) {
    assert!(!app.llm_alive());
    let saved_id = app.session_id_path.as_ref().unwrap();
    assert_eq!(fs::read_to_string(saved_id).unwrap(), "the ended session");
}

#[test]
fn an_ended_session_takes_no_input_and_ctrl_n_does_nothing() {
    let (_dir, mut app, ended) = with_ended_session();
    app.focus_llm();
    let focused = frame_rows(&mut app).join("\n");
    let press = |code, modifiers| Event::Key(KeyEvent::new(code, modifiers));
    for event in [
        press(KeyCode::Char('x'), KeyModifiers::NONE),
        press(KeyCode::Char('n'), KeyModifiers::CONTROL),
        Event::Paste("text".into()),
    ] {
        dispatch_input(&mut app, &event, Instant::now(), &mut |_| {
            panic!("nothing to copy")
        });
        assert_eq!(frame_rows(&mut app).join("\n"), focused);
    }
    assert_eq!(focused, ended);
    assert_no_new_session(&app);
}

#[test]
fn a_review_after_the_session_has_ended_reports_that_no_pane_runs() {
    let (_dir, mut app, _) = with_ended_session();
    app.start_review = Some(StartReviewModal::new(&app.prompts, ".".into()));

    app.confirm_start_review();

    assert!(app.start_review.is_none());
    let report = "[dif] No LLM pane is running, so the review could not be started. \
                  Restart dif to get one.";
    let log = app.difit.live_text().replace('\n', "");
    assert!(log.contains(report), "{log:?}");
    assert_no_new_session(&app);
}

#[test]
fn a_session_that_cannot_start_is_reported_in_the_log_view() {
    let (dir, mut app) = fixture();
    app.repo_root = dir.path().join("gone");

    app.new_llm_session();

    wait_for_text(&app.difit, "[dif] Failed to start a new Claude session:");
    assert!(!app.llm_alive());
}
```

Append to `apps/difit-wrapper/src/tui/app/review_surface.rs`:

```rust
#[cfg(test)]
#[path = "pane_tests.rs"]
mod tests;
```

The cursor: over blank and filled cells, hidden, out of focus, after the end of
the program, and scrolled out of view and back.

Create `apps/difit-wrapper/src/tui/app/cursor_tests.rs`:

```rust
//! Where the terminal's cursor is, and that no pane draws one of its own.

use ratatui::buffer::Cell;
use ratatui::layout::{Position, Rect};
use tempfile::TempDir;

use super::App;
use super::select::tests::{fixture, frame};
use crate::shell_pane::tests::wait_until;
use crate::tui::main_diff_view::MainDiffView;
use crate::tui::mouse::Target;

/// An app whose agent prints `output` in a pane that was drawn before, and has
/// its cursor in `column` and `row` then. `None` for a hidden cursor.
fn with_agent(output: &str, cursor: Option<(u16, u16)>) -> (TempDir, App) {
    let (dir, mut app) = fixture();
    frame(&mut app);
    let command = format!("printf '{output}'; touch printed; exec sleep 30");
    app.restart_llm(&command).unwrap();
    let printed = dir.path().join("printed");
    wait_until("the agent's output", || {
        printed.exists()
            && app.llm.with_screen(|screen| screen.cursor()) == cursor.map(Position::from)
    });
    (dir, app)
}

/// The cells of the agent's pane in the next frame, and the cursor in it.
fn draw_agent(app: &mut App) -> (Vec<Cell>, Option<Position>) {
    let terminal = frame(app);
    let backend = terminal.backend();
    // 100 columns, two borders on each side, and the status line.
    let area = Rect::new(51, 1, 48, 9);
    let cells = area.positions().map(|at| backend.buffer()[at].clone());
    let cursor = backend
        .cursor_visible()
        .then(|| backend.cursor_position())
        .filter(|cursor| area.contains(*cursor))
        .map(|cursor| Position::new(cursor.x - area.x, cursor.y - area.y));
    (cells.collect(), cursor)
}

#[test]
fn a_pane_leaves_the_cell_under_the_cursor_as_the_program_drew_it() {
    for (output, column, symbol) in [
        ("ab", 2, " "),
        ("abc\\033[1;2H", 1, "b"),
        ("a█c\\033[1;2H", 1, "█"),
        ("\\033[2mabc\\033[1;2H", 1, "b"),
    ] {
        let (_dir, mut app) = with_agent(output, Some((column, 0)));
        let (cells, cursor) = draw_agent(&mut app);
        assert_eq!(cursor, Some(Position::new(column, 0)), "{output}");
        assert_eq!(cells[usize::from(column)].symbol(), symbol, "{output}");

        let (_dir, mut app) = with_agent(&format!("{output}\\033[?25l"), None);
        assert_eq!(draw_agent(&mut app), (cells, None), "{output}");
    }
}

#[test]
fn the_cursor_is_in_the_focused_pane_until_its_program_ends() {
    let (_dir, mut app) = with_agent("ab", Some((2, 0)));
    let (cells, cursor) = draw_agent(&mut app);
    assert_eq!(cursor, Some(Position::new(2, 0)));

    app.focus_difit();
    assert_eq!(draw_agent(&mut app), (cells.clone(), None));
    for view in [MainDiffView::Guide, MainDiffView::Log] {
        app.set_main_view(view);
        let terminal = frame(&mut app);
        let area = app.hit_areas.area_of(&Target::Main(view)).unwrap();
        assert!(terminal.backend().cursor_visible(), "{view:?}");
        assert!(area.contains(terminal.backend().cursor_position()));
    }

    app.focus_llm();
    assert_eq!(draw_agent(&mut app), (cells, cursor));
    app.llm.shutdown().unwrap();
    assert!(!frame(&mut app).backend().cursor_visible());
}

#[test]
fn the_cursor_goes_with_its_row_while_a_pane_is_scrolled() {
    let lines = "line\\r\\n".repeat(30);
    let (_dir, mut app) = with_agent(&format!("{lines}\\033[3;4H"), Some((3, 2)));

    for (rows, expected) in [(0, Some((3, 2))), (4, Some((3, 6))), (4, None)] {
        app.scroll_focused_up(rows);
        assert_eq!(draw_agent(&mut app).1, expected.map(Position::from));
    }
    app.scroll_focused_down(8);
    assert_eq!(draw_agent(&mut app).1, Some(Position::new(3, 2)));
}
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
mod background_tests;
```

with:

```rust
mod background_tests;
#[cfg(all(test, unix))]
mod cursor_tests;
```

In `apps/difit-wrapper/Cargo.toml`, replace:

```toml
[dev-dependencies]
```

with:

```toml
[dev-dependencies]
# Collects a child in a test, so that a pane loses it.
rustix = { version = "1", features = ["process"] }
```

- [ ] **Step 2: Run the other tests on the new pane**

A program in the tests asks its terminal for the mouse itself, because text of
the app no longer carries escape codes. The second half of the replacement test
goes: it started a review in the moment between the end of an agent and the next
frame, the only time dif could still do that.

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
use crate::pty_pane::PtyPane;
use crate::session::AgentKind;
```

with:

```rust
use crate::session::AgentKind;
use crate::shell_pane::spawn_shell_pane;
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
    let pane =
        || PtyPane::spawn_shell_command_with_env("exec sleep 30", &[], &repo_root, 24, 80).unwrap();
```

with:

```rust
    let pane = || spawn_shell_pane("exec sleep 30", &repo_root).unwrap();
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
        llm: Some(pane()),
```

with:

```rust
        llm: pane(),
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
    app.llm
        .as_ref()
        .unwrap()
        .write_to_screen(&"history\r\n".repeat(64));
```

with:

```rust
    app.llm.write_to_screen(&"history\n".repeat(64).into());
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
        let pane = app.pane_for(panel).unwrap();
        pane.write_to_screen(&"file.rs:12\r\n".repeat(64));
        pane.scroll_up(16);
        let offset = pane.scrollback_offset();
        assert_eq!(offset, 16);
```

with:

```rust
        let pane = app.pane_for(panel);
        pane.write_to_screen(&"file.rs:12\n".repeat(64).into());
        assert_eq!(pane.scroll_by(-16), -16);
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
        assert_eq!(app.pane_for(panel).unwrap().scrollback_offset(), offset);
```

with:

```rust
        let offset = app
            .pane_for(panel)
            .with_screen(|screen| screen.rows_above_end());
        assert_eq!(offset, 16);
```

In `apps/difit-wrapper/src/tui/app/color_tests.rs`, replace:

```rust

use avandar_tui_kit::widgets::style::theme::{Palette, Role, Theme};
```

with:

```rust

use avandar_tui_kit::pty::{Pane, PaneSettings};
use avandar_tui_kit::widgets::style::theme::{Palette, Role, Theme};
```

In `apps/difit-wrapper/src/tui/app/color_tests.rs`, replace:

```rust
    app.llm = None;
```

with:

```rust
    app.llm = Pane::new(PaneSettings::default());
```

In `apps/difit-wrapper/src/tui/app/color_tests.rs`, replace:

```rust
        app.difit.write_to_screen("plain");
```

with:

```rust
        app.difit.write_to_screen(&"plain".into());
```

In `apps/difit-wrapper/src/tui/app/llm_tests.rs`, replace:

```rust
use ratatui::buffer::Cell;

use super::super::select::tests::{fixture, frame};
use super::App;
use crate::tui::main_diff_view::MainDiffView;
```

with:

```rust
use super::super::select::tests::fixture;
use super::App;
```

In `apps/difit-wrapper/src/tui/app/llm_tests.rs`, replace:

```rust
/// Whether the log view shows a warning about newer code. Empties the view.
fn take_warning(app: &mut App) -> bool {
    app.active_diff_view = MainDiffView::Log;
    let buffer = frame(app).backend().buffer().clone();
    let text: String = buffer.content().iter().map(Cell::symbol).collect();
    app.difit.write_to_screen("\x1b[2J\x1b[H");
    text.contains("changes detected")
```

with:

```rust
/// Whether the log view shows a warning about newer code. Scrolls it away.
fn take_warning(app: &mut App) -> bool {
    let has_warning = app.difit.live_text().contains("changes detected");
    app.difit.write_to_screen(&"\n".repeat(24).into());
    has_warning
```

Replace all of `apps/difit-wrapper/src/tui/app/forward_tests.rs` with:

```rust
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use avandar_tui_kit::pty::PaneWrite;
use avandar_tui_kit::term::clipboard::CopyDelivery;
use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use tempfile::TempDir;

use crate::shell_pane::spawn_shell_pane;
use crate::shell_pane::tests::{wait_for_text, wait_until};
use crate::tui::{event_loop::dispatch_input, main_diff_view::MainDiffView, mouse::Target};

use super::{App, Panel, fixture, frame};

/// Mouse clicks, reported with numbers of any size.
const MOUSE_MODES: &str = "\\033[?1000h\\033[?1006h";

fn mouse_event(kind: MouseEventKind, column: u16, row: u16, modifiers: KeyModifiers) -> Event {
    Event::Mouse(MouseEvent {
        kind,
        column,
        row,
        modifiers,
    })
}

fn key(code: KeyCode, modifiers: KeyModifiers) -> Event {
    Event::Key(KeyEvent::new(code, modifiers))
}

/// An agent that asks its terminal for `modes`, shows a few words, and writes
/// what it is sent to the file `input` in the directory.
pub(super) fn with_recording_agent(modes: &str) -> (TempDir, App) {
    let (dir, mut app) = fixture();
    let command =
        format!("stty raw -echo; printf '{modes}file.rs:12 other\\r\\nready'; exec cat > input");
    app.llm = spawn_shell_pane(&command, dir.path()).unwrap();
    let input = dir.path().join("input");
    wait_until("the agent's input file", || input.exists());
    wait_for_text(&app.llm, "ready");
    frame(&mut app);
    (dir, app)
}

/// What the recording agent was sent before `marker`, which is sent now.
pub(super) fn take_agent_input(app: &mut App, input: &Path) -> Vec<u8> {
    app.llm.write(&[PaneWrite::new(*b"~")]).unwrap();
    wait_until("the agent's input", || {
        fs::read(input).unwrap().ends_with(b"~")
    });
    let mut bytes = fs::read(input).unwrap();
    bytes.pop();
    bytes
}

#[test]
fn ctrl_n_isolates_the_new_agent_from_the_previous_mouse_session() {
    use MouseEventKind::{Down, Up};

    let (dir, mut app) = with_recording_agent(MOUSE_MODES);
    let area = app.hit_areas.area_of(&Target::Agent).unwrap();
    let event = |kind| mouse_event(kind, area.x, area.y, KeyModifiers::NONE);
    let left = MouseButton::Left;
    let now = Instant::now();
    let mut copy = |_: &str| panic!("a click must not copy");
    dispatch_input(&mut app, &event(Down(left)), now, &mut copy);
    assert_eq!(app.mouse.gesture_owner(), Some(&Target::Agent));

    app.llm_cmd = "stty raw -echo; printf second; exec cat > replacement #".into();
    let ctrl_n = key(KeyCode::Char('n'), KeyModifiers::CONTROL);
    dispatch_input(&mut app, &ctrl_n, now, &mut copy);
    let input = dir.path().join("replacement");
    wait_until("the new agent's input file", || input.exists());
    wait_for_text(&app.llm, "second");
    for kind in [Up(left), Down(left), Up(left)] {
        dispatch_input(&mut app, &event(kind), now, &mut copy);
    }
    assert_eq!(take_agent_input(&mut app, &input), b"");
    assert!(app.llm.live_text().contains("file.rs:12 other"));
}

#[test]
fn forwards_only_agent_mouse_bytes_and_keeps_modified_copy_and_modals_local() {
    let (dir, mut app) = with_recording_agent(MOUSE_MODES);
    app.active_diff_view = MainDiffView::Log;
    let log = format!("printf '{MOUSE_MODES}log.rs:12'; exec sleep 30");
    app.difit = spawn_shell_pane(&log, dir.path()).unwrap();
    wait_for_text(&app.difit, "log.rs:12");
    frame(&mut app);
    app.focus_difit();
    let log = app
        .hit_areas
        .area_of(&Target::Main(MainDiffView::Log))
        .unwrap();
    let agent = app.hit_areas.area_of(&Target::Agent).unwrap();
    let mut copies = Vec::new();
    let mut copy = |text: &str| {
        copies.push(text.to_owned());
        Ok(CopyDelivery::Confirmed)
    };
    let left = MouseButton::Left;
    let now = Instant::now();
    let click = |kind, modifiers| mouse_event(kind, agent.x, agent.y, modifiers);

    for kind in [MouseEventKind::Down(left), MouseEventKind::Up(left)] {
        dispatch_input(&mut app, &click(kind, KeyModifiers::NONE), now, &mut copy);
    }
    assert_eq!(app.focus, Panel::Llm);
    app.open_palette();
    for kind in [
        MouseEventKind::Down(left),
        MouseEventKind::Up(left),
        MouseEventKind::ScrollUp,
    ] {
        dispatch_input(&mut app, &click(kind, KeyModifiers::NONE), now, &mut copy);
    }
    app.close_palette();

    let mut at = now;
    for modifier in [KeyModifiers::SHIFT, KeyModifiers::ALT] {
        at += Duration::from_secs(1);
        app.focus_difit();
        for (kind, column) in [
            (MouseEventKind::Down(left), agent.x),
            (MouseEventKind::Drag(left), agent.x + 9),
            (MouseEventKind::Up(left), agent.x + 9),
        ] {
            dispatch_input(
                &mut app,
                &mouse_event(kind, column, agent.y, modifier),
                at,
                &mut copy,
            );
        }
        assert_eq!(app.focus, Panel::Llm);
    }
    for (kind, column) in [
        (MouseEventKind::Down(left), log.x),
        (MouseEventKind::Drag(left), log.x + 8),
        (MouseEventKind::Up(left), log.x + 8),
    ] {
        dispatch_input(
            &mut app,
            &mouse_event(kind, column, log.y, KeyModifiers::NONE),
            at,
            &mut copy,
        );
    }
    assert_eq!(app.focus, Panel::Difit);
    assert_eq!(copies, ["file.rs:12", "file.rs:12", "log.rs:12"]);
    assert_eq!(
        take_agent_input(&mut app, &dir.path().join("input")),
        b"\x1b[<0;1;1M\x1b[<0;1;1m"
    );
}

#[test]
fn alternate_agent_wheel_follows_application_cursor_mode() {
    let (dir, mut app) = with_recording_agent("\\033[?1049h\\033[?1h");
    let area = app.hit_areas.area_of(&Target::Agent).unwrap();
    let now = Instant::now();
    let mut copy = |_: &str| panic!("wheel must not copy");
    for kind in [MouseEventKind::ScrollUp, MouseEventKind::ScrollDown] {
        dispatch_input(
            &mut app,
            &mouse_event(kind, area.x, area.y, KeyModifiers::NONE),
            now,
            &mut copy,
        );
    }
    assert_eq!(
        take_agent_input(&mut app, &dir.path().join("input")),
        b"\x1bOA\x1bOA\x1bOA\x1bOB\x1bOB\x1bOB"
    );
}

#[test]
fn mouse_copy_in_select_mode_shows_the_result_then_restores_the_hint() {
    use MouseEventKind::{Down, Drag, Up};

    for (succeed, expected) in [
        (true, "Copied 10 characters"),
        (false, "Copy failed: clipboard unavailable"),
    ] {
        let (_dir, mut app) = fixture();
        frame(&mut app);
        app.llm.write_to_screen(&"file.rs:12 other".into());
        app.select_text();
        let area = app.hit_areas.area_of(&Target::Agent).unwrap();
        let left = MouseButton::Left;
        for (kind, offset) in [(Down(left), 0), (Drag(left), 9), (Up(left), 9)] {
            let event = mouse_event(kind, area.x + offset, area.y, KeyModifiers::NONE);
            dispatch_input(&mut app, &event, Instant::now(), &mut |text| {
                assert_eq!(text, "file.rs:12");
                anyhow::ensure!(succeed, "clipboard unavailable");
                Ok(CopyDelivery::Confirmed)
            });
        }
        let footer = |app: &mut App| {
            let terminal = frame(app);
            let buffer = terminal.backend().buffer();
            (0..buffer.area.width)
                .map(|x| buffer[(x, buffer.area.bottom() - 1)].symbol())
                .collect::<String>()
        };
        let result = footer(&mut app);
        assert!(result.contains(expected), "{result}");
        app.notice.as_mut().unwrap().1 -= Duration::from_secs(3);
        assert!(footer(&mut app).contains("Select text"));
    }
}

#[test]
fn select_text_hint_fits_beside_shortcuts_at_80_columns() {
    use ratatui::{Terminal, backend::TestBackend};

    let (_dir, mut app) = fixture();
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    terminal
        .draw(|f| crate::tui::draw::draw(f, &mut app))
        .unwrap();
    app.llm.write_to_screen(&"file.rs:12".into());
    app.select_text();
    terminal
        .draw(|f| crate::tui::draw::draw(f, &mut app))
        .unwrap();
    let buffer = terminal.backend().buffer();
    let footer: String = (0..80).map(|x| buffer[(x, 23)].symbol()).collect();
    for hint in ["Select text", "y copy", "Esc cancel", "Alt+S shortcuts"] {
        assert!(footer.contains(hint), "{footer}");
    }
}

#[test]
fn palette_select_text_consumes_agent_keys_and_copies_once() {
    let (dir, mut app) = with_recording_agent(MOUSE_MODES);
    let now = Instant::now();
    let mut copies = Vec::new();
    let mut copy = |text: &str| {
        copies.push(text.to_owned());
        Ok(CopyDelivery::Confirmed)
    };
    dispatch_input(
        &mut app,
        &key(KeyCode::Char('p'), KeyModifiers::CONTROL),
        now,
        &mut copy,
    );
    for character in "Select text".chars() {
        dispatch_input(
            &mut app,
            &key(KeyCode::Char(character), KeyModifiers::NONE),
            now,
            &mut copy,
        );
    }
    dispatch_input(
        &mut app,
        &key(KeyCode::Enter, KeyModifiers::NONE),
        now,
        &mut copy,
    );
    assert_eq!(app.mouse.select_mode_target(), Some(&Target::Agent));
    assert!(app.select_mode_position().is_some());
    for character in ['z', 'g', 'W', 'y'] {
        let modifiers = if character == 'W' {
            KeyModifiers::SHIFT
        } else {
            KeyModifiers::NONE
        };
        dispatch_input(
            &mut app,
            &key(KeyCode::Char(character), modifiers),
            now,
            &mut copy,
        );
    }
    assert_eq!(copies, ["file.rs:12"]);
    assert!(app.mouse.select_mode_target().is_none());
    let input = dir.path().join("input");
    assert_eq!(take_agent_input(&mut app, &input), b"");
}
```

In `apps/difit-wrapper/tests/difit_bridge_live.rs`, replace:

```rust

use avandar_tui_kit::tasks::LatestValue;
```

with:

```rust

use avandar_tui_kit::pty::Pane;
use avandar_tui_kit::tasks::LatestValue;
```

In `apps/difit-wrapper/tests/difit_bridge_live.rs`, replace:

```rust
use dif::pty_pane::PtyPane;
```

with:

```rust
use dif::shell_pane::shell_command;
```

In `apps/difit-wrapper/tests/difit_bridge_live.rs`, replace:

```rust
    difit: PtyPane,
```

with:

```rust
    difit: Pane,
```

In `apps/difit-wrapper/tests/difit_bridge_live.rs`, replace:

```rust
    let difit = server::spawn(
        &repo,
        &ComparisonKey::Uncommitted,
        port,
        "127.0.0.1",
        false,
        24,
        80,
    )
    .unwrap();
```

with:

```rust
    let difit =
        server::spawn(&repo, &ComparisonKey::Uncommitted, port, "127.0.0.1", false).unwrap();
```

In `apps/difit-wrapper/tests/difit_bridge_live.rs`, replace:

```rust
    live.difit.kill_child();
```

with:

```rust
    live.difit.shutdown().unwrap();
```

In `apps/difit-wrapper/tests/difit_bridge_live.rs`, replace:

```rust
        .respawn_shell_command_with_env(&command, &[], &live.repo)
```

with:

```rust
        .spawn(&shell_command(&command, &live.repo))
```

In `apps/difit-wrapper/tests/protocol_git_addressing.rs`, replace:

```rust

use dif::comparison::ComparisonKey;
```

with:

```rust

use avandar_tui_kit::pty::{Pane, PaneStatus};
use dif::comparison::ComparisonKey;
```

In `apps/difit-wrapper/tests/protocol_git_addressing.rs`, replace:

```rust
use dif::session::{AgentKind, Plan, build_llm_command};
```

with:

```rust
use dif::session::{AgentKind, Plan, build_llm_command};
use dif::shell_pane::{shell_command, spawn_shell_pane};
```

In `apps/difit-wrapper/tests/protocol_git_addressing.rs`, replace:

```rust
        let mut pane =
            dif::pty_pane::PtyPane::spawn_shell_command_with_env(&command, &[], root, 24, 80)
                .unwrap();
        assert_pty_output(&pane, root);
        let command = format!("{second} > pty-output");
        pane.respawn_shell_command_with_env(&command, &[], root)
            .unwrap();
```

with:

```rust
        let mut pane = spawn_shell_pane(&command, root).unwrap();
        assert_pty_output(&pane, root);
        let command = format!("{second} > pty-output");
        pane.spawn(&shell_command(&command, root)).unwrap();
```

In `apps/difit-wrapper/tests/protocol_git_addressing.rs`, replace:

```rust
fn assert_pty_output(pane: &dif::pty_pane::PtyPane, root: &Path) {
```

with:

```rust
fn assert_pty_output(pane: &Pane, root: &Path) {
```

In `apps/difit-wrapper/tests/protocol_git_addressing.rs`, replace:

```rust
fn wait_for_pty(pane: &dif::pty_pane::PtyPane) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while pane.is_alive() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(!pane.is_alive(), "PTY child did not exit");
```

with:

```rust
fn wait_for_pty(pane: &Pane) {
    let is_alive = || pane.status() == Some(PaneStatus::Running);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while is_alive() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(!is_alive(), "PTY child did not exit");
```

- [ ] **Step 3: Run them**

Run:

```sh
cargo test --lib tui::
```

Expected: FAIL to compile, with ``unresolved import `crate::shell_pane` ``,
``no method named `live_text` found for struct `pty_pane::PtyPane` `` and
``no method named `shutdown` found for enum `std::option::Option<T>` ``.

- [ ] **Step 4: Run a command in the user's shell**

Every pane of dif comes from `create_pane`. In the library's tests it gives a
program more time to end: on macOS the pane asks `ps` what is left, and with many
tests at once that answer can take longer than the two seconds dif waits.

Create `apps/difit-wrapper/src/shell_pane.rs`:

```rust
//! Terminal panes that run a command in the user's own shell.
//!
//! The shell is interactive, so the aliases and functions of its rc file
//! resolve as they do at the prompt. dif uses two of these panes: one for the
//! difit server, whose output is a log, and one for the LLM session.

use std::ffi::OsString;
use std::path::Path;

use avandar_tui_kit::pty::{Pane, PaneCommand, PaneEnvironment, PaneSettings, PtyError};

use crate::protocol::git_inputs::CLEARED_GIT_ENV;

/// `$SHELL -ic <command>` in `cwd`, with dif's environment except the Git
/// variables that would point the child at another repository.
#[must_use]
pub fn shell_command(command: &str, cwd: &Path) -> PaneCommand {
    let shell = std::env::var_os("SHELL").unwrap_or_else(|| OsString::from("/bin/sh"));
    PaneCommand::new(shell)
        .with_arguments(["-ic", command])
        .with_directory(cwd)
        .with_environment(PaneEnvironment::inherited().with_excluded_names(CLEARED_GIT_ENV))
}

/// An empty pane. The first draw gives it its real size.
#[must_use]
pub fn create_pane() -> Pane {
    let settings = PaneSettings::default();
    // The tests run many programs at once, and a busy machine may need longer
    // than the two seconds of a shutdown to say that one has ended.
    #[cfg(test)]
    let settings = tests::with_patience(settings);
    Pane::new(settings)
}

/// A new pane that runs `command` as [`shell_command`] does.
pub fn spawn_shell_pane(command: &str, cwd: &Path) -> Result<Pane, PtyError> {
    let mut pane = create_pane();
    pane.spawn(&shell_command(command, cwd))?;
    Ok(pane)
}

#[cfg(test)]
pub mod tests {
    use std::thread;
    use std::time::{Duration, Instant};

    use super::*;

    /// `settings` with more time for the last stage of a shutdown.
    pub(super) const fn with_patience(mut settings: PaneSettings) -> PaneSettings {
        settings.shutdown.kill = Duration::from_secs(20);
        settings
    }

    /// Wait until `is_done`, for at most as long as a slow machine takes to
    /// start a shell.
    pub fn wait_until(what: &str, mut is_done: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !is_done() {
            assert!(Instant::now() < deadline, "waited too long for {what}");
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// Wait until `pane` shows `text`.
    pub fn wait_for_text(pane: &Pane, text: &str) {
        wait_until(text, || pane.live_text().contains(text));
    }

    #[test]
    fn a_command_runs_in_the_directory_of_the_review() {
        let directory = tempfile::tempdir().unwrap();
        std::fs::write(directory.path().join("marker"), "found it").unwrap();

        let pane = spawn_shell_pane("cat marker", directory.path()).unwrap();

        wait_for_text(&pane, "found it");
    }
}
```

Delete `apps/difit-wrapper/src/pty_pane.rs`.

In `apps/difit-wrapper/src/lib.rs`, replace:

```rust
//!   - [`pty_pane`]: a PTY-backed pane parsed through `vt100`.
```

with:

```rust
//!   - [`shell_pane`]: a terminal pane that runs a command in the user's shell.
```

In `apps/difit-wrapper/src/lib.rs`, replace:

```rust
pub mod pty_pane;
pub mod session;
```

with:

```rust
pub mod session;
pub mod shell_pane;
```

In `apps/difit-wrapper/Cargo.toml`, delete:

```toml
portable-pty = "0.9"
```

In `apps/difit-wrapper/Cargo.toml`, delete:

```toml
tui-term = "0.3"
```

In `apps/difit-wrapper/Cargo.toml`, delete:

```toml
# Held at 0.16 until tui-term (which implements its `Screen` trait for one
# vt100 line) supports 0.18.
vt100 = "0.16"
```

In `apps/difit-wrapper/Cargo.toml`, replace:

```toml
[dev-dependencies]
```

with:

```toml
[dev-dependencies]
# A terminal for the tests that read every byte dif writes to its own.
portable-pty = "0.9"
```

In `apps/difit-wrapper/src/difit/server.rs`, replace:

```rust
//! `dif` runs difit inside a read-only [`PtyPane`] so the left pane shows the
```

with:

```rust
//! `dif` runs difit inside a read-only [`Pane`] so the left pane shows the
```

In `apps/difit-wrapper/src/difit/server.rs`, replace:

```rust
use anyhow::Result;

use crate::comparison::ComparisonKey;
use crate::pty_pane::PtyPane;
use crate::session::shell_quote;
```

with:

```rust
use anyhow::{Context, Result};
use avandar_tui_kit::pty::Pane;

use crate::comparison::ComparisonKey;
use crate::session::shell_quote;
use crate::shell_pane::spawn_shell_pane;
```

In `apps/difit-wrapper/src/difit/server.rs`, replace:

```rust
/// `exec` replaces the wrapping shell with difit so the pane's tracked PID is
/// difit itself. That makes [`PtyPane::kill_child`](crate::pty_pane::PtyPane)
/// land a signal directly on difit (rather than leaving an orphaned server
/// holding the port) when the "Refresh diff" palette command tears it down.
```

with:

```rust
/// `exec` replaces the wrapping shell with difit, so the pane's child is difit
/// itself and [`Pane::shutdown`] asks it to end before the "Refresh diff"
/// palette command starts the next one on the same port.
```

In `apps/difit-wrapper/src/difit/server.rs`, replace:

```rust
    rows: u16,
    cols: u16,
) -> Result<PtyPane> {
    let command = build_command(repo_root, comparison, port, host, open_browser);
    PtyPane::spawn_shell_command_with_env(&command, &[], repo_root, rows, cols)
```

with:

```rust
) -> Result<Pane> {
    let command = build_command(repo_root, comparison, port, host, open_browser);
    spawn_shell_pane(&command, repo_root).context("starting difit")
```

- [ ] **Step 5: Write prompts and lines of the log**

The pane sends the two writes of a prompt in order and nothing between them, so
no thread waits for the second one. A line of the log is a styled line, not
escape codes.

Replace all of `apps/difit-wrapper/src/tui/keymap.rs` with:

```rust
//! Typing a prefilled prompt into a running LLM pane.

use std::time::Duration;

use avandar_tui_kit::pty::{Pane, PaneWrite};

use crate::session::AgentKind;

/// Delay between typing a prompt's body and sending the submit/queue key.
///
/// Claude Code coalesces input that arrives in one burst and treats a newline
/// inside that burst as a *pasted* newline (literal text), not a submit. So a
/// trailing `CR` in the same write is kept as another line and the prompt sits
/// unsent. Sending the final key after a gap makes the frontend see a discrete
/// keypress. The gap need only exceed claude's paste-coalescing window; 200ms
/// is comfortably past it while still feeling instant.
const SUBMIT_DELAY: Duration = Duration::from_millis(200);

/// Keystroke that submits or queues an injected prompt for the active frontend.
#[must_use]
fn submit_key_for_agent(agent_kind: AgentKind) -> Vec<u8> {
    match agent_kind {
        AgentKind::Claude => vec![b'\r'],
        AgentKind::Codex => vec![b'\t'],
    }
}

/// Type a prefilled prompt into a running LLM pane and submit or queue it.
///
/// Internal newlines are sent as `Alt+Enter` (`ESC` + `CR`): claude's
/// readline treats that as "insert newline", not "submit", so a multi-line
/// prompt arrives intact. The final `Enter` or `Tab` is then sent as a
/// *separate, delayed* keystroke (see [`SUBMIT_DELAY`]). Claude uses `Enter`
/// to submit; Codex uses `Tab` to queue the message behind any active work.
/// The pane writes both in order and nothing in between, so the event loop
/// never waits.
pub fn send_prompt_to_pty(pane: &mut Pane, prompt: &str, agent_kind: AgentKind) {
    let trimmed = prompt.trim();
    if trimmed.is_empty() {
        return;
    }
    let mut submit = PaneWrite::new(submit_key_for_agent(agent_kind));
    submit.settle = SUBMIT_DELAY;
    pane.scroll_to_end();
    // An agent that has just ended has nobody left to read the prompt.
    let _ = pane.write(&[PaneWrite::new(trimmed.replace('\n', "\x1b\r")), submit]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell_pane::spawn_shell_pane;
    use crate::shell_pane::tests::wait_for_text;

    #[test]
    fn submit_key_uses_enter_for_claude_and_tab_for_codex() {
        assert_eq!(submit_key_for_agent(AgentKind::Claude), vec![b'\r']);
        assert_eq!(submit_key_for_agent(AgentKind::Codex), vec![b'\t']);
    }

    /// A prompt must be *submitted*, not just typed. We run a child that blocks
    /// on `read` (which only returns once a newline arrives) and echoes a
    /// marker; the marker appears only if the deferred Enter was delivered.
    #[test]
    fn send_prompt_submits_with_a_deferred_enter() {
        let directory = tempfile::tempdir().unwrap();
        let command = "printf ready; read line; printf 'GOT:%s\\n' \"$line\"";
        let mut pane = spawn_shell_pane(command, directory.path()).unwrap();
        wait_for_text(&pane, "ready");

        send_prompt_to_pty(&mut pane, "hello", AgentKind::Claude);

        wait_for_text(&pane, "GOT:hello");
    }
}
```

Replace all of `apps/difit-wrapper/src/tui/app/log.rs` with:

```rust
//! dif's own lines in the panes, in the style of their role.

use avandar_tui_kit::pty::Pane;
use avandar_tui_kit::widgets::style::theme::{Role, Theme};
use ratatui::text::{Line, Text};

use super::App;

impl App {
    /// Write `text` to the log view, below an empty row.
    pub(crate) fn log(&mut self, role: Role, text: &str) {
        write_log(&mut self.difit, &self.theme, role, text);
    }

    /// Write `text` to the log view, right below the line before it.
    pub(crate) fn log_below(&mut self, role: Role, text: &str) {
        let line = Line::styled(text, self.theme.style(role));
        self.difit.write_to_screen(&Text::from(line));
    }

    /// Say in the log view that dif could not end `program`, or cannot tell.
    pub(crate) fn report_failed_end(&mut self, program: &str, error: impl Into<anyhow::Error>) {
        let failure = format!("[dif] Could not end {program}: {:#}", error.into());
        self.log_below(Role::Error, &failure);
    }
}

/// Write `text` to `pane`, below an empty row.
pub fn write_log(pane: &mut Pane, theme: &Theme, role: Role, text: &str) {
    let line = Line::styled(text, theme.style(role));
    pane.write_to_screen(&Text::from(vec![Line::default(), line]));
}
```

- [ ] **Step 6: Hold, restart and scroll the panes**

A shutdown that fails is reported in the log view. The start that follows it
refuses while anything of the program before is alive, so the two never run side
by side. A start that fails is reported in the log view too, because the agent's
pane then shows that its session has ended. An agent that ended is not started
again, by `Ctrl+N` or by a review, so the function that started one for a review
goes.

In `apps/difit-wrapper/src/tui/app/mod.rs`, delete:

```rust
use crate::pty_pane::PtyPane;
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
use avandar_tui_kit::mouse::{HitAreas, MouseController};
```

with:

```rust
use avandar_tui_kit::mouse::{HitAreas, MouseController};
use avandar_tui_kit::pty::Pane;
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
    pub difit: PtyPane,
    /// The LLM session on the right; `None` once it exits.
    pub llm: Option<PtyPane>,
```

with:

```rust
    pub difit: Pane,
    /// The LLM session on the right. The pane stays when the session ends.
    pub llm: Pane,
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust

use avandar_tui_kit::tasks::Watch;
```

with:

```rust

use avandar_tui_kit::pty::{PaneStatus, PtyError};
use avandar_tui_kit::tasks::Watch;
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
use crate::pty_pane::PtyPane;
use crate::tui::change_alert::{change_alert_for, change_author};
use crate::tui::keymap::send_prompt_to_pty;
```

with:

```rust
use crate::shell_pane::shell_command;
use crate::tui::change_alert::{change_alert_for, change_author};
use crate::tui::keymap::send_prompt_to_pty;
use crate::tui::mouse::Target;
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
    pub(crate) fn write_runtime_meta(&self) {
```

with:

```rust
    pub(crate) fn write_runtime_meta(&mut self) {
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
    pub(crate) fn log_launch_notices(&self) {
        if let StorageStatus::Disabled(reason) = &self.storage.status {
            self.log(Role::Error, &format!(
                "[dif] Review state is disabled for this session ({reason}). Comments, viewed files, and private files are not saved, and comments are not sent to the LLM."
            ));
```

with:

```rust
    pub(crate) fn log_launch_notices(&mut self) {
        if let StorageStatus::Disabled(reason) = &self.storage.status {
            let notice = format!(
                "[dif] Review state is disabled for this session ({reason}). Comments, viewed files, and private files are not saved, and comments are not sent to the LLM."
            );
            self.log(Role::Error, &notice);
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
    pub(crate) fn dismiss_changed_viewed(&self) -> bool {
```

with:

```rust
    pub(crate) fn dismiss_changed_viewed(&mut self) -> bool {
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
    /// Whether the LLM pane is present and its child still running.
    #[must_use]
    pub fn llm_alive(&self) -> bool {
        self.llm.as_ref().is_some_and(PtyPane::is_alive)
    }

    /// Drop the LLM pane if its child has exited (called each tick so the
    /// draw layer can show the "ended" placeholder).
    pub fn reap_llm(&mut self) {
        if self.llm.as_ref().is_some_and(|p| !p.is_alive()) {
            self.llm = None;
        }
```

with:

```rust
    /// Whether the LLM session is running, as far as the system can say.
    #[must_use]
    pub fn llm_alive(&self) -> bool {
        matches!(
            self.llm.status(),
            Some(PaneStatus::Running | PaneStatus::Unknown)
        )
    }

    /// Type `prompt` into the LLM pane while its session runs, and credit the
    /// next code changes to it.
    pub(crate) fn type_prompt(&mut self, prompt: &str) {
        if self.llm_alive() {
            send_prompt_to_pty(&mut self.llm, prompt, self.agent_kind);
            self.last_inject_at = Some(Instant::now());
        }
    }

    /// End the LLM session and run `command` in its pane, which keeps its size
    /// and what it showed. A mouse gesture of the old session ends with it.
    pub(crate) fn restart_llm(&mut self, command: &str) -> Result<(), PtyError> {
        self.mouse.forget_target(&Target::Agent);
        if let Err(error) = self.llm.shutdown() {
            let session = format!("the old {} session", self.agent_kind.label());
            self.report_failed_end(&session, error);
        }
        // The start refuses while anything of the old session is left.
        self.llm.spawn(&shell_command(command, &self.repo_root))
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
        let Some(llm) = self.llm.as_ref().filter(|p| p.is_alive()) else {
            return;
        };
```

with:

```rust
        if !self.llm_alive() {
            return;
        }
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, delete:

```rust
        if !prompts.is_empty() {
            self.last_inject_at = Some(Instant::now());
        }
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
            send_prompt_to_pty(llm, &prompt, self.agent_kind);
```

with:

```rust
            self.type_prompt(&prompt);
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, delete:

```rust

use std::time::Instant;
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
use crate::tui::keymap::send_prompt_to_pty;
use crate::tui::mouse::Target;
```

with:

```rust
use crate::shell_pane::shell_command;
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
use super::log::{write_log, write_log_below};
```

with:

```rust
use super::log::write_log;
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
        let Some(llm) = self.llm.as_ref().filter(|p| p.is_alive()) else {
```

with:

```rust
        if !self.llm_alive() {
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
            return;
        };
        self.log(
```

with:

```rust
            return;
        }
        self.log(
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
        send_prompt_to_pty(llm, &resolve_prompt(&files), self.agent_kind);
        self.last_inject_at = Some(Instant::now());
```

with:

```rust
        self.type_prompt(&resolve_prompt(&files));
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
        if let Some(llm) = self.llm.as_ref().filter(|p| p.is_alive()) {
            send_prompt_to_pty(llm, &self.prompts.regenerate_guide(), self.agent_kind);
            self.last_inject_at = Some(Instant::now());
        }
```

with:

```rust
        self.type_prompt(&self.prompts.regenerate_guide());
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
        if let Some(llm) = self.llm.as_ref().filter(|pane| pane.is_alive()) {
            send_prompt_to_pty(llm, &self.prompts.critique(), self.agent_kind);
            self.last_inject_at = Some(Instant::now());
        }
```

with:

```rust
        self.type_prompt(&self.prompts.critique());
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
    /// with it). So instead we kill the running child and respawn the
    /// pane with the orientation prompt from [`fresh_llm_command`]. The pane
    /// keeps its size and scrollback. Initial launch and resume start idle.
    pub fn new_llm_session(&mut self) {
        let Some(llm) = self.llm.as_mut() else {
            return;
        };
        let label = self.agent_kind.label();
        let starting = format!("[dif] Starting a new {label} session...");
        write_log(llm, &self.theme, Role::Warning, &starting);
        self.mouse.forget_target(&Target::Agent);
        llm.kill_child();
```

with:

```rust
    /// with it). So instead the running child is ended and the pane starts
    /// again with the orientation prompt from [`fresh_llm_command`]. The pane
    /// keeps its size and scrollback. Initial launch and resume start idle, and
    /// a session that has ended stays ended.
    pub fn new_llm_session(&mut self) {
        if !self.llm_alive() {
            return;
        }
        let label = self.agent_kind.label();
        let starting = format!("[dif] Starting a new {label} session...");
        write_log(&mut self.llm, &self.theme, Role::Warning, &starting);
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
        if let Err(e) = llm.respawn_shell_command_with_env(&command, &[], &self.repo_root) {
            let failure = format!("[dif] Failed to start a new {label} session: {e}");
            write_log_below(llm, &self.theme, Role::Error, &failure);
```

with:

```rust
        if let Err(error) = self.restart_llm(&command) {
            let failure = format!("[dif] Failed to start a new {label} session: {error}");
            self.log(Role::Error, &failure);
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
        self.difit.kill_child();
```

with:

```rust
        // The start below refuses while anything of it is left.
        if let Err(error) = self.difit.shutdown() {
            self.report_failed_end("difit", error);
        }
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
        if let Err(e) = self
            .difit
            .respawn_shell_command_with_env(&command, &[], &self.repo_root)
        {
            self.log_below(
                Role::Error,
                &format!("[dif] Failed to refresh the diff: {e}"),
            );
```

with:

```rust
        let started = self.difit.spawn(&shell_command(&command, &self.repo_root));
        if let Err(error) = started {
            let failure = format!("[dif] Failed to refresh the diff: {error}");
            self.log_below(Role::Error, &failure);
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
    pub fn resync_with_github(&self) {
```

with:

```rust
    pub fn resync_with_github(&mut self) {
```

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust
use crate::pty_pane::PtyPane;
```

with:

```rust
use avandar_tui_kit::pty::Pane;

```

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust
    /// The PTY behind `panel`, if it exists.
    pub(super) const fn pane_for(&self, panel: Panel) -> Option<&PtyPane> {
        match panel {
            Panel::Difit => Some(&self.difit),
            Panel::Llm => self.llm.as_ref(),
        }
    }

    /// The pane currently focused, if it exists.
    const fn focused_pane(&self) -> Option<&PtyPane> {
        self.pane_for(self.focus)
```

with:

```rust
    /// The terminal pane behind `panel`.
    pub(super) const fn pane_for(&mut self, panel: Panel) -> &mut Pane {
        match panel {
            Panel::Difit => &mut self.difit,
            Panel::Llm => &mut self.llm,
        }
```

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust
        } else if let Some(pane) = self.pane_for(panel) {
            pane.scroll_up(num_rows);
```

with:

```rust
        } else {
            let rows = i32::try_from(num_rows).unwrap_or(i32::MAX);
            self.pane_for(panel).scroll_by(-rows);
```

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust
        } else if let Some(pane) = self.pane_for(panel) {
            pane.scroll_down(num_rows);
```

with:

```rust
        } else {
            let rows = i32::try_from(num_rows).unwrap_or(i32::MAX);
            self.pane_for(panel).scroll_by(rows);
```

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust
        } else if let Some(pane) = self.focused_pane() {
            let step = half_page_step(pane.rows);
            if up {
                pane.scroll_up(step);
            } else {
                pane.scroll_down(step);
```

with:

```rust
        } else {
            let step = half_page_step(self.pane_for(self.focus).size().height);
            if up {
                self.scroll_focused_up(step);
            } else {
                self.scroll_focused_down(step);
```

In `apps/difit-wrapper/src/tui/start_review/control.rs`, delete:

```rust
use std::time::Instant;

```

In `apps/difit-wrapper/src/tui/start_review/control.rs`, replace:

```rust
use crate::tui::app::log::{write_log, write_log_below};
use crate::tui::keymap::send_prompt_to_pty;
use crate::tui::mouse::Target;
use crate::tui::startup::fresh_llm_command_with_prompt;
```

with:

```rust
use crate::tui::app::log::write_log;
```

In `apps/difit-wrapper/src/tui/start_review/control.rs`, replace:

```rust
        if let Some(llm) = self.llm.as_ref().filter(|pane| pane.is_alive()) {
            write_log(
                llm,
                &self.theme,
                Role::Info,
                "[dif] Starting a diff review...",
            );
            send_prompt_to_pty(llm, &prompt, self.agent_kind);
            self.last_inject_at = Some(Instant::now());
        } else {
            self.respawn_llm_with_prompt(&prompt);
        }
    }

    /// Respawn the LLM pane on a fresh session seeded with `prompt`.
    ///
    /// The pane guard comes first on purpose: minting the command persists a new
    /// session id, so building it before knowing there is a pane to respawn
    /// would overwrite the saved id with one no process ever uses, and silently
    /// drop the selected action. With no pane at all there is nothing to do but
    /// say so in the difit log, which is the only surface left.
    fn respawn_llm_with_prompt(&mut self, prompt: &str) {
        if self.llm.is_none() {
```

with:

```rust
        if !self.llm_alive() {
```

In `apps/difit-wrapper/src/tui/start_review/control.rs`, replace:

```rust
        let command = fresh_llm_command_with_prompt(
            &self.repo_root,
            self.session_id_path.as_deref(),
            self.agent_kind,
            &self.llm_cmd,
            Some(prompt),
        );
        let Some(llm) = self.llm.as_mut() else {
            return;
        };
        self.mouse.forget_target(&Target::Agent);
        if let Err(e) = llm.respawn_shell_command_with_env(&command, &[], &self.repo_root) {
            let failure = format!("[dif] Failed to start the review session: {e}");
            write_log_below(llm, &self.theme, Role::Error, &failure);
        } else {
            self.last_inject_at = Some(Instant::now());
        }
```

with:

```rust
        let starting = "[dif] Starting a diff review...";
        write_log(&mut self.llm, &self.theme, Role::Info, starting);
        self.type_prompt(&prompt);
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
use anyhow::Result;
```

with:

```rust
use anyhow::Result;
use avandar_tui_kit::pty::Pane;
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, delete:

```rust
use crate::pty_pane::PtyPane;
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
use llm_command::spawn_llm;
pub(crate) use llm_command::{fresh_llm_command, fresh_llm_command_with_prompt};
use surface::start_launch_surface;

/// Placeholder PTY size; the first draw resizes both panes to the real layout.
const INITIAL_ROWS: u16 = 24;
/// Placeholder PTY columns.
const INITIAL_COLS: u16 = 80;
```

with:

```rust
pub(crate) use llm_command::fresh_llm_command;
use llm_command::spawn_llm;
use surface::start_launch_surface;
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
    difit: PtyPane,
```

with:

```rust
    difit: Pane,
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
    let app = create_app(target, surface, panes);
```

with:

```rust
    let mut app = create_app(target, surface, panes);
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
    llm: Option<PtyPane>,
```

with:

```rust
    llm: Pane,
```

In `apps/difit-wrapper/src/tui/startup/surface.rs`, replace:

```rust
use super::{INITIAL_COLS, INITIAL_ROWS, LaunchSurface, LaunchTarget};
```

with:

```rust
use super::{LaunchSurface, LaunchTarget};
```

In `apps/difit-wrapper/src/tui/startup/surface.rs`, delete:

```rust
        INITIAL_ROWS,
        INITIAL_COLS,
```

In `apps/difit-wrapper/src/tui/startup/llm_command.rs`, replace:

```rust
use crate::inject::prompt::orientation_prompt;
use crate::pty_pane::PtyPane;
use crate::session::{self, AgentKind, Plan};
use crate::viewer_state::llm_session::{read_session_id, write_session_id};

use super::{INITIAL_COLS, INITIAL_ROWS};

/// Spawn the LLM pane, resuming the saved session when possible.
```

with:

```rust
use avandar_tui_kit::pty::Pane;

use crate::inject::prompt::orientation_prompt;
use crate::session::{self, AgentKind, Plan};
use crate::shell_pane::{create_pane, shell_command};
use crate::viewer_state::llm_session::{read_session_id, write_session_id};

/// Spawn the LLM pane, resuming the saved session when possible. A pane whose
/// command could not start says that the session has ended.
```

In `apps/difit-wrapper/src/tui/startup/llm_command.rs`, replace:

```rust
) -> Option<PtyPane> {
```

with:

```rust
) -> Pane {
```

In `apps/difit-wrapper/src/tui/startup/llm_command.rs`, replace:

```rust
    PtyPane::spawn_shell_command_with_env(&command, &[], repo_root, INITIAL_ROWS, INITIAL_COLS).ok()
```

with:

```rust
    let mut pane = create_pane();
    let _ = pane.spawn(&shell_command(&command, repo_root));
    pane
```

In `apps/difit-wrapper/src/tui/startup/llm_command.rs`, replace:

```rust
pub fn fresh_llm_command_with_prompt(
```

with:

```rust
fn fresh_llm_command_with_prompt(
```

- [ ] **Step 7: Select in the panes**

An agent that ended is no surface: its text is no longer drawn.

In `apps/difit-wrapper/src/tui/app/select.rs`, replace:

```rust
    HighlightRects, HitAreas, MouseController, MouseOutcome, MouseReport, SurfaceSet, Vt100Surface,
};
```

with:

```rust
    HighlightRects, HitAreas, MouseController, MouseOutcome, MouseReport, SurfaceSet,
};
use avandar_tui_kit::pty::PaneWrite;
```

In `apps/difit-wrapper/src/tui/app/select.rs`, replace:

```rust
use surfaces::{LogSurface, MarkdownSurface, PaneSurfaces};
```

with:

```rust
use surfaces::{MarkdownSurface, PaneSurfaces};
```

In `apps/difit-wrapper/src/tui/app/select.rs`, replace:

```rust
                if let Some(pane) = &self.llm {
                    pane.send(bytes);
                }
```

with:

```rust
                // An agent that has just ended has no use for the bytes.
                let _ = self.llm.write(&[PaneWrite::new(bytes)]);
```

In `apps/difit-wrapper/src/tui/app/select.rs`, replace:

```rust
        let mut agent = self.llm.as_ref().and_then(|pane| pane.parser.write().ok());
        let mut log = (self.active_diff_view == MainDiffView::Log)
            .then(|| self.difit.parser.write().ok())
            .flatten();
```

with:

```rust
        let is_agent_shown = self.llm_alive();
        let is_log_shown = self.active_diff_view == MainDiffView::Log;
```

In `apps/difit-wrapper/src/tui/app/select.rs`, replace:

```rust
            agent: agent
                .as_mut()
                .map(|parser| Vt100Surface::new(parser.screen_mut())),
            log: log
                .as_mut()
                .map(|parser| LogSurface(Vt100Surface::new(parser.screen_mut()))),
```

with:

```rust
            agent: is_agent_shown.then(|| self.llm.surface()),
            log: is_log_shown.then(|| self.difit.surface().selection_only()),
```

In `apps/difit-wrapper/src/tui/app/select.rs`, replace:

```rust
        let result = f(&mut self.mouse, &self.hit_areas, &mut surfaces);
        drop(agent);
        drop(log);
        result
```

with:

```rust
        f(&mut self.mouse, &self.hit_areas, &mut surfaces)
```

In `apps/difit-wrapper/src/tui/app/select/surfaces.rs`, replace:

```rust
    Vt100Surface, WordCharacters,
};
```

with:

```rust
    WordCharacters,
};
use avandar_tui_kit::pty::PaneSurface;
```

In `apps/difit-wrapper/src/tui/app/select/surfaces.rs`, replace:

```rust
    pub(super) agent: Option<Vt100Surface<'a>>,
    pub(super) log: Option<LogSurface<'a>>,
```

with:

```rust
    pub(super) agent: Option<PaneSurface<'a>>,
    pub(super) log: Option<PaneSurface<'a>>,
```

In `apps/difit-wrapper/src/tui/app/select/surfaces.rs`, delete:

```rust
    }
}

/// The log shares PTY selection behavior and leaves input routing to dif.
pub(super) struct LogSurface<'a>(pub(super) Vt100Surface<'a>);

impl SelectableSurface for LogSurface<'_> {
    fn origin(&self) -> ContentPoint {
        self.0.origin()
    }

    fn line_bounds(&self) -> RangeInclusive<i64> {
        self.0.line_bounds()
    }

    fn character_at(&mut self, point: ContentPoint) -> ContentRange {
        self.0.character_at(point)
    }

    fn word_at(
        &mut self,
        point: ContentPoint,
        word_characters: &WordCharacters,
    ) -> Option<ContentRange> {
        self.0.word_at(point, word_characters)
    }

    fn line_at(&mut self, line: i64) -> ContentRange {
        self.0.line_at(line)
    }

    fn text(&mut self, range: ContentRange) -> String {
        self.0.text(range)
    }

    fn scroll_by(&mut self, rows: i32) -> i32 {
        self.0.scroll_by(rows)
```

- [ ] **Step 8: Draw the panes and send them keys**

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
//! `vt100` console via `tui-term`; markdown-backed views render the test plan
//! or diff guide through [`super::markdown`]. The agent pane is its own PTY.
```

with:

```rust
//! console; markdown-backed views render the test plan or diff guide through
//! [`super::markdown`]. The agent pane is a terminal pane of its own.
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust

use avandar_tui_kit::widgets::style::theme::{Role, Theme};
```

with:

```rust

use avandar_tui_kit::pty::{Pane, PaneView, PaneViewState};
use avandar_tui_kit::widgets::style::theme::{Role, Theme};
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};
use tui_term::widget::PseudoTerminal;

use crate::pty_pane::PtyPane;
```

with:

```rust
use ratatui::widgets::{Block, Borders, Paragraph};

```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
const NOTICE_TTL: Duration = Duration::from_secs(3);
```

with:

```rust
const NOTICE_TTL: Duration = Duration::from_secs(3);

/// Drawn in the agent pane when no session runs in it.
const SESSION_ENDED: &str = "\n  The LLM session has ended.\n  Press ^Q to quit dif.";
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
        MainDiffView::Log => draw_log_view(f, rows[2], &mut app.difit, focused),
```

with:

```rust
        MainDiffView::Log => {
            fit_pane(&mut app.difit, rows[2]);
            draw_pane(f, rows[2], PaneView::new(&app.difit).focused(focused));
        }
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
/// The log view: difit's `vt100` screen, resized to its area.
fn draw_log_view(f: &mut Frame, area: Rect, pane: &mut PtyPane, focused: bool) {
    if area.height == 0 || area.width == 0 {
        return;
    }
    pane.resize(area.height, area.width);
    if let Ok(parser) = pane.parser.read() {
        let screen = parser.screen();
        f.render_widget(PseudoTerminal::new(screen), area);
        if focused && pane.is_alive() && !screen.hide_cursor() {
            let (row, col) = screen.cursor_position();
            f.set_cursor_position((area.x.saturating_add(col), area.y.saturating_add(row)));
        }
```

with:

```rust
/// Give `pane` the size of the area it is drawn in, unless none of it shows.
fn fit_pane(pane: &mut Pane, area: Rect) {
    if !area.is_empty() {
        // A child that could not be told keeps drawing for its last size.
        let _ = pane.resize(area.as_size());
    }
}

/// Draw a terminal pane, with the real cursor where its child has it.
fn draw_pane(f: &mut Frame, area: Rect, view: PaneView<'_>) {
    let mut state = PaneViewState::default();
    f.render_stateful_widget(view, area, &mut state);
    if let Some(position) = state.cursor() {
        f.set_cursor_position(position);
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
    let theme = app.theme;
    let focused = app.focus == Panel::Llm;
    if let Some(llm) = app.llm.as_mut() {
        let title = llm_title(app.agent_kind);
        let block = bordered(&title, focused, &theme);
        let content = render_pane(f, area, block, llm, focused);
        app.hit_areas.push(content, Target::Agent);
    } else {
        let title = llm_session_ended_title(app.agent_kind);
        let block = bordered(&title, focused, &theme);
        f.render_widget(
            Paragraph::new("\n  The LLM session has ended.\n  Press ^Q to quit dif.")
                .block(block)
                .wrap(Wrap { trim: false }),
            area,
        );
```

with:

```rust
    let focused = app.focus == Panel::Llm;
    let is_alive = app.llm_alive();
    let title = if is_alive {
        llm_title(app.agent_kind)
    } else {
        llm_session_ended_title(app.agent_kind)
    };
    let block = bordered(&title, focused, &app.theme);
    let content = block.inner(area);
    f.render_widget(block, area);
    fit_pane(&mut app.llm, content);
    let view = PaneView::new(&app.llm)
        .focused(focused)
        .dormant_text(SESSION_ENDED)
        .ended_text(SESSION_ENDED);
    draw_pane(f, content, view);
    if is_alive {
        app.hit_areas.push(content, Target::Agent);
```

In `apps/difit-wrapper/src/tui/draw.rs`, delete:

```rust
}

/// Render one PTY pane inside a bordered block, resizing the PTY to fit.
/// Returns the terminal's area inside the border.
fn render_pane(
    f: &mut Frame,
    area: Rect,
    block: Block<'_>,
    pane: &mut PtyPane,
    focused: bool,
) -> Rect {
    let inner = block.inner(area);
    f.render_widget(block, area);
    draw_log_view(f, inner, pane, focused);
    inner
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, delete:

```rust
use super::keymap::key_to_bytes;
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, delete:

```rust
        app.reap_llm();
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, replace:

```rust
/// Forward a keystroke to the live LLM pane, snapping it to the live tail.
fn forward_to_llm(app: &App, k: &KeyEvent) {
    let Some(llm) = app.llm.as_ref() else {
        return;
    };
    if let Some(bytes) = key_to_bytes(k) {
        llm.scroll_to_bottom();
        llm.send(bytes);
    }
```

with:

```rust
/// Forward a keystroke to the LLM session, snapping its pane to the live tail.
fn forward_to_llm(app: &mut App, k: &KeyEvent) {
    // Once the session has ended there is nobody to type to.
    let _ = app.llm.write_key(k);
```

- [ ] **Step 9: Run the tests**

Run:

```sh
cargo test --lib
cargo test --test protocol_git_addressing --test difit_bridge_live
```

Expected: PASS, 621 tests in the library, 139 of them in `tui::`. Then 9
in the first file and 6 in the second. `Cargo.lock` no longer lists `tui-term`
and `vt100` under `dif`.

- [ ] **Step 10: Commit**

```sh
git add -A Cargo.toml Cargo.lock src tests
git commit -m "feat(difit-wrapper): run both panes with avandar-tui-kit"
```

### Task 3: Keys and pastes

**Files:** `src/tui/app/typing_tests.rs`, `src/tui/app/select_tests.rs`,
`src/tui/terminal_tests.rs`, `src/tui/terminal.rs`, `src/tui/event_loop.rs`

- [ ] **Step 1: Write the failing tests**

Create `apps/difit-wrapper/src/tui/app/typing_tests.rs`:

```rust
//! What a person types and pastes, and who gets it.

use std::time::Instant;

use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};

use super::forwarding::{take_agent_input, with_recording_agent};
use super::{App, Panel, frame};
use crate::tui::event_loop::dispatch_input;
use crate::tui::main_diff_view::MainDiffView;
use crate::tui::start_review::StartReviewModal;

/// Has the agent's terminal mark pastes.
const PASTE_MODE: &str = "\\033[?2004h";

fn send(app: &mut App, event: &Event) {
    dispatch_input(app, event, Instant::now(), &mut |_| {
        panic!("typing must not copy")
    });
}

#[test]
fn a_paste_of_several_lines_reaches_the_agent_as_one_paste() {
    let (dir, mut app) = with_recording_agent(PASTE_MODE);

    send(&mut app, &Event::Paste("one\ntwo\n".into()));

    assert_eq!(
        take_agent_input(&mut app, &dir.path().join("input")),
        b"\x1b[200~one\rtwo\r\x1b[201~"
    );
}

/// What an agent that asked its terminal for `modes` is sent for these keys.
fn type_keys(modes: &str, keys: &[(KeyCode, KeyModifiers)]) -> Vec<u8> {
    let (dir, mut app) = with_recording_agent(modes);
    for (code, modifiers) in keys {
        send(&mut app, &Event::Key(KeyEvent::new(*code, *modifiers)));
    }
    take_agent_input(&mut app, &dir.path().join("input"))
}

#[test]
fn function_keys_and_modified_arrows_reach_the_agent() {
    let keys = [
        (KeyCode::F(5), KeyModifiers::NONE),
        (KeyCode::Right, KeyModifiers::CONTROL),
        (KeyCode::Up, KeyModifiers::SHIFT),
        (KeyCode::Char('x'), KeyModifiers::NONE),
    ];
    assert_eq!(type_keys("", &keys), b"\x1b[15~\x1b[1;5C\x1b[1;2Ax");
}

#[test]
fn insert_and_control_with_other_characters_than_letters_reach_the_agent() {
    let control = |character| (KeyCode::Char(character), KeyModifiers::CONTROL);
    let keys = [
        (KeyCode::Insert, KeyModifiers::NONE),
        control(' '),
        control('\\'),
        control(']'),
        control('_'),
        control('a'),
    ];
    assert_eq!(type_keys("", &keys), b"\x1b[2~\x00\x1c\x1d\x1f\x01");
}

#[test]
fn arrows_have_the_bytes_that_the_agent_asked_its_terminal_for() {
    let keys = [
        (KeyCode::Up, KeyModifiers::NONE),
        (KeyCode::Left, KeyModifiers::NONE),
    ];
    assert_eq!(type_keys("", &keys), b"\x1b[A\x1b[D");
    assert_eq!(type_keys("\\033[?1h", &keys), b"\x1bOA\x1bOD");
}

#[test]
fn the_shortcuts_of_dif_do_not_reach_the_agent() {
    let (dir, mut app) = with_recording_agent("");
    let mut press = |code, modifiers| {
        send(&mut app, &Event::Key(KeyEvent::new(code, modifiers)));
    };
    for opened_with in [
        (KeyCode::Char('p'), KeyModifiers::CONTROL),
        (KeyCode::Char('s'), KeyModifiers::ALT),
    ] {
        press(opened_with.0, opened_with.1);
        press(KeyCode::Esc, KeyModifiers::NONE);
    }
    for character in ['h', 'l', 'u', 'd', 'j', 'k'] {
        press(KeyCode::Char(character), KeyModifiers::ALT);
    }
    for character in ['s', 'q'] {
        press(KeyCode::Char(character), KeyModifiers::CONTROL);
    }
    assert!(app.should_quit);
    assert_eq!(take_agent_input(&mut app, &dir.path().join("input")), b"");
}

#[test]
fn a_paste_goes_to_the_filter_of_the_open_palette_without_its_controls() {
    let (dir, mut app) = with_recording_agent(PASTE_MODE);
    for panel in [Panel::Llm, Panel::Difit] {
        app.focus = panel;
        app.open_palette();
        send(
            &mut app,
            &Event::Paste("Sel\x1bect\r\n\ttext\x7f\u{9b}".into()),
        );
        assert_eq!(app.palette.as_ref().unwrap().filter(), "Selecttext");
        app.close_palette();
    }
    assert_eq!(take_agent_input(&mut app, &dir.path().join("input")), b"");
}

#[test]
fn a_paste_goes_nowhere_while_something_else_has_the_keyboard() {
    let (dir, mut app) = with_recording_agent(PASTE_MODE);
    let paste = Event::Paste("jjj\ny".into());

    app.toggle_help();
    send(&mut app, &paste);
    assert!(app.help_open);
    app.close_help();

    app.start_review = Some(StartReviewModal::new(&app.prompts, ".".into()));
    send(&mut app, &paste);
    assert!(app.start_review_open());
    app.start_review = None;

    app.select_text();
    send(&mut app, &paste);
    assert!(app.mouse.select_mode_target().is_some());
    send(&mut app, &Event::Key(KeyCode::Esc.into()));
    assert!(app.mouse.select_mode_target().is_none());

    app.focus_difit();
    for view in [
        MainDiffView::Log,
        MainDiffView::Guide,
        MainDiffView::TestPlan,
    ] {
        app.set_main_view(view);
        let before = frame(&mut app);
        send(&mut app, &paste);
        let after = frame(&mut app);
        assert_eq!(after.backend(), before.backend(), "{view:?}");
    }
    assert_eq!(app.focus, Panel::Difit);
    assert_eq!(take_agent_input(&mut app, &dir.path().join("input")), b"");
}
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, after:

```rust
mod forwarding;
```

add:

```rust
#[path = "typing_tests.rs"]
mod typing;
```

In `apps/difit-wrapper/src/tui/terminal_tests.rs`, replace:

```rust
        assert!(!output.contains("\x1b[?2004h"), "{scenario}: {output:?}");
```

with:

```rust
        let pastes = ["\x1b[?2004h", "\x1b[?2004l"].map(|mode| output.find(mode));
        assert!(pastes[0].is_some() && pastes[0] < pastes[1], "{output:?}");
```

- [ ] **Step 2: Run them**

Run:

```sh
cargo test --lib tui::
```

Expected: FAIL, 143 passed and 3 failed.
`a_paste_of_several_lines_reaches_the_agent_as_one_paste` has an empty `left`,
`a_paste_goes_to_the_filter_of_the_open_palette_without_its_controls` has
`left: ""` and `right: "Selecttext"`, and
`gives_the_terminal_back_on_normal_exit_error_and_panic` finds no
`\x1b[?2004h`. The four tests of keys pass already: the pane brought the keys in
Task 2. `a_paste_goes_nowhere_while_something_else_has_the_keyboard` passes too,
and keeps the next step from passing a paste on too widely.

- [ ] **Step 3: Ask for marked pastes and pass them on**

In `apps/difit-wrapper/src/tui/terminal.rs`, replace:

```rust
/// The whole screen with the mouse. Bracketed paste stays off: the agent pane
/// takes keys only, so a paste has to arrive as keys.
const SETTINGS: TerminalSettings = TerminalSettings::full_screen()
    .without_step(TerminalStep::Paste)
    .with_step(TerminalStep::Mouse);
```

with:

```rust
/// The whole screen with the mouse. A paste arrives in one piece.
const SETTINGS: TerminalSettings = TerminalSettings::full_screen().with_step(TerminalStep::Mouse);
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, replace:

```rust
//! keys only); the LLM pane receives full keyboard input. `Alt+H`/`Alt+L`
//! switch focus; `Ctrl+P` opens the command palette, `Ctrl+R` refreshes the
//! diff, `Ctrl+S` resyncs with GitHub, `Ctrl+N` starts a fresh LLM session,
//! and `Ctrl+Q` quits (all intercepted globally, so they never reach the LLM).
```

with:

```rust
//! keys only); the LLM pane receives full keyboard input and pastes.
//! `Alt+H`/`Alt+L` switch focus; `Ctrl+P` opens the command palette, `Ctrl+R`
//! refreshes the diff, `Ctrl+S` resyncs with GitHub, `Ctrl+N` starts a fresh LLM
//! session, and `Ctrl+Q` quits (all intercepted globally, so they never reach
//! the LLM).
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, delete:

```rust
    // Pasted text reaches the agent pane as keys, so keys are never joined.
    input.settings_mut().paste_burst = None;
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, replace:

```rust
    if !app.route_mouse(event, now, copy)
        && let Event::Key(key) = event
        && matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat)
    {
        handle_key(app, key);
```

with:

```rust
    if app.route_mouse(event, now, copy) {
        return;
    }
    match event {
        Event::Key(key) if matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat) => {
            handle_key(app, key);
        }
        Event::Paste(text) => handle_paste(app, text),
        _ => {}
    }
}

/// Give a paste to whatever takes typing: the filter of the open palette, which
/// has a single line, or the focused LLM session while nothing over it has the
/// keyboard. The log, the guide and the other dialogs ignore it.
fn handle_paste(app: &mut App, text: &str) {
    if let Some(palette) = app.palette.as_mut() {
        let characters = text.chars().filter(|character| !character.is_control());
        characters.for_each(|character| palette.append(character));
    } else if app.focus == Panel::Llm
        && !app.modal_open()
        && app.mouse.select_mode_target().is_none()
    {
        // Once the session has ended there is nobody to paste to.
        let _ = app.llm.write_paste(text);
```

- [ ] **Step 4: Run the tests**

Run:

```sh
cargo test --lib tui::
```

Expected: PASS, 146 tests.

- [ ] **Step 5: Commit**

```sh
git add src/tui
git commit -m "feat(difit-wrapper): pass a paste to the agent in one piece"
```

### Task 4: Leaving

**Files:** `src/tui/app/pane_tests.rs`, `src/tui/app/leaving_tests.rs`,
`src/tui/app/mod.rs`, `src/tui/app/review_surface.rs`, `src/tui/mod.rs`

- [ ] **Step 1: Write the failing tests**

In `apps/difit-wrapper/src/tui/app/pane_tests.rs`, replace:

```rust
use std::time::Instant;

use avandar_tui_kit::pty::Pane;
```

with:

```rust
use std::process::Command;
use std::time::Instant;

use avandar_tui_kit::pty::{Pane, PaneStatus};
```

In `apps/difit-wrapper/src/tui/app/pane_tests.rs`, replace:

```rust
    assert!(!app.llm_alive());
}
```

with:

```rust
    assert!(!app.llm_alive());
}

#[test]
fn closing_dif_reports_a_program_that_could_not_be_ended_and_ends_the_other() {
    let (_dir, mut app) = fixture();
    app.restart_llm(LEAVES_A_PROGRAM).unwrap();
    lose_child(&app.llm);

    let failure = app.end_panes().unwrap_err();

    assert!(failure.to_string().contains("ending the LLM session"));
    assert!(matches!(app.difit.status(), Some(PaneStatus::Exited(_))));
}

#[test]
fn closing_dif_ends_a_session_that_ignores_a_hang_up() {
    let (dir, mut app) = fixture();
    let command = "exec sh -c 'trap \"\" HUP TERM; echo stubborn; while :; do sleep 1; done'";
    app.llm = spawn_shell_pane(command, dir.path()).unwrap();
    wait_for_text(&app.llm, "stubborn");
    let [agent, difit] = [&app.llm, &app.difit].map(|pane| pane.child_pid().unwrap());

    app.end_panes().unwrap();

    for process in [agent, difit] {
        let status = Command::new("kill")
            .args(["-0", &process.to_string()])
            .output();
        assert!(!status.unwrap().status.success(), "{process} is alive");
    }
}
```

The order is read from a real terminal: two programs write to it when they are
told to end.

Create `apps/difit-wrapper/src/tui/app/leaving_tests.rs`:

```rust
//! What dif does with its two programs once the reviewer leaves.

use std::process::{Command, Stdio};

use super::select::tests::fixture;
use crate::shell_pane::spawn_shell_pane;
use crate::shell_pane::tests::wait_for_text;
use crate::tui::run_app;
use crate::tui::terminal_tests::{SCENARIO, run_on_terminal};

/// Leave dif at once. Both programs write to the terminal dif runs on when
/// they are told to end.
#[test]
fn leaving_child() {
    if std::env::var(SCENARIO).is_err() {
        return;
    }
    let (dir, mut app) = fixture();
    let terminal = Command::new("tty").stdin(Stdio::inherit()).output();
    let terminal = String::from_utf8(terminal.unwrap().stdout).unwrap();
    let command = |name| {
        let leave = format!("echo {name} told to end > {}; exit", terminal.trim());
        format!(
            "exec sh -c \"trap '{leave}' HUP TERM; echo started; while :; do sleep 0.05; done\""
        )
    };
    app.restart_llm(&command("agent")).unwrap();
    app.difit = spawn_shell_pane(&command("difit"), dir.path()).unwrap();
    for pane in [&app.llm, &app.difit] {
        wait_for_text(pane, "started");
    }
    app.quit();
    run_app(app).unwrap();
    println!("dif has ended");
}

#[test]
fn the_terminal_is_given_back_before_the_two_programs_end_one_after_the_other() {
    let output = run_on_terminal("tui::app::leaving_tests::leaving_child", "leaving");
    let mut searched = 0;
    for expected in [
        "\x1b[?1049h",
        "\x1b[?1049l",
        "agent told to end",
        "difit told to end",
        "dif has ended",
    ] {
        let found = output[searched..].find(expected);
        assert!(found.is_some(), "{expected:?} in {output:?}");
        searched += found.unwrap() + expected.len();
    }
}
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
mod cursor_tests;
```

with:

```rust
mod cursor_tests;
#[cfg(all(test, unix))]
mod leaving_tests;
```

- [ ] **Step 2: Run them**

Run:

```sh
cargo test --lib tui::
```

Expected: FAIL to compile, with
``no method named `end_panes` found for struct `app::App` `` and
``unresolved import `crate::tui::run_app` ``.

- [ ] **Step 3: End both panes once the terminal is given back**

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust

use avandar_tui_kit::widgets::style::theme::Role;
```

with:

```rust

use anyhow::{Context, Result};
use avandar_tui_kit::widgets::style::theme::Role;
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust

    /// "Resync with GitHub" (`Ctrl+S`): ask the poller's GitHub sync for a pull
```

with:

```rust

    /// End difit and the LLM session with everything they started, also a
    /// program that ignores being told that its terminal is gone.
    pub fn end_panes(&mut self) -> Result<()> {
        let session = self.llm.shutdown().context("ending the LLM session");
        let difit = self.difit.shutdown().context("ending difit");
        session.and(difit).map(drop)
    }

    /// "Resync with GitHub" (`Ctrl+S`): ask the poller's GitHub sync for a pull
```

In `apps/difit-wrapper/src/tui/mod.rs`, replace:

```rust
use crate::cli::Cli;

/// Launch the review and run the TUI to completion.
///
/// difit, the LLM session, and the poller are all torn down when the
/// returned [`App`](app::App) drops at the end of this function.
pub fn run(cli: &Cli) -> Result<()> {
    let mut app = startup::launch(cli)?;
    let result = terminal::with_terminal(|terminal| event_loop::run_event_loop(terminal, &mut app));
```

with:

```rust
use self::app::App;
use crate::cli::Cli;

/// Launch the review and run the TUI to completion, as [`run_app`] does.
pub fn run(cli: &Cli) -> Result<()> {
    run_app(startup::launch(cli)?)
}

/// Run the TUI on the terminal and give the terminal back, then end what runs
/// in the two panes, one after the other.
///
/// The poller stops when the [`App`] drops at the end of this.
fn run_app(mut app: App) -> Result<()> {
    let result = terminal::with_terminal(|terminal| event_loop::run_event_loop(terminal, &mut app));
    let ended = app.end_panes();
```

In `apps/difit-wrapper/src/tui/mod.rs`, replace:

```rust
    result
```

with:

```rust
    result.and(ended)
```

- [ ] **Step 4: Run the tests**

Run:

```sh
cargo test --lib tui::
```

Expected: PASS, 150 tests.

- [ ] **Step 5: Commit**

```sh
git add src/tui
git commit -m "feat(difit-wrapper): end what runs in the panes when dif closes"
```

### Task 5: Finish

**Files:** `docs/architecture.md`, `docs/features.md`, `docs/integrations.md`,
`docs/keybindings.md`, `docs/testing.md`, `AGENTS.md`

- [ ] **Step 1: Update the app's docs**

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
├── pty_pane.rs        PTY-backed pane parsed through vt100 (reused by both panes)
```

with:

```markdown
├── shell_pane.rs      a terminal pane that runs a command in the user's shell (used by both panes)
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
    └── keymap.rs      key→bytes encoder + prompt injection into the LLM pane
```

with:

```markdown
    └── keymap.rs      prompt injection into the LLM pane
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
one `MainDiffView` at a time: the **log view** (difit's `vt100` screen, or a
```

with:

```markdown
one `MainDiffView` at a time: the **log view** (difit's terminal, or a
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
The `ratatui-mouse` dependency handles gestures, text ranges, and
```

with:

```markdown
The toolkit's mouse controller handles gestures, text ranges, and
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
- **Wheel** scrolls the pane under the pointer (vt100 history for a PTY or
```

with:

```markdown
- **Wheel** scrolls the pane under the pointer (the history of a terminal or
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
  edge keeps scrolling, and release copies the selection. PTY copies join
  soft wraps and preserve the pane's scroll offset.
```

with:

```markdown
  edge keeps scrolling, and release copies the selection. Copies from a
  terminal join soft wraps, keep an emoji family whole, and preserve the
  pane's scroll offset.
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
- **Forward** sends pane-relative mouse bytes only to the agent's existing
  PTY input writer. Shift or Alt selects locally when that modifier reaches
  dif. The log uses the same vt100 selection adapter and stays read-only.
```

with:

```markdown
- **Forward** sends pane-relative mouse bytes only to the agent. Shift or Alt selects locally when that modifier reaches
  dif. The log is selected in the same way and stays read-only.
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
The terminal itself is held by a guard from `avandar-tui-term` (`terminal.rs`):
raw mode, the alternate screen, a hidden cursor and the mouse modes. It undoes
them in reverse order on a normal exit, after an input or draw error, and before
a panic on the drawing thread is reported. A panic on another thread keeps the
screen: its message lands on the frame, so the loop repaints everything and
names the thread in the statusline. Bracketed paste is off, because the agent
pane takes keys only.
```

with:

```markdown
The terminal itself is held by a guard from the toolkit (`terminal.rs`): raw
mode, the alternate screen, a hidden cursor, marked pastes and the mouse modes.
It undoes them in reverse order on a normal exit, after an input or draw error,
and before a panic on the drawing thread is reported. A panic on another thread keeps the
screen: its message lands on the frame, so the loop repaints everything and
names the thread in the statusline. A paste arrives in one piece. The filter of
an open palette takes it, or the focused agent, which gets it marked as a paste
when it asked for that. Everything else ignores it.
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
- **Per-pane reader/writer/waiter threads** - each `PtyPane` spawns three (PTY
  master → vt100 parser, mpsc channel → PTY master, child wait → exit status).
  Two panes (difit, LLM) → six. A "Refresh diff" respawns the difit pane: its
  old threads wind down and the new reader gets a fresh parser with the
  previous main screen and scrollback.
```

with:

```markdown
- **Per-pane reader/writer/waiter threads** - the toolkit's `Pane` has three for
  each child: its output, its input, and its end. Two panes (difit, LLM) → six.
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
The poller and the git watcher are `Watch`es of `avandar-tui-tasks`: one named
```

with:

```markdown
The poller and the git watcher are `Watch`es of the toolkit: one named
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
session" is an interrupt: it kills the running LLM child and respawns the
pane on a fresh session (via `startup::fresh_llm_command`) that auto-submits the
```

with:

```markdown
session" is an interrupt: it ends the running LLM child and starts the
pane again on a fresh session (via `startup::fresh_llm_command`) that auto-submits the
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
The "Refresh diff" action relaunches the difit server **in place**. `PtyPane`
gained two capabilities for this:

- `kill_child()` - signal the current child without tearing down the pane.
  Because the difit command is launched with `exec difit …`, the pane's tracked
  PID is difit itself, so the signal frees the port instead of orphaning a
  server behind the wrapper shell.
- `respawn_shell_command_with_env()` - start a new PTY and parser. Once the
  new handles are ready, move the screen under the old parser's write lock,
  leave the alternate screen if active, and reset input modes to their
  defaults before starting the new reader. The main screen and its
  scrollback survive. Late bytes from the old PTY stay in its own parser.
  Both agent restart paths also forget the controller's agent target so a
  held button cannot send a release to the new process.

`App::restart_difit` orchestrates: write a `[dif]` status line into the pane,
kill difit, `server::wait_until_port_free` (so the relaunch rebinds the same
port rather than letting difit auto-reassign), then respawn with the same
```

with:

```markdown
The "Refresh diff" action relaunches the difit server **in place**, in the same
`Pane` of the toolkit:

- `shutdown()` ends the child and everything it left on its terminal: it hangs
  up, then asks, then kills, and says when something is still alive. difit is
  launched with `exec difit …`, so it is the child itself and frees its port.
- `spawn()` starts the next child below the output of the one before. The main
  screen and its scrollback survive, and the modes and late output of the old
  child do not reach the new one. It refuses while the old child is alive, so
  the two never run side by side.

`App::restart_llm` does the same for the agent and also forgets the mouse
controller's agent target, so a held button cannot send a release to the new
process. An end or a start that fails is reported in the log view. An agent that ended by
itself is not started again: its pane stays, and shows dif's words for an ended
session.

`App::restart_difit` orchestrates: write a `[dif]` status line into the pane,
end difit, `server::wait_until_port_free` (so the relaunch rebinds the same
port rather than letting difit auto-reassign), then start it with the same
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
## Dependencies

Matches the sibling crates (ratatui, tui-term, vt100, portable-pty, crossterm,
anyhow, clap, serde/serde_json, chrono, uuid) plus these additions:

- `avandar-tui-term`, `avandar-tui-widgets`, `avandar-tui-tasks` and
  `ratatui-mouse` come from one commit of
  [avandar-tui-kit](https://github.com/AvandarLabs/avandar-tui-kit), pinned in
  `Cargo.toml` by its full SHA. The first takes the terminal and gives it back,
  handles panics, reads input and sets the clipboard. The second has the theme
  and measures text in terminal cells. The third runs the watchers and hands
  requests from one thread to another. The fourth turns mouse events into
  gestures and selections. The four pins move together.
```

with:

```markdown
## Leaving

`tui::run` gives the terminal back first and then calls `App::end_panes`, which
shuts the panes down, the agent first. Each shutdown has two seconds of stages:
it hangs up, asks, then kills, also what a shell put in a process group of its
own. Ending a program adds a little to them. What could not be ended is the error
dif exits with.

## Dependencies

Matches the sibling crates (ratatui, crossterm, anyhow, clap, serde/serde_json,
chrono, uuid) plus these additions:

- `avandar-tui-kit` is one commit of
  [the toolkit](https://github.com/AvandarLabs/avandar-tui-kit), pinned in
  `Cargo.toml` by its full SHA, with a feature for each part dif uses. `term`
  takes the terminal and gives it back, handles panics, reads input and sets the
  clipboard. `pty` runs the programs in the two panes and draws them. `mouse`
  turns mouse events into gestures and selections. `widgets` has the theme and
  measures text in terminal cells. `tasks` runs the watchers and hands requests
  from one thread to another.
- `portable-pty` is for tests only: the terminal tests read every byte dif
  writes to a terminal of its own.
```

In `apps/difit-wrapper/docs/architecture.md`, delete:

```markdown

`vt100` is held at 0.16: `tui-term` implements its `Screen` trait for one
`vt100` line, and 0.16 is the newest one it supports. Move to 0.18 once
`tui-term` does.
```

In `apps/difit-wrapper/docs/features.md`, replace:

```markdown
  its normal terminal UI when focused.
```

with:

```markdown
  its normal terminal UI when focused. A pasted text of several lines arrives as
  one paste. With the palette open, a paste goes into its filter instead, without
  control characters. Over the log, the guide, the test plan or a dialog it does
  nothing. When the session ends, the pane says so.
```

In `apps/difit-wrapper/docs/features.md`, replace:

```markdown
is an **interrupt**, not a queued message: `dif` kills the running LLM child
and respawns the pane on a brand-new session that auto-submits the
```

with:

```markdown
is an **interrupt**, not a queued message: `dif` ends the running LLM child
and starts the pane again on a brand-new session that auto-submits the
```

In `apps/difit-wrapper/docs/features.md`, replace:

```markdown
could sit unsent for minutes (and the follow-up prompt with it). Respawning
```

with:

```markdown
could sit unsent for minutes (and the follow-up prompt with it). It does nothing
once the session has ended. The new session
```

In `apps/difit-wrapper/docs/integrations.md`, replace:

```markdown
   `PtyPane::kill_child` (SIGKILL lands on difit thanks to `exec`), then
   `server::wait_until_port_free` so the port is released before rebinding.
3. It writes `[dif] Refreshing diff: starting difit…` and calls
   `PtyPane::respawn_shell_command_with_env`, which spawns the new difit into a
   fresh PTY. The new parser takes over the main screen and scrollback so
```

with:

```markdown
   `Pane::shutdown` (difit is the pane's child thanks to `exec`), then
   `server::wait_until_port_free` so the port is released before rebinding.
3. It writes `[dif] Refreshing diff: starting difit…` and calls
   `Pane::spawn`, which starts the new difit below the output of the old one, so
```

In `apps/difit-wrapper/docs/integrations.md`, replace:

```markdown
If its child has exited and the pane is available, the wrapper respawns it
with that prompt. `Ctrl+N` opens a new session with review orientation.
```

with:

```markdown
If the session has ended, nothing is started, and the log view says that no LLM
pane is running. `Ctrl+N` replaces a running session with a new one that opens
with review orientation. It does nothing once the session has ended.
```

In `apps/difit-wrapper/docs/keybindings.md`, replace:

```markdown
| `Ctrl+N` | start a fresh LLM session (interrupts: kills the running LLM and respawns it on a new session that auto-submits the review-orientation prompt; the palette's "New LLM session") |
```

with:

```markdown
| `Ctrl+N` | start a fresh LLM session (interrupts: ends the running LLM and starts a new session that auto-submits the review-orientation prompt; the palette's "New LLM session") |
```

In `apps/difit-wrapper/docs/keybindings.md`, replace:

```markdown
frontend. The cursor shows in the focused pane.
```

with:

```markdown
frontend: also function keys, `Insert`, modified arrows, `Ctrl` with `Space`, `\`,
`]` or `_`, and arrows in the form the frontend asked for. A paste of several
lines arrives as one paste. The cursor is in the focused pane while its program
runs, shows it and has it in view.
```

In `apps/difit-wrapper/docs/testing.md`, replace:

```markdown
  keyboard selection through the command palette without leaking keys.
```

with:

```markdown
  keyboard selection through the command palette without leaking keys. It also
  records function keys, `Insert`, modified arrows, arrows in application mode,
  `Ctrl` with other characters than letters and a paste of several lines. dif's
  own shortcuts never reach it, and neither does a paste for the palette,
  another view or a dialog.
```

In `apps/difit-wrapper/docs/testing.md`, replace:

```markdown
- `tui::terminal_tests`: a real PTY checks the full mouse reset sequence,
  cursor restore, alternate-screen exit, and raw-mode restore, in that order, on
  success, an input error, and a panic, and that bracketed paste stays off. A
```

with:

```markdown
- `tui::app::cursor_tests`: the cursor is in the focused pane while its program
  runs, shows it and has it in view. The cell under it stays as the program drew
  it.
- `tui::app::leaving_tests`: on a real PTY, the terminal is given back before the
  agent and difit are told to end.
- `tui::app::review_surface`: a refresh starts a stand-in difit again below the
  log, and neither it nor a new session starts beside a program that ignores
  being told to end. An end or a start that fails is reported in the log view. An
  ended session says so, and neither a key, `Ctrl+N` nor a review starts a new
  one. An emoji family is drawn as its first person and copied whole. Closing
  dif reports a program that could not be ended, ends the other, and kills one
  that ignores a hang-up.
- `tui::terminal_tests`: a real PTY checks the full mouse reset sequence,
  cursor restore, alternate-screen exit, and raw-mode restore, in that order, on
  success, an input error, and a panic, and that marked pastes go on and off. A
```

In `apps/difit-wrapper/docs/testing.md`, replace:

```markdown
- `pty_pane`: scrollback enter/return/clamp against a real PTY (`seq 1 200`),
  and continuous log output across a restart. The TUI forwarding tests
  restart an agent with a button held, simulate late output from the old
  reader, and check scrollback, local copying and exact replacement input
  before and after it requests mouse events.
```

with:

```markdown
- `shell_pane`: a command runs in the user's shell and in the review's
  directory. The TUI forwarding tests restart an agent with a button held and
  check that the old output stays and that the new agent gets none of the old
  gesture. The toolkit covers the pane itself: its screen and scrollback, key
  and paste bytes, late output, and how a child is ended.
```

In `apps/difit-wrapper/AGENTS.md`, replace:

```markdown
- **LEFT - difit:** difit runs under a `PtyPane`; the pane shows the server's
```

with:

```markdown
- **LEFT - difit:** difit runs in a terminal pane; the pane shows the server's
```

In `apps/difit-wrapper/AGENTS.md`, replace:

```markdown
  by spawning a real short command and asserting on the parsed vt100 screen
  (see `src/pty_pane.rs`). Don't mock the difit server in a way that diverges
```

with:

```markdown
  by spawning a real short command and asserting on what the pane shows
  (see `src/shell_pane.rs`). Don't mock the difit server in a way that diverges
```

In `apps/difit-wrapper/AGENTS.md`, replace:

```markdown
  set (ratatui, tui-term, vt100, portable-pty, crossterm, anyhow, clap,
```

with:

```markdown
  set (ratatui, avandar-tui-kit, crossterm, anyhow, clap,
```

- [ ] **Step 2: Run every check of the app, once**

Run:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Expected: no output from the first, no warning from the second, and every suite
passes. The library has 632 tests. If `tests/web_shell.rs` fails on macOS with
`Address already in use`, run it alone with `-- --test-threads=1`: its tests
pick free ports, and two of them can pick the same one.

- [ ] **Step 3: Check what is gone**

Run:

```sh
grep -rnE 'PtyPane|pty_pane|key_to_bytes|LogSurface|reap_llm|tui_term|vt100|ratatui_mouse|avandar_tui_(term|widgets|tasks)' Cargo.toml src tests docs AGENTS.md
grep -c 'git = "https://github.com/AvandarLabs/avandar-tui-kit"' Cargo.toml
```

Expected: no line from the first command, and `1` from the second.

- [ ] **Step 4: Commit and push the branch**

```sh
git add docs AGENTS.md
git commit -m "docs(difit-wrapper): describe the panes, pasting and leaving"
git push -u origin HEAD
```

- [ ] **Step 5: Hand over the pull request's text**

Whoever owns the slice opens the pull request into `develop`, or into the branch
of `m6-dif-watchers` while that one is open. Merging needs the maintainer's
approval, and the next dif slice may build on this branch until then.

Title: `feat(difit-wrapper): run dif's panes with avandar-tui-kit`

```markdown
dif's log pane and agent pane are now the `Pane` of `avandar-tui-kit`, and dif
depends on that one crate instead of four. dif's own pseudo-terminal, key
encoder and selection adapter are deleted, and `tui-term` and `vt100` are no
longer direct dependencies.

What a person sees:

- A pasted text of several lines reaches the agent as one paste. It no longer
  submits at each line. With the palette open, a paste goes into its filter,
  without control characters. Over the log, the guide, the test plan or a dialog
  it does nothing, where its letters acted as keys before.
- Function keys, modified arrows, `Insert`, `Ctrl` with `Space`, `\`, `]` or `_`,
  and arrows in application mode reach the agent. dif's own shortcuts come first,
  as before.
- An emoji family is drawn as its first person, no longer moves what follows it,
  and is copied whole, also across a soft wrap.
- Closing dif gives the terminal back and then ends both programs, one after the
  other, with what they left on their terminals, also when they ignore a
  hang-up. Each pane has two seconds of shutdown stages, and ending a program
  adds a little to them.
- `Ctrl+R` and `Ctrl+N` end the old program with the same stages. The new one
  never starts beside it, and an end that failed is reported in the log view.
- A new session that cannot start is reported in the log view.
- No pane draws a cursor block of its own. The terminal's cursor is in the
  focused pane while its program runs, shows its cursor and has it in view.

Prompts are typed as before, with the submit key 200 ms after the text.

After an agent has ended nothing changes: its pane says so, takes no input, and
no key or review starts another one.

New tests run real programs in both panes: a refresh, an ended session, one that
could not be ended, keys and pastes, the cursor, an emoji family, a program that
ignores a hang-up, and the order of leaving on a real terminal.

Checks: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and
`cargo test` in `apps/difit-wrapper`.
```

- [ ] **Step 6: Read the checks once the pull request is open into `develop`**

They run on pull requests into `develop`, not on pushed branches.

Run:

```sh
gh pr checks --watch
```

Expected: `difit-wrapper` and `lint-pr-title` succeed, and no job fails.

The slice has landed when that pull request is merged into `develop`. This plan
is deleted in the toolkit's repository by a docs change after that.
