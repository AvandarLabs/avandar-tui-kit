# `m13-brain-pane` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every agent in brain runs in a toolkit pane, and a paste reaches it as
one paste.

**Architecture:** `src/agent/pane.rs` implements brain's `AgentTransport` for
the toolkit's `Pane`. It holds what is brain's: the shell command, the listed
variables, the two colors and the log lines. brain's own pseudoterminal, screen,
key encoder, teardown and startup timer go away. The controller, the grants and
the checks around a start keep their shape.

**Tech Stack:** Rust 1.88 (edition 2024), ratatui 0.30, crossterm 0.29,
`avandar-tui-kit` with `pty` and `term`, portable-pty and vt100 in tests.

**Repository:** `jpsyx/brain`, from `main`.

**Specs:** [`avandar-tui-pty`, brain's adoption](../specs/avandar-tui-pty.md#m13-brain-pane),
[the pane](../specs/avandar-tui-pty.md#the-pane),
[the environment](../specs/avandar-tui-pty.md#environment),
[supervision](../specs/avandar-tui-pty.md#supervision),
[drawing](../specs/avandar-tui-pty.md#drawing),
[roadmap, M13](../specs/roadmap.md#m13-brain),
[inventory](../inventory/brain.md).

---

## Before you start

Follow the [Brain checks](README.md#brain-checks) in the plan index first.

`m13-brain-guard` is on brain's `main`, and `m7-pty-render` is on the toolkit's.

```sh
ls src/full_screen.rs src/tui/app_brain/tests/panel_screen.rs
grep -c 'without_step(TerminalStep::Paste)' src/tui/runtime/terminal.rs
curl -s https://raw.githubusercontent.com/AvandarLabs/avandar-tui-kit/main/crates/avandar-tui-kit/Cargo.toml | grep -E '^(term|pty) = '
```

Expected: both files, `1`, and one line each for `term` and `pty`.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| The umbrella re-exports the pty crate flat, as `avandar_tui_kit::pty` | `docs/pty.md` in the toolkit | Change the `use` lines |
| The upgrade's visible replacement glyph and resize behavior carry over to toolkit panes | Before deleting anything, list the cases with `rg -n 'fffd\|fdd0\|17d8\|resize\|47h\|1049h' -i src/pty_pane* src/tui/app_brain/tests/panel_screen.rs docs/decisions.md`. Compare with the pinned toolkit's `screen/emulator/tests.rs` and Task 1 below. | Keep any additional app-facing assertions when replacing those files. A missing emulator proof goes to the toolkit before switching the pin. |
| `shell_settings()` in `src/tui/runtime/terminal.rs` is the one place that turns the shell's paste step off | The `grep -c` above | Remove the step where it is |
| `PaneView` draws no mark for the cursor, and its state says where the terminal's cursor goes: `None` without the keyboard, after the program's end, and when the program hides it or its row is not in view | Task 1's four tests about the cursor in `panel_screen.rs` | The fix is a slice in the toolkit. brain paints nothing over an agent's text. |
| The pinned toolkit has `PaneExit::new(code, signal)` | Compile the `ended_status` fixture in Task 2 | Check the pin includes the encoding and rendering changes before continuing. |
| `PaneEnvironment::cleared()` passes `HOME`, `PATH`, `SHELL`, `USER`, the locale names and `TMPDIR` | Task 3's test `each_agent_gets_only_the_variables_it_documents` | Add the missing name to `EXTRA_NAMES` |

## Interfaces

### Consumes

From `avandar_tui_kit::pty`:

```rust
Pane::new(PaneSettings) -> Pane                                // settings.colors: PaneColors
Pane::spawn(&mut self, &PaneCommand) -> Result<(), PtyError>
Pane::write(&mut self, &[PaneWrite]) -> Result<(), PtyError>
Pane::write_key(&mut self, &KeyEvent) -> Result<bool, PtyError>
Pane::write_paste(&mut self, &str) -> Result<(), PtyError>
Pane::take_error(&self) -> Option<PtyError>
Pane::status(&self) -> Option<PaneStatus>                      // Running, Exited(PaneExit), Unknown, Lost
PaneExit::new(Option<u32>, Option<i32>) -> PaneExit
Pane::shutdown(&mut self) -> Result<ShutdownReport, PtyError>    // .exit: Option<PaneExit>
Pane::{live_text, size, resize, child_pid, scroll_by, scroll_to_end, with_screen}
PaneCommand::new(..).with_arguments(..).with_directory(..).with_environment(..)
PaneEnvironment::cleared().with_allowed_names(..).with_allowed_prefixes(..).with_variable(..)
PaneEnvironment::resolve(&self, ambient) -> Vec<(OsString, OsString)>
PaneSupervisor::<String>::new(SupervisorSettings)              // note_spawned, note_submitted, note_stopped, observe, was_refused
PaneEnding::{Close, StartupFailed, RelaunchFresh { refused }, Lost}
PaneView::new(&Pane).focused(bool), PaneViewState::cursor()
key_to_bytes(&KeyEvent, PaneModes), paste_to_bytes(&str, PaneModes)
```

From `m13-brain-guard`: `shell_settings()` in `src/tui/runtime/terminal.rs`.

### Produces

```rust
// brain::agent
pub fn create_agent_pane() -> Pane;
pub fn create_pane_from_command(command: &str, environment: &[(String, String)], directory: &Path)
    -> Result<Pane, AgentError>;
pub trait AgentTransport {                                     // the methods that are new or changed
    fn exit_observation(&self) -> Option<PaneStatus>;
    fn forward_key(&mut self, key: &KeyEvent) -> Result<bool, AgentError>;
    fn forward_paste(&mut self, text: &str) -> Result<(), AgentError>;
    fn take_error(&mut self) -> Option<AgentError>;
    fn terminal_screen(&self) -> Option<&Pane>;
}
impl AgentTransport for Pane {}
// AgentController has forward_key, forward_paste and take_error too

// inside brain
crate::agent::pane::test_support::{wait_until, wait_for_text, ended_status};   // tests only
crate::tui::handlers::{AgentInput, handle_brain_input, handle_session_tab_input};
crate::tui::app_brain::lifecycle::ending_name(&PaneEnding<String>) -> &'static str;
```

`brain::pty_pane`, `ChildExitObservation` and `forward_terminal_input` are gone.

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/agent/pane.rs`, `src/agent/pane/tests.rs`, `src/agent/pane/test_support.rs` | create | An agent's pane behind brain's transport |
| `src/pty_pane.rs`, `src/pty_pane/` | delete | Replaced by the toolkit's pane |
| `src/agent/controller/exit.rs`, `src/tui/app_brain/launch/arrival.rs` | delete | Replaced by `PaneStatus` and `PaneSupervisor` |
| `src/tui/event_loop/paste.rs`, `paste/tests.rs` | create | Where pasted text goes |
| `src/agent/controller/mod.rs`, `src/agent/mod.rs`, `src/agent/frontend.rs` | change | The transport's methods, the exports, the variables of a launch |
| `src/tui/state/brain.rs`, `state/brain/sessions.rs`, `sessions/manual.rs` | change | One supervisor per tab, and the errors of every pane |
| `src/tui/draw/brain_panel.rs`, `src/tui/handlers/input.rs`, `src/tui/keymap.rs` | change | Drawing, keys and pastes |
| `src/tui/app_brain/`, `src/tui/app_manual_session/`, `src/tui/app_skill_session/` | change | Where panes are made, and what an ending does |
| `src/tui/event_loop/run.rs`, `src/tui/runtime/terminal.rs` | change | The paste event, and the paste step |
| `tests/agent_and_tui_logging.rs`, `tests/tui_receiver_dispatch_architecture/`, `tests/fixtures/m1/` | change | The new names |
| `Cargo.toml`, `Cargo.lock` | change | The `pty` feature. `tui-term` goes, `portable-pty` and `vt100` are for tests. |
| 7 files in `docs/` | change | The panes, pastes, supervision and dependencies |

What moved away with its tests: history, key bytes, answers to terminal
questions, the shutdown stages and the startup timer. The toolkit tests them.
brain keeps the tests about its own part.

## Rules for this slice

- Every commit bumps brain's version, as its `AGENTS.md` asks: the patch number
  in Tasks 1 to 3, the minor number in Task 4, which adds something a person can
  do.
- Faint text stays faint, as `brain-ratatui-030` left it. Its test in
  `src/tui/app_brain/tests/panel_screen.rs` stays.
- The toolkit owns replacement decoding and resize protection. Check both
  the drawn panel and the reply snapshot. Retire the old pane's private
  conversion and resize helpers with it. Preserve any width adjustments for
  brain's own text and its existing tests. Apply the edits to the landed
  upgrade, retaining its unrelated notes and tests even if an anchor moved.
- There is one cursor. The block that was drawn at the agent's cursor goes away,
  and neither brain nor the toolkit draws another. The terminal's own cursor is
  at the agent's while its panel has the keyboard, the program runs and shows a
  cursor, and that row is in view. In any other case the active view decides.
  The test `brain-ratatui-030` added for the block described that upgrade only:
  Task 1 replaces it on purpose.
- These change on purpose too, each with a test: a paste of several lines arrives
  as one; an established session whose state is unknown stays open; dropping a
  pane ends everything it started; failed reads and writes are shown. Nothing
  else changes for a person.
- brain has no proof that an agent refused to resume a session, today or after
  this slice. It passes `false`, so an early end never starts a saved session
  anew.
- Do not run `cargo fmt` over the repository: many files of `main` are not in
  rustfmt's form. Format the files this plan creates.
- If the toolkit is wrong, the fix is a slice there. Never patch it from here.

### Task 1: Agents run in toolkit panes

**Files:** Create `src/agent/pane.rs`, `src/agent/pane/tests.rs`,
`src/agent/pane/test_support.rs`. Delete `src/pty_pane.rs`, `src/pty_pane/`.
Change `Cargo.toml`, `src/lib.rs`, `src/agent/mod.rs`,
`src/agent/controller/mod.rs`, 19 files under `src/tui/` and `src/tasks/`,
`tests/agent_and_tui_logging.rs`, 3 files under `tests/fixtures/m1/`, 2 under
`tests/tui_receiver_dispatch_architecture/`, 6 in `docs/`.

- [ ] **Check the upgraded rendering paths before changing the pin.**

```sh
rg -n 'PLACEHOLDER|blank_cut_characters|match_panel_widths|tui_term' src/screen_text* src/tui/draw/brain_panel.rs
cargo test --locked --profile fast-test --lib -- panel_screen:: screen_text::tests pty_pane::tests || exit 1
```

Record the replacement, clipped history, width and resize cases. Compare
them to the pinned toolkit's emulator and drawing tests, including
`every_neighbor_of_a_long_character_stays_in_its_column`. Keep the
panel tests below even when the toolkit covers a cell in isolation.

- [ ] **Step 1: Move the pin and turn on panes**

```sh
TOOLKIT_REV="$(git ls-remote https://github.com/AvandarLabs/avandar-tui-kit refs/heads/main | cut -f1)"
TOOLKIT_REV="$TOOLKIT_REV" perl -pi -e 's/(avandar-tui-kit", rev = ")[0-9a-f]{40}(", features = \[)"term"\]/$1$ENV{TOOLKIT_REV}$2"pty", "term"]/' Cargo.toml
cargo update -p avandar-tui-kit
grep -c 'features = \["pty", "term"\]' Cargo.toml
git diff --stat Cargo.lock
```

Expected: `1`. `Cargo.lock` gains `avandar-tui-pty` and what it needs, and every
toolkit crate comes from the new commit.

- [ ] Check that exact revision in a separate toolkit checkout before
  deleting the old pane. On macOS require the toolkit's real observer
  delay test from `m7-pty-pane` (BR-63). It holds the exit observer on
  a channel before its wait, while the reader runs. The test requires
  `spawn` to return and the final output to arrive before the observer
  is released. A delay in the app alone cannot prove that. Also verify
  the two-by-two floor and one-cell decoding (BR-64).

```sh
TOOLKIT="$(mktemp -d)/kit"
git clone --no-checkout https://github.com/AvandarLabs/avandar-tui-kit.git "$TOOLKIT" || exit 1
git -C "$TOOLKIT" checkout --detach "$TOOLKIT_REV" || exit 1
(
  cd "$TOOLKIT" || exit 1
  test "$(git rev-parse HEAD)" = "$TOOLKIT_REV" || exit 1
  for test_name in start_returns_before_exit_observation a_size_is_never_too_small_for_the_emulator a_replacement_keeps_one_cell_at_every_byte_split; do
    cargo test --locked -p avandar-tui-pty --lib "$test_name" || exit 1
  done
)
```

Require the three named passes on macOS. Zero matching tests or a
different pin holds the switch. In Brain use the toolkit's size limit
for construction and every resize. Keep drawing clipped to the actual
panel, including a panel with zero cells.

- [ ] **Step 2: Write the failing tests**

`pane/tests.rs` runs real programs: what a program gets, what it does not get,
its keys, its end, and what stays behind. `panel_screen.rs` replaces the test of
the drawn block with four: the cell under the cursor is as the agent printed it,
the cursor is where typing goes, an agent that hides its cursor or has ended has
none, and it leaves and returns with its row. `lifecycle.rs` says that lost text
is reported.

In `src/agent/mod.rs`, after:

```rust
mod observation;
```

add:

```rust
pub(crate) mod pane;
```

Create `src/agent/pane.rs`:

```rust
//! The terminal an agent runs in: a toolkit pane behind brain's transport.

#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod tests;
```

Create `src/agent/pane/test_support.rs`:

```rust
//! Real programs in agent panes, for tests that need one.

use std::time::{Duration, Instant};

use avandar_tui_kit::pty::Pane;

/// Waits until `is_done` says so. Panics with `what` after two minutes.
pub(crate) fn wait_until(what: &str, mut is_done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(120);
    while !is_done() {
        assert!(Instant::now() < deadline, "timed out waiting: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Waits until `text` is on the screen of `pane`.
pub(crate) fn wait_for_text(pane: &Pane, text: &str) {
    wait_until(text, || pane.live_text().contains(text));
}
```

Create `src/agent/pane/tests.rs`:

```rust
use std::{path::Path, time::Duration};

use avandar_tui_kit::pty::{Pane, PaneStatus, PaneWrite};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::{
    create_agent_pane, create_pane_from_command,
    test_support::{wait_for_text, wait_until},
};
use crate::agent::{AgentError, AgentTransport, HookMetadata, InputSequence, LaunchSpec};

fn start(command: &str) -> Pane {
    create_pane_from_command(command, &[], Path::new("/")).expect("start a program")
}

fn wait_for_end(pane: &Pane) {
    wait_until("the program ends", || {
        matches!(pane.status(), Some(PaneStatus::Exited(_)))
    });
}

/// Runs this test again in a process of its own, with these variables.
fn run_in_a_process_with(test: &str, variables: &[(&str, &str)]) {
    let output = std::process::Command::new(std::env::current_exe().expect("test binary"))
        .args([
            format!("agent::pane::tests::{test}").as_str(),
            "--exact",
            "--nocapture",
        ])
        .envs(variables.iter().copied())
        .output()
        .expect("run the test in its own process");
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn a_program_gets_the_command_the_directory_and_the_variables_of_its_launch() {
    let directory = tempfile::tempdir().expect("a directory");
    let spec = LaunchSpec::new(
        "printf '%s|' \"$PWD\" \"$BRAIN_TRANSPORT_MARKER\" \"$TERM\"; echo end",
        directory.path().to_path_buf(),
        vec![(
            "BRAIN_TRANSPORT_MARKER".to_owned(),
            "launch-spec-env".to_owned(),
        )],
        HookMetadata::none(),
    );
    let mut pane = create_agent_pane();
    AgentTransport::resize(&mut pane, 24, 200);

    AgentTransport::spawn(&mut pane, &spec).expect("start from a launch spec");
    wait_for_text(&pane, "|end");

    let output = AgentTransport::snapshot(&pane);
    assert!(output.contains(&directory.path().display().to_string()));
    assert!(output.contains("|launch-spec-env|xterm-256color|end"));
}

#[test]
fn a_program_gets_no_variable_of_another_workspace() {
    const MARKER: &str = "BRAIN_PANE_LEAK_TEST";
    if std::env::var_os(MARKER).is_none() {
        run_in_a_process_with(
            "a_program_gets_no_variable_of_another_workspace",
            &[
                (MARKER, "must-not-reach-agent"),
                ("OTHER_WORKSPACE_SECRET", "another-workspace-token"),
            ],
        );
        return;
    }

    let pane = start(
        "printf '%s|%s|end' \"${OTHER_WORKSPACE_SECRET-absent}\" \"${BRAIN_PANE_LEAK_TEST-absent}\"",
    );
    wait_for_text(&pane, "|end");

    assert!(pane.live_text().contains("absent|absent|end"));
}

/// `/bin/sh -c` reads no profile, where a login shell would.
#[test]
fn a_shell_profile_brings_no_variable_back() {
    let home = tempfile::tempdir().expect("a home directory");
    for profile in [".profile", ".zshrc", ".zshenv", ".bashrc", ".bash_profile"] {
        std::fs::write(
            home.path().join(profile),
            "export OTHER_WORKSPACE_SECRET=profile-rehydrated\n",
        )
        .expect("write a shell profile");
    }
    let environment = [
        ("HOME".to_owned(), home.path().display().to_string()),
        ("PATH".to_owned(), "/usr/bin:/bin".to_owned()),
    ];

    let pane = create_pane_from_command(
        "printf '%s|end' \"${OTHER_WORKSPACE_SECRET-absent}\"",
        &environment,
        Path::new("/"),
    )
    .expect("start a program");
    wait_for_text(&pane, "|end");

    assert!(pane.live_text().contains("absent|end"));
}

#[test]
fn input_for_a_pane_without_a_program_is_an_error() {
    let mut pane = create_agent_pane();

    assert!(!AgentTransport::is_alive(&pane));
    assert!(matches!(
        pane.send(InputSequence::bytes(b"early")),
        Err(AgentError::Transport(_))
    ));
    assert_eq!(AgentTransport::shutdown(&mut pane), Ok(()));

    let mut ended = start("true");
    wait_for_end(&ended);
    assert!(matches!(
        ended.send(InputSequence::bytes(b"late")),
        Err(AgentError::Transport(_))
    ));
}

#[cfg(target_os = "macos")]
#[test]
fn a_fast_exit_returns_before_the_app_observes_it() {
    let (send, receive) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        let pane = start("printf done");
        assert!(send.send(pane).is_ok());
    });
    let mut pane = receive.recv_timeout(Duration::from_secs(120)).expect("start returned");
    wait_for_text(&pane, "done");
    assert_eq!(AgentTransport::snapshot(&pane), "done");
    wait_for_end(&pane);
    assert_eq!(AgentTransport::shutdown(&mut pane), Ok(()));
    worker.join().expect("start thread");
}

#[test]
fn tiny_panels_keep_the_reader_and_reply_usable() {
    use avandar_tui_kit::pty::{PaneView, PaneViewState};
    use ratatui::{buffer::Buffer, layout::{Rect, Size}, widgets::StatefulWidget};

    for (rows, columns) in [(0, 0), (1, 4), (4, 1), (1, 1), (2, 2)] {
        let mut pane = start(concat!(
            r"stty raw -echo; printf go; dd bs=1 count=1 >/dev/null 2>&1; ",
            r"printf '\033[2J\033[H\341\237\230x'; dd bs=1 count=1 >/dev/null 2>&1; ",
            r"printf '\033[2;1Hok'"
        ));
        wait_for_text(&pane, "go");
        AgentTransport::resize(&mut pane, rows, columns);
        assert_eq!(pane.size(), Size::new(columns.max(2), rows.max(2)));
        let key = KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE);
        assert_eq!(pane.forward_key(&key), Ok(true));
        wait_for_text(&pane, "\u{fffd}x");
        assert_eq!(AgentTransport::snapshot(&pane), "\u{fffd}x");
        let area = Rect::new(0, 0, 2, 2);
        let mut buffer = Buffer::empty(area);
        PaneView::new(&pane).render(area, &mut buffer, &mut PaneViewState::default());
        assert_eq!(buffer[(0, 0)].symbol(), "\u{fffd}");
        assert_eq!(buffer[(1, 0)].symbol(), "x");
        assert_eq!(pane.forward_key(&key), Ok(true));
        wait_for_text(&pane, "ok");
        assert_eq!(AgentTransport::snapshot(&pane), "\u{fffd}x\nok");
        assert!(pane.take_error().is_none());
        wait_for_end(&pane);
    }
}

#[test]
fn a_reply_survives_a_shrink_with_a_hidden_wide_cell_and_a_split_command() {
    let mut pane = start(concat!(
        r"stty raw -echo; printf '\033[?47hab中\033[?47lgo\033[3'; ",
        r"dd bs=1 count=1 >/dev/null 2>&1; ",
        r"printf '1m\033[?47h\033[1;3H\033[K\033[2;1Hok'"
    ));
    wait_for_text(&pane, "go");
    AgentTransport::resize(&mut pane, 4, 3);
    assert_eq!(pane.size().width, 3);
    let key = KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE);
    assert_eq!(pane.forward_key(&key), Ok(true));
    wait_for_text(&pane, "ok");
    assert_eq!(AgentTransport::snapshot(&pane), "ab\nok");
    assert!(pane.take_error().is_none());
}

#[test]
fn a_key_has_the_bytes_the_program_asked_for() {
    let mut pane =
        start("stty raw -echo; printf '\\033[?1hready'; dd bs=1 count=3 2>/dev/null | od -An -c");
    wait_for_text(&pane, "ready");

    let up = KeyEvent::new(KeyCode::Up, KeyModifiers::NONE);
    let caps_lock = KeyEvent::new(KeyCode::CapsLock, KeyModifiers::NONE);

    assert_eq!(pane.forward_key(&caps_lock), Ok(false));
    assert_eq!(pane.forward_key(&up), Ok(true));
    wait_for_end(&pane);
    let received: String = pane.live_text().split_whitespace().collect();
    assert!(received.ends_with("033OA"), "{received}");
}

/// A job of an interactive shell has a process group of its own, which a
/// hang-up of the program's group alone does not reach.
#[test]
fn dropping_a_pane_ends_a_job_the_program_left_behind() {
    let directory = tempfile::tempdir().expect("a directory");
    let marker = directory.path().join("job");
    let environment = [("MARKER".to_owned(), marker.display().to_string())];
    let pane = create_pane_from_command(
        "set -m; sh -c 'trap \"\" HUP; echo $$ > \"$MARKER.new\"; mv \"$MARKER.new\" \"$MARKER\"; \
         while :; do sleep 1; done' & wait",
        &environment,
        directory.path(),
    )
    .expect("start a program");
    wait_until("the job runs", || marker.is_file());
    let job = std::fs::read_to_string(&marker).expect("the job's process id");
    let is_running = || {
        std::process::Command::new("kill")
            .args(["-0", job.trim()])
            .output()
            .is_ok_and(|output| output.status.success())
    };
    assert!(is_running());

    drop(pane);

    wait_until("the job ends", || !is_running());
}

#[test]
fn input_that_never_reached_the_program_is_reported() {
    let mut pane = start("read line");
    let mut never_written = PaneWrite::new("too late");
    never_written.settle = Duration::from_secs(60);

    pane.write(&[PaneWrite::new("a line\r"), never_written])
        .expect("a running program");
    wait_for_end(&pane);

    wait_until("the failure is reported", || {
        matches!(
            AgentTransport::take_error(&mut pane),
            Some(AgentError::Transport(_))
        )
    });
}
```

In `src/tui/app_brain/tests/fixtures/recording.rs`, replace:

```rust
    inputs: Vec<Vec<u8>>,
```

with:

```rust
    inputs: Vec<Vec<u8>>,
    transfer_errors: std::collections::VecDeque<String>,
```

In `src/tui/app_brain/tests/fixtures/recording.rs`, replace:

```rust

    pub(crate) fn shutdowns(&self) -> usize {
```

with:

```rust

    pub(crate) fn fail_a_transfer(&self, message: &str) {
        self.0
            .lock()
            .expect("transport recording")
            .transfer_errors
            .push_back(message.to_owned());
    }

    pub(crate) fn shutdowns(&self) -> usize {
```

In `src/tui/app_brain/tests/fixtures/recording.rs`, replace:

```rust
            .push(input.flattened());
        Ok(())
    }
```

with:

```rust
            .push(input.flattened());
        Ok(())
    }

    fn take_error(&mut self) -> Option<AgentError> {
        let mut state = self.recording.0.lock().expect("transport recording");
        state.transfer_errors.pop_front().map(AgentError::Transport)
    }
```

In `src/tui/app_brain/tests/lifecycle.rs`, after:

```rust
    assert_eq!(app.brain.interactive_agent_session_id(), Some(rotated));
}
```

add:

```rust

#[test]
fn text_that_did_not_reach_an_agent_is_said() {
    let temporary = tempfile::tempdir().unwrap();
    let cli = Cli::parse_from(["tasks"]);
    let mut app = test_app(&temporary, &cli, AgentKind::Claude);
    let recording = TransportRecording::default();
    app.brain.replace_brain_transport(recording.transport());
    assert!(app.open_or_focus_brain(None));

    recording.fail_a_transfer("the program's input could not be written");
    app.tick_manual_sessions();

    assert!(matches!(
        app.status.flash(),
        Some(crate::tui::modal_state::FlashKind::Error(text))
            if text.contains("the program's input could not be written")
    ));
}
```

Keep the upgraded tests listed immediately after this block. Use this
as the new fixture and set of cursor, snapshot and history tests.

Replace all of `src/tui/app_brain/tests/panel_screen.rs` with:

```rust
//! What an agent prints, as the brain panel draws it.

use ratatui::{
    Terminal,
    backend::TestBackend,
    buffer::Cell,
    layout::Position,
    style::{Color, Modifier},
};

use super::*;
use crate::agent::create_pane_from_command;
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
        let panel =
            create_pane_from_command(&command, &[], temporary.path()).expect("start a program");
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
        screen.wait_until(last_word, |agent| {
            agent.snapshot().expect("a snapshot").contains(last_word)
        });
        screen.draw();
        screen
    }

    fn wait_until(&mut self, awaited: &str, is_reached: impl Fn(&AgentController) -> bool) {
        for _ in 0..12_000 {
            if is_reached(self.agent()) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("the program never got to {awaited:?}");
    }

    fn agent(&mut self) -> &mut AgentController {
        self.app.brain.main_controller_mut().expect("an agent")
    }

    fn draw(&mut self) {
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

    /// Where the terminal's own cursor is. `None` when it is hidden.
    const fn cursor(&self) -> Option<Position> {
        let backend = self.terminal.backend();
        if backend.cursor_visible() {
            Some(backend.cursor_position())
        } else {
            None
        }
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

#[test]
fn replacements_keep_the_following_cell_in_the_panel_and_snapshot() {
    let mut screen = Screen::showing(
        r"printf 'a\377b|a\344\270b|a\357\277\275b|a\341\237\230b|done'",
        "done",
    );
    let text = "a\u{fffd}b|a\u{fffd}b|a\u{fffd}b|a\u{fffd}b|done";
    let first = screen.find(text).expect("all four replacements are drawn");
    let buffer = screen.terminal.backend().buffer();
    for offset in [1, 5, 9, 13] {
        assert_eq!(buffer[(first.x + offset, first.y)].symbol(), "\u{fffd}");
        assert_eq!(buffer[(first.x + offset + 1, first.y)].symbol(), "b");
    }
    let reply = screen.agent().snapshot().expect("reply");
    assert!(reply.contains(text));
    assert!(!reply.contains('\u{fdd0}'));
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

/// Nothing marks the agent's cursor on its text, with or without the keyboard.
#[test]
fn the_cell_under_the_cursor_is_drawn_as_the_agent_printed_it() {
    for (script, symbol) in [
        ("printf one", " "),
        (r"printf 'one\033[3D'", "o"),
        ("printf 'one\u{2588}\\033[1D'", "\u{2588}"),
    ] {
        let mut screen = Screen::showing(script, "one");
        let cursor = screen.cursor().expect("the agent has the keyboard");
        let is_as_printed = |screen: &Screen| {
            let cell = &screen.terminal.backend().buffer()[cursor];
            cell.symbol() == symbol && cell.style() == Cell::default().style()
        };

        assert!(is_as_printed(&screen), "{script}");
        screen.app.shell.focus_tasks();
        screen.draw();
        assert!(is_as_printed(&screen), "{script} without the keyboard");
    }
}

#[test]
fn the_cursor_is_where_typing_goes() {
    let mut screen = Screen::showing("printf prompt", "prompt");
    let text = screen.find("prompt").expect("the prompt is drawn");
    let in_agent = Some(Position::new(text.x + 6, text.y));
    assert_eq!(screen.cursor(), in_agent);

    screen.app.shell.focus_tasks();
    screen.draw();
    assert_eq!(screen.cursor(), None);

    screen.app.tasks.enter_search();
    screen.draw();
    let in_search = screen.cursor().expect("the search has the keyboard");
    assert!(in_search.x < text.x, "{in_search:?}");

    screen.app.shell.focus_brain();
    screen.draw();
    assert_eq!(screen.cursor(), in_agent);
}

#[test]
fn an_agent_that_hides_its_cursor_or_has_ended_has_none() {
    let hidden = Screen::showing(r"printf 'ready\033[?25l'", "ready");
    assert_eq!(hidden.cursor(), None);

    let mut ended = Screen::showing("printf bye; exit", "bye");
    ended.wait_until("the program ended", |agent| {
        agent.is_alive() == Ok(false)
    });
    ended.draw();
    assert!(ended.find("bye").is_some());
    assert_eq!(ended.cursor(), None);
}

/// The cursor belongs to the agent's own row, never to one of the history.
#[test]
fn the_cursor_leaves_with_its_row_and_comes_back() {
    let mut screen = Screen::showing(&format!("{NUMBERED_ROWS}; printf '\\033[3A mark'"), "mark");
    let cursor = screen.cursor().expect("the agent has the keyboard");

    screen.agent().scroll_up(2).expect("scroll");
    screen.draw();
    assert_eq!(
        screen.cursor(),
        Some(Position::new(cursor.x, cursor.y + 2))
    );

    screen.agent().scroll_up(2).expect("scroll");
    screen.draw();
    assert_eq!(screen.cursor(), None);

    screen.agent().scroll_to_bottom().expect("scroll");
    screen.draw();
    assert_eq!(screen.cursor(), Some(cursor));
}
```

Append the following cases from the base to the same module, adapting
the expected cells to the [pane drawing rules](../specs/avandar-tui-pty.md#drawing).

- Keep `a_history_character_cut_by_the_panel_edge_is_blank_until_widened`
  on both sides. A clipped U+4E2D, U+2615 with U+FE0F or U+2B50 with
  U+FE0F leaves a blank with the original red background. Widen and
  require the portable glyph again. Check the single-cell U+26A0 with
  U+FE0F separately. Its base sign fits at the edge.
- For BR-65, draw a warning sign with U+FE0F immediately followed
  by a letter. Record the result before the switch, then require the
  letter in the drawn row and reply. Use the toolkit's portable sign
  and verify the following column. Record the result separately.
- Keep the half-width and Khmer neighbor assertions. Check the letters
  immediately after U+FF9E and U+FF9F and the column after the single
  U+FFFD used for U+17D8. Compare with the pinned drawing and snapshot
  tests. Preserve the split UTF-8 case from the original replacement test
  with two explicit writes separated by an observed acknowledgement.
- In `src/screen_text/tests.rs`, keep the two-frame check for a cut
  character in the last column. Replace the parser and `PseudoTerminal`
  fixture by setting cell `(7, 0)` of the cleared second frame to
  `"中"` before `restore`. Assert that both it and `(0, 1)` are blank.
  The real history and panel edges are covered above. Move the panel-only
  width assertion for U+17D8 to the panel check above.

- [ ] **Step 3: Watch them fail**

Run:

```sh
cargo test --profile fast-test --lib agent::pane
```

Expected: FAIL to compile. `create_agent_pane` and `create_pane_from_command`
are not there, and `AgentTransport` has no `take_error` and no `forward_key`.

- [ ] **Step 4: Put the pane behind the transport**

For both `terminal_screen` methods, first remove the U+FDD0 paragraph
and its preceding blank doc line from the method comment. The pane
provides decoded cells.

The controller hands on keys now, not bytes: only the pane knows which form of
an arrow the program asked for.

Replace all of `src/agent/pane.rs` with:

```rust
//! The terminal an agent runs in: a toolkit pane behind brain's transport.
//!
//! The toolkit owns the process, its terminal, its screen and its end. This
//! file says what brain puts in: a shell command in the workspace's directory,
//! the variables the launch lists and no others, and the two colors an agent
//! asks about. It also writes brain's log lines, which hold counts and never a
//! command, a value or typed text.

use std::{error::Error as _, path::Path, time::Instant};

use avandar_tui_kit::pty::{
    Pane, PaneColors, PaneCommand, PaneEnvironment, PaneSettings, PaneStatus, PaneWrite, PtyError,
};
use crossterm::event::KeyEvent;
use ratatui::{layout::Size, style::Color};

use super::{AgentError, AgentTransport, ChildExitObservation, InputSequence, LaunchSpec};

/// A pane without a program, for one agent session.
///
/// An agent asks its terminal for its two colors and waits for the answer.
/// brain does not know the real ones, so it says white on black.
#[must_use]
pub fn create_agent_pane() -> Pane {
    let mut settings = PaneSettings::default();
    settings.colors = PaneColors {
        foreground: Some(Color::Rgb(0xff, 0xff, 0xff)),
        background: Some(Color::Rgb(0, 0, 0)),
    };
    Pane::new(settings)
}

/// A pane that runs `command` with `/bin/sh -c`, in `directory`.
///
/// # Errors
///
/// [`AgentError::Transport`] when the program could not be started.
pub fn create_pane_from_command(
    command: &str,
    environment: &[(String, String)],
    directory: &Path,
) -> Result<Pane, AgentError> {
    let mut pane = create_agent_pane();
    start_shell_command(&mut pane, command, environment, directory)?;
    Ok(pane)
}

/// `/bin/sh -c` reads no profile, so nothing brings back what was left out of
/// `environment`.
fn start_shell_command(
    pane: &mut Pane,
    command: &str,
    environment: &[(String, String)],
    directory: &Path,
) -> Result<(), AgentError> {
    let variables = environment
        .iter()
        .fold(PaneEnvironment::cleared(), |variables, (name, value)| {
            variables.with_variable(name, value)
        });
    let started = pane.spawn(
        &PaneCommand::new("/bin/sh")
            .with_arguments(["-c", command])
            .with_directory(directory)
            .with_environment(variables),
    );
    let size = pane.size();
    let outcome = match &started {
        Ok(()) => format!("pid={}", pane.child_pid().unwrap_or_default()),
        Err(error) => format!("failed error={}", describe(error)),
    };
    crate::logging::log(format!(
        "pty spawn rows={} cols={} env_keys={} {outcome}",
        size.height,
        size.width,
        environment.len(),
    ));
    started.map_err(|error| to_agent_error(&error))
}

/// What went wrong, with the system's own words when there are any. A pane's
/// errors hold no command, no directory and no text.
fn describe(error: &PtyError) -> String {
    error
        .source()
        .map_or_else(|| error.to_string(), |source| format!("{error}: {source}"))
}

fn to_agent_error(error: &PtyError) -> AgentError {
    AgentError::Transport(describe(error))
}

/// Logs what `result` failed with and passes it on.
fn report<T>(action: &str, result: Result<T, PtyError>) -> Result<T, AgentError> {
    result.map_err(|error| {
        crate::logging::log(format!("pty {action} failed error={}", describe(&error)));
        to_agent_error(&error)
    })
}

impl AgentTransport for Pane {
    fn spawn(&mut self, spec: &LaunchSpec) -> Result<(), AgentError> {
        start_shell_command(self, &spec.command, &spec.environment, &spec.cwd)
    }

    fn send(&mut self, input: InputSequence) -> Result<(), AgentError> {
        let writes: Vec<PaneWrite> = input
            .into_writes()
            .into_iter()
            .map(|write| PaneWrite {
                settle: write.settle,
                bytes: write.bytes,
            })
            .collect();
        report("send", self.write(&writes))
    }

    fn forward_key(&mut self, key: &KeyEvent) -> Result<bool, AgentError> {
        report("key", self.write_key(key))
    }

    fn take_error(&mut self) -> Option<AgentError> {
        let error = Self::take_error(self)?;
        report::<()>("transfer", Err(error)).err()
    }

    fn snapshot(&self) -> String {
        self.live_text()
    }

    fn is_alive(&self) -> bool {
        matches!(
            self.status(),
            Some(PaneStatus::Running | PaneStatus::Unknown)
        )
    }

    fn exit_observation(&self) -> ChildExitObservation {
        match self.status() {
            Some(PaneStatus::Running) => ChildExitObservation::Running,
            Some(PaneStatus::Exited(exit)) => ChildExitObservation::Exited {
                success: exit.is_success(),
            },
            _ => ChildExitObservation::Unknown,
        }
    }

    fn shutdown(&mut self) -> Result<(), AgentError> {
        let started = Instant::now();
        let ended = report("shutdown", Self::shutdown(self))?;
        if let Some(exit) = ended.exit {
            crate::logging::log(format!(
                "pty child exited code={:?} signal={:?} elapsed_ms={}",
                exit.code,
                exit.signal,
                started.elapsed().as_millis()
            ));
        }
        Ok(())
    }

    fn terminal_screen(&self) -> Option<&Pane> {
        Some(self)
    }

    fn resize(&mut self, rows: u16, cols: u16) {
        let _ = report("resize", Self::resize(self, Size::new(cols, rows)));
    }

    fn scroll_up(&mut self, rows: usize) {
        self.scroll_by(-to_row_count(rows));
    }

    fn scroll_down(&mut self, rows: usize) {
        self.scroll_by(to_row_count(rows));
    }

    fn scroll_to_bottom(&mut self) {
        self.scroll_to_end();
    }

    fn terminal_rows(&self) -> u16 {
        self.size().height
    }

    fn child_pid(&self) -> Option<u32> {
        Self::child_pid(self)
    }
}

fn to_row_count(rows: usize) -> i32 {
    i32::try_from(rows).unwrap_or(i32::MAX)
}

#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod tests;
```

In `src/agent/mod.rs`, replace:

```rust
};
pub use session::{
```

with:

```rust
};
pub use pane::{create_agent_pane, create_pane_from_command};
pub use session::{
```

In `src/agent/controller/mod.rs`, replace:

```rust
use std::sync::{Arc, RwLock};
```

with:

```rust
use std::sync::Arc;

use avandar_tui_kit::pty::{Pane, PaneModes, key_to_bytes};
use crossterm::event::KeyEvent;
```

In `src/agent/controller/mod.rs`, replace:

```rust

    /// End the active frontend child and confirm that the exact child exited.
```

with:

```rust

    /// Deliver a key the way the child expects it now. `false` when the key has
    /// no bytes.
    fn forward_key(&mut self, key: &KeyEvent) -> Result<bool, AgentError> {
        let Some(bytes) = key_to_bytes(key, PaneModes::default()) else {
            return Ok(false);
        };
        self.send(InputSequence::bytes(bytes)).map(|()| true)
    }

    /// The oldest failed read or write that nobody has taken yet.
    fn take_error(&mut self) -> Option<AgentError> {
        None
    }

    /// End the active frontend child and confirm that the exact child exited.
```

In `src/agent/controller/mod.rs`, replace:

```rust
    /// Terminal screen exposed by transports that render an interactive pane.
    fn terminal_screen(&self) -> Option<Arc<RwLock<vt100::Parser>>> {
```

with:

```rust
    /// The pane to draw, for transports that have one.
    fn terminal_screen(&self) -> Option<&Pane> {
```

In `src/agent/controller/mod.rs`, replace:

```rust
    /// Forward frontend-neutral terminal bytes that are not a semantic submit.
```

with:

```rust
    /// Forward a key that is not a semantic submit. `false` when the key has no
    /// bytes in a terminal.
```

In `src/agent/controller/mod.rs`, replace:

```rust
    /// Returns an error when the transport cannot deliver the bytes.
    pub fn forward_terminal_input(&mut self, bytes: Vec<u8>) -> Result<(), AgentError> {
        self.transport.send(InputSequence::bytes(bytes))
```

with:

```rust
    /// Returns an error when the transport cannot deliver the key.
    pub fn forward_key(&mut self, key: &KeyEvent) -> Result<bool, AgentError> {
        self.transport.forward_key(key)
    }

    /// The oldest failed read or write that nobody has taken yet.
    pub fn take_error(&mut self) -> Option<AgentError> {
        self.transport.take_error()
```

In `src/agent/controller/mod.rs`, replace:

```rust
    /// Terminal screen for rendering an interactive transport.
    pub fn terminal_screen(&self) -> Result<Option<Arc<RwLock<vt100::Parser>>>, AgentError> {
```

with:

```rust
    /// The pane to draw, for an interactive transport.
    pub fn terminal_screen(&self) -> Result<Option<&Pane>, AgentError> {
```

- [ ] **Step 5: Use it everywhere**

In `src/tui/app_brain/receiver/launch/mod.rs`, replace:

```rust
use crate::agent::{AgentController, HookMetadata};
use crate::pty_pane::PtyPane;
```

with:

```rust
use crate::agent::{AgentController, HookMetadata, create_agent_pane};
```

In `src/tui/app_brain/receiver/launch/mod.rs`, replace:

```rust
    Box::new(PtyPane::new(24, 80))
```

with:

```rust
    Box::new(create_agent_pane())
```

In `src/tui/app_brain/receiver/launch/mod.rs`, replace:

```rust
        .unwrap_or_else(|| Box::new(PtyPane::new(24, 80)))
```

with:

```rust
        .unwrap_or_else(|| Box::new(create_agent_pane()))
```

In `src/tui/app_manual_session/launch.rs`, replace:

```rust
    Box::new(crate::pty_pane::PtyPane::new(24, 80))
```

with:

```rust
    Box::new(crate::agent::create_agent_pane())
```

In `src/tui/app_skill_session/lifecycle.rs`, replace:

```rust
use crate::agent::{AgentSession, HookMetadata, LaunchRequest, SessionPlan};
use crate::pty_pane::PtyPane;
```

with:

```rust
use crate::agent::{AgentSession, HookMetadata, LaunchRequest, SessionPlan, create_agent_pane};
```

In `src/tui/app_skill_session/lifecycle.rs`, replace:

```rust
fn session_transport(_app: &mut App) -> Box<dyn crate::agent::AgentTransport> {
    Box::new(PtyPane::new(24, 80))
```

with:

```rust
fn session_transport(_app: &mut App) -> Box<dyn crate::agent::AgentTransport> {
    Box::new(create_agent_pane())
```

In `src/tui/app_skill_session/lifecycle.rs`, replace:

```rust
    }
    Box::new(PtyPane::new(24, 80))
```

with:

```rust
    }
    Box::new(create_agent_pane())
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
//! Rendering the brain panel: the bordered agent PTY (via `tui-term`), its
```

with:

```rust
//! Rendering the brain panel: the bordered agent pane, its
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust

use ratatui::{
```

with:

```rust

use avandar_tui_kit::pty::{PaneView, PaneViewState};
use ratatui::{
```

In `src/tui/draw/brain_panel.rs`, delete:

```rust
use tui_term::widget::PseudoTerminal;
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
    // Resize the active PTY + parser to match the inner terminal area. No-op
    // when dimensions match, so this is safe to call every frame.
```

with:

```rust
    // Resize the active pane to the inner terminal area. No-op when the size is
    // the same, so this is safe to call every frame.
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
    if let Some(screen) = context
```

with:

```rust
    if let Some(pane) = context
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
        if let Ok(parser) = screen.read() {
            let screen = parser.screen();
            let widget = PseudoTerminal::new(screen);
            f.render_widget(widget, term_area);
            screen_text::blank_cut_characters(f.buffer_mut(), term_area, screen);
            screen_text::match_panel_widths(f.buffer_mut(), term_area);

            // Place the real terminal cursor over the inner cursor when the
            // brain panel is focused; otherwise leave it on the tasks side.
            if focused && alive && !closing && !screen.hide_cursor() {
                let (row, col) = screen.cursor_position();
                let cx = term_area.x.saturating_add(col);
                let cy = term_area.y.saturating_add(row);
                f.set_cursor_position((cx, cy));
            }
```

with:

```rust
        let mut view = PaneViewState::default();
        f.render_stateful_widget(
            PaneView::new(pane).focused(focused && !closing),
            term_area,
            &mut view,
        );
        // Without the keyboard the pane has no cursor, and the active view sets its own.
        if let Some(cursor) = view.cursor() {
            f.set_cursor_position(cursor);
```

In `src/tui/handlers/input.rs`, replace:

```rust
use crate::tui::keymap::{key_to_bytes, panel_at};
```

with:

```rust
use crate::tui::keymap::panel_at;
```

In `src/tui/handlers/input.rs`, replace:

```rust
/// its vt100 scrollback. Modals are captive, so wheel events are ignored
```

with:

```rust
/// its history. Modals are captive, so wheel events are ignored
```

In `src/tui/handlers/input.rs`, replace:

```rust
    let mut alive = app
```

with:

```rust
    let alive = app
```

In `src/tui/handlers/input.rs`, delete:

```rust
    let Some(bytes) = key_to_bytes(k) else {
        return false;
    };
    alive = app
        .brain
        .main_controller()
        .is_some_and(|controller| controller.is_alive().unwrap_or(false));
    if !alive {
        return false;
    }
```

In `src/tui/handlers/input.rs`, replace:

```rust
        let result = if starts_turn {
            controller.submit_now()
        } else {
            controller.forward_terminal_input(bytes)
        };
        if let Err(error) = result {
```

with:

```rust
        let result = if starts_turn {
            controller.submit_now()
        } else {
            controller.forward_key(k).map(|_| ())
        };
        if let Err(error) = result {
```

In `src/tui/handlers/input.rs`, replace:

```rust
    if let Some(bytes) = key_to_bytes(k)
        && let Some(controller) = app.active_brain_controller_mut()
    {
```

with:

```rust
    if let Some(controller) = app.active_brain_controller_mut() {
```

In `src/tui/handlers/input.rs`, replace:

```rust
        let result = if brain_key_starts_turn(k.code) {
            controller.submit_now()
        } else {
            controller.forward_terminal_input(bytes)
        };
        if let Err(error) = result {
```

with:

```rust
        let result = if brain_key_starts_turn(k.code) {
            controller.submit_now()
        } else {
            controller.forward_key(k).map(|_| ())
        };
        if let Err(error) = result {
```

- [ ] **Step 6: Report lost text**

In `src/tui/state/brain/sessions.rs`, replace:

```rust

    pub(super) fn live_skill_tokens(&self) -> Vec<String> {
```

with:

```rust

    pub(super) fn controllers_mut(&mut self) -> impl Iterator<Item = &mut AgentController> {
        self.tabs.iter_mut().map(|tab| &mut tab.controller)
    }

    pub(super) fn live_skill_tokens(&self) -> Vec<String> {
```

In `src/tui/state/brain.rs`, replace:

```rust

    pub(crate) fn shutdown_controllers(&mut self) -> Vec<AgentError> {
```

with:

```rust

    /// Failed reads and writes of every open agent since the last call.
    pub(crate) fn take_transfer_errors(&mut self) -> Vec<AgentError> {
        self.main
            .iter_mut()
            .chain(self.session_tabs.controllers_mut())
            .flat_map(|controller| std::iter::from_fn(|| controller.take_error()))
            .collect()
    }

    pub(crate) fn shutdown_controllers(&mut self) -> Vec<AgentError> {
```

In `src/tui/app_manual_session/lifecycle.rs`, replace:

```rust
use crate::tui::app_brain::launch::arrival::ExitedPanel;
```

with:

```rust
use crate::tui::app_brain::launch::arrival::ExitedPanel;
use crate::tui::modal_state::FlashKind;
```

In `src/tui/app_manual_session/lifecycle.rs`, replace:

```rust
    pub(crate) fn tick_manual_sessions(&mut self) {
```

with:

```rust
    /// Says when text did not get to an agent, or its output did not get here.
    fn report_transfer_errors(&mut self) {
        for error in self.brain.take_transfer_errors() {
            self.status.set_flash(FlashKind::Error(format!(
                "{}: {error}",
                self.context.agent_kind().label()
            )));
        }
    }

    pub(crate) fn tick_manual_sessions(&mut self) {
        self.report_transfer_errors();
```

- [ ] **Step 7: Delete what the toolkit replaces**

Delete `src/pty_pane.rs`.

Delete `src/pty_pane/shutdown.rs`.

Delete `src/pty_pane/shutdown_tests.rs`.

Delete `src/pty_pane/tests.rs` and its children `tests/gate.rs` and
`tests/screen.rs`. Remove `src/pty_pane/narrow.rs`, `narrow/tests.rs`
and `replacement.rs` with them.

In `src/screen_text.rs` remove the `PLACEHOLDER` import and that branch
of `original`, the two functions `blank_cut_characters` and
`match_panel_widths` and the unused `Rect` import. Keep the app's text
and frame conversions. In `src/screen_text/tests.rs` remove only the
old U+17D8 fixture after its panel replacement is in place. Keep the
other frame checks. Include both files in the commit.

```sh
git add src/screen_text.rs src/screen_text/tests.rs
```

In `src/lib.rs`, delete:

```rust
pub mod pty_pane;
```

In `src/tasks/mod.rs`, replace:

```rust
//! `session` / `state` / `pty_pane` / `plan` infrastructure shared with the
```

with:

```rust
//! `session` / `state` / `plan` infrastructure shared with the
```

In `src/tui/keymap.rs`, replace:

```rust
//! Pure key-decision helpers + PTY byte encoding (no `App` mutation).
```

with:

```rust
//! Pure key-decision helpers (no `App` mutation).
```

In `src/tui/keymap.rs`, delete:

```rust
/// Translate a crossterm `KeyEvent` to the byte sequence a typical
/// xterm-256color terminal would emit. Sequences cover what Claude Code's
/// readline-style prompt actually uses: chars, control codes, arrows,
/// Home/End, PgUp/PgDn, Tab, BackTab, Backspace, Enter, Esc.
pub(crate) fn key_to_bytes(k: &crossterm::event::KeyEvent) -> Option<Vec<u8>> {
    let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
    let alt = k.modifiers.contains(KeyModifiers::ALT);
    let bytes = match k.code {
        KeyCode::Char(c) => {
            if ctrl {
                // Ctrl+A..Ctrl+Z (and a few common symbols) collapse to
                // 0x01..0x1A. Anything else, send literal.
                let lower = c.to_ascii_lowercase();
                if lower.is_ascii_lowercase() {
                    vec![(lower as u8) - b'a' + 1]
                } else if c == ' ' {
                    vec![0]
                } else {
                    let mut buf = [0u8; 4];
                    c.encode_utf8(&mut buf).as_bytes().to_vec()
                }
            } else if alt {
                // ESC + char is the conventional Meta encoding.
                let mut buf = [0u8; 4];
                let s = c.encode_utf8(&mut buf);
                let mut out = Vec::with_capacity(s.len() + 1);
                out.push(0x1B);
                out.extend_from_slice(s.as_bytes());
                out
            } else {
                let mut buf = [0u8; 4];
                c.encode_utf8(&mut buf).as_bytes().to_vec()
            }
        }
        KeyCode::Enter => vec![b'\r'],
        KeyCode::Tab => vec![b'\t'],
        KeyCode::BackTab => vec![0x1B, b'[', b'Z'],
        // 0x7F (DEL) is what xterm sends for Backspace by default and what
        // most modern readline-based programs (including Claude Code)
```

In `src/tui/keymap.rs`, delete:

```rust
        KeyCode::Backspace => vec![0x7F],
        KeyCode::Esc => vec![0x1B],
        KeyCode::Left => vec![0x1B, b'[', b'D'],
        KeyCode::Right => vec![0x1B, b'[', b'C'],
        KeyCode::Up => vec![0x1B, b'[', b'A'],
        KeyCode::Down => vec![0x1B, b'[', b'B'],
        KeyCode::Home => vec![0x1B, b'[', b'H'],
        KeyCode::End => vec![0x1B, b'[', b'F'],
        KeyCode::PageUp => vec![0x1B, b'[', b'5', b'~'],
        KeyCode::PageDown => vec![0x1B, b'[', b'6', b'~'],
        KeyCode::Delete => vec![0x1B, b'[', b'3', b'~'],
        KeyCode::Insert => vec![0x1B, b'[', b'2', b'~'],
        KeyCode::F(n) => match n {
            1 => vec![0x1B, b'O', b'P'],
            2 => vec![0x1B, b'O', b'Q'],
            3 => vec![0x1B, b'O', b'R'],
            4 => vec![0x1B, b'O', b'S'],
            5 => vec![0x1B, b'[', b'1', b'5', b'~'],
            6 => vec![0x1B, b'[', b'1', b'7', b'~'],
            7 => vec![0x1B, b'[', b'1', b'8', b'~'],
            8 => vec![0x1B, b'[', b'1', b'9', b'~'],
            9 => vec![0x1B, b'[', b'2', b'0', b'~'],
            10 => vec![0x1B, b'[', b'2', b'1', b'~'],
            11 => vec![0x1B, b'[', b'2', b'3', b'~'],
            12 => vec![0x1B, b'[', b'2', b'4', b'~'],
            _ => return None,
        },
        _ => return None,
    };
    Some(bytes)
}

```

One line of a comment is left of `key_to_bytes`. Run:

```sh
perl -ni -e 'print unless /Some legacy programs want 0x08/' src/tui/keymap.rs
grep -c 'legacy programs' src/tui/keymap.rs
```

Expected: `0`.

The manifest keeps two of the crates for tests, which run brain itself in a
terminal and read its screen.

In `Cargo.toml`, replace:

```toml
# How brain borrows the terminal and gives it back, also after a crash. Pinned to
# one commit, and moved on purpose. See docs/architecture.md, "Dependencies".
```

with:

```toml
# How brain borrows the terminal and gives it back, also after a crash, and the
# panes agents run in. Pinned to one commit, and moved on purpose. See
# docs/architecture.md, "Dependencies".
```

In `Cargo.toml`, replace:

```toml
# Safe descriptor iteration, non-reaping process observation, UID checks, and
# Unix-socket operations support confined cleanup, PID/PGID-safe PTY teardown,
# plus bounded shared-control-plane deadlines without unsafe code.
# This crate was already present through portable-pty.
nix = { version = "0.28", features = ["dir", "event", "fs", "poll", "signal", "socket", "user"] }
```

with:

```toml
# Safe descriptor iteration, UID checks, process-group signals, and Unix-socket
# operations support confined cleanup, bounded command probes, plus bounded
# shared-control-plane deadlines without unsafe code.
nix = { version = "0.28", features = ["dir", "fs", "poll", "signal", "socket", "user"] }
```

In `Cargo.toml`, delete:

```toml
# PTY-backed brain panel: portable-pty spawns the selected agent frontend,
# vt100 parses its byte stream into a screen buffer, and tui-term renders that
# buffer inside ratatui. Mirrors the `tasks` sibling project's stack.
portable-pty = "0.9"
```

In `Cargo.toml`, delete:

```toml
tui-term = "0.3"
```

In `Cargo.toml`, delete:

```toml
vt100 = "0.16"
```

In `Cargo.toml`, replace:

```toml
[dev-dependencies]
```

with:

```toml
[dev-dependencies]
# Tests run brain itself in a terminal and read its screen.
portable-pty = "0.9"
```

In `Cargo.toml`, replace:

```toml
tempfile = "3"

[lints]
```

with:

```toml
tempfile = "3"
vt100 = "0.16"

[lints]
```

- [ ] **Step 8: Follow the new names in the tests**

In `src/tui/app_brain/tests/mod.rs`, delete:

```rust
use crate::pty_pane::PtyPane;
```

In `src/tui/app_brain/tests/fixtures/session_support.rs`, replace:

```rust
use super::super::*;

pub(crate) fn live_panel(root: &Path) -> PtyPane {
    PtyPane::spawn_shell_command_with_env("cat", &[], root, 24, 80).expect("spawn panel")
}

pub(crate) fn panel_controller(app: &App, panel: PtyPane) -> AgentController {
```

with:

```rust
use avandar_tui_kit::pty::Pane;

use super::super::*;
use crate::agent::create_pane_from_command;

pub(crate) fn live_panel(root: &Path) -> Pane {
    create_pane_from_command("cat", &[], root).expect("spawn panel")
}

pub(crate) fn panel_controller(app: &App, panel: Pane) -> AgentController {
```

In `src/tui/app_brain/tests/fixtures/session_support.rs`, replace:

```rust
    panel: PtyPane,
```

with:

```rust
    panel: Pane,
```

In `src/tui/app_brain/tests/fixtures/session_support.rs`, replace:

```rust
pub(crate) fn capture_panel(root: &Path) -> PtyPane {
    PtyPane::spawn_shell_command_with_env(
```

with:

```rust
pub(crate) fn capture_panel(root: &Path) -> Pane {
    create_pane_from_command(
```

In `src/tui/app_brain/tests/fixtures/session_support.rs`, delete:

```rust
        24,
        80,
```

In `src/tui/app_brain/tests/manual_session/launch_races.rs`, replace:

```rust
    AgentError, AgentTransport, ChildExitObservation, InputSequence, LaunchSpec, compiled_fixture,
};
use crate::pty_pane::PtyPane;
```

with:

```rust
    AgentError, AgentTransport, ChildExitObservation, InputSequence, LaunchSpec,
    compiled_fixture, create_agent_pane, create_pane_from_command,
};
```

In `src/tui/app_brain/tests/manual_session/launch_races.rs`, replace:

```rust
    let unspawned = PtyPane::new(24, 80);
```

with:

```rust
    let unspawned = create_agent_pane();
```

In `src/tui/app_brain/tests/manual_session/launch_races.rs`, replace:

```rust
    let ok_pane = PtyPane::spawn_shell_command_with_env("exit 0", &[], tmp.path(), 24, 80)
        .expect("spawn exit 0");
```

with:

```rust
    let ok_pane = create_pane_from_command("exit 0", &[], tmp.path()).expect("spawn exit 0");
```

In `src/tui/app_brain/tests/manual_session/launch_races.rs`, replace:

```rust
    let fail_pane = PtyPane::spawn_shell_command_with_env("exit 1", &[], tmp.path(), 24, 80)
        .expect("spawn exit 1");
```

with:

```rust
    let fail_pane = create_pane_from_command("exit 1", &[], tmp.path()).expect("spawn exit 1");
```

In `tests/agent_and_tui_logging.rs`, replace:

```rust
    LaunchRequest, LaunchSpec, SessionPlan,
```

with:

```rust
    LaunchRequest, LaunchSpec, SessionPlan, create_pane_from_command,
```

In `tests/agent_and_tui_logging.rs`, delete:

```rust
use brain::pty_pane::PtyPane;
```

In `tests/agent_and_tui_logging.rs`, replace:

```rust
    let mut pane =
        PtyPane::spawn_shell_command_with_env("exit 3", &env, &cwd, 24, 80).expect("pty spawn");
```

with:

```rust
    let mut pane = create_pane_from_command("exit 3", &env, &cwd).expect("pty spawn");
```

In `tests/agent_and_tui_logging.rs`, replace:

```rust
    let _ = pane.shutdown();
    // Give the waiter thread a moment to record its log line.
    std::thread::sleep(std::time::Duration::from_millis(100));
```

with:

```rust
    AgentTransport::shutdown(&mut pane).expect("nothing is left to end");
```

In `tests/agent_and_tui_logging.rs`, replace:

```rust
        log_after_pty.contains("pty child exited"),
```

with:

```rust
        log_after_pty.contains("pty child exited code=Some(3)"),
```

In `tests/tui_receiver_dispatch_architecture/analysis.rs`, replace:

```rust
            "forward_terminal_input" => Some("interactive AgentController forward_terminal_input"),
```

with:

```rust
            "forward_key" => Some("interactive AgentController forward_key"),
```

In `tests/tui_receiver_dispatch_architecture/round_sixteen_mutations.rs`, replace:

```rust
            "forward_terminal_input",
            "controller.forward_terminal_input(b'p');",
            "interactive AgentController forward_terminal_input",
```

with:

```rust
            "forward_key",
            "controller.forward_key(&key);",
            "interactive AgentController forward_key",
```

In `tests/fixtures/m1/launcher.py`, replace:

```python
       Real receiver and skill children always run inside a Brain PtyPane (TTY). */
```

with:

```python
       Real receiver and skill children always run inside a Brain pane (TTY). */
```

In `tests/fixtures/m1/proc_observer.py`, replace:

```python
        # whereas real frontend sessions always run inside a distinct PtyPane slave PTY.
```

with:

```python
        # whereas real frontend sessions always run inside a pane of their own.
```

In `tests/fixtures/m1/test_provenance.py`, replace:

```python
            (503, 500, "/opt/tools/claude", "ttys006"),         # real PtyPane session child
```

with:

```python
            (503, 500, "/opt/tools/claude", "ttys006"),         # real session child
```

- [ ] **Step 9: Watch them pass**

Run:

```sh
cargo test --profile fast-test --lib
cargo test --profile fast-test --test agent_and_tui_logging --test tui_receiver_dispatch_architecture
```

Run the focused groups as well. Require all suites to pass.

```sh
cargo test --profile fast-test --lib agent::pane::tests::
cargo test --profile fast-test --lib -- panel_screen:: screen_text::tests screen_surfaces::
```

Require the eight existing pane cases, `tiny_panels_keep_the_reader_and_reply_usable`
and on macOS `a_fast_exit_returns_before_the_app_observes_it`. Require
all seven panel tests and the upgraded rendering cases above. Record both
revisions and the delayed observer result for BR-63. For BR-64 retain
the pinned decoding and minimum-size checks alongside the app assertions. A blank snapshot, a
missing following column or a visible U+FDD0 fails the adoption.

- [ ] **Step 10: Bring the docs along**

Three old lines hold a dash this plan does not repeat. They are changed by
command:

```sh
perl -ni -e 'print unless /^  pty_pane\.rs /' docs/README.md
perl -0pi -e 's/^- `portable-pty` \+ `vt100` \+ `tui-term`.*?\n(?=- )//ms' docs/architecture.md
perl -pi -e 's/command-probe, `PtyPane`, skill-signal/command-probe, agent pane, skill-signal/' docs/testing.md
grep -c 'pty_pane.rs' docs/README.md; grep -c '`tui-term`:\|+ `tui-term`' docs/architecture.md; grep -c '`PtyPane`, skill' docs/testing.md
```

Expected: `0 0 0`.

In `docs/architecture.md`, replace:

```markdown
       │    └─ PtyPane clears inherited env, spawns the complete spec, and carries bytes
```

with:

```markdown
       │    └─ agent::pane clears inherited env and runs the complete spec in a toolkit pane
```

In `docs/architecture.md`, replace:

```markdown
`PtyPane` implements `AgentTransport`. The main panel stores an
```

with:

```markdown
The toolkit's `Pane` implements `AgentTransport`. The main panel stores an
```

In `docs/architecture.md`, replace:

```markdown
currently reserved and empty; `PtyPane` does not consume a second hook channel.
```

with:

```markdown
currently reserved and empty; the pane does not consume a second hook channel.
```

In `docs/architecture.md`, replace:

```markdown
crate-level `session` / `state` / `pty_pane` shared with the brain-search view.
```

with:

```markdown
crate-level `session` / `state` shared with the brain-search view.
```

In `docs/architecture.md`, replace:

```markdown
### `pty_pane.rs`
`PtyPane` is a dormant-capable `AgentTransport` that spawns a complete
`LaunchSpec` under a pseudoterminal (`portable-pty`),
streams its bytes through a `vt100` parser, and exposes the screen for
rendering. Reader / writer / non-reaping leader-observer threads; `send` /
`resize` / `scroll_*` / `is_alive`. `src/pty_pane/shutdown.rs` owns the
non-reaping leader-exit observer (`kqueue` `EVFILT_PROC` on macOS/BSD,
`waitid(WEXITED | WNOWAIT)` on Linux), attached immediately after
`spawn_command`, that keeps the leader unreaped as a zombie pinning PID and
PGID in the kernel until `shutdown()` drains the `setsid` process group (with
bounded 3-stage escalation `SIGHUP` 400 ms -> `SIGTERM` 600 ms -> `SIGKILL`
1000 ms, explicit `group_drained` tracking across early-leader-exit and timeout
retries, post-drain leader reaping, and safe `Drop` signaling without
`kill(pgid, ...)` fallback on `ESRCH` plus bounded 50 ms reaping with
asynchronous observer-thread handoff for slow exits). It applies the
spec's selected workspace cwd before
the child starts and has no frontend-specific command or input knowledge. It
clears the inherited process environment, then applies only the launch spec's
selected workspace/actor values, hook metadata, narrow frontend necessities,
and a fixed `TERM`. The command string runs through fixed `/bin/sh -c`, which
preserves configured command parsing without sourcing login or interactive
profiles that could recreate filtered environment values.
`src/pty_pane/replacement.rs` filters the byte stream on its way to the
emulator, across reads, so that U+FFFD and a sequence cut short keep their
column: the emulator gets a placeholder, and the drawn frame and the text
snapshot show U+FFFD. When the stream ends, the reader hands the emulator the
placeholder for a sequence the end cut short. The filter does not track escape sequences, so a U+FFFD or
a cut sequence inside one (in a window title, say) is substituted too. Every
other byte passes unchanged, and the capability query replies read the
unfiltered bytes.
`src/pty_pane/narrow.rs` resizes the emulator, first blanking each wide
character that a narrowing would cut.
Real-PTY transport and shutdown/pinning regressions live in the owned
`pty_pane/tests.rs` and `pty_pane/shutdown_tests.rs` children so
the production modules remain focused on transport and teardown behavior.
```

with:

```markdown
### `agent/pane.rs`
An agent runs in a `Pane` of `avandar-tui-kit`. The toolkit owns the
pseudoterminal, the screen and its history, the bytes of keys and pastes, and
the end of everything the program started. This file is what brain adds:

- A launch runs as `/bin/sh -c`, in the selected workspace's directory. That
  shell parses configured commands and reads no profile, which could bring back
  a variable that was left out.
- The inherited environment is cleared. A program gets what its launch spec
  lists, the basic names every program needs, and `TERM`.
- A program that asks for its colors is told white on black. brain does not know
  the real ones, and an agent without an answer waits for one.
- Log lines hold sizes, counts and exit codes, never a command, a value or text.
- A failed read or write is kept until the next tick, which says so in the status
  line.
```

In `docs/architecture.md`, replace:

```markdown
anyhow), the persistent shell pulls in four crates, all mirroring the `tasks`
sibling so the two projects share a stack:
```

with:

```markdown
anyhow), the persistent shell pulls in these crates:
```

In `docs/architecture.md`, replace:

```markdown
- `avandar-tui-kit` (`term`): borrows the terminal and gives it back, also after
  a crash. It is ratatui's and crossterm's ecosystem in the versions brain
  already uses, so it adds no second copy of either. The manifest pins one
  commit of its repository, and the pin moves on purpose, in a change that says
  what it brings.
```

with:

```markdown
- `avandar-tui-kit` (`term`, `pty`): borrows the terminal and gives it back, also
  after a crash, and runs each agent in a pane. It is built on ratatui and
  crossterm in the versions brain already uses, so it adds no second copy of
  either. The manifest pins one commit of its repository, and the pin moves on
  purpose, in a change that says what it brings.
- `portable-pty` and `vt100`, for tests only: they run brain itself in a terminal
  and read its screen.
```

In `docs/architecture.md`, replace:

```markdown
  `ratatui`, `tui-term` and, through `tui-term`, `vt100`.
```

with:

```markdown
  `ratatui`.
```

In `docs/decisions.md`, replace:

```markdown
`Alt+Enter` on pi), and `PtyPane`'s dedicated writer thread owns the settle
```

with:

```markdown
`Alt+Enter` on pi), and the pane's dedicated writer thread owns the settle
```

In `docs/decisions.md`, replace:

```markdown
`ratatui`, `crossterm`, `tui-term`, `tui-tree-widget` and `vt100` name each
other's types in their public APIs: a tree is drawn into ratatui's `Frame`, the
agent panel's widget reads a `vt100::Screen`, and brain matches on crossterm's
`Event`. Two versions of one of them in a build do not fit together, so they
are upgraded in one change: ratatui 0.30, crossterm 0.29, tui-term 0.3,
tui-tree-widget 0.24 and vt100 0.16. Both manifests declare Rust 1.88, the
oldest version that builds that set.
```

with:

```markdown
`ratatui`, `crossterm`, `tui-tree-widget` and `avandar-tui-kit` name each
other's types in their public APIs: a tree and an agent's pane are drawn into
ratatui's `Frame`, and brain hands crossterm's events to a pane. Two versions of
one of them in a build do not fit together, so they are upgraded in one change:
ratatui 0.30, crossterm 0.29, tui-tree-widget 0.24 and a toolkit built on them.
Both manifests declare Rust 1.88, the oldest version that builds that set.
```

Keep the installer paragraph and the three corrections that follow it.
Revise the note on the old cursor block to describe it in the past tense.
Explain that the toolkit now leaves only the terminal's own cursor.

Keep the history of the upgrade in `docs/decisions.md`. Where it describes
the pane's own workarounds, note that the toolkit now supplies one visible
U+FFFD for a replacement and protects both screen grids on a resize. The
panel and reply snapshots use the same decoded cells. Preserve the notes
about the app's own text, cursor policy and width limits.

In `docs/decisions.md`, replace:

```markdown
## Why PTY teardown pins the leader unreaped and tracks explicit process-group drain (`0.122.56`-`0.122.57`)

**Why `PtyPane` observes leader exit without reaping and keeps the leader as a
zombie until drain completes.**
`portable-pty` launches every child via `setsid()` in `pre_exec`, making the
spawned PID both leader PID and process-group ID (`pgid == pid`). Previously, a
detached waiter thread called `child.wait()` immediately on leader exit (and
logged before updating `exit_status`), which released the PID/PGID back to the
OS while `shutdown()` and `Drop` could still issue `killpg(pgid, ...)` or
`kill(pgid, ...)` against a recycled process group. Worse, `PtyPane::shutdown()`
short-circuited on `!self.is_alive()`, which stranded live process-group
descendants whenever the leader exited early or died during Attempt 1 of a
timed-out shutdown retry.

`src/pty_pane/shutdown.rs` retains `child` on `PtyPane` and attaches a
non-reaping leader-exit observer immediately after `spawn_command` (`kqueue`
`EVFILT_PROC` with `NOTE_EXIT | NOTE_EXITSTATUS` on macOS, `NOTE_EXIT` on other
BSDs, and `waitid(WEXITED | WNOWAIT)` on Linux), updating `exit_status` and
notifying the condition variable BEFORE emitting any log line. Keeping the
leader unreaped pins both PID and PGID in the kernel throughout the bounded
2-second 3-stage escalation (`SIGHUP` 400 ms -> `SIGTERM` 600 ms -> `SIGKILL`
1000 ms) and across any retained-controller timeout retries. On macOS XNU,
`killpg(pgid, 0)` returns `Ok(())` iff at least one live non-zombie member
remains in `pgid` and `EPERM` when only the pinned zombie leader remains; on
Linux, where `killpg(pgid, 0)` succeeds on a zombie leader, `/proc/<pid>/stat`
checks for non-leader live members in `pgid`. `PtyPane` reaps the leader only
after both leader exit and group drain succeed, then clears `child_pid` /
`pinned_pgid` and latches `group_drained = true` so subsequent `shutdown()`
calls and `Drop` become idempotent no-ops that can never signal a recycled PID
or PGID.

**Why `Drop` uses bounded synchronous reaping plus observer-thread handoff for slow exits (`0.122.57`).**
On an undrained `PtyPane`, `Drop` sends best-effort `killpg(pgid, SIGHUP)`
(never falling back to `kill(pgid, ...)` on `ESRCH`), clears `pinned_pgid` /
`child_pid` / `killer` so nothing can ever signal the group again, and polls
`child.try_wait()` for up to `DROP_REAP_GRACE` (50 ms) to reap already-exited
or fast-exiting leaders synchronously. Simply dropping `Box<dyn Child>` when
that 50 ms grace expires would discard the PID without calling `waitpid`,
permanently leaking a `<defunct>` zombie for the rest of the TUI's lifetime
whenever a child takes > 50 ms to exit after `SIGHUP`. Instead, `reap_after_drop`
takes `child` by value and publishes it into a mutex-protected `ReapHandoff`
slot shared with the already-running leader-exit observer thread; once
`kevent`/`waitid` returns, the observer marks itself exited and calls
`child.wait()` (avoiding extra threads and avoiding any Linux `waitid`-vs-`waitpid`
race). If the observer already exited before `Drop` acquires the handoff lock
(or no observer thread was spawned), `Drop` retries one non-blocking
`try_wait()` and falls back to a detached reaper thread on `Ok(None)`, keeping
`Drop` strictly bounded while guaranteeing eventual reaping.
```

with:

```markdown
## Why agents run in the toolkit's panes

brain had its own pseudoterminal, screen, key encoder and teardown. dif had
another set, and each had fixes the other lacked. `avandar-tui-kit` now holds one
of each, tested with real programs on macOS, Linux and Windows, and brain keeps
what is about agents: the command, the environment, the colors and the log.

The rules brain relied on stayed. An ended program is not collected before
everything it left is gone, so no signal reaches a process that took over its
number. The three shutdown stages keep their times. What changed:

- **One cursor says where typing goes.** The drawn block is gone, so nothing
  covers the agent's text, and an agent without the keyboard shows no cursor.
  The terminal's own cursor is at the agent's while its panel has the keyboard,
  the agent runs and shows a cursor, and that row is in view. It used to stand
  on a row of the history while the user read it.
- **A dropped pane ends everything in its session**, also a job in a process
  group of its own and one that ignores a hang-up.
- **Failed reads and writes are said** in the status line. They were only logged.

Function keys with modifiers, modified arrows and the arrow form a program asked
for came with the toolkit's key encoder.
```

In `docs/glossary.md`, replace:

```markdown
| **brain panel** | The live agent chat session in a PTY. Claude is the default; `--codex` / `-cx` selects Codex, and `--pi` / `-pi` selects pi. App-level: the panel does **not** belong to a main view and stays open across a view switch. (Formerly called the *claude panel* in the `tasks` project.) | `src/agent/controller/` (`AgentController`); `src/pty_pane.rs` (`PtyPane` transport); controller ownership in `tui::state::BrainPanelState`; frontend configuration in `tui::state::AppContext` |
```

with:

```markdown
| **brain panel** | The live agent chat session in a PTY. Claude is the default; `--codex` / `-cx` selects Codex, and `--pi` / `-pi` selects pi. App-level: the panel does **not** belong to a main view and stays open across a view switch. (Formerly called the *claude panel* in the `tasks` project.) | `src/agent/controller/` (`AgentController`); `src/agent/pane.rs` (the transport that runs it in a toolkit pane); controller ownership in `tui::state::BrainPanelState`; frontend configuration in `tui::state::AppContext` |
```

In `docs/integrations.md`, replace:

```markdown
controller spawns the selected agent frontend inside a PTY (`pty_pane.rs`).
```

with:

```markdown
controller spawns the selected agent frontend inside a pane (`agent/pane.rs`).
```

In `docs/integrations.md`, replace:

```markdown
pure callers. `PtyPane` implements the frontend-neutral transport and
```

with:

```markdown
pure callers. A toolkit pane implements the frontend-neutral transport and
```

In `docs/integrations.md`, replace:

```markdown
releasing the session lock, so teardown does not depend on `PtyPane::drop`.
`PtyPane::shutdown` (`src/pty_pane/shutdown.rs`) attaches a non-reaping
leader-exit observer immediately after `spawn_command` (`kqueue` `EVFILT_PROC`
with `NOTE_EXIT | NOTE_EXITSTATUS` on macOS, `NOTE_EXIT` on other BSDs, and
`waitid(WEXITED | WNOWAIT)` on Linux) and records leader exit before logging,
keeping the leader unreaped as a zombie to pin both PID and PGID in the kernel
until process-group drain completes. Teardown terminates the PTY child's entire
`setsid` process group within the bounded 2-second budget (`SIGHUP` 400 ms ->
`SIGTERM` 600 ms -> `SIGKILL` 1000 ms) and tracks explicit `group_drained`
state so lingering descendants are still drained when the leader has already
exited (`is_alive() == false`) and across retained-controller retries after a
shutdown timeout (whether the leader exited on Attempt 1 or stayed alive). Once
leader exit and group drain are both confirmed, `PtyPane` reaps the leader,
clears `child_pid` / `pinned_pgid`, and marks `group_drained = true` so later
`shutdown()` calls and `Drop` are idempotent no-ops that never re-signal a
recycled PID or PGID. `Drop` on an undrained pane sends best-effort
`killpg(pgid, SIGHUP)` (never falling back to `kill(pgid, ...)` on `ESRCH`),
clears `pinned_pgid` / `child_pid` / `killer`, and attempts a bounded 50 ms
synchronous `try_wait()` reap; if the leader is still running when that grace
expires, `Drop` hands `child` ownership to the running leader-exit observer
thread's shared handoff slot (with a post-publish check and detached fallback
reaper if the observer already exited) so `Drop` stays strictly bounded while
every child is eventually reaped without leaking a `<defunct>` zombie.
```

with:

```markdown
releasing the session lock, so teardown does not depend on dropping a pane.
The pane's shutdown hangs up (400 ms), asks (600 ms) and kills (1000 ms), and
returns once nothing the program left on its terminal is alive. That covers a
job in a process group of its own, and what outlives the agent itself. A
shutdown that ran out of time can be called again, and a retained controller
does so. A pane that is dropped without one ends the same processes in the
background.
```

In `docs/integrations.md`, replace:

```markdown
delay) rather than one buffer, and `PtyPane`'s writer thread owns the wait so
```

with:

```markdown
delay) rather than one buffer, and the pane's writer thread owns the wait so
```

In `docs/testing.md`, replace:

```markdown
- **PTY transport and scrollback** (`pty_pane/tests.rs`). Environment/profile
  isolation, `scroll_up`/`scroll_down` clamping, and bounded process-group
  shutdown escalation (`SIGHUP` -> `SIGTERM` -> `SIGKILL`, plus terminating
  descendants in the PTY process group that ignore `SIGHUP`). These
  spawn tiny real PTYs; this is the one place we let a child
  process in because it is deterministic and sub-second.
```

with:

```markdown
- **Agent panes** (`agent/pane/tests.rs`). brain's own part, with small real
  programs: which directory and variables one gets, that no shell profile adds
  any, and that a dropped pane leaves no job behind. Each test waits for
  something the program prints. History, key bytes and the shutdown stages are
  the toolkit's and are tested there.
```

- [ ] **Step 11: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add Cargo.toml Cargo.lock src docs tests
git commit -m "refactor: run agents in the toolkit's panes (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 2: A session ends only on what is known

**Files:** Delete `src/agent/controller/exit.rs`,
`src/tui/app_brain/launch/arrival.rs`. Change `src/agent/mod.rs`,
`src/agent/controller/mod.rs`, `src/agent/pane.rs`,
`src/agent/pane/test_support.rs`, `src/tui/app_brain/launch.rs`,
`src/tui/app_brain/lifecycle.rs`, `src/tui/app_brain/mod.rs`,
`src/tui/app_manual_session/lifecycle.rs`, `src/tui/state/brain.rs`,
`src/tui/state/brain/sessions.rs`, `src/tui/state/brain/sessions/manual.rs`, 6
test files, 3 in `docs/`.

- [ ] **Step 1: Write the failing tests**

An established session whose state the system cannot tell stays open. The three
tests about early ends become one, over the same calls the app makes. The test
about `PtyPane`'s own exit states goes away: the toolkit has it.

In `src/agent/pane/test_support.rs`, replace:

```rust
use std::time::{Duration, Instant};

use avandar_tui_kit::pty::Pane;
```

with:

```rust
use std::time::{Duration, Instant};

use avandar_tui_kit::pty::{Pane, PaneExit, PaneStatus};
```

In `src/agent/pane/test_support.rs`, replace:

```rust

/// Waits until `text` is on the screen of `pane`.
```

with:

```rust

/// The exit status for a test transport.
pub(crate) fn ended_status(is_success: bool) -> PaneStatus {
    PaneStatus::Exited(PaneExit::new(Some(u32::from(!is_success)), None))
}

/// Waits until `text` is on the screen of `pane`.
```

In `src/tui/app_brain/tests/fixtures/recording.rs`, replace:

```rust
use super::*;
```

with:

```rust
use avandar_tui_kit::pty::PaneStatus;

use super::*;
use crate::agent::pane::test_support::ended_status;
```

In `src/tui/app_brain/tests/fixtures/recording.rs`, replace:

```rust

    fn is_alive(&self) -> bool {
        self.alive
    }

    fn exit_observation(&self) -> crate::agent::ChildExitObservation {
        if self.alive {
            crate::agent::ChildExitObservation::Running
        } else {
            crate::agent::ChildExitObservation::Exited { success: false }
        }
    }

    fn shutdown(&mut self) -> Result<(), AgentError> {
        self.recording.record(ControllerEvent::Shutdown);
```

with:

```rust

    fn is_alive(&self) -> bool {
        self.alive
    }

    fn exit_observation(&self) -> Option<PaneStatus> {
        if self.alive {
            Some(PaneStatus::Running)
        } else {
            Some(ended_status(false))
        }
    }

    fn shutdown(&mut self) -> Result<(), AgentError> {
        self.recording.record(ControllerEvent::Shutdown);
```

In `src/tui/app_brain/tests/fixtures/recording.rs`, replace:

```rust
    fn exit_observation(&self) -> crate::agent::ChildExitObservation {
        if self.is_alive() {
            crate::agent::ChildExitObservation::Running
        } else {
            crate::agent::ChildExitObservation::Exited { success: false }
```

with:

```rust
    fn exit_observation(&self) -> Option<PaneStatus> {
        if self.is_alive() {
            Some(PaneStatus::Running)
        } else {
            Some(ended_status(false))
```

In `src/tui/app_brain/tests/fixtures/recording.rs`, replace:

```rust

    fn is_alive(&self) -> bool {
        self.alive
    }

    fn exit_observation(&self) -> crate::agent::ChildExitObservation {
        if self.alive {
            crate::agent::ChildExitObservation::Running
        } else {
            crate::agent::ChildExitObservation::Exited { success: false }
        }
    }

    fn shutdown(&mut self) -> Result<(), AgentError> {
        self.alive = false;
```

with:

```rust

    fn is_alive(&self) -> bool {
        self.alive
    }

    fn exit_observation(&self) -> Option<PaneStatus> {
        if self.alive {
            Some(PaneStatus::Running)
        } else {
            Some(ended_status(false))
        }
    }

    fn shutdown(&mut self) -> Result<(), AgentError> {
        self.alive = false;
```

In `src/tui/app_brain/tests/manual_session/launch_races.rs`, replace:

```rust
    AgentError, AgentTransport, ChildExitObservation, InputSequence, LaunchSpec,
    compiled_fixture, create_agent_pane, create_pane_from_command,
```

with:

```rust
    AgentError, AgentTransport, InputSequence, LaunchSpec, compiled_fixture,
```

In `src/tui/app_brain/tests/manual_session/launch_races.rs`, delete:

```rust
    );
}

#[test]
fn pty_pane_exit_observation_distinguishes_clean_exit_failed_exit_and_unspawned() {
    let unspawned = create_agent_pane();
    assert_eq!(unspawned.exit_observation(), ChildExitObservation::Unknown);

    let tmp = tempfile::tempdir().unwrap();
    let ok_pane = create_pane_from_command("exit 0", &[], tmp.path()).expect("spawn exit 0");
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline && ok_pane.exit_observation() == ChildExitObservation::Running {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        ok_pane.exit_observation(),
        ChildExitObservation::Exited { success: true }
    );

    let fail_pane = create_pane_from_command("exit 1", &[], tmp.path()).expect("spawn exit 1");
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline && fail_pane.exit_observation() == ChildExitObservation::Running
    {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        fail_pane.exit_observation(),
        ChildExitObservation::Exited { success: false }
```

In `src/tui/app_brain/tests/manual_session/readiness_queue/mod.rs`, replace:

```rust
use super::*;
use crate::agent::{AgentError, AgentTransport, ChildExitObservation, InputSequence, LaunchSpec};
```

with:

```rust
use avandar_tui_kit::pty::PaneStatus;

use super::*;
use crate::agent::{AgentError, AgentTransport, InputSequence, LaunchSpec};
```

In `src/tui/app_brain/tests/manual_session/readiness_queue/mod.rs`, replace:

```rust
    pub(super) exit_obs: Arc<std::sync::Mutex<ChildExitObservation>>,
```

with:

```rust
    pub(super) exit_obs: Arc<std::sync::Mutex<Option<PaneStatus>>>,
```

In `src/tui/app_brain/tests/manual_session/readiness_queue/mod.rs`, replace:

```rust
    fn exit_observation(&self) -> ChildExitObservation {
        *self.exit_obs.lock().unwrap()
```

with:

```rust
    fn exit_observation(&self) -> Option<PaneStatus> {
        self.exit_obs.lock().unwrap().clone()
```

In `src/tui/app_brain/tests/manual_session/readiness_queue/failures.rs`, replace:

```rust
use crate::agent::ChildExitObservation;
```

with:

```rust
use crate::agent::pane::test_support::ended_status;
```

In `src/tui/app_brain/tests/manual_session/readiness_queue/failures.rs`, replace:

```rust
    // surfaces AbsentEvent remedy, and blocks later ticks from draining.
    {
        let temporary = tempfile::tempdir().unwrap();
        let cli = Cli::parse_from(["tasks"]);
        let mut app = test_app(&temporary, &cli, AgentKind::Claude);
        app.brain.use_real_async_workers_for_test();

        let alive = Arc::new(AtomicBool::new(true));
        let exit_obs = Arc::new(std::sync::Mutex::new(ChildExitObservation::Running));
        let sends = Arc::new(std::sync::Mutex::new(Vec::new()));
        app.brain
            .replace_brain_transport(Box::new(ControlledExitTransport {
                alive: Arc::clone(&alive),
                exit_obs: Arc::clone(&exit_obs),
                sends: Arc::clone(&sends),
            }));
```

with:

```rust
    // surfaces AbsentEvent remedy, and blocks later ticks from draining.
    {
        let temporary = tempfile::tempdir().unwrap();
        let cli = Cli::parse_from(["tasks"]);
        let mut app = test_app(&temporary, &cli, AgentKind::Claude);
        app.brain.use_real_async_workers_for_test();

        let alive = Arc::new(AtomicBool::new(true));
        let exit_obs = Arc::new(std::sync::Mutex::new(Some(PaneStatus::Running)));
        let sends = Arc::new(std::sync::Mutex::new(Vec::new()));
        app.brain
            .replace_brain_transport(Box::new(ControlledExitTransport {
                alive: Arc::clone(&alive),
                exit_obs: Arc::clone(&exit_obs),
                sends: Arc::clone(&sends),
            }));
```

In `src/tui/app_brain/tests/manual_session/readiness_queue/failures.rs`, replace:

```rust
        *exit_obs.lock().unwrap() = ChildExitObservation::Unknown;
```

with:

```rust
        *exit_obs.lock().unwrap() = Some(PaneStatus::Unknown);
```

In `src/tui/app_brain/tests/manual_session/readiness_queue/failures.rs`, replace:

```rust
    // once without emitting both an error banner and a second startup alert on the next tick.
    {
        let temporary = tempfile::tempdir().unwrap();
        let cli = Cli::parse_from(["tasks"]);
        let mut app = test_app(&temporary, &cli, AgentKind::Claude);
        app.brain.use_real_async_workers_for_test();

        let alive = Arc::new(AtomicBool::new(true));
        let exit_obs = Arc::new(std::sync::Mutex::new(ChildExitObservation::Running));
        let sends = Arc::new(std::sync::Mutex::new(Vec::new()));
        app.brain
            .replace_brain_transport(Box::new(ControlledExitTransport {
                alive: Arc::clone(&alive),
                exit_obs: Arc::clone(&exit_obs),
                sends: Arc::clone(&sends),
            }));
```

with:

```rust
    // once without emitting both an error banner and a second startup alert on the next tick.
    {
        let temporary = tempfile::tempdir().unwrap();
        let cli = Cli::parse_from(["tasks"]);
        let mut app = test_app(&temporary, &cli, AgentKind::Claude);
        app.brain.use_real_async_workers_for_test();

        let alive = Arc::new(AtomicBool::new(true));
        let exit_obs = Arc::new(std::sync::Mutex::new(Some(PaneStatus::Running)));
        let sends = Arc::new(std::sync::Mutex::new(Vec::new()));
        app.brain
            .replace_brain_transport(Box::new(ControlledExitTransport {
                alive: Arc::clone(&alive),
                exit_obs: Arc::clone(&exit_obs),
                sends: Arc::clone(&sends),
            }));
```

In `src/tui/app_brain/tests/manual_session/readiness_queue/failures.rs`, replace:

```rust
        *exit_obs.lock().unwrap() = ChildExitObservation::Exited { success: false };
```

with:

```rust
        *exit_obs.lock().unwrap() = Some(ended_status(false));
```

In `src/tui/app_brain/tests/manual_session/readiness_queue/failures.rs`, replace:

```rust
        );
    }
}
```

with:

```rust
        );
    }
}

/// Not knowing how an agent is doing is no end: it may still run. Once something
/// else has collected it, there is nothing left to wait for.
#[test]
fn an_established_session_stays_open_while_its_state_is_unknown() {
    let temporary = tempfile::tempdir().unwrap();
    let cli = Cli::parse_from(["tasks"]);
    let mut app = test_app(&temporary, &cli, AgentKind::Claude);
    let clock = test_clock(&mut app);
    let status = Arc::new(std::sync::Mutex::new(Some(PaneStatus::Running)));
    app.brain
        .replace_brain_transport(Box::new(ControlledExitTransport {
            alive: Arc::new(AtomicBool::new(true)),
            exit_obs: Arc::clone(&status),
            sends: Arc::default(),
        }));
    assert!(app.open_or_focus_brain(None));
    clock.advance(Duration::from_secs(6));
    assert!(!app.close_exited_brain_panel());

    *status.lock().unwrap() = Some(PaneStatus::Unknown);
    assert!(!app.close_exited_brain_panel());
    assert!(app.brain.main_controller().is_some());

    *status.lock().unwrap() = Some(PaneStatus::Lost);
    assert!(app.close_exited_brain_panel());
    assert!(app.brain.main_controller().is_none());
}
```

In `src/tui/app_brain/tests/review_catchup_fixes.rs`, replace:

```rust
use super::*;

use crate::agent::ChildExitObservation;
use crate::skill_session::{SkillSessionKey, SkillSessionSpec};
use crate::tui::app_brain::launch::arrival::{ExitedPanel, ResumeRefusals};

#[test]
fn group_a_b1_post_submission_exit_never_auto_retries_fresh() {
    let mut refusals = ResumeRefusals::default();
    let now = std::time::Instant::now();
    refusals.arm(Some("saved-session-1".to_owned()), now);
    refusals.mark_submission_sent();

    let outcome = refusals.observe(
        ChildExitObservation::Exited { success: false },
        now + std::time::Duration::from_millis(50),
    );
    assert_eq!(
        outcome,
        Some(ExitedPanel::StartupFailed),
        "early exit AFTER submission must stay closed (StartupFailed), never RetryFresh"
    );
}

#[test]
fn group_a_b1_ambiguous_zero_exit_never_auto_retries_fresh() {
    let mut refusals = ResumeRefusals::default();
    let now = std::time::Instant::now();
    refusals.arm(Some("saved-session-2".to_owned()), now);

    let outcome = refusals.observe(
        ChildExitObservation::Exited { success: true },
        now + std::time::Duration::from_millis(50),
    );
    assert_eq!(
        outcome,
        Some(ExitedPanel::Close),
        "clean exit without failure evidence must close cleanly, never RetryFresh"
    );
```

with:

```rust
use avandar_tui_kit::pty::PaneEnding;

use super::*;

use crate::agent::pane::test_support::ended_status;
use crate::skill_session::{SkillSessionKey, SkillSessionSpec};

/// A saved session is given up for a new one only on proof, and brain has none:
/// an agent that ends early may be broken, or may have shown a prompt already.
#[test]
fn an_early_end_never_starts_a_saved_session_anew() {
    let temporary = tempfile::tempdir().expect("tempdir");
    let cli = Cli::parse_from(["tasks"]);
    let mut app = test_app(&temporary, &cli, AgentKind::Claude);
    let now = std::time::Instant::now();
    for (is_success, was_submitted_to, expected) in [
        (false, false, PaneEnding::StartupFailed),
        (false, true, PaneEnding::StartupFailed),
        (true, false, PaneEnding::Close),
    ] {
        app.brain
            .arm_main_startup(Some("saved-session".to_owned()), now);
        if was_submitted_to {
            app.brain.mark_resume_submission_sent();
        }

        let ending = app.brain.main_exit_decision(
            Some(&ended_status(is_success)),
            now + std::time::Duration::from_millis(50),
        );

        assert_eq!(ending, Some(expected));
        assert!(!app.brain.resume_was_refused("saved-session"));
    }
```

In `src/tui/app_brain/tests/review_catchup_fixes.rs`, delete:

```rust
    );
}

#[test]
fn group_a_b1_unproven_early_nonzero_exit_stays_startup_failed() {
    let mut refusals = ResumeRefusals::default();
    let now = std::time::Instant::now();
    refusals.arm(Some("saved-session-unproven".to_owned()), now);

    let outcome = refusals.observe(
        ChildExitObservation::Exited { success: false },
        now + std::time::Duration::from_millis(50),
    );
    assert_eq!(
        outcome,
        Some(ExitedPanel::StartupFailed),
        "early non-zero exit without independent refusal proof must stay closed (StartupFailed), never RetryFresh"
```

In `src/tui/state/brain/sessions/tests.rs`, replace:

```rust
        observations[0].resumed_session_id.as_deref(),
        Some("native")
    );
    assert_eq!(
        observations[0].exit_observation,
        crate::agent::ChildExitObservation::Running
```

with:

```rust
        observations[0].exit_observation,
        Some(avandar_tui_kit::pty::PaneStatus::Running)
```

- [ ] **Step 2: Watch them fail**

Run:

```sh
cargo test --profile fast-test --lib app_brain
```

Expected: FAIL to compile, because `exit_observation` still answers
`ChildExitObservation`.

- [ ] **Step 3: Pass on the pane's own status**

Delete `src/agent/controller/exit.rs`.

In `src/agent/controller/mod.rs`, delete:

```rust
pub(crate) mod exit;
```

In `src/agent/controller/mod.rs`, replace:

```rust
pub use exit::ChildExitObservation;

use std::sync::Arc;

use avandar_tui_kit::pty::{Pane, PaneModes, key_to_bytes};
```

with:

```rust
use std::sync::Arc;

use avandar_tui_kit::pty::{Pane, PaneModes, PaneStatus, key_to_bytes};
```

In `src/agent/controller/mod.rs`, replace:

```rust
    /// Exact child exit observation when known; never infer refusal or clean
    /// exit from `is_alive() == false` alone.
    fn exit_observation(&self) -> ChildExitObservation {
        if self.is_alive() {
            ChildExitObservation::Running
        } else {
            ChildExitObservation::Unknown
        }
```

with:

```rust
    /// What is known about the child. `None` before the first one. Never infer
    /// refusal or clean exit from `is_alive() == false` alone.
    fn exit_observation(&self) -> Option<PaneStatus> {
        Some(if self.is_alive() {
            PaneStatus::Running
        } else {
            PaneStatus::Unknown
        })
```

In `src/agent/controller/mod.rs`, replace:

```rust
    /// Exact child exit observation from the underlying transport.
    #[must_use]
    pub fn exit_observation(&self) -> ChildExitObservation {
```

with:

```rust
    /// What the underlying transport knows about its child.
    #[must_use]
    pub fn exit_observation(&self) -> Option<PaneStatus> {
```

In `src/agent/mod.rs`, replace:

```rust
pub use controller::{AgentController, AgentTransport, ChildExitObservation};
```

with:

```rust
pub use controller::{AgentController, AgentTransport};
```

In `src/agent/pane.rs`, replace:

```rust
use super::{AgentError, AgentTransport, ChildExitObservation, InputSequence, LaunchSpec};
```

with:

```rust
use super::{AgentError, AgentTransport, InputSequence, LaunchSpec};
```

In `src/agent/pane.rs`, replace:

```rust
    fn exit_observation(&self) -> ChildExitObservation {
        match self.status() {
            Some(PaneStatus::Running) => ChildExitObservation::Running,
            Some(PaneStatus::Exited(exit)) => ChildExitObservation::Exited {
                success: exit.is_success(),
            },
            _ => ChildExitObservation::Unknown,
        }
```

with:

```rust
    fn exit_observation(&self) -> Option<PaneStatus> {
        self.status()
```

- [ ] **Step 4: Let the toolkit time a start**

Delete `src/tui/app_brain/launch/arrival.rs`.

In `src/tui/app_brain/launch.rs`, delete:

```rust

pub(crate) mod arrival;
```

In `src/tui/app_brain/mod.rs`, replace:

```rust
mod lifecycle;
```

with:

```rust
pub(in crate::tui) mod lifecycle;
```

In `src/tui/app_brain/lifecycle.rs`, replace:

```rust
//! Main-panel shutdown, ticking, and reload lifecycle.
```

with:

```rust
//! Main-panel shutdown, ticking, and reload lifecycle.

use avandar_tui_kit::pty::PaneEnding;
```

In `src/tui/app_brain/lifecycle.rs`, replace:

```rust
use crate::tui::app_brain::launch::arrival::ExitedPanel;
```

with:

```rust
/// What an ending is called in the log. Its own text would hold the refused
/// session's id.
pub(in crate::tui) const fn ending_name(ending: &PaneEnding<String>) -> &'static str {
    match ending {
        PaneEnding::Close => "close",
        PaneEnding::StartupFailed => "startup_failed",
        PaneEnding::RelaunchFresh { .. } => "retry_fresh",
        PaneEnding::Lost => "lost",
        _ => "other",
    }
}
```

In `src/tui/app_brain/lifecycle.rs`, replace:

```rust
        let Some(observation) = self
```

with:

```rust
        let Some(status) = self
```

In `src/tui/app_brain/lifecycle.rs`, replace:

```rust
            .main_exit_decision(observation, self.services.monotonic_now())
```

with:

```rust
            .main_exit_decision(status.as_ref(), self.services.monotonic_now())
```

In `src/tui/app_brain/lifecycle.rs`, replace:

```rust
            match &outcome {
                ExitedPanel::Close => "close",
                ExitedPanel::StartupFailed => "startup_failed",
                ExitedPanel::RetryFresh { .. } => "retry_fresh",
            }
        ));
        match outcome {
            ExitedPanel::Close => {
                let _ = self.retire_main_session(
                    crate::tui::app_manual_session::MainRetireReason::NormalExit,
                );
            }
            ExitedPanel::StartupFailed => {
```

with:

```rust
            ending_name(&outcome)
        ));
        match outcome {
            PaneEnding::StartupFailed => {
```

In `src/tui/app_brain/lifecycle.rs`, replace:

```rust
            ExitedPanel::RetryFresh { refused } => {
```

with:

```rust
            PaneEnding::RelaunchFresh { refused } => {
```

In `src/tui/app_brain/lifecycle.rs`, replace:

```rust
                    ));
                }
            }
```

with:

```rust
                    ));
                }
            }
            _ => {
                let _ = self.retire_main_session(
                    crate::tui::app_manual_session::MainRetireReason::NormalExit,
                );
            }
```

In `src/tui/app_manual_session/lifecycle.rs`, replace:

```rust
use anyhow::Context as _;
```

with:

```rust
use anyhow::Context as _;
use avandar_tui_kit::pty::PaneEnding;
```

In `src/tui/app_manual_session/lifecycle.rs`, replace:

```rust
use crate::tui::app_brain::launch::arrival::ExitedPanel;
```

with:

```rust
use crate::tui::app_brain::lifecycle::ending_name;
```

In `src/tui/app_manual_session/lifecycle.rs`, replace:

```rust
                match &outcome {
                    ExitedPanel::Close => "close",
                    ExitedPanel::StartupFailed => "startup_failed",
                    ExitedPanel::RetryFresh { .. } => "retry_fresh",
                }
            ));
            match outcome {
                ExitedPanel::Close => self.close_manual_session(observation.id),
                ExitedPanel::StartupFailed => {
```

with:

```rust
                ending_name(&outcome)
            ));
            match outcome {
                PaneEnding::StartupFailed => {
```

In `src/tui/app_manual_session/lifecycle.rs`, replace:

```rust
                ExitedPanel::RetryFresh { refused } => {
```

with:

```rust
                PaneEnding::RelaunchFresh { refused } => {
```

In `src/tui/app_manual_session/lifecycle.rs`, replace:

```rust
                }
            }
```

with:

```rust
                }
                _ => self.close_manual_session(observation.id),
            }
```

In `src/tui/state/brain.rs`, replace:

```rust
use crate::actor::ActorContext;
```

with:

```rust
use avandar_tui_kit::pty::{PaneEnding, PaneStatus, PaneSupervisor, SupervisorSettings};

use crate::actor::ActorContext;
```

In `src/tui/state/brain.rs`, replace:

```rust
    resume_refusals: crate::tui::app_brain::launch::arrival::ResumeRefusals,
```

with:

```rust
    resume_refusals: PaneSupervisor<String>,
```

In `src/tui/state/brain.rs`, replace:

```rust
            resume_refusals: crate::tui::app_brain::launch::arrival::ResumeRefusals::default(),
```

with:

```rust
            resume_refusals: PaneSupervisor::new(SupervisorSettings::default()),
```

In `src/tui/state/brain.rs`, replace:

```rust
                        && obs.exit_observation == crate::agent::ChildExitObservation::Running
```

with:

```rust
                        && obs.exit_observation == Some(PaneStatus::Running)
```

In `src/tui/state/brain.rs`, replace:

```rust
        self.resume_refusals.arm(resumed, now);
    }

    pub(crate) fn main_exit_decision(
        &mut self,
        observation: crate::agent::ChildExitObservation,
        now: std::time::Instant,
    ) -> Option<crate::tui::app_brain::launch::arrival::ExitedPanel> {
        self.resume_refusals.observe(observation, now)
```

with:

```rust
        self.resume_refusals.note_spawned(resumed, now);
    }

    /// What the end of Main's agent calls for. An early failure alone never
    /// proves that the agent refused to resume.
    pub(crate) fn main_exit_decision(
        &mut self,
        status: Option<&PaneStatus>,
        now: std::time::Instant,
    ) -> Option<PaneEnding<String>> {
        self.resume_refusals.observe(status, false, now)
```

In `src/tui/state/brain.rs`, replace:

```rust
    pub(crate) const fn mark_resume_submission_sent(&mut self) {
        self.resume_refusals.mark_submission_sent();
```

with:

```rust
    pub(crate) fn mark_resume_submission_sent(&mut self) {
        self.resume_refusals.note_submitted();
```

In `src/tui/state/brain.rs`, replace:

```rust
        self.resume_refusals.disarm();
```

with:

```rust
        self.resume_refusals.note_stopped();
```

In `src/tui/state/brain.rs`, replace:

```rust
        self.resume_refusals.was_refused(session_id)
```

with:

```rust
        self.resume_refusals.was_refused(&session_id.to_owned())
```

In `src/tui/state/brain.rs`, replace:

```rust
        now: std::time::Instant,
    ) -> Option<crate::tui::app_brain::launch::arrival::ExitedPanel> {
        self.session_tabs.manual_exit_decision(observation, now)
```

with:

```rust
        now: std::time::Instant,
    ) -> Option<PaneEnding<String>> {
        self.session_tabs.manual_exit_decision(observation, now)
```

In `src/tui/state/brain/sessions.rs`, replace:

```rust
//! Shared insertion order and kind-specific ownership for additional session tabs.
```

with:

```rust
//! Shared insertion order and kind-specific ownership for additional session tabs.

use avandar_tui_kit::pty::{PaneStatus, PaneSupervisor};
```

In `src/tui/state/brain/sessions.rs`, replace:

```rust
    startup: crate::tui::app_brain::launch::arrival::SessionStartup,
```

with:

```rust
    startup: PaneSupervisor<String>,
```

In `src/tui/state/brain/sessions.rs`, replace:

```rust
    pub(crate) resumed_session_id: Option<String>,
    pub(crate) exit_observation: crate::agent::ChildExitObservation,
```

with:

```rust
    pub(crate) exit_observation: Option<PaneStatus>,
```

In `src/tui/state/brain/sessions/manual.rs`, replace:

```rust
use crate::agent::AgentController;
use crate::manual_session::{ManualSessionId, ManualSessionRecord};
use crate::tui::app_brain::launch::arrival::{ExitedPanel, SessionStartup};
```

with:

```rust
use avandar_tui_kit::pty::{PaneEnding, PaneSupervisor, SupervisorSettings};

use crate::agent::AgentController;
use crate::manual_session::{ManualSessionId, ManualSessionRecord};
```

In `src/tui/state/brain/sessions/manual.rs`, replace:

```rust
                startup: SessionStartup::default(),
```

with:

```rust
                startup: PaneSupervisor::new(SupervisorSettings::default()),
```

In `src/tui/state/brain/sessions/manual.rs`, replace:

```rust
            startup: SessionStartup::default(),
```

with:

```rust
            startup: PaneSupervisor::new(SupervisorSettings::default()),
```

In `src/tui/state/brain/sessions/manual.rs`, replace:

```rust
            manual.startup = SessionStartup::Failed;
```

with:

```rust
            manual.startup.note_stopped();
```

In `src/tui/state/brain/sessions/manual.rs`, replace:

```rust
            manual.startup = SessionStartup::starting(now);
```

with:

```rust
            manual
                .startup
                .note_spawned(manual.resumed_session_id.clone(), now);
```

In `src/tui/state/brain/sessions/manual.rs`, replace:

```rust
    ) -> Option<ExitedPanel> {
```

with:

```rust
    ) -> Option<PaneEnding<String>> {
```

In `src/tui/state/brain/sessions/manual.rs`, replace:

```rust
        manual.startup.observe_with_evidence(
            observation.exit_observation,
            observation.resumed_session_id.as_deref(),
            false,
            now,
        )
```

with:

```rust
        // An early failure alone never proves a refusal to resume.
        manual
            .startup
            .observe(observation.exit_observation.as_ref(), false, now)
```

In `src/tui/state/brain/sessions/manual.rs`, delete:

```rust
                    resumed_session_id: manual.resumed_session_id.clone(),
```

- [ ] **Step 5: Watch them pass**

Run:

```sh
cargo test --profile fast-test --lib tui::
cargo test --profile fast-test --test tui_state_aggregates_architecture
```

Expected: PASS.

- [ ] **Step 6: Bring the docs along**

In `docs/architecture.md`, replace:

```markdown
The shared `app_brain/launch/arrival.rs::SessionStartup` state requires a live
observation beyond startup grace before declaring a generation established.
```

with:

```markdown
The toolkit's `PaneSupervisor`, one for Main and one per manual tab, requires a
live observation beyond startup grace before declaring a generation
established. A state the system could not tell ends nothing.
```

In `docs/architecture.md`, replace:

```markdown
  line.
```

with:

```markdown
  line.

`exit_observation()` passes on the pane's own `PaneStatus`. `Unknown` means that
the system could not say, so it counts as alive.
```

In `docs/decisions.md`, replace:

```markdown

- **One cursor says where typing goes.** The drawn block is gone, so nothing
```

with:

```markdown

- **"Unknown" closes nothing.** When the system cannot say how a program is
  doing, its tab stays open. It used to close as if the agent had ended.
- **One cursor says where typing goes.** The drawn block is gone, so nothing
```

In `docs/testing.md`, replace:

```markdown
  the toolkit's and are tested there.
```

with:

```markdown
  the toolkit's and are tested there. A transport that stands in for a pane takes
  the status of an ended program from `agent::pane::test_support::ended_status`.
```

- [ ] **Step 7: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add Cargo.toml Cargo.lock src docs
git commit -m "fix: keep a session open while its state is unknown (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 3: One list of variables for a launch

**Files:** Change `src/agent/frontend.rs`, `docs/decisions.md`.

- [ ] **Step 1: Write the failing tests**

Extend the selector test to cover shared variables and non-text values.
Keep its checks for the names that no frontend should receive.

In `src/agent/frontend.rs`, replace:

```rust
    #[test]
    fn each_frontend_receives_only_its_own_ambient_selector() {
        let ambient = [
            ("CLAUDE_CONFIG_DIR", "/tmp/claude"),
            ("CODEX_HOME", "/tmp/codex"),
            ("OPENCODE_CONFIG", "/tmp/opencode.json"),
            ("NPM_CONFIG_REGISTRY", "http://127.0.0.1:4873"),
            ("UNRELATED_SECRET", "do-not-copy"),
        ]
        .map(|(name, value)| (name.to_owned(), value.to_owned()));
        let names = |kind| {
            ambient_frontend_environment(kind, ambient.clone())
                .into_iter()
                .map(|(name, _)| name)
                .collect::<Vec<_>>()
        };

        assert_eq!(names(AgentKind::Claude), ["CLAUDE_CONFIG_DIR"]);
        assert_eq!(names(AgentKind::Codex), ["CODEX_HOME"]);
        assert!(names(AgentKind::Pi).is_empty());
```

with:

```rust
    /// Every agent gets what a program needs and its own names. Nothing one
    /// agent uses reaches another, and no secret reaches any.
    #[test]
    fn each_agent_gets_only_the_variables_it_documents() {
        const COMMON: [&str; 4] = ["HOME", "LC_CTYPE", "PATH", "SSH_AUTH_SOCK"];
        let ambient = |name: &str| (OsString::from(name), OsString::from("value"));
        let own_names = [
            (AgentKind::Claude, vec!["CLAUDE_CONFIG_DIR"]),
            (AgentKind::Codex, vec!["CODEX_HOME"]),
            (AgentKind::Pi, vec![]),
        ];
        let everything: Vec<_> = COMMON
            .into_iter()
            .chain(own_names.iter().flat_map(|(_, names)| names.clone()))
            .chain([
                "CLAUDE_CODE_SESSION_ID",
                "OPENCODE_CONFIG",
                "NPM_CONFIG_REGISTRY",
                "TERM",
                "UNRELATED_SECRET",
            ])
            .map(ambient)
            .collect();

        for (kind, names) in own_names {
            let passed: Vec<String> = ambient_frontend_environment(kind, everything.clone())
                .into_iter()
                .map(|(name, _)| name)
                .collect();

            let mut expected: Vec<&str> = COMMON.into_iter().chain(names).collect();
            expected.sort_unstable();
            assert_eq!(passed, expected, "{kind:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_variable_that_is_not_text_is_left_out() {
        use std::os::unix::ffi::OsStringExt as _;
        let home = (OsString::from("HOME"), OsString::from_vec(vec![0xff]));

        let passed = ambient_frontend_environment(AgentKind::Pi, [home]);

        assert_eq!(passed, []);
```

- [ ] **Step 2: Watch them fail**

Run:

```sh
cargo test --profile fast-test --lib agent::frontend
```

Expected: FAIL to compile, because `ambient_frontend_environment` takes text and
the file does not import `OsString`.

- [ ] **Step 3: Say the list with the toolkit's type**

Pass each selector by its exact name. A `CLAUDE_` or
`CODEX_` prefix would hand on what an agent sets for a session that is already
running.

In `src/agent/frontend.rs`, replace:

```rust
use std::{path::PathBuf, sync::Arc};
```

with:

```rust
use std::{ffi::OsString, path::PathBuf, sync::Arc};

use avandar_tui_kit::pty::PaneEnvironment;
```

In `src/agent/frontend.rs`, replace:

```rust
    const FRONTEND_NECESSITIES: [&str; 14] = [
        "HOME",
        "PATH",
        "SHELL",
        "USER",
        "LOGNAME",
        "LANG",
        "LC_ALL",
        "LC_CTYPE",
        "TMPDIR",
        "SSH_AUTH_SOCK",
        "XDG_CONFIG_HOME",
        "XDG_CACHE_HOME",
        "XDG_DATA_HOME",
        "XDG_STATE_HOME",
    ];
    let mut environment = FRONTEND_NECESSITIES
        .into_iter()
        .filter_map(|name| {
            std::env::var(name)
                .ok()
                .map(|value| (name.to_owned(), value))
        })
        .collect::<Vec<_>>();
    environment.extend(ambient_frontend_environment(kind, std::env::vars()));
```

with:

```rust
    let mut environment = ambient_frontend_environment(kind, std::env::vars_os());
```

In `src/agent/frontend.rs`, replace:

```rust
fn ambient_frontend_environment(
    kind: AgentKind,
    ambient: impl IntoIterator<Item = (String, String)>,
) -> Vec<(String, String)> {
    match kind {
        AgentKind::Claude => ambient
            .into_iter()
            .filter(|(name, _)| name == "CLAUDE_CONFIG_DIR")
            .collect(),
        AgentKind::Codex => ambient
            .into_iter()
            .filter(|(name, _)| name == "CODEX_HOME")
            .collect(),
        AgentKind::Pi => Vec::new(),
    }
```

with:

```rust
/// The variables of `ambient` an agent of this kind may see: what every program
/// needs, brain's own additions, and the names that agent documents for its
/// setup. A prefix would also pass settings for a running session.
///
/// `TERM` is left out, because the pane sets it, and so is a value that is not
/// text, because a launch holds text.
fn ambient_frontend_environment(
    kind: AgentKind,
    ambient: impl IntoIterator<Item = (OsString, OsString)>,
) -> Vec<(String, String)> {
    const EXTRA_NAMES: [&str; 6] = [
        "LOGNAME",
        "SSH_AUTH_SOCK",
        "XDG_CONFIG_HOME",
        "XDG_CACHE_HOME",
        "XDG_DATA_HOME",
        "XDG_STATE_HOME",
    ];
    let variables = PaneEnvironment::cleared().with_allowed_names(EXTRA_NAMES);
    let variables = match kind {
        AgentKind::Claude => variables.with_allowed_names(["CLAUDE_CONFIG_DIR"]),
        AgentKind::Codex => variables.with_allowed_names(["CODEX_HOME"]),
        AgentKind::Pi => variables,
    };
    variables
        .resolve(ambient)
        .into_iter()
        .filter_map(|(name, value)| Some((name.into_string().ok()?, value.into_string().ok()?)))
        .filter(|(name, _)| name != "TERM")
        .collect()
```

In `docs/decisions.md`, replace:

```markdown

## Why launch bundle cleanup and grants pin `(dev, ino, uid)` via descriptor-confined `openat` (`0.122.56`)
```

with:

```markdown

Each frontend sees only its own documented selectors. Passing everything that
starts with `CLAUDE_` or `CODEX_` would include settings for a running session.

## Why launch bundle cleanup and grants pin `(dev, ino, uid)` via descriptor-confined `openat` (`0.122.56`)
```

- [ ] **Step 4: Watch them pass**

Run:

```sh
cargo test --profile fast-test --lib agent::
```

Expected: PASS.

- [ ] **Step 5: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add Cargo.toml Cargo.lock src/agent/frontend.rs docs/decisions.md
git commit -m "refactor: list a launch's variables with the toolkit's type (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 4: A paste is one paste

**Files:** Create `src/tui/event_loop/paste.rs`,
`src/tui/event_loop/paste/tests.rs`, `src/tui/app_brain/tests/paste.rs`. Change
`src/agent/controller/mod.rs`, `src/agent/pane.rs`,
`src/tui/event_loop/mod.rs`, `src/tui/event_loop/run.rs`,
`src/tui/handlers/input.rs`, `src/tui/handlers/mod.rs`,
`src/tui/runtime/terminal.rs`, 7 test files, 2 under
`tests/tui_receiver_dispatch_architecture/`, 4 in `docs/`.

- [ ] **Step 1: Write the failing tests**

Today a paste is typed key by key: each line break in it submits, and where
nothing takes text its letters run shortcuts.

In `src/agent/pane/tests.rs`, replace:

```rust
}

#[test]
fn a_key_has_the_bytes_the_program_asked_for() {
```

with:

```rust
}

/// Several lines arrive in one piece between the marks. Before, each line
/// break was an Enter, and an agent took the first line as a whole prompt.
#[test]
fn a_paste_of_several_lines_arrives_as_one() {
    let mut pane = start(
        "stty raw -echo; printf '\\033[?2004hready'; dd bs=1 count=24 2>/dev/null | od -An -c",
    );
    wait_for_text(&pane, "ready");

    AgentTransport::forward_paste(&mut pane, "first\nsecond").expect("a running program");

    wait_for_end(&pane);
    let received: String = pane.live_text().split_whitespace().collect();
    assert!(
        received.ends_with("033[200~first\\rsecond033[201~"),
        "{received}"
    );
}

#[test]
fn a_key_has_the_bytes_the_program_asked_for() {
```

Create `src/tui/app_brain/tests/paste.rs`:

```rust
//! Pasted text, end to end: who gets it, and that it never runs a shortcut.

use crossterm::event::Event;

use super::*;
use crate::main_view::MainView;
use crate::tui::action::GlobalAction;
use crate::tui::event_loop::update_application;
use crate::tui::modal_state::BrainInputState;
use crate::tui::overlay::Overlay;
use crate::tui::palette::Command;

fn paste(app: &mut App, text: &str) {
    assert!(!update_application(app, &Event::Paste(text.to_owned())));
}

fn app(temporary: &tempfile::TempDir) -> App {
    let cli = Cli::parse_from(["tasks"]);
    test_app(temporary, &cli, AgentKind::Claude)
}

#[test]
fn the_focused_agent_gets_a_paste_whole_and_nothing_is_submitted() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    let recording = TransportRecording::default();
    app.brain.replace_brain_transport(recording.transport());
    assert!(app.open_or_focus_brain(None));

    paste(&mut app, "first line\nsecond line\n");

    assert_eq!(recording.pastes(), ["first line\nsecond line\n"]);
    assert_eq!(recording.inputs().len(), 0);
}

#[test]
fn a_paste_reaches_no_agent_while_a_modal_is_open() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    let recording = TransportRecording::default();
    app.brain.replace_brain_transport(recording.transport());
    assert!(app.open_or_focus_brain(None));
    app.execute_command(Command::Global(GlobalAction::ShowShortcuts));
    assert!(matches!(app.overlay, Some(Overlay::Help(_))));

    paste(&mut app, "q");

    assert!(matches!(app.overlay, Some(Overlay::Help(_))));
    assert_eq!(recording.pastes().len(), 0);
}

#[test]
fn a_paste_where_nothing_takes_text_runs_no_shortcut() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    assert!(app.shell.main_view() == MainView::Tasks);

    paste(&mut app, "/");
    assert!(!app.tasks.is_searching());

    app.tasks.enter_search();
    paste(&mut app, "pay\nrent");
    assert_eq!(app.tasks.query_text(), "pay rent");
}

/// Option and a letter type these on a Mac. As keys they scroll and switch tabs.
#[test]
fn a_paste_into_the_search_keeps_characters_that_are_also_shortcuts() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    app.shell.show_main_view(MainView::BrainSearch);

    paste(&mut app, "\u{201c}notes\u{201d} \u{2202}");

    assert_eq!(app.shell.search_query(), "\u{201c}notes\u{201d} \u{2202}");
}

#[test]
fn a_message_keeps_its_lines_and_a_title_has_one() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    app.overlay = Some(Overlay::BrainInput(BrainInputState::about(
        "T1".to_owned(),
        "Pay rent".to_owned(),
    )));

    paste(&mut app, "one\ntwo");

    let Some(Overlay::BrainInput(state)) = app.overlay.take() else {
        panic!("the message modal stays open");
    };
    assert!(state.finalize().unwrap().ends_with(": one\ntwo"));

    app.execute_command(Command::Global(GlobalAction::CreateCaptureNote));
    paste(&mut app, "one\ntwo\n");
    let Some(Overlay::CaptureNote(state)) = app.overlay.as_ref() else {
        panic!("the capture-note modal stays open");
    };
    assert_eq!(state.buffer(), "one two");
}
```

Create `src/tui/event_loop/paste/tests.rs`:

```rust
use super::*;

/// The characters typed. `\n` stands for the key that adds a line.
fn typed(text: &str, has_lines: bool) -> String {
    text_to_keys(text, has_lines)
        .into_iter()
        .map(|key| match key.code {
            KeyCode::Enter => '\n',
            KeyCode::Char(character) => character,
            other => panic!("a paste types no {other:?}"),
        })
        .collect()
}

#[test]
fn a_line_break_is_a_line_only_where_the_input_has_lines() {
    let text = "one\r\ntwo\rthree\nfour\n";

    assert_eq!(typed(text, true), "one\ntwo\nthree\nfour");
    assert_eq!(typed(text, false), "one two three four");
}

#[test]
fn a_paste_types_no_control_character() {
    assert_eq!(typed("a\tb\u{1b}[31mc\u{7f}", false), "a b[31mc");
}
```

In `src/tui/app_brain/tests/mod.rs`, replace:

```rust
use crate::tui::handlers::handle_brain_key;
```

with:

```rust
use crate::tui::handlers::{AgentInput, handle_brain_input};
```

In `src/tui/app_brain/tests/mod.rs`, replace:

```rust
mod launch_compatibility;
```

with:

```rust
mod launch_compatibility;
mod paste;
```

In `src/tui/app_brain/tests/fixtures/recording.rs`, replace:

```rust
    inputs: Vec<Vec<u8>>,
```

with:

```rust
    inputs: Vec<Vec<u8>>,
    pastes: Vec<String>,
```

In `src/tui/app_brain/tests/fixtures/recording.rs`, replace:

```rust
        self.0.lock().expect("transport recording").inputs.clone()
```

with:

```rust
        self.0.lock().expect("transport recording").inputs.clone()
    }

    pub(crate) fn pastes(&self) -> Vec<String> {
        self.0.lock().expect("transport recording").pastes.clone()
```

In `src/tui/app_brain/tests/fixtures/recording.rs`, replace:

```rust
            .push(input.flattened());
```

with:

```rust
            .push(input.flattened());
        Ok(())
    }

    fn forward_paste(&mut self, text: &str) -> Result<(), AgentError> {
        let mut state = self.recording.0.lock().expect("transport recording");
        state.pastes.push(text.to_owned());
        drop(state);
```

In `src/tui/app_brain/tests/lifecycle.rs`, replace:

```rust
    handle_brain_key(&mut app, &enter, false);
```

with:

```rust
    handle_brain_input(&mut app, AgentInput::Key(&enter));
```

In `src/tui/app_brain/tests/selection_tests.rs`, replace:

```rust
use crate::tui::handlers::{handle_brain_key, handle_session_tab_key};
```

with:

```rust
use crate::tui::handlers::{AgentInput, handle_brain_input, handle_session_tab_input};
```

In `src/tui/app_brain/tests/selection_tests.rs`, replace:

```rust
    handle_session_tab_key(&mut app, &key(KeyCode::Char('a'), KeyModifiers::NONE), false);
```

with:

```rust
    handle_session_tab_input(
        &mut app,
        AgentInput::Key(&key(KeyCode::Char('a'), KeyModifiers::NONE)),
    );
```

In `src/tui/app_brain/tests/selection_tests.rs`, replace:

```rust
    handle_session_tab_key(&mut app, &key(KeyCode::Char('b'), KeyModifiers::NONE), false);
```

with:

```rust
    handle_session_tab_input(
        &mut app,
        AgentInput::Key(&key(KeyCode::Char('b'), KeyModifiers::NONE)),
    );
```

In `src/tui/app_brain/tests/selection_tests.rs`, replace:

```rust
    handle_brain_key(&mut app, &key(KeyCode::Char('x'), KeyModifiers::NONE), false);
```

with:

```rust
    handle_brain_input(
        &mut app,
        AgentInput::Key(&key(KeyCode::Char('x'), KeyModifiers::NONE)),
    );
```

In `src/tui/app_brain/tests/manual_session/retire_retention/additional.rs`, replace:

```rust
    crate::tui::handlers::handle_session_tab_key(
        &mut app,
        &KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE),
        false,
```

with:

```rust
    crate::tui::handlers::handle_session_tab_input(
        &mut app,
        AgentInput::Key(&KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE)),
```

In `src/tui/runtime/terminal/tests.rs`, replace:

```rust
            "\x1b[?25l",                                               // no cursor
```

with:

```rust
            "\x1b[?25l",                                               // no cursor
            "\x1b[?2004h",                                             // marked pastes
```

In `src/tui/runtime/terminal/tests.rs`, replace:

```rust
            "\x1b[<1u",
```

with:

```rust
            "\x1b[<1u",
            "\x1b[?2004l",
```

- [ ] **Step 2: Watch them fail**

Run:

```sh
cargo test --profile fast-test --lib paste
```

Expected: FAIL to compile. `forward_paste`, `AgentInput`, `handle_brain_input`
and `handle_session_tab_input` are not there yet.

- [ ] **Step 3: Hand a paste to the agent whole**

One path takes keys and pastes, so both obey the same rules: nothing for a tab
that is closing, a word to the user for one that is starting, and a note before
the first byte that this session was typed into.

Run:

```sh
perl -CSD -pi -e 's/^(\/\/!   - `input` +)\x{2014} mouse-wheel routing \+ brain-PTY keystroke forwarding/$1- mouse-wheel routing, and keys and pastes for the agent/' src/tui/handlers/mod.rs
grep -c 'keys and pastes for the agent' src/tui/handlers/mod.rs
```

Expected: `1`.

In `src/agent/controller/mod.rs`, replace:

```rust
use avandar_tui_kit::pty::{Pane, PaneModes, PaneStatus, key_to_bytes};
```

with:

```rust
use avandar_tui_kit::pty::{Pane, PaneModes, PaneStatus, key_to_bytes, paste_to_bytes};
```

In `src/agent/controller/mod.rs`, replace:

```rust
        self.send(InputSequence::bytes(bytes)).map(|()| true)
```

with:

```rust
        self.send(InputSequence::bytes(bytes)).map(|()| true)
    }

    /// Deliver a paste as one piece when the child can take it that way.
    fn forward_paste(&mut self, text: &str) -> Result<(), AgentError> {
        self.send(InputSequence::bytes(paste_to_bytes(
            text,
            PaneModes::default(),
        )))
```

In `src/agent/controller/mod.rs`, replace:

```rust
        self.transport.forward_key(key)
```

with:

```rust
        self.transport.forward_key(key)
    }

    /// Forward pasted text as one paste, so its line breaks submit nothing.
    ///
    /// # Errors
    ///
    /// Returns an error when the transport cannot deliver the text.
    pub fn forward_paste(&mut self, text: &str) -> Result<(), AgentError> {
        self.transport.forward_paste(text)
```

In `src/agent/pane.rs`, replace:

```rust

    fn take_error(&mut self) -> Option<AgentError> {
```

with:

```rust

    fn forward_paste(&mut self, text: &str) -> Result<(), AgentError> {
        report("paste", self.write_paste(text))
    }

    fn take_error(&mut self) -> Option<AgentError> {
```

In `src/tui/handlers/mod.rs`, replace:

```rust
pub(crate) use input::{half_page_step, handle_brain_key, handle_mouse, handle_session_tab_key};
```

with:

```rust
pub(crate) use input::{
    AgentInput, half_page_step, handle_brain_input, handle_mouse, handle_session_tab_input,
};
```

Replace all of `src/tui/handlers/input.rs` with:

```rust
//! Raw input forwarding: mouse-wheel routing between the two panels, and keys
//! and pastes for the agent.

use crossterm::event::{KeyCode, KeyEvent};

use crate::agent::{AgentController, AgentError};
use crate::tui::App;
use crate::tui::keymap::panel_at;
use crate::tui::model::{BrainTab, Panel};
use crate::tui::state::AdmissionPhase;

/// Number of tasks a single wheel notch moves the selection in the tasks
/// panel, and the rows it scrolls the brain panel's history. Kept modest so
/// trackpad inertia (many events) stays controllable.
const WHEEL_TASKS: usize = 1;
const WHEEL_ROWS: usize = 3;

#[must_use]
pub(crate) const fn brain_key_starts_turn(code: KeyCode) -> bool {
    matches!(code, KeyCode::Enter)
}

/// How many rows a single Alt+U / Alt+D press moves: half the focused pane's
/// visible rows, never less than one so a tiny (or zero-height) pane still
/// advances instead of freezing.
pub(crate) fn half_page_step(visible_rows: u16) -> usize {
    (usize::from(visible_rows) / 2).max(1)
}

/// Route a mouse wheel event to whichever panel the cursor is over. The
/// tasks panel moves its selection (mirroring j/k); the brain panel scrolls
/// its history. Modals are captive, so wheel events are ignored
/// while any overlay is open.
pub(crate) fn handle_mouse(app: &mut App, me: crossterm::event::MouseEvent) {
    use crossterm::event::MouseEventKind;

    // True modal overlays are captive: swallow the wheel entirely.
    if app.overlay.is_some() {
        return;
    }

    let up = match me.kind {
        MouseEventKind::ScrollUp => true,
        MouseEventKind::ScrollDown => false,
        _ => return,
    };

    app.sync_panel_geometry();
    match panel_at(app.shell.brain_rect(), me.column, me.row) {
        Panel::Brain => {
            if let Some(controller) = app.active_brain_controller_mut() {
                if up {
                    let _ = controller.scroll_up(WHEEL_ROWS);
                } else {
                    let _ = controller.scroll_down(WHEEL_ROWS);
                }
            }
        }
        Panel::Tasks => match app.shell.main_view() {
            crate::main_view::MainView::Tasks => {
                if up {
                    app.tasks.select_prev(WHEEL_TASKS);
                } else {
                    app.tasks.select_next(WHEEL_TASKS);
                }
            }
            crate::main_view::MainView::BrainSearch | crate::main_view::MainView::Logs => {
                app.shell.scroll_main_view_step(up, false);
            }
        },
    }
}

/// What the user gave the agent whose panel has the keyboard.
#[derive(Clone, Copy)]
pub(crate) enum AgentInput<'a> {
    Key(&'a KeyEvent),
    Paste(&'a str),
}

impl AgentInput<'_> {
    const fn starts_turn(self) -> bool {
        match self {
            Self::Key(key) => brain_key_starts_turn(key.code),
            Self::Paste(_) => false,
        }
    }

    /// Any input returns the view to the live screen, so the prompt is in view
    /// even after the user scrolled up through the history.
    fn deliver(self, controller: &mut AgentController) -> Result<(), AgentError> {
        match self {
            Self::Key(_) if self.starts_turn() => {
                let _ = controller.scroll_to_bottom();
                controller.submit_now()
            }
            Self::Key(key) => controller.forward_key(key).map(|_| ()),
            Self::Paste(text) => controller.forward_paste(text),
        }
    }
}

/// Whether the selected tab's agent takes input now. One that is still starting
/// says so, and one that is closing takes nothing.
fn takes_input(app: &mut App) -> bool {
    match app.active_brain_phase() {
        Some(AdmissionPhase::Closing) | None => return false,
        Some(AdmissionPhase::Starting) if app.active_brain_controller().is_none() => {
            app.status
                .set_flash(crate::tui::modal_state::FlashKind::Info(
                    "Session is starting".to_owned(),
                ));
            return false;
        }
        Some(_) => {}
    }
    app.active_brain_controller()
        .is_some_and(|controller| controller.is_alive().unwrap_or(false))
}

/// Forward input to Main's agent. Alt+H / Alt+L are handled upstream in
/// `event_loop` and never reach here. Once the agent runs, input goes to it at
/// once, so one that waits for a key before it is ready never deadlocks.
pub(crate) fn handle_brain_input(app: &mut App, input: AgentInput<'_>) {
    if !takes_input(app) {
        return;
    }
    // Mark submission sent before any byte leaves (including Ctrl+J, a paste
    // and an uncertain partial write) so no fresh auto-retry can replay user
    // input.
    app.brain.mark_resume_submission_sent();
    let Some(controller) = app.brain.main_controller_mut() else {
        return;
    };
    if let Err(error) = input.deliver(controller) {
        crate::logging::log(format!("brain input failed: {error}"));
    } else if input.starts_turn() {
        app.mark_brain_turn_started();
    }
}

/// Forward input to an Additional Manual, Skill, or selected Receiver tab.
/// Only Manual metadata can mark an interactive session active.
pub(crate) fn handle_session_tab_input(app: &mut App, input: AgentInput<'_>) {
    if !takes_input(app) {
        return;
    }
    let Some(controller) = app.active_brain_controller_mut() else {
        return;
    };
    if let Err(error) = input.deliver(controller) {
        crate::logging::log(format!("session input failed: {error}"));
    } else if input.starts_turn()
        && let Some(BrainTab::Session(id)) = app.effective_brain_tab()
    {
        app.mark_manual_session_turn_started(id);
    }
}
```

- [ ] **Step 4: Find out who gets it**

Create `src/tui/event_loop/paste.rs`:

```rust
//! Where pasted text goes.
//!
//! A paste is text and never a command. The agent whose panel has the keyboard
//! gets it whole. A text input gets its characters. Where nothing takes text,
//! it is dropped, because its letters would otherwise run shortcuts.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::main_view::MainView;
use crate::tui::App;
use crate::tui::handlers::{
    AgentInput, handle_brain_input, handle_search_key, handle_session_tab_input,
};
use crate::tui::model::{BrainTab, Panel};
use crate::tui::overlay::{ModalInput, modal_input_target};
use crate::tui::search_view::{apply_brain_dir_effect, handle_search_view_key};
use crate::tui::state::BrainDirView;

use super::modal_route::route_modal_key;

/// Who has the keyboard, as far as text goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TextTarget {
    MainAgent,
    SessionAgent,
    /// The input of the open modal. `true` when it holds several lines.
    Modal(bool),
    BrainSearch,
    TaskSearch,
}

/// Hands a paste to whoever has the keyboard.
pub(super) fn route_paste(app: &mut App, text: &str) {
    app.status.clear_flash();
    app.tasks.clear_count();
    match find_text_target(app) {
        Some(TextTarget::MainAgent) => handle_brain_input(app, AgentInput::Paste(text)),
        Some(TextTarget::SessionAgent) => handle_session_tab_input(app, AgentInput::Paste(text)),
        Some(input) => type_text(app, input, text),
        None => {}
    }
}

fn find_text_target(app: &App) -> Option<TextTarget> {
    match modal_input_target(app.overlay.as_ref()) {
        ModalInput::BrainInput => Some(TextTarget::Modal(true)),
        ModalInput::CommandPalette
        | ModalInput::TaskTargetPicker
        | ModalInput::EntryTargetPicker
        | ModalInput::CaptureNote
        | ModalInput::Share
        | ModalInput::ManualSessionRename
        | ModalInput::LogSearch => Some(TextTarget::Modal(false)),
        ModalInput::Panels => find_panel_target(app),
        ModalInput::TaskRemoval
        | ModalInput::SessionClosePicker
        | ModalInput::SessionRenamePicker
        | ModalInput::TaskConfirmation
        | ModalInput::SearchConfirmation
        | ModalInput::LinkPicker
        | ModalInput::AssigneeFilter
        | ModalInput::Help
        | ModalInput::SyncLog
        | ModalInput::LogPath
        | ModalInput::SyncConflicts => None,
    }
}

fn find_panel_target(app: &App) -> Option<TextTarget> {
    if app.shell.focus() == Panel::Brain {
        return app.effective_brain_tab().map(|tab| match tab {
            BrainTab::Main => TextTarget::MainAgent,
            BrainTab::Session(_) => TextTarget::SessionAgent,
        });
    }
    match app.shell.main_view() {
        MainView::BrainSearch if app.shell.brain_dir_view() == BrainDirView::Search => {
            Some(TextTarget::BrainSearch)
        }
        MainView::Tasks if app.tasks.is_searching() => Some(TextTarget::TaskSearch),
        MainView::Tasks | MainView::BrainSearch | MainView::Logs => None,
    }
}

/// Types `text` into an input of brain's own, past every shortcut.
fn type_text(app: &mut App, input: TextTarget, text: &str) {
    for key in text_to_keys(text, input == TextTarget::Modal(true)) {
        match input {
            TextTarget::BrainSearch => {
                let effect = handle_search_view_key(&mut app.shell, &key, false, false);
                apply_brain_dir_effect(app, effect);
            }
            TextTarget::TaskSearch => {
                let _ = handle_search_key(&mut app.tasks, key.code, false);
            }
            TextTarget::Modal(_) | TextTarget::MainAgent | TextTarget::SessionAgent => {
                route_modal_key(app, &key, false);
            }
        }
    }
}

/// The keys that type `text`. A line break is a new line where the input holds
/// several, and a space elsewhere. One at the very end is dropped: it came with
/// the copied line, and nobody meant it. A tab is a space.
fn text_to_keys(text: &str, has_lines: bool) -> Vec<KeyEvent> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let text = text.strip_suffix('\n').unwrap_or(&text);
    text.chars()
        .filter_map(|character| match character {
            '\n' if has_lines => Some(KeyEvent::new(KeyCode::Enter, KeyModifiers::ALT)),
            '\n' | '\t' => Some(KeyCode::Char(' ').into()),
            _ if character.is_control() => None,
            _ => Some(KeyCode::Char(character).into()),
        })
        .collect()
}

#[cfg(test)]
mod tests;
```

In `src/tui/event_loop/mod.rs`, replace:

```rust

mod modal_route;
```

with:

```rust
//!   - `paste`: who gets pasted text

mod modal_route;
mod paste;
```

In `src/tui/event_loop/run.rs`, replace:

```rust
    TaskSearchEffect, handle_brain_key, handle_logs_key, handle_mouse, handle_normal_key,
    handle_search_key, handle_session_tab_key,
```

with:

```rust
    AgentInput, TaskSearchEffect, handle_brain_input, handle_logs_key, handle_mouse,
    handle_normal_key, handle_search_key, handle_session_tab_input,
```

In `src/tui/event_loop/run.rs`, replace:

```rust
use super::modal_route::route_modal_key;
```

with:

```rust
use super::modal_route::route_modal_key;
use super::paste::route_paste;
```

In `src/tui/event_loop/run.rs`, replace:

```rust
enum ApplicationEvent {
```

with:

```rust
enum ApplicationEvent<'a> {
```

In `src/tui/event_loop/run.rs`, replace:

```rust
    Key(KeyEvent),
```

with:

```rust
    Key(KeyEvent),
    Paste(&'a str),
```

In `src/tui/event_loop/run.rs`, replace:

```rust
fn classify_application_event(event: &Event) -> ApplicationEvent {
```

with:

```rust
fn classify_application_event(event: &Event) -> ApplicationEvent<'_> {
```

In `src/tui/event_loop/run.rs`, replace:

```rust
        Event::FocusGained | Event::FocusLost | Event::Key(_) | Event::Paste(_) => {
            ApplicationEvent::Ignore
        }
```

with:

```rust
        Event::Paste(text) => ApplicationEvent::Paste(text),
        Event::FocusGained | Event::FocusLost | Event::Key(_) => ApplicationEvent::Ignore,
```

In `src/tui/event_loop/run.rs`, replace:

```rust
            handle_mouse(app, mouse);
```

with:

```rust
            handle_mouse(app, mouse);
            return None;
        }
        ApplicationEvent::Paste(text) => {
            route_paste(app, text);
```

In `src/tui/event_loop/run.rs`, replace:

```rust
            Some(BrainTab::Session(_)) => handle_session_tab_key(app, k, ctrl),
            Some(BrainTab::Main) => handle_brain_key(app, k, ctrl),
```

with:

```rust
            Some(BrainTab::Session(_)) => {
                handle_session_tab_input(app, AgentInput::Key(k));
                false
            }
            Some(BrainTab::Main) => {
                handle_brain_input(app, AgentInput::Key(k));
                false
            }
```

- [ ] **Step 5: Ask the terminal to mark pastes**

In `src/tui/runtime/terminal.rs`, replace:

```rust
/// Enter, and brain's own mouse setup. Pastes still arrive as plain keys.
const fn shell_settings() -> TerminalSettings {
    TerminalSettings::full_screen()
        .without_step(TerminalStep::Paste)
```

with:

```rust
/// Enter, and brain's own mouse setup.
const fn shell_settings() -> TerminalSettings {
    TerminalSettings::full_screen()
```

In `tests/tui_receiver_dispatch_architecture/analysis.rs`, replace:

```rust
            "forward_key" => Some("interactive AgentController forward_key"),
```

with:

```rust
            "forward_key" => Some("interactive AgentController forward_key"),
            "forward_paste" => Some("interactive AgentController forward_paste"),
```

In `tests/tui_receiver_dispatch_architecture/round_sixteen_mutations.rs`, replace:

```rust
            "interactive AgentController forward_key",
```

with:

```rust
            "interactive AgentController forward_key",
        ),
        (
            "forward_paste",
            "controller.forward_paste(\"text\");",
            "interactive AgentController forward_paste",
```

- [ ] **Step 6: Watch them pass**

Run:

```sh
cargo test --profile fast-test --lib
cargo test --profile fast-test --test tui_receiver_dispatch_architecture --test tui_construction_boundary
```

Expected: PASS.

- [ ] **Step 7: Bring the docs along**

In `docs/architecture.md`, replace:

```markdown

### `session.rs`
```

with:

```markdown

Pasted text arrives as one event. `tui/event_loop/paste.rs` hands it whole to the
agent whose panel has the keyboard, or types it into the open input, where a
line break is a space unless the input holds several lines. Where nothing takes
text it is dropped.

### `session.rs`
```

In `docs/decisions.md`, replace:

```markdown

- **"Unknown" closes nothing.** When the system cannot say how a program is
```

with:

```markdown

- **A paste arrives as one.** Terminal pastes used to come in as keys, so each
  line break in one was an Enter, and an agent took the first line as a whole
  prompt. brain now asks its terminal to mark pastes. Its own inputs take them
  too, and a paste where nothing takes text runs no shortcut.
- **"Unknown" closes nothing.** When the system cannot say how a program is
```

In `docs/features.md`, replace:

```markdown
embedded frontends does not strand the scroll binding.
```

with:

```markdown
embedded frontends does not strand the scroll binding.

Pasting into the brain panel gives the agent the whole text at once, and nothing
is sent until you press Enter. In brain's own one-line inputs a pasted line break
becomes a space, and the message input keeps it. Pasting where nothing takes text
does nothing.
```

In `docs/testing.md`, replace:

```markdown
  any, and that a dropped pane leaves no job behind. Each test waits for
  something the program prints. History, key bytes and the shutdown stages are
  the toolkit's and are tested there. A transport that stands in for a pane takes
  the status of an ended program from `agent::pane::test_support::ended_status`.
```

with:

```markdown
  any, that a paste arrives whole, and that a dropped pane leaves no job behind.
  Each test waits for something the program prints. History, key bytes and the
  shutdown stages are the toolkit's and are tested there. A transport that stands
  in for a pane takes the status of an ended program from
  `agent::pane::test_support::ended_status`.
- **Pastes** (`tui/app_brain/tests/paste.rs`, `tui/event_loop/paste/tests.rs`).
  Every place with a text input, and the places without one.
```

- [ ] **Step 8: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.)(\d+)\.\d+/$1 . ($2 + 1) . ".0"/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add Cargo.toml Cargo.lock src docs tests
git commit -m "feat: give a paste to the agent as one paste (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 5: Finish

**Files:** none.

- [ ] **Step 1: Check what is left**

```sh
rg -n 'pty_pane|PtyPane|ChildExitObservation|forward_terminal_input|tui.term' src tests Cargo.toml
rg -n 'vt100|portable_pty' src
cargo tree -d --depth 0 -e normal | grep -E '^(ratatui|crossterm|vt100) '
```

Expected: nothing from all three. `docs/` still names the old file in dated change logs,
which stay.

- [ ] **Step 2: Run the repository's checks, once**

```sh
cargo clippy --release --all-targets -- -D warnings
cargo test --profile fast-test
python3 -B -m unittest discover -s tests/fixtures/m1
```

Expected: all succeed. Fix what they report, then run them again.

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
  --supported-dir "$SUPPORTED" --results "$RESULTS/toolkit-panes-m1.jsonl"
python3 -B scripts/check_m2_sessions.py --matrix all --brain target/release/brain \
  --lease-brain target/test-leases/fast-test/brain \
  --supported-dir "$SUPPORTED" --results "$RESULTS/toolkit-panes-m2.jsonl"
```

Expected: every case `PASS`. For one flaky case, `--cases <name>` runs it alone.

- [ ] **Step 4: Needs a person: use it once**

This holds nothing back. The matrices use throwaway homes. Someone whose agents
are signed in opens brain in iTerm2 and once more inside tmux, with
`target/release/brain -w <workspace>`, and

- pastes three lines into the brain panel: they arrive as one prompt, and nothing
  is sent before Enter;
- moves through the agent's own menus with the arrow keys;
- moves between the agent and the tasks: the only cursor is where typing goes, and
  no block is left in the agent's text;
- scrolls back with Alt+U while the agent answers: the text stays in place;
- quits brain: `ps` shows none of the agents it started.

- [ ] **Step 5: Push**

```sh
git push -u origin HEAD
git log --oneline origin/main..HEAD
```

Expected: four commits, each with its version. The repository has no CI
workflow, so Steps 2 and 3 are the checks.

Landing means brain has no terminal emulator, key encoder or process teardown of
its own, and `m13-brain-agent-input` can put the toolkit's launches on top.
