# `m13-brain-mouse` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** The mouse wheel scrolls brain's panels in every terminal, iTerm2
included.

**Architecture:** The guard's own step for the mouse replaces brain's. brain's
step turned drags off right after it turned the mouse on, which switches the
mouse off altogether in the terminals it runs in. Nothing in brain reacts to a
click or a drag, before or after.

**Tech Stack:** Rust 1.88 (edition 2024), crossterm 0.29, `avandar-tui-kit` with
`mouse` and `term`.

**Repository:** `jpsyx/brain`, from `main`.

**Specs:** [`avandar-tui-term`, brain's adoption](../specs/avandar-tui-term.md#brain-in-m13-brain-guard),
[mouse reporting](../mouse.md#stream-and-platform-boundary),
[what terminals do with it](../terminals.md),
[roadmap, M13](../specs/roadmap.md#m13-brain) and
[what is still open](../specs/roadmap.md#open-with-the-default-the-plans-use),
[inventory](../inventory/brain.md).

---

## Before you start

**Needs a person.** This slice starts only when brain's maintainer has agreed
that brain may see mouse drags. brain's `docs/decisions.md` records the opposite
choice, "Why we disable alternate scroll (and motion) reporting for the mouse",
and this slice reverses it. If they decline, delete this plan: nothing waits for
it.

What they agree to, in one paragraph: the wheel scrolls the panel under the
pointer in every terminal. In return brain takes the mouse while it runs.
Selecting text on the screen then needs Option in iTerm2 and Shift in xterm.js on
Linux and Windows, and xterm.js on macOS offers no key for it by default. A
Command-click in iTerm2 can reach brain instead of opening a link.

`m13-brain-cleanup` is on brain's `main`.

```sh
git fetch origin && git switch -c feat/toolkit-mouse origin/main
grep -n 'with_app_step(enter_mouse, leave_mouse)' src/tui/runtime/terminal.rs
```

Expected: one line.

The checkout has no space in its path, no `CLAUDE_*`, `CODEX_HOME` or `BRAIN_*`
variable is set, and `markdown-to-pdf`, `rclone`, `node` and `python3` are on
`PATH`. brain's suite cannot pass without these.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `TerminalStep::Mouse` is there with the umbrella's feature `mouse`, and is taken after the keyboard flags | Task 1's test of the modes | Change the order in the test, not the steps |
| `handle_mouse` in `src/tui/handlers/input.rs` returns for everything but the wheel | Task 1's test about a click and a drag passes before the change | Keep what it does, and extend the test by it |

## Interfaces

### Consumes

From `avandar_tui_kit::term::guard`: `TerminalSettings::with_step`,
`TerminalStep::Mouse`.

### Produces

None.

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/tui/runtime/terminal.rs` | change | The guard's step instead of brain's two functions |
| `src/tui/runtime/terminal/tests.rs`, `src/tui/app_brain/tests/panel_geometry.rs` | change | The modes, and that a click and a drag do nothing |
| `tests/toolkit_boundary.rs` | change | One file less that changes the terminal's mode |
| `Cargo.toml`, `Cargo.lock` | change | The `mouse` feature |
| `docs/architecture.md`, `docs/decisions.md`, `docs/features.md` | change | The reversed decision and what it means for a person |

## Rules for this slice

- brain reacts to the wheel and to nothing else. Selecting text with the mouse
  inside brain is not part of this.
- The one place that asks for the mouse is the guard. Nothing writes a mouse mode
  by hand, and none is turned off before the end: that is what silenced the
  wheel.
- The commit bumps brain's minor version, as its `AGENTS.md` asks for something a
  person can newly do.
- If the toolkit is wrong, the fix is a slice there. Never patch it from here.

### Task 1: The guard asks for the mouse

**Files:** Change `src/tui/runtime/terminal.rs`,
`src/tui/runtime/terminal/tests.rs`,
`src/tui/app_brain/tests/panel_geometry.rs`, `tests/toolkit_boundary.rs`,
`Cargo.toml` and three docs.

- [ ] **Step 1: Write the failing test**

In `src/tui/runtime/terminal/tests.rs`, replace:

```rust
fn the_shell_takes_the_modes_it_always_took_and_undoes_them_in_reverse() {
```

with:

```rust
fn the_shell_takes_its_modes_and_undoes_them_in_reverse() {
```

In `src/tui/runtime/terminal/tests.rs`, replace:

```rust
            "\x1b[?1049h",                                             // the alternate screen
            "\x1b[?25l",                                               // no cursor
            "\x1b[?2004h",                                             // marked pastes
            "\x1b[>1u",                                                // keyboard flags
            "\x1b[?1000h\x1b[?1002h\x1b[?1003h\x1b[?1015h\x1b[?1006h", // the mouse,
            "\x1b[?1002l\x1b[?1003l",                                  // without drags and motion
```

with:

```rust
            "\x1b[?1049h",                       // the alternate screen
            "\x1b[?25l",                         // no cursor
            "\x1b[?2004h",                       // marked pastes
            "\x1b[>1u",                          // keyboard flags
            "\x1b[?1000h\x1b[?1002h\x1b[?1006h", // clicks, drags and the wheel
```

In `src/tui/runtime/terminal/tests.rs`, replace:

```rust
            "\x1b[?1006l\x1b[?1015l\x1b[?1003l\x1b[?1002l\x1b[?1000l",
```

with:

```rust
            "\x1b[?9l\x1b[?1000l\x1b[?1002l\x1b[?1003l",
            "\x1b[?1005l\x1b[?1006l\x1b[?1015l\x1b[?1016l",
```

In `src/tui/app_brain/tests/panel_geometry.rs`, replace:

```rust
use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};
```

with:

```rust
use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
```

In `src/tui/app_brain/tests/panel_geometry.rs`, replace:

```rust
}

#[test]
fn resize_suppresses_zero_size_pty_and_remeasures_hidden_tab_on_select() {
```

with:

```rust
}

/// They arrive together with the wheel, and brain has no use for them.
#[test]
fn a_click_and_a_drag_change_nothing() {
    let temporary = tempfile::tempdir().expect("tempdir");
    let cli = Cli::parse_from(["tasks"]);
    let mut app = test_app(&temporary, &cli, AgentKind::Claude);
    seed_tasks_and_notes(&mut app);
    let mut terminal = Terminal::new(TestBackend::new(120, 32)).expect("terminal");
    terminal.draw(|f| draw(f, &mut app)).expect("draw tasks");
    let before = (app.tasks.selected_identity(), app.shell.focus());
    let shown = terminal.backend().buffer().clone();

    for column in [10, 110] {
        for kind in [
            MouseEventKind::Down(MouseButton::Left),
            MouseEventKind::Drag(MouseButton::Left),
            MouseEventKind::Up(MouseButton::Left),
        ] {
            let event = Event::Mouse(MouseEvent {
                kind,
                column,
                row: 10,
                modifiers: KeyModifiers::NONE,
            });
            update_application(&mut app, &event);
        }
    }

    terminal.draw(|f| draw(f, &mut app)).expect("draw again");
    assert_eq!((app.tasks.selected_identity(), app.shell.focus()), before);
    assert_eq!(terminal.backend().buffer(), &shown);
}

#[test]
fn resize_suppresses_zero_size_pty_and_remeasures_hidden_tab_on_select() {
```

- [ ] **Step 2: Run them**

Run: `cargo test --profile fast-test --lib -- runtime::terminal panel_geometry`

Expected: FAIL in `the_shell_takes_its_modes_and_undoes_them_in_reverse` only: it
finds the two modes brain turned off again. `a_click_and_a_drag_change_nothing`
passes already.

- [ ] **Step 3: Use the guard's step**

```sh
export TOOLKIT_REV="$(git ls-remote https://github.com/AvandarLabs/avandar-tui-kit refs/heads/main | cut -f1)"
perl -pi -e 's/(avandar-tui-kit", rev = ")[0-9a-f]{40}(", features = \[)([^\]]*)"process"/$1$ENV{TOOLKIT_REV}$2$3"mouse", "process"/' Cargo.toml
cargo metadata --format-version 1 > /dev/null
grep -n '^avandar-tui-kit' Cargo.toml
```

Expected: the features of before, and `mouse`.

In `src/tui/runtime/terminal.rs`, delete:

```rust
use std::io::{self, Write};
```

In `src/tui/runtime/terminal.rs`, replace:

```rust
use crossterm::ExecutableCommand as _;
use crossterm::event::{DisableMouseCapture, EnableMouseCapture, Event};
```

with:

```rust
use crossterm::event::Event;
```

In `src/tui/runtime/terminal.rs`, replace:

```rust
/// Enter, and brain's own mouse setup.
```

with:

```rust
/// Enter, and the mouse. brain uses the wheel only. See docs/decisions.md.
```

In `src/tui/runtime/terminal.rs`, replace:

```rust
        .with_app_step(enter_mouse, leave_mouse)
}

/// Asks for buttons and the wheel, and leaves drags and motion to the terminal,
/// so that its own links keep working. See docs/decisions.md.
fn enter_mouse(writer: &mut dyn Write) -> io::Result<()> {
    writer.execute(EnableMouseCapture)?;
    writer.write_all(b"\x1b[?1002l\x1b[?1003l")?;
    writer.flush()
}

fn leave_mouse(writer: &mut dyn Write) -> io::Result<()> {
    writer.execute(DisableMouseCapture).map(|_| ())
```

with:

```rust
        .with_step(TerminalStep::Mouse)
```

In `tests/toolkit_boundary.rs`, replace:

```rust
    // screen. The mouse step leaves dragging to the terminal.
```

with:

```rust
    // screen.
```

In `tests/toolkit_boundary.rs`, replace:

```rust
        files: &[
            "src/command/configuration.rs",
            "src/tui/runtime/terminal.rs",
        ],
```

with:

```rust
        files: &["src/command/configuration.rs"],
```

- [ ] **Step 4: Run the tests again**

```sh
cargo test --profile fast-test --lib -- runtime::terminal panel_geometry
cargo test --profile fast-test --test toolkit_boundary
```

Expected: PASS.

- [ ] **Step 5: Update the docs**

In `docs/architecture.md`, replace:

```markdown
cursor, the keyboard flags, and last brain's own mouse setup (`enter_mouse`),
```

with:

```markdown
cursor, marked pastes, the keyboard flags, and last clicks, drags and the wheel,
```

In `docs/architecture.md`, replace:

```markdown
  `document`, `process`, `tasks`, `widgets`): borrows the terminal and gives it back, also
  after a crash, reads directories, matches names, runs each agent in a pane, knows how
  each agent is started and typed to and which of its sessions can be resumed, reads and
  shows logs, copies, finds links and opens files, runs what happens beside the event
  loop, and holds the parts of the screen that are not about brain: roles, widths and
  wrapping. It is built on
```

with:

```markdown
  `document`, `mouse`, `process`, `tasks`, `widgets`): borrows the terminal and gives it
  back, also after a crash, reads directories, matches names, runs each agent in a pane,
  knows how each agent is started and typed to and which of its sessions can be resumed,
  reads and shows logs, copies, finds links and opens files, asks for the mouse, runs what
  happens beside the event loop, and holds the parts of the screen that are not about
  brain: roles, widths and wrapping. It is built on
```

In `docs/decisions.md`, replace:

```markdown
exact reverse of taking: brain's mouse setup, the keyboard flags, the cursor, the
```

with:

```markdown
exact reverse of taking: the mouse, the keyboard flags, the cursor, the
```

In `docs/decisions.md`, replace:

```markdown
## Why we disable alternate scroll (and motion) reporting for the mouse

`EnableMouseCapture` turns on more than we want. We immediately trim it with
a raw `\x1b[?1002l\x1b[?1003l` (see `enter_mouse` in
`src/tui/runtime/terminal.rs`; the reset of `1007` below is no longer sent):

- `1002`/`1003` (button-drag + any-event **motion**) off so ⌘-hover / ⌘-click
  still reach iTerm2's native link / Semantic-History handler; we only need
  button + wheel events.
- `1007` (xterm **alternate scroll**) off because it is the subtle reason the
  wheel appeared dead in the brain shell. On the alternate screen, iTerm2
  (default) and xterm translate the wheel into **arrow keys** instead of mouse
  events. The brain shell opens with the brain panel unfocused, so those
  arrows were forwarded straight into `claude` and *neither* panel scrolled.
  Disabling alternate scroll forces real wheel mouse events, which
  `handle_mouse` routes to whichever panel the cursor is over, independent of
  which panel has keyboard focus. (The `tasks` sibling only seemed unaffected
  because it opens focused on its list panel, where stray arrow keys move the
  selection and look like scrolling.)

Both are best-effort DECRST writes: a terminal that doesn't speak them just
ignores the escape, so there's no teardown to undo.

### Update: the wheel is unreliable in practice, so we lean on `Alt+U`/`Alt+D`

The reasoning above assumed that after trimming to **button + wheel** (plain
`1000` reporting, motion off), iTerm2 would still deliver wheel events to the
app. In practice that assumption does **not** hold on the user's iTerm2: with
motion reporting off, the scroll wheel produces *no* mouse events at all, so
neither panel scrolls with the wheel. The two mouse concerns are effectively
in tension on this terminal:

- **Wheel to the app** appears to require `1002`/`1003` (motion) reporting to
  be *on* — plain `1000` alone does not emit wheel events here.
- **`1002`/`1003` off** is what the original decision chose so ⌘-hover /
  ⌘-click keep reaching iTerm2's native Semantic-History handler.

We deliberately did **not** re-enable motion reporting to chase the wheel:

1. We can't confirm (without an interactive terminal probe) that ⌘-click
   survives motion reporting on the user's exact iTerm2 version, and silently
   breaking ⌘-click would be worse than a dead wheel.
2. Any escape-sequence answer is terminal-specific and fragile; these shells
   should not depend on a particular terminal's wheel semantics.

Instead, **`Alt+U` / `Alt+D` are the supported way to scroll** (half-page up /
down of the focused panel; see [keybindings.md](keybindings.md)). They are
handled as ordinary key events, intercepted before forwarding to the selected
agent, so they work in every terminal, in every panel, even while Claude or
Codex has focus or the search filter is being typed, with **zero** dependency
on mouse reporting. Brain also accepts the macOS Option-produced `U` and `D`
glyphs as equivalent scroll chords, because richer keyboard modes in embedded
frontends can surface those glyphs instead of Alt-modified ASCII. The `1007`
(alternate-scroll) DECRST is still worth keeping: it is cheap, harmless where
unsupported, and keeps the wheel from turning into stray arrow keys for
terminals where the wheel *does* reach the app. The `tasks` and `dif` siblings
make the same call and document it inline in their
`keybindings.md` mouse sections (neither keeps a decisions log).
```

with:

```markdown
## Why brain asks for mouse drags although it uses only the wheel

The toolkit's guard asks the terminal for clicks, drags and the wheel (`1000`,
`1002`, `1006`), and never for plain motion (`1003`). brain acts on the wheel
alone: `handle_mouse` scrolls the panel under the pointer, whichever has the
keyboard, and drops a click and a drag.

brain used to turn drags and motion off again right after that, to leave
dragging and links to the terminal. A terminal keeps these modes in one place
and holds one of them at a time, so that turned the mouse off altogether, in
every terminal: dragging selected text as in a shell, and no wheel reached
brain. A wheel that scrolls the panel under the pointer was judged worth more.

While brain runs, the terminal keeps this for itself:

| | iTerm2 | xterm.js (Orca, VS Code) |
| --- | --- | --- |
| Select text on the screen | Option-drag | Shift-drag on Linux and Windows, nothing on macOS by default |
| Open a link with a click | A Command-click can reach brain, which ignores it. `Ctrl+O` opens the links of a task. | The app around it decides |

`Alt+U` and `Alt+D` scroll the focused panel by half a page without a mouse, in
every terminal and also while an agent has the keyboard (see
[keybindings.md](keybindings.md)). brain accepts the glyphs macOS makes of
Option with `U` and `D` as the same keys, because richer keyboard modes in
embedded frontends can send those.
```

In `docs/features.md`, replace:

```markdown
embedded frontends does not strand the scroll binding.
```

with:

```markdown
embedded frontends does not strand the scroll binding.

The wheel scrolls the panel under the pointer, whichever has the keyboard. brain
takes the mouse for that, so selecting text on the screen needs a key held: Option
in iTerm2, Shift in the terminals of Orca and VS Code on Linux and Windows.
```

- [ ] **Step 6: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.)(\d+)\.\d+/$1 . ($2 + 1) . ".0"/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add Cargo.toml Cargo.lock src tests docs
git commit -m "feat: scroll with the wheel in every terminal (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 2: Finish

**Files:** none.

- [ ] **Step 1: Check what is left**

```sh
rg -n 'MouseCapture|\?100[0-9]' src -g '!**/tests.rs'
```

Expected: nothing.

- [ ] **Step 2: Run the repository's checks, once**

```sh
cargo clippy --release --all-targets -- -D warnings
cargo test --profile fast-test
```

Expected: both succeed. Fix what they report, then run both again.

- [ ] **Step 3: Run the live matrices**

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
  --supported-dir "$SUPPORTED" --results "$RESULTS/toolkit-mouse-m1.jsonl"
python3 -B scripts/check_m2_sessions.py --matrix all --brain target/release/brain \
  --lease-brain target/test-leases/fast-test/brain \
  --supported-dir "$SUPPORTED" --results "$RESULTS/toolkit-mouse-m2.jsonl"
```

Expected: every case `PASS`. For one flaky case, `--cases <name>` runs it alone.

- [ ] **Step 4: See the wheel in a terminal**

In a throwaway home with a workspace of its own and no signed-in agent, open brain
in iTerm2 and in the terminal of Orca or VS Code, each once directly and once
inside tmux. Use the virtual machine that the toolkit's
[`docs/testing.md`](../testing.md) describes, never the development machine's own
desktop. In each:

- the wheel moves through the tasks, and through a log in the Logs view;
- a drag selects nothing, and Option-drag in iTerm2 selects;
- in iTerm2, Command-click a link on the screen, and change the row about links in
  `docs/decisions.md` if it opens;
- quit brain: the wheel scrolls the terminal's own history again, and a click
  prints nothing into the shell.

- [ ] **Step 5: Push**

```sh
git push -u origin HEAD
git log --oneline origin/main..HEAD
```

Expected: one commit with its version. The repository has no CI workflow, so
Steps 2 and 3 are the checks.

Landing means the wheel works in brain wherever it runs, and brain has no mouse
setup of its own.
