# `brain-ratatui-030` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** brain builds on ratatui 0.30, crossterm 0.29, tui-tree-widget 0.24,
tui-term 0.3 and vt100 0.16, and declares Rust 1.88, so that later slices can
use the toolkit's crates.

**Architecture:** Nothing moves. The five terminal crates name each other's
types, so they are upgraded in one commit. The commit before it makes the
repository's lint gate pass with the current compiler, and the one after it
applies what clippy asks for once Rust 1.88 is the declared minimum.

**Tech Stack:** Rust 1.88 (edition 2024), ratatui 0.30.2, crossterm 0.29.0,
tui-term 0.3.4, tui-tree-widget 0.24.1, vt100 0.16.2.

**Repository:** `jpsyx/brain`, from `main`.

**Specs:** [Roadmap, M13](../specs/roadmap.md#m13-brain),
[inventory, "Upgrade to ratatui 0.30"](../inventory/brain.md#upgrade-to-ratatui-030).

---

## Before you start

Follow the [Brain checks](README.md#brain-checks) in the plan index first.

This slice needs no other slice and no toolkit crate. Work in the
`jpsyx/brain` checkout and follow its
`AGENTS.md`. These are the only facts it rests on:

```sh
grep -nE '^(rust-version|crossterm|ratatui|tui-term|tui-tree-widget|vt100) ' Cargo.toml
```

Expected: `rust-version = "1.85"`, `crossterm = "0.28"`, ratatui `0.29`,
`tui-term = "0.2"`, `tui-tree-widget = "0.23.1"` and `vt100 = "0.15"`.

Keep the suite in the test shell described in the index. The repository's
`.cargo/config.toml` sets `BRAIN_TEST_PLAIN_FSYNC` for Cargo's children.
Leave it in place. Confirm the frontends used by the live checks.

```sh
grep 'pub const ALL:' src/agent/session.rs
python3 -B scripts/check_m1_trust.py --help
python3 -B scripts/check_m2_sessions.py --help
```

Expected: three entries in `AgentKind::ALL`. Both runners accept `--lease-brain`,
`--supported-dir` and `--results`.

### Assumptions about earlier slices

None. The slice builds on what `main` holds today.

## Interfaces

### Consumes

What changed in the crates, as far as brain calls them:

| Crate | Was | Is |
| --- | --- | --- |
| vt100 | `Parser::set_size(rows, cols)` | `Parser::screen_mut().set_size(rows, cols)` |
| vt100 | `Parser::set_scrollback(rows)` | `Parser::screen_mut().set_scrollback(rows)` |
| vt100 | `Cell::contents() -> String` | `Cell::contents() -> &str` |
| ratatui | `Backend` returns `io::Error` | `Backend::Error` is an associated type |

### Produces

The public trait `brain::agent::AgentTransport` still
names `vt100::Parser`, which is now version 0.16.

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `Cargo.toml`, `crates/brain-sync/Cargo.toml` | change | The versions, Rust 1.88, one lint setting |
| `Cargo.lock` | change, by cargo | The resolved versions |
| `crates/brain-sync/tests/support/wrapped.rs` | change | The minimum-version update in the test wrapper |
| `src/pty_pane.rs`, `src/pty_pane/tests.rs` | change | The emulator's moved methods, and a test for a pane scrolled far back |
| `src/tui/app_brain/tests/panel_screen.rs` (and its line in `mod.rs`) | create | What the agent panel draws: faint text, the history, the cursor |
| `src/personalization/checklist/run.rs` | change | The checklist's loop names its terminal type |
| `tests/fixtures/m1/screen.rs` | change | The same moved methods in the screen reader of the live matrices |
| 6 files in Task 1, files reported by clippy in Task 3 | change | What clippy asks for. No behavior changes. |
| `docs/architecture.md`, `docs/decisions.md`, `docs/config.md`, `docs/data-model.md` | change | The versions, and why the crates move together |

## Rules for this slice

- The new versions draw two things in the agent panel differently, and both are
  wanted: text an agent prints as faint is faint, and the drawn block that marks
  its cursor follows its own row instead of staying on rows of the history. Do
  not suppress either. When and where the terminal's own cursor is shown stays
  as it is. Any other difference on the screen is a defect of this slice.
- Every commit bumps brain's patch version, as its `AGENTS.md` asks. The
  commit steps do it with one command, so the numbers follow `main`.
- Do not run `cargo fmt` over the repository: unrelated formatting changes
  would bury the change. Task 3 formats only files that were already clean.
- `Cargo.lock` gains entries for ratatui's other backends (`termwiz`,
  `termina` and what they need). They are optional and never built.

### Task 1: Make the lint gate pass

Clippy of Rust 1.100 reports findings on `main` that earlier compilers did not
have. The gate is `-D warnings`, so they come first and alone.

**Files:** `Cargo.toml`, `src/agent/direct_command/prefix/forwarder.rs`,
`src/state/receiver/tests/cancellation.rs`, `src/tui/app_brain/lifecycle.rs`,
and three files under `src/tui/app_brain/tests/manual_session/`.

- [ ] **Step 1: See the findings**

Run:

```sh
cargo clippy --release --all-targets --locked -- -D warnings
```

Expected: FAIL. With Rust 1.100: 44 times ``used `assert!` to check that a
value is`` empty or not empty, 7 times ``used `assert!` with an equality
comparison``, 5 times `redundant clone`, and one each of ``called
`.ok().is_some_and(..)` on a `Result` value``, `all match arms end with the same
expression` and an unused import. A newer compiler may add others: fix them the
same way.

- [ ] **Step 2: Except the two lints that brain's privacy policy contradicts**

Both ask for `assert_eq!`, which prints the values it compared. Do not rewrite
these tests: `tests/receiver_observation_privacy/` fails when a receiver test
could print a private value.

In `Cargo.toml`, after:

```toml
fn_params_excessive_bools = "allow"
```

add:

```toml
# Tests say `assert!(a == b)` and `assert!(rows.is_empty())` where the values are
# private: `assert_eq!` prints both sides when it fails. The privacy policy in
# tests/receiver_observation_privacy/ refuses it there.
assert_is_empty = "allow"
manual_assert_eq = "allow"
```

- [ ] **Step 3: Fix the other eight**

In `src/agent/direct_command/prefix/forwarder.rs`, replace:

```rust
            .ok()
            .is_some_and(|resolved| resolved == canonical_entrypoint)
```

with:

```rust
            .is_ok_and(|resolved| resolved == canonical_entrypoint)
```

In `src/state/receiver/tests/cancellation.rs`, replace:

```rust
            actor: inbound.actor.clone(),
```

with:

```rust
            actor: inbound.actor,
```

In `src/state/receiver/tests/cancellation.rs`, replace:

```rust
            instance: Some(instance.clone()),
            pid,
            handle_generation: 1,
            registered_session_id: Some(session_id.clone()),
```

with:

```rust
            instance: Some(instance),
            pid,
            handle_generation: 1,
            registered_session_id: Some(session_id),
```

In `src/tui/app_brain/lifecycle.rs`, replace:

```rust
                );
                true
```

with:

```rust
                );
```

In `src/tui/app_brain/lifecycle.rs`, replace:

```rust
                    )));
                }
                true
            }
```

with:

```rust
                    )));
                }
            }
```

In `src/tui/app_brain/lifecycle.rs`, replace:

```rust
                true
            }
        }
```

with:

```rust
            }
        }
        true
```

In `src/tui/app_brain/tests/manual_session/readiness_queue/failures.rs`, delete:

```rust
use std::os::unix::fs::PermissionsExt as _;
```

In `src/tui/app_brain/tests/manual_session/recurring.rs`, replace:

```rust
            Some(rotated_native.clone()),
```

with:

```rust
            Some(rotated_native),
```

In `src/tui/app_brain/tests/manual_session/retire_retention/main_store_errors.rs`, replace:

```rust
            Some(bound.clone())
```

with:

```rust
            Some(bound)
```

- [ ] **Step 4: Check**

Run: `cargo clippy --release --all-targets -- -D warnings`

Expected: PASS, no output but the build lines.

- [ ] **Step 5: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null    # moves the version in Cargo.lock
git add Cargo.toml Cargo.lock src
git commit -m "refactor: keep clippy clean with the current compiler (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 2: Move the terminal crates together

**Files:** `Cargo.toml`, `crates/brain-sync/Cargo.toml`, `Cargo.lock`,
`src/pty_pane.rs`, `src/pty_pane/tests.rs`,
`src/tui/app_brain/tests/panel_screen.rs`, `src/tui/app_brain/tests/mod.rs`,
`src/personalization/checklist/run.rs`, `tests/fixtures/m1/screen.rs`,
`crates/brain-sync/tests/support/wrapped.rs`, and the four docs.

- [ ] **Step 1: Write the failing tests**

Four tests, three of which fail before the move:

- A pane scrolled back further than its height must still report one screen of
  rows. The older emulator returned every row from there to the live end.
- Text an agent prints as faint is drawn faint, until a reset ends it.
- The drawn block that marks the agent's cursor moves with its row, leaves the
  view and comes back. The terminal's own cursor stays where it always was.
- A view scrolled back a little shows the history above the screen. This one
  passes before and after.

In `src/pty_pane/tests.rs`, replace:

```rust
#[test]
fn pty_answers_safe_vt_capability_queries_without_emitting_newlines() {
```

with:

```rust
#[test]
fn a_pane_scrolled_back_past_its_height_still_shows_one_screen_of_rows() {
    let pty = run_and_settle("seq 1 200", 5, 20);

    pty.scroll_up(50);

    let contents = pty.contents();
    let rows: Vec<&str> = contents.lines().collect();
    assert_eq!(rows.len(), 5, "{rows:?}");
    assert_eq!(rows.first(), Some(&"147"));
    assert_eq!(rows.last(), Some(&"151"));
}

#[test]
fn pty_answers_safe_vt_capability_queries_without_emitting_newlines() {
```

In `src/tui/app_brain/tests/mod.rs`, after:

```rust
mod panel_geometry;
```

add:

```rust
mod panel_screen;
```

Create `src/tui/app_brain/tests/panel_screen.rs`:

```rust
//! What an agent prints, as the brain panel draws it.

use ratatui::{
    Terminal,
    backend::TestBackend,
    layout::Position,
    style::{Color, Modifier},
};

use super::*;
use crate::tui::draw::draw;

/// brain's screen, with the keyboard in the brain panel and a program in it.
struct Screen {
    app: App,
    terminal: Terminal<TestBackend>,
    temporary: tempfile::TempDir,
}

impl Screen {
    /// Runs `script` once the panel has its size, and waits for its last word.
    fn showing(script: &str, last_word: &str) -> Self {
        let temporary = tempfile::tempdir().expect("a directory");
        let cli = Cli::parse_from(["tasks"]);
        let mut app = test_app(&temporary, &cli, AgentKind::Claude);
        let command = format!("until [ -e go ]; do sleep 0.01; done; {script}; exec sleep 60");
        let panel = PtyPane::spawn_shell_command_with_env(&command, &[], temporary.path(), 24, 80)
            .expect("start a program");
        let controller = panel_controller(&app, panel);
        app.brain.install_main(controller);
        app.shell.focus_brain();
        let terminal = Terminal::new(TestBackend::new(160, 24)).expect("a terminal");
        let mut screen = Self {
            app,
            terminal,
            temporary,
        };
        screen.draw();
        std::fs::write(screen.temporary.path().join("go"), "").expect("start the script");
        for _ in 0..1000 {
            if screen
                .agent()
                .snapshot()
                .expect("a snapshot")
                .contains(last_word)
            {
                screen.draw();
                return screen;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("the program did not print {last_word:?}");
    }

    fn agent(&mut self) -> &mut AgentController {
        self.app.brain.main_controller_mut().expect("an agent")
    }

    fn draw(&mut self) {
        let position = self.terminal.set_cursor_position(Position::ORIGIN);
        position.expect("a cursor");
        self.terminal
            .draw(|frame| draw(frame, &mut self.app))
            .expect("draw brain");
    }

    fn row(&self, row: u16) -> String {
        let buffer = self.terminal.backend().buffer();
        (0..buffer.area.width)
            .map(|column| buffer[(column, row)].symbol())
            .collect()
    }

    /// Where `text` starts on the screen.
    fn find(&self, text: &str) -> Option<Position> {
        (0..self.terminal.backend().buffer().area.height).find_map(|row| {
            let line = self.row(row);
            let column = line[..line.find(text)?].chars().count();
            Some(Position::new(u16::try_from(column).ok()?, row))
        })
    }

    /// The drawn block that marks the agent's cursor.
    fn cursor_blocks(&self) -> Vec<Position> {
        let buffer = self.terminal.backend().buffer();
        buffer
            .area
            .positions()
            .filter(|position| {
                let cell = &buffer[*position];
                cell.symbol() == "\u{2588}" && cell.fg == Color::Gray
            })
            .collect()
    }

    /// Where the terminal's own cursor is, or the top left when it is hidden.
    fn real_cursor(&mut self) -> Position {
        self.terminal.get_cursor_position().expect("a cursor")
    }
}

#[test]
fn faint_text_is_faint_until_its_reset() {
    let screen = Screen::showing(
        r"printf '\033[2mone\033[22m two \033[2mthree\033[0m four'",
        "four",
    );
    let is_faint = |word: &str| {
        let start = screen.find(word).expect("the word is drawn");
        screen.terminal.backend().buffer()[start]
            .modifier
            .contains(Modifier::DIM)
    };

    assert_eq!(
        ["one", "two", "three", "four"].map(is_faint),
        [true, false, true, false]
    );
}

/// 60 numbered rows, and a prompt below them.
const NUMBERED_ROWS: &str = "seq -f 'row %02g' 1 60; printf prompt";

#[test]
fn a_view_scrolled_back_a_little_shows_the_history_above_the_screen() {
    let mut screen = Screen::showing(NUMBERED_ROWS, "prompt");
    let last = screen.find("row 60").expect("the last row");
    let first = screen.find("row ").expect("the first row");

    screen.agent().scroll_up(3).expect("scroll");
    screen.draw();

    assert_eq!(screen.find("row 58").map(|cell| cell.y), Some(last.y + 1));
    assert_eq!(screen.find("prompt"), None);
    let topmost = screen.row(first.y);
    let number = 60 - (last.y - first.y) - 3;
    assert!(topmost.contains(&format!("row {number:02}")), "{topmost}");
}

/// The block belongs to the agent's own row. The terminal's cursor stays where
/// it always was while the user reads the history.
#[test]
fn the_cursor_block_leaves_with_its_row_and_comes_back() {
    let mut screen = Screen::showing(&format!("{NUMBERED_ROWS}; printf '\\033[3A mark'"), "mark");
    let block = screen.cursor_blocks();
    let real_cursor = screen.real_cursor();
    assert_eq!(block, [real_cursor]);

    screen.agent().scroll_up(2).expect("scroll");
    screen.draw();
    assert_eq!(
        screen.cursor_blocks(),
        [Position::new(block[0].x, block[0].y + 2)]
    );
    assert_eq!(screen.real_cursor(), real_cursor);

    screen.agent().scroll_up(2).expect("scroll");
    screen.draw();
    assert_eq!(screen.cursor_blocks(), []);
    assert_eq!(screen.real_cursor(), real_cursor);

    screen.agent().scroll_to_bottom().expect("scroll");
    screen.draw();
    assert_eq!(screen.cursor_blocks(), block);
    assert_eq!(screen.real_cursor(), real_cursor);
}
```

- [ ] **Step 2: Watch it fail**

Run:

```sh
cargo test --profile fast-test --lib -- a_pane_scrolled_back panel_screen
```

Expected: 1 passed, 3 failed. The pane has `left: 54`, `right: 5`, the faint
text `left: [false, false, false, false]`, and the block is still where it was
after the first scroll.

- [ ] **Step 3: Move the versions**

In `Cargo.toml`, replace:

```toml
rust-version = "1.85"
```

with:

```toml
rust-version = "1.88"
```

In `Cargo.toml`, replace:

```toml
crossterm = "0.28"
```

with:

```toml
crossterm = "0.29"
```

In `Cargo.toml`, replace:

```toml
ratatui = { version = "0.29", features = ["unstable-rendered-line-info"] }
```

with:

```toml
ratatui = { version = "0.30", features = ["unstable-rendered-line-info"] }
```

In `Cargo.toml`, replace:

```toml
tui-term = "0.2"
```

with:

```toml
tui-term = "0.3"
```

In `Cargo.toml`, replace:

```toml
# The brain-directory tree sub-view. Pinned to 0.23.x: 0.24 moved to
# ratatui-core 0.1 + ratatui-widgets 0.3, the ratatui 0.30 split, which this
# crate has not taken yet. The widget is state-only (TreeState exposes
```

with:

```toml
# The brain-directory tree sub-view. 0.24 is the line built on ratatui 0.30's
# crates, so the two move together. The widget is state-only (TreeState exposes
```

In `Cargo.toml`, replace:

```toml
tui-tree-widget = "0.23.1"
```

with:

```toml
tui-tree-widget = "0.24"
```

In `Cargo.toml`, replace:

```toml
vt100 = "0.15"
```

with:

```toml
vt100 = "0.16"
```

In `crates/brain-sync/Cargo.toml`, replace:

```toml
rust-version = "1.85"
```

with:

```toml
rust-version = "1.88"
```

- [ ] **Step 4: Follow the moved methods**

In `src/pty_pane.rs`, replace:

```rust
            p.set_size(rows, cols);
```

with:

```rust
            p.screen_mut().set_size(rows, cols);
```

In `src/pty_pane.rs`, replace:

```rust
            let target = p.screen().scrollback().saturating_add(n);
            p.set_scrollback(target);
```

with:

```rust
            let target = p.screen().scrollback().saturating_add(n);
            p.screen_mut().set_scrollback(target);
```

In `src/pty_pane.rs`, replace:

```rust
            let target = p.screen().scrollback().saturating_sub(n);
            p.set_scrollback(target);
```

with:

```rust
            let target = p.screen().scrollback().saturating_sub(n);
            p.screen_mut().set_scrollback(target);
```

In `src/pty_pane.rs`, replace:

```rust
            p.set_scrollback(0);
```

with:

```rust
            p.screen_mut().set_scrollback(0);
```

In `src/personalization/checklist/run.rs`, replace:

```rust
use std::fs::OpenOptions;
```

with:

```rust
use std::fs::{File, OpenOptions};
```

In `src/personalization/checklist/run.rs`, replace:

```rust
fn run_loop<B: ratatui::backend::Backend>(
    terminal: &mut Terminal<B>,
```

with:

```rust
fn run_loop(
    terminal: &mut Terminal<CrosstermBackend<File>>,
```

In `tests/fixtures/m1/screen.rs`, replace:

```rust
        self.parser.set_size(rows, cols);
```

with:

```rust
        self.parser.screen_mut().set_size(rows, cols);
```

In `tests/fixtures/m1/screen.rs`, replace:

```rust
                        line.push_str(&contents);
```

with:

```rust
                        line.push_str(contents);
```

In `crates/brain-sync/tests/support/wrapped.rs`, replace:

```rust
// the declared `rust-version` 1.85. Decide on the MSRV before switching.
```

with:

```rust
// the declared `rust-version` 1.88. Decide on the MSRV before switching.
```

- [ ] **Step 5: Resolve the new versions**

```sh
cargo update -p ratatui -p crossterm -p tui-term -p tui-tree-widget -p vt100
cargo tree -i termwiz
git diff --stat Cargo.lock
```

Expected: ratatui 0.30.2, crossterm 0.29.0, tui-term 0.3.4, tui-tree-widget
0.24.1 and vt100 0.16.2 or later patch releases, one `unicode-width`, and
`warning: nothing to print` from `cargo tree`. Read the rest of the
`Cargo.lock` diff: it holds only what these five pull in.

- [ ] **Step 6: Watch it pass**

Run:

```sh
cargo test --profile fast-test --lib -- pty_pane panel_screen
cargo test --profile fast-test --example m2_screen
```

Expected: PASS, 32 tests in the library, then the screen reader's own tests.

- [ ] **Step 7: Bring the docs along**

Run:

```sh
perl -pi -e 's/^(- `tui-tree-widget`) \(pinned `0\.23\.1`\)/$1 (`0.24`)/' docs/architecture.md
```

Expected: `git diff --stat -- docs/architecture.md` shows one changed line.

In `docs/architecture.md`, replace:

```markdown
safe Rust 1.85 path APIs cannot atomically couple ownership verification with
```

with:

```markdown
safe Rust 1.88 path APIs cannot atomically couple ownership verification with
```

In `docs/architecture.md`, replace:

```markdown
- `fs2`: provides Rust-1.85-compatible advisory locking for the shared-server
```

with:

```markdown
- `fs2`: provides Rust-1.88-compatible advisory locking for the shared-server
```

In `docs/architecture.md`, replace:

```markdown
  Pinned to `0.23.x` deliberately: `0.24` moved to `ratatui-core 0.1` +
  `ratatui-widgets 0.3`, the ratatui 0.30 split, which this crate has not taken.
```

with:

```markdown
  `0.24` is the line built on ratatui 0.30's crates, so it moves together with
  `ratatui`, `tui-term` and, through `tui-term`, `vt100`.
```

In `docs/architecture.md`, replace:

```markdown
  wants crossterm 0.29 against our 0.28) and hand-rolling (~150 lines the widget
```

with:

```markdown
  showing a directory its own way) and hand-rolling (~150 lines the widget
```

In `docs/architecture.md`, replace:

```markdown
The new `zip` 6.x dependency (MSRV 1.83, compatible with Brain's 1.85 contract)
```

with:

```markdown
The new `zip` 6.x dependency (MSRV 1.83, compatible with Brain's 1.88 contract)
```

In `docs/config.md`, replace:

```markdown
deletion through the safe Rust 1.85 standard library. The structured error
```

with:

```markdown
deletion through the safe Rust 1.88 standard library. The structured error
```

In `docs/data-model.md`, replace:

```markdown
directory deletion because safe Rust 1.85 path APIs cannot atomically verify
```

with:

```markdown
directory deletion because safe Rust 1.88 path APIs cannot atomically verify
```

In `docs/decisions.md`, replace:

```markdown
preserves the Rust 1.85 MSRV, and avoids a `create_new` PID-file protocol whose
stale-file reaping has unavoidable path replacement races.
```

with:

```markdown
preserves the minimum Rust version, and avoids a `create_new` PID-file protocol
whose stale-file reaping has unavoidable path replacement races.
```

In `docs/decisions.md`, replace:

```markdown
1.85 standard-library APIs do not couple that verification and deletion
```

with:

```markdown
1.88 standard-library APIs do not couple that verification and deletion
```

In `docs/decisions.md`, replace:

```markdown
## Why `tui-tree-widget`, pinned to 0.23.1
```

with:

```markdown
## Why `tui-tree-widget`
```

In `docs/decisions.md`, replace:

```markdown
  brain a second, differently-behaved idea of what a directory contains. It also
  wants crossterm 0.29 against our 0.28.
```

with:

```markdown
  brain a second, differently-behaved idea of what a directory contains.
```

In `docs/decisions.md`, replace:

```markdown
The pin is deliberate and should not be bumped casually: `0.24` moved to
`ratatui-core 0.1` + `ratatui-widgets 0.3`, the ratatui 0.30 split, which this
crate has not taken. `tui-tree-widget` moves to `0.24+` when brain moves to
ratatui 0.30, not before.
```

with:

```markdown
It moves together with ratatui: `0.24` is built on ratatui 0.30's split crates,
and each later ratatui line will need its own. See the next section.
```

In `docs/decisions.md`, replace:

```markdown
(`tree::input::tests::render_once`) instead of asserting on an unrendered tree.
```

with:

```markdown
(`tree::input::tests::render_once`) instead of asserting on an unrendered tree.

## Why the terminal crates move together

`ratatui`, `crossterm`, `tui-term`, `tui-tree-widget` and `vt100` name each
other's types in their public APIs: a tree is drawn into ratatui's `Frame`, the
agent panel's widget reads a `vt100::Screen`, and brain matches on crossterm's
`Event`. Two versions of one of them in a build do not fit together, so they
are upgraded in one change: ratatui 0.30, crossterm 0.29, tui-term 0.3,
tui-tree-widget 0.24 and vt100 0.16. Both manifests declare Rust 1.88, the
oldest version that builds that set.

Three corrections came with them, all in the agent panel:

- Text an agent prints as faint is drawn faint. The older emulator dropped it.
- The block that marks the agent's cursor scrolls away with its line. It used
  to stay on the same row over the history.
- A pane scrolled back further than its own height reports one screen of rows.
  It used to report every row from there to the live end.
```

- [ ] **Step 8: Check the docs' own tests**

Run: `cargo test --profile fast-test --test workspace_docs`

Expected: PASS, 28 tests.

- [ ] **Step 9: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add Cargo.toml Cargo.lock crates/brain-sync src/pty_pane.rs src/pty_pane/tests.rs \
  src/personalization/checklist/run.rs src/tui/app_brain/tests/mod.rs \
  src/tui/app_brain/tests/panel_screen.rs tests/fixtures/m1/screen.rs docs
git commit -m "build: move to ratatui 0.30 and its terminal crates (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 3: Use what Rust 1.88 allows

Clippy reads the declared minimum. With 1.88 it asks for `if let` chains,
`is_multiple_of` and `as_chunks`. Every change is the same code written
shorter, so the existing tests cover it.

**Files:** The Rust files named by clippy in Step 1. The three manual edits
below cover a change clippy cannot make and two files with unrelated formatting
differences.

- [ ] **Step 1: See the findings**

Run:

```sh
cargo clippy --release --all-targets --message-format short
```

Expect only collapsible `if` statements, manual divisibility checks and
`chunks_exact` or `chunks_exact_mut` loops. Compare the file list with the
diff in Step 3. Investigate any other warning before applying automatic fixes.

- [ ] **Step 2: Write three by hand**

In `crates/brain-sync/src/model/ids.rs`, replace:

```rust
        let mut out = [0_u8; 32];
        for (slot, pair) in out.iter_mut().zip(bytes.chunks_exact(2)) {
            let high = hex_value(pair[0]).ok_or_else(refuse)?;
            let low = hex_value(pair[1]).ok_or_else(refuse)?;
```

with:

```rust
        let (pairs, _) = bytes.as_chunks::<2>();
        let mut out = [0_u8; 32];
        for (slot, [high, low]) in out.iter_mut().zip(pairs) {
            let high = hex_value(*high).ok_or_else(refuse)?;
            let low = hex_value(*low).ok_or_else(refuse)?;
```

In `src/agent/preflight/cache/identity.rs`, replace:

```rust
        if chunks % CHECK_INTERVAL_CHUNKS == 0 {
```

with:

```rust
        if chunks.is_multiple_of(CHECK_INTERVAL_CHUNKS) {
```

In `src/tui/app_brain/receiver/launch/probing.rs`, replace:

```rust
            if let Some(registration) = resume_registration {
                if let Err(error) = registration.cleanup() {
                    super::super::diag::failed("launch-cleanup", error.as_ref());
                }
```

with:

```rust
            if let Some(registration) = resume_registration
                && let Err(error) = registration.cleanup()
            {
                super::super::diag::failed("launch-cleanup", error.as_ref());
```

- [ ] **Step 3: Let clippy write the others, and format only those**

Run:

```sh
cargo clippy --fix --release --all-targets --allow-dirty
git diff --name-only HEAD -- '*.rs' | grep -v -e cache/identity.rs -e launch/probing.rs |
  while read -r file; do
    rustfmt --edition 2024 --emit stdout < "$file" > "$file.formatted" && mv "$file.formatted" "$file"
  done
git diff --stat
```

Expected: only files with findings from Step 1. Inspect each hunk for a
matching lint or necessary indentation change. Keep unrelated formatting out
of the diff by applying the corresponding lint fix by hand.

- [ ] **Step 4: Check**

Run: `cargo clippy --release --all-targets -- -D warnings`

Expected: PASS.

- [ ] **Step 5: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add Cargo.toml Cargo.lock crates src tests
git commit -m "refactor: use the forms Rust 1.88 allows (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 4: Finish

**Files:** none.

- [ ] **Step 1: Run the repository's checks, once**

```sh
cargo clippy --release --all-targets -- -D warnings
cargo test --profile fast-test
cargo +1.88.0 check --all-targets
python3 -B -m unittest discover -s tests/fixtures/m1
```

Expected: every command succeeds. The base lists 6,123 tests, including 32
ignored. With the four new tests, expect 6,095 passed, 32 ignored and no
failures. If the base moves, compare with its `cargo test --profile fast-test
--locked -- --list` and `--list --ignored` totals.
`cargo +1.88.0` needs `rustup toolchain install 1.88.0 --profile minimal` and
proves the declared minimum. It warns about `MAX_RESEND_FETCHES` and
`grant_lock_file.unlock()`, which newer compilers accept. Fix anything else they
report, then run all of them again. If a test also fails on the base, verify
the [test environment](README.md#brain-checks) and record the failure on
both revisions before diagnosing it.

- [ ] **Step 2: Run the live matrices**

They drive real agent programs against local model servers in throwaway homes,
with no signed-in session. Read "The milestone gate" in brain's
`docs/testing.md` first. `$SUPPORTED` is a directory outside the repository that
holds a `claude` (2.1.345 or later) and a `codex` (0.178.0 or later) program,
and `$RESULTS` one for the reports.

```sh
python3 -B scripts/gate_scope.py origin/main
cargo build --release --locked --bin brain --example m2_screen
cargo build --profile fast-test --locked --bin brain --features test-leases --target-dir target/test-leases
python3 -B scripts/check_m1_trust.py --matrix all --brain target/release/brain \
  --lease-brain target/test-leases/fast-test/brain \
  --supported-dir "$SUPPORTED" --results "$RESULTS/ratatui-030-m1.jsonl"
python3 -B scripts/check_m2_sessions.py --matrix all --brain target/release/brain \
  --lease-brain target/test-leases/fast-test/brain \
  --supported-dir "$SUPPORTED" --results "$RESULTS/ratatui-030-m2.jsonl"
```

Expected: `gate_scope.py` lists changed paths (the matrices are needed), then
56 and 88 cases `PASS`. These read the screen through `examples/m2_screen.rs`,
so they are the proof that the new emulator shows the agents as the old one
did. Never rerun a whole matrix for one flaky case: the runners retry it, and
`--cases <name>` runs one.

- [ ] **Step 3: Push**

```sh
git push -u origin HEAD
git log --oneline origin/main..HEAD
```

Expected: three commits, each with its version. The repository has no CI
workflow, so Steps 1 and 2 are the checks.

Landing means brain's `main` builds on ratatui 0.30, and every later brain
slice can add toolkit crates.
