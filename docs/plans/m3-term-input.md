# `m3-term-input` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `avandar-tui-term` reads keys and gives a paste as one event on every platform, says whether the terminal is dark or light, and copies to the clipboard by the best way there is.

**Architecture:** An `InputReader` sits where an app called crossterm's `poll` and `read`. Behind it are two small deciders over plain values: one tells a paste from typing, the other tells a color answer from typing. The clipboard is a list of routes chosen from the environment and tried in order, and the laboratory proves all three in real terminals.

**Tech Stack:** Rust 1.88, edition 2024, crossterm 0.29, ratatui 0.30 without default features, for its color type. The harness uses Node 22 or later and Playwright. Use Python 3.10 or later with the current iTerm2 driver.

**Repository:** `AvandarLabs/avandar-tui-kit`, from `main`.

**Specs:** `avandar-tui-term`: [input](../specs/avandar-tui-term.md#input), [colors](../specs/avandar-tui-term.md#colors), [clipboard](../specs/avandar-tui-term.md#clipboard), [the laboratory](../specs/avandar-tui-term.md#term_lab), [which slice proves what](../specs/avandar-tui-term.md#which-slice-proves-what), [colors and pastes, as measured](../specs/avandar-tui-term.md#colors-and-pastes-as-measured), [pending proofs](../specs/avandar-tui-term.md#pending-proofs). [Roadmap, Slices](../specs/roadmap.md#slices).

---

## Before you start

**Start on a fresh branch.** The rig prerequisite landed at `5f0eda3`.
It brought ATK-68 and diagnostics. The input slice remains open. Run
Tasks 1 through 13a after the following checks. Keep `rig/probe` as an
independent comparison. The [live proof](../tmux-color-answers.md#completion-bar)
follows Task 13a's drag traces, strict drag check and repair of every
demonstrated cause, and gates Task 14, input landing
and all `m3-term-labs` work.

- [ ] **Verify the reviewed base and landed prerequisite.**

Follow the [toolkit checks](README.md#toolkit-checks) including the lab
setup. Save `BASE` for the proof. In each new shell unset any program
binary overrides. Run the guest tests through discovery (ATK-89).

```sh
unset CARGO_TARGET_DIR RIG_XTERM_PROGRAM_BIN RIG_ITERM2_PROGRAM_BIN
BASE=$(git rev-parse HEAD) || exit 1
export BASE
git merge-base --is-ancestor d5502fd488f95098c8134e9debe9c8bd421d4230 "$BASE" || exit 1
git merge-base --is-ancestor 5f0eda3c865f4a13c6bd6dec87b4b5237bd8e910 "$BASE" || exit 1
node rig/xterm/src/describe_lab.mjs term_lab --cargo-args || exit 1
node rig/xterm/src/describe_lab.mjs capability_probe --cargo-args || exit 1
cargo test --locked -p avandar-tui-term --all-features || exit 1
cargo test --locked -p rig-checks -p rig-probe || exit 1
node --test "rig/orca/test/*.test.mjs" || exit 1
npm --prefix rig/xterm test || exit 1
python3 -B -m unittest discover -s rig/iterm2/tests -p 'test_outer_terminal_fence_unit.py' || exit 1
python3 -B -m unittest discover -s rig/iterm2/tests -p 'test_*.py' || exit 1
```

Require `avandar-tui-term` with `term_lab` and `mouse`, and `rig-probe`
with `capability_probe`. Check the complete and fragmented OSC 11 cases
in `rig/orca/test/terminal_session.test.mjs` and the two distinct negative
cases in `run_record.test.mjs` for a command that never started and a
started command without a status. Require these cases to run and all
suites to pass. A skipped case cannot demonstrate a prerequisite.

- [ ] **Keep diagnosis separate from evidence of current behavior.**

Read [what is known](../tmux-color-answers.md#what-is-known). The input
owner may prepare the proof and diagnose the losses now. Keep ATK-30
and ATK-72 open. Their historical explanations hold neither Task 1 nor
the start of the series. Hand remaining investigation to the roadmap
after input. Require the [investigation checks](../tmux-color-answers.md#investigation-checks)
before the earlier of acceptance or any first release. A recurrence
stops affected work immediately. Preserve the first failure privately,
reproduce it, add a failing regression and repair it before resuming.

Keep each lab's own checks. Tie drained and copied looks to their key's
frame or later in both the live driver and saved evidence. Require the
clipboard values in the same sample. Complete ATK-74 in Task 12a before
Task 13. Reserve four background terminals for the loaded groups and
exclusive VM and VNC access for the serial runs.

Record the actual unit, documentation and lab baselines on the landed
revision. The landed guard passed 87 unit and 3 documentation tests
on macOS with all features. Retain every landed test. Expect the descriptor to name
`avandar-tui-term` and no failing tests. Later counts refer to additions
on the same platform. Confirm the guard's imports, dependencies, frame
identifiers and test fixtures before moving any code.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `TermError` has `Read` and `Write` with a `source` | `grep -n 'Read {\|Write {' crates/avandar-tui-term/src/error.rs` | Add the missing one as the others are, with its sentence in `Display` |
| `TerminalEnvironment` has `host`, `term`, `is_tmux`, `is_ssh`, `displays`, `is_dumb` and `from_lookup` | `grep -n 'pub ' crates/avandar-tui-term/src/environment.rs` | Use the names it has now, in `clipboard/routes.rs` and its tests only |
| `interface.rs` reads events with `crossterm::event::read` in one loop, and each key is one arm of `handle_event` | `grep -n 'event::read\|fn handle_event' crates/avandar-tui-term/examples/term_lab/interface.rs` prints two lines | Put the reader where the loop is now |
| A scenario is a summary, a list of runs and a check of one name, in `runs.mjs` and `checks.mjs` | `grep -n 'SCENARIO_SUMMARIES = \|RUN_LISTS = \|const CHECKS = ' rig/xterm/src/labs/term_lab/*.mjs` prints three lines | Add the new ones the way the others are added |
| The browser bridge can hold a background answer back, and a session can read tmux's buffer | `grep -rn 'holdBackgroundReply\|readTmuxBuffer' rig/xterm/src | head -3` | Look for the name it has now, and change `xterm_driver.mjs` only |

## Interfaces

### Consumes

- `error::TermError::{Read, Write}`, `environment::{TerminalEnvironment, HostSystem}`, and in the documentation `guard::TerminalGuard::set_paste_enabled`.
- `ratatui::style::Color`.
- In the laboratory: `runs.mjs`, `checks.mjs`, `evidence.mjs` and `xterm_driver.mjs` of `term_lab`, `readMeasured` in `rig/xterm/src/labs/support/measured.mjs`, and `LabSession` in `rig/iterm2/driver/labs/term_scenarios/lab_session.py`.

### Produces

Items are public through their module only. The crate root re-exports nothing.

`input`:

```rust
pub trait EventSource {
    fn poll(&mut self, wait: Duration) -> io::Result<bool>;
    fn read(&mut self) -> io::Result<Event>;
    fn now(&self) -> Instant { Instant::now() }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct CrosstermEvents;

impl EventSource for CrosstermEvents { /* ... */ }

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PasteBurstSettings {
    pub min_characters: usize,
    pub max_gap: Duration,
    pub max_characters: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct InputSettings {
    pub paste_burst: Option<PasteBurstSettings>,
}

impl Default for InputSettings { /* ... */ }
impl Default for PasteBurstSettings { /* ... */ }

#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum KeyOrPaste {
    Key(KeyEvent),
    Paste(String),
}

pub struct InputReader<S = CrosstermEvents> { /* private */ }

impl InputReader { pub fn new() -> Self; }
impl Default for InputReader { /* the same as `new` */ }

impl<S: EventSource> InputReader<S> {
    pub fn with_source(source: S, settings: InputSettings) -> Self;

    pub const fn settings_mut(&mut self) -> &mut InputSettings;

    pub fn next_event(&mut self, wait: Duration) -> Result<Option<Event>, TermError>;

    pub fn next_input(&mut self, wait: Duration) -> Result<Option<KeyOrPaste>, TermError>;

    pub fn discard_pending(
        &mut self,
        is_force_quit: impl FnMut(&KeyEvent) -> bool,
    ) -> Result<bool, TermError>;

    pub fn request_background(
        &mut self,
        writer: &mut impl Write,
        settings: &BackgroundSettings,
    ) -> Result<Option<BackgroundColor>, TermError>;

    pub const fn take_late_background(&mut self) -> Option<BackgroundColor>;
}
```

`colors`:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BackgroundColor { pub red: u8, pub green: u8, pub blue: u8 }

impl BackgroundColor {
    pub fn luminance(self) -> f64;
    pub fn is_dark(self) -> bool;
}

impl From<BackgroundColor> for ratatui::style::Color; // Color::Rgb

pub const BACKGROUND_QUERY: &[u8];

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct BackgroundSettings {
    pub wait: Duration,
    pub listen_window: Duration,
    pub max_hold: Duration,
}

impl Default for BackgroundSettings { /* ... */ }

pub fn write_background_query(writer: &mut impl Write) -> Result<(), TermError>;

pub struct BackgroundListener { /* private */ }

impl BackgroundListener {
    pub fn new(now: Instant, settings: &BackgroundSettings) -> Self;

    #[must_use]
    pub fn filter_event(&mut self, event: Event, now: Instant) -> Vec<Event>;

    #[must_use]
    pub fn tick(&mut self, now: Instant) -> Vec<Event>;

    pub fn next_deadline(&self) -> Option<Instant>;

    pub fn is_listening(&self, now: Instant) -> bool;

    pub const fn take_color(&mut self) -> Option<BackgroundColor>;
}
```

`clipboard`:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Osc52Form {
    Plain,
    TmuxPassthrough,
    PlainAndPassthrough,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ClipboardRoute { Pbcopy, WlCopy, Xclip, Xsel, PowerShell, Osc52(Osc52Form) }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct TmuxClipboard {
    pub is_passthrough_allowed: bool,
    pub is_set_clipboard_on: bool,
    pub has_control_client: bool,
}

impl TmuxClipboard {
    pub const fn new() -> Self;
    pub const fn with_passthrough_allowed(self, is_allowed: bool) -> Self;
    pub const fn with_set_clipboard_on(self, is_on: bool) -> Self;
    pub const fn with_control_client(self, has_control_client: bool) -> Self;
}

impl Default for TmuxClipboard { /* the same as `new` */ }

pub fn probe_tmux_clipboard(timeout: Duration) -> Option<TmuxClipboard>;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ClipboardPreference {
    #[default]
    LocalTool,
    TmuxRoute,
}

pub fn choose_clipboard_routes(
    environment: &TerminalEnvironment,
    tmux: Option<TmuxClipboard>,
    preference: ClipboardPreference,
) -> Result<Vec<ClipboardRoute>, ClipboardError>;

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ClipboardSettings {
    pub command_timeout: Duration,
    pub max_osc52_bytes: usize,
}

impl Default for ClipboardSettings { /* ... */ }

pub fn copy_to_clipboard(
    text: &str,
    routes: &[ClipboardRoute],
    writer: &mut impl Write,
    settings: &ClipboardSettings,
) -> Result<ClipboardReport, ClipboardError>;

pub fn build_osc52(text: &str, form: Osc52Form) -> Vec<u8>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CopyDelivery {
    Confirmed,
    SentUnconfirmed,
}

#[derive(Debug)]
#[non_exhaustive]
pub struct ClipboardReport {
    pub route: ClipboardRoute,
    pub delivery: CopyDelivery,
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
    DumbTerminal,
    BlockedByTmux,
}
```

What other slices build on in the laboratory:

| Place | What it is for |
| --- | --- |
| `rig/xterm/src/labs/term_lab/input_runs.mjs` | The runs that read, ask and copy, as plain data |
| `listScenarios(terminal)` in `runs.mjs` | The scenarios of one kind of terminal, with the tmux modes and platforms each is for |
| `term_lab --supervise --environment NAME=value` | A variable for the lab, for example `SSH_TTY=lab` |

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/input.rs` | Create | The settings, `KeyOrPaste`, the module's front page |
| `src/input/source.rs` | Create | `EventSource`, `CrosstermEvents` |
| `src/input/burst.rs` | Create | Whether keys that arrived together were typed or pasted |
| `src/input/reader.rs` | Create | `InputReader` |
| `src/input/tests.rs`, `src/input/tests/{bursts,background}.rs` | Create | Scripted events, a clock that moves only while the reader waits, and the tests over both |
| `src/colors.rs` | Create | `BackgroundColor`, `BackgroundSettings`, the query |
| `src/colors/reply.rs` | Create | The answer, key by key |
| `src/colors/listener.rs`, `src/colors/tests.rs` | Create | `BackgroundListener` |
| `src/clipboard.rs` | Create | `ClipboardSettings`, `copy_to_clipboard` |
| `src/clipboard/{routes,osc52,report,tools,tmux}.rs` | Create | Which ways are worth trying, the escape sequence, what is known afterwards, the system's tools, what tmux says |
| `src/clipboard/tests.rs`, `src/clipboard/tests/{stub_tools,unix_tools}.rs` | Create | Their tests, with programs in the place of the tools |
| `src/lib.rs`, `Cargo.toml`, `README.md` | Change | The new modules, `ratatui`, the front page |
| `rig/iterm2/driver/{iterm_window/__init__,guest_scripts}.py`, `rig/iterm2/tests/test_guest_defaults_unit.py` | Change before Task 13 | Separate preferences for each session (ATK-74) |
| `rig/orca/proof_group.mjs`, `rig/orca/labs/support/{color_gate,terminal_session,run_record}.mjs` and `rig/orca/test/proof_group.test.mjs` | Add proof support in Task 13a | Four gated sessions and live probes, launch and exit evidence |
| `rig/orca/labs/support/{proof_lane.mjs,probe_hold.mjs,hold_probe.py,suspend_exec.c}`, `rig/orca/test/probe_hold.test.mjs` | Add in Task 13a | Holding the four unchanged probes before their last section |
| `rig/iterm2/driver/{scenarios/__init__,guest_scripts,iterm_window/__init__}.py`, `rig/iterm2/tests` and the original `rig/probe` | Trace before measuring and repair the demonstrated cause | VM batch OSC 11 and independent OSC 4 evidence |
| `examples/term_lab/{copying,stub_tools}.rs`, `examples/term_lab/args/input.rs` | Create | Copying with a record of it, the lab in the place of a clipboard tool, the new options |
| `examples/term_lab/{args,interface,main,record,supervisor,terminal_state}.rs`, `examples/term_lab/terminal_state/{unix,windows}.rs` | Change | The reader in the loop, and the keys `b`, `c`, `C` and `d` |
| `rig/xterm/src/labs/term_lab/{run_parts,records,input_runs,input_checks,system_clipboard}.mjs` | Create | The new scenarios and checks, and what the old ones share with them |
| `rig/xterm/src/labs/term_lab.mjs`, `rig/xterm/src/labs/term_lab/{runs,checks,evidence,cli,run_scenario,xterm_driver}.mjs` | Change | Where each scenario runs, clipboards as evidence, typed keys |
| `rig/xterm/test/unit/term_lab/input_checks.test.mjs` | Create | Tests that spoil the evidence of each new scenario |
| `rig/xterm/test/unit/term_lab/{cli,evidence,looks}.test.mjs`, `rig/xterm/test/fixtures/term_lab_evidence.mjs` | Change | The same for what drives them |
| `rig/iterm2/driver/{vnc_input,interactive_steps}.py` and related tests | Trace both paths, require the complete drag, repair any demonstrated cause | Plain and full tmux drags in the probe (ATK-32) |
| `rig/orca/labs/term_lab.mjs`, `rig/orca/labs/term_lab/orca_driver.mjs`, `rig/orca/test/term_lab.test.mjs` | Change | The scenarios Orca can take part in |
| `rig/iterm2/driver/labs/term_lab.py`, `rig/iterm2/driver/labs/support/__init__.py`, `rig/iterm2/driver/labs/term_scenarios/*.py`, `rig/iterm2/tests/term_scenarios/*.py` | Change | The same in iTerm2 |
| `docs/term.md`, `docs/architecture.md`, `docs/terminals.md` | Change | The guide, the dependency, what was measured on Windows |

`src/`, `examples/`, `Cargo.toml` and `README.md` are inside `crates/avandar-tui-term/`. `Cargo.lock` does not change: `ratatui` is already one of the crate's development dependencies.

## Rules for this slice

[`CLAUDE.md`](../../CLAUDE.md), [`docs/rules/rust.md`](../rules/rust.md) and [`docs/rules/tui.md`](../rules/tui.md) hold. Beyond them:

- **The two pending proofs need a Windows runner.** Long pastes are proved at the end of Task 3 and the copy by PowerShell at the end of Task 11, the first moments the laboratory can show them. Neither waits for the Finish.
- **No test touches the clipboard of the machine it runs on.** Unit tests copy with a program of their own, and the laboratory with stand-ins on `PATH`. The real tools are read back only on the Windows runner and in the virtual machine.
- **No test sleeps to wait for the terminal.** The reader's clock comes from its source, and the tests' source moves it.
- **`Debug` never prints what a person typed, pasted or copied.** Each type that holds such a thing has a test for it.

## Tasks

### Task 1: One reader for keys and pastes

**Files:**

- Create: `crates/avandar-tui-term/src/input.rs`, `crates/avandar-tui-term/src/input/source.rs`, `crates/avandar-tui-term/src/input/reader.rs`
- Modify: `crates/avandar-tui-term/src/lib.rs`
- Test: `crates/avandar-tui-term/src/input/tests.rs`

- [x] **Step 1: A script in the place of a terminal, and the failing tests over it**

In `crates/avandar-tui-term/src/lib.rs`, replace:

```rust
pub mod guard;
```

with:

```rust
pub mod guard;
pub mod input;
```

Create `crates/avandar-tui-term/src/input.rs`:

```rust
#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-term/src/input/tests.rs`:

```rust
use std::cell::RefCell;
use std::collections::VecDeque;
use std::io;
use std::rc::Rc;
use std::time::{Duration, Instant};

use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use super::*;
use crate::error::TermError;

const LONG_WAIT: Duration = Duration::from_secs(60);

/// Events with the times they arrive at, and a clock that only moves while the
/// reader waits.
#[derive(Clone)]
struct ScriptedEvents(Rc<RefCell<Script>>);

struct Script {
    start: Instant,
    now: Instant,
    events: VecDeque<(Instant, Event)>,
    /// Whether reading fails once the events are gone.
    is_broken: bool,
}

impl ScriptedEvents {
    /// `events` are all there from the start.
    fn new(events: impl IntoIterator<Item = Event>) -> Self {
        let start = Instant::now();
        let script = Self(Rc::new(RefCell::new(Script {
            start,
            now: start,
            events: VecDeque::new(),
            is_broken: false,
        })));
        script.add(0, events);
        script
    }

    /// Adds events that arrive so many milliseconds after the start.
    fn add(&self, milliseconds: u64, events: impl IntoIterator<Item = Event>) {
        let mut script = self.0.borrow_mut();
        let arrival = script.start + Duration::from_millis(milliseconds);
        script
            .events
            .extend(events.into_iter().map(|event| (arrival, event)));
    }

    fn elapsed_ms(&self) -> u128 {
        let script = self.0.borrow();
        script.now.duration_since(script.start).as_millis()
    }
}

impl EventSource for ScriptedEvents {
    fn poll(&mut self, wait: Duration) -> io::Result<bool> {
        let mut script = self.0.borrow_mut();
        let deadline = script.now.checked_add(wait);
        let arrival = script.events.front().map(|(arrival, _)| *arrival);
        if arrival.is_none() && script.is_broken {
            return Err(io::Error::other("the terminal is gone"));
        }
        let is_ready = arrival.is_some_and(|arrival| deadline.is_none_or(|end| arrival <= end));
        let reached = if is_ready { arrival } else { deadline };
        script.now = script
            .now
            .max(reached.expect("a wait ends or an event comes"));
        Ok(is_ready)
    }

    fn read(&mut self) -> io::Result<Event> {
        let (_, event) = self
            .0
            .borrow_mut()
            .events
            .pop_front()
            .expect("poll said yes");
        Ok(event)
    }

    fn now(&self) -> Instant {
        self.0.borrow().now
    }
}

fn create_key(code: KeyCode, modifiers: KeyModifiers, kind: KeyEventKind) -> Event {
    Event::Key(KeyEvent::new_with_kind(code, modifiers, kind))
}

fn press(code: KeyCode) -> Event {
    create_key(code, KeyModifiers::NONE, KeyEventKind::Press)
}

fn press_with(code: KeyCode, modifiers: KeyModifiers) -> Event {
    create_key(code, modifiers, KeyEventKind::Press)
}

fn release(code: KeyCode) -> Event {
    create_key(code, KeyModifiers::NONE, KeyEventKind::Release)
}

/// The presses of `text`, as every terminal sends them.
fn press_each(text: &str) -> Vec<Event> {
    text.chars()
        .map(|character| press(KeyCode::Char(character)))
        .collect()
}

/// Everything the reader gives without waiting.
fn read_all(reader: &mut InputReader<ScriptedEvents>) -> Vec<Event> {
    std::iter::from_fn(|| reader.next_event(Duration::ZERO).expect("the script works")).collect()
}

fn create_reader(script: &ScriptedEvents) -> InputReader<ScriptedEvents> {
    InputReader::with_source(script.clone())
}

#[test]
fn an_event_arrives_when_it_is_there_and_nothing_at_the_end_of_the_wait() {
    let script = ScriptedEvents::new([]);
    script.add(30, [press(KeyCode::Up)]);
    let mut reader = create_reader(&script);

    let event = reader.next_event(Duration::from_millis(20)).unwrap();
    assert_eq!((event, script.elapsed_ms()), (None, 20));

    let event = reader.next_event(Duration::from_millis(20)).unwrap();
    assert_eq!((event, script.elapsed_ms()), (Some(press(KeyCode::Up)), 30));

    // A wait too long to have an end is only a long one.
    script.add(5_000, [press(KeyCode::Down)]);
    let event = reader.next_event(Duration::MAX).unwrap();
    assert_eq!(event, Some(press(KeyCode::Down)));
}

#[test]
fn next_input_skips_releases_and_goes_on_with_the_rest_of_the_wait() {
    let script = ScriptedEvents::new([]);
    script.add(10, [release(KeyCode::Enter)]);
    script.add(20, [release(KeyCode::Char('a'))]);
    script.add(40, [press(KeyCode::Char('b'))]);
    let mut reader = create_reader(&script);

    let input = reader.next_input(Duration::from_millis(30)).unwrap();
    assert_eq!((input, script.elapsed_ms()), (None, 30));

    let input = reader.next_input(Duration::from_millis(30)).unwrap();
    let key = KeyEvent::from(KeyCode::Char('b'));
    assert_eq!(input, Some(KeyOrPaste::Key(key)));
    assert_eq!(script.elapsed_ms(), 40);
}

#[test]
fn next_event_passes_releases_on() {
    let events = [press(KeyCode::Enter), release(KeyCode::Enter)];
    let script = ScriptedEvents::new(events.clone());
    assert_eq!(read_all(&mut create_reader(&script)), events);
}

#[test]
fn next_input_returns_at_once_for_an_event_that_is_no_input() {
    let script = ScriptedEvents::new([Event::Resize(80, 24), press(KeyCode::Esc)]);
    let mut reader = create_reader(&script);
    assert_eq!(reader.next_input(LONG_WAIT).unwrap(), None);
    let key = KeyEvent::from(KeyCode::Esc);
    assert_eq!(
        reader.next_input(LONG_WAIT).unwrap(),
        Some(KeyOrPaste::Key(key))
    );
    assert_eq!(script.elapsed_ms(), 0);
}

#[test]
fn every_line_break_in_a_paste_is_a_line_feed() {
    let script = ScriptedEvents::new([Event::Paste("a\r\nb\rc\nd\n\r".to_owned())]);
    let mut reader = create_reader(&script);
    let input = reader.next_input(LONG_WAIT).unwrap();
    assert_eq!(input, Some(KeyOrPaste::Paste("a\nb\nc\nd\n\n".to_owned())));
}

#[test]
fn a_terminal_that_cannot_be_read_is_an_error_every_time() {
    let script = ScriptedEvents::new([press(KeyCode::Up)]);
    script.0.borrow_mut().is_broken = true;
    let mut reader = create_reader(&script);
    assert!(reader.next_event(LONG_WAIT).is_ok());
    assert!(matches!(
        reader.next_event(LONG_WAIT),
        Err(TermError::Read { .. })
    ));
    assert!(matches!(
        reader.next_input(LONG_WAIT),
        Err(TermError::Read { .. })
    ));
    assert!(matches!(
        reader.discard_pending(|_| false),
        Err(TermError::Read { .. })
    ));
}

#[test]
fn discarding_goes_on_after_the_key_that_asks_to_quit() {
    let is_force_quit =
        |key: &KeyEvent| key.code == KeyCode::Char('q') && key.modifiers == KeyModifiers::CONTROL;
    let script = ScriptedEvents::new(press_each("ab"));
    script.add(0, [press_with(KeyCode::Char('q'), KeyModifiers::CONTROL)]);
    script.add(0, press_each("cd"));
    script.add(5, press_each("e"));
    let mut reader = create_reader(&script);

    let mut seen_keys = String::new();
    let has_force_quit = reader
        .discard_pending(|key| {
            seen_keys.extend(key.code.as_char());
            is_force_quit(key)
        })
        .unwrap();
    assert!(has_force_quit);
    assert_eq!(seen_keys, "abqcd");
    assert_eq!(script.elapsed_ms(), 0, "it waited for more");

    // What is typed afterwards stays.
    assert_eq!(
        reader.next_event(LONG_WAIT).unwrap(),
        Some(press(KeyCode::Char('e')))
    );
    assert!(!reader.discard_pending(is_force_quit).unwrap());
}

#[test]
fn a_discarded_release_is_not_a_key() {
    let script = ScriptedEvents::new([release(KeyCode::Char('q'))]);
    let mut reader = create_reader(&script);
    assert!(!reader.discard_pending(|_| true).unwrap());
}

#[test]
fn debug_never_shows_what_was_typed() {
    let cases = [
        (
            KeyOrPaste::Key(KeyCode::Char('x').into()),
            "Key(a character)",
        ),
        (KeyOrPaste::Key(KeyCode::Up.into()), "Key(Up)"),
        (
            KeyOrPaste::Key(KeyEvent::new(KeyCode::F(5), KeyModifiers::SHIFT)),
            "Key(F(5) with Shift)",
        ),
        (
            KeyOrPaste::Paste("é 界 🦀".to_owned()),
            "Paste(5 characters)",
        ),
    ];
    for (input, text) in cases {
        assert_eq!(format!("{input:?}"), text);
    }
}
```

- [x] **Step 2: See them fail**

Run: `cargo test -p avandar-tui-term --all-features`

Expected: FAIL with ``cannot find trait `EventSource` in this scope`` and ``cannot find type `InputReader` in this scope``.

- [x] **Step 3: Where events come from**

Create `crates/avandar-tui-term/src/input/source.rs`:

```rust
//! Where events come from.

use std::io;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event};

/// Where events come from. Tests give a scripted one.
pub trait EventSource {
    /// Whether an event is ready within `wait`.
    ///
    /// # Errors
    ///
    /// When the terminal cannot be read.
    fn poll(&mut self, wait: Duration) -> io::Result<bool>;

    /// The next event. Called only after `poll` said yes.
    ///
    /// # Errors
    ///
    /// When the terminal cannot be read.
    fn read(&mut self) -> io::Result<Event>;

    /// The clock the reader's waits use.
    fn now(&self) -> Instant {
        Instant::now()
    }
}

/// crossterm's events.
#[derive(Debug, Clone, Copy, Default)]
pub struct CrosstermEvents;

impl EventSource for CrosstermEvents {
    fn poll(&mut self, wait: Duration) -> io::Result<bool> {
        event::poll(wait)
    }

    fn read(&mut self) -> io::Result<Event> {
        event::read()
    }
}
```

- [x] **Step 4: The reader**

Replace all of `crates/avandar-tui-term/src/input.rs` with:

```rust
//! Keys and pastes, read once and in order.
//!
//! [`InputReader`] sits where an app called crossterm's `poll` and `read`. It
//! gives keys and pastes in the order they came, and it can throw away what was
//! typed ahead.
//!
//! ```no_run
//! use std::time::Duration;
//!
//! use avandar_tui_term::input::{InputReader, KeyOrPaste};
//! use crossterm::event::KeyCode;
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let mut reader = InputReader::new();
//! loop {
//!     // Draw here.
//!     match reader.next_input(Duration::from_millis(250))? {
//!         Some(KeyOrPaste::Key(key)) if key.code == KeyCode::Char('q') => break,
//!         Some(KeyOrPaste::Paste(text)) => println!("{} lines", text.lines().count()),
//!         _ => {}
//!     }
//! }
//! # Ok(())
//! # }
//! ```

use std::fmt;

use crossterm::event::{KeyCode, KeyEvent};

mod reader;
mod source;
#[cfg(test)]
mod tests;

pub use reader::InputReader;
pub use source::{CrosstermEvents, EventSource};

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

impl fmt::Debug for KeyOrPaste {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Key(key) if matches!(key.code, KeyCode::Char(_)) => {
                formatter.write_str("Key(a character)")
            }
            Self::Key(key) if key.modifiers.is_empty() => write!(formatter, "Key({:?})", key.code),
            Self::Key(key) => write!(formatter, "Key({:?} with {})", key.code, key.modifiers),
            Self::Paste(text) => write!(formatter, "Paste({} characters)", text.chars().count()),
        }
    }
}
```

Create `crates/avandar-tui-term/src/input/reader.rs`:

```rust
//! The reader an app's loop calls.

use std::time::{Duration, Instant};

use crossterm::event::{Event, KeyEvent, KeyEventKind};

use super::{CrosstermEvents, EventSource, KeyOrPaste};
use crate::error::TermError;

/// Reads the terminal's events.
pub struct InputReader<S = CrosstermEvents> {
    source: S,
}

impl InputReader {
    /// A reader of crossterm's events.
    #[must_use]
    pub const fn new() -> Self {
        Self::with_source(CrosstermEvents)
    }
}

impl Default for InputReader {
    fn default() -> Self {
        Self::new()
    }
}

impl<S: EventSource> InputReader<S> {
    /// A reader of the events of `source`.
    pub const fn with_source(source: S) -> Self {
        Self { source }
    }

    /// The next event within `wait`, or `None`. Every line break in a paste is
    /// `\n`.
    ///
    /// # Errors
    ///
    /// [`TermError::Read`] when the terminal cannot be read.
    pub fn next_event(&mut self, wait: Duration) -> Result<Option<Event>, TermError> {
        if !self.poll(wait)? {
            return Ok(None);
        }
        Ok(Some(match self.receive()? {
            Event::Paste(text) => Event::Paste(normalize_line_breaks(&text)),
            event => event,
        }))
    }

    /// The next key or paste within `wait`. `None` for the end of the wait and
    /// at once for a resize or any other event: draw, and call again.
    ///
    /// # Errors
    ///
    /// [`TermError::Read`] when the terminal cannot be read.
    pub fn next_input(&mut self, wait: Duration) -> Result<Option<KeyOrPaste>, TermError> {
        let deadline = self.source.now().checked_add(wait);
        loop {
            let remaining = calculate_remaining(deadline, self.source.now());
            match self.next_event(remaining)? {
                Some(Event::Key(key)) if key.kind == KeyEventKind::Release => {}
                Some(Event::Key(key)) => return Ok(Some(KeyOrPaste::Key(key))),
                Some(Event::Paste(text)) => return Ok(Some(KeyOrPaste::Paste(text))),
                _ => return Ok(None),
            }
        }
    }

    /// Throws away everything typed so far, without waiting for more, and says
    /// whether any key in it asked to quit. `is_force_quit` sees every press
    /// thrown away.
    ///
    /// # Errors
    ///
    /// [`TermError::Read`] when the terminal cannot be read.
    pub fn discard_pending(
        &mut self,
        mut is_force_quit: impl FnMut(&KeyEvent) -> bool,
    ) -> Result<bool, TermError> {
        let mut has_force_quit = false;
        while self.poll(Duration::ZERO)? {
            if let Event::Key(key) = self.receive()?
                && key.kind != KeyEventKind::Release
            {
                has_force_quit |= is_force_quit(&key);
            }
        }
        Ok(has_force_quit)
    }

    fn poll(&mut self, wait: Duration) -> Result<bool, TermError> {
        self.source
            .poll(wait)
            .map_err(|source| TermError::Read { source })
    }

    /// Reads the event that `poll` promised.
    fn receive(&mut self) -> Result<Event, TermError> {
        self.source
            .read()
            .map_err(|source| TermError::Read { source })
    }
}

/// `text` with `\n` for every line break.
fn normalize_line_breaks(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// What is left until `deadline`. One too far away to express never comes.
fn calculate_remaining(deadline: Option<Instant>, now: Instant) -> Duration {
    deadline.map_or(Duration::MAX, |deadline| {
        deadline.saturating_duration_since(now)
    })
}
```

- [x] **Step 5: See them pass**

Run: `cargo test -p avandar-tui-term --all-features`

Expected: PASS, 9 more unit tests and one more documentation test than the guard baseline.

- [x] **Step 6: Commit**

```sh
git add crates/avandar-tui-term
git commit -m "feat(term): read keys and pastes with one wait"
```

### Task 2: A paste that arrives as keys

**Files:**

- Create: `crates/avandar-tui-term/src/input/burst.rs`
- Modify: `crates/avandar-tui-term/src/input.rs`, `crates/avandar-tui-term/src/input/reader.rs`
- Test: `crates/avandar-tui-term/src/input/tests/bursts.rs`, `crates/avandar-tui-term/src/input/tests.rs`

The Windows console types a paste, a press and a release for each character. The reader looks only at what is already there, so a typed key is never held back.

- [x] **Step 1: The failing tests**

In `crates/avandar-tui-term/src/input/tests.rs`, replace:

```rust
use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
```

with:

```rust
use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseEvent, MouseEventKind,
};
```

In `crates/avandar-tui-term/src/input/tests.rs`, replace:

```rust
use crate::error::TermError;
```

with:

```rust
use crate::error::TermError;

mod bursts;
```

In `crates/avandar-tui-term/src/input/tests.rs`, replace:

```rust
    InputReader::with_source(script.clone())
```

with:

```rust
    InputReader::with_source(script.clone(), InputSettings { paste_burst: None })
}

#[test]
fn pastes_are_joined_from_keys_on_windows_only() {
    let settings = InputSettings::default();
    assert_eq!(settings.paste_burst.is_some(), cfg!(windows));
```

Create `crates/avandar-tui-term/src/input/tests/bursts.rs`:

```rust
use super::*;

fn create_joining_reader(script: &ScriptedEvents) -> InputReader<ScriptedEvents> {
    let settings = InputSettings {
        paste_burst: Some(PasteBurstSettings::default()),
    };
    InputReader::with_source(script.clone(), settings)
}

/// The press and the release of each character, as the Windows console types a
/// paste.
fn paste_as_keys(text: &str) -> Vec<Event> {
    let codes = text.chars().map(|character| match character {
        '\r' => KeyCode::Enter,
        '\t' => KeyCode::Tab,
        character => KeyCode::Char(character),
    });
    codes
        .flat_map(|code| [press(code), release(code)])
        .collect()
}

fn read_without_waiting(events: impl IntoIterator<Item = Event>) -> Vec<Event> {
    read_all(&mut create_joining_reader(&ScriptedEvents::new(events)))
}

fn create_paste(text: &str) -> Event {
    Event::Paste(text.to_owned())
}

#[test]
fn eight_characters_at_once_are_a_paste_and_seven_are_keys() {
    let events = read_without_waiting(paste_as_keys("abcdefgh"));
    assert_eq!(events, [create_paste("abcdefgh")]);

    let keys = paste_as_keys("abcdefg");
    assert_eq!(read_without_waiting(keys.clone()), keys);
}

#[test]
fn a_typed_key_is_never_delayed() {
    let script = ScriptedEvents::new([]);
    let keys = [
        (100, press(KeyCode::Char('a'))),
        (103, release(KeyCode::Char('a'))),
        (104, press(KeyCode::Enter)),
        (106, release(KeyCode::Enter)),
    ];
    for (milliseconds, key) in keys.clone() {
        script.add(milliseconds, [key]);
    }
    let mut reader = create_joining_reader(&script);
    for (milliseconds, key) in keys {
        assert_eq!(reader.next_event(LONG_WAIT).unwrap(), Some(key));
        assert_eq!(script.elapsed_ms(), u128::from(milliseconds));
    }
}

#[test]
fn a_run_of_one_held_key_is_not_a_paste() {
    let keys = vec![press(KeyCode::Char('j')); 200];
    assert_eq!(read_without_waiting(keys.clone()), keys);

    let mut mixed_keys = vec![press(KeyCode::Char('j')); 7];
    mixed_keys.push(press(KeyCode::Char('k')));
    assert_eq!(read_without_waiting(mixed_keys), [create_paste("jjjjjjjk")]);
}

#[test]
fn shift_and_alt_gr_belong_to_a_paste_and_one_modifier_alone_ends_it() {
    let alt_gr = KeyModifiers::CONTROL | KeyModifiers::ALT;
    let mut keys = press_each("abcdef");
    keys.push(press_with(KeyCode::Char('G'), KeyModifiers::SHIFT));
    keys.push(press_with(KeyCode::Char('@'), alt_gr));
    keys.push(press_with(KeyCode::Char('{'), alt_gr | KeyModifiers::SHIFT));
    for ending in [
        press_with(KeyCode::Char('c'), KeyModifiers::CONTROL),
        press_with(KeyCode::Char('x'), KeyModifiers::ALT),
        press(KeyCode::Up),
        press(KeyCode::Esc),
        create_key(KeyCode::Char('g'), KeyModifiers::NONE, KeyEventKind::Repeat),
        Event::Resize(80, 24),
        Event::Mouse(MouseEvent {
            kind: MouseEventKind::Moved,
            column: 1,
            row: 1,
            modifiers: KeyModifiers::NONE,
        }),
    ] {
        let events = read_without_waiting(keys.iter().chain([&ending]).cloned());
        assert_eq!(events, [create_paste("abcdefG@{"), ending]);
    }
}

#[test]
fn a_long_paste_may_pause_and_then_ends() {
    let script = ScriptedEvents::new(paste_as_keys("abcdefgh"));
    script.add(10, paste_as_keys("ijk"));
    script.add(20, paste_as_keys("lm"));
    script.add(31, press_each("n"));
    let mut reader = create_joining_reader(&script);

    let paste = reader.next_event(LONG_WAIT).unwrap();
    assert_eq!(paste, Some(create_paste("abcdefghijklm")));
    assert_eq!(script.elapsed_ms(), 30, "the gap after the last character");
    assert_eq!(
        reader.next_event(LONG_WAIT).unwrap(),
        Some(press(KeyCode::Char('n')))
    );
}

#[test]
fn a_character_that_is_only_released_belongs_to_a_paste() {
    let mut keys = paste_as_keys("abc");
    keys.push(release(KeyCode::Char('界')));
    keys.extend(paste_as_keys("def"));
    keys.push(release(KeyCode::Char('é')));
    assert_eq!(read_without_waiting(keys), [create_paste("abc界defé")]);
}

#[test]
fn a_release_after_its_press_adds_nothing() {
    // Shift is let go before the letter.
    let mut keys = vec![
        press_with(KeyCode::Char('A'), KeyModifiers::SHIFT),
        release(KeyCode::Char('a')),
    ];
    keys.extend(paste_as_keys("bcdefgh"));
    assert_eq!(read_without_waiting(keys), [create_paste("Abcdefgh")]);

    // The press came with an earlier call.
    let script = ScriptedEvents::new([press(KeyCode::Char('x'))]);
    script.add(5, [release(KeyCode::Char('x'))]);
    script.add(5, paste_as_keys("abcdefgh"));
    let mut reader = create_joining_reader(&script);
    assert_eq!(
        reader.next_event(LONG_WAIT).unwrap(),
        Some(press(KeyCode::Char('x')))
    );
    assert_eq!(
        reader.next_event(LONG_WAIT).unwrap(),
        Some(release(KeyCode::Char('x')))
    );
    assert_eq!(
        reader.next_event(LONG_WAIT).unwrap(),
        Some(create_paste("abcdefgh"))
    );
}

#[test]
fn line_breaks_and_tabs_of_a_paste_are_kept() {
    let line_feed = press_with(KeyCode::Char('j'), KeyModifiers::CONTROL);
    let control_enter = press_with(KeyCode::Enter, KeyModifiers::CONTROL);
    let mut keys = paste_as_keys("\tone\r\r");
    keys.extend([line_feed.clone()]);
    keys.extend(paste_as_keys("two"));
    keys.extend([line_feed]);
    keys.extend(paste_as_keys("three"));
    keys.extend([control_enter]);
    assert_eq!(
        read_without_waiting(keys),
        [create_paste("\tone\n\ntwo\nthree\n")]
    );
}

#[test]
fn a_paste_over_the_limit_arrives_in_pieces() {
    let script = ScriptedEvents::new(paste_as_keys("abcdefghijklmnopqrstuv"));
    let mut reader = create_joining_reader(&script);
    let settings = reader.settings_mut().paste_burst.as_mut().unwrap();
    settings.max_characters = 10;
    // The last piece is a paste too, however short it is.
    script.add(200, press_each("w"));
    let events: Vec<_> = std::iter::from_fn(|| reader.next_event(LONG_WAIT).unwrap()).collect();
    let mut expected_events = ["abcdefghij", "klmnopqrst", "uv"]
        .map(create_paste)
        .to_vec();
    expected_events.push(press(KeyCode::Char('w')));
    assert_eq!(events, expected_events);
}

#[test]
fn a_key_typed_after_a_paste_of_exactly_the_limit_is_a_key() {
    let script = ScriptedEvents::new(paste_as_keys("abcdefghij"));
    script.add(100, press_each("k"));
    let mut reader = create_joining_reader(&script);
    reader
        .settings_mut()
        .paste_burst
        .as_mut()
        .unwrap()
        .max_characters = 10;
    assert_eq!(
        reader.next_event(LONG_WAIT).unwrap(),
        Some(create_paste("abcdefghij"))
    );
    assert_eq!(
        reader.next_event(LONG_WAIT).unwrap(),
        Some(press(KeyCode::Char('k')))
    );
}

#[test]
fn an_app_turns_pastes_on_and_off_while_it_runs() {
    let script = ScriptedEvents::new(press_each("abcdefgh"));
    let mut reader = create_joining_reader(&script);
    reader.settings_mut().paste_burst = None;
    assert_eq!(read_all(&mut reader), press_each("abcdefgh"));

    reader.settings_mut().paste_burst = Some(PasteBurstSettings::default());
    script.add(0, press_each("abcdefgh"));
    assert_eq!(read_all(&mut reader), [create_paste("abcdefgh")]);
}

#[test]
fn discarding_empties_what_was_held_back() {
    let script = ScriptedEvents::new(press_each("abc"));
    script.add(0, [press(KeyCode::Up)]);
    let mut reader = create_joining_reader(&script);
    // `b` and `c` were read with `a`, and the arrow key ended the run.
    assert_eq!(
        reader.next_event(LONG_WAIT).unwrap(),
        Some(press(KeyCode::Char('a')))
    );
    assert_eq!(
        format!("{reader:?}"),
        "InputReader { num_held_events: 3, .. }"
    );

    let mut seen_codes = Vec::new();
    reader
        .discard_pending(|key| {
            seen_codes.push(key.code);
            false
        })
        .unwrap();
    assert_eq!(
        seen_codes,
        [KeyCode::Char('b'), KeyCode::Char('c'), KeyCode::Up]
    );
    assert_eq!(reader.next_event(Duration::ZERO).unwrap(), None);
}

#[test]
fn what_was_read_before_a_failure_is_passed_on_first() {
    let script = ScriptedEvents::new(press_each("abcdefgh"));
    script.0.borrow_mut().is_broken = true;
    let mut reader = create_joining_reader(&script);
    assert_eq!(
        reader.next_event(LONG_WAIT).unwrap(),
        Some(create_paste("abcdefgh"))
    );
    assert!(reader.next_event(LONG_WAIT).is_err());
}
```

- [x] **Step 2: See them fail**

Run: `cargo test -p avandar-tui-term --all-features`

Expected: FAIL with ``cannot find struct, variant or union type `InputSettings` in this scope`` and ``no method named `settings_mut` found``.

- [x] **Step 3: What makes keys a paste**

Create `crates/avandar-tui-term/src/input/burst.rs`:

```rust
//! Whether keys that arrived together were typed or pasted.
//!
//! The Windows console has no whole pastes: it types the text, a press and a
//! release for each character. What tells a paste from a person is that more
//! keys are already there than anyone types between two reads.

use std::collections::HashSet;

use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use super::PasteBurstSettings;

/// The keys that are down, as far as the events say.
#[derive(Default)]
pub(super) struct PressedKeys {
    codes: HashSet<KeyCode>,
}

impl PressedKeys {
    /// Notes an event that the reader passes on, joins or throws away.
    pub fn note(&mut self, event: &Event) {
        let Event::Key(key) = event else { return };
        let code = to_same_key(key.code);
        if key.kind == KeyEventKind::Release {
            self.codes.remove(&code);
        } else {
            self.codes.insert(code);
        }
    }

    fn contains(&self, code: KeyCode) -> bool {
        self.codes.contains(&to_same_key(code))
    }
}

/// One value for a key with and without Shift, which may be let go first.
fn to_same_key(code: KeyCode) -> KeyCode {
    match code {
        KeyCode::Char(character) => {
            KeyCode::Char(character.to_lowercase().next().unwrap_or(character))
        }
        code => code,
    }
}

/// What an event is to a run of keys.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Part {
    /// This character of a paste.
    Character(char),
    /// The release of a key whose press was seen. It adds nothing.
    Release,
    /// Not part of a run.
    Other,
}

/// What `event` adds to a run of keys.
pub(super) fn classify_event(event: &Event, pressed_keys: &PressedKeys) -> Part {
    let Event::Key(key) = event else {
        return Part::Other;
    };
    match key.kind {
        KeyEventKind::Press => key_to_character(key).map_or(Part::Other, Part::Character),
        KeyEventKind::Repeat => Part::Other,
        KeyEventKind::Release if pressed_keys.contains(key.code) => Part::Release,
        // The Windows console delivers a character that is not on the keyboard
        // as one release, with no press before it.
        KeyEventKind::Release => match key.code {
            KeyCode::Char(_) => key_to_character(key).map_or(Part::Release, Part::Character),
            _ => Part::Release,
        },
    }
}

/// The character a key stands for in a paste. A line break keeps the byte it
/// came from, so that `\r\n` can still be told from two of them.
fn key_to_character(key: &KeyEvent) -> Option<char> {
    let modifiers = key.modifiers - KeyModifiers::SHIFT;
    let is_plain = modifiers.is_empty();
    // AltGr arrives as Ctrl and Alt together.
    let is_alt_gr = modifiers == KeyModifiers::CONTROL | KeyModifiers::ALT;
    let is_control = modifiers == KeyModifiers::CONTROL;
    match key.code {
        KeyCode::Char(character) if is_plain || is_alt_gr => Some(character),
        // The console turns a line feed into either of these.
        KeyCode::Char('j') | KeyCode::Enter if is_control => Some('\n'),
        KeyCode::Enter if is_plain => Some('\r'),
        KeyCode::Tab if is_plain => Some('\t'),
        _ => None,
    }
}

/// Keys that arrived together.
pub(super) struct Run {
    min_characters: usize,
    max_characters: usize,
    /// Whether it goes on where a paste was cut, so that any length is one.
    is_continued: bool,
    /// The keys as they came, until it is sure that they are a paste.
    events: Vec<Event>,
    text: String,
    num_characters: usize,
    is_one_key: bool,
}

impl Run {
    pub const fn new(settings: &PasteBurstSettings, is_continued: bool) -> Self {
        Self {
            min_characters: settings.min_characters,
            max_characters: settings.max_characters,
            is_continued,
            events: Vec::new(),
            text: String::new(),
            num_characters: 0,
            is_one_key: true,
        }
    }

    /// Whether the keys so far are a paste. A key that is held down is not.
    pub const fn is_paste(&self) -> bool {
        self.is_continued || (self.num_characters >= self.min_characters && !self.is_one_key)
    }

    /// Whether the next character belongs to another run.
    pub const fn is_full(&self) -> bool {
        self.num_characters >= self.max_characters
    }

    /// Adds an event and the character it stands for, if any.
    pub fn push(&mut self, event: Event, character: Option<char>) {
        if let Some(character) = character {
            self.is_one_key &= self
                .text
                .chars()
                .next_back()
                .is_none_or(|last| last == character);
            self.text.push(character);
            self.num_characters += 1;
        }
        self.events.push(event);
        if self.is_paste() {
            self.events.clear();
        }
    }

    /// The paste, or the keys unchanged and in order.
    pub fn finish(self) -> Result<String, Vec<Event>> {
        if self.is_paste() {
            Ok(self.text)
        } else {
            Err(self.events)
        }
    }
}

/// `text` with `\n` for every line break.
pub(super) fn normalize_line_breaks(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}
```

In `crates/avandar-tui-term/src/input.rs`, replace:

```rust
//! gives keys and pastes in the order they came, and it can throw away what was
//! typed ahead.
```

with:

```rust
//! gives a paste as one event on every platform, also on Windows, where the
//! console types it key by key, and it can throw away what was typed ahead.
```

In `crates/avandar-tui-term/src/input.rs`, replace:

```rust
use std::fmt;
```

with:

```rust
use std::fmt;
use std::time::Duration;
```

In `crates/avandar-tui-term/src/input.rs`, replace:

```rust

mod reader;
```

with:

```rust

mod burst;
mod reader;
```

In `crates/avandar-tui-term/src/input.rs`, replace:

```rust
pub use source::{CrosstermEvents, EventSource};
```

with:

```rust
pub use source::{CrosstermEvents, EventSource};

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

impl Default for PasteBurstSettings {
    fn default() -> Self {
        Self {
            min_characters: 8,
            max_gap: Duration::from_millis(10),
            max_characters: 1_000_000,
        }
    }
}

/// How an [`InputReader`] reads.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct InputSettings {
    /// `Some` on Windows and `None` elsewhere. Set it to `None` in an app that
    /// wants no pastes.
    pub paste_burst: Option<PasteBurstSettings>,
}

impl Default for InputSettings {
    fn default() -> Self {
        Self {
            paste_burst: cfg!(windows).then(PasteBurstSettings::default),
        }
    }
}
```

- [x] **Step 4: Two queues in the reader**

Keys that turned out to be no paste come back first. An event that was read and not looked at yet comes after them, for example the one that ended a run.

Replace all of `crates/avandar-tui-term/src/input/reader.rs` with:

```rust
//! The reader an app's loop calls.

use std::collections::VecDeque;
use std::time::{Duration, Instant};
use std::{fmt, mem};

use crossterm::event::{Event, KeyEvent, KeyEventKind};

use super::burst::{Part, PressedKeys, Run, classify_event, normalize_line_breaks};
use super::{CrosstermEvents, EventSource, InputSettings, KeyOrPaste, PasteBurstSettings};
use crate::error::TermError;

/// Reads the terminal's events and joins pastes. `Debug` says how many events
/// are held, and not which.
pub struct InputReader<S = CrosstermEvents> {
    source: S,
    settings: InputSettings,
    /// Keys that turned out to be no paste. They come back first.
    returned: VecDeque<Event>,
    /// Events that were read and not looked at yet.
    unread: VecDeque<Event>,
    pressed_keys: PressedKeys,
    /// The last paste was cut, and more of it is waiting.
    is_paste_cut: bool,
}

impl InputReader {
    /// A reader of crossterm's events with the platform's own settings.
    #[must_use]
    pub fn new() -> Self {
        Self::with_source(CrosstermEvents, InputSettings::default())
    }
}

impl Default for InputReader {
    fn default() -> Self {
        Self::new()
    }
}

impl<S: EventSource> InputReader<S> {
    /// A reader of the events of `source`.
    pub fn with_source(source: S, settings: InputSettings) -> Self {
        Self {
            source,
            settings,
            returned: VecDeque::new(),
            unread: VecDeque::new(),
            pressed_keys: PressedKeys::default(),
            is_paste_cut: false,
        }
    }

    /// The settings, to change them while running. An app that turns pastes on
    /// later sets `paste_burst` here and calls
    /// [`TerminalGuard::set_paste_enabled`](crate::guard::TerminalGuard::set_paste_enabled).
    pub const fn settings_mut(&mut self) -> &mut InputSettings {
        &mut self.settings
    }

    /// The next event within `wait`, or `None`. Events held back earlier come
    /// first, in order. A burst arrives as one `Event::Paste`.
    ///
    /// # Errors
    ///
    /// [`TermError::Read`] when the terminal cannot be read.
    pub fn next_event(&mut self, wait: Duration) -> Result<Option<Event>, TermError> {
        if let Some(event) = self.returned.pop_front() {
            return Ok(Some(event));
        }
        let Some(event) = self.read_within(wait)? else {
            return Ok(None);
        };
        Ok(self.join_paste(event))
    }

    /// The next key or paste within `wait`. `None` for the end of the wait and
    /// at once for a resize or any other event: draw, and call again.
    ///
    /// # Errors
    ///
    /// [`TermError::Read`] when the terminal cannot be read.
    pub fn next_input(&mut self, wait: Duration) -> Result<Option<KeyOrPaste>, TermError> {
        let deadline = self.source.now().checked_add(wait);
        loop {
            let remaining = calculate_remaining(deadline, self.source.now());
            match self.next_event(remaining)? {
                Some(Event::Key(key)) if key.kind == KeyEventKind::Release => {}
                Some(Event::Key(key)) => return Ok(Some(KeyOrPaste::Key(key))),
                Some(Event::Paste(text)) => return Ok(Some(KeyOrPaste::Paste(text))),
                _ => return Ok(None),
            }
        }
    }

    /// Throws away everything typed so far, without waiting for more, and says
    /// whether any key in it asked to quit. `is_force_quit` sees every press
    /// thrown away.
    ///
    /// # Errors
    ///
    /// [`TermError::Read`] when the terminal cannot be read.
    pub fn discard_pending(
        &mut self,
        mut is_force_quit: impl FnMut(&KeyEvent) -> bool,
    ) -> Result<bool, TermError> {
        while self.poll(Duration::ZERO)? {
            self.receive()?;
        }
        let mut discarded = mem::take(&mut self.returned);
        discarded.append(&mut self.unread);
        self.is_paste_cut = false;
        let mut has_force_quit = false;
        for event in discarded {
            self.pressed_keys.note(&event);
            if let Event::Key(key) = event
                && key.kind != KeyEventKind::Release
            {
                has_force_quit |= is_force_quit(&key);
            }
        }
        Ok(has_force_quit)
    }

    /// Turns `event` and the keys that are already there into a paste, if they
    /// are one. The other events are kept for the next calls.
    fn join_paste(&mut self, event: Event) -> Option<Event> {
        let is_continued = mem::take(&mut self.is_paste_cut);
        if let Event::Paste(text) = event {
            return Some(Event::Paste(normalize_line_breaks(&text)));
        }
        let part = classify_event(&event, &self.pressed_keys);
        self.pressed_keys.note(&event);
        let (Some(settings), Part::Character(character)) =
            (self.settings.paste_burst.clone(), part)
        else {
            return Some(event);
        };
        let mut run = Run::new(&settings, is_continued);
        run.push(event, Some(character));
        self.extend_run(&mut run, &settings);
        match run.finish() {
            Ok(text) => Some(Event::Paste(normalize_line_breaks(&text))),
            Err(events) => {
                self.returned.extend(events);
                self.returned.pop_front()
            }
        }
    }

    /// Adds every event that belongs to `run`, and only waits for more once it
    /// is a paste.
    fn extend_run(&mut self, run: &mut Run, settings: &PasteBurstSettings) {
        loop {
            let wait = if run.is_paste() {
                settings.max_gap
            } else {
                Duration::ZERO
            };
            // What was read is passed on before a failure: a terminal that
            // cannot be read says so again on the next call.
            let Ok(Some(event)) = self.read_within(wait) else {
                return;
            };
            let character = match classify_event(&event, &self.pressed_keys) {
                Part::Character(character) if !run.is_full() => Some(character),
                Part::Release => None,
                part => {
                    self.is_paste_cut = run.is_paste() && part != Part::Other;
                    self.unread.push_front(event);
                    return;
                }
            };
            self.pressed_keys.note(&event);
            run.push(event, character);
        }
    }

    /// The next event within `wait`, those read earlier first.
    fn read_within(&mut self, wait: Duration) -> Result<Option<Event>, TermError> {
        if self.unread.is_empty() && self.poll(wait)? {
            self.receive()?;
        }
        Ok(self.unread.pop_front())
    }

    fn poll(&mut self, wait: Duration) -> Result<bool, TermError> {
        self.source
            .poll(wait)
            .map_err(|source| TermError::Read { source })
    }

    /// Reads the event that `poll` promised.
    fn receive(&mut self) -> Result<(), TermError> {
        let event = self
            .source
            .read()
            .map_err(|source| TermError::Read { source })?;
        self.unread.push_back(event);
        Ok(())
    }
}

impl<S> fmt::Debug for InputReader<S> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("InputReader")
            .field(
                "num_held_events",
                &(self.returned.len() + self.unread.len()),
            )
            .finish_non_exhaustive()
    }
}

/// What is left until `deadline`. One too far away to express never comes.
fn calculate_remaining(deadline: Option<Instant>, now: Instant) -> Duration {
    deadline.map_or(Duration::MAX, |deadline| {
        deadline.saturating_duration_since(now)
    })
}
```

- [x] **Step 5: See them pass**

Run: `cargo test -p avandar-tui-term --all-features`

Expected: PASS, 14 more unit tests than Task 1 and all documentation tests.

- [x] **Step 6: Commit**

```sh
git add crates/avandar-tui-term
git commit -m "feat(term): join a paste that arrives as keys"
```

### Task 3: Pastes and typed keys in the laboratory, and the first pending proof

**Files:**

- Create: `crates/avandar-tui-term/examples/term_lab/args/input.rs`, `rig/xterm/src/labs/term_lab/run_parts.mjs`, `rig/xterm/src/labs/term_lab/records.mjs`, `rig/xterm/src/labs/term_lab/input_runs.mjs`, `rig/xterm/src/labs/term_lab/input_checks.mjs`
- Modify: `rig/xterm/src/labs/term_lab.mjs`, `rig/xterm/src/labs/term_lab/runs.mjs`, `rig/xterm/src/labs/term_lab/checks.mjs`, `rig/xterm/src/labs/term_lab/xterm_driver.mjs`, and in `crates/avandar-tui-term/examples/term_lab/`: `args.rs`, `interface.rs`, `terminal_state.rs`, `terminal_state/unix.rs`, `terminal_state/windows.rs`
- Test: `rig/xterm/test/unit/term_lab/{input_checks,evidence,looks}.test.mjs`, `rig/xterm/test/fixtures/term_lab_evidence.mjs`

- [x] **Step 1: Tests that spoil the evidence of each new scenario**

Use the existing `drive`, `createFrame` and `createStuckScreen` in
`rig/xterm/test/unit/term_lab/looks.test.mjs`. Keep the panic fixtures
and `findKind` in `../../fixtures/term_lab_evidence.mjs`. Append this test.

```js
test('drain requires the frame after i', async () => {
  const answers = {
    d: [createPressRecord("Char('d')"), { kind: 'drain_waiting' }],
    fgh: [{ kind: 'drained', codes: ["Char('f')", "Char('g')", "Char('h')"], has_force_quit: false }],
    i: [createPressRecord("Char('i')"), createFrame(2, "Char('i')")],
    q: [createPressRecord("Char('q')")],
  };
  await assert.rejects(drive('drain', { answers, screen: createStuckScreen(1) }), createNotSeenPattern('drained'));
  const { run, evidence } = await drive('drain', { answers, screen: getLastRows });
  assert.deepEqual(run.steps.find((step) => step.value === 'drained').drawn_for, { last_event: "Char('i')" });
  evidence.looks.drained.rows = START_FRAME.rows;
  assert.throws(() => checkRun('drain', run, evidence), /whole in 'drained'/);
});
```

For the positive data in `input_checks.test.mjs`, extend the fixture
`createEvidence` just before its return. Supply a matching frame and
look only for input records given to the fixture. Leave the live
`drive` sessions (no input records yet) and the guard cases unchanged.

```js
const step = run.steps.find(({ value }) => value === 'drained' || value === 'copied');
const inputLooks = {};
if (step && records.some(({ kind }) => kind === 'drained' || kind === 'clipboard')) {
  const code = step.drawn_for.last_event;
  const rows = ['00 term_lab frame 2', `01  last event: ${code} é界`];
  const keyIndex = records.findIndex((entry) => entry.event?.code === code && entry.event.key_kind === 'Press');
  records = [...records];
  if (keyIndex < 0) records.unshift({ kind: 'event', event: { kind: 'Key', key_kind: 'Press', code } });
  const quit = records.findIndex((entry) => entry.event?.code === "Char('q')");
  records.splice(quit < 0 ? records.length : quit, 0, { kind: 'frame', number: 2, is_repaint: false, rows });
  inputLooks[step.value] = { rows, terminalState: HELD_STATE, paneFlags: null };
}
```

Spread `...inputLooks` into the returned `looks` beside `entered` and
`after`. Retain every measured field and all guard records.

Create `rig/xterm/test/unit/term_lab/input_checks.test.mjs`:

```js
import assert from 'node:assert/strict';
import test from 'node:test';

import { checkRun } from '../../../src/labs/term_lab/checks.mjs';
import { listRuns } from '../../../src/labs/term_lab/runs.mjs';
import { createEvidence, DIRECT_CONFIGURATION } from '../../fixtures/term_lab_evidence.mjs';

const pressed = (...codes) => codes.map(
  (code) => ({ kind: 'event', event: { kind: 'Key', code, key_kind: 'Press', is_shift: false } }));
const character = (value) => `Char('${value}')`;
const pasted = (text) => ({ kind: 'event', event: { kind: 'Paste', text } });

/** Checks a run over what the lab logged between readiness and the end. */
function check(scenarioName, records, { runName = scenarioName, ...overrides } = {}) {
  const configuration = { ...DIRECT_CONFIGURATION, ...overrides.configuration };
  const run = listRuns(scenarioName, configuration).find(({ name }) => name === runName);
  checkRun(scenarioName, run, { ...createEvidence(run, records), configuration });
}

test('a paste is one event with its whole text, and nothing of it is a key', () => {
  const text = 'a crab 🦀 and its text';
  const keys = pressed('F(2)', character('q'));
  const options = { runName: 'paste-emoji' };
  check('paste', [pasted(text), ...keys], options);
  assert.throws(() => check('paste', [pasted('a crab'), pasted(' 🦀 and its text'), ...keys], options), /one event for each/);
  assert.throws(() => check('paste', [pasted(text), ...pressed(character('t')), ...keys], options), /keys that arrived/);
  assert.throws(() => check('paste', [pasted('a crab  and its text'), ...keys], options), /and got/);
});

test('keys thrown away reach nothing, and Ctrl+Q among them quits', () => {
  const drained = (codes, hasForceQuit) => ({ kind: 'drained', codes: codes.map(character), has_force_quit: hasForceQuit });
  const before = pressed(character('d'));
  const after = pressed(character('i'), character('q'));
  check('drain', [...before, drained(['f', 'g', 'h'], false), ...after]);
  assert.throws(
    () => check('drain', [...before, drained(['f', 'g'], false), ...pressed(character('h')), ...after]), /keys thrown away/);
  const options = { runName: 'drain-force-quit' };
  check('drain', [...before, drained(['f', 'q', 'g'], true)], options);
  assert.throws(() => check('drain', [...before, drained(['f', 'q', 'g'], false)], options), /Ctrl\+Q among them/);
});
```

In `rig/xterm/test/unit/term_lab/evidence.test.mjs`, replace:

```js
import { listRuns, SCENARIO_SUMMARIES, TEXTS } from '../../../src/labs/term_lab/runs.mjs';
```

with:

```js
import { listRuns, listScenarios, SCENARIO_SUMMARIES, TEXTS } from '../../../src/labs/term_lab/runs.mjs';
```

In `rig/xterm/test/unit/term_lab/evidence.test.mjs`, replace:

```js
    const runs = Object.keys(SCENARIO_SUMMARIES).flatMap((name) => listRuns(name, configuration));
```

with:

```js
    const runs = listScenarios(configuration.terminal).flatMap(({ name }) => listRuns(name, configuration));
```

In `rig/xterm/test/unit/term_lab/evidence.test.mjs`, replace:

```js
    assert.ok(runs.every((run) => run.args[0] === '--supervise'));
  });
});
```

with:

```js
    assert.ok(runs.every((run) => run.args[0] === '--supervise'));
  });
});

test('a terminal gets the scenarios that it can take part in', () => {
  const listNames = (terminal) => listScenarios(terminal).map(({ name }) => name);
  assert.deepEqual(listNames('xterm'), Object.keys(SCENARIO_SUMMARIES));
  const missingInOrca = listNames('xterm').filter((name) => !listNames('orca').includes(name));
  assert.deepEqual(missingInOrca, ['paste']);
});
```

- [x] **Step 2: See them fail**

Run: `node --test "rig/xterm/test/unit/term_lab/*.test.mjs"`

Expected: FAIL, missing scenarios and exports, including ``TypeError: RUN_LISTS[scenarioName] is not a function``, and `evidence.test.mjs` with ``does not provide an export named 'listScenarios'``.

- [x] **Step 3: What the old and the new scenarios share**

Move the landed definitions of `TEXTS`, `FULL_MODES`, `createPressStep`,
`PRESSED`, `createLookStep` and `createRun` from
`rig/xterm/src/labs/term_lab/runs.mjs` into `run_parts.mjs` beside it.
Export each. Preserve `isReadyExpected`, the conditional first look,
`drawn_for`, repaint and paste-switch selection and the exit steps.
Import them in `runs.mjs` and keep its existing exports.

```js
import { createLookStep, createPressStep, createRun, FULL_MODES, PRESSED, TEXTS } from './run_parts.mjs';
export { TEXTS };
```

Create `rig/xterm/src/labs/term_lab/records.mjs`:

```js
/** Ways to pick records out of the lab's log. */

export const getRecordsOfKind = (records, kind) => records.filter((record) => record.kind === kind);

/** The events of one kind, as crossterm or the reader gave them. */
export const listEvents = (records, kind) => getRecordsOfKind(records, 'event')
  .map((record) => record.event).filter((event) => event.kind === kind);

/** Everything one of the lab's writers wrote, or all of them. */
export const joinOutput = (records, writer) => getRecordsOfKind(records, 'output')
  .filter((record) => writer === undefined || record.writer === writer).map((record) => record.text).join('');
```

- [x] **Step 4: The runs, and where each scenario can take part**

Create `rig/xterm/src/labs/term_lab/input_runs.mjs`:

```js
/** The runs that read: pastes and typed keys. */

import { createLookStep, createPressStep, createRun, FULL_MODES, PRESSED } from './run_parts.mjs';

export const INPUT_SCENARIO_SUMMARIES = Object.freeze({
  paste: 'A paste arrives as one event, and typed keys stay keys',
  drain: 'Keys typed ahead are thrown away, and Ctrl+Q among them quits',
});

const LONG_TEXT = Array.from(
  { length: 120 }, (_, index) => `${String(index).padStart(3, '0')} é 界 a line of a long paste`).join('\n');

/** Keys that mean nothing to the lab: one fewer than the shortest paste. */
const TYPED_KEYS = 'fghijkl';

const FENCE = createPressStep('F2', { kind: 'fence' });
const paste = (text) => ({
  action: 'paste', value: text, until: { kind: 'event', event: { kind: 'Paste' } },
});
const type = (keys, until = null) => ({ action: 'type', value: keys, until });

function listPasteRuns({ platform }) {
  // The Windows console takes seven characters at once, as a short paste does.
  const typeKeys = platform === 'windows' ? { ...type(TYPED_KEYS), action: 'paste' } : type(TYPED_KEYS);
  return [
    createRun('paste', {
      steps: [
        paste('one line'), paste('first line\nsecond line\n\nfourth line'), paste('é ñ 界 你好 ─ ü'),
        typeKeys, FENCE, createPressStep('q'),
      ],
    }),
    createRun('paste-emoji', { steps: [paste('a crab 🦀 and its text'), FENCE, createPressStep('q')] }),
    // Where a paste arrives as keys, a busy machine may pause for longer than an app would wait.
    createRun('paste-long', { args: ['--paste-gap', '2000'], steps: [paste(LONG_TEXT), FENCE, createPressStep('q')] }),
    // The same everywhere: with whole pastes off, every terminal types a paste.
    createRun('paste-as-keys', {
      args: ['--without', 'paste', '--paste-gap', '2000'],
      modes: { ...FULL_MODES, paste: false },
      steps: [paste(LONG_TEXT), FENCE, createPressStep('q')],
    }),
  ];
}

function listDrainRuns() {
  const args = ['--drain-after', '3'];
  const waitForKeys = createPressStep('d', { kind: 'drain_waiting' });
  const drained = { kind: 'drained' };
  return [
    createRun('drain', {
      args, steps: [waitForKeys, type('fgh', drained), createPressStep('i', PRESSED), createLookStep('drained', { last_event: "Char('i')" }), createPressStep('q')],
    }),
    // The lab ends by itself, and the key after Ctrl+Q does not reach the shell.
    createRun('drain-force-quit', {
      args, steps: [waitForKeys, createPressStep('f'), createPressStep('Control+q'), createPressStep('g', drained)],
    }),
  ];
}

export const INPUT_RUN_LISTS = Object.freeze({
  paste: listPasteRuns,
  drain: listDrainRuns,
});
```

In `runs.mjs` import `INPUT_RUN_LISTS` and `INPUT_SCENARIO_SUMMARIES`
from `./input_runs.mjs`. Spread the summaries into `SCENARIO_SUMMARIES`.
Keep all existing restrictions when adding the lists below.

```js
const EVERYWHERE = Object.freeze({
  terminals: ['xterm', 'orca', 'iterm2'], tmux: ['none', 'stock', 'full'], platforms: ['linux', 'macos', 'windows'],
});
const LIMITS = Object.freeze({
  // Orca's command line cannot paste.
  paste: { terminals: ['xterm', 'iterm2'] },
});

/** The scenarios of one kind of terminal, each with where it applies. */
export function listScenarios(terminal) {
  return Object.entries(SCENARIO_SUMMARIES)
    .map(([name, summary]) => ({ name, summary, ...EVERYWHERE, ...LIMITS[name] }))
    .filter(({ terminals }) => terminals.includes(terminal));
}
```

In `rig/xterm/src/labs/term_lab/runs.mjs`, replace:

```js
      createPressStep('q'),
    ],
  })],
});

```

with:

```js
      createPressStep('q'),
    ],
  })],
  ...INPUT_RUN_LISTS,
});

```

- [x] **Step 5: What must hold**

Create `rig/xterm/src/labs/term_lab/input_checks.mjs`:

```js
/** What the runs that read assert over their evidence. */

import assert from 'node:assert/strict';

import { listEvents, getRecordsOfKind } from './records.mjs';

const KEY_CODES = Object.freeze({ F2: 'F(2)', 'Control+q': "Char('q')" });
const keyToCode = (key) => KEY_CODES[key] ?? `Char('${key}')`;

/** The codes of the keys a run presses and types, in order. */
function listSentCodes({ steps }) {
  return steps.flatMap(({ action, value, until }) => {
    if (action === 'press') return [keyToCode(value)];
    // A paste that is too short to be one arrives as keys.
    return action === 'type' || (action === 'paste' && !until) ? [...value].map(keyToCode) : [];
  });
}

/** Every key arrived in order, and nothing that nobody typed. */
function checkKeys(records, expectedCodes) {
  const pressed = listEvents(records, 'Key').filter((event) => event.key_kind === 'Press');
  assert.deepEqual(pressed.map((event) => event.code), expectedCodes, 'keys that arrived');
}

function checkPaste(run, { records, configuration }) {
  const pasted = run.steps.filter(({ action, until }) => action === 'paste' && until).map((step) => step.value);
  const received = listEvents(records, 'Paste').map((event) => event.text);
  assert.equal(received.length, pasted.length, 'one event for each paste');
  received.forEach((text, index) => {
    // The Windows console sends such a character in halves, which crossterm does not always join.
    const allowed = configuration.platform === 'windows'
      ? [pasted[index], pasted[index].replaceAll(/[\u{10000}-\u{10ffff}]/gu, '')] : [pasted[index]];
    assert.ok(allowed.includes(text), `pasted ${JSON.stringify(pasted[index])} and got ${JSON.stringify(text)}`);
  });
  checkKeys(records, listSentCodes(run));
}

function checkDrain(run, { records }) {
  const isQuitting = run.name === 'drain-force-quit';
  const [drained] = getRecordsOfKind(records, 'drained');
  assert.deepEqual(drained.codes, (isQuitting ? ['f', 'q', 'g'] : ['f', 'g', 'h']).map(keyToCode), 'keys thrown away');
  assert.equal(drained.has_force_quit, isQuitting, 'Ctrl+Q among them');
  checkKeys(records, (isQuitting ? ['d'] : ['d', 'i', 'q']).map(keyToCode));
}

export const INPUT_CHECKS = Object.freeze({
  paste: checkPaste,
  drain: checkDrain,
});
```

In `rig/xterm/src/labs/term_lab/checks.mjs`, keep all landed imports,
including `isFrameShown`, `checkStateAnswers` and `NOTHING_HELD`. Replace
the three local helpers with imports.

In `rig/xterm/src/labs/term_lab/checks.mjs`, replace:

```js
const getRecordsOfKind = (records, kind) => records.filter((record) => record.kind === kind);
const listEvents = (records, kind) => getRecordsOfKind(records, 'event')
  .map((record) => record.event).filter((event) => event.kind === kind);
const joinOutput = (records, writer) => getRecordsOfKind(records, 'output')
  .filter((record) => writer === undefined || record.writer === writer).map((record) => record.text).join('');
```

with:

```js
import { INPUT_CHECKS } from './input_checks.mjs';
import { joinOutput, listEvents, getRecordsOfKind } from './records.mjs';
```

In `rig/xterm/src/labs/term_lab/checks.mjs`, replace:

```js
  'keyboard-flags': checkKeyboardFlags,
```

with:

```js
  'keyboard-flags': checkKeyboardFlags,
  ...INPUT_CHECKS,
```

In `rig/xterm/src/labs/term_lab/checks.mjs`, replace:

```js
    checkFrameSeen(evidence, run, 'entered');
```

with:

```js
    checkFrameSeen(evidence, run, 'entered');
    for (const step of run.steps) {
      if (step.action === 'look' && ['drained', 'copied'].includes(step.value)) {
        checkFrameSeen(evidence, run, step.value);
      }
    }
```

This also covers the copies in Task 11. A resize or key release can
supply a later frame only after the required key's frame was logged.
The force-quit run has no `drained` step.

- [x] **Step 6: See them pass**

Run: `node --test "rig/xterm/test/unit/term_lab/*.test.mjs"`

Expected: PASS, including paste, drain and the frozen-frame check.

- [x] **Step 7: Let the browser type, and see the laboratory fail**

In `rig/xterm/src/labs/term_lab.mjs`, replace:

```js
import { SCENARIO_SUMMARIES } from './term_lab/runs.mjs';
import { createXtermDriver } from './term_lab/xterm_driver.mjs';

function createScenario(scenarioName) {
  return {
    summary: SCENARIO_SUMMARIES[scenarioName],
    isInAll: true,
    tmux: ['none', 'stock', 'full'],
    platforms: ['linux', 'macos', 'windows'],
    run: (runtime) => runTermScenario(createXtermDriver(runtime), scenarioName),
```

with:

```js
import { listScenarios } from './term_lab/runs.mjs';
import { createXtermDriver } from './term_lab/xterm_driver.mjs';

function createScenario({ name, summary, tmux, platforms }) {
  return {
    summary,
    isInAll: true,
    tmux,
    platforms,
    run: (runtime) => runTermScenario(createXtermDriver(runtime), name),
```

In `rig/xterm/src/labs/term_lab.mjs`, replace:

```js
    Object.keys(SCENARIO_SUMMARIES).map((scenarioName) => [scenarioName, createScenario(scenarioName)]),
```

with:

```js
    listScenarios('xterm').map((scenario) => [scenario.name, createScenario(scenario)]),
```

In `rig/xterm/src/labs/term_lab/xterm_driver.mjs`, replace:

```js
    press: ({ value }) => page.keyboard.press(value),
```

with:

```js
    press: ({ value }) => page.keyboard.press(value),
    type: ({ value }) => page.keyboard.type(value),
```

Run: `just xterm term_lab paste`

Expected: FAIL with ``pasted "first line\nsecond line\n\nfourth line" and got "first line\rsecond line\r\rfourth line"``: the laboratory still reads crossterm's events itself.

- [x] **Step 8: The reader in the laboratory's loop**

`d` waits until the keys it is to throw away were typed, as a busy app would find them. So no run depends on how fast the harness types.

In `crates/avandar-tui-term/examples/term_lab/args.rs`, replace:

```rust
//! The laboratory's command line.
```

with:

```rust
//! The laboratory's command line.

mod input;
```

In `crates/avandar-tui-term/examples/term_lab/args.rs`, replace:

```rust
use super::steps::{list_step_names, parse_step};
```

with:

```rust
use super::steps::{list_step_names, parse_step};
pub use input::InputOptions;
```

In `crates/avandar-tui-term/examples/term_lab/args.rs`, replace:

```rust

Steps: raw-mode, alternate-screen, hidden-cursor, paste, focus, keyboard-flags,
```

with:

```rust

Input options:
  --paste-gap <ms>            Join keys that arrive together into a paste, which
                              may pause this long (default: only on Windows, 10)
  --drain-after <number>      How many keys have to be typed before d goes on
                              (default: 0)

Steps: raw-mode, alternate-screen, hidden-cursor, paste, focus, keyboard-flags,
```

In `crates/avandar-tui-term/examples/term_lab/args.rs`, replace:

```rust
  F2  Write a fence to the log
```

with:

```rust
  F2  Write a fence to the log
  d   Discard what was typed ahead. Ctrl+Q in it quits
```

In `crates/avandar-tui-term/examples/term_lab/args.rs`, replace:

```rust
    pub should_redirect_stdout: bool,
```

with:

```rust
    pub should_redirect_stdout: bool,
    pub input: InputOptions,
```

In `crates/avandar-tui-term/examples/term_lab/args.rs`, replace:

```rust
            should_redirect_stdout: false,
```

with:

```rust
            should_redirect_stdout: false,
            input: InputOptions::default(),
```

In `crates/avandar-tui-term/examples/term_lab/args.rs`, replace:

```rust
    flags.contains(&flag)
```

with:

```rust
    flags.contains(&flag) || InputOptions::takes_value(flag)
```

In `crates/avandar-tui-term/examples/term_lab/args.rs`, replace:

```rust
        }
        _ => return Err(format!("unknown argument '{flag}', see --help")),
```

with:

```rust
        }
        _ if options.input.apply_flag(flag, value)? => {}
        _ => return Err(format!("unknown argument '{flag}', see --help")),
```

Create `crates/avandar-tui-term/examples/term_lab/args/input.rs`:

```rust
//! The options that change how the laboratory reads.

use std::time::Duration;

use avandar_tui_term::input::InputSettings;

/// How the laboratory reads.
#[derive(Debug, Clone, Default)]
pub struct InputOptions {
    paste_gap: Option<Duration>,
    /// How many typed keys have to wait before `d` throws them away.
    pub drain_after: u64,
}

impl InputOptions {
    /// Whether `flag` is one of these and has a value.
    pub fn takes_value(flag: &str) -> bool {
        ["--paste-gap", "--drain-after"].contains(&flag)
    }

    /// Applies `flag`, or says that it is none of these.
    pub fn apply_flag(&mut self, flag: &str, value: &str) -> Result<bool, String> {
        match flag {
            "--paste-gap" => self.paste_gap = Some(read_milliseconds(value)?),
            "--drain-after" => self.drain_after = read_number(value)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    pub fn create_input_settings(&self) -> InputSettings {
        let mut settings = InputSettings::default();
        if let Some(gap) = self.paste_gap {
            settings.paste_burst.get_or_insert_default().max_gap = gap;
        }
        settings
    }
}

fn read_number(value: &str) -> Result<u64, String> {
    value
        .parse()
        .map_err(|_| format!("'{value}' is not a whole number"))
}

fn read_milliseconds(value: &str) -> Result<Duration, String> {
    read_number(value).map(Duration::from_millis)
}
```

In `crates/avandar-tui-term/examples/term_lab/interface.rs` merge the new
imports into the landed groups. Keep the existing guard, frame and panic
imports. Add `std::time::{Duration, Instant}`,
`avandar_tui_term::input::{CrosstermEvents, InputReader}` and
`crossterm::event::{KeyEvent, KeyModifiers}` where absent.

In `crates/avandar-tui-term/examples/term_lab/interface.rs`, replace:

```rust
use super::terminal_state::record_terminal_state;
```

with:

```rust
use super::terminal_state::{count_typed_keys, record_terminal_state};
```

In `crates/avandar-tui-term/examples/term_lab/interface.rs`, replace:

```rust
const BACKGROUND_PANIC: &str = "the worker was told to panic";
```

with:

```rust
const BACKGROUND_PANIC: &str = "the worker was told to panic";
/// How long the interface waits for an event before it looks around.
const TICK: Duration = Duration::from_millis(250);
/// How long `d` waits for the keys it is to throw away.
const LONGEST_DRAIN_WAIT: Duration = Duration::from_secs(20);
```

In `crates/avandar-tui-term/examples/term_lab/interface.rs`, replace:

```rust
pub struct Interface<'a> {
```

with:

```rust
pub struct Interface<'a> {
    options: &'a LabOptions,
    reader: InputReader,
```

In `crates/avandar-tui-term/examples/term_lab/interface.rs`, replace:

```rust
    let mut interface = Interface {
```

with:

```rust
    let mut interface = Interface {
        options,
        reader: InputReader::with_source(CrosstermEvents, options.input.create_input_settings()),
```

In `crates/avandar-tui-term/examples/term_lab/interface.rs`, replace:

```rust
    while interface.handle_event(&crossterm::event::read()?)? {}
```

with:

```rust
    while interface.handle_next_event()? {}
```

In `crates/avandar-tui-term/examples/term_lab/interface.rs`, replace:

```rust
impl Interface<'_> {
```

with:

```rust
impl Interface<'_> {
    /// Waits a while for one event, and says whether to go on.
    fn handle_next_event(&mut self) -> LabResult<bool> {
        let event = self.reader.next_event(TICK)?;
        event.map_or(Ok(true), |event| self.handle_event(&event))
    }

```

In `crates/avandar-tui-term/examples/term_lab/interface.rs`, replace:

```rust
                KeyCode::F(2) => self.write_fence()?,
```

with:

```rust
                KeyCode::F(2) => self.write_fence()?,
                KeyCode::Char('d') if self.discard_typed_keys()? => return Ok(false),
```

In `crates/avandar-tui-term/examples/term_lab/interface.rs`, replace:

```rust
        self.draw(true)
```

with:

```rust
        self.draw(true)
    }

    /// Waits until the keys to throw away were typed, as a busy app would, and
    /// says whether Ctrl+Q was among them.
    fn discard_typed_keys(&mut self) -> LabResult<bool> {
        self.log.record(json!({"kind": "drain_waiting"}))?;
        let deadline = Instant::now() + LONGEST_DRAIN_WAIT;
        while count_typed_keys()? < self.options.input.drain_after {
            if Instant::now() > deadline {
                return Err("the keys to throw away were not typed".into());
            }
            thread::sleep(Duration::from_millis(5));
        }
        let mut discarded_codes = Vec::new();
        let is_force_quit = |key: &KeyEvent| {
            discarded_codes.push(format!("{:?}", key.code));
            key.code == KeyCode::Char('q') && key.modifiers == KeyModifiers::CONTROL
        };
        let has_force_quit = self.reader.discard_pending(is_force_quit)?;
        self.log.record(json!({
            "kind": "drained",
            "codes": discarded_codes,
            "has_force_quit": has_force_quit,
        }))?;
        Ok(has_force_quit)
```

In `crates/avandar-tui-term/examples/term_lab/terminal_state.rs`, replace:

```rust

/// Asks the terminal for every mode the guard sets, and logs the answers. Only
```

with:

```rust

/// How many keys were typed and not read yet.
pub fn count_typed_keys() -> io::Result<u64> {
    platform::count_typed_keys()
}

/// Asks the terminal for every mode the guard sets, and logs the answers. Only
```

In `crates/avandar-tui-term/examples/term_lab/terminal_state/unix.rs`, replace:

```rust
            settings.input_modes, settings.output_modes, settings.control_modes, local_modes
        ),
    })
}

```

with:

```rust
            settings.input_modes, settings.output_modes, settings.control_modes, local_modes
        ),
    })
}

/// Counts bytes, so it is right for keys of one byte.
pub fn count_typed_keys() -> io::Result<u64> {
    Ok(rustix::io::ioctl_fionread(open_terminal()?)?)
}

```

In `crates/avandar-tui-term/examples/term_lab/terminal_state/windows.rs`, replace:

```rust
use crossterm_winapi::{ConsoleMode, Handle};
```

with:

```rust
use crossterm_winapi::{Console, ConsoleMode, Handle};
```

In `crates/avandar-tui-term/examples/term_lab/terminal_state/windows.rs`, replace:

```rust

#[expect(
```

with:

```rust

/// The console has a press and a release for each key.
pub fn count_typed_keys() -> io::Result<u64> {
    let console = Console::from(Handle::current_in_handle()?);
    Ok(u64::from(console.number_of_console_input_events()? / 2))
}

#[expect(
```

- [x] **Step 9: See both scenarios pass, without tmux and in it**

```sh
for scenario in paste drain; do
  just xterm term_lab "$scenario"
  just xterm-tmux stock term_lab "$scenario"
  just xterm-tmux full term_lab "$scenario"
done
```

Expected: PASS, six times: 4 runs of `paste` and 2 of `drain` each.

Run: `cargo clippy -p avandar-tui-term --all-targets --all-features --target x86_64-pc-windows-msvc -- -D warnings`

Expected: PASS.

- [x] **Step 10: Commit**

```sh
git add crates/avandar-tui-term rig/xterm
git commit -m "test(term): prove pastes and discarded keys in a real terminal"
```

- [x] **Step 11: Prove the pastes of Windows on CI**

```sh
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: every job succeeds. CI runs every lab in every configuration of its runners, so nothing has to be added to the workflow.

| Pending proof | It holds when | If it does not |
| --- | --- | --- |
| Long pastes, pastes with many lines and pastes with text outside ASCII arrive on Windows as one paste, whole | `paste` passes in the Windows job. Its runs paste one line, four lines, `é ñ 界 你好 ─ ü`, an emoji, and 120 lines of about 30 characters. | Record the events that arrive: give the lab's `InputReader::with_source` a source that logs what `CrosstermEvents` returns, and fetch the log with `just windows`. Then correct the rule in `input/burst.rs` that misreads them, with those events as a new unit test in `bursts.rs`, and prove it again. |

One that still does not hold stops this slice: that requirement waits until the spec is changed for it. A note in the docs never stands in for a proof.

`paste-emoji` accepts the text without the emoji on Windows. The console sends such a character in two halves there, and crossterm does not always join them.

Note: `--drain-after 3` is not enough for `drain-force-quit` everywhere, as
Ctrl+Q can count for more than one. The run asks for 4 on Windows, 10 in iTerm2
without tmux and 3 elsewhere.

### Task 4: The background color and the question for it

**Files:**

- Create: `crates/avandar-tui-term/src/colors.rs`
- Modify: `crates/avandar-tui-term/Cargo.toml`, `crates/avandar-tui-term/src/lib.rs`
- Test: `crates/avandar-tui-term/src/colors/tests.rs`

- [x] **Step 1: The failing tests**

In `crates/avandar-tui-term/src/lib.rs`, replace:

```rust

pub mod environment;
```

with:

```rust

pub mod colors;
pub mod environment;
```

Create `crates/avandar-tui-term/src/colors.rs`:

```rust
#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-term/src/colors/tests.rs`:

```rust
use super::*;

const DARK_BLUE: BackgroundColor = create_color(0x12, 0x27, 0x38);

const fn create_color(red: u8, green: u8, blue: u8) -> BackgroundColor {
    BackgroundColor { red, green, blue }
}

#[test]
fn the_query_asks_for_the_background_and_ends_with_a_bell() {
    let mut output = Vec::new();
    write_background_query(&mut output).unwrap();
    assert_eq!(output, b"\x1b]11;?\x07");

    let mut full_output: &mut [u8] = &mut [];
    let error = write_background_query(&mut full_output).unwrap_err();
    assert!(matches!(error, TermError::Write { .. }));
}

#[test]
fn luminance_separates_dark_from_light() {
    assert!(create_color(0, 0, 0).luminance().abs() < 1e-12);
    assert!((create_color(255, 255, 255).luminance() - 1.0).abs() < 1e-12);
    assert!((create_color(0, 255, 0).luminance() - 0.7152).abs() < 1e-12);
    assert!(create_color(0x75, 0x75, 0x75).is_dark());
    assert!(!create_color(0x76, 0x76, 0x76).is_dark());
    assert!(DARK_BLUE.is_dark());
    assert!(!create_color(0xfa, 0xfa, 0xfa).is_dark());
}

#[test]
fn a_background_is_a_ratatui_color() {
    assert_eq!(Color::from(DARK_BLUE), Color::Rgb(0x12, 0x27, 0x38));
}
```

- [x] **Step 2: See them fail**

Run: `cargo test -p avandar-tui-term --all-features`

Expected: FAIL with ``cannot find type `BackgroundColor` in this scope`` and ``cannot find function `write_background_query` in this scope``.

- [x] **Step 3: The color and the query**

In `crates/avandar-tui-term/Cargo.toml`, replace:

```toml
crossterm.workspace = true
```

with:

```toml
crossterm.workspace = true
ratatui.workspace = true
```

Replace all of `crates/avandar-tui-term/src/colors.rs` with:

```rust
//! Whether the terminal is dark or light, from its own answer.

use std::io::Write;

use ratatui::style::Color;

use crate::error::TermError;

#[cfg(test)]
mod tests;

/// Black text reads as well as white text on a background of this luminance.
const DARK_LUMINANCE: f64 = 0.179;

/// `OSC 11 ; ?`, ended with BEL.
pub const BACKGROUND_QUERY: &[u8] = b"\x1b]11;?\x07";

/// The background color of a terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BackgroundColor {
    /// 0 to 255.
    pub red: u8,
    /// 0 to 255.
    pub green: u8,
    /// 0 to 255.
    pub blue: u8,
}

impl BackgroundColor {
    /// WCAG relative luminance, 0.0 to 1.0.
    #[must_use]
    pub fn luminance(self) -> f64 {
        0.2126_f64.mul_add(
            channel_to_linear(self.red),
            0.7152_f64.mul_add(
                channel_to_linear(self.green),
                0.0722 * channel_to_linear(self.blue),
            ),
        )
    }

    /// Whether the luminance is below 0.179.
    #[must_use]
    pub fn is_dark(self) -> bool {
        self.luminance() < DARK_LUMINANCE
    }
}

fn channel_to_linear(channel: u8) -> f64 {
    let share = f64::from(channel) / 255.0;
    if share <= 0.040_45 {
        share / 12.92
    } else {
        ((share + 0.055) / 1.055).powf(2.4)
    }
}

impl From<BackgroundColor> for Color {
    fn from(color: BackgroundColor) -> Self {
        Self::Rgb(color.red, color.green, color.blue)
    }
}

/// Writes the query and flushes.
///
/// # Errors
///
/// [`TermError::Write`] when writing fails.
pub fn write_background_query(writer: &mut impl Write) -> Result<(), TermError> {
    writer
        .write_all(BACKGROUND_QUERY)
        .and_then(|()| writer.flush())
        .map_err(|source| TermError::Write { source })
}
```

- [x] **Step 4: See them pass**

Run: `cargo test -p avandar-tui-term --all-features`

Expected: PASS, 3 more unit tests and at least 4 documentation tests. `git status` shows no change of `Cargo.lock`.

- [x] **Step 5: Commit**

```sh
git add crates/avandar-tui-term
git commit -m "feat(term): tell a dark background from a light one"
```

### Task 5: The answer among the keys

**Files:**

- Create: `crates/avandar-tui-term/src/colors/reply.rs`, `crates/avandar-tui-term/src/colors/listener.rs`
- Modify: `crates/avandar-tui-term/src/colors.rs`
- Test: `crates/avandar-tui-term/src/colors/tests.rs`

crossterm turns the answer into typed keys. Until `11;rgb:` is complete they may be a person's, so they are held and given back in order when they turn out to be.

- [x] **Step 1: The failing tests**

Replace all of `crates/avandar-tui-term/src/colors/tests.rs` with:

```rust
use std::time::{Duration, Instant};

use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseEvent, MouseEventKind,
};

use super::*;

const NONE: KeyModifiers = KeyModifiers::NONE;
const DARK_BLUE: BackgroundColor = create_color(0x12, 0x27, 0x38);

const fn create_color(red: u8, green: u8, blue: u8) -> BackgroundColor {
    BackgroundColor { red, green, blue }
}

fn press(character: char, modifiers: KeyModifiers) -> Event {
    Event::Key(KeyEvent::new(KeyCode::Char(character), modifiers))
}

fn press_each(text: &str) -> Vec<Event> {
    text.chars()
        .map(|character| press(character, NONE))
        .collect()
}

fn escape() -> Event {
    Event::Key(KeyCode::Esc.into())
}

fn to_release(event: &Event) -> Event {
    let Event::Key(key) = event else {
        panic!("only a key is released");
    };
    Event::Key(KeyEvent::new_with_kind(
        key.code,
        key.modifiers,
        KeyEventKind::Release,
    ))
}

/// An answer that starts and ends as its bytes were read.
fn create_answer(channels: &str, is_split: bool) -> Vec<Event> {
    let mut keys = if is_split {
        vec![escape(), press(']', NONE)]
    } else {
        vec![press(']', KeyModifiers::ALT)]
    };
    keys.extend(press_each("11;rgb:"));
    keys.extend(press_each(channels));
    if is_split {
        keys.extend([escape(), press('\\', NONE)]);
    } else {
        keys.push(press('\\', KeyModifiers::ALT));
    }
    keys
}

struct Listening {
    listener: BackgroundListener,
    start: Instant,
}

impl Listening {
    fn new() -> Self {
        let start = Instant::now();
        let listener = BackgroundListener::new(start, &BackgroundSettings::default());
        Self { listener, start }
    }

    fn at(&self, milliseconds: u64) -> Instant {
        self.start + Duration::from_millis(milliseconds)
    }

    /// What comes out when every event arrives at the same time.
    fn feed(&mut self, milliseconds: u64, events: impl IntoIterator<Item = Event>) -> Vec<Event> {
        let now = self.at(milliseconds);
        let filtered = events
            .into_iter()
            .flat_map(|event| self.listener.filter_event(event, now));
        filtered.collect()
    }
}

#[test]
fn the_query_asks_for_the_background_and_ends_with_a_bell() {
    let mut output = Vec::new();
    write_background_query(&mut output).unwrap();
    assert_eq!(output, b"\x1b]11;?\x07");

    let mut full_output: &mut [u8] = &mut [];
    let error = write_background_query(&mut full_output).unwrap_err();
    assert!(matches!(error, TermError::Write { .. }));
}

#[test]
fn luminance_separates_dark_from_light() {
    assert!(create_color(0, 0, 0).luminance().abs() < 1e-12);
    assert!((create_color(255, 255, 255).luminance() - 1.0).abs() < 1e-12);
    assert!((create_color(0, 255, 0).luminance() - 0.7152).abs() < 1e-12);
    assert!(create_color(0x75, 0x75, 0x75).is_dark());
    assert!(!create_color(0x76, 0x76, 0x76).is_dark());
    assert!(DARK_BLUE.is_dark());
    assert!(!create_color(0xfa, 0xfa, 0xfa).is_dark());
}

#[test]
fn a_background_is_a_ratatui_color() {
    assert_eq!(Color::from(DARK_BLUE), Color::Rgb(0x12, 0x27, 0x38));
}

#[test]
fn each_ending_and_each_start_makes_a_color() {
    let bell = press('g', KeyModifiers::CONTROL);
    let mut with_bell = create_answer("1212/2727/3838", false);
    *with_bell.last_mut().unwrap() = bell;
    let answers = [
        create_answer("1212/2727/3838", false),
        create_answer("1212/2727/3838", true),
        with_bell,
    ];
    for answer in answers {
        let mut listening = Listening::new();
        assert_eq!(listening.feed(0, answer), []);
        assert_eq!(listening.listener.take_color(), Some(DARK_BLUE));
        assert_eq!(listening.listener.take_color(), None);
        assert!(!listening.listener.is_listening(listening.at(1)));
    }
}

#[test]
fn a_channel_scales_by_its_own_width() {
    let cases = [
        ("f/0/8", Some(create_color(0xff, 0, 0x88))),
        ("ff/00/80", Some(create_color(0xff, 0, 0x80))),
        ("fff/000/800", Some(create_color(0xff, 0, 0x80))),
        ("ffff/0000/8080", Some(create_color(0xff, 0, 0x80))),
        ("FFFF/0/abc", Some(create_color(0xff, 0, 0xab))),
        ("12/3456/7", Some(create_color(0x12, 0x34, 0x77))),
        ("ffff/0000", None),
        ("ffff/0000/8080/1", None),
        ("fffff/0/0", None),
        ("/0/0", None),
        ("", None),
        ("+f/0/0", None),
        ("gg/00/00", None),
        ("1111111111/2222222222/3333333333", None),
        // No character of it is lost: this is not the color `1/2/3`.
        ("1/2/3333333333333333333333333333333", None),
    ];
    for (channels, color) in cases {
        let mut listening = Listening::new();
        assert_eq!(
            listening.feed(0, create_answer(channels, false)),
            [],
            "{channels}"
        );
        assert_eq!(listening.listener.take_color(), color, "{channels}");
    }
}

#[test]
fn hex_digits_and_the_colon_may_come_with_shift() {
    let shifted = create_answer("AB/Cd/ef", false)
        .into_iter()
        .map(|event| match event {
            Event::Key(mut key) if key.modifiers.is_empty() => {
                key.modifiers = KeyModifiers::SHIFT;
                Event::Key(key)
            }
            event => event,
        });
    let mut listening = Listening::new();
    assert_eq!(listening.feed(0, shifted), []);
    assert_eq!(
        listening.listener.take_color(),
        Some(create_color(0xab, 0xcd, 0xef))
    );
}

#[test]
fn keys_that_only_begin_like_an_answer_come_back_in_order() {
    let mut whole_prefix_but_one = vec![escape()];
    whole_prefix_but_one.extend(press_each("]11;rgb"));
    for keys in [
        vec![escape()],
        vec![press(']', KeyModifiers::ALT)],
        whole_prefix_but_one,
    ] {
        let mut listening = Listening::new();
        assert_eq!(listening.feed(0, keys.clone()), []);
        let mut expected_events = keys;
        expected_events.push(press('x', NONE));
        assert_eq!(listening.feed(1, [press('x', NONE)]), expected_events);
    }
}

#[test]
fn a_key_that_ends_one_start_may_begin_the_next() {
    let mut listening = Listening::new();
    assert_eq!(listening.feed(0, [escape(), escape()]), [escape()]);
    let mut keys = create_answer("12/27/38", false);
    keys.push(press('a', NONE));
    assert_eq!(listening.feed(1, keys), [escape(), press('a', NONE)]);
    assert_eq!(listening.listener.take_color(), Some(DARK_BLUE));
}

#[test]
fn held_keys_come_back_after_fifty_milliseconds() {
    let mut listening = Listening::new();
    assert_eq!(listening.listener.next_deadline(), None);
    assert_eq!(listening.feed(100, [escape()]), []);
    assert_eq!(listening.feed(120, [press(']', NONE)]), []);
    assert_eq!(listening.listener.next_deadline(), Some(listening.at(150)));
    assert_eq!(listening.listener.tick(listening.at(149)), []);
    let events = listening.listener.tick(listening.at(150));
    assert_eq!(events, [escape(), press(']', NONE)]);
    assert_eq!(listening.listener.next_deadline(), None);
}

#[test]
fn a_recognized_answer_is_swallowed_for_as_long_as_it_takes() {
    let mut listening = Listening::new();
    let mut keys = create_answer("1212/2727/3838", false);
    let rest = keys.split_off(10);
    assert_eq!(listening.feed(0, keys), []);
    assert_eq!(listening.listener.next_deadline(), None);
    assert_eq!(listening.listener.tick(listening.at(1_900)), []);
    assert_eq!(listening.feed(1_900, rest), []);
    assert_eq!(listening.listener.take_color(), Some(DARK_BLUE));
}

#[test]
fn an_answer_that_never_finishes_is_dropped_when_the_window_ends() {
    let mut listening = Listening::new();
    let mut keys = create_answer("1212/2727/3838", false);
    keys.truncate(12);
    assert_eq!(listening.feed(0, keys), []);
    assert!(listening.listener.is_listening(listening.at(1_999)));
    assert!(!listening.listener.is_listening(listening.at(2_000)));
    assert_eq!(listening.feed(2_000, press_each("ab")), press_each("ab"));
    assert_eq!(listening.listener.take_color(), None);
}

#[test]
fn a_key_that_no_answer_has_ends_a_broken_one() {
    let enter = Event::Key(KeyCode::Enter.into());
    let mut listening = Listening::new();
    let mut keys = create_answer("1212/2727/3838", false);
    keys.truncate(12);
    keys.push(enter.clone());
    keys.extend(press_each("ab"));
    let expected_events = [vec![enter], press_each("ab")].concat();
    assert_eq!(listening.feed(0, keys), expected_events);
    assert_eq!(listening.listener.take_color(), None);
}

#[test]
fn events_that_are_no_keys_pass_through_an_answer() {
    let others = [
        Event::Resize(80, 24),
        Event::FocusLost,
        Event::Mouse(MouseEvent {
            kind: MouseEventKind::Moved,
            column: 1,
            row: 1,
            modifiers: NONE,
        }),
    ];
    let keys = create_answer("12/27/38", true);
    let num_keys = keys.len();
    let mut listening = Listening::new();
    let mut passed_events = Vec::new();
    for key in keys {
        passed_events.extend(listening.feed(0, [key]));
        passed_events.extend(listening.feed(0, others.clone()));
    }
    assert_eq!(passed_events, vec![others.to_vec(); num_keys].concat());
    assert_eq!(listening.listener.take_color(), Some(DARK_BLUE));
}

#[test]
fn a_release_goes_where_its_press_went() {
    let with_releases = |keys: Vec<Event>| -> Vec<Event> {
        keys.into_iter()
            .flat_map(|key| [key.clone(), to_release(&key)])
            .collect()
    };
    // Swallowed with an answer.
    let mut listening = Listening::new();
    let answer = with_releases(create_answer("1212/2727/3838", true));
    assert_eq!(listening.feed(0, answer), []);
    assert_eq!(listening.listener.take_color(), Some(DARK_BLUE));

    // Held with its press, and given back after it.
    let mut listening = Listening::new();
    let keys = vec![
        escape(),
        press(']', NONE),
        to_release(&escape()),
        to_release(&press(']', NONE)),
    ];
    assert_eq!(listening.feed(0, keys.clone()), []);
    assert_eq!(listening.listener.tick(listening.at(50)), keys);

    // A key that was down before is none of the listener's business.
    let release = to_release(&press('a', NONE));
    assert_eq!(listening.feed(60, [escape(), release.clone()]), [release]);
}

#[test]
fn everything_passes_after_the_answer_and_after_the_window() {
    let mut listening = Listening::new();
    assert_eq!(listening.feed(0, create_answer("12/27/38", false)), []);
    let keys = create_answer("0/0/0", true);
    assert_eq!(listening.feed(1, keys.clone()), keys);

    let mut listening = Listening::new();
    assert_eq!(listening.feed(1_990, [escape()]), []);
    let events = listening.listener.tick(listening.at(2_000));
    assert_eq!(events, [escape()], "held at the end of the window");
    assert_eq!(listening.feed(2_001, keys.clone()), keys);
}

#[test]
fn debug_says_how_many_events_are_held_and_not_which() {
    let mut listening = Listening::new();
    assert_eq!(listening.feed(0, [escape(), press(']', NONE)]), []);
    assert_eq!(
        format!("{:?}", listening.listener),
        "BackgroundListener { num_held_events: 2, num_awaited_answers: 1, .. }"
    );
}
```

- [x] **Step 2: See them fail**

Run: `cargo test -p avandar-tui-term --all-features`

Expected: FAIL with ``cannot find type `BackgroundListener` in this scope`` and ``cannot find type `BackgroundSettings` in this scope``.

- [x] **Step 3: The answer, key by key**

Create `crates/avandar-tui-term/src/colors/reply.rs`:

```rust
//! The answer to a background query, key by key.
//!
//! crossterm turns the answer into Alt+`]`, or Esc and `]` when the bytes came
//! apart, then `11;rgb:` and three channels, then Ctrl+G, or Alt+`\`, or Esc and
//! `\`.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::BackgroundColor;

const PREFIX: &[u8] = b"11;rgb:";

/// The longest channels are `ffff/ffff/ffff`. What is longer is no color, and
/// need not be kept.
const MAX_CHANNELS_LENGTH: usize = 32;

/// How much of an answer has arrived.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Progress {
    /// Nothing.
    Nothing,
    /// Esc, which may be a person's.
    Escape,
    /// The start and this many characters of [`PREFIX`].
    Prefix(usize),
    /// The whole prefix, so that this is an answer, and what came of the
    /// channels. `is_ending` after an Esc.
    Channels { text: String, is_ending: bool },
    /// All of it.
    Complete(Option<BackgroundColor>),
}

impl Progress {
    /// Whether the keys so far cannot be a person's.
    pub const fn is_answer(&self) -> bool {
        matches!(self, Self::Channels { .. } | Self::Complete(_))
    }

    /// The progress after a pressed key, or `None` for a key that is no part of
    /// an answer.
    pub fn advance(self, key: &KeyEvent) -> Option<Self> {
        let character = key_to_plain_character(key);
        match self {
            Self::Nothing if is_escape(key) => Some(Self::Escape),
            Self::Nothing if is_alt_with(key, ']') => Some(Self::Prefix(0)),
            Self::Escape if character == Some(']') => Some(Self::Prefix(0)),
            Self::Prefix(length) if character == Some(char::from(PREFIX[length])) => {
                Some(if length + 1 == PREFIX.len() {
                    Self::Channels {
                        text: String::new(),
                        is_ending: false,
                    }
                } else {
                    Self::Prefix(length + 1)
                })
            }
            Self::Channels { text, is_ending } => advance_channels(text, is_ending, key),
            _ => None,
        }
    }
}

fn advance_channels(mut text: String, is_ending: bool, key: &KeyEvent) -> Option<Progress> {
    let character = key_to_plain_character(key);
    let is_bell = key.code == KeyCode::Char('g') && key.modifiers == KeyModifiers::CONTROL;
    let is_end = if is_ending {
        character == Some('\\')
    } else {
        is_bell || is_alt_with(key, '\\')
    };
    if is_end {
        return Some(Progress::Complete(parse_channels(&text)));
    }
    let is_ending = !is_ending && is_escape(key);
    if !is_ending {
        let character = character?;
        if text.len() < MAX_CHANNELS_LENGTH {
            text.push(character);
        }
    }
    Some(Progress::Channels { text, is_ending })
}

/// The character of a key. Some keyboards need Shift for one.
fn key_to_plain_character(key: &KeyEvent) -> Option<char> {
    match key.code {
        KeyCode::Char(character) if (key.modifiers - KeyModifiers::SHIFT).is_empty() => {
            Some(character)
        }
        _ => None,
    }
}

fn is_escape(key: &KeyEvent) -> bool {
    key.code == KeyCode::Esc && key.modifiers.is_empty()
}

fn is_alt_with(key: &KeyEvent, character: char) -> bool {
    key.code == KeyCode::Char(character) && key.modifiers == KeyModifiers::ALT
}

/// Reads `rr/gg/bb` with one to four hex digits for each channel.
fn parse_channels(text: &str) -> Option<BackgroundColor> {
    let mut channels = text.split('/').map(parse_channel);
    let color = BackgroundColor {
        red: channels.next()??,
        green: channels.next()??,
        blue: channels.next()??,
    };
    channels.next().is_none().then_some(color)
}

/// A channel in 8 bits, scaled by its own width: `f` is as full as `ffff`.
fn parse_channel(digits: &str) -> Option<u8> {
    let num_digits = u32::try_from(digits.len()).ok()?;
    if !(1..=4).contains(&num_digits) || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(digits, 16).ok()?;
    let max_value = (1 << (4 * num_digits)) - 1;
    u8::try_from((value * 255 + max_value / 2) / max_value).ok()
}
```

- [x] **Step 4: The listener**

Create `crates/avandar-tui-term/src/colors/listener.rs`:

```rust
//! Tells the answer to a background query from what a person types.

use std::time::{Duration, Instant};
use std::{fmt, mem};

use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind};

use super::reply::Progress;
use super::{BackgroundColor, BackgroundSettings};

/// Picks the answer out of an app's own event loop. `Debug` says how many events
/// are held, and not which.
pub struct BackgroundListener {
    /// `None` for a window that never ends.
    window_end: Option<Instant>,
    max_hold: Duration,
    /// Answers that may still come, one for each query.
    num_awaited_answers: usize,
    progress: Progress,
    /// Events that may be a person's, until it is known.
    held_events: Vec<Event>,
    held_since: Instant,
    /// The key that was taken last. Its release goes the same way.
    last_taken_key: Option<KeyCode>,
    color: Option<BackgroundColor>,
}

impl BackgroundListener {
    /// Starts listening. `now` is when the query was written.
    #[must_use]
    pub fn new(now: Instant, settings: &BackgroundSettings) -> Self {
        Self {
            window_end: now.checked_add(settings.listen_window),
            max_hold: settings.max_hold,
            num_awaited_answers: 1,
            progress: Progress::Nothing,
            held_events: Vec::new(),
            held_since: now,
            last_taken_key: None,
            color: None,
        }
    }

    /// Takes one event and returns the ones the app should handle now, in
    /// order. Usually that is the same event.
    #[must_use]
    pub fn filter_event(&mut self, event: Event, now: Instant) -> Vec<Event> {
        let Event::Key(key) = event else {
            return vec![event];
        };
        if key.kind == KeyEventKind::Release {
            return self.filter_release(key);
        }
        if !self.is_listening(now) {
            return self.pass(key);
        }
        let progress = mem::replace(&mut self.progress, Progress::Nothing);
        if let Some(progress) = progress.advance(&key) {
            self.take(key, progress, now);
            return Vec::new();
        }
        // The key may still be the start of an answer itself.
        let mut events = self.release_held();
        if let Some(progress) = Progress::Nothing.advance(&key) {
            self.take(key, progress, now);
        } else {
            events.extend(self.pass(key));
        }
        events
    }

    /// Returns events that were held too long.
    #[must_use]
    pub fn tick(&mut self, now: Instant) -> Vec<Event> {
        let is_due = self.next_deadline().is_some_and(|deadline| now >= deadline);
        if is_due || !self.is_listening(now) {
            self.release_held()
        } else {
            Vec::new()
        }
    }

    /// When to call `tick` next. `None` when nothing is held.
    #[must_use]
    pub fn next_deadline(&self) -> Option<Instant> {
        if self.held_events.is_empty() {
            return None;
        }
        self.held_since.checked_add(self.max_hold)
    }

    /// Whether an answer would still be recognized.
    #[must_use]
    pub fn is_listening(&self, now: Instant) -> bool {
        self.num_awaited_answers > 0 && self.window_end.is_none_or(|end| now < end)
    }

    /// The color that arrived, once.
    pub const fn take_color(&mut self) -> Option<BackgroundColor> {
        self.color.take()
    }

    /// Returns what is held and forgets an unfinished answer.
    fn release_held(&mut self) -> Vec<Event> {
        self.progress = Progress::Nothing;
        self.last_taken_key = None;
        mem::take(&mut self.held_events)
    }

    fn pass(&mut self, key: KeyEvent) -> Vec<Event> {
        let mut events = self.release_held();
        events.push(Event::Key(key));
        events
    }

    /// Holds or swallows a key that brought the answer to `progress`.
    fn take(&mut self, key: KeyEvent, progress: Progress, now: Instant) {
        self.last_taken_key = Some(key.code);
        self.progress = progress;
        if self.progress.is_answer() {
            self.held_events.clear();
        } else {
            if self.held_events.is_empty() {
                self.held_since = now;
            }
            self.held_events.push(Event::Key(key));
        }
        if let Progress::Complete(color) = self.progress {
            self.progress = Progress::Nothing;
            self.num_awaited_answers -= 1;
            self.color = color.or(self.color);
        }
    }

    /// A release goes where its press went, and never before it.
    fn filter_release(&mut self, release: KeyEvent) -> Vec<Event> {
        let is_press_held = self
            .held_events
            .iter()
            .any(|event| matches!(event, Event::Key(key) if key.code == release.code));
        if is_press_held {
            self.held_events.push(Event::Key(release));
            return Vec::new();
        }
        if self.last_taken_key == Some(release.code) {
            self.last_taken_key = None;
            return Vec::new();
        }
        vec![Event::Key(release)]
    }
}

impl fmt::Debug for BackgroundListener {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("BackgroundListener")
            .field("num_held_events", &self.held_events.len())
            .field("num_awaited_answers", &self.num_awaited_answers)
            .finish_non_exhaustive()
    }
}
```

In `crates/avandar-tui-term/src/colors.rs`, replace:

```rust

use std::io::Write;
```

with:

```rust
//!
//! A terminal answers a background query with bytes that crossterm reads as
//! typed keys. An app with its own event loop writes the query with
//! [`write_background_query`] and passes its events through a
//! [`BackgroundListener`].

use std::io::Write;
use std::time::Duration;
```

In `crates/avandar-tui-term/src/colors.rs`, replace:

```rust
#[cfg(test)]
mod tests;
```

with:

```rust
mod listener;
mod reply;
#[cfg(test)]
mod tests;

pub use listener::BackgroundListener;
```

In `crates/avandar-tui-term/src/colors.rs`, replace:

```rust

/// Writes the query and flushes.
```

with:

```rust

/// How long to wait for the answer to a background query.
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

impl Default for BackgroundSettings {
    fn default() -> Self {
        Self {
            wait: Duration::from_millis(200),
            listen_window: Duration::from_secs(2),
            max_hold: Duration::from_millis(50),
        }
    }
}

/// Writes the query and flushes.
```

- [x] **Step 5: See them pass**

Run: `cargo test -p avandar-tui-term --all-features`

Expected: PASS, 13 more unit tests and at least 4 documentation tests.

- [x] **Step 6: Commit**

```sh
git add crates/avandar-tui-term
git commit -m "feat(term): pick a color answer out of the typed keys"
```

### Task 6: The reader asks

Follow the [color rules](../specs/avandar-tui-term.md#colors). Keep
one initial query, the unknown palette on timeout and no automatic
retry. Test a lost query followed by an explicit request separately
from a delayed reply to the initial query.

**Files:**

- Modify: `crates/avandar-tui-term/src/input/reader.rs`, `crates/avandar-tui-term/src/colors/listener.rs`, `crates/avandar-tui-term/src/colors.rs`
- Test: `crates/avandar-tui-term/src/input/tests/background.rs`, `crates/avandar-tui-term/src/input/tests.rs`

- [x] **Step 1: The failing tests**

In `crates/avandar-tui-term/src/input/tests.rs`, replace:

```rust

mod bursts;
```

with:

```rust

mod background;
mod bursts;
```

In `crates/avandar-tui-term/src/input/tests.rs`, replace:

```rust
            .extend(events.into_iter().map(|event| (arrival, event)));
```

with:

```rust
            .extend(events.into_iter().map(|event| (arrival, event)));
    }

    /// What an app does instead of reading.
    fn stay_busy(&self, milliseconds: u64) {
        self.0.borrow_mut().now += Duration::from_millis(milliseconds);
```

Create `crates/avandar-tui-term/src/input/tests/background.rs`:

```rust
use super::*;
use crate::colors::{BACKGROUND_QUERY, BackgroundColor, BackgroundSettings};

const DARK_BLUE: BackgroundColor = BackgroundColor {
    red: 0x12,
    green: 0x27,
    blue: 0x38,
};

/// The keys crossterm makes of a terminal's answer.
fn create_answer(channels: &str) -> Vec<Event> {
    let mut keys = vec![press_with(KeyCode::Char(']'), KeyModifiers::ALT)];
    keys.extend(press_each("11;rgb:"));
    keys.extend(press_each(channels));
    keys.push(press_with(KeyCode::Char('g'), KeyModifiers::CONTROL));
    keys
}

fn request(reader: &mut InputReader<ScriptedEvents>) -> Option<BackgroundColor> {
    let mut output = Vec::new();
    let settings = BackgroundSettings::default();
    let color = reader.request_background(&mut output, &settings).unwrap();
    assert_eq!(output, BACKGROUND_QUERY);
    color
}

#[test]
fn an_answer_is_a_color_and_everything_else_comes_back_in_order() {
    let script = ScriptedEvents::new(press_each("ab"));
    script.add(20, [press(KeyCode::Esc), Event::Resize(80, 24)]);
    script.add(30, create_answer("1212/2727/3838"));
    script.add(30, press_each("c"));
    let mut reader = create_reader(&script);

    assert_eq!(request(&mut reader), Some(DARK_BLUE));
    assert_eq!(script.elapsed_ms(), 30);
    assert_eq!(
        read_all(&mut reader),
        [
            press(KeyCode::Char('a')),
            press(KeyCode::Char('b')),
            Event::Resize(80, 24),
            press(KeyCode::Esc),
            press(KeyCode::Char('c')),
        ]
    );
    assert_eq!(reader.take_late_background(), None);
}

#[test]
fn a_late_answer_is_caught_and_reported_once() {
    let script = ScriptedEvents::new([]);
    script.add(250, press_each("a"));
    script.add(500, create_answer("12/27/38"));
    script.add(500, press_each("b"));
    let mut reader = create_reader(&script);

    assert_eq!(request(&mut reader), None);
    assert_eq!(script.elapsed_ms(), 200);
    assert_eq!(
        reader.next_event(LONG_WAIT).unwrap(),
        Some(press(KeyCode::Char('a')))
    );
    assert_eq!(reader.take_late_background(), None);
    assert_eq!(
        reader.next_event(LONG_WAIT).unwrap(),
        Some(press(KeyCode::Char('b')))
    );
    assert_eq!(reader.take_late_background(), Some(DARK_BLUE));
    assert_eq!(reader.take_late_background(), None);
}

#[test]
fn a_late_answer_alone_ends_no_wait() {
    let script = ScriptedEvents::new([]);
    script.add(500, create_answer("12/27/38"));
    let mut reader = create_reader(&script);
    assert_eq!(request(&mut reader), None);
    let event = reader.next_event(Duration::from_millis(800)).unwrap();
    assert_eq!((event, script.elapsed_ms()), (None, 1000));
    assert_eq!(reader.take_late_background(), Some(DARK_BLUE));
}

#[test]
fn escape_alone_comes_back_within_fifty_milliseconds() {
    let script = ScriptedEvents::new([]);
    script.add(300, [press(KeyCode::Esc)]);
    let mut reader = create_reader(&script);
    assert_eq!(request(&mut reader), None);
    assert_eq!(
        reader.next_event(LONG_WAIT).unwrap(),
        Some(press(KeyCode::Esc))
    );
    assert_eq!(script.elapsed_ms(), 350);
}

#[test]
fn an_answer_that_waited_for_a_busy_app_is_still_one() {
    let mut answer = vec![press(KeyCode::Esc)];
    answer.extend(press_each("]11;rgb:"));
    answer.extend(press_each("1212/2727/3838"));
    answer.extend([press(KeyCode::Esc), press(KeyCode::Char('\\'))]);
    let script = ScriptedEvents::new([]);
    script.add(230, [press(KeyCode::Esc)]);
    script.add(231, answer.drain(1..));
    let mut reader = create_reader(&script);
    assert_eq!(request(&mut reader), None);
    // The first key is read, and then the app draws for a long time.
    assert_eq!(reader.next_event(Duration::from_millis(30)).unwrap(), None);
    script.stay_busy(400);
    assert_eq!(reader.next_event(Duration::ZERO).unwrap(), None);
    assert_eq!(reader.take_late_background(), Some(DARK_BLUE));
}

#[test]
fn a_second_query_works_when_the_first_never_gets_an_answer() {
    let script = ScriptedEvents::new([]);
    let mut reader = create_reader(&script);
    assert_eq!(request(&mut reader), None);
    assert_eq!(reader.take_late_background(), None);
    script.add(220, create_answer("1212/2727/3838"));
    assert_eq!(request(&mut reader), Some(DARK_BLUE));
    assert_eq!(reader.take_late_background(), None);
    assert!(read_all(&mut reader).is_empty());
}

#[test]
fn two_queries_get_two_answers_and_no_part_of_either_is_typed() {
    let script = ScriptedEvents::new([]);
    script.add(250, create_answer("0000/0000/0000"));
    script.add(260, press_each("a"));
    script.add(450, create_answer("1212/2727/3838"));
    script.add(450, press_each("b"));
    let mut reader = create_reader(&script);
    assert_eq!(request(&mut reader), None);
    let black = BackgroundColor {
        red: 0,
        green: 0,
        blue: 0,
    };
    assert_eq!(request(&mut reader), Some(black));
    assert_eq!(
        reader.next_event(LONG_WAIT).unwrap(),
        Some(press(KeyCode::Char('a')))
    );
    assert_eq!(
        reader.next_event(LONG_WAIT).unwrap(),
        Some(press(KeyCode::Char('b')))
    );
    assert_eq!(reader.take_late_background(), Some(DARK_BLUE));
}

#[test]
fn discarding_in_the_middle_of_an_answer_swallows_its_rest() {
    let mut answer = create_answer("1212/2727/3838");
    let rest = answer.split_off(3);
    let script = ScriptedEvents::new([]);
    script.add(210, answer);
    let mut reader = create_reader(&script);
    assert_eq!(request(&mut reader), None);
    assert_eq!(reader.next_event(Duration::from_millis(20)).unwrap(), None);
    assert_eq!(
        format!("{reader:?}"),
        "InputReader { num_held_events: 3, .. }"
    );

    reader.discard_pending(|_| false).unwrap();
    script.add(230, rest);
    script.add(230, press_each("a"));
    assert_eq!(
        reader.next_event(LONG_WAIT).unwrap(),
        Some(press(KeyCode::Char('a')))
    );
    assert_eq!(reader.take_late_background(), Some(DARK_BLUE));
}

#[test]
fn an_escape_typed_ahead_is_discarded_while_an_answer_is_awaited() {
    let script = ScriptedEvents::new([]);
    script.add(210, [press(KeyCode::Esc)]);
    let mut reader = create_reader(&script);
    assert_eq!(request(&mut reader), None);
    script.stay_busy(10);
    reader.discard_pending(|_| false).unwrap();
    assert_eq!(reader.next_event(Duration::from_secs(5)).unwrap(), None);
}

#[test]
fn a_query_that_cannot_be_written_is_an_error() {
    let script = ScriptedEvents::new([]);
    let mut reader = create_reader(&script);
    let mut full_output: &mut [u8] = &mut [];
    let result = reader.request_background(&mut full_output, &BackgroundSettings::default());
    assert!(matches!(result, Err(TermError::Write { .. })));
}
```

- [x] **Step 2: See them fail**

Run: `cargo test -p avandar-tui-term --all-features`

Expected: FAIL with ``no method named `request_background` found`` and ``no method named `take_late_background` found``.

- [x] **Step 3: What the reader needs of its listener**

Two questions in a row get two answers, and the reader has to swallow both. Throwing away what was typed must not lose the place in an answer that has half arrived.

In `crates/avandar-tui-term/src/colors/listener.rs`, replace:

```rust
/// Picks the answer out of an app's own event loop. `Debug` says how many events
/// are held, and not which.
```

with:

```rust
/// Picks the answer out of an app's own event loop.
/// [`InputReader`](crate::input::InputReader) has one inside. `Debug` says how
/// many events are held, and not which.
```

In `crates/avandar-tui-term/src/colors/listener.rs`, replace:

```rust

    /// Returns what is held and forgets an unfinished answer.
```

with:

```rust

    /// Goes on listening after another query, for the answers to both.
    pub(crate) fn expect_another(&mut self, now: Instant, settings: &BackgroundSettings) {
        self.num_awaited_answers += 1;
        self.window_end = now.checked_add(settings.listen_window);
        self.max_hold = settings.max_hold;
    }

    /// Gives up the held events without losing the place in an answer, so that
    /// its rest is still swallowed.
    pub(crate) fn take_held(&mut self) -> Vec<Event> {
        mem::take(&mut self.held_events)
    }

    pub(crate) const fn count_held(&self) -> usize {
        self.held_events.len()
    }

    /// Returns what is held and forgets an unfinished answer.
```

In `crates/avandar-tui-term/src/colors/listener.rs`, replace:

```rust
        self.last_taken_key = None;
        mem::take(&mut self.held_events)
```

with:

```rust
        self.last_taken_key = None;
        self.take_held()
```

- [x] **Step 4: Every event goes past the listener**

In `crates/avandar-tui-term/src/input/reader.rs`, replace:

```rust
use std::collections::VecDeque;
```

with:

```rust
use std::collections::VecDeque;
use std::io::Write;
```

In `crates/avandar-tui-term/src/input/reader.rs`, replace:

```rust
use crate::error::TermError;

/// Reads the terminal's events and joins pastes. `Debug` says how many events
/// are held, and not which.
```

with:

```rust
use crate::colors::{
    BackgroundColor, BackgroundListener, BackgroundSettings, write_background_query,
};
use crate::error::TermError;

/// Reads the terminal's events, joins pastes and catches the answer to a color
/// query. `Debug` says how many events are held, and not which.
```

In `crates/avandar-tui-term/src/input/reader.rs`, replace:

```rust
    is_paste_cut: bool,
```

with:

```rust
    is_paste_cut: bool,
    listener: Option<BackgroundListener>,
    late_background: Option<BackgroundColor>,
```

In `crates/avandar-tui-term/src/input/reader.rs`, replace:

```rust
            is_paste_cut: false,
```

with:

```rust
            is_paste_cut: false,
            listener: None,
            late_background: None,
```

In `crates/avandar-tui-term/src/input/reader.rs`, replace:

```rust
    /// first, in order. A burst arrives as one `Event::Paste`.
```

with:

```rust
    /// first, in order. A burst arrives as one `Event::Paste`. An awaited color
    /// reply does not arrive at all.
```

In `crates/avandar-tui-term/src/input/reader.rs`, replace:

```rust
        discarded.append(&mut self.unread);
```

with:

```rust
        discarded.append(&mut self.unread);
        if let Some(listener) = &mut self.listener {
            discarded.extend(listener.take_held());
        }
```

In `crates/avandar-tui-term/src/input/reader.rs`, replace:

```rust
        Ok(has_force_quit)
```

with:

```rust
        Ok(has_force_quit)
    }

    /// Writes the background query and waits up to `settings.wait` for the
    /// answer. Everything else read meanwhile comes back from the next calls.
    /// After a `None`, a late answer is still caught for the rest of
    /// `settings.listen_window`.
    ///
    /// # Errors
    ///
    /// - [`TermError::Write`] when the query cannot be written.
    /// - [`TermError::Read`] when the terminal cannot be read.
    pub fn request_background(
        &mut self,
        writer: &mut impl Write,
        settings: &BackgroundSettings,
    ) -> Result<Option<BackgroundColor>, TermError> {
        write_background_query(writer)?;
        self.listen_for_background(settings);
        let deadline = self.source.now().checked_add(settings.wait);
        loop {
            if let Some(color) = self.late_background.take() {
                return Ok(Some(color));
            }
            let remaining = calculate_remaining(deadline, self.source.now());
            if remaining.is_zero() {
                return Ok(None);
            }
            self.wait_for_event(remaining)?;
        }
    }

    /// The color a late answer brought, once.
    pub const fn take_late_background(&mut self) -> Option<BackgroundColor> {
        self.late_background.take()
    }

    fn listen_for_background(&mut self, settings: &BackgroundSettings) {
        let now = self.source.now();
        self.late_background = None;
        self.release_expired_events();
        match &mut self.listener {
            // An earlier query may still be answered. Both answers are caught.
            Some(listener) if listener.is_listening(now) => listener.expect_another(now, settings),
            listener => *listener = Some(BackgroundListener::new(now, settings)),
        }
```

In `crates/avandar-tui-term/src/input/reader.rs`, replace:

```rust
    /// The next event within `wait`, those read earlier first.
    fn read_within(&mut self, wait: Duration) -> Result<Option<Event>, TermError> {
        if self.unread.is_empty() && self.poll(wait)? {
            self.receive()?;
        }
        Ok(self.unread.pop_front())
```

with:

```rust
    /// The next event within `wait` that is no part of a color reply.
    fn read_within(&mut self, wait: Duration) -> Result<Option<Event>, TermError> {
        let deadline = self.source.now().checked_add(wait);
        loop {
            if let Some(event) = self.unread.pop_front() {
                return Ok(Some(event));
            }
            let remaining = calculate_remaining(deadline, self.source.now());
            let was_event_read = self.wait_for_event(remaining)?;
            if remaining.is_zero() && !was_event_read {
                return Ok(self.unread.pop_front());
            }
        }
    }

    /// Reads one event, or waits until the time is up or a held event is due.
    /// Says whether it read one.
    fn wait_for_event(&mut self, wait: Duration) -> Result<bool, TermError> {
        let now = self.source.now();
        let held_until = self
            .listener
            .as_ref()
            .and_then(BackgroundListener::next_deadline);
        let wait = held_until.map_or(wait, |deadline| {
            wait.min(deadline.saturating_duration_since(now))
        });
        if self.poll(wait)? {
            self.receive()?;
            return Ok(true);
        }
        // Only now: what arrived in time may have waited for a busy app.
        self.release_expired_events();
        Ok(false)
```

In `crates/avandar-tui-term/src/input/reader.rs`, replace:

```rust
    /// Reads the event that `poll` promised.
```

with:

```rust
    /// Reads the event that `poll` promised, past the listener.
```

In `crates/avandar-tui-term/src/input/reader.rs`, replace:

```rust
        self.unread.push_back(event);
        Ok(())
```

with:

```rust
        let now = self.source.now();
        let Some(listener) = &mut self.listener else {
            self.unread.push_back(event);
            return Ok(());
        };
        self.unread.extend(listener.filter_event(event, now));
        if let Some(color) = listener.take_color() {
            self.late_background = Some(color);
        }
        Ok(())
    }

    fn release_expired_events(&mut self) {
        let now = self.source.now();
        if let Some(listener) = &mut self.listener {
            self.unread.extend(listener.tick(now));
        }
```

In `crates/avandar-tui-term/src/input/reader.rs`, replace:

```rust
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
```

with:

```rust
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let num_listener_events = self
            .listener
            .as_ref()
            .map_or(0, BackgroundListener::count_held);
```

In `crates/avandar-tui-term/src/input/reader.rs`, replace:

```rust
                &(self.returned.len() + self.unread.len()),
```

with:

```rust
                &(self.returned.len() + self.unread.len() + num_listener_events),
```

- [x] **Step 5: The module's example, which needs the reader**

In `crates/avandar-tui-term/src/colors.rs`, replace:

```rust
//! typed keys. An app with its own event loop writes the query with
//! [`write_background_query`] and passes its events through a
//! [`BackgroundListener`].
```

with:

```rust
//! typed keys. [`InputReader`](crate::input::InputReader) asks and catches the
//! answer. An app with its own event loop writes the query with
//! [`write_background_query`] and passes its events through a
//! [`BackgroundListener`].
//!
//! ```no_run
//! use avandar_tui_term::colors::BackgroundSettings;
//! use avandar_tui_term::input::InputReader;
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! // Raw mode is on, and nothing is drawn yet.
//! let mut reader = InputReader::new();
//! let background =
//!     reader.request_background(&mut std::io::stdout(), &BackgroundSettings::default())?;
//! // `None` is an app's palette for an unknown terminal.
//! let is_dark = background.map(|color| color.is_dark());
//! # Ok(())
//! # }
//! ```
```

- [x] **Step 6: See them pass**

Run: `cargo test -p avandar-tui-term --all-features`

Expected: PASS, 10 more unit tests and at least 5 documentation tests.

- [x] **Step 7: Commit**

```sh
git add crates/avandar-tui-term
git commit -m "feat(term): ask for the background and lose no key"
```

### Task 7: The background color in the laboratory

**Files:**

- Modify: `rig/xterm/src/labs/term_lab/input_runs.mjs`, `rig/xterm/src/labs/term_lab/input_checks.mjs`, `rig/xterm/src/labs/term_lab/runs.mjs`, `rig/xterm/src/labs/term_lab/run_scenario.mjs`, `rig/xterm/src/labs/term_lab/cli.mjs`, `rig/xterm/src/labs/term_lab/xterm_driver.mjs`, and in `crates/avandar-tui-term/examples/term_lab/`: `args.rs`, `args/input.rs`, `interface.rs`, `record.rs`
- Test: `rig/xterm/test/unit/term_lab/{input_checks,evidence,looks}.test.mjs`, `rig/xterm/test/fixtures/term_lab_evidence.mjs`, `rig/xterm/test/unit/term_lab/cli.test.mjs`, `rig/xterm/test/fixtures/term_lab_evidence.mjs`

Terminals differ here, so the runs and the checks get what `rig/expected` measured for the configuration.

- [x] **Step 1: The failing tests**

Extend the landed `MEASURED` in `rig/xterm/test/fixtures/term_lab_evidence.mjs`.
Export it and add `background_color: { answered: true, is_dark: true }`
without removing any of the mode or keyboard measurements.

In `rig/xterm/test/unit/term_lab/cli.test.mjs`, replace:

```js
import { createEvidence, DIRECT_CONFIGURATION } from '../../fixtures/term_lab_evidence.mjs';
```

with:

```js
import { createEvidence, DIRECT_CONFIGURATION, MEASURED } from '../../fixtures/term_lab_evidence.mjs';
```

In `rig/xterm/test/unit/term_lab/cli.test.mjs`, replace:

```js
  const { status, stdout } = runCli(['runs', 'app-step', JSON.stringify(DIRECT_CONFIGURATION)]);
  assert.equal(status, 0);
  assert.deepEqual(JSON.parse(stdout), {
    runs: listRuns('app-step', DIRECT_CONFIGURATION), stepsAfterExit: STEPS_AFTER_EXIT,
  });
```

with:

```js
  for (const scenarioName of ['app-step', 'background']) {
    const configuration = JSON.stringify({ ...DIRECT_CONFIGURATION, measured: MEASURED });
    const { status, stdout } = runCli(['runs', scenarioName, configuration]);
    assert.equal(status, 0);
    assert.deepEqual(JSON.parse(stdout), {
      runs: listRuns(scenarioName, DIRECT_CONFIGURATION, MEASURED), stepsAfterExit: STEPS_AFTER_EXIT,
    });
  }
```

In `rig/xterm/test/unit/term_lab/evidence.test.mjs`, replace:

```js
  createEvidence, createRecordsAfterExit, createRecordsUntilReady, DIRECT_CONFIGURATION, FRAME_ROWS, LINE_AFTER_EXIT,
```

with:

```js
  createEvidence, createRecordsAfterExit, createRecordsUntilReady, DIRECT_CONFIGURATION, FRAME_ROWS, LINE_AFTER_EXIT,
  MEASURED,
```

In `rig/xterm/test/unit/term_lab/evidence.test.mjs`, replace:

```js
    const runs = listScenarios(configuration.terminal).flatMap(({ name }) => listRuns(name, configuration));
```

with:

```js
    const runs = listScenarios(configuration.terminal)
      .flatMap(({ name }) => listRuns(name, configuration, MEASURED));
```

In `rig/xterm/test/unit/term_lab/evidence.test.mjs`, replace:

```js
  assert.deepEqual(missingInOrca, ['paste']);
```

with:

```js
  assert.deepEqual(missingInOrca, ['paste', 'background-late']);
```

Replace all of `rig/xterm/test/unit/term_lab/input_checks.test.mjs` with:

```js
import assert from 'node:assert/strict';
import test from 'node:test';

import { checkRun } from '../../../src/labs/term_lab/checks.mjs';
import { listRuns } from '../../../src/labs/term_lab/runs.mjs';
import { createEvidence, DIRECT_CONFIGURATION, MEASURED } from '../../fixtures/term_lab_evidence.mjs';

const UNANSWERED = { ...MEASURED, background_color: { answered: false, is_dark: null } };

const pressed = (...codes) => codes.map(
  (code) => ({ kind: 'event', event: { kind: 'Key', code, key_kind: 'Press', is_shift: false } }));
const character = (value) => `Char('${value}')`;
const pasted = (text) => ({ kind: 'event', event: { kind: 'Paste', text } });
const background = (phase, color, waitedMs = 5) => (
  { kind: 'background', phase, color, is_dark: color === null ? null : true, waited_ms: waitedMs });
const DARK = '#122738';

/** Checks a run over what the lab logged between readiness and the end. */
function check(scenarioName, records, { runName = scenarioName, ...overrides } = {}) {
  const configuration = { ...DIRECT_CONFIGURATION, ...overrides.configuration };
  const measured = overrides.measured ?? MEASURED;
  const run = listRuns(scenarioName, configuration, measured).find(({ name }) => name === runName);
  const evidence = { ...createEvidence(run, records), configuration, measured };
  checkRun(scenarioName, run, evidence);
}

test('a paste is one event with its whole text, and nothing of it is a key', () => {
  const text = 'a crab 🦀 and its text';
  const keys = pressed('F(2)', character('q'));
  const options = { runName: 'paste-emoji' };
  check('paste', [pasted(text), ...keys], options);
  assert.throws(() => check('paste', [pasted('a crab'), pasted(' 🦀 and its text'), ...keys], options), /one event for each/);
  assert.throws(() => check('paste', [pasted(text), ...pressed(character('t')), ...keys], options), /keys that arrived/);
  assert.throws(() => check('paste', [pasted('a crab  and its text'), ...keys], options), /and got/);
});

test('keys thrown away reach nothing, and Ctrl+Q among them quits', () => {
  const drained = (codes, hasForceQuit) => ({ kind: 'drained', codes: codes.map(character), has_force_quit: hasForceQuit });
  const before = pressed(character('d'));
  const after = pressed(character('i'), character('q'));
  check('drain', [...before, drained(['f', 'g', 'h'], false), ...after]);
  assert.throws(
    () => check('drain', [...before, drained(['f', 'g'], false), ...pressed(character('h')), ...after]), /keys thrown away/);
  const options = { runName: 'drain-force-quit' };
  check('drain', [...before, drained(['f', 'q', 'g'], true)], options);
  assert.throws(() => check('drain', [...before, drained(['f', 'q', 'g'], false)], options), /Ctrl\+Q among them/);
});

test('a background is the measured one, in time or late, and no part of it is a key', () => {
  const keys = pressed(character('b'), 'F(2)', character('q'));
  check('background', [background('first', DARK), background('again', DARK), ...keys]);
  check('background', [background('first', null, 300), background('late', DARK), background('again', DARK), ...keys]);
  assert.throws(() => check('background', [background('first', DARK), background('again', null), ...keys]), /answer: null/);
  assert.throws(
    () => check('background', [background('first', DARK), background('again', DARK), ...pressed(character(']')), ...keys]),
    /keys that arrived/);

  const options = { measured: UNANSWERED };
  check('background', [background('first', null, 201), background('again', null, 200), ...keys], options);
  assert.throws(
    () => check('background', [background('first', null, 201), background('again', null, 20), ...keys], options),
    /the wait without an answer/);
  assert.throws(
    () => check('background', [background('first', DARK), background('again', DARK), ...keys], options), /answer: #122738/);
});

test('tmux in control mode may answer black the first time', () => {
  const configuration = { terminal: 'iterm2', tmux: 'cc-stock' };
  const measured = { ...MEASURED, background_color: { answered: true, is_dark: false } };
  const light = { ...background('again', '#fafafa'), is_dark: false };
  const keys = pressed(character('b'), 'F(2)', character('q'));
  check('background', [background('first', '#000000'), light, ...keys], { configuration, measured });
});

test('a late answer comes once, after the wait', () => {
  const keys = pressed(character('b'), 'F(2)', character('q'));
  const late = background('late', DARK);
  check('background-late', [background('again', null, 200), late, ...keys]);
  assert.throws(() => check('background-late', [background('again', DARK), late, ...keys]), /no answer in time/);
  assert.throws(() => check('background-late', [background('again', null), late, late, ...keys]), /reported once/);
});
```

- [x] **Step 2: See them fail**

Run: `node --test "rig/xterm/test/unit/term_lab/*.test.mjs"`

Expected: FAIL, missing background scenarios, including ``TypeError: RUN_LISTS[scenarioName] is not a function``.

- [x] **Step 3: Runs that know what was measured**

In `rig/xterm/src/labs/term_lab/input_runs.mjs`, replace:

```js
/** The runs that read: pastes and typed keys. */
```

with:

```js
/** The runs that read and ask: pastes, typed keys, colors. */
```

In `rig/xterm/src/labs/term_lab/input_runs.mjs`, replace:

```js
  drain: 'Keys typed ahead are thrown away, and Ctrl+Q among them quits',
```

with:

```js
  drain: 'Keys typed ahead are thrown away, and Ctrl+Q among them quits',
  background: 'The background color, or nothing where the terminal does not answer',
  'background-typing': 'Keys typed while waiting for the color arrive in order',
  'background-late': 'A late answer is swallowed and still reported',
```

In `rig/xterm/src/labs/term_lab/input_runs.mjs`, replace:

```js

export const INPUT_RUN_LISTS = Object.freeze({
```

with:

```js

/** Waits for as long as it takes where an answer is known to come. */
const waitForAnswer = (measured, milliseconds) => (
  measured.background_color.answered ? ['--background-wait', String(milliseconds)] : []);

const BACKGROUND_RUN_LISTS = Object.freeze({
  background: (configuration, measured) => [createRun('background', {
    args: ['--ask-background', ...waitForAnswer(measured, 10_000)],
    steps: [createPressStep('b', { kind: 'background', phase: 'again' }), FENCE, createPressStep('q')],
  })],
  'background-typing': () => [createRun('background-typing', {
    args: ['--background-wait', '2000'],
    steps: [
      { action: 'hold-background', value: 500 },
      createPressStep('b', { kind: 'background_query', phase: 'again' }),
      type('fgh'), createPressStep('Escape', { kind: 'event', event: { code: 'Esc' } }), FENCE, createPressStep('q'),
    ],
  })],
  'background-late': () => [createRun('background-late', {
    steps: [
      { action: 'hold-background', value: 500 },
      createPressStep('b', { kind: 'background', phase: 'late' }), FENCE, createPressStep('q'),
    ],
  })],
});

export const INPUT_RUN_LISTS = Object.freeze({
```

In `rig/xterm/src/labs/term_lab/input_runs.mjs`, replace:

```js
  drain: listDrainRuns,
```

with:

```js
  drain: listDrainRuns,
  ...BACKGROUND_RUN_LISTS,
```

In `rig/xterm/src/labs/term_lab/runs.mjs`, replace:

```js
  paste: { terminals: ['xterm', 'iterm2'] },
```

with:

```js
  paste: { terminals: ['xterm', 'iterm2'] },
  // Only the browser's terminal can be told to answer late.
  'background-late': { terminals: ['xterm'], tmux: ['none'], platforms: ['linux', 'macos'] },
```

In `rig/xterm/src/labs/term_lab/runs.mjs`, replace:

```js
/**
 * Lists the runs of a scenario in a `{ terminal, platform, tmux }`
 * configuration, for `runTermScenario` and `runTermLabCli`.
 */
export function listRuns(scenarioName, configuration) {
  return RUN_LISTS[scenarioName](configuration);
```

with:

```js
/**
 * Lists the runs of a scenario in a `{ terminal, platform, tmux }` configuration
 * whose terminal was measured to give the answers in `measured`.
 */
export function listRuns(scenarioName, configuration, measured) {
  return RUN_LISTS[scenarioName](configuration, measured);
```

In `rig/xterm/src/labs/term_lab/run_scenario.mjs`, replace:

```js
  for (const run of listRuns(scenarioName, configuration)) {
```

with:

```js
  for (const run of listRuns(scenarioName, configuration, measured)) {
```

In `rig/xterm/src/labs/term_lab/cli.mjs`, replace:

```js
The configuration has 'terminal', 'platform' and 'tmux'. The evidence file has
'run', 'records', 'looks', 'exitCode', 'configuration' and 'measured'.
```

with:

```js
The configuration has 'terminal', 'platform', 'tmux' and 'measured', the answers
that terminal was measured to give. The evidence file has 'run', 'records',
'looks', 'exitCode', 'configuration' and 'measured'.
```

In `rig/xterm/src/labs/term_lab/cli.mjs`, replace:

```js
    const runs = listRuns(scenarioName, JSON.parse(configurationJsonOrEvidencePath));
```

with:

```js
    const { measured, ...configuration } = JSON.parse(configurationJsonOrEvidencePath);
    const runs = listRuns(scenarioName, configuration, measured);
```

- [x] **Step 4: What must hold, and an answer held back**

In `rig/xterm/src/labs/term_lab/input_checks.mjs`, replace:

```js
/** What the runs that read assert over their evidence. */
```

with:

```js
/** What the runs that read and ask assert over their evidence. */
```

In `rig/xterm/src/labs/term_lab/input_checks.mjs`, replace:

```js
import { listEvents, getRecordsOfKind } from './records.mjs';

const KEY_CODES = Object.freeze({ F2: 'F(2)', 'Control+q': "Char('q')" });
```

with:

```js
import { matchesPattern } from './evidence.mjs';
import { listEvents, getRecordsOfKind } from './records.mjs';

const KEY_CODES = Object.freeze({ F2: 'F(2)', Escape: 'Esc', 'Control+q': "Char('q')" });
```

In `rig/xterm/src/labs/term_lab/input_checks.mjs`, replace:

```js

export const INPUT_CHECKS = Object.freeze({
```

with:

```js

/** The answer to one question, also when it came after the wait. */
function findAnswer(records, phase) {
  const index = records.findIndex((record) => matchesPattern(record, { kind: 'background', phase }));
  const answer = records[index];
  const late = records.slice(index).find((record) => matchesPattern(record, { kind: 'background', phase: 'late' }));
  return answer.color === null && late ? { ...answer, color: late.color, is_dark: late.is_dark } : answer;
}

function checkAnswer(answer, measured) {
  const expected = measured.background_color;
  assert.equal(answer.color !== null, expected.answered, `the terminal's answer: ${answer.color}`);
  assert.equal(answer.is_dark, expected.is_dark, 'dark or light');
}

function checkBackground(run, { records, measured, configuration }) {
  // While it attaches, tmux in control mode may answer black.
  const isFirstCertain = !configuration.tmux.startsWith('cc');
  for (const phase of isFirstCertain ? ['first', 'again'] : ['again']) {
    const answer = findAnswer(records, phase);
    checkAnswer(answer, measured);
    if (answer.color === null) assert.ok(answer.waited_ms >= 200, 'the wait without an answer');
  }
  checkKeys(records, listSentCodes(run));
}

function checkBackgroundLate(run, { records, measured }) {
  const [answer, late, ...others] = getRecordsOfKind(records, 'background');
  assert.deepEqual([answer.phase, answer.color], ['again', null], 'no answer in time');
  assert.equal(late.phase, 'late');
  checkAnswer(late, measured);
  assert.equal(others.length, 0, 'the late answer is reported once');
  checkKeys(records, listSentCodes(run));
}

export const INPUT_CHECKS = Object.freeze({
```

In `rig/xterm/src/labs/term_lab/input_checks.mjs`, replace:

```js
  drain: checkDrain,
```

with:

```js
  drain: checkDrain,
  background: checkBackground,
  'background-typing': (run, { records, measured }) => {
    checkAnswer(findAnswer(records, 'again'), measured);
    checkKeys(records, listSentCodes(run));
  },
  'background-late': checkBackgroundLate,
```

In `rig/xterm/src/labs/term_lab/xterm_driver.mjs`, replace:

```js
    paste: ({ value }) => bridge.pasteText(value),
```

with:

```js
    paste: ({ value }) => bridge.pasteText(value),
    'hold-background': ({ value }) => bridge.holdBackgroundReply(value),
```

- [x] **Step 5: See them pass, and see the laboratory fail**

Run: `node --test "rig/xterm/test/unit/term_lab/*.test.mjs"`

Expected: PASS, including the background checks and all earlier scenarios.

Run: `just xterm term_lab background`

Expected: FAIL with `Process exited before writing ready sentinel`, because the laboratory does not know `--ask-background`.

- [x] **Step 6: Ask before the first frame, and again with `b`**

In `crates/avandar-tui-term/examples/term_lab/args.rs`, replace:

```rust
Input options:
```

with:

```rust
Input options:
  --ask-background            Ask for the background color before the first frame
  --background-wait <ms>      How long to wait for the answer (default: 200)
```

In `crates/avandar-tui-term/examples/term_lab/args.rs`, replace:

```rust
  F2  Write a fence to the log
```

with:

```rust
  F2  Write a fence to the log     b   Ask for the background again
```

In `crates/avandar-tui-term/examples/term_lab/args/input.rs`, replace:

```rust
//! The options that change how the laboratory reads.
```

with:

```rust
//! The options that change how the laboratory reads and asks.
```

In `crates/avandar-tui-term/examples/term_lab/args/input.rs`, replace:

```rust
use avandar_tui_term::input::InputSettings;

/// How the laboratory reads.
#[derive(Debug, Clone, Default)]
pub struct InputOptions {
```

with:

```rust
use avandar_tui_term::colors::BackgroundSettings;
use avandar_tui_term::input::InputSettings;

/// How much longer than its own wait the laboratory listens for a late answer,
/// so that a busy machine loses none.
const LATE_ANSWER_WINDOW: Duration = Duration::from_secs(10);

/// How the laboratory reads and asks.
#[derive(Debug, Clone, Default)]
pub struct InputOptions {
    pub should_ask_background: bool,
    background_wait: Option<Duration>,
```

In `crates/avandar-tui-term/examples/term_lab/args/input.rs`, replace:

```rust
        ["--paste-gap", "--drain-after"].contains(&flag)
```

with:

```rust
        ["--background-wait", "--paste-gap", "--drain-after"].contains(&flag)
```

In `crates/avandar-tui-term/examples/term_lab/args/input.rs`, replace:

```rust
        match flag {
```

with:

```rust
        match flag {
            "--ask-background" => self.should_ask_background = true,
            "--background-wait" => self.background_wait = Some(read_milliseconds(value)?),
```

In `crates/avandar-tui-term/examples/term_lab/args/input.rs`, replace:

```rust
        Ok(true)
```

with:

```rust
        Ok(true)
    }

    pub fn create_background_settings(&self) -> BackgroundSettings {
        let mut settings = BackgroundSettings::default();
        settings.wait = self.background_wait.unwrap_or(settings.wait);
        settings.listen_window = settings.wait + LATE_ANSWER_WINDOW;
        settings
```

In `crates/avandar-tui-term/examples/term_lab/record.rs`, replace:

```rust

use avandar_tui_term::guard::{GuardReport, SkipReason};
```

with:

```rust

use avandar_tui_term::colors::BackgroundColor;
use avandar_tui_term::guard::{GuardReport, SkipReason};
```

In `crates/avandar-tui-term/examples/term_lab/record.rs`, replace:

```rust

/// A panic that the toolkit kept for the app.
```

with:

```rust

/// The background a question of `phase` brought, or a late answer.
pub fn create_background_record(phase: &str, color: Option<BackgroundColor>) -> Value {
    json!({
        "kind": "background",
        "phase": phase,
        "color": color.map(|color| {
            format!("#{:02x}{:02x}{:02x}", color.red, color.green, color.blue)
        }),
        "is_dark": color.map(BackgroundColor::is_dark),
    })
}

/// A panic that the toolkit kept for the app.
```

In `crates/avandar-tui-term/examples/term_lab/interface.rs`, replace:

```rust
use super::record::{create_background_panic_record, create_event_record, create_guard_record};
```

with:

```rust
use super::record::{
    create_background_panic_record, create_background_record, create_event_record,
    create_guard_record,
};
```

In `crates/avandar-tui-term/examples/term_lab/interface.rs`, replace:

```rust
    };
    interface.draw(false)?;
```

with:

```rust
    };
    if options.input.should_ask_background {
        interface.ask_background("first")?;
    }
    interface.draw(false)?;
```

In `crates/avandar-tui-term/examples/term_lab/interface.rs`, replace:

```rust
        let event = self.reader.next_event(TICK)?;
```

with:

```rust
        let event = self.reader.next_event(TICK)?;
        if let Some(color) = self.reader.take_late_background() {
            self.log
                .record(create_background_record("late", Some(color)))?;
        }
```

In `crates/avandar-tui-term/examples/term_lab/interface.rs`, replace:

```rust
                KeyCode::F(2) => self.write_fence()?,
```

with:

```rust
                KeyCode::F(2) => self.write_fence()?,
                KeyCode::Char('b') => self.ask_background("again")?,
```

In `crates/avandar-tui-term/examples/term_lab/interface.rs`, replace:

```rust

    /// Waits until the keys to throw away were typed, as a busy app would, and
```

with:

```rust

    /// Asks the terminal, and logs what it said and how long that took.
    fn ask_background(&mut self, phase: &str) -> LabResult<()> {
        self.log
            .record(json!({"kind": "background_query", "phase": phase}))?;
        let mut writer = self.open_writer("background")?;
        let settings = self.options.input.create_background_settings();
        let started_at = Instant::now();
        let color = self.reader.request_background(&mut writer, &settings)?;
        let mut record = create_background_record(phase, color);
        record["waited_ms"] = json!(started_at.elapsed().as_millis());
        self.log.record(record)?;
        Ok(())
    }

    /// Waits until the keys to throw away were typed, as a busy app would, and
```

In `crates/avandar-tui-term/examples/term_lab/interface.rs`, replace:

```rust
        Ok(has_force_quit)
```

with:

```rust
        Ok(has_force_quit)
    }

    /// Another writer for the same screen, logged under a name of its own.
    fn open_writer(&self, name: &'static str) -> LabResult<LoggedWriter<TerminalOutput>> {
        let output = TerminalOutput::open(self.options.screen)?;
        Ok(LoggedWriter::new(
            output,
            self.options.should_log_output.then_some(name),
        ))
```

- [x] **Step 7: See the scenarios pass, without tmux and in it**

```sh
for scenario in background background-typing; do
  just xterm term_lab "$scenario"
  just xterm-tmux stock term_lab "$scenario"
  just xterm-tmux full term_lab "$scenario"
done
just xterm term_lab background-late
```

Expected: PASS, seven times.

- [x] **Step 8: Commit**

```sh
git add crates/avandar-tui-term rig/xterm
git commit -m "test(term): prove the background color in a real terminal"
```

### Task 8: Which ways to the clipboard there are

**Files:**

- Create: `crates/avandar-tui-term/src/clipboard.rs`, `crates/avandar-tui-term/src/clipboard/osc52.rs`, `crates/avandar-tui-term/src/clipboard/routes.rs`, `crates/avandar-tui-term/src/clipboard/report.rs`, `crates/avandar-tui-term/src/clipboard/tmux.rs`
- Modify: `crates/avandar-tui-term/src/lib.rs`
- Test: `crates/avandar-tui-term/src/clipboard/tests.rs`, and the test module in `osc52.rs`

- [x] **Step 1: The failing tests**

In `crates/avandar-tui-term/src/lib.rs`, replace:

```rust

pub mod colors;
```

with:

```rust

pub mod clipboard;
pub mod colors;
```

Create `crates/avandar-tui-term/src/clipboard.rs`:

```rust
mod osc52;
#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-term/src/clipboard/tests.rs`:

```rust
use std::ffi::OsString;

use super::*;
use crate::environment::{HostSystem, TerminalEnvironment};

const PLAIN: ClipboardRoute = ClipboardRoute::Osc52(Osc52Form::Plain);
const PASSTHROUGH: ClipboardRoute = ClipboardRoute::Osc52(Osc52Form::TmuxPassthrough);
const BOTH: ClipboardRoute = ClipboardRoute::Osc52(Osc52Form::PlainAndPassthrough);

/// An environment on `host` with these variables set.
fn create_environment(host: HostSystem, variables: &[&str]) -> TerminalEnvironment {
    let mut environment = TerminalEnvironment::from_lookup(|name| {
        let value = if name == "TERM" {
            "xterm-256color"
        } else {
            "set"
        };
        let is_set = name == "TERM" || variables.contains(&name);
        is_set.then(|| OsString::from(value))
    });
    environment.host = host;
    environment
}

fn choose(
    host: HostSystem,
    variables: &[&str],
    tmux: Option<TmuxClipboard>,
    preference: ClipboardPreference,
) -> Vec<ClipboardRoute> {
    choose_clipboard_routes(&create_environment(host, variables), tmux, preference).unwrap()
}

const HOSTS: [HostSystem; 5] = [
    HostSystem::MacOs,
    HostSystem::Linux,
    HostSystem::Wsl,
    HostSystem::Windows,
    HostSystem::OtherUnix,
];
const PREFERENCES: [ClipboardPreference; 2] = [
    ClipboardPreference::LocalTool,
    ClipboardPreference::TmuxRoute,
];

/// The tools of each host with both display servers.
fn list_tools(host: HostSystem) -> Vec<ClipboardRoute> {
    let linux_tools = [
        ClipboardRoute::WlCopy,
        ClipboardRoute::Xclip,
        ClipboardRoute::Xsel,
    ];
    match host {
        HostSystem::MacOs => vec![ClipboardRoute::Pbcopy],
        HostSystem::Windows => vec![ClipboardRoute::PowerShell],
        HostSystem::Wsl => [&[ClipboardRoute::PowerShell], linux_tools.as_slice()].concat(),
        HostSystem::Linux | HostSystem::OtherUnix => linux_tools.to_vec(),
    }
}

#[test]
fn a_local_session_tries_its_own_tools_and_then_the_terminal() {
    let displays = ["WAYLAND_DISPLAY", "DISPLAY"];
    for host in HOSTS {
        for preference in PREFERENCES {
            let mut expected_routes = list_tools(host);
            expected_routes.push(PLAIN);
            let routes = choose(host, &displays, None, preference);
            assert_eq!(routes, expected_routes, "{host:?} {preference:?}");
        }
    }
}

#[test]
fn a_linux_tool_needs_its_display_server() {
    let cases: [(&[&str], &[ClipboardRoute]); 3] = [
        (&[], &[PLAIN]),
        (&["WAYLAND_DISPLAY"], &[ClipboardRoute::WlCopy, PLAIN]),
        (
            &["DISPLAY"],
            &[ClipboardRoute::Xclip, ClipboardRoute::Xsel, PLAIN],
        ),
    ];
    for (variables, expected_routes) in cases {
        let preference = ClipboardPreference::LocalTool;
        let routes = choose(HostSystem::Linux, variables, None, preference);
        assert_eq!(routes, expected_routes, "{variables:?}");
    }
}

#[test]
fn inside_tmux_the_preference_decides_about_the_tools() {
    let variables = ["TMUX", "WAYLAND_DISPLAY", "DISPLAY"];
    for host in HOSTS {
        let mut expected_routes = list_tools(host);
        expected_routes.push(BOTH);
        let routes = choose(host, &variables, None, ClipboardPreference::LocalTool);
        assert_eq!(routes, expected_routes, "{host:?}");
        let routes = choose(host, &variables, None, ClipboardPreference::TmuxRoute);
        assert_eq!(routes, [BOTH], "{host:?}");
    }
}

#[test]
fn over_ssh_only_the_terminal_is_asked() {
    for host in HOSTS {
        for preference in PREFERENCES {
            let variables = ["SSH_TTY", "WAYLAND_DISPLAY", "DISPLAY"];
            assert_eq!(choose(host, &variables, None, preference), [PLAIN]);
            let variables = ["SSH_TTY", "TMUX", "DISPLAY"];
            assert_eq!(choose(host, &variables, None, preference), [BOTH]);
        }
    }
}

#[test]
fn the_form_follows_what_tmux_lets_through() {
    let tmux = TmuxClipboard::new();
    let cases = [
        (None, BOTH),
        (Some(tmux.with_set_clipboard_on(true)), PLAIN),
        (Some(tmux.with_passthrough_allowed(true)), PASSTHROUGH),
        (
            Some(
                tmux.with_passthrough_allowed(true)
                    .with_set_clipboard_on(true),
            ),
            BOTH,
        ),
        (Some(tmux.with_control_client(true)), PLAIN),
        (
            Some(
                tmux.with_control_client(true)
                    .with_passthrough_allowed(true),
            ),
            PASSTHROUGH,
        ),
    ];
    for (tmux, route) in cases {
        let variables = ["TMUX", "SSH_TTY"];
        let routes = choose(
            HostSystem::Linux,
            &variables,
            tmux,
            ClipboardPreference::default(),
        );
        assert_eq!(routes, [route], "{tmux:?}");
    }
}

#[test]
fn a_block_by_tmux_leaves_the_tools_and_is_an_error_without_one() {
    let blocked = Some(TmuxClipboard::new());
    let local = create_environment(HostSystem::MacOs, &["TMUX"]);
    let routes = choose_clipboard_routes(&local, blocked, ClipboardPreference::LocalTool);
    assert_eq!(routes.unwrap(), [ClipboardRoute::Pbcopy]);

    let remote = create_environment(HostSystem::MacOs, &["TMUX", "SSH_TTY"]);
    for (environment, preference) in [
        (&local, ClipboardPreference::TmuxRoute),
        (&remote, ClipboardPreference::LocalTool),
    ] {
        let error = choose_clipboard_routes(environment, blocked, preference).unwrap_err();
        let reason = NoRouteReason::BlockedByTmux;
        assert!(matches!(error, ClipboardError::NoRoute { reason: found } if found == reason));
    }
}

#[test]
fn a_dumb_terminal_is_never_asked() {
    let mut environment = create_environment(HostSystem::MacOs, &["TMUX"]);
    environment.term = Some("dumb".to_owned());
    let preference = ClipboardPreference::LocalTool;
    let routes = choose_clipboard_routes(&environment, None, preference).unwrap();
    assert_eq!(routes, [ClipboardRoute::Pbcopy]);

    environment.is_ssh = true;
    let error = choose_clipboard_routes(&environment, None, preference).unwrap_err();
    let reason = NoRouteReason::DumbTerminal;
    assert!(matches!(error, ClipboardError::NoRoute { reason: found } if found == reason));
}

#[test]
fn each_reason_reads_as_a_sentence() {
    let cases = [
        (
            NoRouteReason::DumbTerminal,
            "This terminal cannot set the clipboard",
        ),
        (
            NoRouteReason::BlockedByTmux,
            "tmux does not let an app set the clipboard",
        ),
    ];
    for (reason, text) in cases {
        assert_eq!(ClipboardError::NoRoute { reason }.to_string(), text);
    }
}
```

Create `crates/avandar-tui-term/src/clipboard/osc52.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_the_examples_of_its_standard() {
        let cases = [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
            ("é 界 🦀", "w6kg55WMIPCfpoA="),
        ];
        for (text, encoded) in cases {
            assert_eq!(encode_base64(text.as_bytes()), encoded, "{text}");
        }
    }

    #[test]
    fn each_form_has_its_exact_bytes() {
        let plain = "\x1b]52;c;Zm9v\x07";
        let passthrough = "\x1bPtmux;\x1b\x1b]52;c;Zm9v\x07\x1b\\";
        let cases = [
            (Osc52Form::Plain, plain.to_owned()),
            (Osc52Form::TmuxPassthrough, passthrough.to_owned()),
            (
                Osc52Form::PlainAndPassthrough,
                format!("{plain}{passthrough}"),
            ),
        ];
        for (form, bytes) in cases {
            assert_eq!(build_osc52("foo", form), bytes.as_bytes(), "{form:?}");
        }
    }
}
```

- [x] **Step 2: See them fail**

Run: `cargo test -p avandar-tui-term --all-features`

Expected: FAIL with ``cannot find function `choose_clipboard_routes` in this scope`` and ``cannot find function `build_osc52` in this scope``.

- [x] **Step 3: The escape sequence**

Replace all of `crates/avandar-tui-term/src/clipboard/osc52.rs` with:

```rust
//! The escape sequence that asks a terminal to set the clipboard.

/// How OSC 52 is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Osc52Form {
    /// The sequence itself.
    Plain,
    /// Wrapped so that tmux passes it on without reading it.
    TmuxPassthrough,
    /// Both, one after the other.
    PlainAndPassthrough,
}

/// The bytes that set the clipboard to `text`, with no size limit.
#[must_use]
pub fn build_osc52(text: &str, form: Osc52Form) -> Vec<u8> {
    let plain = format!("\x1b]52;c;{}\x07", encode_base64(text.as_bytes()));
    let passthrough = format!("\x1bPtmux;{}\x1b\\", plain.replace('\x1b', "\x1b\x1b"));
    match form {
        Osc52Form::Plain => plain,
        Osc52Form::TmuxPassthrough => passthrough,
        Osc52Form::PlainAndPassthrough => plain + &passthrough,
    }
    .into_bytes()
}

/// Standard Base64 with padding, as OSC 52 asks for.
pub(super) fn encode_base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let mut group = [0; 4];
        group[1..=chunk.len()].copy_from_slice(chunk);
        let group = u32::from_be_bytes(group);
        for position in 0..4 {
            text.push(if position <= chunk.len() {
                let index = (group >> (18 - 6 * position)) & 0x3f;
                char::from(ALPHABET[index as usize])
            } else {
                '='
            });
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_the_examples_of_its_standard() {
        let cases = [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
            ("é 界 🦀", "w6kg55WMIPCfpoA="),
        ];
        for (text, encoded) in cases {
            assert_eq!(encode_base64(text.as_bytes()), encoded, "{text}");
        }
    }

    #[test]
    fn each_form_has_its_exact_bytes() {
        let plain = "\x1b]52;c;Zm9v\x07";
        let passthrough = "\x1bPtmux;\x1b\x1b]52;c;Zm9v\x07\x1b\\";
        let cases = [
            (Osc52Form::Plain, plain.to_owned()),
            (Osc52Form::TmuxPassthrough, passthrough.to_owned()),
            (
                Osc52Form::PlainAndPassthrough,
                format!("{plain}{passthrough}"),
            ),
        ];
        for (form, bytes) in cases {
            assert_eq!(build_osc52("foo", form), bytes.as_bytes(), "{form:?}");
        }
    }
}
```

- [x] **Step 4: What tmux may say, and what a copy can end in**

Create `crates/avandar-tui-term/src/clipboard/tmux.rs`:

```rust
//! What tmux does with a clipboard sequence, as it says itself.

/// What tmux does with a clipboard sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct TmuxClipboard {
    /// `allow-passthrough` is `on` or `all`.
    pub is_passthrough_allowed: bool,
    /// `set-clipboard` is `on`. With `external` tmux ignores what an app inside
    /// sends.
    pub is_set_clipboard_on: bool,
    /// A client in control mode is attached, which is how iTerm2 shows tmux
    /// windows as its own. It gets every byte an app writes, whatever the two
    /// options say.
    pub has_control_client: bool,
}

impl TmuxClipboard {
    /// Neither option is on and no client is in control mode.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            is_passthrough_allowed: false,
            is_set_clipboard_on: false,
            has_control_client: false,
        }
    }

    /// The same with `allow-passthrough` as given.
    #[must_use]
    pub const fn with_passthrough_allowed(mut self, is_allowed: bool) -> Self {
        self.is_passthrough_allowed = is_allowed;
        self
    }

    /// The same with `set-clipboard` as given.
    #[must_use]
    pub const fn with_set_clipboard_on(mut self, is_on: bool) -> Self {
        self.is_set_clipboard_on = is_on;
        self
    }

    /// The same with or without a client in control mode.
    #[must_use]
    pub const fn with_control_client(mut self, has_control_client: bool) -> Self {
        self.has_control_client = has_control_client;
        self
    }
}

impl Default for TmuxClipboard {
    fn default() -> Self {
        Self::new()
    }
}
```

Create `crates/avandar-tui-term/src/clipboard/report.rs`:

```rust
//! What is known about a copy, and why one failed.

use std::error::Error;
use std::{fmt, io};

use super::ClipboardRoute;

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
    /// The route that worked.
    pub route: ClipboardRoute,
    /// What is known about it.
    pub delivery: CopyDelivery,
    /// Routes tried before this one.
    pub failures: Vec<RouteFailure>,
}

/// One route that did not work.
#[derive(Debug)]
#[non_exhaustive]
pub struct RouteFailure {
    /// The route.
    pub route: ClipboardRoute,
    /// Why it did not work.
    pub kind: RouteFailureKind,
}

/// Why a route did not work.
#[derive(Debug)]
#[non_exhaustive]
pub enum RouteFailureKind {
    /// There is no such program on this machine.
    NotInstalled,
    /// Starting the tool or writing the text failed.
    Failed {
        /// Why it failed.
        source: io::Error,
    },
    /// The tool ended with this code, or by a signal.
    Exit {
        /// `None` for a signal.
        code: Option<i32>,
    },
    /// The tool did not end in time, and was ended.
    TimedOut,
    /// The text is longer than OSC 52 may carry. Nothing was written.
    TooLarge {
        /// The length of the text.
        bytes: usize,
        /// The longest that is allowed.
        limit: usize,
    },
}

/// Why nothing was copied.
#[derive(Debug)]
#[non_exhaustive]
pub enum ClipboardError {
    /// No route can work here. Nothing was tried.
    NoRoute {
        /// Why not.
        reason: NoRouteReason,
    },
    /// Every route was tried, and none worked.
    AllRoutesFailed {
        /// One for each route, in order. Empty when there was no route.
        failures: Vec<RouteFailure>,
    },
}

/// Why no route can work.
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

impl fmt::Display for RouteFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} ", self.route.name())?;
        match &self.kind {
            RouteFailureKind::NotInstalled => formatter.write_str("is not installed"),
            RouteFailureKind::Failed { .. } => formatter.write_str("failed"),
            RouteFailureKind::Exit { code: Some(code) } => {
                write!(formatter, "ended with exit code {code}")
            }
            RouteFailureKind::Exit { code: None } => formatter.write_str("was ended by a signal"),
            RouteFailureKind::TimedOut => formatter.write_str("did not end in time"),
            RouteFailureKind::TooLarge { bytes, limit } => {
                write!(formatter, "takes {limit} bytes and the text has {bytes}")
            }
        }
    }
}

impl fmt::Display for ClipboardError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoRoute {
                reason: NoRouteReason::DumbTerminal,
            } => formatter.write_str("This terminal cannot set the clipboard"),
            Self::NoRoute {
                reason: NoRouteReason::BlockedByTmux,
            } => formatter.write_str("tmux does not let an app set the clipboard"),
            Self::AllRoutesFailed { failures } if failures.is_empty() => {
                formatter.write_str("There is no way to set the clipboard")
            }
            Self::AllRoutesFailed { failures } => {
                let failures: Vec<String> = failures.iter().map(ToString::to_string).collect();
                write!(
                    formatter,
                    "Could not set the clipboard: {}",
                    failures.join(", ")
                )
            }
        }
    }
}

impl Error for ClipboardError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        let Self::AllRoutesFailed { failures } = self else {
            return None;
        };
        failures.iter().find_map(|failure| match &failure.kind {
            RouteFailureKind::Failed { source } => Some(source as &(dyn Error + 'static)),
            _ => None,
        })
    }
}
```

- [x] **Step 5: The routes**

Create `crates/avandar-tui-term/src/clipboard/routes.rs`:

```rust
//! Which ways to the clipboard are worth trying, best first.

use super::{ClipboardError, NoRouteReason, Osc52Form, TmuxClipboard};
use crate::environment::{HostSystem, TerminalEnvironment};

/// One way to set the clipboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ClipboardRoute {
    /// macOS's own tool.
    Pbcopy,
    /// The tool of wl-clipboard, for Wayland.
    WlCopy,
    /// For X11.
    Xclip,
    /// For X11.
    Xsel,
    /// Windows PowerShell, which WSL can start too.
    PowerShell,
    /// A sequence that asks the terminal, wherever it runs.
    Osc52(Osc52Form),
}

impl ClipboardRoute {
    /// What a person knows it by.
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Pbcopy => "pbcopy",
            Self::WlCopy => "wl-copy",
            Self::Xclip => "xclip",
            Self::Xsel => "xsel",
            Self::PowerShell => "powershell.exe",
            Self::Osc52(_) => "OSC 52",
        }
    }
}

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

/// The routes to try, best first. Never empty. Over SSH, OSC 52 only, whatever
/// the preference.
///
/// # Errors
///
/// [`ClipboardError::NoRoute`] with why nothing can work.
pub fn choose_clipboard_routes(
    environment: &TerminalEnvironment,
    tmux: Option<TmuxClipboard>,
    preference: ClipboardPreference,
) -> Result<Vec<ClipboardRoute>, ClipboardError> {
    let is_terminal_only =
        environment.is_ssh || (environment.is_tmux && preference == ClipboardPreference::TmuxRoute);
    let mut routes = if is_terminal_only {
        Vec::new()
    } else {
        list_local_tools(environment)
    };
    match choose_osc52_form(environment, tmux) {
        Ok(form) => routes.push(ClipboardRoute::Osc52(form)),
        Err(reason) if routes.is_empty() => return Err(ClipboardError::NoRoute { reason }),
        Err(_) => {}
    }
    Ok(routes)
}

/// The tools of the system the app runs on.
fn list_local_tools(environment: &TerminalEnvironment) -> Vec<ClipboardRoute> {
    match environment.host {
        HostSystem::MacOs => return vec![ClipboardRoute::Pbcopy],
        HostSystem::Windows => return vec![ClipboardRoute::PowerShell],
        HostSystem::Linux | HostSystem::Wsl | HostSystem::OtherUnix => {}
    }
    let mut tools = Vec::new();
    if environment.host == HostSystem::Wsl {
        tools.push(ClipboardRoute::PowerShell);
    }
    if environment.displays.has_wayland {
        tools.push(ClipboardRoute::WlCopy);
    }
    if environment.displays.has_x11 {
        tools.extend([ClipboardRoute::Xclip, ClipboardRoute::Xsel]);
    }
    tools
}

/// The form that tmux lets through, or why no form can work.
fn choose_osc52_form(
    environment: &TerminalEnvironment,
    tmux: Option<TmuxClipboard>,
) -> Result<Osc52Form, NoRouteReason> {
    if environment.is_dumb() {
        return Err(NoRouteReason::DumbTerminal);
    }
    if !environment.is_tmux {
        return Ok(Osc52Form::Plain);
    }
    // No answer is not a block.
    let Some(tmux) = tmux else {
        return Ok(Osc52Form::PlainAndPassthrough);
    };
    match (tmux.is_passthrough_allowed, tmux.is_set_clipboard_on) {
        (true, true) => Ok(Osc52Form::PlainAndPassthrough),
        (true, false) => Ok(Osc52Form::TmuxPassthrough),
        (false, true) => Ok(Osc52Form::Plain),
        (false, false) if tmux.has_control_client => Ok(Osc52Form::Plain),
        (false, false) => Err(NoRouteReason::BlockedByTmux),
    }
}
```

Replace all of `crates/avandar-tui-term/src/clipboard.rs` with:

```rust
//! Copying to the clipboard, and what is known afterwards.

mod osc52;
mod report;
mod routes;
#[cfg(test)]
mod tests;
mod tmux;

pub use osc52::{Osc52Form, build_osc52};
pub use report::{
    ClipboardError, ClipboardReport, CopyDelivery, NoRouteReason, RouteFailure, RouteFailureKind,
};
pub use routes::{ClipboardPreference, ClipboardRoute, choose_clipboard_routes};
pub use tmux::TmuxClipboard;
```

- [x] **Step 6: See them pass**

Run: `cargo test -p avandar-tui-term --all-features`

Expected: PASS, 10 more unit tests and at least 5 documentation tests.

- [x] **Step 7: Commit**

```sh
git add crates/avandar-tui-term
git commit -m "feat(term): choose the ways to the clipboard worth trying"
```

### Task 9: Copying

**Files:**

- Create: `crates/avandar-tui-term/src/clipboard/tools.rs`
- Modify: `crates/avandar-tui-term/src/clipboard.rs`
- Test: `crates/avandar-tui-term/src/clipboard/tests.rs`, `crates/avandar-tui-term/src/clipboard/tests/stub_tools.rs`, `crates/avandar-tui-term/src/clipboard/tests/unix_tools.rs`

- [x] **Step 1: A program in the place of the tools, and the failing tests**

The program is the test program itself, told to run only `act_as_a_tool`.

Replace all of `crates/avandar-tui-term/src/clipboard/tests.rs` with:

```rust
use std::error::Error;
use std::ffi::OsString;

use super::*;
use crate::environment::{HostSystem, TerminalEnvironment};

mod stub_tools;
#[cfg(unix)]
mod unix_tools;

/// Longer than any tool here needs, on any machine.
const PATIENT: Duration = Duration::from_secs(60);

const PLAIN: ClipboardRoute = ClipboardRoute::Osc52(Osc52Form::Plain);
const PASSTHROUGH: ClipboardRoute = ClipboardRoute::Osc52(Osc52Form::TmuxPassthrough);
const BOTH: ClipboardRoute = ClipboardRoute::Osc52(Osc52Form::PlainAndPassthrough);

/// Far more than a pipe holds, so that a tool has to read it.
fn create_long_text() -> String {
    "é 界 🦀\n".repeat(50_000)
}

/// An environment on `host` with these variables set.
fn create_environment(host: HostSystem, variables: &[&str]) -> TerminalEnvironment {
    let mut environment = TerminalEnvironment::from_lookup(|name| {
        let value = if name == "TERM" {
            "xterm-256color"
        } else {
            "set"
        };
        let is_set = name == "TERM" || variables.contains(&name);
        is_set.then(|| OsString::from(value))
    });
    environment.host = host;
    environment
}

fn choose(
    host: HostSystem,
    variables: &[&str],
    tmux: Option<TmuxClipboard>,
    preference: ClipboardPreference,
) -> Vec<ClipboardRoute> {
    choose_clipboard_routes(&create_environment(host, variables), tmux, preference).unwrap()
}

const HOSTS: [HostSystem; 5] = [
    HostSystem::MacOs,
    HostSystem::Linux,
    HostSystem::Wsl,
    HostSystem::Windows,
    HostSystem::OtherUnix,
];
const PREFERENCES: [ClipboardPreference; 2] = [
    ClipboardPreference::LocalTool,
    ClipboardPreference::TmuxRoute,
];

/// The tools of each host with both display servers.
fn list_tools(host: HostSystem) -> Vec<ClipboardRoute> {
    let linux_tools = [
        ClipboardRoute::WlCopy,
        ClipboardRoute::Xclip,
        ClipboardRoute::Xsel,
    ];
    match host {
        HostSystem::MacOs => vec![ClipboardRoute::Pbcopy],
        HostSystem::Windows => vec![ClipboardRoute::PowerShell],
        HostSystem::Wsl => [&[ClipboardRoute::PowerShell], linux_tools.as_slice()].concat(),
        HostSystem::Linux | HostSystem::OtherUnix => linux_tools.to_vec(),
    }
}

#[test]
fn a_local_session_tries_its_own_tools_and_then_the_terminal() {
    let displays = ["WAYLAND_DISPLAY", "DISPLAY"];
    for host in HOSTS {
        for preference in PREFERENCES {
            let mut expected_routes = list_tools(host);
            expected_routes.push(PLAIN);
            let routes = choose(host, &displays, None, preference);
            assert_eq!(routes, expected_routes, "{host:?} {preference:?}");
        }
    }
}

#[test]
fn a_linux_tool_needs_its_display_server() {
    let cases: [(&[&str], &[ClipboardRoute]); 3] = [
        (&[], &[PLAIN]),
        (&["WAYLAND_DISPLAY"], &[ClipboardRoute::WlCopy, PLAIN]),
        (
            &["DISPLAY"],
            &[ClipboardRoute::Xclip, ClipboardRoute::Xsel, PLAIN],
        ),
    ];
    for (variables, expected_routes) in cases {
        let preference = ClipboardPreference::LocalTool;
        let routes = choose(HostSystem::Linux, variables, None, preference);
        assert_eq!(routes, expected_routes, "{variables:?}");
    }
}

#[test]
fn inside_tmux_the_preference_decides_about_the_tools() {
    let variables = ["TMUX", "WAYLAND_DISPLAY", "DISPLAY"];
    for host in HOSTS {
        let mut expected_routes = list_tools(host);
        expected_routes.push(BOTH);
        let routes = choose(host, &variables, None, ClipboardPreference::LocalTool);
        assert_eq!(routes, expected_routes, "{host:?}");
        let routes = choose(host, &variables, None, ClipboardPreference::TmuxRoute);
        assert_eq!(routes, [BOTH], "{host:?}");
    }
}

#[test]
fn over_ssh_only_the_terminal_is_asked() {
    for host in HOSTS {
        for preference in PREFERENCES {
            let variables = ["SSH_TTY", "WAYLAND_DISPLAY", "DISPLAY"];
            assert_eq!(choose(host, &variables, None, preference), [PLAIN]);
            let variables = ["SSH_TTY", "TMUX", "DISPLAY"];
            assert_eq!(choose(host, &variables, None, preference), [BOTH]);
        }
    }
}

#[test]
fn the_form_follows_what_tmux_lets_through() {
    let tmux = TmuxClipboard::new();
    let cases = [
        (None, BOTH),
        (Some(tmux.with_set_clipboard_on(true)), PLAIN),
        (Some(tmux.with_passthrough_allowed(true)), PASSTHROUGH),
        (
            Some(
                tmux.with_passthrough_allowed(true)
                    .with_set_clipboard_on(true),
            ),
            BOTH,
        ),
        (Some(tmux.with_control_client(true)), PLAIN),
        (
            Some(
                tmux.with_control_client(true)
                    .with_passthrough_allowed(true),
            ),
            PASSTHROUGH,
        ),
    ];
    for (tmux, route) in cases {
        let variables = ["TMUX", "SSH_TTY"];
        let routes = choose(
            HostSystem::Linux,
            &variables,
            tmux,
            ClipboardPreference::default(),
        );
        assert_eq!(routes, [route], "{tmux:?}");
    }
}

#[test]
fn a_block_by_tmux_leaves_the_tools_and_is_an_error_without_one() {
    let blocked = Some(TmuxClipboard::new());
    let local = create_environment(HostSystem::MacOs, &["TMUX"]);
    let routes = choose_clipboard_routes(&local, blocked, ClipboardPreference::LocalTool);
    assert_eq!(routes.unwrap(), [ClipboardRoute::Pbcopy]);

    let remote = create_environment(HostSystem::MacOs, &["TMUX", "SSH_TTY"]);
    for (environment, preference) in [
        (&local, ClipboardPreference::TmuxRoute),
        (&remote, ClipboardPreference::LocalTool),
    ] {
        let error = choose_clipboard_routes(environment, blocked, preference).unwrap_err();
        let reason = NoRouteReason::BlockedByTmux;
        assert!(matches!(error, ClipboardError::NoRoute { reason: found } if found == reason));
    }
}

#[test]
fn a_dumb_terminal_is_never_asked() {
    let mut environment = create_environment(HostSystem::MacOs, &["TMUX"]);
    environment.term = Some("dumb".to_owned());
    let preference = ClipboardPreference::LocalTool;
    let routes = choose_clipboard_routes(&environment, None, preference).unwrap();
    assert_eq!(routes, [ClipboardRoute::Pbcopy]);

    environment.is_ssh = true;
    let error = choose_clipboard_routes(&environment, None, preference).unwrap_err();
    let reason = NoRouteReason::DumbTerminal;
    assert!(matches!(error, ClipboardError::NoRoute { reason: found } if found == reason));
}

#[test]
fn the_limit_is_exact_and_nothing_is_written_over_it() {
    let settings = ClipboardSettings::default();
    let text = "x".repeat(74_000);
    for route in [PLAIN, PASSTHROUGH, BOTH] {
        let mut output = Vec::new();
        let report = copy_to_clipboard(&text, &[route], &mut output, &settings).unwrap();
        assert_eq!(report.route, route);
        assert_eq!(report.delivery, CopyDelivery::SentUnconfirmed);
        assert!(output.len() > text.len());

        let mut output = Vec::new();
        let longer_text = format!("{text}x");
        let error = copy_to_clipboard(&longer_text, &[route], &mut output, &settings);
        assert_eq!(
            error.unwrap_err().to_string(),
            "Could not set the clipboard: OSC 52 takes 74000 bytes and the text has 74001"
        );
        assert_eq!(output, b"");
    }
}

#[test]
fn a_terminal_that_cannot_be_written_is_a_failure_with_its_cause() {
    let mut full_output: &mut [u8] = &mut [];
    let settings = ClipboardSettings::default();
    let error = copy_to_clipboard("text", &[PLAIN], &mut full_output, &settings).unwrap_err();
    assert!(error.source().is_some());
    assert_eq!(
        error.to_string(),
        "Could not set the clipboard: OSC 52 failed"
    );
}

#[test]
fn no_route_at_all_is_an_error_without_failures() {
    let settings = ClipboardSettings::default();
    let error = copy_to_clipboard("text", &[], &mut Vec::new(), &settings).unwrap_err();
    assert!(matches!(&error, ClipboardError::AllRoutesFailed { failures } if failures.is_empty()));
    assert_eq!(error.to_string(), "There is no way to set the clipboard");
}

#[test]
fn each_reason_reads_as_a_sentence() {
    let cases = [
        (
            NoRouteReason::DumbTerminal,
            "This terminal cannot set the clipboard",
        ),
        (
            NoRouteReason::BlockedByTmux,
            "tmux does not let an app set the clipboard",
        ),
    ];
    for (reason, text) in cases {
        assert_eq!(ClipboardError::NoRoute { reason }.to_string(), text);
    }
}
```

Create `crates/avandar-tui-term/src/clipboard/tests/stub_tools.rs`:

```rust
//! Programs in the place of the system's tools, so that no test touches the
//! clipboard of the machine it runs on. The program is this one, told to run
//! nothing but [`act_as_a_tool`].

use std::io::Read;
use std::process::Command;
use std::{env, thread};

use super::*;
use tools::{Encoding, Tool, find_tool};

const BEHAVIOR_VARIABLE: &str = "AVANDAR_TUI_TERM_STUB_TOOL";

/// What a stub does with the text.
#[derive(Clone, Copy)]
enum Behavior {
    /// Reads all of it, and succeeds if it has this many bytes.
    ReadsAll(usize),
    /// Reads all of it, and succeeds if these are its bytes.
    ReadsExactly(&'static str),
    ReadsAllAndFails,
    /// Reads nothing and ends without an error.
    ReadsNothing,
    /// Reads nothing and stays.
    NeverEnds,
}

/// No test in an ordinary run. In a stub it never returns.
#[test]
fn act_as_a_tool() {
    let Ok(behavior) = env::var(BEHAVIOR_VARIABLE) else {
        return;
    };
    let read_length = || {
        let mut bytes = Vec::new();
        io::stdin()
            .read_to_end(&mut bytes)
            .map_or(0, |_| bytes.len())
    };
    let exit_code = match behavior.as_str() {
        "nothing" => 0,
        "stay" => loop {
            thread::park();
        },
        "fail" => {
            read_length();
            3
        }
        expected => match expected.strip_prefix('=') {
            Some(expected) => {
                let mut bytes = Vec::new();
                let is_read = io::stdin().read_to_end(&mut bytes).is_ok();
                i32::from(!is_read || bytes != expected.as_bytes())
            }
            None => i32::from(expected != read_length().to_string()),
        },
    };
    std::process::exit(exit_code);
}

fn create_stub(behavior: Behavior) -> Tool {
    Tool::new(create_stub_command(behavior), Encoding::Utf8)
}

fn create_stub_command(behavior: Behavior) -> Command {
    let mut command = Command::new(env::current_exe().unwrap());
    let behavior = match behavior {
        Behavior::ReadsAll(length) => length.to_string(),
        Behavior::ReadsExactly(bytes) => format!("={bytes}"),
        Behavior::ReadsAllAndFails => "fail".to_owned(),
        Behavior::ReadsNothing => "nothing".to_owned(),
        Behavior::NeverEnds => "stay".to_owned(),
    };
    command
        .args(["--exact", "clipboard::tests::stub_tools::act_as_a_tool"])
        .env(BEHAVIOR_VARIABLE, behavior);
    command
}

/// The PowerShell tool as it is, with a stub in the place of its program.
fn create_powershell_stub(behavior: Behavior) -> Tool {
    let tool = find_tool(ClipboardRoute::PowerShell).unwrap();
    tool.with_command(create_stub_command(behavior))
}

/// Copies `text` with a stub in the place of `pbcopy`, and OSC 52 after it.
fn copy_with_stub(behavior: Behavior, text: &str, timeout: Duration) -> (ClipboardReport, Vec<u8>) {
    let settings = ClipboardSettings {
        command_timeout: timeout,
        max_osc52_bytes: usize::MAX,
    };
    let mut output = Vec::new();
    let routes = [ClipboardRoute::Pbcopy, PLAIN];
    let find_tool = |_| Some(create_stub(behavior));
    let report = copy_with_tools(text, &routes, &mut output, &settings, find_tool).unwrap();
    (report, output)
}

#[test]
fn a_tool_gets_the_whole_text_and_confirms_it() {
    let text = create_long_text();
    let (report, output) = copy_with_stub(Behavior::ReadsAll(text.len()), &text, PATIENT);
    assert_eq!(report.route, ClipboardRoute::Pbcopy);
    assert_eq!(report.delivery, CopyDelivery::Confirmed);
    assert!(report.failures.is_empty());
    assert_eq!(output, b"", "nothing is written after a confirmed copy");
}

#[test]
fn a_timeout_too_long_to_add_to_the_clock_is_no_limit() {
    let (report, _) = copy_with_stub(Behavior::ReadsAll(4), "text", Duration::MAX);
    assert_eq!(report.delivery, CopyDelivery::Confirmed);
}

#[test]
fn every_failure_goes_on_to_the_next_route_and_is_listed() {
    let cases = [
        (
            Behavior::ReadsAllAndFails,
            PATIENT,
            "pbcopy ended with exit code 3",
        ),
        (Behavior::ReadsNothing, PATIENT, "pbcopy failed"),
        (
            Behavior::NeverEnds,
            Duration::from_millis(50),
            "pbcopy did not end in time",
        ),
    ];
    let text = create_long_text();
    for (behavior, timeout, message) in cases {
        let (report, output) = copy_with_stub(behavior, &text, timeout);
        assert_eq!(report.route, PLAIN, "{message}");
        assert_eq!(report.delivery, CopyDelivery::SentUnconfirmed);
        let messages: Vec<_> = report.failures.iter().map(ToString::to_string).collect();
        assert_eq!(messages, [message]);
        assert_eq!(output, build_osc52(&text, Osc52Form::Plain));
    }
}

#[test]
fn a_tool_that_is_not_there_is_not_installed() {
    let find_tool = |_| {
        let command = Command::new("/nonexistent/avandar-tui-term-tool");
        Some(Tool::new(command, Encoding::Utf8))
    };
    let routes = [ClipboardRoute::Xclip, ClipboardRoute::Xsel];
    let settings = ClipboardSettings::default();
    let result = copy_with_tools("text", &routes, &mut Vec::new(), &settings, find_tool);
    assert_eq!(
        result.unwrap_err().to_string(),
        "Could not set the clipboard: xclip is not installed, xsel is not installed"
    );
}

#[test]
fn nothing_a_report_or_an_error_prints_shows_the_text() {
    let marker = "a secret";
    let text = marker.repeat(20_000);
    let (report, _) = copy_with_stub(Behavior::ReadsNothing, &text, PATIENT);
    let error = ClipboardError::AllRoutesFailed {
        failures: report.failures,
    };
    let report = ClipboardReport {
        route: PLAIN,
        delivery: report.delivery,
        failures: Vec::new(),
    };
    for printed in [
        format!("{report:?}"),
        format!("{error:?}"),
        error.to_string(),
    ] {
        assert!(!printed.contains(marker), "{printed}");
    }
}

fn create_patient_settings(timeout: Duration) -> ClipboardSettings {
    ClipboardSettings {
        command_timeout: timeout,
        max_osc52_bytes: usize::MAX,
    }
}

fn list_messages(failures: &[RouteFailure]) -> Vec<String> {
    failures.iter().map(ToString::to_string).collect()
}

#[test]
fn powershell_is_started_with_a_fixed_command_and_no_module_path() {
    let tool = find_tool(ClipboardRoute::PowerShell).unwrap();
    let command = tool.command();
    assert_eq!(command.get_program(), "powershell.exe");
    let arguments: Vec<_> = command.get_args().collect();
    let script = "$ErrorActionPreference = 'Stop'; try { Set-Clipboard -Value \
        ([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String([Console]::In.ReadToEnd()))) \
        } catch { exit 1 }";
    assert_eq!(
        arguments,
        ["-NoProfile", "-NonInteractive", "-Command", script]
    );
    // Only the child goes without it.
    let variables: Vec<_> = command.get_envs().collect();
    assert_eq!(variables, [("PSModulePath".as_ref(), None)]);
}

#[test]
fn powershell_gets_the_unchanged_text_as_base64_and_nothing_else() {
    let text = "\u{feff}say \"é 界 🦀\"\r\n'x' $(Get-Date) `n %PATH%\n\n";
    let find_tool = |_| Some(create_powershell_stub(Behavior::ReadsExactly("77u/c2F5ICLDqSDnlYwg8J+mgCINCid4JyAkKEdldC1EYXRlKSBgbiAlUEFUSCUKCg==")));
    let routes = [ClipboardRoute::PowerShell];
    let settings = create_patient_settings(PATIENT);
    let report = copy_with_tools(text, &routes, &mut Vec::new(), &settings, find_tool).unwrap();
    assert_eq!(report.delivery, CopyDelivery::Confirmed);
}

#[test]
fn a_nul_character_fails_powershell_before_anything_is_started_or_written() {
    let find_tool = |_| {
        let tool = find_tool(ClipboardRoute::PowerShell).unwrap();
        // Starting this would say that it is not installed.
        Some(tool.with_command(Command::new("/nonexistent/avandar-tui-term-tool")))
    };
    let routes = [ClipboardRoute::PowerShell, PLAIN];
    let settings = create_patient_settings(PATIENT);
    let mut output = Vec::new();
    let report = copy_with_tools("a\0b", &routes, &mut output, &settings, find_tool).unwrap();
    assert_eq!(report.route, PLAIN);
    assert_eq!(list_messages(&report.failures), ["powershell.exe failed"]);
    assert!(matches!(
        &report.failures[0].kind,
        RouteFailureKind::Failed { source } if source.kind() == io::ErrorKind::InvalidData
    ));
    assert_eq!(output, build_osc52("a\0b", Osc52Form::Plain));
}

#[test]
fn a_powershell_that_fails_falls_through_to_the_terminal() {
    let cases = [
        (
            Behavior::ReadsAllAndFails,
            PATIENT,
            "powershell.exe ended with exit code 3",
        ),
        (Behavior::ReadsNothing, PATIENT, "powershell.exe failed"),
        (
            Behavior::NeverEnds,
            Duration::from_millis(50),
            "powershell.exe did not end in time",
        ),
    ];
    let text = create_long_text();
    for (behavior, timeout, message) in cases {
        let find_tool = |_| Some(create_powershell_stub(behavior));
        let routes = choose(
            HostSystem::Windows,
            &[],
            None,
            ClipboardPreference::LocalTool,
        );
        let settings = create_patient_settings(timeout);
        let report =
            copy_with_tools(&text, &routes, &mut Vec::new(), &settings, find_tool).unwrap();
        assert_eq!(report.route, PLAIN, "{message}");
        assert_eq!(report.delivery, CopyDelivery::SentUnconfirmed);
        assert_eq!(list_messages(&report.failures), [message]);
    }
}

#[test]
fn on_wsl_the_linux_tools_follow_a_powershell_that_is_not_there() {
    let find_tool = |route| match route {
        ClipboardRoute::PowerShell => None,
        ClipboardRoute::WlCopy => Some(create_stub(Behavior::ReadsAllAndFails)),
        _ => Some(create_stub(Behavior::ReadsAll(4))),
    };
    let displays = ["WAYLAND_DISPLAY", "DISPLAY"];
    let preference = ClipboardPreference::LocalTool;
    let routes = choose(HostSystem::Wsl, &displays, None, preference);
    let settings = create_patient_settings(PATIENT);
    let report = copy_with_tools("text", &routes, &mut Vec::new(), &settings, find_tool).unwrap();
    assert_eq!(report.route, ClipboardRoute::Xclip);
    assert_eq!(
        list_messages(&report.failures),
        [
            "powershell.exe is not installed",
            "wl-copy ended with exit code 3"
        ]
    );
}
```

Create `crates/avandar-tui-term/src/clipboard/tests/unix_tools.rs`:

```rust
//! What only a Unix tool does.

use std::process::Command;
use std::{env, fs, process};

use super::*;
use tools::{Encoding, Tool};

fn create_shell_command(script: &str) -> Command {
    let mut command = Command::new("/bin/sh");
    command.args(["-c", script]);
    command
}

#[test]
fn a_tool_that_a_signal_ends_has_no_exit_code() {
    let find_tool = |_| Some(Tool::new(create_shell_command("kill -9 $$"), Encoding::Utf8));
    let routes = [ClipboardRoute::WlCopy];
    let settings = ClipboardSettings {
        command_timeout: PATIENT,
        ..ClipboardSettings::default()
    };
    let result = copy_with_tools("text", &routes, &mut Vec::new(), &settings, find_tool);
    assert_eq!(
        result.unwrap_err().to_string(),
        "Could not set the clipboard: wl-copy was ended by a signal"
    );
}

#[test]
fn a_process_that_a_tool_leaves_behind_holds_nobody() {
    // As xclip does: it reads the text, and a copy of it stays with the output
    // streams it was given. This one stays until the file is gone.
    let path = env::temp_dir().join(format!("avandar-tui-term-{}", process::id()));
    fs::write(&path, "").unwrap();
    let find_tool = |_| {
        let script = "cat > /dev/null; while [ -e \"$MARKER\" ]; do sleep 0.05; done < /dev/null &";
        let mut command = create_shell_command(script);
        command.env("MARKER", &path);
        Some(Tool::new(command, Encoding::Utf8))
    };
    let settings = ClipboardSettings {
        command_timeout: PATIENT,
        ..ClipboardSettings::default()
    };
    let routes = [ClipboardRoute::Xclip];
    let text = create_long_text();
    let result = copy_with_tools(&text, &routes, &mut Vec::new(), &settings, find_tool);
    fs::remove_file(&path).unwrap();
    assert_eq!(result.unwrap().delivery, CopyDelivery::Confirmed);
}
```

- [x] **Step 2: See them fail**

Run: `cargo test -p avandar-tui-term --all-features`

Expected: FAIL with ``unresolved import `tools` `` and ``cannot find function `copy_to_clipboard` in this scope``.

- [x] **Step 3: The system's tools**

Create `crates/avandar-tui-term/src/clipboard/tools.rs`:

```rust
//! The system's clipboard tools: programs that read the text from their input.

use std::io::{self, ErrorKind, Write};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use super::osc52::encode_base64;
use super::{ClipboardRoute, RouteFailureKind};

/// How often a tool is looked at while it runs. The standard library has no
/// wait with a limit.
const LOOK_INTERVAL: Duration = Duration::from_millis(5);

/// Reads the base64 of UTF-8 text from its input, and makes that text, as one
/// value, the clipboard's. The text is never part of the command.
const POWERSHELL_SCRIPT: &str = "$ErrorActionPreference = 'Stop'; try { Set-Clipboard -Value \
    ([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String([Console]::In.ReadToEnd()))) \
    } catch { exit 1 }";

/// A program that sets the clipboard to what it reads.
pub(super) struct Tool {
    command: Command,
    encoding: Encoding,
}

/// The tool of a route. `None` for OSC 52, which needs none.
pub(super) fn find_tool(route: ClipboardRoute) -> Option<Tool> {
    let mut command = Command::new(route.name());
    match route {
        // Without a locale it reads the text as Mac OS Roman.
        ClipboardRoute::Pbcopy => command.env("LC_ALL", "en_US.UTF-8"),
        ClipboardRoute::WlCopy => &mut command,
        // Under PowerShell 7, its module path would keep 5.1 from loading
        // Set-Clipboard.
        ClipboardRoute::PowerShell => command
            .args(["-NoProfile", "-NonInteractive", "-Command", POWERSHELL_SCRIPT])
            .env_remove("PSModulePath"),
        ClipboardRoute::Xclip => command.args(["-selection", "clipboard", "-in"]),
        ClipboardRoute::Xsel => command.args(["--clipboard", "--input"]),
        ClipboardRoute::Osc52(_) => return None,
    };
    let encoding = if route == ClipboardRoute::PowerShell {
        Encoding::Base64
    } else {
        Encoding::Utf8
    };
    Some(Tool::new(command, encoding))
}

/// How a tool wants its text.
#[derive(Debug, Clone, Copy)]
pub(super) enum Encoding {
    Utf8,
    /// Base64, so that no code page between the app and PowerShell reads the
    /// text, which becomes one Windows text value.
    Base64,
}

impl Encoding {
    /// The bytes for the tool's input. A Windows text value ends at its first
    /// NUL, so a text with one is refused rather than cut short.
    fn encode(self, text: &str) -> io::Result<Vec<u8>> {
        match self {
            Self::Utf8 => Ok(text.as_bytes().to_vec()),
            Self::Base64 if text.contains('\0') => Err(io::Error::new(
                ErrorKind::InvalidData,
                "a Windows text value cannot hold a NUL character",
            )),
            Self::Base64 => Ok(encode_base64(text.as_bytes()).into_bytes()),
        }
    }
}

impl Tool {
    pub const fn new(command: Command, encoding: Encoding) -> Self {
        Self { command, encoding }
    }

    #[cfg(test)]
    pub const fn command(&self) -> &Command {
        &self.command
    }

    /// The same tool with another program in the place of its own.
    #[cfg(test)]
    pub fn with_command(mut self, command: Command) -> Self {
        self.command = command;
        self
    }

    /// Gives the tool `text`, and waits until it has ended.
    pub fn copy(mut self, text: &str, timeout: Duration) -> Result<(), RouteFailureKind> {
        // Before anything starts: a text that cannot be carried starts nothing.
        let input = self.encoding.encode(text).map_err(to_failure)?;
        // xclip leaves a process behind that would keep these streams open.
        let spawned = self
            .command
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        let mut child = spawned.map_err(to_failure)?;
        let started_at = Instant::now();
        let written = write_on_thread(&mut child, input)
            .inspect_err(|_| {
                // A tool that never gets its text is not left behind.
                let _ = child.kill();
                let _ = child.wait();
            })
            .map_err(to_failure)?;
        let status = wait_for_child(&mut child, timeout).map_err(to_failure)?;
        let status = status.ok_or(RouteFailureKind::TimedOut)?;
        if !status.success() {
            return Err(RouteFailureKind::Exit {
                code: status.code(),
            });
        }
        // A tool that ended well has to have taken all of it.
        written
            .recv_timeout(timeout.saturating_sub(started_at.elapsed()))
            .map_err(|_| RouteFailureKind::TimedOut)?
            .map_err(to_failure)
    }
}

fn to_failure(source: io::Error) -> RouteFailureKind {
    if source.kind() == ErrorKind::NotFound {
        RouteFailureKind::NotInstalled
    } else {
        RouteFailureKind::Failed { source }
    }
}

/// Writes from a thread of its own, because a tool that reads nothing would
/// hold the writer for as long as it runs.
fn write_on_thread(
    child: &mut Child,
    bytes: Vec<u8>,
) -> io::Result<mpsc::Receiver<io::Result<()>>> {
    let mut input = child
        .stdin
        .take()
        .ok_or_else(|| io::Error::other("the tool has no input"))?;
    let (sender, receiver) = mpsc::channel();
    thread::Builder::new()
        .name("clipboard".to_owned())
        .spawn(move || {
            let result = input.write_all(&bytes);
            // The end of the input is what tells the tool that this is all.
            drop(input);
            let _ = sender.send(result);
        })?;
    Ok(receiver)
}

/// Waits until `child` ends. After `timeout` it is ended and collected, and the
/// result is `None`.
pub(super) fn wait_for_child(
    child: &mut Child,
    timeout: Duration,
) -> io::Result<Option<ExitStatus>> {
    let started_at = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        let remaining = timeout.saturating_sub(started_at.elapsed());
        if remaining.is_zero() {
            child.kill()?;
            child.wait()?;
            return Ok(None);
        }
        thread::sleep(remaining.min(LOOK_INTERVAL));
    }
}
```

- [x] **Step 4: One route after another**

Replace all of `crates/avandar-tui-term/src/clipboard.rs` with:

```rust
//! Copying to the clipboard, and what is known afterwards.
//!
//! ```no_run
//! use avandar_tui_term::clipboard::{
//!     ClipboardPreference, ClipboardSettings, CopyDelivery, choose_clipboard_routes,
//!     copy_to_clipboard,
//! };
//! use avandar_tui_term::environment::TerminalEnvironment;
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let environment = TerminalEnvironment::detect();
//! let routes = choose_clipboard_routes(&environment, None, ClipboardPreference::default())?;
//! let settings = ClipboardSettings::default();
//! let report = copy_to_clipboard("text", &routes, &mut std::io::stdout(), &settings)?;
//! println!("{}", match report.delivery {
//!     CopyDelivery::Confirmed => "copied",
//!     CopyDelivery::SentUnconfirmed => "sent to the terminal, not confirmed",
//! });
//! # Ok(())
//! # }
//! ```

use std::io::{self, Write};
use std::time::Duration;

mod osc52;
mod report;
mod routes;
#[cfg(test)]
mod tests;
mod tmux;
mod tools;

pub use osc52::{Osc52Form, build_osc52};
pub use report::{
    ClipboardError, ClipboardReport, CopyDelivery, NoRouteReason, RouteFailure, RouteFailureKind,
};
pub use routes::{ClipboardPreference, ClipboardRoute, choose_clipboard_routes};
pub use tmux::TmuxClipboard;

use tools::Tool;

/// The limits of one copy.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ClipboardSettings {
    /// How long one tool may take before it is ended. 2 s.
    pub command_timeout: Duration,
    /// The most text OSC 52 carries, before encoding. 74,000 bytes.
    pub max_osc52_bytes: usize,
}

impl Default for ClipboardSettings {
    fn default() -> Self {
        Self {
            command_timeout: Duration::from_secs(2),
            max_osc52_bytes: 74_000,
        }
    }
}

/// Tries `routes` in order until a tool confirms the copy or an OSC 52 sequence
/// has been written.
///
/// `writer` is the terminal, used only by OSC 52. Blocks for at most
/// `command_timeout` per tool. Text over `max_osc52_bytes` is refused for an
/// OSC 52 route before its first byte is written.
///
/// # Errors
///
/// [`ClipboardError::AllRoutesFailed`] with every failure, in order.
pub fn copy_to_clipboard(
    text: &str,
    routes: &[ClipboardRoute],
    writer: &mut impl Write,
    settings: &ClipboardSettings,
) -> Result<ClipboardReport, ClipboardError> {
    copy_with_tools(text, routes, writer, settings, tools::find_tool)
}

/// The same over any set of tools.
fn copy_with_tools(
    text: &str,
    routes: &[ClipboardRoute],
    writer: &mut impl Write,
    settings: &ClipboardSettings,
    find_tool: impl Fn(ClipboardRoute) -> Option<Tool>,
) -> Result<ClipboardReport, ClipboardError> {
    let mut failures = Vec::new();
    for &route in routes {
        let result = match (route, find_tool(route)) {
            (ClipboardRoute::Osc52(form), _) => {
                write_osc52(text, form, writer, settings).map(|()| CopyDelivery::SentUnconfirmed)
            }
            (_, Some(tool)) => tool
                .copy(text, settings.command_timeout)
                .map(|()| CopyDelivery::Confirmed),
            (_, None) => Err(RouteFailureKind::NotInstalled),
        };
        match result {
            Ok(delivery) => {
                return Ok(ClipboardReport {
                    route,
                    delivery,
                    failures,
                });
            }
            Err(kind) => failures.push(RouteFailure { route, kind }),
        }
    }
    Err(ClipboardError::AllRoutesFailed { failures })
}

fn write_osc52(
    text: &str,
    form: Osc52Form,
    writer: &mut impl Write,
    settings: &ClipboardSettings,
) -> Result<(), RouteFailureKind> {
    let limit = settings.max_osc52_bytes;
    if text.len() > limit {
        return Err(RouteFailureKind::TooLarge {
            bytes: text.len(),
            limit,
        });
    }
    writer
        .write_all(&build_osc52(text, form))
        .and_then(|()| writer.flush())
        .map_err(|source: io::Error| RouteFailureKind::Failed { source })
}
```

- [x] **Step 5: See them pass**

Run: `cargo test -p avandar-tui-term --all-features`

Expected: PASS, 11 more unit tests and at least 6 documentation tests. Two of them run on Unix only.

- [x] **Step 6: Commit**

```sh
git add crates/avandar-tui-term
git commit -m "feat(term): copy to the clipboard and say what is known"
```

### Task 10: What tmux lets through

**Files:**

- Modify: `crates/avandar-tui-term/src/clipboard/tmux.rs`, `crates/avandar-tui-term/src/clipboard.rs`
- Test: `crates/avandar-tui-term/src/clipboard/tests.rs`, `crates/avandar-tui-term/src/clipboard/tests/unix_tools.rs`

- [x] **Step 1: The failing tests**

In `crates/avandar-tui-term/src/clipboard/tests.rs`, append:

```rust
#[test]
fn an_answer_of_tmux_is_read_line_by_line() {
    let tmux = TmuxClipboard::new();
    let cases = [
        ("off|external\n", Some(tmux)),
        ("off|external\n0\n0\n", Some(tmux)),
        ("off|external\n0\n1\n", Some(tmux.with_control_client(true))),
        ("on|off\n", Some(tmux.with_passthrough_allowed(true))),
        (
            "all|on\n0\n",
            Some(
                tmux.with_passthrough_allowed(true)
                    .with_set_clipboard_on(true),
            ),
        ),
        // tmux 3.3 and 3.3a print the option as a flag.
        ("1|external\n0\n", Some(tmux.with_passthrough_allowed(true))),
        (
            "1|on\n",
            Some(
                tmux.with_passthrough_allowed(true)
                    .with_set_clipboard_on(true),
            ),
        ),
        ("0|external\n", Some(tmux)),
        // A tmux that does not know the option.
        ("|on\n", None),
        ("", None),
        ("no server running", None),
    ];
    for (answer, expected) in cases {
        assert_eq!(tmux::parse_answer(answer), expected, "{answer:?}");
    }
}
```

In `crates/avandar-tui-term/src/clipboard/tests/unix_tools.rs`, replace:

```rust
//! What only a Unix tool does.
```

with:

```rust
//! What only a Unix tool does, and tmux, which only runs there.
```

In `crates/avandar-tui-term/src/clipboard/tests/unix_tools.rs`, replace:

```rust
    assert_eq!(result.unwrap().delivery, CopyDelivery::Confirmed);
}
```

with:

```rust
    assert_eq!(result.unwrap().delivery, CopyDelivery::Confirmed);
}

#[test]
fn a_tmux_that_fails_or_stays_silent_is_no_answer() {
    let full_answer = TmuxClipboard::new()
        .with_passthrough_allowed(true)
        .with_control_client(true);
    let cases = [
        ("printf 'on|off\\n1\\n'", PATIENT, Some(full_answer)),
        ("printf 'on|off\\n1\\n'; exit 1", PATIENT, None),
        ("exec sleep 300", Duration::from_millis(50), None),
    ];
    for (script, timeout, expected) in cases {
        let answer = tmux::probe_with(create_shell_command(script), timeout);
        assert_eq!(answer, expected, "{script}");
    }
    let missing_command = Command::new("/nonexistent/tmux");
    assert_eq!(tmux::probe_with(missing_command, PATIENT), None);
}
```

- [x] **Step 2: See them fail**

Run: `cargo test -p avandar-tui-term --all-features`

Expected: FAIL with ``cannot find function `parse_answer` in module `tmux` `` and ``cannot find function `probe_with` in module `tmux` ``.

- [x] **Step 3: Ask tmux**

One command asks for both options of the app's own pane and for the clients of its session. No answer is not a block.

In `crates/avandar-tui-term/src/clipboard/tmux.rs`, replace:

```rust
//! What tmux does with a clipboard sequence, as it says itself.
```

with:

```rust
//! What tmux does with a clipboard sequence, as it says itself.

use std::env;
use std::io::Read;
use std::process::{Command, Stdio};
use std::time::Duration;

use super::tools::wait_for_child;
```

In `crates/avandar-tui-term/src/clipboard/tmux.rs`, replace:

```rust
        Self::new()
    }
}
```

with:

```rust
        Self::new()
    }
}

/// Asks tmux for both options and for its clients. `None` when it does not
/// answer in `timeout`, which is not the same as a block.
#[must_use]
pub fn probe_tmux_clipboard(timeout: Duration) -> Option<TmuxClipboard> {
    probe_with(create_tmux_command(), timeout)
}

fn create_tmux_command() -> Command {
    // The pane's own values, which another pane or window may not share.
    let pane = env::var_os("TMUX_PANE");
    let target: Vec<_> = pane
        .iter()
        .flat_map(|pane| ["-t".as_ref(), pane.as_os_str()])
        .collect();
    let mut command = Command::new("tmux");
    command
        .args(["display-message", "-p"])
        .args(&target)
        .args(["#{allow-passthrough}|#{set-clipboard}", ";", "list-clients"])
        .args(&target)
        .args(["-F", "#{client_control_mode}"]);
    command
}

/// Runs `command` and reads its answer. Any failure is no answer.
pub(super) fn probe_with(mut command: Command, timeout: Duration) -> Option<TmuxClipboard> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let status = wait_for_child(&mut child, timeout).ok()??;
    let mut answer = String::new();
    // Shorter than what a pipe holds, so it is all there once tmux has ended.
    child.stdout.take()?.read_to_string(&mut answer).ok()?;
    status.success().then(|| parse_answer(&answer)).flatten()
}

/// Reads both options from the first line, and one line for each client: `1`
/// for one in control mode. An option without a value is one this tmux does not
/// have, which is no answer.
pub(super) fn parse_answer(answer: &str) -> Option<TmuxClipboard> {
    let mut lines = answer.lines();
    let (passthrough, set_clipboard) = lines.next()?.split_once('|')?;
    if passthrough.is_empty() || set_clipboard.is_empty() {
        return None;
    }
    // tmux 3.3 and 3.3a have `allow-passthrough` as a flag, printed as `1`.
    Some(
        TmuxClipboard::new()
            .with_passthrough_allowed(matches!(passthrough, "on" | "all" | "1"))
            .with_set_clipboard_on(set_clipboard == "on")
            .with_control_client(lines.any(|line| line == "1")),
    )
}
```

In `crates/avandar-tui-term/src/clipboard.rs`, replace:

```rust
//! # }
//! ```

use std::io::{self, Write};
```

with:

```rust
//! # }
//! ```
//!
//! Inside tmux, ask it first with [`probe_tmux_clipboard`] and pass on what it
//! says.

use std::io::{self, Write};
```

In `crates/avandar-tui-term/src/clipboard.rs`, replace:

```rust
pub use tmux::TmuxClipboard;
```

with:

```rust
pub use tmux::{TmuxClipboard, probe_tmux_clipboard};
```

- [x] **Step 4: See them pass**

Run: `cargo test -p avandar-tui-term --all-features`

Expected: PASS, 2 more unit tests and at least 6 documentation tests.

- [x] **Step 5: Commit**

```sh
git add crates/avandar-tui-term
git commit -m "feat(term): ask tmux what it lets through"
```

### Task 11: The clipboard in the laboratory, and the second pending proof

**Files:**

- Create: `crates/avandar-tui-term/examples/term_lab/copying.rs`, `crates/avandar-tui-term/examples/term_lab/stub_tools.rs`, `rig/xterm/src/labs/term_lab/system_clipboard.mjs`
- Modify: `rig/xterm/src/labs/term_lab.mjs`, `rig/xterm/src/labs/term_lab/input_runs.mjs`, `rig/xterm/src/labs/term_lab/input_checks.mjs`, `rig/xterm/src/labs/term_lab/runs.mjs`, `rig/xterm/src/labs/term_lab/evidence.mjs`, `rig/xterm/src/labs/term_lab/xterm_driver.mjs`, and in `crates/avandar-tui-term/examples/term_lab/`: `args.rs`, `args/input.rs`, `interface.rs`, `main.rs`, `supervisor.rs`
- Test: `rig/xterm/test/unit/term_lab/{input_checks,evidence,looks}.test.mjs`, `rig/xterm/test/fixtures/term_lab_evidence.mjs`

- [x] **Step 1: The failing tests**

In `rig/xterm/test/unit/term_lab/evidence.test.mjs`, replace:

```js
  assert.deepEqual(missingInOrca, ['paste', 'background-late']);
```

with:

```js
  assert.deepEqual(missingInOrca, ['paste', 'background-late', 'clipboard-refused', 'clipboard-tools']);
  const tools = listScenarios('xterm').find(({ name }) => name === 'clipboard-tools');
  assert.deepEqual([tools.tmux, tools.platforms], [['none'], ['linux', 'macos', 'windows']]);
```

In `rig/xterm/test/unit/term_lab/looks.test.mjs` add `a copy needs
its own frame and the complete clipboard`. Extend `drive` to accept
`readClipboards` on its fake session and select the run by name for
`clipboard-not-allowed`. Supply the matching output and copy records
from the tests below, and the background answer when pressing `b`.
Start with a visible first frame, log the copy and its new frame, then
leave the screen at frame one. Require rejection even when the clipboard
is correct. Also swap only the saved screen back to frame one and require
`checkRun` to reject it. Test both cases in the drain scenario too.

For the passing case show the matching frame. Return `null`, then
`'half'`, then the expected text from `session.readClipboards`. Assert
three reads, the complete text in `looks.copied.clipboards` and no
clipboard data in `looks.after`. Keep the clipboard and frame waits
under the same deadline. Cover ordinary `c`, oversized `C` and the
iTerm2 run whose last press before the look is `b`. Assert the exact `drawn_for.last_event` in each run.
Keep the Task 3 fixture for the saved evidence checks.

In `rig/xterm/test/unit/term_lab/input_checks.test.mjs`, replace:

```js
function check(scenarioName, records, { runName = scenarioName, ...overrides } = {}) {
```

with:

```js
function check(scenarioName, records, { runName = scenarioName, alter = () => {}, ...overrides } = {}) {
```

In `rig/xterm/test/unit/term_lab/input_checks.test.mjs`, replace:

```js
  const evidence = { ...createEvidence(run, records), configuration, measured };
```

with:

```js
  const evidence = { ...createEvidence(run, records), configuration, measured };
  const { clipboards } = run.steps.find(({ value }) => value === 'copied') ?? {};
  if (clipboards) evidence.looks.copied.clipboards = { ...clipboards };
  alter(evidence);
```

In `rig/xterm/test/unit/term_lab/input_checks.test.mjs`, replace:

```js
  assert.throws(() => check('background-late', [background('again', null), late, late, ...keys]), /reported once/);
});
```

with:

```js
  assert.throws(() => check('background-late', [background('again', null), late, late, ...keys]), /reported once/);
});

const SENT = {
  kind: 'clipboard', routes: ['osc52-plain'], route: 'osc52-plain', delivery: 'sent-unconfirmed', failures: [], error: null,
};
const BLOCKED = {
  kind: 'clipboard', routes: [], route: null, delivery: null, failures: [],
  error: 'tmux does not let an app set the clipboard',
};
const output = (text) => ({ kind: 'output', writer: 'clipboard', text });
const COPIED_BYTES = `\x1b]52;c;${Buffer.from('term_lab copy: é 界 🦀\nand a second line').toString('base64')}\x07`;

test('a copy through the terminal has its exact bytes, arrives, and is never called confirmed', () => {
  check('clipboard', [output(COPIED_BYTES), SENT]);
  assert.throws(() => check('clipboard', [output(`${COPIED_BYTES}x`), SENT]), /the bytes of the copy/);
  assert.throws(() => check('clipboard', [output(COPIED_BYTES), { ...SENT, delivery: 'confirmed' }]), /what the lab reports/);
  assert.throws(() => check('clipboard', [output(COPIED_BYTES), SENT], {
    alter: ({ looks }) => { looks.copied.clipboards.terminal = null; },
  }), /what the clipboards hold/);
});

test('a copy that tmux blocks is refused before its first byte', () => {
  const configuration = { tmux: 'stock' };
  check('clipboard', [BLOCKED], { configuration });
  check('clipboard-refused', [BLOCKED, BLOCKED], { configuration });
  assert.throws(() => check('clipboard-refused', [BLOCKED, BLOCKED, output(COPIED_BYTES)], { configuration }), /no clipboard sequence/);
});

test('a tool gets the text once, with its own arguments', () => {
  const configuration = { platform: 'linux' };
  const options = { configuration, runName: 'clipboard-tool-xclip' };
  const copy = { ...SENT, routes: ['xclip', 'xsel', 'osc52-plain'], route: 'xclip', delivery: 'confirmed' };
  const call = {
    kind: 'stub_tool', name: 'xclip', arguments: ['-selection', 'clipboard', '-in'],
    text: 'term_lab copy: é 界 🦀\nand a second line',
  };
  check('clipboard-tools', [call, copy], options);
  assert.throws(() => check('clipboard-tools', [copy], options), /calls of the stand-in tool/);
  assert.throws(() => check('clipboard-tools', [{ ...call, text: 'half' }, copy], options), /calls of the stand-in tool/);
});
```

- [x] **Step 2: See them fail**

Run: `node --test "rig/xterm/test/unit/term_lab/*.test.mjs"`

Expected: FAIL, missing clipboard scenarios, including ``TypeError: RUN_LISTS[scenarioName] is not a function``.

- [x] **Step 3: Who gets a copy, by terminal and tmux**

In `rig/xterm/src/labs/term_lab/input_runs.mjs`, replace:

```js
/** The runs that read and ask: pastes, typed keys, colors. */
```

with:

```js
/** The runs that read, ask and copy: pastes, typed keys, colors, the clipboard. */
```

In `rig/xterm/src/labs/term_lab/input_runs.mjs`, replace:

```js
  'background-late': 'A late answer is swallowed and still reported',
```

with:

```js
  'background-late': 'A late answer is swallowed and still reported',
  clipboard: 'Copying through the terminal, where it and tmux let it',
  'clipboard-refused': 'A copy that cannot work writes nothing',
  'clipboard-tools': 'Copying with the system\'s own tool',
});

/** What `c` copies for each name of `--clipboard-text`. */
export const COPIED_TEXTS = Object.freeze({
  lines: 'term_lab copy: é 界 🦀\nand a second line', accent: 'é', letter: 'a',
  blank: 'term_lab copy: a blank line\n\nand one at the end\n',
```

In `rig/xterm/src/labs/term_lab/input_runs.mjs`, replace:

```js
const type = (keys, until = null) => ({ action: 'type', value: keys, until });
```

with:

```js
const type = (keys, until = null) => ({ action: 'type', value: keys, until });
/** Looks once the frame after a copy is shown, and at each clipboard named. */
const lookAtCopy = (clipboards, key = 'c') => ({ ...createLookStep('copied', { last_event: `Char('${key}')` }), clipboards });
const setVariables = (...assignments) => assignments.flatMap((assignment) => ['--environment', assignment]);
/** Over SSH only the terminal is asked, so no tool of this machine is started. */
const REMOTE_SESSION = setVariables('SSH_TTY=lab');
```

In `rig/xterm/src/labs/term_lab/input_runs.mjs`, replace:

```js

export const INPUT_RUN_LISTS = Object.freeze({
```

with:

```js

/** The form of OSC 52 that gets through, or `null` where tmux lets none. */
function findOsc52Form({ tmux }) {
  return { none: 'osc52-plain', stock: null, full: 'osc52-both', 'cc-stock': 'osc52-plain', 'cc-full': 'osc52-both' }[tmux];
}

const createCopy = (routes, overrides) => ({
  routes, route: null, delivery: null, failures: [], error: null, ...overrides,
});
const BLOCKED_COPY = createCopy([], { error: 'tmux does not let an app set the clipboard' });
const sentCopy = (route) => createCopy([route], { route, delivery: 'sent-unconfirmed' });

const TOO_LONG = 'OSC 52 takes 74000 bytes and the text has 74001';
const refusedCopy = (route) => (route === null ? BLOCKED_COPY : createCopy([route], {
  failures: [TOO_LONG], error: `Could not set the clipboard: ${TOO_LONG}`,
}));

/** Every clipboard that can be seen in a configuration, holding `text` or `null`. */
function nameClipboards({ terminal, tmux }, text) {
  if (terminal === 'orca') return {};
  return { [terminal === 'iterm2' ? 'system' : 'terminal']: text, ...(tmux === 'none' ? {} : { tmux: text }) };
}

const COPY = createPressStep('c', { kind: 'clipboard' });
function createCopyRun(name, configuration, overrides) {
  const form = findOsc52Form(configuration);
  const text = form === null ? null : COPIED_TEXTS.lines;
  return createRun(name, {
    args: [...REMOTE_SESSION, '--log-output'],
    steps: [COPY, lookAtCopy(nameClipboards(configuration, text)), createPressStep('q')],
    copies: [form === null ? BLOCKED_COPY : sentCopy(form)],
    ...overrides,
  });
}

function listClipboardRuns(configuration) {
  if (configuration.terminal !== 'iterm2') return [createCopyRun('clipboard', configuration)];
  // iTerm2 leaves the clipboard alone until its own setting allows it, and tmux does not know.
  const refused = { ...nameClipboards(configuration, COPIED_TEXTS.lines), system: null };
  const isBlocked = findOsc52Form(configuration) === null;
  return [
    createCopyRun('clipboard-not-allowed', configuration, isBlocked ? {} : {
      // Without tmux, the answer to a color question shows that iTerm2 has read the copy.
      steps: [COPY, createPressStep('b', { kind: 'background', phase: 'again' }), lookAtCopy(refused, 'b'), createPressStep('q')],
    }),
    createCopyRun('clipboard-allowed', configuration, { isClipboardAllowed: true }),
  ];
}

function listRefusedRuns(configuration) {
  const form = findOsc52Form(configuration);
  const copyTooLong = createPressStep('C', { kind: 'clipboard' });
  return [createRun('clipboard-refused', {
    args: [...REMOTE_SESSION, '--log-output'],
    steps: [
      ...(form === null ? [COPY] : []), copyTooLong, lookAtCopy(nameClipboards(configuration, null), 'C'), createPressStep('q'),
    ],
    copies: [...(form === null ? [BLOCKED_COPY] : []), refusedCopy(form)],
  })];
}

/** A session on this machine, wherever the harness itself was started from. */
const LOCAL_SESSION = setVariables('SSH_CONNECTION=', 'SSH_CLIENT=', 'SSH_TTY=', 'WSL_DISTRO_NAME=');

function createToolRun(name, configuration, tool, overrides) {
  const form = findOsc52Form(configuration);
  return createRun(name, {
    copies: [createCopy([tool, ...(form === null ? [] : [form])], { route: tool, delivery: 'confirmed' })],
    ...overrides,
  });
}

/** The machine's own tool, whose text is read back from the machine's clipboard. */
/** What the proof of `pbcopy` copies. The proof of PowerShell copies each text. */
const PBCOPY_TEXT_NAMES = Object.freeze(['lines', 'accent', 'letter']);

function listRealToolRuns(configuration, tool, textNames) {
  return textNames.map((name) => createToolRun(`clipboard-tool-${name}`, configuration, tool, {
    args: [...LOCAL_SESSION, '--clipboard-text', name],
    steps: [COPY, lookAtCopy({ system: COPIED_TEXTS[name] }), createPressStep('q')],
  }));
}

/** Stand-ins for the tools of a person's own machine, whose clipboard nothing here touches. */
function listStubToolRuns(configuration) {
  const createStubRun = (tool, toolArguments, variables = []) => createToolRun(
    `clipboard-tool-${tool}`, configuration, tool, {
      args: ['--stub-tools', ...LOCAL_SESSION, ...setVariables(...variables)],
      steps: [COPY, lookAtCopy({ terminal: null }), createPressStep('q')],
      stubTool: { name: tool, arguments: toolArguments, text: COPIED_TEXTS.lines },
    });
  if (configuration.platform === 'macos') return [createStubRun('pbcopy', [])];
  const x11Run = createStubRun('xclip', ['-selection', 'clipboard', '-in'], ['WAYLAND_DISPLAY=', 'DISPLAY=:0']);
  x11Run.copies[0].routes.splice(1, 0, 'xsel');
  return [createStubRun('wl-copy', [], ['WAYLAND_DISPLAY=wayland-0', 'DISPLAY=']), x11Run];
}

function listToolRuns(configuration) {
  if (configuration.platform === 'windows') {
    return listRealToolRuns(configuration, 'powershell.exe', Object.keys(COPIED_TEXTS));
  }
  // The machine behind iTerm2 is a virtual one, made for these runs.
  return configuration.terminal === 'iterm2'
    ? listRealToolRuns(configuration, 'pbcopy', PBCOPY_TEXT_NAMES) : listStubToolRuns(configuration);
}

export const INPUT_RUN_LISTS = Object.freeze({
```

In `rig/xterm/src/labs/term_lab/input_runs.mjs`, replace:

```js
  ...BACKGROUND_RUN_LISTS,
```

with:

```js
  ...BACKGROUND_RUN_LISTS,
  clipboard: listClipboardRuns,
  'clipboard-refused': listRefusedRuns,
  'clipboard-tools': listToolRuns,
```

A paste that arrives as keys must not reach a clipboard tool. In
`rig/xterm/src/labs/term_lab/input_runs.mjs`, replace:

```js
    createRun('paste', {
      steps: [
```

with:

```js
    // Their texts have a c, which as a key would start a clipboard tool.
    createRun('paste', {
      args: REMOTE_SESSION,
      steps: [
```

In `rig/xterm/src/labs/term_lab/input_runs.mjs`, replace:

```js
    createRun('paste-emoji', { steps: [paste('a crab 🦀 and its text'), FENCE, createPressStep('q')] }),
```

with:

```js
    createRun('paste-emoji', {
      args: REMOTE_SESSION, steps: [paste('a crab 🦀 and its text'), FENCE, createPressStep('q')],
    }),
```

In `rig/xterm/src/labs/term_lab/runs.mjs`, replace:

```js
  'background-late': { terminals: ['xterm'], tmux: ['none'], platforms: ['linux', 'macos'] },
```

with:

```js
  'background-late': { terminals: ['xterm'], tmux: ['none'], platforms: ['linux', 'macos'] },
  'clipboard-refused': { terminals: ['xterm'], platforms: ['linux', 'macos'] },
  'clipboard-tools': { terminals: ['xterm', 'iterm2'], tmux: ['none'] },
```

- [x] **Step 4: Clipboards as evidence**

In `rig/xterm/src/labs/term_lab/evidence.mjs` give `lookUntil` a third
parameter `clipboards = null`. Use this local function for **both**
samples by replacing both calls to `await session.look()` in the
original body with `await sample()`.

```js
const sample = async () => {
  const look = await session.look();
  if (clipboards === null) return look;
  return { ...look, clipboards: await session.readClipboards(Object.keys(clipboards)) };
};
```

In `takeStep`, pass `step.clipboards` as the third argument of
`lookUntil`. Insert this guard at the top of its `isExpected` predicate.

```js
if (step.clipboards && !matchesPattern(look.clipboards, step.clipboards)) return false;
```

When a look never sees what it waited for, name `look.clipboards` beside the
rows in the message.

Keep `isFrameShown(look, records, step.drawn_for)`, the tmux 3.3 paste
check and the final assertion on the last sample. Both conditions must
hold in that sample. The saved evidence must pass `checkFrameSeen`
from Task 3 and `checkCopies` below. Other looks have no clipboard field.

Create `rig/xterm/src/labs/term_lab/system_clipboard.mjs`:

```js
/** Reads the clipboard of the machine itself, which only a run on Windows fills. */

import { spawnSync } from 'node:child_process';

const READ_COMMAND = '[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false);'
  + ' [Console]::Out.Write((Get-Clipboard -Raw))';

/** Longer than Windows PowerShell needs to start, and shorter than a look waits. */
const READ_TIMEOUT_MS = 10_000;

/**
 * Returns the text on the Windows clipboard, with `\n` for a line break, or why
 * it cannot be read. A look reads again until its text is there.
 */
export function readSystemClipboard({ spawn = spawnSync, environment = process.env } = {}) {
  // Under PowerShell 7, its module path would keep 5.1 from loading Get-Clipboard.
  const env = Object.fromEntries(
    Object.entries(environment).filter(([name]) => name.toLowerCase() !== 'psmodulepath'));
  const outcome = spawn('powershell.exe', ['-NoProfile', '-Command', READ_COMMAND],
    { encoding: 'utf8', env, timeout: READ_TIMEOUT_MS });
  if (outcome.status !== 0) return `unreadable: ${outcome.error?.message ?? outcome.stderr}`;
  return outcome.stdout.replaceAll('\r\n', '\n');
}
```

In `rig/xterm/src/labs/term_lab/xterm_driver.mjs`, replace:

```js
import { withManagedSession } from '../support/managed_session.mjs';
```

with:

```js
import { withManagedSession } from '../support/managed_session.mjs';
import { readSystemClipboard } from './system_clipboard.mjs';
```

In `rig/xterm/src/labs/term_lab/xterm_driver.mjs`, replace:

```js
  };
}

function createSession(context) {
```

with:

```js
  };
}

/** The text of the last sequence that asked the outer terminal for its clipboard. */
async function readTerminalClipboard({ bridge, timeoutMs }) {
  const { osc52Payloads } = await bridge.getTerminalState(timeoutMs);
  const payload = osc52Payloads.at(-1);
  return payload === undefined ? null : payload.decodedText ?? `unreadable: ${payload.raw}`;
}

/** What each clipboard holds, by its name in a run, or `null` for nothing. */
const CLIPBOARD_READERS = Object.freeze({
  terminal: readTerminalClipboard,
  tmux: ({ session }) => session.readTmuxBuffer(),
  system: () => readSystemClipboard(),
});

function createSession(context) {
```

In `rig/xterm/src/labs/term_lab/xterm_driver.mjs`, replace:

```js
    },
    waitForExit: async () => (await session.waitForExit(timeoutMs)).exitCode,
```

with:

```js
    },
    readClipboards: async (names) => Object.fromEntries(await Promise.all(
      names.map(async (name) => [name, await CLIPBOARD_READERS[name](context)]))),
    waitForExit: async () => (await session.waitForExit(timeoutMs)).exitCode,
```

In `rig/xterm/src/labs/term_lab.mjs`, replace:

```js
  summary: 'Setup and cleanup after an exit, an error and a panic',
```

with:

```js
  summary: 'Setup and cleanup, pastes, colors and the clipboard',
```

- [x] **Step 5: What must hold**

In `rig/xterm/src/labs/term_lab/input_checks.mjs`, replace:

```js
/** What the runs that read and ask assert over their evidence. */
```

with:

```js
/** What the runs that read, ask and copy assert over their evidence. */
```

In `rig/xterm/src/labs/term_lab/input_checks.mjs`, replace:

```js
import { listEvents, getRecordsOfKind } from './records.mjs';
```

with:

```js
import { COPIED_TEXTS } from './input_runs.mjs';
import { joinOutput, listEvents, getRecordsOfKind } from './records.mjs';
```

In `rig/xterm/src/labs/term_lab/input_checks.mjs`, replace:

```js

export const INPUT_CHECKS = Object.freeze({
```

with:

```js

function buildOsc52(text, form) {
  const plain = `\x1b]52;c;${Buffer.from(text, 'utf8').toString('base64')}\x07`;
  const passthrough = `\x1bPtmux;${plain.replaceAll('\x1b', '\x1b\x1b')}\x1b\\`;
  return { 'osc52-plain': plain, 'osc52-passthrough': passthrough, 'osc52-both': plain + passthrough }[form];
}

/** What the lab reports for each copy, and what every clipboard holds then. */
function checkCopies(run, { records, looks }) {
  const copies = getRecordsOfKind(records, 'clipboard')
    .map(({ routes, route, delivery, failures, error }) => ({ routes, route, delivery, failures, error }));
  assert.deepEqual(copies, run.copies, 'what the lab reports');
  const { clipboards } = run.steps.find((step) => step.value === 'copied');
  assert.deepEqual(looks.copied.clipboards, clipboards, 'what the clipboards hold');
}

function checkClipboard(run, evidence) {
  checkCopies(run, evidence);
  const { records } = evidence;
  const [{ route }] = run.copies;
  const expected = route === null ? '' : buildOsc52(COPIED_TEXTS.lines, route);
  assert.equal(joinOutput(records, 'clipboard'), expected, 'the bytes of the copy');
}

function checkClipboardRefused(run, evidence) {
  checkCopies(run, evidence);
  assert.ok(!joinOutput(evidence.records).includes(']52;'), 'no clipboard sequence was written');
}

/** A proof of PowerShell counts only under the library's own limit of 2 s. */
function checkCopyTimes(records) {
  getRecordsOfKind(records, 'clipboard').forEach(({ timeout_ms: timeoutMs, elapsed_ms: elapsedMs }) => {
    assert.equal(timeoutMs, 2000, 'the default limit of a copy');
    assert.ok(Number.isInteger(elapsedMs), 'the time of the copy');
  });
}

function checkClipboardTools(run, evidence) {
  checkCopies(run, evidence);
  const calls = getRecordsOfKind(evidence.records, 'stub_tool')
    .map(({ name, arguments: toolArguments, text }) => ({ name, arguments: toolArguments, text }));
  assert.deepEqual(calls, run.stubTool ? [run.stubTool] : [], 'calls of the stand-in tool');
  if (evidence.configuration.platform === 'windows') checkCopyTimes(evidence.records);
}

export const INPUT_CHECKS = Object.freeze({
```

In `rig/xterm/src/labs/term_lab/input_checks.mjs`, replace:

```js
  'background-late': checkBackgroundLate,
```

with:

```js
  'background-late': checkBackgroundLate,
  clipboard: checkClipboard,
  'clipboard-refused': checkClipboardRefused,
  'clipboard-tools': checkClipboardTools,
```

- [x] **Step 6: See them pass, and see the laboratory fail**

Run: `node --test "rig/xterm/test/unit/term_lab/*.test.mjs"`

Require all clipboard checks to pass, including rejection of a frozen first frame.

Run: `just xterm term_lab clipboard`

Expected: FAIL with `Process exited before writing ready sentinel`, because the laboratory does not know `--environment`.

- [x] **Step 7: The laboratory copies, and says how it went**

Create `crates/avandar-tui-term/examples/term_lab/copying.rs`:

```rust
//! Copying a text, and logging everything that is known about it.

use std::io::{self, Write};
use std::time::{Duration, Instant};

use avandar_tui_term::clipboard::{
    ClipboardError, ClipboardPreference, ClipboardReport, ClipboardRoute, ClipboardSettings,
    CopyDelivery, Osc52Form, RouteFailure, choose_clipboard_routes, copy_to_clipboard,
    probe_tmux_clipboard,
};
use avandar_tui_term::environment::TerminalEnvironment;
use serde_json::{Value, json};

use super::log::Log;

/// One byte more than OSC 52 may carry.
pub const TOO_LONG_LENGTH: usize = 74_001;

/// Longer than tmux or a tool needs on a busy machine.
const PATIENT: Duration = Duration::from_secs(20);

/// Copies `text` by the routes that `preference` leads to, as an app would.
pub fn copy_text(
    text: &str,
    preference: ClipboardPreference,
    writer: &mut impl Write,
    log: &Log,
) -> io::Result<()> {
    let environment = TerminalEnvironment::detect();
    let tmux = environment
        .is_tmux
        .then(|| probe_tmux_clipboard(PATIENT))
        .flatten();
    let mut settings = ClipboardSettings::default();
    let routes = choose_clipboard_routes(&environment, tmux, preference);
    let mut names = Vec::new();
    let mut elapsed = Duration::ZERO;
    let result = routes.and_then(|routes| {
        names.extend(routes.iter().copied().map(route_to_name));
        // A copy by PowerShell is held to the library's own limit: a longer one
        // would show nothing about what an app gets.
        if !routes.contains(&ClipboardRoute::PowerShell) {
            settings.command_timeout = PATIENT;
        }
        let started_at = Instant::now();
        let result = copy_to_clipboard(text, &routes, writer, &settings);
        // Through the end of the tool and of its writer.
        elapsed = started_at.elapsed();
        result
    });
    let mut record = create_clipboard_record(&names, &result);
    record["timeout_ms"] = json!(settings.command_timeout.as_millis());
    record["elapsed_ms"] = json!(elapsed.as_millis());
    log.record(record)
}

fn create_clipboard_record(
    routes: &[&str],
    result: &Result<ClipboardReport, ClipboardError>,
) -> Value {
    match result {
        Ok(report) => json!({
            "kind": "clipboard",
            "routes": routes,
            "route": route_to_name(report.route),
            "delivery": match report.delivery {
                CopyDelivery::Confirmed => "confirmed",
                CopyDelivery::SentUnconfirmed => "sent-unconfirmed",
            },
            "failures": list_failures(&report.failures),
            "error": null,
        }),
        Err(error) => json!({
            "kind": "clipboard",
            "routes": routes,
            "route": null,
            "delivery": null,
            "failures": match error {
                ClipboardError::AllRoutesFailed { failures } => list_failures(failures),
                _ => Vec::new(),
            },
            "error": error.to_string(),
        }),
    }
}

fn list_failures(failures: &[RouteFailure]) -> Vec<String> {
    failures.iter().map(ToString::to_string).collect()
}

const fn route_to_name(route: ClipboardRoute) -> &'static str {
    match route {
        ClipboardRoute::Pbcopy => "pbcopy",
        ClipboardRoute::WlCopy => "wl-copy",
        ClipboardRoute::Xclip => "xclip",
        ClipboardRoute::Xsel => "xsel",
        ClipboardRoute::PowerShell => "powershell.exe",
        ClipboardRoute::Osc52(Osc52Form::Plain) => "osc52-plain",
        ClipboardRoute::Osc52(Osc52Form::TmuxPassthrough) => "osc52-passthrough",
        ClipboardRoute::Osc52(Osc52Form::PlainAndPassthrough) => "osc52-both",
        _ => "unknown",
    }
}
```

In `crates/avandar-tui-term/examples/term_lab/args.rs`, replace:

```rust
                              to a file and log what is in it
```

with:

```rust
                              to a file and log what is in it
  --environment <name>=<value>
                              With --supervise, set a variable for the child.
                              Repeatable
  --stub-tools                With --supervise, give the child clipboard tools
                              that only log what they get. Not on Windows, whose
                              own tool is always found first
```

In `crates/avandar-tui-term/examples/term_lab/args.rs`, replace:

```rust
                              (default: 0)
```

with:

```rust
                              (default: 0)
  --clipboard-preference local-tool|tmux-route
                              What c tries first inside tmux (default: local-tool)
  --clipboard-text lines|accent|letter|blank
                              What c copies (default: lines)
```

In `crates/avandar-tui-term/examples/term_lab/args.rs`, replace:

```rust
  F2  Write a fence to the log     b   Ask for the background again
```

with:

```rust
  F2  Write a fence to the log     b   Ask for the background again
  c   Copy a text                  C   Copy one that is too long for OSC 52
```

In `crates/avandar-tui-term/examples/term_lab/args.rs`, replace:

```rust
  term_lab --supervise --app-step=fail-leave --log-output
```

with:

```rust
  term_lab --supervise --app-step=fail-leave --log-output
  term_lab --supervise --environment SSH_TTY=lab --ask-background
```

In `crates/avandar-tui-term/examples/term_lab/args.rs`, replace:

```rust
    pub should_redirect_stdout: bool,
```

with:

```rust
    pub should_redirect_stdout: bool,
    /// Variables for the child of a supervisor.
    pub environment: Vec<(String, String)>,
    pub should_stub_tools: bool,
```

In `crates/avandar-tui-term/examples/term_lab/args.rs`, replace:

```rust
            should_redirect_stdout: false,
```

with:

```rust
            should_redirect_stdout: false,
            environment: Vec::new(),
            should_stub_tools: false,
```

In `crates/avandar-tui-term/examples/term_lab/args.rs`, replace:

```rust
            "--redirect-stdout" => options.should_redirect_stdout = true,
```

with:

```rust
            "--redirect-stdout" => options.should_redirect_stdout = true,
            "--environment" => options.environment.push(read_variable(&read_value()?)?),
            "--stub-tools" if cfg!(windows) => return Err(format!("{flag} is not for Windows")),
            "--stub-tools" => options.should_stub_tools = true,
```

In `crates/avandar-tui-term/examples/term_lab/args.rs`, replace:

```rust

fn read_step(name: &str) -> Result<TerminalStep, String> {
```

with:

```rust

fn read_variable(assignment: &str) -> Result<(String, String), String> {
    assignment
        .split_once('=')
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .ok_or_else(|| format!("'{assignment}' is not <name>=<value>"))
}

fn read_step(name: &str) -> Result<TerminalStep, String> {
```

In `crates/avandar-tui-term/examples/term_lab/args/input.rs`, replace:

```rust
//! The options that change how the laboratory reads and asks.
```

with:

```rust
//! The options that change how the laboratory reads, asks and copies.
```

In `crates/avandar-tui-term/examples/term_lab/args/input.rs`, replace:

```rust

use avandar_tui_term::colors::BackgroundSettings;
```

with:

```rust

use avandar_tui_term::clipboard::ClipboardPreference;
use avandar_tui_term::colors::BackgroundSettings;
```

In `crates/avandar-tui-term/examples/term_lab/args/input.rs`, replace:

```rust
/// How the laboratory reads and asks.
#[derive(Debug, Clone, Default)]
```

with:

```rust
/// What `c` copies, by the name an option has for it.
const COPIED_TEXTS: [(&str, &str); 4] = [
    ("lines", "term_lab copy: é 界 🦀\nand a second line"),
    ("accent", "é"),
    ("letter", "a"),
    ("blank", "term_lab copy: a blank line\n\nand one at the end\n"),
];

/// How the laboratory reads, asks and copies.
#[derive(Debug, Clone)]
```

In `crates/avandar-tui-term/examples/term_lab/args/input.rs`, replace:

```rust
    /// How many typed keys have to wait before `d` throws them away.
    pub drain_after: u64,
```

with:

```rust
    pub clipboard_preference: ClipboardPreference,
    pub copied_text: &'static str,
    /// How many typed keys have to wait before `d` throws them away.
    pub drain_after: u64,
}

impl Default for InputOptions {
    fn default() -> Self {
        Self {
            should_ask_background: false,
            background_wait: None,
            paste_gap: None,
            clipboard_preference: ClipboardPreference::LocalTool,
            copied_text: COPIED_TEXTS[0].1,
            drain_after: 0,
        }
    }
```

In `crates/avandar-tui-term/examples/term_lab/args/input.rs`, replace:

```rust
        ["--background-wait", "--paste-gap", "--drain-after"].contains(&flag)
```

with:

```rust
        [
            "--background-wait",
            "--paste-gap",
            "--clipboard-preference",
            "--clipboard-text",
            "--drain-after",
        ]
        .contains(&flag)
```

In `crates/avandar-tui-term/examples/term_lab/args/input.rs`, replace:

```rust
            "--drain-after" => self.drain_after = read_number(value)?,
```

with:

```rust
            "--drain-after" => self.drain_after = read_number(value)?,
            "--clipboard-preference" => {
                self.clipboard_preference = match value {
                    "local-tool" => ClipboardPreference::LocalTool,
                    "tmux-route" => ClipboardPreference::TmuxRoute,
                    _ => return Err(format!("unknown preference '{value}'")),
                }
            }
            "--clipboard-text" => {
                self.copied_text = COPIED_TEXTS
                    .iter()
                    .find(|(name, _)| *name == value)
                    .map(|(_, text)| *text)
                    .ok_or_else(|| format!("unknown text '{value}'"))?;
            }
```

In `crates/avandar-tui-term/examples/term_lab/interface.rs`, replace:

```rust
use super::canvas::Canvas;
```

with:

```rust
use super::canvas::Canvas;
use super::copying::{TOO_LONG_LENGTH, copy_text};
```

In `crates/avandar-tui-term/examples/term_lab/interface.rs`, replace:

```rust
                KeyCode::Char('b') => self.ask_background("again")?,
```

with:

```rust
                KeyCode::Char('b') => self.ask_background("again")?,
                KeyCode::Char('c') => self.copy(self.options.input.copied_text)?,
                KeyCode::Char('C') => self.copy(&"x".repeat(TOO_LONG_LENGTH))?,
```

In `crates/avandar-tui-term/examples/term_lab/interface.rs`, replace:

```rust
        record["waited_ms"] = json!(started_at.elapsed().as_millis());
        self.log.record(record)?;
        Ok(())
```

with:

```rust
        record["waited_ms"] = json!(started_at.elapsed().as_millis());
        self.log.record(record)?;
        Ok(())
    }

    fn copy(&self, text: &str) -> LabResult<()> {
        let mut writer = self.open_writer("clipboard")?;
        let preference = self.options.input.clipboard_preference;
        copy_text(text, preference, &mut writer, self.log)?;
        Ok(())
```

- [x] **Step 8: The laboratory in the place of the tools**

Create `crates/avandar-tui-term/examples/term_lab/stub_tools.rs`:

```rust
//! The laboratory in the place of the system's clipboard tools, so that a run
//! with them touches no clipboard. The `clipboard-tools` runs on Windows have no
//! stand-ins and do write the real one.
//!
//! A supervisor puts copies of this program into a directory under the names of
//! the tools, and starts its child with nothing else on `PATH`. A copy knows by
//! its own name what it is, and logs the text it was given.

use std::env;
use std::ffi::OsStr;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::json;

use super::log::{self, Log};

const TOOL_NAMES: [&str; 4] = ["pbcopy", "wl-copy", "xclip", "xsel"];
const LOG_VARIABLE: &str = "TERM_LAB_STUB_TOOL_LOG";

/// The tool this process was started as, if any.
pub fn find_own_tool_name() -> Option<String> {
    let program = env::args_os().next()?;
    let name = Path::new(&program).file_stem().and_then(OsStr::to_str)?;
    TOOL_NAMES.contains(&name).then(|| name.to_owned())
}

/// Reads the whole input, as a tool does, and logs it.
pub fn run_as_tool(name: &str) -> io::Result<()> {
    let path = env::var_os(LOG_VARIABLE).ok_or_else(|| io::Error::other("no log for this tool"))?;
    let mut text = String::new();
    io::stdin().read_to_string(&mut text)?;
    let arguments: Vec<String> = env::args().skip(1).collect();
    log::open(Path::new(&path), "tool", false)?.record(json!({
        "kind": "stub_tool", "name": name, "arguments": arguments, "text": text,
    }))
}

/// Puts the stubs into a new directory beside the log, and makes them the only
/// programs `command` finds.
pub fn give_stub_tools(command: &mut Command, log: &Log, log_path: &Path) -> io::Result<()> {
    let directory: PathBuf = log.path_with(".tools");
    fs::create_dir_all(&directory)?;
    let program = env::current_exe()?;
    for name in TOOL_NAMES {
        fs::copy(&program, directory.join(name))?;
    }
    command
        .env("PATH", &directory)
        .env(LOG_VARIABLE, std::path::absolute(log_path)?);
    Ok(())
}
```

In `crates/avandar-tui-term/examples/term_lab/supervisor.rs`, replace:

```rust
use super::log::{self, Log};
```

with:

```rust
use super::log::{self, Log};
use super::stub_tools::give_stub_tools;
```

In `crates/avandar-tui-term/examples/term_lab/supervisor.rs`, replace:

```rust
        .env("RUST_BACKTRACE", "0");
```

with:

```rust
        .env("RUST_BACKTRACE", "0")
        .envs(options.environment.iter().cloned());
    if options.should_stub_tools {
        give_stub_tools(&mut command, log, &options.log_path)?;
    }
```

In `crates/avandar-tui-term/examples/term_lab/main.rs`, replace:

```rust
mod canvas;
```

with:

```rust
mod canvas;
mod copying;
```

In `crates/avandar-tui-term/examples/term_lab/main.rs`, replace:

```rust
mod steps;
```

with:

```rust
mod steps;
mod stub_tools;
```

In `crates/avandar-tui-term/examples/term_lab/main.rs`, replace:

```rust
fn run() -> LabResult<ExitCode> {
```

with:

```rust
fn run() -> LabResult<ExitCode> {
    if let Some(name) = stub_tools::find_own_tool_name() {
        stub_tools::run_as_tool(&name)?;
        return Ok(ExitCode::SUCCESS);
    }
```

- [x] **Step 9: See all scenarios pass, without tmux and in it**

Run: `just xterm term_lab`, then `just xterm-tmux stock term_lab`, then `just xterm-tmux full term_lab`

Expected: PASS, three times: 22 scenarios without tmux and 20 in each configuration of it. Inside tmux `background-late` and `clipboard-tools` would prove nothing new.

Run: `cargo clippy -p avandar-tui-term --all-targets --all-features --target x86_64-pc-windows-msvc -- -D warnings`

Expected: PASS.

- [x] **Step 10: Commit**

```sh
git add crates/avandar-tui-term rig/xterm
git commit -m "test(term): prove copying in a real terminal"
```

- [x] **Step 11: Prove the copy by PowerShell on CI**

```sh
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: every job succeeds.

| Pending proof | It holds when | If it does not |
| --- | --- | --- |
| Windows PowerShell sets the exact text within the library's default limit of 2 s | `clipboard-tools` passes in the Windows job. It copies two lines with `é 界 🦀`, then `é`, then `a`, then a text with a blank line and a final line break. Each copy is `Confirmed` by PowerShell, and `Get-Clipboard -Raw` reads it back with nothing changed but CRLF for a line break. The log of the job shows the time of each copy. | Change no timeout and strip no character. Record the times and what came back, and rule anew on the route. |

Until CI shows this, the proof is pending. One that does not hold stops this slice, as in Task 3.

### Task 12: The same scenarios in Orca

**Files:**

- Modify: `rig/orca/labs/term_lab.mjs`, `rig/orca/labs/term_lab/orca_driver.mjs`
- Test: `rig/orca/test/term_lab.test.mjs`

- [x] **Step 1: The failing test**

In `rig/orca/test/term_lab.test.mjs`, replace:

```js

test('a run that fails its checks keeps its log and says where it is', async () => {
```

with:

```js

test('Orca gets no scenario that it cannot take part in', () => {
  const names = Object.keys(termLab.scenarios);
  assert.deepEqual(['paste', 'background-late', 'clipboard-tools', 'clipboard-refused'].filter((name) => names.includes(name)), []);
  assert.deepEqual(['drain', 'background', 'background-typing', 'clipboard'].filter((name) => !names.includes(name)), []);
});

test('no run in Orca sends it a clipboard sequence', () => {
  // Orca writes OSC 52 to the clipboard of its machine. Stock tmux stops it.
  assert.deepEqual(termLab.scenarios.clipboard.tmux, ['stock']);
});

test('a run that fails its checks keeps its log and says where it is', async () => {
```

- [x] **Step 2: See it fail**

Run: `node --test "rig/orca/test/*.test.mjs"`

Expected: FAIL only for `Orca gets no scenario that it cannot take part in` and `no run in Orca sends it a clipboard sequence`.

- [x] **Step 3: The scenarios it can take part in, and typed keys**

Orca's command line can type and read the screen. It cannot paste, and it cannot hold a color answer back. Orca writes OSC 52 to the clipboard of its machine, so `clipboard` runs only inside stock tmux, which refuses the copy.

In `rig/orca/labs/term_lab.mjs`, replace:

```js
import { SCENARIO_SUMMARIES } from '../../xterm/src/labs/term_lab/runs.mjs';
import { createOrcaTermDriver } from './term_lab/orca_driver.mjs';

function createScenario(scenarioName) {
  return {
    summary: SCENARIO_SUMMARIES[scenarioName],
    isInAll: true,
    tmux: ['none', 'stock', 'full'],
    run: (runtime) => runTermScenario(createOrcaTermDriver(runtime), scenarioName),
```

with:

```js
import { listScenarios } from '../../xterm/src/labs/term_lab/runs.mjs';
import { createOrcaTermDriver } from './term_lab/orca_driver.mjs';

/**
 * Orca writes OSC 52 to the clipboard of its machine, which no run may touch.
 * Only stock tmux keeps a copy from reaching it.
 */
const ORCA_TMUX = Object.freeze({ clipboard: ['stock'] });

function createScenario({ name, summary, tmux }) {
  return {
    summary,
    isInAll: true,
    tmux: ORCA_TMUX[name] ?? tmux,
    run: (runtime) => runTermScenario(createOrcaTermDriver(runtime), name),
```

In `rig/orca/labs/term_lab.mjs`, replace:

```js
  summary: 'Setup and cleanup after an exit, an error and a panic',
  defaultScenario: 'all',
  scenarios: Object.fromEntries(
    Object.keys(SCENARIO_SUMMARIES).map((scenarioName) => [scenarioName, createScenario(scenarioName)]),
```

with:

```js
  summary: 'Setup and cleanup, typed keys, colors and the clipboard',
  defaultScenario: 'all',
  scenarios: Object.fromEntries(
    listScenarios('orca').map((scenario) => [scenario.name, createScenario(scenario)]),
```

In `rig/orca/labs/term_lab/orca_driver.mjs`, replace:

```js
const KEY_BYTES = Object.freeze({ Enter: '\r', F2: '\x1bOQ' });
```

with:

```js
const KEY_BYTES = Object.freeze({ Enter: '\r', F2: '\x1bOQ', Escape: '\x1b', 'Control+q': '\x11' });
```

In `rig/orca/labs/term_lab/orca_driver.mjs`, replace:

```js
    press: ({ value }) => session.send(KEY_BYTES[value] ?? value),
```

with:

```js
    press: ({ value }) => session.send(KEY_BYTES[value] ?? value),
    type: ({ value }) => session.send(value),
```

In `rig/orca/labs/term_lab/orca_driver.mjs`, replace:

```js
    focus: async () => {},
```

with:

```js
    focus: async () => {},
    // Orca answers when it likes, so live Orca only checks that keys typed
    // after a question arrive in order.
    'hold-background': async () => {},
```

In `rig/orca/labs/term_lab/orca_driver.mjs`, replace:

```js
    act: (step) => actions[step.action](step),
```

with:

```js
    act: (step) => actions[step.action](step),
    // A run in Orca names none: nothing there can be read.
    readClipboards: async () => ({}),
```

- [x] **Step 4: See it pass**

Run: `node --test "rig/orca/test/*.test.mjs"`

Expected: PASS, including the three existing Orca terminal lab tests and the two new scenario checks. Preserve the shared `readCommandPaths` import and log cleanup.

- [x] **Step 5: Commit**

```sh
git add rig/orca
git commit -m "test(term): type, ask and copy in Orca"
```

### Task 12a: Give each iTerm2 session its own preferences (ATK-74)

**Files:** `rig/iterm2/driver/iterm_window/__init__.py`,
`rig/iterm2/driver/guest_scripts.py`, `rig/iterm2/tests/test_guest_defaults_unit.py`.

- [x] **Step 1. Reproduce a second launch reading the first settings.**

Add this test to `GuestDefaultsRestoreTests`. Keep the two launch
commands until both writes are complete. Run only their preference
updaters against a disposable home. Never execute a guest cleanup
command on the host.

```python
    def test_each_launch_keeps_its_own_preferences(self):
        import os
        import plistlib
        import shlex
        import subprocess
        from driver.iterm_window import SessionLaunchSpec, configure_iterm_preferences
        from driver.tart_vm import GUEST_SHARED_ROOT

        with tempfile.TemporaryDirectory() as directory:
            home = Path(directory)
            preferences = home / "Library/Preferences/com.googlecode.iterm2.plist"
            preferences.parent.mkdir(parents=True)
            preferences.write_bytes(plistlib.dumps({"New Bookmarks": [{}]}))
            vm = mock.Mock(shared_dir=home)
            commands = []
            for identifier, allowed in [("first", False), ("second", True)]:
                spec = SessionLaunchSpec(identifier, "/bin/true", [], should_allow_clipboard_access=allowed)
                configure_iterm_preferences(vm, spec)
                lines = vm.exec_guest.call_args.args[0].splitlines()
                invocation = next(line for line in lines if "_iterm_prefs_updater.py" in line)
                commands.append([arg.replace(GUEST_SHARED_ROOT, directory) for arg in shlex.split(invocation)[1:]])
            self.assertNotEqual(commands[0], commands[1])
            for command, allowed in zip(commands, [False, True], strict=True):
                subprocess.run([sys.executable, "-B", *command], check=True, env={**os.environ, "HOME": directory})
                self.assertIs(plistlib.loads(preferences.read_bytes())["AllowClipboardAccess"], allowed)
```

Run `python3 -B -m unittest discover -s rig/iterm2/tests -p 'test_guest_defaults_unit.py'`.
Expect the assertion on identical commands to fail.

- [x] **Step 2. Pass the unique configuration to the guest.**

In `driver/iterm_window/__init__.py` import `uuid4` from `uuid` at
module scope. In `configure_iterm_preferences` replace the fixed
configuration write with the following.

```python
    config_name = f"_iterm_prefs_{uuid4().hex}.json"
    (vm.shared_dir / config_name).write_text(json.dumps(preferences_config), encoding="utf-8")
    guest_config = shlex.quote(f"{GUEST_SHARED_ROOT}/{config_name}")
```

Use `f'python3 "{GUEST_SHARED_ROOT}/_iterm_prefs_updater.py" {guest_config}'`
as the updater command. Keep each file in the run's temporary share
until teardown. In `guest_scripts.py`, remove the unused import of
`GUEST_SHARED_ROOT`. Keep the embedded script's f-string and doubled
braces. Import `sys` inside that script and read the argument instead
of a constant filename.

```python
with open(sys.argv[1], encoding="utf-8") as config_file:
    config = json.load(config_file)
```

- [x] **Step 3. Verify and commit before Task 13.**

```sh
python3 -B -m unittest discover -s rig/iterm2/tests -p 'test_guest_defaults_unit.py' || exit 1
python3 -B -m unittest discover -s rig/iterm2/tests -p 'test_*.py' || exit 1
git add rig/iterm2/driver/iterm_window/__init__.py rig/iterm2/driver/guest_scripts.py rig/iterm2/tests/test_guest_defaults_unit.py
git commit -m "fix(rig): give each iTerm2 launch its own preferences file"
```

Require both settings to reach the guest updater and all tests to pass.
Retain the backup and restore checks. Verify the two live clipboard
runs in Task 13, then all configurations in Task 14.

### Task 13: The same scenarios in iTerm2

**Files:**

- Modify: `rig/iterm2/driver/labs/term_lab.py`, `rig/iterm2/driver/labs/support/__init__.py`, `rig/iterm2/driver/labs/term_scenarios/__init__.py`, `rig/iterm2/driver/labs/term_scenarios/lab_session.py`
- Test: `rig/iterm2/tests/term_scenarios/test_lab_session.py`, `rig/iterm2/tests/term_scenarios/test_run_term_scenario.py`

- [x] **Step 1: The failing tests**

In `rig/iterm2/tests/term_scenarios/test_lab_session.py`, replace:

```python
        self.context.vnc.calibrate_modifiers.return_value = mock.Mock(command_key="super", shift_key="shift")
```

with:

```python
        self.context.vnc.calibrate_modifiers.return_value = mock.Mock(
            command_key="super", shift_key="shift", ctrl_key="ctrl",
        )
```

In `rig/iterm2/tests/term_scenarios/test_lab_session.py`, replace:

```python
        for key in ("q", "Enter", "Shift+Enter", "!"):
            self.session.take_step({"action": "press", "value": key, "until": None})
        self.session.take_step({"action": "paste", "value": "é界"})
        self.context.vm.write_guest_clipboard.assert_called_once_with("é界")
        plain_tokens, enter_tokens, shift_enter_tokens, exclamation_tokens, paste_tokens = self._get_sent_tokens()
        self.assertEqual((plain_tokens, enter_tokens), (["key", "q"], ["key", "enter"]))
```

with:

```python
        for key in ("q", "Enter", "Shift+Enter", "!", "Control+q", "C", "Escape"):
            self.session.take_step({"action": "press", "value": key, "until": None})
        self.session.take_step({"action": "type", "value": "fg"})
        self.session.take_step({"action": "hold-background", "value": 500})
        self.session.take_step({"action": "paste", "value": "é界"})
        self.context.vm.write_guest_clipboard.assert_called_once_with("é界")
        (plain_tokens, enter_tokens, shift_enter_tokens, exclamation_tokens,
         control, capital, escape, typed, paste_tokens) = self._get_sent_tokens()
        self.assertEqual((plain_tokens, enter_tokens), (["key", "q"], ["key", "enter"]))
        self.assertEqual((escape, typed), (["key", "esc"], ["key", "f", "key", "g"]))
        self.assertEqual(control, lab_session.build_chord_tokens("q", ("ctrl",)))
        self.assertEqual(capital, lab_session.build_chord_tokens("c", ("shift",)))
```

Before `PatternTests` add
`test_a_look_at_a_copy_waits_until_each_clipboard_named_has_its_text`
in the session tests. Feed the real look step for `Char('c')` and the
matching press and frame records. With a guest clipboard at the untouched
sentinel, return `None` and then `"copy"` from `read_tmux_buffer`.
Assert the saved look holds `{"system": None, "tmux": "copy"}` only
after the second read. With correct clipboards but rows frozen at the
first frame, require a timeout. Check a frozen `drained` look for
`Char('i')` the same way.

In `rig/iterm2/tests/term_scenarios/test_run_term_scenario.py`, replace:

```python

CONFIGURATION = {"terminal": "iterm2", "platform": "macos", "tmux": "none"}
```

with:

```python
from driver.labs.term_scenarios.lab_session import UNTOUCHED_CLIPBOARD  # noqa: E402

CONFIGURATION = {
    "terminal": "iterm2", "platform": "macos", "tmux": "none",
    "measured": {"background_color": {"answered": True, "is_dark": False}},
}
```

In `rig/iterm2/tests/term_scenarios/test_run_term_scenario.py`, replace:

```python
        context.vm.write_guest_clipboard.assert_called_once_with("kept")


```

with:

```python
        context.vm.write_guest_clipboard.assert_called_once_with("kept")

    def test_a_run_starts_with_a_known_clipboard_and_the_setting_it_asks_for(self) -> None:
        for run, is_allowed in (({}, False), ({"isClipboardAllowed": True}, True)):
            context = mock.Mock(tmux_mode=None, extra_args=[])
            with (
                mock.patch.object(term_scenarios, "launch_iterm_session", side_effect=RuntimeError) as launch,
                self.assertRaises(RuntimeError),
            ):
                term_scenarios._collect_evidence(context, {"name": "copy", "args": [], **run}, [])
            context.vm.write_guest_clipboard.assert_called_once_with(UNTOUCHED_CLIPBOARD)
            self.assertEqual(launch.call_args.args[1].should_allow_clipboard_access, is_allowed)


```

- [x] **Step 2: See them fail**

Run: `python3 -m unittest discover -s rig/iterm2/tests -p 'test_*.py'`

Expect the new cases to fail on missing clipboard state, typing or
frame checks. Resolve missing imports first and rerun until the new
tests reach the behavior they exercise.

- [x] **Step 3: Typed keys, and the guest's clipboard as evidence**

Each run starts with a known text on the guest's clipboard, so that a copy that changes nothing can be told from one that worked.

In `rig/iterm2/driver/labs/support/__init__.py`, replace:

```python

def read_tmux_rows(vm: TartVmSession, session: GuestItermSession) -> list[str] | None:
```

with:

```python

def read_tmux_buffer(vm: TartVmSession, session: GuestItermSession) -> str | None:
    """Returns the text of tmux's newest buffer, or None without one."""
    assert session.guest_tmux_socket is not None
    socket_path = shlex.quote(session.guest_tmux_socket)
    shown = vm.exec_guest(f"{GUEST_TMUX_BINARY} -S {socket_path} show-buffer 2>/dev/null || true")
    return shown.stdout or None


def read_tmux_rows(vm: TartVmSession, session: GuestItermSession) -> list[str] | None:
```

In `rig/iterm2/driver/labs/term_scenarios/lab_session.py`, replace:

```python
from driver.labs.support import read_tmux_rows
```

with:

```python
from driver.labs.support import read_tmux_buffer, read_tmux_rows
```

In `rig/iterm2/driver/labs/term_scenarios/lab_session.py`, replace:

```python
NAMED_KEYS = {"Enter": "enter", "F2": "f2"}
```

with:

```python
NAMED_KEYS = {"Enter": "enter", "Escape": "esc", "F2": "f2"}
# On the guest's clipboard before each run, to see whether a run changed it.
UNTOUCHED_CLIPBOARD = "TUIKIT_UNTOUCHED"
```

In `rig/iterm2/driver/labs/term_scenarios/lab_session.py` extend the
landed `look_at_frame` with a trailing optional keyword argument
`clipboards: Mapping[str, str | None] | None = None`. Pass it through
to `_look`. Keep `is_frame_shown(rows, self.read_records(), drawn_for)`,
including the optional `paste_switch` ordinal and repaint check. Accept
a later frame only after the one selected by the step.

Extend `_look` with the same keyword. Keep every field of the landed
look. When `clipboards` is present, add the values read by name to the
sample. Read `tmux` through `read_tmux_buffer(self.context.vm, self.session)`
and the system clipboard through `self.context.vm.read_guest_clipboard()`,
mapping only `UNTOUCHED_CLIPBOARD` to `None`. Accept the sample when
the frame predicate and the clipboard comparison hold together. Keep
the existing deadline and reject a stale or missing frame. In the
post-wait check of `look_at_frame`, require both conditions on the
saved sample, since `_look` can return the last sample on timeout.

```python
        saved = self.looks[name]
        if not is_expected(saved["rows"]) or (clipboards is not None and saved.get("clipboards") != clipboards):
            reason = f"The look '{name}' never saw what it waited for, with the rows {saved['rows']}."
            raise DriverRuntimeError(reason, "Inspect the archived lab log and the VM screenshot.")
```

Preserve the existing exception for absent rows only in direct iTerm2.
Test the inverse timeout as well, with the correct rows but stale
clipboard text. Keep the other looks and `should_relay_log=True` intact.

In `take_step` forward `clipboards=step.get("clipboards")` on the existing
call to `look_at_frame`. Retain all arguments that select the frame.
When dispatching other actions, translate hyphens to underscores in
the method name. Keep the count of earlier records before dispatch.

In `rig/iterm2/driver/labs/term_scenarios/lab_session.py`, replace:

```python
        shift_key = self.context.vnc.calibrate_modifiers(self.context.vm).shift_key
        if key == "Shift+Enter":
            tokens = build_chord_tokens("enter", (shift_key,))
```

with:

```python
        modifiers = self.context.vnc.calibrate_modifiers(self.context.vm)
        shift_key = modifiers.shift_key
        if key == "Shift+Enter":
            tokens = build_chord_tokens("enter", (shift_key,))
        elif key == "Control+q":
            tokens = build_chord_tokens("q", (modifiers.ctrl_key,))
        elif len(key) == 1 and key.isupper():
            tokens = build_chord_tokens(key.lower(), (shift_key,))
```

In `rig/iterm2/driver/labs/term_scenarios/lab_session.py`, replace:

```python
        self.context.vnc.run_tokens(tokens)
```

with:

```python
        self.context.vnc.run_tokens(tokens)

    def _type(self, keys: str) -> None:
        self.context.vnc.run_tokens([token for key in keys for token in ("key", key)])

    def _hold_background(self, _milliseconds: int) -> None:
        """iTerm2 answers when it likes, so live iTerm2 only checks that keys
        typed after a question arrive in order."""
```

In `rig/iterm2/driver/labs/term_scenarios/__init__.py`, replace:

```python
from driver.labs.term_scenarios.lab_session import LabSession
```

with:

```python
from driver.labs.term_scenarios.lab_session import UNTOUCHED_CLIPBOARD, LabSession
```

In `rig/iterm2/driver/labs/term_scenarios/__init__.py`, replace:

```python
    label = context.next_session_id(str(run["name"]))
```

with:

```python
    label = context.next_session_id(str(run["name"]))
    context.vm.write_guest_clipboard(UNTOUCHED_CLIPBOARD)
```

In `rig/iterm2/driver/labs/term_scenarios/__init__.py`, replace:

```python
        context.get_guest_tmux_config_path_from_mode(context.tmux_mode),
```

with:

```python
        context.get_guest_tmux_config_path_from_mode(context.tmux_mode),
        should_allow_clipboard_access=bool(run.get("isClipboardAllowed")),
```

In `rig/iterm2/driver/labs/term_scenarios/__init__.py`, replace:

```python
    plan = json.loads(run_check_script(["runs", scenario, json.dumps(configuration)]))
    measured_answers = read_measured(context.tmux_mode)
```

with:

```python
    measured_answers = read_measured(context.tmux_mode)
    plan = json.loads(run_check_script(["runs", scenario, json.dumps({**configuration, "measured": measured_answers})]))
```

In `rig/iterm2/driver/labs/term_lab.py`, replace:

```python
"""The terminal laboratory in iTerm2: borrowing the terminal and giving it back."""
```

with:

```python
"""The terminal laboratory in iTerm2: setup and cleanup, input, colors and the clipboard."""
```

In `rig/iterm2/driver/labs/term_lab.py`, replace:

```python
    "keyboard-flags",
```

with:

```python
    "keyboard-flags",
    "paste",
    "drain",
    "background",
    "background-typing",
    "clipboard",
    "clipboard-tools",
```

- [x] **Step 4: See them pass**

Run: `python3 -m unittest discover -s rig/iterm2/tests -p 'test_*.py'`

Require all cases to pass, including the landed fence tests and the ATK-74 regression.
Reserve the VM and VNC, then run `just iterm2 term_lab clipboard`.
Require `clipboard-not-allowed` and `clipboard-allowed` in order.
The first must leave the sentinel intact and the second must deliver
the exact text. Keep the run and its preferences evidence with ATK-74.

- [x] **Step 5: Commit**

```sh
git add rig/iterm2
git commit -m "test(term): paste, ask and copy in iTerm2"
```

### Task 13a. Trace both drags and prove the original probe

**Files.** Use `rig/iterm2/driver/{vnc_input,interactive_steps,guest_scripts}.py`,
`driver/iterm_window/__init__.py` and `driver/scenarios/__init__.py`
under `rig/iterm2`. Test in `rig/iterm2/tests/test_pointer_gesture_unit.py`,
`test_vm_and_interactive_unit.py` and the guest scenario tests. Follow
the trace into `rig/probe` if the reader owns the fault. The Orca files
are listed below. Keep `rig/expected` unchanged.

- [ ] **Step 1. Trace the two drag paths independently (ATK-32).**

Reserve the VM and VNC. In plain iTerm2 the press and release were
missing although motion arrived. At `100661e` one of 44 full tmux VM
runs instead dragged from (7,7) to (12,7) after successful fences.
Trace both with the complete scenario, recording versions, geometry,
backing scale, cell and window origins, `_build_pointer_step_specs`,
`build_drag_tokens`, VNC transitions, raw events and the records on
both sides of each F2 boundary in `run_fenced_vnc_step`. Use a fresh
log directory for each run. Keep the first failure and compare it with
the neighboring click and wheel. Do not infer one cause from the other.

```sh
trace=$(mktemp -d) || exit 1
echo "$trace"
RIG_ITERM2_LOG_DIR="$trace" ./rig/iterm2/run.sh capability_probe all \
  > "$trace/report.json" 2> "$trace/run.log" || exit 1
node rig/xterm/src/expected_compare.mjs "$trace/report.json" rig/expected/iterm2.json || exit 1
```

For full tmux use [Step 1 of the procedure](../tmux-color-answers.md#the-procedure).
A run that succeeds after a failure is no explanation. Document both traces in
[what is known](../tmux-color-answers.md#iterm2-left-drag).

- [x] **Step 2. Require the whole drag and repair every demonstrated cause.**

Replay each demonstrated failure at the responsible boundary. Check
`assert_iterm2_pointer_results` rejects motion alone, the misplaced
coordinates, a release in a different step and events out of order.
Require one `left_drag` step with a left press at (12,6), motion with
the button down along row 6 and release at (18,6), in order. Show the negative tests of this check failing before it. Show the test for each
demonstrated cause failing before its repair. With no demonstrated cause,
repair nothing and keep ATK-32 open. Correct the
first wrong transition or coordinate using observed state only. Keep
the other pointer steps and both exit and teardown checks intact.

```sh
python3 -B -m unittest discover -s rig/iterm2/tests -p 'test_pointer_gesture_unit.py' || exit 1
python3 -B -m unittest discover -s rig/iterm2/tests -p 'test_vm_and_interactive_unit.py' || exit 1
python3 -B -m unittest discover -s rig/iterm2/tests -p 'test_*.py' || exit 1
cargo test --locked -p rig-probe || exit 1
git add -A -- rig/iterm2 rig/probe
git diff --cached --check || exit 1
git diff --cached --stat
git commit -m "fix(rig): keep the complete drag in its iTerm2 step" || exit 1
```

- [x] **Step 3. Resolve the separate iTerm2 batch background miss.**

One of those 44 full tmux VM runs exited zero with no batch background
answer. Follow [the procedure](../tmux-color-answers.md#the-procedure)
to trace and repair it before counting any runs. Compare the entire
report even on exit zero. Test the failing order in the guest runner
before the repair. If the trace shows the same dropped startup query
as Orca, pass a batch-only flag through `SessionLaunchSpec` to the
guest runner. Require a complete OSC 11 reply with a bounded wait
before starting that full tmux batch. Reject partial and missing replies.
Do not reuse a clipboard fence as proof of a background reply.

Preserve both OSC 4 rounds before and the one after each clipboard
write. Keep the tested deadlines, per-launch preferences, and normal
app and control-mode behavior. Run the affected suites from Step 2
of the procedure. Commit the demonstrated repair and its tests.

- [x] **Step 4. Reject a group without four live probes.**

Create `rig/orca/test/proof_group.test.mjs` for
`rig/orca/proof_group.mjs`. Drive the coordinator with a fake clock,
four injected sessions and independent append-only logs. Check the
acceptance predicate with times in host monotonic nanoseconds. For
example, start the tests with this group and extend the same fixture
with the failure cases below.

```js
import assert from 'node:assert/strict';
import test from 'node:test';
import { verifyGroup } from '../proof_group.mjs';

function createGroup() {
  return {
    id: 'one', release: 10n, allStarted: 12n, stillRunning: 13n,
    lanes: [0, 1, 2, 3].map((id) => ({
      group: 'one', id, handle: String(id), socket: `s${id}`, directory: `d${id}`,
      ready: BigInt(id + 1), end: 20n, started: true, gated: true,
      liveAtRelease: true, sawSection: true, sawSummaryAtCheck: false,
      complete: true, status: '0\n', exited: true,
    })),
  };
}

test('the same four gated panes must work concurrently and finish', () => {
  assert.doesNotThrow(() => verifyGroup(createGroup()));
  for (const change of [
    { group: 'old' }, { id: 1 }, { ready: 11n }, { end: 10n },
    { liveAtRelease: false }, { gated: false }, { sawSection: false },
    { sawSummaryAtCheck: true }, { started: false }, { complete: false },
    { status: null }, { status: '0extra' }, { exited: false },
  ]) {
    const group = createGroup();
    Object.assign(group.lanes[0], change);
    assert.throws(() => verifyGroup(group));
  }
});
```

Run `node --test rig/orca/test/proof_group.test.mjs`. First see the
missing module. With the exported predicate in place require genuine
failures for bad inputs before completing the checks. Test a missing
lane, crossed identities, duplicate sockets or logs, a failed gate, an
early exit, a timeout, touching or disjoint intervals, pairwise overlap
alone and an absent reply. Exercise cancellation during creation and
after release. Verify every acquired terminal and server is closed.
Keep the separate negative tests in `run_record.test.mjs`.

- [x] **Step 5. Add a bounded rendezvous and hold only for proof groups.**

Implement the [procedure's Step 2](../tmux-color-answers.md#the-procedure),
including the hold of the probes before their background query, in
`rig/orca/proof_group.mjs` and
`rig/orca/labs/support/{terminal_session,color_gate,run_record}.mjs`.
Keep the module import free of CLI effects. Its two arguments are the
new group directory and the root of four warmed targets. Start four
independent `./rig/orca/run.sh --tmux full capability_probe` processes
together, each with its own `CARGO_TARGET_DIR`, socket and terminal.
Save each lane's stdout as `0.jsonl` through `3.jsonl` and stderr
separately. Set a fresh group identity and distinct lane IDs only in
those runners. Write rendezvous details into each private run directory
before creation so the gate in the pane can read them beside `interval`.
Keep the short `d=` command and do not depend on a terminal inheriting
the runner's environment.

Have the gated panes connect to a group-specific local endpoint after
a real complete color response. Reject skipped gates. Require four live
distinct arrivals with matching identities before one common release.
Use `process.hrtime.bigint()` throughout, decimal strings in saved JSON
and `BigInt` when reading them. Bound all waits by the existing runner
deadlines. Mark `allStarted` after seeing a complete flushed section
in each of the four logs. Mark `stillRunning` before the second sweep
and reject any summary in that sweep. Preserve both times, log identities
and counts. Reject a truncated, replaced or reused log. Do not delay any
probe's exit. Retain records until verified even if a lane exits first.

Build `verifyGroup` inputs from these observations and the validated
run-local evidence, never from defaults. Check four unique identities
and paths, one release, `max(ready) <= release < min(end)` and
`release <= allStarted < stillRunning < min(end)`. Require the intended
start, gate, completed report with its own status and actual terminal
exit for every lane. Fail on a missing or mismatched status even if the
shell succeeds. Compare each report to `rig/expected/orca-tmux.json`.
Abort and clean up all peers on failure. Verify ordinary runs never
join a proof group. Keep diagnostics outside compared output.

```sh
node --test rig/orca/test/proof_group.test.mjs || exit 1
node --test "rig/orca/test/*.test.mjs" || exit 1
cargo test --locked -p rig-checks -p rig-probe || exit 1
git add -A -- rig/orca
git diff --cached --check || exit 1
git diff --cached --stat
git commit -m "test(rig): verify four concurrent full tmux probes" || exit 1
```

- [ ] **Step 6. Prove the repaired revision before Task 14.**

Follow [Step 3](../tmux-color-answers.md#step-3-measure-one-clean-revision)
with `BASE` from the start of this branch. Require all 40 unchanged full
tmux matches with OSC 11 replies, validated starts and exits, five
four-way live witnesses and all VM OSC 4 fences. Require 20 consecutive
complete plain VM passes separately. The same 20 full tmux reports count for
the drag only with every drag and color check passing on this clean commit.
The first missed drag stops the series. ATK-32 stays open. No diagnostic run counts.

Save the proof revision, causes, tests, versions, counts and evidence
locations privately. On the first failure preserve it and stop. Diagnose,
reproduce and repair it before restarting a complete series. Keep
Task 14, input landing and labs blocked on missing or invalid evidence.
Preserve the pinned probe and open investigations through migration.

### Task 14: Finish

**Files:**

- Modify: `crates/avandar-tui-term/src/lib.rs`, `crates/avandar-tui-term/README.md`, `docs/term.md`, `docs/architecture.md`, `docs/terminals.md`, `docs/tmux-color-answers.md`, `docs/testing.md`
- Delete: `docs/plans/m3-term-input.md`

- [ ] **Step 1: Docs**

Record the measured results and remaining investigations in
`docs/tmux-color-answers.md` and update `docs/testing.md` for the rig
changes. Preserve the procedure and the distinct historical findings.
Do not claim ATK-30 or ATK-72 closed on the strength of clean traffic.
Review changes since the proof before landing, including any integration
or test fixes. Repeat affected proof after any relevant change.

The crate's front page, whose examples are compiled:

In `crates/avandar-tui-term/src/lib.rs`, replace:

```rust
//! Each part is something an app calls. None of them owns the event loop, draws
//! or starts a thread. crossterm is the only supported backend.
```

with:

```rust
//! [`InputReader`](input::InputReader) reads keys and gives a paste as one event
//! on every platform, [`colors`] asks whether the terminal is dark or light, and
//! [`clipboard`] copies by the best way there is and says what is known about it.
//!
//! Each part is something an app calls. None of them owns the event loop or
//! draws. crossterm is the only supported backend.
```

In `crates/avandar-tui-term/README.md`, replace:

```markdown
after a clean exit, an error or a panic.
```

with:

```markdown
after a clean exit, an error or a panic. Between the two: pastes as one event,
the background color, and the clipboard.
```

Update the existing dependency paragraph of `crates/avandar-tui-term/README.md`.
Keep its platform-specific dependencies, Windows guidance, Rust floor
and mouse feature description. Add ratatui 0.30 without defaults for
the color type. Verify the paragraph against
`cargo tree -p avandar-tui-term --target all --depth 1 -e normal`.

In `crates/avandar-tui-term/README.md`, replace:

```markdown

What is not covered, and why each rule is there, is in the
```

with:

````markdown

## Keys, pastes and the background color

`InputReader` stands where an app called crossterm's `poll` and `read`. A paste
is one event with `\n` for every line break, also on Windows, where the console
types it key by key.

```rust,no_run
use std::time::Duration;

use avandar_tui_term::colors::BackgroundSettings;
use avandar_tui_term::input::{InputReader, KeyOrPaste};
use crossterm::event::{KeyCode, KeyModifiers};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut reader = InputReader::new();
    // After the guard and before the first frame. `None`: the terminal did not say.
    let background =
        reader.request_background(&mut std::io::stdout(), &BackgroundSettings::default())?;
    let is_dark = background.is_none_or(|color| color.is_dark());

    while let Some(input) = reader.next_input(Duration::from_secs(1))? {
        match input {
            KeyOrPaste::Paste(text) => println!("{} lines", text.lines().count()),
            KeyOrPaste::Key(key) if key.code == KeyCode::Char('q') => break,
            _ => {}
        }
    }
    // After long work: drop what was typed meanwhile, but not a request to quit.
    let has_force_quit = reader.discard_pending(|key| {
        key.code == KeyCode::Char('q') && key.modifiers == KeyModifiers::CONTROL
    })?;
    println!("dark: {is_dark}, quit: {has_force_quit}");
    Ok(())
}
```

An app with a loop of its own passes its events through a `BackgroundListener`.

## Copying

A tool of the system can confirm a copy. OSC 52 reaches the terminal over SSH and
cannot. `choose_clipboard_routes` knows which of them can work, and the report
says what is known.

```rust,no_run
use std::time::Duration;

use avandar_tui_term::clipboard::{
    ClipboardPreference, ClipboardSettings, CopyDelivery, choose_clipboard_routes,
    copy_to_clipboard, probe_tmux_clipboard,
};
use avandar_tui_term::environment::TerminalEnvironment;

fn copy(text: &str) -> Result<&'static str, Box<dyn std::error::Error>> {
    let environment = TerminalEnvironment::detect();
    let tmux = environment
        .is_tmux
        .then(|| probe_tmux_clipboard(Duration::from_millis(500)))
        .flatten();
    let routes = choose_clipboard_routes(&environment, tmux, ClipboardPreference::default())?;
    let settings = ClipboardSettings::default();
    let report = copy_to_clipboard(text, &routes, &mut std::io::stdout(), &settings)?;
    Ok(match report.delivery {
        CopyDelivery::Confirmed => "copied",
        CopyDelivery::SentUnconfirmed => "sent to the terminal, not confirmed",
    })
}
```

What is not covered, and why each rule is there, is in the
````

The guide:

In `docs/term.md`, replace:

```markdown
another thread, and drawing somewhere other than standard output.
```

with:

```markdown
another thread, drawing somewhere other than standard output, a paste that
arrives as keys, a color that arrives as keys, and a clipboard that is somewhere
else.
```

In `docs/term.md`, replace:

```markdown

None of them owns the event loop, draws, reads a key or starts a thread.
```

with:

```markdown
| `input` | What was typed or pasted, and throwing away what was typed ahead |
| `colors` | Whether the terminal is dark or light |
| `clipboard` | Which ways to the clipboard are worth trying, and what is known afterwards |

None of them owns the event loop or draws. Only `input` reads keys, when the app
calls it.
```

In `docs/term.md`, replace:

```markdown

## What is not covered
```

with:

```markdown

## Keys and pastes

`InputReader` takes the place of crossterm's `poll` and `read` in the app's own
loop. `next_event` gives every event, and `next_input` only keys and pastes.

**A paste is one event on every platform.** On Unix the guard asks the terminal
for whole pastes. The Windows console has none: it types the text, a press and a
release for each character. What tells it from a person is that more characters
are already there than anyone types between two reads. `input/burst.rs` decides
that over plain values:

- Only what is already there is looked at, so a typed key is never held back.
- Eight characters, Enters and Tabs in a row are a paste, unless they are all the
  same: that is a key held down. Shift belongs to a paste, and so do Ctrl and Alt
  together, which is how AltGr arrives.
- Only once it is a paste does the reader wait, 10 ms at most, for more of it.
- Anything shorter comes back key by key, unchanged.
- The console delivers a character that is not on the keyboard as a release
  without a press. Inside a paste that release counts.

Every paste has `\n` for a line break. One over a million characters arrives in
pieces, and `settings_mut` changes these numbers or turns joining off.

crossterm's `poll` says no after a console record that is no event, such as Shift
or half an emoji, so `CrosstermEvents` reads on until it finds an event or no
records are left.

**An app that was busy** calls `discard_pending`, which throws away what was typed
at a screen that is no longer there. It shows every key to the app first, so that
Ctrl+Q still quits.

Events sit in two queues. `returned` has keys that turned out to be no paste, and
`unread` has events that were read and not looked at yet, for example the one
that ended a run. Both come before anything new, in the order they arrived.

## Dark or light

A terminal answers a background query with bytes that crossterm turns into typed
keys: Alt+`]`, then `11;rgb:1212/2727/3838`, then Ctrl+G. An app that asks and
does not catch them gets a dozen keys that nobody typed.

`InputReader::request_background` writes the query and waits up to 200 ms. What
else is typed meanwhile comes back from the next calls. For two seconds it goes
on catching an answer that comes late, which `take_late_background` returns. Such
an answer ends no wait: an app that waits for minutes at a time keeps its waits
short for those two seconds, or draws the new theme with the next event.
`BackgroundListener` is the same for an app with a loop of its own.

An app asks once on entry when color is enabled. On `None` it draws
with the unknown palette. A slow answer can still arrive. In tmux 3.8,
a query made before the attached terminal reports its background is
dropped and gets no late reply. To get the color after a dropped query,
ask again explicitly once the terminal is ready, for example after
`resume`. The reader never retries on its own.

Until `11;rgb:` is complete the keys may be a person's, so they are held for 50 ms
at most and then given back. That is the longest an Esc can be late, and only
while an answer is awaited. From there on it is an answer: it is swallowed whole,
also when it is malformed. When an app asks twice, both answers are caught.

`is_dark` compares the relative luminance with 0.179, where black and white text
are equally readable. No answer is an answer too: Windows and tmux 3.3a give none,
and the app uses its palette for an unknown terminal.

## Copying

There are two ways to a clipboard. A tool of the system fills the one of the
machine the app runs on, and says whether it worked. OSC 52 asks the terminal,
wherever that is, and nobody says anything. `choose_clipboard_routes` lists what
is worth trying, best first:

| Session | Routes |
| --- | --- |
| Local | The system's tool, then OSC 52. Inside tmux too, because stock tmux drops OSC 52. |
| Local, inside tmux, with `TmuxRoute` | OSC 52 only, for an app that follows whoever is attached |
| Over SSH | OSC 52 only. A tool there would fill the wrong clipboard. |

**Unknown is not blocked.** `probe_tmux_clipboard` asks tmux for the two options
that decide, and for a client in control mode, which gets every byte an app
writes. A tmux that says no to all three is a block: nothing is written and the
app can name `set-clipboard on`. A tmux that does not answer is not, and both
forms of the sequence are sent.

**An app says what is known.** `Confirmed` means that a tool took the text and
ended well. OSC 52 is never more than `SentUnconfirmed`. A text over 74,000 bytes
is refused for OSC 52 before its first byte, because a longer sequence is more
than some terminals take.

A tool gets its text from a helper thread, so that one that reads nothing cannot
hold the app for longer than `command_timeout`. PowerShell gets the base64 of the
UTF-8 text on its input, never in its command, and sets it as one value. A text
with a NUL character fails that route before anything is written, because a
Windows text value would end there. `pbcopy` is started with a UTF-8 locale,
because without one it reads the text as Mac OS Roman.

## What is not covered
```

In `docs/term.md`, replace:

```markdown
- Two processes that share a terminal do not know of each other.
```

with:

```markdown
- Two processes that share a terminal do not know of each other.
- On Windows a paste shorter than eight characters arrives as keys, and eight keys
  sent in one write by a script look like a paste. crossterm may lose a character
  above U+FFFF there, for example an emoji, because the console sends it in halves.
- On macOS and Linux, a key that arrives in the same moment as a new window size
  is read together with the next key. crossterm 0.29 hands over the size and looks
  at the keys again only when another one comes.
- An answer to a color query that comes after the two seconds, or after the app
  has ended, looks like typing. An app does not exit while it waits for one.
- A tmux session that was started locally and is attached over SSH still looks
  local, so a tool on the first machine gets the text.
```

In `docs/term.md`, replace:

```markdown
| `p` | Turns whole pastes on, and off again |
```

with:

```markdown
| `p` | Turns whole pastes on, and off again |
| `b` | Asks for the background color again |
| `c` | Copies a known text. `C` copies one that is too long for OSC 52. |
| `d` | Waits like a busy app, then throws away what was typed. Ctrl+Q in it quits. |
```

In `docs/term.md`, replace:

```markdown
from before and after, so a test compares the terminal with itself, and the
terminal's own mode reports from after. Every scenario then types a line, clicks and changes
the focus after the lab has ended, and reads what a shell would have read: only
the line may be there.

The scenarios are plain data in `rig/xterm/src/labs/term_lab/runs.mjs`, and the
checks are in `checks.mjs` beside it. The browser harness, Orca and iTerm2 only
bring the keys and collect the evidence, so all of them assert the same.
```

with:

```markdown
from before and after, and the terminal's mode reports after the run.
`--environment` sets a variable for that child, for
example `SSH_TTY=lab` to copy through the terminal only, and `--stub-tools` puts
copies of the lab in the place of the system's clipboard tools, which log what
they are given. No run touches the clipboard of the machine it runs on, except on
the CI runner for Windows and in the virtual machine for iTerm2.

Every scenario then types a line, clicks and changes the focus after the lab has
ended, and reads what a shell would have read: only the line may be there.

The scenarios are plain data in `runs.mjs` and `input_runs.mjs` in
`rig/xterm/src/labs/term_lab/`, and the checks are in `checks.mjs` and
`input_checks.mjs` beside them. Terminals differ in colors and pastes, so those
checks read what to expect from `rig/expected`. The browser harness, Orca and
iTerm2 only bring the keys and collect the evidence, so all of them assert the
same.
```

The dependency and what was measured on Windows. Both are true because the proofs of Tasks 3 and 11 held:

In `docs/architecture.md`, replace:

```markdown
├── avandar-tui-term/   the terminal: borrowing it, giving it back, panics
```

with:

```markdown
├── avandar-tui-term/   the terminal: borrowing it, panics, input, colors, clipboard
```

In `docs/architecture.md`, replace:

```markdown
| `avandar-tui-term` | Borrowing the terminal and giving it back, keyboard flags, clipboard | none |
```

with:

```markdown
| `avandar-tui-term` | Borrowing the terminal and giving it back, typed keys and pastes, light or dark, clipboard | none |
```

In `docs/architecture.md`, replace:

```markdown
hook that knows whose terminal it is, and a writer for the output the app draws
on. It has no default features. `mouse` adds the guard's mouse step.
```

with:

```markdown
hook that knows whose terminal it is, a writer for the output the app draws on, a
reader that joins pastes, the terminal's background color, and the clipboard. It
has no default features. `mouse` adds the guard's mouse step.
```

In `docs/architecture.md`, replace:

```markdown
| `ratatui-mouse` | Behind `mouse`: the sequences that turn mouse reporting on and off |

Its laboratory uses `ratatui` and `serde_json`, and on Unix `rustix`, to compare
the line settings from before and after a run, and read the terminal's mode
reports after it.
```

with:

```markdown
| `ratatui` | Only its color type, which a background color turns into. No default features. |
| `ratatui-mouse` | Behind `mouse`: the sequences that turn mouse reporting on and off |

Its laboratory uses `ratatui`'s crossterm backend and `serde_json`, and on Unix
`rustix`, to count typed keys, compare the line settings before and after a
run and check the terminal's mode reports after it.
```

In `docs/terminals.md`, replace:

```markdown
| Input and paste | crossterm reads console input records, not raw VT bytes. `OSC 11 ; ?` goes unanswered across ConPTY (2 s timeout selects the no-answer palette), `bracketedPasteMode` stays off, and a paste arrives as `Press`+`Release` `Key` events in a single console read burst (`burst_press_count == 10` for a 10-character paste). |
```

with:

```markdown
| Input and paste | crossterm reads console input records, not raw VT bytes. `OSC 11 ; ?` goes unanswered across ConPTY (2 s timeout selects the no-answer palette), `bracketedPasteMode` stays off, and a paste arrives as `Press`+`Release` `Key` events in a single console read burst (`burst_press_count == 10` for a 10-character paste). `InputReader` joins them into one paste, as [`term.md`](term.md#keys-and-pastes) describes. |
```

Run: `cargo test -p avandar-tui-term --all-features`

Expected: PASS, all unit tests through Task 10 and at least 8 documentation tests.

```sh
git add docs crates/avandar-tui-term
git commit -m "docs: explain pastes, the background color and copying"
```

- [ ] **Step 2: Mechanical checks**

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps
just lint-targets
./scripts/ci/check-features.sh
npm --prefix rig/xterm test
node --test "rig/orca/test/*.test.mjs"
python3 -B -m unittest discover -s rig/iterm2/tests -p 'test_*.py'
```

Expected: every command exits 0. Keep the recorded Rust and lab baselines, all new cases and at least 8 documentation tests. CI's Linux job lints with Rust 1.88, so run the second command once more as `cargo +1.88.0 clippy` with the same arguments. Fix what they report, then run all of them again.

- [ ] **Step 3: Terminal layers**

Layers 3 and 4, on the machine and in the Linux floor container, where tmux 3.3a answers no question about the background:

```sh
just xterm term_lab
just xterm-tmux stock term_lab
just xterm-tmux full term_lab
just linux ./rig/xterm/run.sh term_lab
just linux ./rig/xterm/run-tmux.sh stock term_lab
just linux ./rig/xterm/run-tmux.sh full term_lab
```

Layer 5, on a Mac where Orca is open:

```sh
just orca term_lab
just orca --tmux stock term_lab
just orca --tmux full term_lab
```

Layer 6, on the machine with the `tuikit-macos` virtual machine:

```sh
just iterm2 term_lab
just iterm2 --tmux stock term_lab
just iterm2 --tmux full term_lab
just iterm2 --tmux cc-stock term_lab
just iterm2 --tmux cc-full term_lab
```

Each passes when it exits 0. Its report lists the 14 scenarios of the guard and these:

| Where | New scenarios |
| --- | --- |
| xterm.js on macOS and Linux | All 8 |
| The same with tmux | 6: not `background-late` and `clipboard-tools` |
| Orca | 3: `drain`, `background`, `background-typing`. With stock tmux also `clipboard`. |
| iTerm2 | 6: not `background-late` and `clipboard-refused` |

Layer 7 is CI, in Step 5: on Windows not `background-late` and `clipboard-refused` either.

In iTerm2 `clipboard` runs twice: once as iTerm2 is installed, where the guest's clipboard has to stay as it was, and once with its setting that lets apps in a terminal set the clipboard. The driver changes that setting and puts it back.

- [ ] **Step 4: Check proof ancestry and remove this plan**

Set `PROOF_REV` from the revision recorded by the qualifying series.
Inspect all changes since that commit, including any integration fixes.
Keep the baselines unchanged and repeat affected proof after relevant
changes. Recheck before landing if the branch moves.

```sh
git merge-base --is-ancestor "${PROOF_REV:?missing original proof}" HEAD || exit 1
git diff --exit-code "$PROOF_REV" HEAD -- rig/expected || exit 1
git diff "$PROOF_REV" HEAD -- rig crates/avandar-tui-term Cargo.toml Cargo.lock
```

After verifying the evidence still holds, remove the plan.

```sh
git rm docs/plans/m3-term-input.md
git commit -m "docs: remove the finished m3-term-input plan"
```

- [ ] **Step 5: Push and wait for CI**

```sh
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: every job succeeds. The slice has landed when `main` has these commits.
