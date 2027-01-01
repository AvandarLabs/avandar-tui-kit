# `m8-agent-control` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** `avandar-tui-agent` starts, types into and stops a real agent in a
terminal pane, says what became of every prompt, and joins the umbrella crate.

**Architecture:** A transport is whatever an agent runs in, behind a small
trait. One controller holds the rules that are the same for every agent and
transport, and one queue decides which of an app's items become prompts. A
terminal pane is a transport behind the feature `pty`. A stub that writes down
what it gets stands in for an agent in every test.

**Tech Stack:** Rust 1.88, edition 2024, the standard library. Behind `pty`:
`avandar-tui-pty`. Dev-dependencies: `crossterm` 0.29, `serde_json` 1, and
`crossterm_winapi` 0.9 on Windows.

**Repository:** `AvandarLabs/avandar-tui-kit`, from `main`.

**Specs:** [roadmap, M8](../specs/roadmap.md#m8-avandar-tui-agent), the
architecture spec's [umbrella crate](../specs/architecture.md#the-umbrella-crate),
and the agent spec:
[status and transport](../specs/avandar-tui-agent.md#status-and-transport),
[the controller](../specs/avandar-tui-agent.md#the-controller),
[the queue](../specs/avandar-tui-agent.md#the-queue),
[the pane transport](../specs/avandar-tui-agent.md#the-pane-transport),
[errors](../specs/avandar-tui-agent.md#errors),
[what is never printed](../specs/avandar-tui-agent.md#what-is-never-printed),
[test plan](../specs/avandar-tui-agent.md#test-plan),
[pending proofs](../specs/avandar-tui-agent.md#pending-proofs).

---

## Before you start

Follow the [toolkit checks](README.md#toolkit-checks), including the lab setup and Python check.

This slice needs `m8-agent-core` and `m10-keys`. The second only comes first
because both edit `docs/terminals.md` and `docs/testing.md`. Through the core it
also needs `m7-pty-render`. All three have landed when these hold:

```sh
ls docs/plans/m8-agent-core.md docs/plans/m10-keys.md docs/plans/m7-pty-render.md
# No such file or directory, three times
grep -c 'build_launch_spec' crates/avandar-tui-agent/src/lib.rs    # 1 or more
grep -c '^pty = ' crates/avandar-tui-kit/Cargo.toml                # 1
```

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| The pty crate has the names under Consumes | `cargo doc -p avandar-tui-pty --no-deps` and the crate's page, or Task 3, which does not compile otherwise | Follow the pty crate. Only `src/pane/` and `tests/pane/support.rs` name its types. |
| On Windows a pane sees its child ask for bracketed paste, and the child gets the markers | The row "Input and paste" under [Windows](../terminals.md#windows) and what the pty slice wrote there | Prompts are typed there, after the wait. In `tests/pane/` make `start_asking` return `started_at + DEFAULT_PASTE_WAIT` on Windows, and expect the typed form there. Proof 2 asks for the prompt, not for the markers. |
| `pane_lab` takes `--child` and `--writes`, Ctrl+] then `w` queues the file, and it logs each write and each result | `cargo run -p avandar-tui-pty --all-features --example pane_lab -- --help` | Change the arguments, the key and the names of the records in the scenarios of Task 7 |
| The scenarios of the lab start it with `withPaneLab` in `rig/xterm/src/labs/pane_lab/session.mjs` and with `open_pane_lab` in `rig/iterm2/driver/labs/pane_lab.py` | `grep -n 'withPaneLab\|open_pane_lab' -r rig` | Follow those files in Task 7. Only the two scenario files of this slice call them. |
| The umbrella has the feature `pty` | `grep -n '^pty\|^default' crates/avandar-tui-kit/Cargo.toml` | Task 8 adds `"avandar-tui-agent?/pty"` to whatever that line has |

## Interfaces

### Consumes

From this crate's core: `AgentAdapter`, `AgentIntent`, `PasteMode`,
`InputSequence`, `InputWrite`, `LaunchRequest`, `LaunchSpec`,
`build_launch_spec`, `AgentStatus`, `AgentExit`, `AgentError` and
`TransportAction`.

From `avandar-tui-pty`, behind `pty`:

```rust
impl Pane {
    pub fn new(settings: PaneSettings) -> Self;
    pub fn spawn(&mut self, command: &PaneCommand) -> Result<(), PtyError>;
    pub fn status(&self) -> Option<PaneStatus>;
    pub fn child_pid(&self) -> Option<u32>;
    pub fn shutdown(&mut self) -> Result<ShutdownReport, PtyError>;
    pub fn write(&mut self, writes: &[PaneWrite]) -> Result<(), PtyError>;
    pub fn write_tracked(&mut self, writes: &[PaneWrite]) -> Result<WriteId, PtyError>;
    pub fn take_write_results(&mut self) -> Vec<WriteResult>;
    pub fn recent_writes(&self) -> Vec<PaneWriteRecord>;
    pub fn live_text(&self) -> String;
    pub fn modes(&self) -> PaneModes;
    pub fn resize(&mut self, size: Size) -> Result<bool, PtyError>;
    pub fn scroll_by(&mut self, rows: i32) -> i32;
    pub fn scroll_to_start(&mut self);
    pub fn scroll_to_end(&mut self);
    pub fn page_rows(&self) -> u16;
}
```

and `PaneCommand::{new, with_arguments, with_directory, with_environment}`,
`PaneEnvironment::{cleared, with_allowed_names, with_allowed_prefixes,
with_variable}`, `PaneWrite`, `PaneStatus`, `PaneExit`, `PaneSettings`,
`WriteId`, `WriteOutcome`, `WriteResult`, `PtyError`. For the tests:
`PaneSettings::shutdown` and `PtyError::Contain`. For the lab: the program
`pane_lab` and its files under `rig/`.

### Produces

Every type is at the crate root, and the modules are private. Doc comments and
`#[must_use]` are left out here. Some functions are also `const` in the code,
because the workspace's lints ask for it. Nothing changes for a caller.

`transport`:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SendId(/* private */);

impl SendId {
    pub const fn new(number: u64) -> Self;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SendOutcome {
    Written,
    NotSent,
    PartlySent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SendResult {
    pub id: SendId,
    pub outcome: SendOutcome,
}

pub trait AgentTransport: Send {
    fn spawn(&mut self, spec: &LaunchSpec) -> Result<(), AgentError>;
    fn send(&mut self, input: InputSequence) -> Result<SendId, AgentError>;
    fn forward(&mut self, input: InputSequence) -> Result<(), AgentError>;
    fn take_send_results(&mut self) -> Vec<SendResult>;
    fn status(&self) -> AgentStatus;
    fn shutdown(&mut self) -> Result<(), AgentError>;
    fn snapshot(&self) -> String;
    fn is_paste_bracketed(&self) -> bool {
        true
    }
    fn child_pid(&self) -> Option<u32> {
        None
    }
    fn resize(&mut self, rows: u16, columns: u16) -> Result<(), AgentError> {
        let _ = (rows, columns);
        Ok(())
    }
    fn scroll_by(&mut self, rows: i32) -> i32 {
        let _ = rows;
        0
    }
    fn scroll_to_start(&mut self) {}
    fn scroll_to_end(&mut self) {}
    fn page_rows(&self) -> u16 {
        0
    }
}

impl<T: AgentTransport + ?Sized> AgentTransport for Box<T> { /* forwards */ }
```

`controller`:

```rust
pub struct AgentController<T> { /* private */ }

impl<T: AgentTransport> AgentController<T> {
    pub fn new(adapter: Arc<dyn AgentAdapter>, transport: T) -> Self;
    pub fn with_paste_wait(self, paste_wait: Duration) -> Self;
    pub fn prepare(&self, request: &LaunchRequest) -> Result<LaunchSpec, AgentError>;
    pub fn spawn(&mut self, spec: &LaunchSpec, now: Instant) -> Result<(), AgentError>;
    pub fn launch(
        &mut self,
        request: &LaunchRequest,
        now: Instant,
    ) -> Result<LaunchSpec, AgentError>;
    pub fn paste_mode(&self, now: Instant) -> Option<PasteMode>;
    pub fn next_deadline(&self) -> Option<Instant>;
    pub fn type_text(&mut self, text: &str, now: Instant) -> Result<SendId, AgentError>;
    pub fn submit(&mut self) -> Result<SendId, AgentError>;
    pub fn send_prompt(&mut self, text: &str, now: Instant) -> Result<SendId, AgentError>;
    pub fn run_command(
        &mut self,
        name: &str,
        text: &str,
        now: Instant,
    ) -> Result<SendId, AgentError>;
    pub fn start_new_session(&mut self, now: Instant) -> Result<SendId, AgentError>;
    pub fn forward_input(&mut self, bytes: Vec<u8>) -> Result<(), AgentError>;
    pub fn take_send_results(&mut self) -> Vec<SendResult>;
    pub fn shutdown(&mut self) -> Result<(), AgentError>;
    pub fn has_pending_cleanup(&self) -> bool;
    pub fn has_submitted(&self) -> bool;
    pub fn status(&self) -> AgentStatus;
    pub fn adapter(&self) -> &Arc<dyn AgentAdapter>;
    pub const fn transport(&self) -> &T;
    pub const fn transport_mut(&mut self) -> &mut T;
}

pub const DEFAULT_PASTE_WAIT: Duration = Duration::from_secs(5);
```

`queue`:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryMode {
    Eager,
    Hold,
    SendAll,
}

#[derive(Clone, PartialEq, Eq)]
pub struct QueueSelection<'a, T> {
    pub prompts: Vec<Vec<&'a T>>,
    pub held_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PromptOutcome {
    Sent {
        item_ids: Vec<String>,
    },
    Returned {
        item_ids: Vec<String>,
    },
    Uncertain {
        item_ids: Vec<String>,
    },
}

#[derive(Debug, Clone, Default)]
pub struct PromptQueue { /* private */ }

impl PromptQueue {
    pub fn new() -> Self;
    pub fn from_held(held_ids: impl IntoIterator<Item = String>) -> Self;
    pub fn seed_baseline(&mut self, existing_ids: impl IntoIterator<Item = String>);
    pub fn request_now(&mut self, item_ids: impl IntoIterator<Item = String>);
    pub fn select<'a, T>(
        &self,
        open_items: &'a [T],
        to_id: impl Fn(&T) -> &str,
        mode: DeliveryMode,
    ) -> QueueSelection<'a, T>;
    pub fn mark_pending(
        &mut self,
        send_id: SendId,
        item_ids: impl IntoIterator<Item = String>,
    );
    pub fn settle(&mut self, result: SendResult) -> Option<PromptOutcome>;
    pub fn put_back(&mut self, item_ids: impl IntoIterator<Item = String>);
    pub fn abandon_pending(&mut self) -> Vec<String>;
}

#[derive(Debug, Clone, Default)]
pub struct ReplyWatcher { /* private */ }

impl ReplyWatcher {
    pub fn new() -> Self;
    pub fn observe<'a, T>(
        &mut self,
        replies: &'a [T],
        to_id: impl Fn(&T) -> &str,
    ) -> Vec<&'a T>;
}
```

`pane`, behind `pty`:

```rust
pub struct PaneTransport { /* private */ }

impl PaneTransport {
    pub fn new(pane: Pane, environment: PaneEnvironment) -> Self;
    pub const fn pane(&self) -> &Pane;
    pub const fn pane_mut(&mut self) -> &mut Pane;
}

impl AgentTransport for PaneTransport { /* ... */ }

impl From<InputWrite> for PaneWrite { /* same settle, same bytes */ }

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PaneLaunch {
    pub command: PaneCommand,
    pub has_first_prompt: bool,
}

impl PaneLaunch {
    pub fn from_spec(spec: &LaunchSpec, environment: &PaneEnvironment) -> Self;
}
```

Of the core's `AgentError`, this slice is the first to return `NotRunning`,
`NotReady`, `AlreadyRunning`, `CleanupPending` and `Transport`.

Features: `pty` in the crate, and `agent`, `resume-evidence` and `uuid` in the
umbrella, where the crate is `agent`.

## Files

Paths in the first part are below `crates/avandar-tui-agent/`.

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/transport.rs` | Create | `AgentTransport`, `SendId`, `SendOutcome`, `SendResult` |
| `src/recording_transport.rs` | Create | Tests only: a transport that writes down each call |
| `src/controller/mod.rs` | Create | `AgentController`: the rules that hold for every agent |
| `src/controller/readiness.rs` | Create | When text can be sent, from the start time and the pane's answer |
| `src/controller/submissions.rs` | Create | Whether anything was submitted to the latest agent |
| `src/controller/tests.rs` | Create | Each cell of the state table |
| `src/pane/mod.rs` | Create | `PaneTransport`, and errors of a pane as errors of an agent |
| `src/pane/launch.rs` | Create | `PaneLaunch`: a launch as a command of a pane |
| `src/pane/ledger.rs` | Create | Which write of the pane is which `SendId` |
| `src/pane/tests.rs` | Create | What a pane transport prints and answers without an agent |
| `src/queue/mod.rs`, `src/queue/reply_watcher.rs` | Create | `PromptQueue`, `ReplyWatcher` |
| `src/queue/tests.rs` | Create | The queue alone, then behind a controller |
| `src/lib.rs`, `Cargo.toml`, `README.md` | Change | The new modules, the feature `pty`, what the crate has now |
| `examples/stub_agent.rs`, `examples/stub_agent/*.rs` | Create | The agent of every test: it logs what it gets |
| `examples/input_script.rs` | Create | What an adapter writes for an intent, for the lab |
| `tests/pane/{main,support,input,life,delivery,shim}.rs` | Create | A controller, a real pane and the stub |
| `tests/public_api.rs` | Change | An adapter and a transport of the app's own, joined |

The other files:

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `crates/avandar-tui-pty/examples/pane_lab/{app,args}.rs` | Change | The lab tells its child where to log |
| `rig/xterm/src/labs/pane_lab.mjs` | Change | The rows of A1 to A5 |
| `rig/xterm/src/labs/pane_lab/agent_programs.mjs`, `rig/xterm/src/labs/pane_lab/agents.mjs` | Create | The two programs of the agent crate, and the five scenarios |
| `rig/iterm2/driver/labs/pane_lab.py` | Change | The same rows |
| `rig/iterm2/driver/labs/pane_agents/{__init__,programs,scenarios}.py` | Create | The same scenarios in iTerm2 |
| `rig/iterm2/tests/test_pane_agents_unit.py` | Create | Their judgment, without a virtual machine |
| `crates/avandar-tui-kit/{Cargo.toml,src/lib.rs}` | Change | The features `agent`, `resume-evidence` and `uuid`, and the glue with `pty` |
| `crates/avandar-tui-kit/tests/agent.rs` | Create | Each of them reaches the crate |
| `Cargo.toml`, `Cargo.lock`, `README.md` | Change | The crate as a dependency of the workspace, and its row in the table |
| `docs/agent.md`, `docs/architecture.md`, `docs/testing.md`, `docs/terminals.md` | Change | The parts above, and what was measured |
| `docs/plans/m8-agent-control.md` | Delete | This plan |

## Rules for this slice

- **Never start a real agent**, not even to look at it. The stub agent takes its
  place in every test and in the lab.
- `docs/terminals.md`, `docs/testing.md` and the files of `pane_lab` are edited
  by one slice at a time. Rebase onto `main` first.
- Both proofs on Windows run on the runner, in Task 5. The tasks after it build
  on their answer.

## Tasks

### Task 1: What an agent runs in

**Files:**

- Create: `crates/avandar-tui-agent/src/transport.rs`,
  `src/recording_transport.rs`
- Change: `crates/avandar-tui-agent/src/lib.rs`

- [ ] **Step 1: Write the failing test and the transport that every later test uses**

`RecordingTransport` runs nothing: it writes down each call, and a test decides
when a sequence gets its result.

Create `crates/avandar-tui-agent/src/transport.rs`:

```rust
//! What an agent runs in, and what becomes of the input sent there.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LaunchCommand, recording_transport::RecordingTransport};

    fn direct_spec() -> LaunchSpec {
        let command = LaunchCommand::Direct {
            program: "agent".into(),
            arguments: Vec::new(),
        };
        LaunchSpec::new(command, "work")
    }

    /// Through a trait object in a box. A method that the box did not pass on
    /// would do what the trait's default does.
    #[test]
    fn a_boxed_transport_passes_every_method_on() {
        let mut inner = RecordingTransport::new();
        inner.is_paste_bracketed = false;
        let mut boxed: Box<dyn AgentTransport> = Box::new(inner);

        boxed.spawn(&direct_spec()).unwrap();
        assert_eq!(boxed.status(), AgentStatus::Running);
        let send_id = boxed.send(InputSequence::from_keys(b"a")).unwrap();
        boxed.forward(InputSequence::from_keys(b"b")).unwrap();
        boxed.resize(5, 40).unwrap();
        assert_eq!(boxed.scroll_by(-3), -3);
        boxed.scroll_to_start();
        boxed.scroll_to_end();
        boxed.shutdown().unwrap();

        assert_eq!(
            boxed.snapshot(),
            "spawn send:a forward:b resize:5x40 scroll:-3 start end shutdown"
        );
        assert_eq!(boxed.status(), AgentStatus::NotStarted);
        assert!(!boxed.is_paste_bracketed());
        assert_eq!(boxed.child_pid(), Some(RecordingTransport::CHILD_PID));
        assert_eq!(boxed.page_rows(), RecordingTransport::PAGE_ROWS);
        let not_sent = SendResult {
            id: send_id,
            outcome: SendOutcome::NotSent,
        };
        assert_eq!(boxed.take_send_results(), [not_sent]);
        assert_eq!(boxed.take_send_results(), []);
    }
}
```

Create `crates/avandar-tui-agent/src/recording_transport.rs`:

```rust
//! A transport for tests: no process, every call written down, and results
//! that arrive when the test says so.

use crate::{
    AgentError, AgentStatus, AgentTransport, InputSequence, LaunchSpec, SendId, SendOutcome,
    SendResult, TransportAction,
};

/// Writes down what it is asked to do.
#[derive(Debug)]
pub struct RecordingTransport {
    /// Every call that does something, in order. Bytes are shown escaped.
    pub calls: Vec<String>,
    /// Every sequence that was sent, with its id.
    pub sent: Vec<(SendId, InputSequence)>,
    /// What [`AgentTransport::status`] reports. A start and a shutdown set it.
    pub status: AgentStatus,
    /// Whether the agent has asked for bracketed paste.
    pub is_paste_bracketed: bool,
    /// What the next start fails with.
    pub next_spawn_error: Option<AgentError>,
    /// How many shutdowns fail from now on.
    pub failing_shutdown_count: usize,
    waiting: Vec<SendId>,
    results: Vec<SendResult>,
    last_number: u64,
}

impl RecordingTransport {
    pub const CHILD_PID: u32 = 77;
    pub const PAGE_ROWS: u16 = 23;

    pub const fn new() -> Self {
        Self {
            calls: Vec::new(),
            sent: Vec::new(),
            status: AgentStatus::NotStarted,
            is_paste_bracketed: true,
            next_spawn_error: None,
            failing_shutdown_count: 0,
            waiting: Vec::new(),
            results: Vec::new(),
            last_number: 0,
        }
    }

    /// Gives the oldest waiting sequence its result.
    pub fn settle_next(&mut self, outcome: SendOutcome) {
        let id = self.waiting.remove(0);
        self.results.push(SendResult { id, outcome });
    }

    fn drop_waiting(&mut self) {
        while !self.waiting.is_empty() {
            self.settle_next(SendOutcome::NotSent);
        }
    }

    fn record_writes(&mut self, call: &str, input: &InputSequence) {
        let writes: Vec<String> = input
            .writes()
            .iter()
            .map(|write| write.bytes.escape_ascii().to_string())
            .collect();
        self.calls.push(format!("{call}:{}", writes.join("|")));
    }
}

impl AgentTransport for RecordingTransport {
    fn spawn(&mut self, _spec: &LaunchSpec) -> Result<(), AgentError> {
        self.calls.push("spawn".to_owned());
        if let Some(error) = self.next_spawn_error.take() {
            return Err(error);
        }
        self.status = AgentStatus::Running;
        Ok(())
    }

    fn send(&mut self, input: InputSequence) -> Result<SendId, AgentError> {
        self.record_writes("send", &input);
        self.last_number += 1;
        let send_id = SendId::new(self.last_number);
        self.waiting.push(send_id);
        self.sent.push((send_id, input));
        Ok(send_id)
    }

    fn forward(&mut self, input: InputSequence) -> Result<(), AgentError> {
        self.record_writes("forward", &input);
        Ok(())
    }

    fn take_send_results(&mut self) -> Vec<SendResult> {
        std::mem::take(&mut self.results)
    }

    fn status(&self) -> AgentStatus {
        self.status
    }

    fn shutdown(&mut self) -> Result<(), AgentError> {
        self.calls.push("shutdown".to_owned());
        self.drop_waiting();
        if self.failing_shutdown_count > 0 {
            self.failing_shutdown_count -= 1;
            return Err(AgentError::Transport {
                action: TransportAction::Shutdown,
                source: "still alive".into(),
            });
        }
        self.status = AgentStatus::NotStarted;
        Ok(())
    }

    fn snapshot(&self) -> String {
        self.calls.join(" ")
    }

    fn is_paste_bracketed(&self) -> bool {
        self.is_paste_bracketed
    }

    fn child_pid(&self) -> Option<u32> {
        Some(Self::CHILD_PID)
    }

    fn resize(&mut self, rows: u16, columns: u16) -> Result<(), AgentError> {
        self.calls.push(format!("resize:{rows}x{columns}"));
        Ok(())
    }

    fn scroll_by(&mut self, rows: i32) -> i32 {
        self.calls.push(format!("scroll:{rows}"));
        rows
    }

    fn scroll_to_start(&mut self) {
        self.calls.push("start".to_owned());
    }

    fn scroll_to_end(&mut self) {
        self.calls.push("end".to_owned());
    }

    fn page_rows(&self) -> u16 {
        Self::PAGE_ROWS
    }
}
```

In `crates/avandar-tui-agent/src/lib.rs`, replace:

```rust
mod quote;
```

with:

```rust
mod quote;
#[cfg(test)]
mod recording_transport;
```

In `crates/avandar-tui-agent/src/lib.rs`, replace:

```rust
mod status;
```

with:

```rust
mod status;
mod transport;
```

- [ ] **Step 2: Run it and see it fail**

Run: `cargo test -p avandar-tui-agent --all-features --lib transport`

Expected: FAIL. The crate does not compile: unresolved imports
`crate::AgentTransport`, `crate::SendId` and the types beside them.

- [ ] **Step 3: Write the trait**

A sequence is only ever named and counted here. Whether an agent read it is not
something a transport can know, so no type says it.

In `crates/avandar-tui-agent/src/transport.rs`, replace:

```rust
//! What an agent runs in, and what becomes of the input sent there.
```

with:

```rust
//! What an agent runs in, and what becomes of the input sent there.

use crate::{AgentError, AgentStatus, InputSequence, LaunchSpec};

/// Names one sequence. Counts up within one transport, across every agent it
/// starts, and is never used twice there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SendId(u64);

impl SendId {
    /// The id with this number, for a transport that hands out its own.
    #[must_use]
    pub const fn new(number: u64) -> Self {
        Self(number)
    }
}

/// What became of a sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SendOutcome {
    /// Every byte was written to the agent's terminal. Not that the agent
    /// read it.
    Written,
    /// Not one byte of the sequence left.
    NotSent,
    /// Some bytes left. Never send it again without asking a person.
    PartlySent,
}

/// One sequence and what became of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SendResult {
    /// The sequence.
    pub id: SendId,
    /// What became of it.
    pub outcome: SendOutcome,
}

/// Something an agent runs in. Object safe. Its errors hold no typed text and
/// no launch value.
pub trait AgentTransport: Send {
    /// Starts an agent. On an error, no process is left behind.
    ///
    /// # Errors
    ///
    /// [`AgentError::Transport`], or [`AgentError::Unsupported`] for a launch
    /// this platform cannot do. [`AgentError::CleanupPending`] while something
    /// an ended agent started is alive, or may be.
    fn spawn(&mut self, spec: &LaunchSpec) -> Result<(), AgentError>;

    /// Queues a sequence and returns at once with its name. Writes keep their
    /// order, each waits its settle time, and nothing sent later comes between
    /// them.
    ///
    /// # Errors
    ///
    /// [`AgentError::Transport`] when the process can take no more input.
    /// Nothing was queued, and no result will follow.
    fn send(&mut self, input: InputSequence) -> Result<SendId, AgentError>;

    /// Queues a sequence that nobody waits for, such as a key. It keeps its
    /// place among the others and has no result.
    ///
    /// # Errors
    ///
    /// Those of [`AgentTransport::send`].
    fn forward(&mut self, input: InputSequence) -> Result<(), AgentError>;

    /// The results since the last call, in the order the sequences were
    /// queued. Every [`SendId`] gets exactly one. A sequence still waiting
    /// when its agent ends, or when it is shut down, gets one then. Results
    /// stay here until taken, also after another agent was started.
    fn take_send_results(&mut self) -> Vec<SendResult>;

    /// What is known about the process now.
    fn status(&self) -> AgentStatus;

    /// Stops the process and everything attached to it. `Ok` only on evidence
    /// that all of it is gone, or when there was nothing. Input that is still
    /// waiting is dropped first, and gets its results. After an error it can
    /// be called again.
    ///
    /// # Errors
    ///
    /// [`AgentError::Transport`] when a process is, or may be, alive.
    fn shutdown(&mut self) -> Result<(), AgentError>;

    /// The text of the live screen, wherever the view is.
    fn snapshot(&self) -> String;

    /// Whether the agent has asked for bracketed paste. It does so when its
    /// composer is ready. A transport that cannot tell says `true`.
    fn is_paste_bracketed(&self) -> bool {
        true
    }

    /// The process id, when there is one to know.
    fn child_pid(&self) -> Option<u32> {
        None
    }

    /// Tells the agent its new size. Does nothing when it did not change.
    ///
    /// # Errors
    ///
    /// [`AgentError::Transport`] when the terminal rejects the size.
    fn resize(&mut self, rows: u16, columns: u16) -> Result<(), AgentError> {
        let _ = (rows, columns);
        Ok(())
    }

    /// Scrolls the history. Negative rows are toward the start. Returns the
    /// rows moved.
    fn scroll_by(&mut self, rows: i32) -> i32 {
        let _ = rows;
        0
    }

    /// Scrolls to the oldest row kept.
    fn scroll_to_start(&mut self) {}

    /// Scrolls to the live screen.
    fn scroll_to_end(&mut self) {}

    /// How many rows a page key moves.
    fn page_rows(&self) -> u16 {
        0
    }
}

impl<T: AgentTransport + ?Sized> AgentTransport for Box<T> {
    fn spawn(&mut self, spec: &LaunchSpec) -> Result<(), AgentError> {
        (**self).spawn(spec)
    }

    fn send(&mut self, input: InputSequence) -> Result<SendId, AgentError> {
        (**self).send(input)
    }

    fn forward(&mut self, input: InputSequence) -> Result<(), AgentError> {
        (**self).forward(input)
    }

    fn take_send_results(&mut self) -> Vec<SendResult> {
        (**self).take_send_results()
    }

    fn status(&self) -> AgentStatus {
        (**self).status()
    }

    fn shutdown(&mut self) -> Result<(), AgentError> {
        (**self).shutdown()
    }

    fn snapshot(&self) -> String {
        (**self).snapshot()
    }

    fn is_paste_bracketed(&self) -> bool {
        (**self).is_paste_bracketed()
    }

    fn child_pid(&self) -> Option<u32> {
        (**self).child_pid()
    }

    fn resize(&mut self, rows: u16, columns: u16) -> Result<(), AgentError> {
        (**self).resize(rows, columns)
    }

    fn scroll_by(&mut self, rows: i32) -> i32 {
        (**self).scroll_by(rows)
    }

    fn scroll_to_start(&mut self) {
        (**self).scroll_to_start();
    }

    fn scroll_to_end(&mut self) {
        (**self).scroll_to_end();
    }

    fn page_rows(&self) -> u16 {
        (**self).page_rows()
    }
}
```

In `crates/avandar-tui-agent/src/lib.rs`, replace:

```rust
pub use status::{AgentExit, AgentStatus};
```

with:

```rust
pub use status::{AgentExit, AgentStatus};
pub use transport::{AgentTransport, SendId, SendOutcome, SendResult};
```

- [ ] **Step 4: Run the test**

Run: `cargo test -p avandar-tui-agent --all-features --lib transport`

Expected: PASS, 2 tests. One of them is the core's.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-agent
git commit -m "feat(agent): add the transport an agent runs in"
```

### Task 2: The controller

**Files:**

- Create: `crates/avandar-tui-agent/src/controller/{mod,readiness,submissions,tests}.rs`
- Change: `crates/avandar-tui-agent/src/lib.rs`, `tests/public_api.rs`

- [ ] **Step 1: Write the failing tests**

The tests of `readiness` cover the wait for bracketed paste with made-up times.
Those of the controller go through each cell of the state table. The one in
`tests/public_api.rs` joins an adapter and a transport that this crate has never
heard of.

Create `crates/avandar-tui-agent/src/controller/mod.rs`:

```rust
//! One agent in one transport, with the rules that hold for every agent.

mod readiness;
#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-agent/src/controller/readiness.rs`:

```rust
//! When text can be sent to an agent that was just started, and in which form.

#[cfg(test)]
mod tests {
    use super::*;

    const LIMIT: Duration = Duration::from_secs(5);
    const MOMENT: Duration = Duration::from_millis(1);

    fn started_wait() -> (PasteWait, Instant) {
        let started_at = Instant::now();
        let mut paste_wait = PasteWait::new(LIMIT);
        paste_wait.start(started_at);
        (paste_wait, started_at)
    }

    #[test]
    fn text_waits_until_the_agent_asks() {
        let (paste_wait, started_at) = started_wait();
        let just_before = started_at + LIMIT.saturating_sub(MOMENT);

        assert_eq!(paste_wait.paste_mode(started_at, false), None);
        assert_eq!(paste_wait.paste_mode(just_before, false), None);
        assert_eq!(paste_wait.deadline(false), Some(started_at + LIMIT));

        assert_eq!(
            paste_wait.paste_mode(started_at, true),
            Some(PasteMode::Bracketed)
        );
        assert_eq!(paste_wait.deadline(true), None);
    }

    #[test]
    fn text_is_typed_exactly_at_the_end_and_nothing_waits_any_more() {
        let (paste_wait, started_at) = started_wait();

        let paste_mode = paste_wait.paste_mode(started_at + LIMIT, false);

        assert_eq!(paste_mode, Some(PasteMode::Typed));
        assert_eq!(paste_wait.deadline(false), None);
    }

    #[test]
    fn an_agent_that_asks_late_gets_marked_pastes_from_then_on() {
        let (paste_wait, started_at) = started_wait();
        let late = started_at + LIMIT * 2;
        assert_eq!(paste_wait.paste_mode(late, false), Some(PasteMode::Typed));

        assert_eq!(
            paste_wait.paste_mode(late, true),
            Some(PasteMode::Bracketed)
        );
    }

    #[test]
    fn a_second_agent_gets_a_wait_of_its_own() {
        let (mut paste_wait, started_at) = started_wait();
        let later = started_at + LIMIT * 2;
        assert_eq!(paste_wait.paste_mode(later, false), Some(PasteMode::Typed));

        paste_wait.start(later);

        assert_eq!(paste_wait.paste_mode(later, false), None);
        assert_eq!(paste_wait.deadline(false), Some(later + LIMIT));
    }

    #[test]
    fn a_wait_without_an_end_has_no_deadline() {
        let (mut paste_wait, started_at) = started_wait();

        paste_wait.set_limit(Duration::MAX);

        assert_eq!(paste_wait.paste_mode(started_at + LIMIT, false), None);
        assert_eq!(paste_wait.deadline(false), None);
    }
}
```

Create `crates/avandar-tui-agent/src/controller/tests.rs`:

```rust
//! The state table, launching, input and what was submitted, with a transport
//! that runs nothing. Times are made up.

use std::error::Error;

use super::*;
use crate::{
    AgentExit, CodexAdapter, LaunchCommand, SendOutcome, SessionPlan, TransportAction,
    recording_transport::RecordingTransport,
};

const EXITED: AgentStatus = AgentStatus::Exited(AgentExit {
    is_success: false,
    code: Some(1),
});
const NO_CALLS: [&str; 0] = [];
const PASTE: &str = "\\x1b[200~ask\\x1b[201~";

type Controller = AgentController<RecordingTransport>;

fn agent_spec() -> LaunchSpec {
    let command = LaunchCommand::Direct {
        program: "agent".into(),
        arguments: Vec::new(),
    };
    LaunchSpec::new(command, "work")
}

fn idle_controller() -> Controller {
    AgentController::new(Arc::new(CodexAdapter::new()), RecordingTransport::new())
}

/// Started at the returned time, with an agent that has asked for bracketed
/// paste or has not yet.
fn started_controller(is_paste_bracketed: bool) -> (Controller, Instant) {
    let mut controller = idle_controller();
    let started_at = Instant::now();
    controller.spawn(&agent_spec(), started_at).unwrap();
    let transport = controller.transport_mut();
    transport.is_paste_bracketed = is_paste_bracketed;
    transport.calls.clear();
    (controller, started_at)
}

/// What each method that takes `now` answers.
fn text_errors(controller: &mut Controller, now: Instant) -> [Option<AgentError>; 4] {
    [
        controller.type_text("ask", now).err(),
        controller.send_prompt("ask", now).err(),
        controller.run_command("/review", "", now).err(),
        controller.start_new_session(now).err(),
    ]
}

fn assert_takes_no_input(controller: &mut Controller, now: Instant) {
    controller.transport_mut().calls.clear();
    for error in text_errors(controller, now) {
        assert!(matches!(error, Some(AgentError::NotRunning)));
    }
    assert!(matches!(controller.submit(), Err(AgentError::NotRunning)));
    let forwarded = controller.forward_input(b"a".to_vec());
    assert!(matches!(forwarded, Err(AgentError::NotRunning)));
    assert_eq!(controller.paste_mode(now), None);
    assert_eq!(controller.next_deadline(), None);
    assert_eq!(controller.transport().calls, NO_CALLS);
}

#[test]
fn before_a_start_and_after_a_shutdown_nothing_takes_input() {
    let mut controller = idle_controller();
    let now = Instant::now();
    assert_takes_no_input(&mut controller, now);
    controller.shutdown().unwrap();

    controller.spawn(&agent_spec(), now).unwrap();
    controller.shutdown().unwrap();

    assert_eq!(controller.status(), AgentStatus::NotStarted);
    assert_takes_no_input(&mut controller, now);
    controller.shutdown().unwrap();
    controller.spawn(&agent_spec(), now).unwrap();
}

#[test]
fn text_is_refused_while_the_agent_may_still_ask_and_keys_are_not() {
    for status in [AgentStatus::Running, AgentStatus::Unknown] {
        let (mut controller, now) = started_controller(false);
        controller.transport_mut().status = status;

        for error in text_errors(&mut controller, now) {
            assert!(matches!(error, Some(AgentError::NotReady)));
        }
        assert_eq!(controller.transport().calls, NO_CALLS);
        assert_eq!(controller.next_deadline(), Some(now + DEFAULT_PASTE_WAIT));

        controller.submit().unwrap();
        controller.forward_input(b"a".to_vec()).unwrap();
        let start = controller.spawn(&agent_spec(), now);
        assert!(matches!(start, Err(AgentError::AlreadyRunning)));
        assert_eq!(
            controller.transport().calls,
            ["end", "send:\\r", "end", "forward:a"]
        );
    }
}

#[test]
fn a_ready_agent_takes_everything() {
    for status in [AgentStatus::Running, AgentStatus::Unknown] {
        let (mut controller, now) = started_controller(true);
        controller.transport_mut().status = status;

        assert!(
            text_errors(&mut controller, now)
                .iter()
                .all(Option::is_none)
        );
        controller.submit().unwrap();
        controller.forward_input(b"a".to_vec()).unwrap();

        let start = controller.spawn(&agent_spec(), now);
        assert!(matches!(start, Err(AgentError::AlreadyRunning)));
        controller.shutdown().unwrap();
    }
}

#[test]
fn an_ended_agent_takes_no_input_and_makes_room_for_the_next() {
    for status in [EXITED, AgentStatus::Lost] {
        let (mut controller, now) = started_controller(true);
        controller.transport_mut().status = status;
        assert_takes_no_input(&mut controller, now);

        controller.transport_mut().next_spawn_error = Some(AgentError::CleanupPending);
        let start = controller.spawn(&agent_spec(), now);
        assert!(matches!(start, Err(AgentError::CleanupPending)));
        assert_eq!(controller.transport().calls, ["spawn"], "nothing was ended");

        controller.spawn(&agent_spec(), now).unwrap();
        assert_eq!(controller.status(), AgentStatus::Running);
    }
}

#[test]
fn after_a_failed_shutdown_only_another_shutdown_helps() {
    let (mut controller, now) = started_controller(true);
    controller.transport_mut().failing_shutdown_count = 1;

    let error = controller.shutdown().unwrap_err();

    assert!(matches!(
        error,
        AgentError::Transport {
            action: TransportAction::Shutdown,
            ..
        }
    ));
    assert!(controller.has_pending_cleanup());
    assert_takes_no_input(&mut controller, now);
    let start = controller.spawn(&agent_spec(), now);
    assert!(matches!(start, Err(AgentError::CleanupPending)));

    controller.shutdown().unwrap();
    assert!(!controller.has_pending_cleanup());
    controller.spawn(&agent_spec(), now).unwrap();
}

#[test]
fn an_agent_that_somebody_else_collected_does_not_block_the_next() {
    let (mut controller, now) = started_controller(true);
    let transport = controller.transport_mut();
    transport.status = AgentStatus::Lost;
    transport.failing_shutdown_count = 1;

    controller.shutdown().unwrap_err();

    assert!(!controller.has_pending_cleanup());
    controller.spawn(&agent_spec(), now).unwrap();
}

#[test]
fn a_failed_start_is_cleaned_up_and_keeps_its_cause() {
    for (failing_shutdown_count, has_pending_cleanup) in [(0, false), (1, true)] {
        let mut controller = idle_controller();
        let transport = controller.transport_mut();
        transport.failing_shutdown_count = failing_shutdown_count;
        transport.next_spawn_error = Some(AgentError::Transport {
            action: TransportAction::Spawn,
            source: "no such program".into(),
        });

        let error = controller.spawn(&agent_spec(), Instant::now()).unwrap_err();

        let cause = error.source().map(ToString::to_string);
        assert_eq!(cause.as_deref(), Some("no such program"));
        assert_eq!(controller.transport().calls, ["spawn", "shutdown"]);
        assert_eq!(controller.has_pending_cleanup(), has_pending_cleanup);
    }
}

#[test]
fn prepare_starts_nothing_and_launch_returns_the_spec_it_started() {
    let mut controller = idle_controller();
    let mut request = LaunchRequest::new("work", SessionPlan::Fresh { session_id: None });
    request.first_prompt = Some("ask".to_owned());

    let prepared = controller.prepare(&request).unwrap();
    assert_eq!(controller.transport().calls, NO_CALLS);

    let launched = controller.launch(&request, Instant::now()).unwrap();
    assert_eq!(launched, prepared);
    assert_eq!(controller.transport().calls, ["spawn"]);
    assert!(controller.has_submitted(), "by its first prompt");
}

#[test]
fn a_refused_launch_reaches_no_transport() {
    let mut controller = idle_controller();
    let mut request = LaunchRequest::new("work", SessionPlan::Fresh { session_id: None });
    request.command = "codex | tee log".to_owned();
    request.method = crate::LaunchMethod::Direct;

    let error = controller.launch(&request, Instant::now()).unwrap_err();

    assert!(matches!(error, AgentError::NotPlainCommand));
    assert_eq!(controller.transport().calls, NO_CALLS);
}

#[test]
fn every_text_is_written_in_the_form_the_agent_takes_now() {
    let (mut controller, started_at) = started_controller(false);
    let end = started_at + Duration::from_secs(1);
    controller = controller.with_paste_wait(Duration::from_secs(1));
    assert_eq!(controller.next_deadline(), Some(end));

    controller.type_text("ask\nmore", end).unwrap();
    assert_eq!(controller.next_deadline(), None);
    controller.transport_mut().is_paste_bracketed = true;
    controller.send_prompt("ask", end).unwrap();

    let expected = [
        "end",
        "send:ask\\nmore",
        "end",
        &format!("send:{PASTE}|\\t"),
    ];
    assert_eq!(controller.transport().calls, expected);
}

#[test]
fn blank_text_is_refused_before_it_could_submit_anything() {
    let (mut controller, now) = started_controller(true);

    for blank in ["", " \n", "\x1b"] {
        let answers = [
            controller.type_text(blank, now),
            controller.send_prompt(blank, now),
            controller.run_command(blank, "text", now),
        ];
        for answer in answers {
            assert!(matches!(answer, Err(AgentError::EmptyText)));
        }
    }

    assert_eq!(controller.transport().calls, NO_CALLS);
    assert!(!controller.has_submitted());
}

#[test]
fn only_what_submits_counts_as_submitted() {
    let (mut controller, now) = started_controller(true);
    controller.type_text("ask", now).unwrap();
    controller.forward_input(b"\r\r".to_vec()).unwrap();
    controller.forward_input(b"a".to_vec()).unwrap();
    assert!(!controller.has_submitted());

    controller.forward_input(b"\r".to_vec()).unwrap();

    assert!(controller.has_submitted());
}

#[test]
fn a_submit_that_never_left_does_not_count() {
    for (outcome, has_submitted) in [
        (SendOutcome::NotSent, false),
        (SendOutcome::PartlySent, true),
        (SendOutcome::Written, true),
    ] {
        let (mut controller, _) = started_controller(true);
        controller.submit().unwrap();
        assert!(controller.has_submitted(), "from the moment it is queued");

        controller.transport_mut().settle_next(outcome);
        assert_eq!(controller.take_send_results().len(), 1);

        assert_eq!(controller.has_submitted(), has_submitted, "{outcome:?}");
    }
}

#[test]
fn a_new_agent_starts_with_nothing_submitted() {
    let (mut controller, now) = started_controller(true);
    controller.submit().unwrap();
    controller.shutdown().unwrap();

    controller.spawn(&agent_spec(), now).unwrap();

    assert!(!controller.has_submitted());
    assert_eq!(controller.take_send_results().len(), 1);
    assert!(!controller.has_submitted());
}

#[test]
fn debug_shows_the_agent_and_its_status() {
    let (mut controller, now) = started_controller(true);
    controller.send_prompt("MARKER-7f3a", now).unwrap();

    for shown in [format!("{controller:?}"), format!("{controller:#?}")] {
        assert!(!shown.contains("MARKER"), "{shown}");
        assert!(shown.contains("codex"), "{shown}");
        assert!(shown.contains("Running"), "{shown}");
    }
}
```

In `crates/avandar-tui-agent/src/lib.rs`, replace:

```rust
mod adapters;
```

with:

```rust
mod adapters;
mod controller;
```

In `crates/avandar-tui-agent/tests/public_api.rs`, replace:

```rust
use std::sync::Arc;

use avandar_tui_agent::{
    AgentAdapter, AgentEnvironment, AgentError, AgentIntent, AgentRegistry, AgentStatus,
    CommandShape, CommandSyntax, CompletionSignal, DEFAULT_START_GRACE, InputSequence,
    LaunchCommand, LaunchEnvironment, LaunchMethod, LaunchRequest, LaunchSpec, PasteMode,
    ResumeFacts, SessionId, SessionPlan, build_launch_spec, inspect_command, is_resume_refused,
};
```

with:

```rust
use std::{sync::Arc, time::Instant};

use avandar_tui_agent::{
    AgentAdapter, AgentController, AgentEnvironment, AgentError, AgentIntent, AgentRegistry,
    AgentStatus, AgentTransport, CommandShape, CommandSyntax, CompletionSignal,
    DEFAULT_START_GRACE, InputSequence, LaunchCommand, LaunchEnvironment, LaunchMethod,
    LaunchRequest, LaunchSpec, PasteMode, ResumeFacts, SendId, SendOutcome, SendResult, SessionId,
    SessionPlan, build_launch_spec, inspect_command, is_resume_refused,
};
```

Append to `crates/avandar-tui-agent/tests/public_api.rs`:

```rust
/// A transport of the app's own, with nothing but what it must have.
struct NotebookTransport {
    status: AgentStatus,
    pages: Vec<Vec<u8>>,
}

impl AgentTransport for NotebookTransport {
    fn spawn(&mut self, _spec: &LaunchSpec) -> Result<(), AgentError> {
        self.status = AgentStatus::Running;
        Ok(())
    }

    fn send(&mut self, input: InputSequence) -> Result<SendId, AgentError> {
        self.forward(input)?;
        Ok(SendId::new(self.pages.len() as u64))
    }

    fn forward(&mut self, input: InputSequence) -> Result<(), AgentError> {
        let page = input
            .into_writes()
            .into_iter()
            .flat_map(|write| write.bytes);
        self.pages.push(page.collect());
        Ok(())
    }

    fn take_send_results(&mut self) -> Vec<SendResult> {
        let to_result = |number| SendResult {
            id: SendId::new(number),
            outcome: SendOutcome::Written,
        };
        (1..=self.pages.len() as u64).map(to_result).collect()
    }

    fn status(&self) -> AgentStatus {
        self.status
    }

    fn shutdown(&mut self) -> Result<(), AgentError> {
        self.status = AgentStatus::NotStarted;
        Ok(())
    }

    fn snapshot(&self) -> String {
        format!("{} pages", self.pages.len())
    }
}

#[test]
fn an_agent_and_a_transport_of_the_apps_own_work_together() {
    let transport: Box<dyn AgentTransport> = Box::new(NotebookTransport {
        status: AgentStatus::NotStarted,
        pages: Vec::new(),
    });
    let mut controller = AgentController::new(Arc::new(EchoAdapter), transport);
    let session = SessionPlan::Fresh { session_id: None };
    let mut request = LaunchRequest::new("work", session);
    request.method = LaunchMethod::Direct;
    let now = Instant::now();

    controller.launch(&request, now).unwrap();
    let send_id = controller.type_text("hello", now).unwrap();
    let unsupported = controller.send_prompt("hello", now);

    assert!(matches!(unsupported, Err(AgentError::Unsupported { .. })));
    assert_eq!(controller.take_send_results()[0].id, send_id);
    assert_eq!(controller.transport().snapshot(), "1 pages");
    controller.shutdown().unwrap();
}
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p avandar-tui-agent --all-features --lib controller`

Expected: FAIL. The crate does not compile: use of undeclared type
`AgentController`, `PasteWait` and what the tests need beside them.

- [ ] **Step 3: Write the controller**

Three things are easy to get wrong here. `Unknown` is alive until something
proves otherwise. A shutdown that failed blocks the next start, except after
`Lost`: there trying again changes nothing, and the controller would never start
an agent again. And a start that fails because something of the last agent is
alive is not cleaned up behind the app's back.

In `crates/avandar-tui-agent/src/controller/readiness.rs`, replace:

```rust
//! When text can be sent to an agent that was just started, and in which form.
```

with:

```rust
//! When text can be sent to an agent that was just started, and in which form.

use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

use crate::PasteMode;

/// How long a started agent gets to ask for bracketed paste before text is
/// typed without it.
pub const DEFAULT_PASTE_WAIT: Duration = Duration::from_secs(5);

/// The wait for an agent to ask for bracketed paste, which it does when its
/// composer is ready. Some never ask, so the wait has an end.
#[derive(Debug)]
pub struct PasteWait {
    limit: Duration,
    started_at: Option<Instant>,
    /// Whether the end was seen, so that nothing is woken for it again.
    is_over: AtomicBool,
}

impl PasteWait {
    pub const fn new(limit: Duration) -> Self {
        Self {
            limit,
            started_at: None,
            is_over: AtomicBool::new(false),
        }
    }

    pub const fn set_limit(&mut self, limit: Duration) {
        self.limit = limit;
    }

    /// An agent was started at `now`.
    pub const fn start(&mut self, now: Instant) {
        self.started_at = Some(now);
        self.is_over = AtomicBool::new(false);
    }

    /// The form of a text sent at `now`. `None` while the agent may still ask.
    pub fn paste_mode(&self, now: Instant, is_paste_bracketed: bool) -> Option<PasteMode> {
        if is_paste_bracketed {
            return Some(PasteMode::Bracketed);
        }
        let started_at = self.started_at?;
        if now.saturating_duration_since(started_at) < self.limit {
            return None;
        }
        self.is_over.store(true, Ordering::Relaxed);
        Some(PasteMode::Typed)
    }

    /// The end of the wait. `None` once the agent asked, and once
    /// [`PasteWait::paste_mode`] has seen the end.
    pub fn deadline(&self, is_paste_bracketed: bool) -> Option<Instant> {
        if is_paste_bracketed || self.is_over.load(Ordering::Relaxed) {
            return None;
        }
        self.started_at?.checked_add(self.limit)
    }
}
```

Create `crates/avandar-tui-agent/src/controller/submissions.rs`:

```rust
//! Whether anything was submitted to the latest agent.

use crate::{SendId, SendOutcome, SendResult};

/// What was submitted to one agent. A sequence counts from the moment it is
/// queued, and stops counting when not one byte of it left.
#[derive(Debug, Default)]
pub struct Submissions {
    is_certain: bool,
    waiting: Vec<SendId>,
}

impl Submissions {
    /// The submissions of an agent that was just started.
    pub const fn new(has_first_prompt: bool) -> Self {
        Self {
            is_certain: has_first_prompt,
            waiting: Vec::new(),
        }
    }

    /// Something that has no result was submitted.
    pub const fn add_certain(&mut self) {
        self.is_certain = true;
    }

    /// A sequence that submits was queued.
    pub fn add_waiting(&mut self, send_id: SendId) {
        self.waiting.push(send_id);
    }

    /// Applies a result. One of an earlier agent changes nothing.
    pub fn settle(&mut self, result: SendResult) {
        let Some(index) = self.waiting.iter().position(|id| *id == result.id) else {
            return;
        };
        self.waiting.swap_remove(index);
        self.is_certain |= result.outcome != SendOutcome::NotSent;
    }

    pub const fn is_any(&self) -> bool {
        self.is_certain || !self.waiting.is_empty()
    }
}
```

In `crates/avandar-tui-agent/src/controller/mod.rs`, replace:

```rust
#[cfg(test)]
mod tests;
```

with:

```rust
mod submissions;
#[cfg(test)]
mod tests;

use std::{
    fmt,
    sync::Arc,
    time::{Duration, Instant},
};

use crate::{
    AgentAdapter, AgentError, AgentIntent, AgentStatus, AgentTransport, InputSequence,
    LaunchRequest, LaunchSpec, PasteMode, SendId, SendResult, build_launch_spec,
    input::is_blank_text,
};
use readiness::PasteWait;
use submissions::Submissions;

pub use readiness::DEFAULT_PASTE_WAIT;

/// Drives one agent through one transport. `Debug` shows the agent's key and
/// what is known about it.
///
/// Each of its input methods scrolls the transport to the live screen first,
/// so a person sees what was sent.
pub struct AgentController<T> {
    adapter: Arc<dyn AgentAdapter>,
    transport: T,
    paste_wait: PasteWait,
    submissions: Submissions,
    has_pending_cleanup: bool,
}

impl<T: AgentTransport> fmt::Debug for AgentController<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AgentController")
            .field("agent", &self.adapter.key())
            .field("status", &self.transport.status())
            .field("has_pending_cleanup", &self.has_pending_cleanup)
            .field("has_submitted", &self.has_submitted())
            .finish_non_exhaustive()
    }
}

/// Starting and stopping.
impl<T: AgentTransport> AgentController<T> {
    /// A controller with nothing started.
    #[must_use]
    pub fn new(adapter: Arc<dyn AgentAdapter>, transport: T) -> Self {
        Self {
            adapter,
            transport,
            paste_wait: PasteWait::new(DEFAULT_PASTE_WAIT),
            submissions: Submissions::default(),
            has_pending_cleanup: false,
        }
    }

    /// The same controller with another bound on the wait for bracketed
    /// paste. Default: [`DEFAULT_PASTE_WAIT`].
    #[must_use]
    pub const fn with_paste_wait(mut self, paste_wait: Duration) -> Self {
        self.paste_wait.set_limit(paste_wait);
        self
    }

    /// The first half of a launch: builds the spec and starts nothing. The
    /// app's own checks go between this and [`AgentController::spawn`].
    ///
    /// # Errors
    ///
    /// Those of [`build_launch_spec`].
    pub fn prepare(&self, request: &LaunchRequest) -> Result<LaunchSpec, AgentError> {
        build_launch_spec(self.adapter.as_ref(), request)
    }

    /// The second half: starts exactly this spec, and does nothing else
    /// before or after. The wait for bracketed paste starts at `now`.
    ///
    /// # Errors
    ///
    /// - [`AgentError::AlreadyRunning`] while an agent runs, or may.
    /// - [`AgentError::CleanupPending`] after a shutdown that failed, or while
    ///   something an ended agent started may be alive. Shut down first.
    /// - The transport's error. What had begun was shut down again, and
    ///   [`AgentController::has_pending_cleanup`] says whether that failed.
    pub fn spawn(&mut self, spec: &LaunchSpec, now: Instant) -> Result<(), AgentError> {
        if self.has_pending_cleanup {
            return Err(AgentError::CleanupPending);
        }
        if self.is_alive() {
            return Err(AgentError::AlreadyRunning);
        }
        match self.transport.spawn(spec) {
            Ok(()) => {
                self.paste_wait.start(now);
                self.submissions = Submissions::new(spec.has_first_prompt);
                Ok(())
            }
            Err(AgentError::CleanupPending) => Err(AgentError::CleanupPending),
            Err(error) => {
                // The caller gets the cause. Whether the cleanup worked is
                // remembered, and stands in the way of the next start.
                let _ = self.shutdown();
                Err(error)
            }
        }
    }

    /// [`AgentController::prepare`], then [`AgentController::spawn`], for an
    /// app with no checks of its own.
    ///
    /// # Errors
    ///
    /// Those of the two halves. Returns the spec, for its `session_id`.
    pub fn launch(
        &mut self,
        request: &LaunchRequest,
        now: Instant,
    ) -> Result<LaunchSpec, AgentError> {
        let spec = self.prepare(request)?;
        self.spawn(&spec, now)?;
        Ok(spec)
    }

    /// Stops the agent. Calling it again, or before a launch, is `Ok`.
    ///
    /// # Errors
    ///
    /// The transport's error. The agent may still run, no other can start,
    /// and this can be called again. An agent that is [`AgentStatus::Lost`]
    /// is the exception: nobody can find what it left, so another can start.
    pub fn shutdown(&mut self) -> Result<(), AgentError> {
        let result = self.transport.shutdown();
        self.has_pending_cleanup = result.is_err() && self.status() != AgentStatus::Lost;
        result
    }

    /// Whether a shutdown failed and must be tried again before a start.
    #[must_use]
    pub const fn has_pending_cleanup(&self) -> bool {
        self.has_pending_cleanup
    }

    /// What the transport reports now.
    #[must_use]
    pub fn status(&self) -> AgentStatus {
        self.transport.status()
    }

    /// The adapter it was made with.
    #[must_use]
    pub const fn adapter(&self) -> &Arc<dyn AgentAdapter> {
        &self.adapter
    }

    /// The transport, for drawing and reading.
    #[must_use]
    pub const fn transport(&self) -> &T {
        &self.transport
    }

    /// The transport, for resizing and scrolling.
    #[must_use]
    pub const fn transport_mut(&mut self) -> &mut T {
        &mut self.transport
    }

    /// Whether the agent runs, or may. `Unknown` is never taken as an end.
    fn is_alive(&self) -> bool {
        matches!(self.status(), AgentStatus::Running | AgentStatus::Unknown)
    }
}

/// Input.
impl<T: AgentTransport> AgentController<T> {
    /// How text would be written at `now`. `None` when nothing runs, and while
    /// the agent may still ask for bracketed paste.
    #[must_use]
    pub fn paste_mode(&self, now: Instant) -> Option<PasteMode> {
        self.check_running().ok()?;
        self.paste_wait
            .paste_mode(now, self.transport.is_paste_bracketed())
    }

    /// When to ask [`AgentController::paste_mode`] again, if nothing else
    /// wakes the app before: the end of the wait. `None` when nothing waits,
    /// which holds from the moment `paste_mode` was asked at the end or later.
    #[must_use]
    pub fn next_deadline(&self) -> Option<Instant> {
        self.check_running().ok()?;
        self.paste_wait
            .deadline(self.transport.is_paste_bracketed())
    }

    /// Puts text in the composer without submitting it.
    ///
    /// # Errors
    ///
    /// Nothing was queued on any of these: [`AgentError::NotRunning`],
    /// [`AgentError::EmptyText`] for blank text, [`AgentError::NotReady`]
    /// while the agent may still ask for bracketed paste, and the adapter's
    /// or the transport's own.
    pub fn type_text(&mut self, text: &str, now: Instant) -> Result<SendId, AgentError> {
        self.send_text(AgentIntent::TypeText(text), text, now)
    }

    /// Submits what the composer holds. It never waits: it is a person's key.
    ///
    /// # Errors
    ///
    /// Nothing was queued on any of these: [`AgentError::NotRunning`], and
    /// the adapter's or the transport's own.
    pub fn submit(&mut self) -> Result<SendId, AgentError> {
        self.check_running()?;
        let paste_mode = if self.transport.is_paste_bracketed() {
            PasteMode::Bracketed
        } else {
            PasteMode::Typed
        };
        self.send_intent(AgentIntent::Submit, paste_mode)
    }

    /// Sends text as a turn of its own, after a running one.
    ///
    /// # Errors
    ///
    /// Those of [`AgentController::type_text`].
    pub fn send_prompt(&mut self, text: &str, now: Instant) -> Result<SendId, AgentError> {
        self.send_text(AgentIntent::SendPrompt(text), text, now)
    }

    /// Runs one of the agent's commands, with text after it. The text may be
    /// empty, the name may not.
    ///
    /// # Errors
    ///
    /// Those of [`AgentController::type_text`].
    pub fn run_command(
        &mut self,
        name: &str,
        text: &str,
        now: Instant,
    ) -> Result<SendId, AgentError> {
        self.send_text(AgentIntent::RunCommand { name, text }, name, now)
    }

    /// Starts an empty conversation in the same process.
    ///
    /// # Errors
    ///
    /// Those of [`AgentController::type_text`], except `EmptyText`.
    pub fn start_new_session(&mut self, now: Instant) -> Result<SendId, AgentError> {
        self.check_running()?;
        let paste_mode = self.paste_mode(now).ok_or(AgentError::NotReady)?;
        self.send_intent(AgentIntent::StartNewSession, paste_mode)
    }

    /// Passes on bytes from the pty crate's key, paste or mouse encoder. They
    /// have no result, and never wait.
    ///
    /// # Errors
    ///
    /// Nothing was queued on any of these: [`AgentError::NotRunning`], and
    /// the transport's own.
    pub fn forward_input(&mut self, bytes: Vec<u8>) -> Result<(), AgentError> {
        self.check_running()?;
        let is_submit_key = bytes == b"\r";
        self.transport.scroll_to_end();
        self.transport.forward(InputSequence::from_keys(bytes))?;
        if is_submit_key {
            self.submissions.add_certain();
        }
        Ok(())
    }

    /// The transport's results since the last call. Take them here and not
    /// from the transport: the controller reads them on the way.
    pub fn take_send_results(&mut self) -> Vec<SendResult> {
        let results = self.transport.take_send_results();
        for result in &results {
            self.submissions.settle(*result);
        }
        results
    }

    /// Whether something was submitted to the latest agent: by a first prompt
    /// ([`LaunchSpec::has_first_prompt`]), by a method that submits, or by a
    /// forwarded write that is only `CR`. A sequence counts from the moment it
    /// is queued, and stops counting when its result is
    /// [`SendOutcome::NotSent`](crate::SendOutcome::NotSent). After an agent
    /// ended, take its results before asking.
    #[must_use]
    pub const fn has_submitted(&self) -> bool {
        self.submissions.is_any()
    }

    fn check_running(&self) -> Result<(), AgentError> {
        if self.has_pending_cleanup || !self.is_alive() {
            return Err(AgentError::NotRunning);
        }
        Ok(())
    }

    /// Sends an intent that needs `required_text`, when text can be sent.
    fn send_text(
        &mut self,
        intent: AgentIntent<'_>,
        required_text: &str,
        now: Instant,
    ) -> Result<SendId, AgentError> {
        self.check_running()?;
        if is_blank_text(required_text) {
            return Err(AgentError::EmptyText);
        }
        let paste_mode = self.paste_mode(now).ok_or(AgentError::NotReady)?;
        self.send_intent(intent, paste_mode)
    }

    fn send_intent(
        &mut self,
        intent: AgentIntent<'_>,
        paste_mode: PasteMode,
    ) -> Result<SendId, AgentError> {
        let input = self.adapter.input_for(intent, paste_mode)?;
        self.transport.scroll_to_end();
        let send_id = self.transport.send(input)?;
        if !matches!(intent, AgentIntent::TypeText(_)) {
            self.submissions.add_waiting(send_id);
        }
        Ok(send_id)
    }
}
```

In `crates/avandar-tui-agent/src/lib.rs`, replace:

```rust
};
pub use error::{AgentError, TransportAction};
```

with:

```rust
};
pub use controller::{AgentController, DEFAULT_PASTE_WAIT};
pub use error::{AgentError, TransportAction};
```

- [ ] **Step 4: Run the tests**

Run: `cargo test -p avandar-tui-agent --all-features --lib controller`

Expected: PASS, 20 tests.

Run: `cargo test -p avandar-tui-agent --all-features --test public_api`

Expected: PASS, 5 tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-agent
git commit -m "feat(agent): drive one agent through one transport"
```

### Task 3: An agent in a pane

**Files:**

- Create: `crates/avandar-tui-agent/src/pane/{mod,launch,ledger,tests}.rs`
- Change: `crates/avandar-tui-agent/Cargo.toml`, `src/lib.rs`,
  `tests/public_api.rs`, `Cargo.lock`

- [ ] **Step 1: Add the feature and write the failing tests**

`ledger.rs` keeps which write of the pane belongs to which `SendId`. It does not
name the pane's type, because an id of a pane cannot be made in a test.

In `crates/avandar-tui-agent/Cargo.toml`, replace:

```toml
default = []
```

with:

```toml
default = []
pty = ["dep:avandar-tui-pty"]
```

In `crates/avandar-tui-agent/Cargo.toml`, replace:

```toml
[dependencies]
```

with:

```toml
[dependencies]
avandar-tui-pty = { workspace = true, optional = true }
```

Create `crates/avandar-tui-agent/src/pane/mod.rs`:

```rust
//! An agent in a terminal pane, behind `pty`.

mod launch;
mod ledger;
#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-agent/src/pane/launch.rs`:

```rust
//! A launch as a pane starts it.

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use super::*;

    const MARKER: &str = "MARKER-7f3a";

    fn shell_command(line: &str) -> LaunchCommand {
        LaunchCommand::Shell {
            shell: "/bin/sh".into(),
            shell_arguments: vec!["-l".to_owned(), "-c".to_owned()],
            line: line.to_owned(),
        }
    }

    fn direct_command(argument: &str) -> LaunchCommand {
        LaunchCommand::Direct {
            program: "agent".into(),
            arguments: vec!["--prompt".to_owned(), argument.to_owned()],
        }
    }

    #[test]
    fn a_direct_and_a_shell_start_keep_every_argument() {
        let environment = PaneEnvironment::cleared();
        let direct = PaneCommand::new("agent").with_arguments(["--prompt", "two words"]);
        let shell = PaneCommand::new("/bin/sh").with_arguments(["-l", "-c", "agent 'two words'"]);
        let cases = [
            (direct_command("two words"), direct),
            (shell_command("agent 'two words'"), shell),
        ];

        for (launch_command, pane_command) in cases {
            let spec = LaunchSpec::new(launch_command, "work");
            let expected = pane_command
                .with_directory("work")
                .with_environment(environment.clone());

            let launch = PaneLaunch::from_spec(&spec, &environment);

            assert_eq!(launch.command, expected);
            assert!(!launch.has_first_prompt);
        }
    }

    #[test]
    fn a_first_prompt_is_known_however_the_agent_is_started() {
        for launch_command in [shell_command("agent hello"), direct_command("hello")] {
            let mut spec = LaunchSpec::new(launch_command, "work");
            spec.has_first_prompt = true;

            let launch = PaneLaunch::from_spec(&spec, &PaneEnvironment::cleared());

            assert!(launch.has_first_prompt);
        }
    }

    #[test]
    fn the_agents_variables_join_the_panes() {
        let launch_environment = LaunchEnvironment {
            allowed_names: vec!["AGENT_HOME".to_owned()],
            allowed_prefixes: vec!["AGENT_X_".to_owned()],
            values: vec![("AGENT_HOME".to_owned(), "ours".to_owned())],
        };
        let parent = [
            ("AGENT_HOME", "theirs"),
            ("AGENT_X_ONE", "1"),
            ("SECRET", "s"),
        ]
        .map(|(name, value)| (OsString::from(name), OsString::from(value)));

        let cleared = add_launch_variables(PaneEnvironment::cleared(), &launch_environment)
            .resolve(parent.clone());
        let inherited =
            add_launch_variables(PaneEnvironment::inherited(), &launch_environment).resolve(parent);

        let to_value = |variables: &[(OsString, OsString)], name: &str| {
            variables
                .iter()
                .find(|(known_name, _)| known_name == name)
                .map(|(_, value)| value.to_string_lossy().into_owned())
        };
        for variables in [&cleared, &inherited] {
            assert_eq!(to_value(variables, "AGENT_HOME").as_deref(), Some("ours"));
            assert_eq!(to_value(variables, "AGENT_X_ONE").as_deref(), Some("1"));
        }
        assert_eq!(to_value(&cleared, "SECRET"), None);
        assert_eq!(to_value(&inherited, "SECRET").as_deref(), Some("s"));
    }

    #[test]
    fn debug_shows_no_text_of_the_launch() {
        for launch_command in [shell_command(MARKER), direct_command(MARKER)] {
            let mut spec = LaunchSpec::new(launch_command, MARKER);
            spec.environment.values = vec![("NAME".to_owned(), MARKER.to_owned())];

            let launch = PaneLaunch::from_spec(&spec, &PaneEnvironment::cleared());

            for shown in [format!("{launch:?}"), format!("{launch:#?}")] {
                assert!(!shown.contains(MARKER), "{shown}");
            }
        }
    }
}
```

Create `crates/avandar-tui-agent/src/pane/ledger.rs`:

```rust
//! Which sequence each of the pane's results belongs to.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_result_carries_the_id_its_sequence_got() {
        let mut ledger = SendLedger::new();
        let first_id = ledger.add("first");
        let second_id = ledger.add("second");

        ledger.settle(&"first", SendOutcome::Written);
        ledger.settle(&"the app's own", SendOutcome::NotSent);
        ledger.settle(&"second", SendOutcome::Written);

        assert_ne!(first_id, second_id);
        let expected = [first_id, second_id].map(|id| SendResult {
            id,
            outcome: SendOutcome::Written,
        });
        assert_eq!(ledger.take_results(), expected);
        assert_eq!(ledger.take_results(), []);
        assert_eq!(ledger.waiting_count(), 0);
        assert!(!ledger.has_broken_input());
    }

    #[test]
    fn a_sequence_that_did_not_get_through_breaks_the_input_until_the_next_start() {
        for outcome in [SendOutcome::NotSent, SendOutcome::PartlySent] {
            let mut ledger = SendLedger::new();
            ledger.add("first");
            ledger.settle(&"first", outcome);
            assert!(ledger.has_broken_input());

            ledger.start();

            assert!(!ledger.has_broken_input());
        }
    }

    #[test]
    fn a_late_result_of_an_earlier_agent_does_not_break_the_new_ones_input() {
        let mut ledger = SendLedger::new();
        let earlier_id = ledger.add("earlier");
        ledger.start();
        let later_id = ledger.add("later");

        ledger.settle(&"earlier", SendOutcome::NotSent);

        assert!(earlier_id < later_id, "ids count on");
        assert!(!ledger.has_broken_input());
        assert_eq!(ledger.waiting_count(), 1);
    }
}
```

Create `crates/avandar-tui-agent/src/pane/tests.rs`:

```rust
//! What a pane says, as this crate says it. With a real child, the transport
//! is tested in `tests/pane_transport.rs`.

use std::{error::Error as _, time::Duration};

use super::*;
use avandar_tui_pty::PaneSettings;

use crate::LaunchCommand;

#[test]
fn every_state_and_outcome_of_a_pane_has_its_own() {
    assert_eq!(to_agent_status(None), AgentStatus::NotStarted);
    let states = [
        (PaneStatus::Running, AgentStatus::Running),
        (PaneStatus::Unknown, AgentStatus::Unknown),
        (PaneStatus::Lost, AgentStatus::Lost),
    ];
    for (pane_status, agent_status) in states {
        assert_eq!(to_agent_status(Some(pane_status)), agent_status);
    }
    let outcomes = [
        (WriteOutcome::Written, SendOutcome::Written),
        (WriteOutcome::NotSent, SendOutcome::NotSent),
        (WriteOutcome::PartlySent, SendOutcome::PartlySent),
    ];
    for (write_outcome, send_outcome) in outcomes {
        assert_eq!(to_send_outcome(write_outcome), send_outcome);
    }
}

#[test]
fn a_pane_error_becomes_the_source_and_keeps_its_meaning() {
    let live = || PtyError::StillRunning { live_count: 2 };

    for error in [live(), PtyError::CleanupUncertain] {
        let error = to_agent_error(TransportAction::Spawn, error);
        assert!(matches!(error, AgentError::CleanupPending));
    }
    let error = to_agent_error(TransportAction::Shutdown, live());
    assert_eq!(error.to_string(), "could not stop the agent");
    assert_eq!(
        error.source().map(ToString::to_string),
        Some(live().to_string())
    );
    let what = "a line break in an argument";
    let error = to_agent_error(TransportAction::Spawn, PtyError::Unsupported { what });
    assert!(matches!(error, AgentError::Unsupported { what: text } if text == what));
}

#[test]
fn a_write_keeps_its_wait_and_its_bytes() {
    let write = InputWrite {
        settle: Duration::from_millis(400),
        bytes: b"\r".to_vec(),
    };

    let pane_write = PaneWrite::from(write);

    assert_eq!(pane_write.settle, Duration::from_millis(400));
    assert_eq!(pane_write.bytes, b"\r");
}

#[test]
fn a_program_that_is_not_there_leaves_the_transport_as_it_was() {
    let marker = "MARKER-7f3a";
    let environment = PaneEnvironment::cleared().with_variable("NAME", marker);
    let mut transport = PaneTransport::new(Pane::new(PaneSettings::default()), environment);
    let command = LaunchCommand::Direct {
        program: marker.into(),
        arguments: vec![marker.to_owned()],
    };

    let error = transport.spawn(&LaunchSpec::new(command, ".")).unwrap_err();

    assert_eq!(error.to_string(), "could not start the agent");
    assert_eq!(transport.status(), AgentStatus::NotStarted);
    transport.shutdown().unwrap();
    transport.resize(10, 40).unwrap();
    for shown in [
        format!("{transport:?}"),
        format!("{transport:#?}"),
        format!("{error:?}"),
        format!("{:?}", error.source()),
    ] {
        assert!(!shown.contains(marker), "{shown}");
    }
}
```

In `crates/avandar-tui-agent/src/lib.rs`, replace:

```rust
mod launch;
```

with:

```rust
mod launch;
#[cfg(feature = "pty")]
mod pane;
```

Append to `crates/avandar-tui-agent/tests/public_api.rs`:

```rust
#[cfg(feature = "pty")]
#[test]
fn an_app_that_runs_the_pane_itself_gets_a_command_for_it() {
    use avandar_tui_agent::PaneLaunch;
    use avandar_tui_pty::{PaneCommand, PaneEnvironment};

    let command = LaunchCommand::Direct {
        program: "echo-agent".into(),
        arguments: vec!["hello".to_owned()],
    };
    let mut spec = LaunchSpec::new(command, "work");
    spec.has_first_prompt = true;

    let launch = PaneLaunch::from_spec(&spec, &PaneEnvironment::cleared());

    let expected = PaneCommand::new("echo-agent")
        .with_arguments(["hello"])
        .with_directory("work")
        .with_environment(PaneEnvironment::cleared());
    assert_eq!(launch.command, expected);
    assert!(launch.has_first_prompt);
}
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p avandar-tui-agent --all-features --lib pane`

Expected: FAIL. The crate does not compile: use of undeclared type `PaneLaunch`,
`SendLedger` and others.

- [ ] **Step 3: Write the transport**

In `crates/avandar-tui-agent/src/pane/ledger.rs`, replace:

```rust
//! Which sequence each of the pane's results belongs to.
```

with:

```rust
//! Which sequence each of the pane's results belongs to.

use std::collections::BTreeMap;

use crate::{SendId, SendOutcome, SendResult};

/// Hands out [`SendId`]s and turns results into theirs. `WriteKey` is the
/// pane's own name for a sequence.
///
/// The ids count on across agents, so the result of an earlier agent never has
/// the name of a new one's sequence.
#[derive(Debug)]
pub struct SendLedger<WriteKey> {
    last_number: u64,
    /// Every later number belongs to the latest agent.
    last_number_before_start: u64,
    waiting: BTreeMap<WriteKey, u64>,
    results: Vec<SendResult>,
    has_broken_input: bool,
}

impl<WriteKey: Ord> SendLedger<WriteKey> {
    pub const fn new() -> Self {
        Self {
            last_number: 0,
            last_number_before_start: 0,
            waiting: BTreeMap::new(),
            results: Vec::new(),
            has_broken_input: false,
        }
    }

    /// Another agent was started, with an empty composer.
    pub const fn start(&mut self) {
        self.last_number_before_start = self.last_number;
        self.has_broken_input = false;
    }

    /// The pane queued a sequence.
    pub fn add(&mut self, write_key: WriteKey) -> SendId {
        self.last_number += 1;
        self.waiting.insert(write_key, self.last_number);
        SendId::new(self.last_number)
    }

    /// The pane is done with a sequence. One that is not in the ledger is the
    /// app's own.
    pub fn settle(&mut self, write_key: &WriteKey, outcome: SendOutcome) {
        let Some(number) = self.waiting.remove(write_key) else {
            return;
        };
        self.results.push(SendResult {
            id: SendId::new(number),
            outcome,
        });
        self.has_broken_input |=
            outcome != SendOutcome::Written && number > self.last_number_before_start;
    }

    /// Whether a sequence of the latest agent did not get through whole. Half
    /// a prompt may sit in the composer then.
    pub const fn has_broken_input(&self) -> bool {
        self.has_broken_input
    }

    pub fn take_results(&mut self) -> Vec<SendResult> {
        std::mem::take(&mut self.results)
    }

    pub fn waiting_count(&self) -> usize {
        self.waiting.len()
    }
}
```

In `crates/avandar-tui-agent/src/pane/launch.rs`, replace:

```rust
//! A launch as a pane starts it.
```

with:

```rust
//! A launch as a pane starts it.

use avandar_tui_pty::{PaneCommand, PaneEnvironment};

use crate::{LaunchCommand, LaunchEnvironment, LaunchSpec};

/// A [`LaunchSpec`] as a pane starts it. For an app that runs the pane itself
/// and does not use [`PaneTransport`](crate::PaneTransport).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PaneLaunch {
    /// For `Pane::spawn`.
    pub command: PaneCommand,
    /// [`LaunchSpec::has_first_prompt`], unchanged.
    pub has_first_prompt: bool,
}

impl PaneLaunch {
    /// The shell with its flags and line, or the program with its arguments,
    /// in the spec's directory. The variables are `environment` with the
    /// spec's names, prefixes and values added.
    #[must_use]
    pub fn from_spec(spec: &LaunchSpec, environment: &PaneEnvironment) -> Self {
        let command = match &spec.command {
            LaunchCommand::Shell {
                shell,
                shell_arguments,
                line,
            } => PaneCommand::new(shell)
                .with_arguments(shell_arguments)
                .with_arguments([line]),
            LaunchCommand::Direct { program, arguments } => {
                PaneCommand::new(program).with_arguments(arguments)
            }
        };
        Self {
            command: command
                .with_directory(&spec.working_directory)
                .with_environment(add_launch_variables(environment.clone(), &spec.environment)),
            has_first_prompt: spec.has_first_prompt,
        }
    }
}

/// The names and prefixes join the allowlist of a cleared environment, and
/// change nothing in an inherited one. The values win in both.
fn add_launch_variables(
    environment: PaneEnvironment,
    launch_environment: &LaunchEnvironment,
) -> PaneEnvironment {
    let environment = environment
        .with_allowed_names(&launch_environment.allowed_names)
        .with_allowed_prefixes(&launch_environment.allowed_prefixes);
    launch_environment
        .values
        .iter()
        .fold(environment, |environment, (name, value)| {
            environment.with_variable(name, value)
        })
}
```

In `crates/avandar-tui-agent/src/pane/mod.rs`, replace:

```rust
mod tests;
```

with:

```rust
mod tests;

use std::fmt;

use avandar_tui_pty::{
    Pane, PaneEnvironment, PaneStatus, PaneWrite, PtyError, WriteId, WriteOutcome,
};

use crate::{
    AgentError, AgentExit, AgentStatus, AgentTransport, InputSequence, InputWrite, LaunchSpec,
    SendId, SendOutcome, SendResult, TransportAction,
};
use ledger::SendLedger;

pub use launch::PaneLaunch;

/// An agent in an embedded terminal.
///
/// An app draws, resizes and scrolls the pane as it likes. It leaves
/// `Pane::write_tracked` and `Pane::take_write_results` to the transport.
///
/// After a sequence that did not get through whole, `send` fails until the
/// next start: half a prompt may sit in the composer, and the next one must
/// not join it.
pub struct PaneTransport {
    pane: Pane,
    environment: PaneEnvironment,
    /// From a start until a shutdown that worked.
    has_agent: bool,
    ledger: SendLedger<WriteId>,
}

impl PaneTransport {
    /// `pane` has the size it is drawn at and no child yet. `environment` is
    /// where the child's variables start from. A launch adds the agent's
    /// names, prefixes and values.
    #[must_use]
    pub const fn new(pane: Pane, environment: PaneEnvironment) -> Self {
        Self {
            pane,
            environment,
            has_agent: false,
            ledger: SendLedger::new(),
        }
    }

    /// The pane, for drawing and for its modes.
    #[must_use]
    pub const fn pane(&self) -> &Pane {
        &self.pane
    }

    /// The pane, for selection and for the app's own lines.
    #[must_use]
    pub const fn pane_mut(&mut self) -> &mut Pane {
        &mut self.pane
    }

    fn collect_results(&mut self) {
        for result in self.pane.take_write_results() {
            self.ledger
                .settle(&result.id, to_send_outcome(result.outcome));
        }
    }
}

/// Shows the status and counts. Never text, arguments or values.
impl fmt::Debug for PaneTransport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PaneTransport")
            .field("status", &self.status())
            .field("pane", &self.pane)
            .field("environment", &self.environment)
            .field("waiting_count", &self.ledger.waiting_count())
            .finish_non_exhaustive()
    }
}

impl AgentTransport for PaneTransport {
    fn spawn(&mut self, spec: &LaunchSpec) -> Result<(), AgentError> {
        let launch = PaneLaunch::from_spec(spec, &self.environment);
        self.pane
            .spawn(&launch.command)
            .map_err(|error| to_agent_error(TransportAction::Spawn, error))?;
        self.has_agent = true;
        self.ledger.start();
        Ok(())
    }

    fn send(&mut self, input: InputSequence) -> Result<SendId, AgentError> {
        self.collect_results();
        if self.ledger.has_broken_input() {
            return Err(AgentError::Transport {
                action: TransportAction::Send,
                source: "an earlier sequence was not written to its end".into(),
            });
        }
        let write_id = self
            .pane
            .write_tracked(&to_pane_writes(input))
            .map_err(|error| to_agent_error(TransportAction::Send, error))?;
        Ok(self.ledger.add(write_id))
    }

    fn forward(&mut self, input: InputSequence) -> Result<(), AgentError> {
        self.pane
            .write(&to_pane_writes(input))
            .map_err(|error| to_agent_error(TransportAction::Send, error))
    }

    fn take_send_results(&mut self) -> Vec<SendResult> {
        self.collect_results();
        self.ledger.take_results()
    }

    fn status(&self) -> AgentStatus {
        if self.has_agent {
            to_agent_status(self.pane.status())
        } else {
            AgentStatus::NotStarted
        }
    }

    fn shutdown(&mut self) -> Result<(), AgentError> {
        self.pane
            .shutdown()
            .map_err(|error| to_agent_error(TransportAction::Shutdown, error))?;
        self.has_agent = false;
        Ok(())
    }

    fn snapshot(&self) -> String {
        self.pane.live_text()
    }

    fn is_paste_bracketed(&self) -> bool {
        self.pane.modes().is_bracketed_paste
    }

    fn child_pid(&self) -> Option<u32> {
        self.pane.child_pid()
    }

    fn resize(&mut self, rows: u16, columns: u16) -> Result<(), AgentError> {
        self.pane
            .resize((columns, rows).into())
            .map_err(|error| to_agent_error(TransportAction::Resize, error))?;
        Ok(())
    }

    fn scroll_by(&mut self, rows: i32) -> i32 {
        self.pane.scroll_by(rows)
    }

    fn scroll_to_start(&mut self) {
        self.pane.scroll_to_start();
    }

    fn scroll_to_end(&mut self) {
        self.pane.scroll_to_end();
    }

    fn page_rows(&self) -> u16 {
        self.pane.page_rows()
    }
}

impl From<InputWrite> for PaneWrite {
    fn from(write: InputWrite) -> Self {
        Self {
            settle: write.settle,
            bytes: write.bytes,
        }
    }
}

fn to_pane_writes(input: InputSequence) -> Vec<PaneWrite> {
    input.into_writes().into_iter().map(Into::into).collect()
}

/// One to one. A state this crate does not know is `Unknown`, which is never
/// taken as an end.
const fn to_agent_status(pane_status: Option<PaneStatus>) -> AgentStatus {
    match pane_status {
        None => AgentStatus::NotStarted,
        Some(PaneStatus::Running) => AgentStatus::Running,
        Some(PaneStatus::Exited(exit)) => AgentStatus::Exited(AgentExit {
            is_success: exit.is_success(),
            code: exit.code,
        }),
        Some(PaneStatus::Lost) => AgentStatus::Lost,
        Some(_) => AgentStatus::Unknown,
    }
}

/// One to one. An outcome this crate does not know is one nobody may replay.
const fn to_send_outcome(write_outcome: WriteOutcome) -> SendOutcome {
    match write_outcome {
        WriteOutcome::Written => SendOutcome::Written,
        WriteOutcome::NotSent => SendOutcome::NotSent,
        _ => SendOutcome::PartlySent,
    }
}

/// A start that meets something of an earlier agent needs a shutdown first. A
/// shutdown that meets it has failed, and says with what.
fn to_agent_error(action: TransportAction, error: PtyError) -> AgentError {
    match error {
        PtyError::Unsupported { what } => AgentError::Unsupported { what },
        PtyError::StillRunning { .. } | PtyError::CleanupUncertain
            if action == TransportAction::Spawn =>
        {
            AgentError::CleanupPending
        }
        source => AgentError::Transport {
            action,
            source: Box::new(source),
        },
    }
}
```

In `crates/avandar-tui-agent/src/lib.rs`, replace:

```rust
};
pub use quote::{quote_for_cmd_shim, quote_for_sh, quote_for_user_shell, quote_for_windows};
```

with:

```rust
};
#[cfg(feature = "pty")]
pub use pane::{PaneLaunch, PaneTransport};
pub use quote::{quote_for_cmd_shim, quote_for_sh, quote_for_user_shell, quote_for_windows};
```

- [ ] **Step 4: Run the tests**

Run: `cargo test -p avandar-tui-agent --all-features --lib pane`

Expected: PASS, 11 tests.

Run: `cargo test -p avandar-tui-agent --all-features --test public_api --test core_dependencies`

Expected: PASS, 6 and 2 tests. The second target shows that the core still has
no dependency. `Cargo.lock` gained this crate's edge to `avandar-tui-pty` and
nothing else.

- [ ] **Step 5: Commit**

```sh
git add Cargo.lock crates/avandar-tui-agent
git commit -m "feat(agent): run an agent in a terminal pane"
```

### Task 4: The stub agent, and a real pane

**Files:**

- Create: `crates/avandar-tui-agent/examples/stub_agent.rs`,
  `examples/stub_agent/{byte_input,console,key_input,log,second_process}.rs`,
  `tests/pane/{main,input,life,support}.rs`
- Change: `crates/avandar-tui-agent/Cargo.toml`, `Cargo.lock`

- [ ] **Step 1: Write the failing tests**

They wait for the stub's log, its ready file, a result or a closed connection,
never for a time. The time limit is only reached by a failure.

In `crates/avandar-tui-agent/Cargo.toml`, replace:

```toml
serde_json.workspace = true
```

with:

```toml
crossterm.workspace = true
serde_json.workspace = true

# The stub agent of the tests reads a console as an agent does.
[target.'cfg(windows)'.dev-dependencies]
crossterm_winapi.workspace = true
```

Create `crates/avandar-tui-agent/tests/pane/main.rs`:

```rust
//! Agents in a real pane, with the stub agent in place of each.
#![cfg(feature = "pty")]

mod input;
mod life;
mod support;
```

Create `crates/avandar-tui-agent/tests/pane/support.rs`:

```rust
//! A stub agent in a pane, its log, and waits on what it reports.

use std::{
    env,
    error::Error as _,
    fs,
    path::{Path, PathBuf},
    process,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use avandar_tui_agent::{
    AgentAdapter, AgentController, AgentError, AgentStatus, LaunchCommand, LaunchMethod,
    LaunchRequest, LaunchSpec, PaneTransport, SendResult, SessionId, SessionPlan, quote_for_sh,
    quote_for_windows, reference_adapters,
};
use avandar_tui_pty::{Pane, PaneEnvironment, PaneSettings, PtyError};
use serde_json::Value;

/// No machine needs as long, however busy it is: only a failure reaches it.
pub const TIME_LIMIT: Duration = Duration::from_secs(120);

/// Longer than every wait of a test together, so the key behind it is never
/// written.
pub const ENDLESS_SETTLE: Duration = Duration::from_secs(3_600);

pub type Controller = AgentController<PaneTransport>;

/// Arguments that a shell or a careless quote would change.
pub const HARD_ARGUMENTS: [&str; 17] = [
    "",
    "two words",
    "say \"hello & world\"",
    r#"a\"b"#,
    r"C:\a directory\",
    "%PATH%",
    "100%",
    "%1",
    "!PATH!",
    "^",
    "&",
    "|",
    "<",
    ">",
    "(",
    ")",
    "漢字 👩‍👩‍👧",
];

/// Waits until `find` finds something.
pub fn wait_for<T>(what: &str, mut find: impl FnMut() -> Option<T>) -> T {
    let end = Instant::now() + TIME_LIMIT;
    loop {
        if let Some(found) = find() {
            return found;
        }
        assert!(Instant::now() < end, "waited in vain for {what}");
        thread::sleep(Duration::from_millis(5));
    }
}

/// The stub, as `cargo test` builds it for this profile. How far above the test
/// program `examples` is differs between versions of cargo.
pub fn stub_program() -> PathBuf {
    let relative_path = format!("examples/stub_agent{}", env::consts::EXE_SUFFIX);
    let test_program = env::current_exe().expect("this test has a path");
    test_program
        .ancestors()
        .map(|directory| directory.join(&relative_path))
        .find(|program| program.is_file())
        .expect(
            "the stub is missing: `cargo test -p avandar-tui-agent --all-features` builds it, \
             and with `--test` it does not",
        )
}

/// A directory for one test, with a space in its name.
pub struct TestDirectory {
    path: PathBuf,
}

impl TestDirectory {
    pub fn new() -> Self {
        static NUM_CREATED: AtomicU32 = AtomicU32::new(0);
        let number = NUM_CREATED.fetch_add(1, Ordering::Relaxed);
        let path = env::temp_dir().join(format!("avandar agent {} {number}", process::id()));
        fs::create_dir_all(&path).expect("a directory for the test");
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        // A program that was just ended may still hold it for a moment.
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// One start of the stub: how it behaves, and what it wrote down.
pub struct StubRun {
    log_path: PathBuf,
    mode: &'static str,
    address: Option<String>,
}

impl StubRun {
    /// A run whose log is `name` in `directory`.
    pub fn new(directory: &TestDirectory, name: &str, mode: &'static str) -> Self {
        Self {
            log_path: directory.path().join(name),
            mode,
            address: None,
        }
    }

    /// The stub, and the process it starts, connect to `address`.
    pub fn with_connection_to(mut self, address: String) -> Self {
        self.address = Some(address);
        self
    }

    /// A new session of the stub in place of an agent.
    pub fn create_stub_request(&self, directory: &TestDirectory) -> LaunchRequest {
        self.create_request(directory, &stub_program())
    }

    /// A new session of `program`, which starts the stub.
    pub fn create_request(&self, directory: &TestDirectory, program: &Path) -> LaunchRequest {
        let session = SessionPlan::Fresh { session_id: None };
        let mut request = LaunchRequest::new(directory.path(), session);
        request.command = quote_program(program);
        request.method = LaunchMethod::Direct;
        let log_path = self.log_path.to_str().expect("the path is Unicode");
        request.environment = vec![
            ("STUB_AGENT_LOG".to_owned(), log_path.to_owned()),
            ("STUB_AGENT_MODE".to_owned(), self.mode.to_owned()),
        ];
        if let Some(address) = &self.address {
            request
                .environment
                .push(("STUB_AGENT_CONNECT".to_owned(), address.clone()));
        }
        request
    }

    /// Waits until the stub's terminal is set up.
    pub fn wait_until_ready(&self) {
        let mut ready_path = self.log_path.clone().into_os_string();
        ready_path.push(".ready");
        let ready_path = PathBuf::from(ready_path);
        wait_for("the stub to be ready", || ready_path.exists().then_some(()));
    }

    /// Every complete line of the log so far.
    pub fn records(&self) -> Vec<Value> {
        let log = fs::read_to_string(&self.log_path).unwrap_or_default();
        log.split_inclusive('\n')
            .filter(|line| line.ends_with('\n'))
            .map(|line| serde_json::from_str(line).expect("the log has JSON lines"))
            .collect()
    }

    /// The arguments the stub was started with.
    pub fn arguments(&self) -> Vec<String> {
        wait_for("the stub's arguments", || {
            let records = self.records();
            let start = records.iter().find(|record| record["kind"] == "start")?;
            serde_json::from_value(start["arguments"].clone()).ok()
        })
    }

    /// What reached the stub so far.
    pub fn input(&self) -> String {
        let records = self.records();
        let hex_texts = records.iter().filter_map(|record| record["hex"].as_str());
        let bytes: Vec<u8> = hex_texts.flat_map(from_hex).collect();
        String::from_utf8_lossy(&bytes).into_owned()
    }

    /// Waits until the input ends with `text`, and returns all of it.
    pub fn wait_for_input_end(&self, text: &str) -> String {
        wait_for("input to reach the stub", || {
            Some(self.input()).filter(|input| input.ends_with(text))
        })
    }
}

fn from_hex(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).expect("two hex digits"))
        .collect()
}

/// A path as one word of a configured command.
fn quote_program(program: &Path) -> String {
    let path = program.to_str().expect("the path is Unicode");
    if cfg!(windows) {
        quote_for_windows(path)
    } else {
        quote_for_sh(path)
    }
}

/// A controller with nothing started, over a pane of the usual size. A shutdown
/// gets more time than any machine needs, and returns as soon as it is done.
pub fn create_controller(adapter: Arc<dyn AgentAdapter>) -> Controller {
    let mut settings = PaneSettings::default();
    settings.shutdown.kill = TIME_LIMIT;
    let pane = Pane::new(settings);
    AgentController::new(
        adapter,
        PaneTransport::new(pane, PaneEnvironment::cleared()),
    )
}

/// Starts `request`. A pane on Windows refuses a start that took it too long.
/// That says something about the machine only, so it is tried again.
pub fn launch(controller: &mut Controller, request: &LaunchRequest, now: Instant) -> LaunchSpec {
    wait_for("a start in time", || {
        match controller.launch(request, now) {
            Ok(spec) => Some(spec),
            Err(error) if was_too_slow(&error) => None,
            Err(error) => panic!("the agent does not start: {error:?}"),
        }
    })
}

fn was_too_slow(error: &AgentError) -> bool {
    let source = error.source().and_then(|source| source.downcast_ref());
    matches!(source, Some(PtyError::Contain { source: None }))
}

/// Starts `request`, waits until the stub is ready, and returns when it was
/// started.
pub fn start(controller: &mut Controller, run: &StubRun, request: &LaunchRequest) -> Instant {
    let started_at = Instant::now();
    launch(controller, request, started_at);
    run.wait_until_ready();
    started_at
}

/// Starts `request`, and waits until the pane has seen the stub ask for
/// bracketed paste. Text can be sent at the returned time, always as a marked
/// paste.
pub fn start_asking(
    controller: &mut Controller,
    run: &StubRun,
    request: &LaunchRequest,
) -> Instant {
    let started_at = start(controller, run, request);
    wait_for("the agent to ask for bracketed paste", || {
        controller.paste_mode(started_at)
    });
    started_at
}

/// Waits for `count` results.
pub fn wait_for_results(controller: &mut Controller, count: usize) -> Vec<SendResult> {
    let mut results = Vec::new();
    wait_for("results", || {
        results.extend(controller.take_send_results());
        (results.len() >= count).then_some(())
    });
    results
}

/// Waits until the agent has ended by itself.
pub fn wait_for_end(controller: &Controller) -> AgentStatus {
    wait_for("the agent to end", || {
        Some(controller.status()).filter(|status| *status != AgentStatus::Running)
    })
}

/// Every reference adapter, once with a new session and once with a saved one.
pub fn agents_and_sessions() -> Vec<(Arc<dyn AgentAdapter>, SessionPlan)> {
    let session_id = SessionId::new("0198f2c4-7a1b-7c3d-8e4f-0123456789ab").expect("a valid id");
    let sessions = [
        SessionPlan::Fresh { session_id: None },
        SessionPlan::Resume { session_id },
    ];
    reference_adapters()
        .into_iter()
        .flat_map(|adapter| {
            sessions
                .clone()
                .map(|session| (Arc::clone(&adapter), session))
        })
        .collect()
}

/// `request` with every hard argument by itself, and with all of them at once
/// in each prompt the agent takes.
pub fn with_hard_arguments(
    mut request: LaunchRequest,
    agent_key: &str,
    session: SessionPlan,
) -> LaunchRequest {
    let prompt = format!("say {}", HARD_ARGUMENTS.join(" "));
    request.session = session;
    request.extra_arguments = HARD_ARGUMENTS.map(str::to_owned).to_vec();
    if agent_key == "opencode" {
        // It has no system prompt, and takes a prompt for a saved session only
        // with this flag.
        request.extra_arguments.push("--mini".to_owned());
    } else {
        request.system_prompt = Some(prompt.clone());
    }
    request.first_prompt = Some(prompt);
    request
}

/// The arguments of a launch without a shell.
pub fn direct_arguments(spec: &LaunchSpec) -> Vec<String> {
    let LaunchCommand::Direct { arguments, .. } = &spec.command else {
        panic!("a direct launch has no shell");
    };
    arguments.clone()
}
```

Create `crates/avandar-tui-agent/tests/pane/input.rs`:

```rust
//! What reaches the agent, and what the app learns about it.

use std::sync::Arc;

use avandar_tui_agent::{
    AgentError, AgentTransport as _, ClaudeCodeAdapter, CodexAdapter, DEFAULT_PASTE_WAIT,
    DEFAULT_SUBMIT_SETTLE, InputSequence, SendId, SendOutcome, SendResult, reference_adapters,
};

use crate::support::{
    ENDLESS_SETTLE, StubRun, TestDirectory, create_controller, start, start_asking,
    wait_for_results,
};

fn patient_adapter() -> Arc<ClaudeCodeAdapter> {
    Arc::new(ClaudeCodeAdapter::new().with_submit_settle(ENDLESS_SETTLE))
}

const fn to_result(id: SendId, outcome: SendOutcome) -> SendResult {
    SendResult { id, outcome }
}

#[test]
fn a_prompt_arrives_as_one_paste_and_then_the_agents_key() {
    let directory = TestDirectory::new();
    for adapter in reference_adapters() {
        let key = match adapter.key() {
            "codex" => "\t",
            "pi" if cfg!(windows) => "\x11",
            "pi" => "\x1b[13;3u",
            _ => "\r",
        };
        let run = StubRun::new(&directory, adapter.key(), "");
        let mut controller = create_controller(adapter);
        let now = start_asking(&mut controller, &run, &run.create_stub_request(&directory));

        let send_id = controller.send_prompt("one\ntwo 漢字 👩‍👩‍👧", now).unwrap();
        let input = run.wait_for_input_end(key);

        assert_eq!(input, format!("\x1b[200~one\rtwo 漢字 👩‍👩‍👧\x1b[201~{key}"));
        assert_eq!(
            wait_for_results(&mut controller, 1),
            [to_result(send_id, SendOutcome::Written)]
        );
        let writes = controller.transport().pane().recent_writes();
        let [text, key] = writes.as_slice() else {
            panic!("a prompt is two writes: {writes:?}");
        };
        assert!(key.at.duration_since(text.at) >= DEFAULT_SUBMIT_SETTLE);
    }
}

#[test]
fn overlapping_prompts_keep_their_text_and_key_together() {
    let directory = TestDirectory::new();
    let run = StubRun::new(&directory, "log", "");
    let mut controller = create_controller(Arc::new(CodexAdapter::new()));
    let now = start_asking(&mut controller, &run, &run.create_stub_request(&directory));

    let first_id = controller.send_prompt("one", now).unwrap();
    let second_id = controller.send_prompt("two", now).unwrap();
    controller.forward_input(b"x".to_vec()).unwrap();
    let input = run.wait_for_input_end("x");

    assert_eq!(input, "\x1b[200~one\x1b[201~\t\x1b[200~two\x1b[201~\tx");
    assert_eq!(
        wait_for_results(&mut controller, 2),
        [first_id, second_id].map(|id| to_result(id, SendOutcome::Written))
    );
}

#[test]
fn an_agent_that_never_asks_gets_typed_text_after_the_wait() {
    let directory = TestDirectory::new();
    let run = StubRun::new(&directory, "log", "no-paste");
    let mut controller = create_controller(Arc::new(CodexAdapter::new()));
    let started_at = start(&mut controller, &run, &run.create_stub_request(&directory));
    let early = controller.send_prompt("one\ntwo", started_at);
    assert!(matches!(early, Err(AgentError::NotReady)));

    controller
        .send_prompt("one\ntwo", started_at + DEFAULT_PASTE_WAIT)
        .unwrap();

    assert_eq!(run.wait_for_input_end("\t"), "one\ntwo\t");
}

#[test]
fn an_agent_that_dies_before_the_key_has_half_a_prompt_and_nothing_of_the_next() {
    let directory = TestDirectory::new();
    let run = StubRun::new(&directory, "log", "exit-on-text");
    let mut controller = create_controller(patient_adapter());
    let now = start_asking(&mut controller, &run, &run.create_stub_request(&directory));

    let first_id = controller.send_prompt("one", now).unwrap();
    let second_id = controller.send_prompt("two", now).unwrap();

    assert_eq!(
        wait_for_results(&mut controller, 2),
        [
            to_result(first_id, SendOutcome::PartlySent),
            to_result(second_id, SendOutcome::NotSent)
        ]
    );
    let refused = controller
        .transport_mut()
        .send(InputSequence::from_keys(b"x"));
    assert!(matches!(refused, Err(AgentError::Transport { .. })));
}

#[test]
fn a_prompt_of_a_stopped_agent_never_reaches_the_next() {
    let directory = TestDirectory::new();
    let first_run = StubRun::new(&directory, "first", "");
    let second_run = StubRun::new(&directory, "second", "");
    let mut controller = create_controller(patient_adapter());
    let now = start_asking(
        &mut controller,
        &first_run,
        &first_run.create_stub_request(&directory),
    );
    let first_id = controller.send_prompt("one", now).unwrap();
    first_run.wait_for_input_end("\x1b[201~");
    controller.shutdown().unwrap();

    let now = start_asking(
        &mut controller,
        &second_run,
        &second_run.create_stub_request(&directory),
    );
    let second_id = controller.type_text("two", now).unwrap();

    assert_eq!(
        wait_for_results(&mut controller, 2),
        [
            to_result(first_id, SendOutcome::PartlySent),
            to_result(second_id, SendOutcome::Written)
        ]
    );
    let input = second_run.wait_for_input_end("\x1b[201~");
    assert_eq!(input, "\x1b[200~two\x1b[201~");
}

#[test]
fn written_does_not_mean_that_the_agent_read_it() {
    let directory = TestDirectory::new();
    let run = StubRun::new(&directory, "log", "deaf");
    let mut controller = create_controller(Arc::new(CodexAdapter::new()));
    let now = start_asking(&mut controller, &run, &run.create_stub_request(&directory));

    let send_id = controller.send_prompt("one", now).unwrap();

    assert_eq!(
        wait_for_results(&mut controller, 1),
        [to_result(send_id, SendOutcome::Written)]
    );
    assert_eq!(run.input(), "");
}
```

Create `crates/avandar-tui-agent/tests/pane/life.rs`:

```rust
//! Starting, ending and following one agent after another.

use std::{
    io::{BufRead as _, BufReader, ErrorKind, Read as _},
    net::{TcpListener, TcpStream},
    sync::Arc,
    time::{Duration, Instant},
};

use avandar_tui_agent::{
    AgentExit, AgentStatus, AgentTransport as _, ClaudeCodeAdapter, DEFAULT_START_GRACE,
    ResumeFacts, SessionId, SessionPlan, is_resume_refused,
};

use crate::support::{
    StubRun, TIME_LIMIT, TestDirectory, agents_and_sessions, create_controller, direct_arguments,
    launch, start, start_asking, wait_for, wait_for_end, with_hard_arguments,
};

#[test]
fn every_agent_gets_each_of_its_arguments() {
    let directory = TestDirectory::new();
    for (index, (adapter, session)) in agents_and_sessions().into_iter().enumerate() {
        let run = StubRun::new(&directory, &index.to_string(), "");
        let request =
            with_hard_arguments(run.create_stub_request(&directory), adapter.key(), session);
        let mut controller = create_controller(Arc::clone(&adapter));

        let spec = launch(&mut controller, &request, Instant::now());

        assert_eq!(
            run.arguments(),
            direct_arguments(&spec),
            "{}",
            adapter.key()
        );
        controller.shutdown().unwrap();
    }
}

#[test]
fn the_next_agent_continues_below_the_one_that_ended() {
    let directory = TestDirectory::new();
    let first_run = StubRun::new(&directory, "first", "exit");
    let second_run = StubRun::new(&directory, "second", "");
    let mut controller = create_controller(Arc::new(ClaudeCodeAdapter::new()));
    let now = start_asking(
        &mut controller,
        &first_run,
        &first_run.create_stub_request(&directory),
    );
    controller.send_prompt("one", now).unwrap();
    let exit = AgentExit {
        is_success: true,
        code: Some(0),
    };
    assert_eq!(wait_for_end(&controller), AgentStatus::Exited(exit));

    // What it left has to be gone first, which `Exited` alone does not say.
    controller.shutdown().unwrap();
    start_asking(
        &mut controller,
        &second_run,
        &second_run.create_stub_request(&directory),
    );

    wait_for("both prompt lines on one screen", || {
        let count = controller
            .transport()
            .snapshot()
            .matches("stub agent")
            .count();
        (count == 2).then_some(())
    });
}

#[test]
fn a_real_refusal_is_recognized() {
    let directory = TestDirectory::new();
    let run = StubRun::new(&directory, "log", "refuse-resume");
    let mut request = run.create_stub_request(&directory);
    request.session = SessionPlan::Resume {
        session_id: SessionId::new("0").unwrap(),
    };
    let mut controller = create_controller(Arc::new(ClaudeCodeAdapter::new()));

    launch(&mut controller, &request, Instant::now());
    let status = wait_for_end(&controller);

    // The last output may reach the screen a moment after the end is known.
    wait_for("the refusal on the screen", || {
        let output = controller.transport().snapshot();
        let facts = ResumeFacts::new(status, Duration::ZERO, controller.has_submitted(), &output);
        is_resume_refused(controller.adapter().as_ref(), &facts, DEFAULT_START_GRACE).then_some(())
    });
}

#[test]
fn a_shutdown_ends_the_agent_and_what_it_started() {
    let directory = TestDirectory::new();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let run = StubRun::new(&directory, "log", "spawn-child").with_connection_to(address);
    let mut controller = create_controller(Arc::new(ClaudeCodeAdapter::new()));
    start(&mut controller, &run, &run.create_stub_request(&directory));
    let mut processes = [accept_connection(&listener), accept_connection(&listener)];
    processes.sort_by(|left, right| left.0.cmp(&right.0));
    let roles = [processes[0].0.as_str(), processes[1].0.as_str()];
    assert_eq!(roles, ["agent", "child"]);

    controller.shutdown().unwrap();

    for (role, connection) in &mut processes {
        assert!(is_closed(connection), "the {role} is still alive");
    }
    assert_eq!(controller.status(), AgentStatus::NotStarted);
}

/// Takes the connection of one process, and the role it says it has.
fn accept_connection(listener: &TcpListener) -> (String, TcpStream) {
    listener.set_nonblocking(true).unwrap();
    let (connection, _) = wait_for("a process to connect", || listener.accept().ok());
    connection.set_nonblocking(false).unwrap();
    connection.set_read_timeout(Some(TIME_LIMIT)).unwrap();
    let mut introduction = String::new();
    BufReader::new(&connection)
        .read_line(&mut introduction)
        .unwrap();
    let role = introduction.split(' ').next().unwrap_or_default();
    (role.to_owned(), connection)
}

/// A process that ended closes its connection, or leaves it reset. Only one
/// that is alive makes this wait for the whole time limit.
fn is_closed(connection: &mut TcpStream) -> bool {
    match connection.read(&mut [0]) {
        Ok(byte_count) => byte_count == 0,
        Err(error) => !matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut),
    }
}

#[test]
fn a_new_size_reaches_the_pane() {
    let mut controller = create_controller(Arc::new(ClaudeCodeAdapter::new()));

    controller.transport_mut().resize(10, 40).unwrap();

    let size = controller.transport().pane().size();
    assert_eq!((size.width, size.height), (40, 10));
    assert_eq!(
        controller.transport().page_rows(),
        controller.transport().pane().page_rows()
    );
}
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p avandar-tui-agent --all-features --test pane`

Expected: FAIL, 1 passed and 10 failed. Each of the ten says `the stub is
missing`. `a_new_size_reaches_the_pane` needs no stub.

- [ ] **Step 3: Write the stub**

On Windows a console hands a program key events or escape sequences, as the
program asks. An agent that asks for bracketed paste reads sequences, so the
stub does the same, and reads key events only with `no-paste`.

Create `crates/avandar-tui-agent/examples/stub_agent.rs`:

```rust
//! A program that behaves like an agent's terminal side and writes down what
//! it gets. The tests and the lab start it in place of an agent.
//!
//! ```sh
//! cargo run -p avandar-tui-agent --example stub_agent -- --log stub.jsonl
//! ```
//!
//! | Variable | Option | Holds |
//! | --- | --- | --- |
//! | `STUB_AGENT_LOG`, `PANE_LAB_CHILD_LOG` | `--log` | The log's path. The second is what the pty crate's lab gives a child |
//! | `STUB_AGENT_MODE` | `--mode` | One of the behaviors below. Without it, the stub reads until it is ended |
//! | `STUB_AGENT_CONNECT` | | An address. The stub and the process it leaves each hold a connection there for as long as they live, after sending their role and process id |
//!
//! The variables are for a stub whose arguments belong to an adapter.
//!
//! | Mode | Does |
//! | --- | --- |
//! | `refuse-resume` | Prints a refusal that an adapter knows, and fails |
//! | `exit` | Ends after the first submit |
//! | `exit-on-text` | Ends after the first input it reads |
//! | `deaf` | Never reads |
//! | `no-paste` | Never asks for bracketed paste |
//! | `spawn-child` | Starts a second process that outlives it |
//!
//! The log has one JSON object per line. `start` holds the arguments and the
//! names of the variables, `ready` follows once the terminal's modes are set,
//! and `<log>.ready` is created then. Everything that arrives is logged as
//! hexadecimal, in `hex`. On Windows only a stub that asks for bracketed paste
//! reads bytes, as an agent does there. With `no-paste` it gets key events, and
//! logs the bytes they stand for. Ctrl+D ends the stub.

#[path = "stub_agent/byte_input.rs"]
mod byte_input;
#[cfg(windows)]
#[path = "stub_agent/console.rs"]
mod console;
#[cfg(windows)]
#[path = "stub_agent/key_input.rs"]
mod key_input;
#[path = "stub_agent/log.rs"]
mod log;
#[path = "stub_agent/second_process.rs"]
mod second_process;

use std::{
    env,
    ffi::OsString,
    io::{self, Write as _},
    process::{self, ExitCode},
    thread,
};

use crossterm::terminal::{disable_raw_mode, enable_raw_mode};
use serde_json::{Value, json};

use byte_input::ByteInput;
use log::Log;

/// What an agent prints when it cannot find the session it should resume.
const REFUSAL: &str = "No conversation found with session ID: 0";
const LOG_VARIABLES: [&str; 2] = ["STUB_AGENT_LOG", "PANE_LAB_CHILD_LOG"];
const PROMPT_LINE: &str = "stub agent\r\n> ";
const ASK_FOR_PASTE: &str = "\x1b[?2004h";
const END_PASTE: &str = "\x1b[?2004l";

/// One thing that arrived, and what it means for the stub.
struct Arrival {
    record: Value,
    is_submit: bool,
    is_end: bool,
}

/// Where the stub's input comes from.
trait ReadInput {
    /// The next thing that arrives. `None` when the terminal is gone.
    fn read(&mut self) -> io::Result<Option<Arrival>>;
}

fn main() -> io::Result<ExitCode> {
    let mode = find_setting(&["STUB_AGENT_MODE"], "--mode").unwrap_or_default();
    let mode = mode.to_string_lossy();
    if mode == second_process::MODE {
        return second_process::live();
    }
    let _connection = second_process::connect("agent")?;
    let log_path = find_setting(&LOG_VARIABLES, "--log").ok_or_else(|| {
        let message = "name a log with --log <path> or STUB_AGENT_LOG";
        io::Error::new(io::ErrorKind::InvalidInput, message)
    })?;
    let mut log = Log::open(log_path)?;
    log.write(&describe_start())?;
    if mode == "refuse-resume" {
        println!("{REFUSAL}");
        return Ok(ExitCode::FAILURE);
    }
    let _second_process = (mode == "spawn-child")
        .then(second_process::start)
        .transpose()?;

    enable_raw_mode()?;
    let result = run(&mode, &mut log);
    write_to_terminal(END_PASTE)?;
    disable_raw_mode()?;
    result.map(|()| ExitCode::SUCCESS)
}

/// The first of the variables that is there, else the argument behind the
/// option.
fn find_setting(variables: &[&str], option: &str) -> Option<OsString> {
    variables.iter().find_map(env::var_os).or_else(|| {
        env::args_os()
            .skip_while(|argument| argument != option)
            .nth(1)
    })
}

fn describe_start() -> Value {
    let arguments: Vec<String> = env::args_os()
        .skip(1)
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    let mut variables: Vec<String> = env::vars_os()
        .map(|(name, _)| name.to_string_lossy().into_owned())
        .collect();
    variables.sort();
    json!({
        "kind": "start",
        "process_id": process::id(),
        "arguments": arguments,
        "variables": variables,
    })
}

/// The stub's life in raw mode. Everything it turns on is off again after it.
fn run(mode: &str, log: &mut Log) -> io::Result<()> {
    write_to_terminal(PROMPT_LINE)?;
    let asks_for_paste = mode != "no-paste";
    #[cfg(windows)]
    let _sequence_input = asks_for_paste
        .then(console::SequenceInput::turn_on)
        .transpose()?;
    if asks_for_paste {
        // By hand, because crossterm refuses to ask on Windows.
        write_to_terminal(ASK_FOR_PASTE)?;
    }
    log.write_ready()?;
    if mode == "deaf" {
        loop {
            thread::park();
        }
    }
    read_until_end(mode, &mut *create_input(asks_for_paste), log)?;
    log.write(&json!({"kind": "end"}))
}

#[cfg(windows)]
fn create_input(asks_for_paste: bool) -> Box<dyn ReadInput> {
    if asks_for_paste {
        Box::new(ByteInput::new())
    } else {
        Box::new(key_input::KeyInput)
    }
}

#[cfg(not(windows))]
fn create_input(_asks_for_paste: bool) -> Box<dyn ReadInput> {
    Box::new(ByteInput::new())
}

fn read_until_end(mode: &str, input: &mut dyn ReadInput, log: &mut Log) -> io::Result<()> {
    while let Some(arrival) = input.read()? {
        log.write(&arrival.record)?;
        let is_last = match mode {
            "exit" => arrival.is_submit,
            "exit-on-text" => true,
            _ => false,
        };
        if is_last || arrival.is_end {
            break;
        }
    }
    Ok(())
}

fn write_to_terminal(text: &str) -> io::Result<()> {
    let mut stdout = io::stdout().lock();
    stdout.write_all(text.as_bytes())?;
    stdout.flush()
}
```

Create `crates/avandar-tui-agent/examples/stub_agent/byte_input.rs`:

```rust
//! A terminal's bytes, on every platform. On Windows a console gives them to a
//! program that turned escape sequences on.

use std::io::{self, Read as _};

use serde_json::json;

use crate::{Arrival, ReadInput, log::bytes_to_hex};

const PASTE_START: &[u8] = b"\x1b[200~";
const PASTE_END: &[u8] = b"\x1b[201~";
/// The keys with which the reference adapters submit.
const SUBMIT_KEYS: [&[u8]; 4] = [b"\r", b"\t", b"\x1b[13;3u", b"\x11"];
const END_KEY: u8 = 0x04;

/// Reads the terminal, and remembers everything it read: a paste may come in
/// several reads.
pub struct ByteInput {
    everything: Vec<u8>,
}

impl ByteInput {
    pub const fn new() -> Self {
        Self {
            everything: Vec::new(),
        }
    }
}

impl ReadInput for ByteInput {
    fn read(&mut self) -> io::Result<Option<Arrival>> {
        let mut buffer = [0; 4096];
        let length = io::stdin().lock().read(&mut buffer)?;
        let bytes = &buffer[..length];
        if bytes.is_empty() {
            return Ok(None);
        }
        self.everything.extend_from_slice(bytes);
        Ok(Some(Arrival {
            record: json!({"kind": "read", "hex": bytes_to_hex(bytes)}),
            is_submit: has_submit_key(&self.everything),
            is_end: bytes.contains(&END_KEY),
        }))
    }
}

/// Whether one of the keys is there outside a paste.
fn has_submit_key(bytes: &[u8]) -> bool {
    let is_key_in = |part: &[u8]| SUBMIT_KEYS.iter().any(|key| find(part, key).is_some());
    let Some(start) = find(bytes, PASTE_START) else {
        return is_key_in(bytes);
    };
    let rest = &bytes[start..];
    is_key_in(&bytes[..start])
        || find(rest, PASTE_END).is_some_and(|end| has_submit_key(&rest[end + PASTE_END.len()..]))
}

fn find(bytes: &[u8], wanted: &[u8]) -> Option<usize> {
    bytes
        .windows(wanted.len())
        .position(|window| window == wanted)
}
```

Create `crates/avandar-tui-agent/examples/stub_agent/key_input.rs`:

```rust
//! A console's key events, for a stub that never asked for bracketed paste.

use std::io;

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use serde_json::{Value, json};

use crate::{Arrival, ReadInput, log::bytes_to_hex};

/// Reads the console's events.
pub struct KeyInput;

impl ReadInput for KeyInput {
    fn read(&mut self) -> io::Result<Option<Arrival>> {
        let event = event::read()?;
        let Event::Key(key) = event else {
            return Ok(Some(Arrival {
                record: json!({"kind": "event", "event": format!("{event:?}")}),
                is_submit: false,
                is_end: false,
            }));
        };
        let is_press = key.kind != KeyEventKind::Release;
        Ok(Some(Arrival {
            record: describe_key(&key),
            is_submit: is_press && is_submit_key(&key),
            is_end: is_press && is_control(&key) && key.code == KeyCode::Char('d'),
        }))
    }
}

fn describe_key(key: &KeyEvent) -> Value {
    let text = if key.kind == KeyEventKind::Release {
        String::new()
    } else {
        to_typed_text(key)
    };
    json!({
        "kind": "key",
        "key_kind": format!("{:?}", key.kind),
        "code": format!("{:?}", key.code),
        "is_control": is_control(key),
        "hex": bytes_to_hex(text.as_bytes()),
    })
}

/// What was typed to make this key. A line break comes as Ctrl+Enter or
/// Ctrl+J, and a plain Enter is the key that submits.
fn to_typed_text(key: &KeyEvent) -> String {
    match key.code {
        KeyCode::Enter | KeyCode::Char('j') if is_control(key) => "\n".to_owned(),
        KeyCode::Enter => "\r".to_owned(),
        KeyCode::Tab => "\t".to_owned(),
        KeyCode::Char('q') if is_control(key) => "\x11".to_owned(),
        KeyCode::Char(character) => character.to_string(),
        _ => String::new(),
    }
}

/// The keys with which the reference adapters submit. Ctrl+Enter is what a
/// console makes of a typed line break.
const fn is_submit_key(key: &KeyEvent) -> bool {
    match key.code {
        KeyCode::Enter => !is_control(key),
        KeyCode::Tab => true,
        KeyCode::Char('q') => is_control(key),
        _ => false,
    }
}

const fn is_control(key: &KeyEvent) -> bool {
    key.modifiers.contains(KeyModifiers::CONTROL)
}
```

Create `crates/avandar-tui-agent/examples/stub_agent/console.rs`:

```rust
//! Escape sequences from a Windows console. A program that asks for bracketed
//! paste reads them, or it would never see where a paste begins and ends.

use std::io;

use crossterm_winapi::{ConsoleMode, Handle, HandleType};

const ENABLE_VIRTUAL_TERMINAL_INPUT: u32 = 0x0200;

/// Escape sequences, for as long as this value lives.
pub struct SequenceInput {
    console_mode: ConsoleMode,
}

impl SequenceInput {
    pub fn turn_on() -> io::Result<Self> {
        let console_mode = ConsoleMode::from(Handle::new(HandleType::InputHandle)?);
        console_mode.set_mode(console_mode.mode()? | ENABLE_VIRTUAL_TERMINAL_INPUT)?;
        Ok(Self { console_mode })
    }
}

impl Drop for SequenceInput {
    fn drop(&mut self) {
        // The console may be gone already.
        if let Ok(mode) = self.console_mode.mode() {
            let _ = self
                .console_mode
                .set_mode(mode & !ENABLE_VIRTUAL_TERMINAL_INPUT);
        }
    }
}
```

Create `crates/avandar-tui-agent/examples/stub_agent/log.rs`:

```rust
//! The stub's log: one JSON object per line, and a file that says it is ready.

use std::{
    ffi::OsString,
    fmt::Write as _,
    fs::File,
    io::{self, Write as _},
    path::PathBuf,
};

use serde_json::{Value, json};

/// A log that is written line by line, so a test can follow it.
pub struct Log {
    file: File,
    ready_path: PathBuf,
}

impl Log {
    /// Adds to the file at `path`.
    pub fn open(path: OsString) -> io::Result<Self> {
        let mut ready_path = path.clone();
        ready_path.push(".ready");
        Ok(Self {
            file: File::options().create(true).append(true).open(path)?,
            ready_path: ready_path.into(),
        })
    }

    /// One write per line, so that nobody reads half of one.
    pub fn write(&mut self, record: &Value) -> io::Result<()> {
        self.file.write_all(format!("{record}\n").as_bytes())
    }

    /// Says that the terminal's modes are set.
    pub fn write_ready(&mut self) -> io::Result<()> {
        self.write(&json!({"kind": "ready"}))?;
        File::create(&self.ready_path).map(drop)
    }
}

/// Two digits per byte.
pub fn bytes_to_hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut hex, byte| {
        // Writing to a `String` cannot fail.
        let _ = write!(hex, "{byte:02x}");
        hex
    })
}
```

Create `crates/avandar-tui-agent/examples/stub_agent/second_process.rs`:

```rust
//! A process that the stub leaves behind, and the connections that show when
//! each of the two has ended.

use std::{
    env,
    io::{self, Write as _},
    net::TcpStream,
    process::{self, Child, Command, ExitCode, Stdio},
    thread,
};

/// The value of `STUB_AGENT_MODE` that makes the stub be this process.
pub const MODE: &str = "second-process";

/// Starts it on the stub's terminal. On macOS and Linux it is in a process
/// group of its own, so that the end of the stub does not end it.
pub fn start() -> io::Result<Child> {
    let mut command = Command::new(env::current_exe()?);
    command.env("STUB_AGENT_MODE", MODE).stdin(Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    command.spawn()
}

/// The whole life of the second process: it waits to be ended.
pub fn live() -> io::Result<ExitCode> {
    let _connection = connect("child")?;
    loop {
        thread::park();
    }
}

/// Holds a connection to `STUB_AGENT_CONNECT`, when there is one. It closes
/// with the process, however that ends.
pub fn connect(role: &str) -> io::Result<Option<TcpStream>> {
    let Ok(address) = env::var("STUB_AGENT_CONNECT") else {
        return Ok(None);
    };
    let mut connection = TcpStream::connect(address)?;
    connection.write_all(format!("{role} {}\n", process::id()).as_bytes())?;
    Ok(Some(connection))
}
```

- [ ] **Step 4: Run the tests**

`--test pane` alone does not build the stub, so this runs the whole crate.

Run: `cargo test -p avandar-tui-agent --all-features`

Expected: PASS. 155 tests in the crate, 11 in `pane`, 6 in `public_api`, 2 in
`core_dependencies` and 1 in the README. `cmd_shim` has none outside Windows.

- [ ] **Step 5: Commit**

```sh
git add Cargo.lock crates/avandar-tui-agent
git commit -m "test(agent): prove the controller against a stub agent in a real pane"
```

### Task 5: The two proofs on Windows

These are the pending proofs of this slice. They come as soon as there is
something to prove, before anything is built on their answer.

**Files:**

- Create: `crates/avandar-tui-agent/tests/pane/shim.rs`
- Change: `crates/avandar-tui-agent/tests/pane/main.rs`

- [ ] **Step 1: Write the proof of `.cmd` agents**

One shim is a line written here. The other is written by npm itself, from a
package made in the test's directory and installed without the network. Each
agent is started fresh and resumed, by its bare name and by its path, with every
argument that `cmd.exe` might change.

Create `crates/avandar-tui-agent/tests/pane/shim.rs`:

```rust
//! An agent installed as a `.cmd` file: found, given every argument, and
//! stopped. Many agents are installed so on Windows.

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
    time::Instant,
};

use avandar_tui_agent::{
    AgentError, AgentStatus, AgentTransport as _, CodexAdapter, LaunchRequest,
};

use crate::support::{
    StubRun, TestDirectory, agents_and_sessions, create_controller, direct_arguments, launch,
    start_asking, stub_program, wait_for, with_hard_arguments,
};

const SHIM_NAME: &str = "stub-agent";

/// A shim of one line, in a directory with a space in its name.
fn write_one_line_shim(directory: &Path) -> PathBuf {
    let shim_directory = directory.join("one line");
    fs::create_dir_all(&shim_directory).expect("a directory for the shim");
    let shim = shim_directory.join(format!("{SHIM_NAME}.cmd"));
    let line = format!("@\"{}\" %*\r\n", stub_program().display());
    fs::write(&shim, line).expect("the shim can be written");
    shim
}

/// The shim that npm writes for a package whose command is the stub. The
/// package is made here and installed without the network.
fn install_shim_with_npm(directory: &Path) -> PathBuf {
    let package = directory.join("package");
    let prefix = directory.join("npm global");
    for created in [&package, &prefix] {
        fs::create_dir_all(created).expect("a directory for npm");
    }
    fs::copy(stub_program(), package.join("stub_agent.exe")).expect("the stub can be copied");
    let manifest = serde_json::json!({
        "name": SHIM_NAME,
        "version": "1.0.0",
        "bin": {SHIM_NAME: "stub_agent.exe"},
    });
    fs::write(package.join("package.json"), manifest.to_string()).expect("a package file");
    run_npm(&package, &["pack"]);
    let archive = package.join(format!("{SHIM_NAME}-1.0.0.tgz"));
    let prefix_argument = format!("--prefix={}", prefix.display());
    let archive_argument = archive.to_str().expect("the path is Unicode");
    run_npm(
        &package,
        &[
            "install",
            "--global",
            "--offline",
            &prefix_argument,
            archive_argument,
        ],
    );
    let shim = prefix.join(format!("{SHIM_NAME}.cmd"));
    assert!(shim.is_file(), "npm wrote no shim");
    shim
}

fn run_npm(directory: &Path, arguments: &[&str]) {
    let output = Command::new("npm.cmd")
        .args(arguments)
        .args(["--no-audit", "--no-fund", "--loglevel=error"])
        .current_dir(directory)
        .output()
        .expect("npm runs");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// `request` for the shim by its bare name. Its directory is the first one in
/// the agent's search path.
fn by_bare_name(mut request: LaunchRequest, shim: &Path) -> LaunchRequest {
    let shim_directory = shim.parent().expect("a file is in a directory");
    let search_path = env::var("PATH").expect("a search path");
    let search_path = format!("{};{search_path}", shim_directory.display());
    request.command = String::from(SHIM_NAME);
    request.environment.push(("PATH".to_owned(), search_path));
    request
}

fn assert_every_argument_arrives(directory: &TestDirectory, shim: &Path) {
    for (index, (adapter, session)) in agents_and_sessions().into_iter().enumerate() {
        for is_bare_name in [true, false] {
            let run = StubRun::new(directory, &format!("{index} {is_bare_name}"), "");
            let mut request = run.create_request(directory, shim);
            if is_bare_name {
                request = by_bare_name(request, shim);
            }
            let request = with_hard_arguments(request, adapter.key(), session.clone());
            let mut controller = create_controller(Arc::clone(&adapter));

            let spec = launch(&mut controller, &request, Instant::now());

            let arguments = run.arguments();
            assert_eq!(arguments, direct_arguments(&spec), "{}", adapter.key());
            controller.shutdown().unwrap();
        }
    }
}

#[test]
fn a_one_line_shim_forwards_every_argument_of_every_agent() {
    let directory = TestDirectory::new();
    let shim = write_one_line_shim(directory.path());

    assert_every_argument_arrives(&directory, &shim);
}

#[test]
fn a_shim_that_npm_wrote_forwards_every_argument_of_every_agent() {
    let directory = TestDirectory::new();
    let shim = install_shim_with_npm(directory.path());

    assert_every_argument_arrives(&directory, &shim);
}

#[test]
fn a_prompt_no_shim_can_carry_starts_nothing_and_arrives_as_input() {
    let directory = TestDirectory::new();
    let shim = write_one_line_shim(directory.path());
    let refused_run = StubRun::new(&directory, "refused", "");
    let mut controller = create_controller(Arc::new(CodexAdapter::new()));
    let longer_than_a_line = "x".repeat(8_191);
    for prompt in ["one\ntwo", "one\0two", &longer_than_a_line] {
        let mut request = refused_run.create_request(&directory, &shim);
        request.first_prompt = Some(prompt.to_owned());

        let refused = controller.launch(&request, Instant::now());

        assert!(matches!(refused, Err(AgentError::Unsupported { .. })));
        assert_eq!(controller.status(), AgentStatus::NotStarted);
        assert_eq!(controller.transport().child_pid(), None);
    }
    assert!(refused_run.records().is_empty(), "the stub was started");

    let run = StubRun::new(&directory, "log", "");
    let request = run.create_request(&directory, &shim);
    let now = start_asking(&mut controller, &run, &request);
    controller.send_prompt("one\ntwo", now).unwrap();

    let input = run.wait_for_input_end("\t");
    assert_eq!(input, "\x1b[200~one\rtwo\x1b[201~\t");
}

/// Whether the system still lists a process.
fn is_alive(process_id: u64) -> bool {
    let filter = format!("PID eq {process_id}");
    let output = Command::new("tasklist")
        .args(["/NH", "/FO", "CSV", "/FI", &filter])
        .output()
        .expect("tasklist runs");
    String::from_utf8_lossy(&output.stdout).contains(&format!("\"{process_id}\""))
}

#[test]
fn a_shutdown_ends_the_shell_of_a_shim_and_the_agent_below_it() {
    let directory = TestDirectory::new();
    let shims = [
        write_one_line_shim(directory.path()),
        install_shim_with_npm(directory.path()),
    ];
    for (index, shim) in shims.iter().enumerate() {
        let run = StubRun::new(&directory, &index.to_string(), "");
        let mut controller = create_controller(Arc::new(CodexAdapter::new()));
        let request = run.create_request(&directory, shim);
        start_asking(&mut controller, &run, &request);
        let shell_id = controller.transport().child_pid().expect("it runs");
        let agent_id = run.records()[0]["process_id"].as_u64().expect("an id");
        let process_ids = [u64::from(shell_id), agent_id];
        assert_ne!(process_ids[0], process_ids[1]);
        assert_eq!(process_ids.map(is_alive), [true, true]);

        controller.shutdown().unwrap();

        // The list may still have a process that has just ended.
        wait_for("both to be gone", || {
            (process_ids.map(is_alive) == [false, false]).then_some(())
        });
    }
}
```

In `crates/avandar-tui-agent/tests/pane/main.rs`, replace:

```rust
mod life;
```

with:

```rust
mod life;
#[cfg(windows)]
mod shim;
```

- [ ] **Step 2: Check it for Windows from here**

Run:

```sh
cargo check -p avandar-tui-agent --all-features --tests --examples --target x86_64-pc-windows-msvc
```

Expected: `Finished`, with no warning of this crate.

- [ ] **Step 3: Commit and run it on the runner**

```sh
git add crates/avandar-tui-agent
git commit -m "test(agent): prove agents installed as .cmd shims on Windows"
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
./rig/windows/run.sh --run-id "$run" --wait
```

Expected: one line of JSON with `"conclusion":"success"`, and the Windows log
under `target/windows-ci/`. The runner's Node brings npm.

- [ ] **Step 4: Read both proofs in the log**

Run:

```sh
grep -hE 'test (shim|input|life)::' target/windows-ci/"$run"/jobs/Windows-*.log
```

Expected: each of the 15 tests ends in `ok`, once with each toolchain. They are
the two proofs:

| Proof | Point | Test |
| --- | --- | --- |
| A `.cmd` agent gets every argument | Found by name and by path, both with a space in the directory. Each adapter, fresh and resumed, gets exactly its arguments, for a one-line shim and one npm wrote. | `shim::a_one_line_shim_forwards_every_argument_of_every_agent`, `shim::a_shim_that_npm_wrote_forwards_every_argument_of_every_agent` |
| | A line break, a NUL character and a line that is too long start nothing. The prompt then arrives through `send_prompt`. | `shim::a_prompt_no_shim_can_carry_starts_nothing_and_arrives_as_input` |
| | After a shutdown neither `cmd.exe` nor the agent is alive | `shim::a_shutdown_ends_the_shell_of_a_shim_and_the_agent_below_it` |
| A prompt arrives whole | Two lines with CJK and emoji, every character once and in order, the line break inside the paste, and that agent's key last | `input::a_prompt_arrives_as_one_paste_and_then_the_agents_key` |
| | With the wait ended and no markers, the line break is not a plain Enter | `input::an_agent_that_never_asks_gets_typed_text_after_the_wait` |

- [ ] **Step 5: If one fails, stop here**

A proof that fails is fixed and proved again. Look first at what the stub logged
against what `recent_writes` says was written: the first is the console's work,
the second this crate's.

- A shim that loses an argument: the quoting is the pty crate's. Its spec names
  the [next route](../specs/avandar-tui-pty.md#windows-proofs), one variable for
  each argument. This slice waits for it.
- A prompt that loses its markers but no character: see the second assumption
  above. That is a pass.
- A prompt that loses characters, or whose line break submits: `typed` and
  `bracketed` are the two forms there are. If neither arrives whole, sending
  prompts on Windows is held, and with it the crate's first release. Say so in
  the pull request with the log, change the spec openly, and claim nothing in
  the docs. Tasks 6 and 7 do not depend on it. Task 8 does: the crate keeps
  `publish = false` and stays out of the umbrella until both have passed.

Task 7 records the result, together with what the scenarios show.

### Task 6: The queue

**Files:**

- Create: `crates/avandar-tui-agent/src/queue/{mod,reply_watcher,tests}.rs`,
  `tests/pane/delivery.rs`
- Change: `crates/avandar-tui-agent/src/lib.rs`, `src/recording_transport.rs`,
  `tests/pane/main.rs`

- [ ] **Step 1: Write the failing tests**

`queue/tests.rs` has the queue by itself, then with a controller over the
recording transport. `tests/pane/delivery.rs` has the two cases where a real
agent matters: overlapping prompts, and one that dies between text and key.

In `crates/avandar-tui-agent/src/recording_transport.rs`, replace:

```rust
        self.results.push(SendResult { id, outcome });
```

with:

```rust
        self.results.push(SendResult { id, outcome });
    }

    /// The agent ends by itself, in the wait between the text and the key of
    /// the oldest waiting sequence.
    pub fn end_agent(&mut self, status: AgentStatus) {
        self.status = status;
        if !self.waiting.is_empty() {
            self.settle_next(SendOutcome::PartlySent);
        }
        self.drop_waiting();
```

Create `crates/avandar-tui-agent/src/queue/mod.rs`:

```rust
//! Which of an app's items become prompts, and when. It holds ids only: no
//! text, no thread and no clock.

mod reply_watcher;
#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-agent/src/queue/reply_watcher.rs`:

```rust
//! Replies that arrived since the app started.

#[cfg(test)]
mod tests {
    use super::*;

    fn observe(watcher: &mut ReplyWatcher, replies: &[&'static str]) -> Vec<&'static str> {
        watcher
            .observe(replies, |reply| reply)
            .into_iter()
            .copied()
            .collect()
    }

    #[test]
    fn replies_there_at_the_start_are_not_new() {
        let mut watcher = ReplyWatcher::new();

        assert_eq!(observe(&mut watcher, &["a", "b"]), Vec::<&str>::new());
        assert_eq!(observe(&mut watcher, &["a", "b"]), Vec::<&str>::new());
    }

    #[test]
    fn a_new_reply_is_noticed_once_and_in_order() {
        let mut watcher = ReplyWatcher::new();
        observe(&mut watcher, &[]);

        assert_eq!(observe(&mut watcher, &["b", "a"]), ["b", "a"]);
        assert_eq!(observe(&mut watcher, &["b", "c", "a"]), ["c"]);
    }

    #[test]
    fn a_reply_that_went_away_and_came_back_is_not_new() {
        let mut watcher = ReplyWatcher::new();
        observe(&mut watcher, &["a"]);
        observe(&mut watcher, &[]);

        assert_eq!(observe(&mut watcher, &["a"]), Vec::<&str>::new());
    }
}
```

Create `crates/avandar-tui-agent/src/queue/tests.rs`:

```rust
//! The queue by itself, then with a controller and a transport whose results
//! arrive when the test says so.

use std::{sync::Arc, time::Instant};

use super::*;
use crate::{
    AgentController, AgentExit, AgentStatus, ClaudeCodeAdapter, LaunchCommand, LaunchSpec,
    recording_transport::RecordingTransport,
};

const EVERY_MODE: [DeliveryMode; 3] = [
    DeliveryMode::Eager,
    DeliveryMode::Hold,
    DeliveryMode::SendAll,
];

fn to_ids(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

/// A queue with a baseline of nothing.
fn started_queue() -> PromptQueue {
    let mut queue = PromptQueue::new();
    queue.seed_baseline([]);
    queue
}

fn select<'a>(
    queue: &PromptQueue,
    open_items: &'a [&'static str],
    mode: DeliveryMode,
) -> QueueSelection<'a, &'static str> {
    queue.select(open_items, |item| item, mode)
}

/// The prompts and the held ids, as plain names.
fn show(selection: &QueueSelection<'_, &'static str>) -> (Vec<Vec<&'static str>>, Vec<String>) {
    let prompts = selection
        .prompts
        .iter()
        .map(|items| items.iter().map(|item| **item).collect())
        .collect();
    (prompts, selection.held_ids.clone())
}

const fn to_result(number: u64, outcome: SendOutcome) -> SendResult {
    SendResult {
        id: SendId::new(number),
        outcome,
    }
}

#[test]
fn nothing_is_selected_before_the_baseline_and_nothing_old_after_it() {
    let mut queue = PromptQueue::new();
    for mode in EVERY_MODE {
        assert_eq!(show(&select(&queue, &["a"], mode)), (vec![], vec![]));
    }

    queue.seed_baseline(to_ids(&["a", "closed"]));
    queue.seed_baseline(to_ids(&["b"]));

    for mode in [DeliveryMode::Eager, DeliveryMode::SendAll] {
        let selection = select(&queue, &["a", "b", "closed"], mode);
        assert_eq!(show(&selection), (vec![vec!["b"]], vec![]));
    }
}

#[test]
fn eager_makes_one_prompt_per_item() {
    let selection = started_queue();

    let selection = select(&selection, &["a", "b"], DeliveryMode::Eager);

    assert_eq!(show(&selection), (vec![vec!["a"], vec!["b"]], vec![]));
}

#[test]
fn held_items_are_flushed_as_one_prompt() {
    let queue = started_queue();

    let held = select(&queue, &["a", "b"], DeliveryMode::Hold);
    assert_eq!(show(&held), (vec![], to_ids(&["a", "b"])));

    let flushed = select(&queue, &["a", "b"], DeliveryMode::SendAll);
    assert_eq!(show(&flushed), (vec![vec!["a", "b"]], vec![]));
    let nothing = select(&queue, &[], DeliveryMode::SendAll);
    assert_eq!(show(&nothing), (vec![], vec![]));
}

#[test]
fn a_requested_item_goes_alone_and_may_be_requested_early() {
    let mut queue = started_queue();
    queue.request_now(to_ids(&["b"]));

    let early = select(&queue, &["a"], DeliveryMode::Hold);
    assert_eq!(show(&early), (vec![], to_ids(&["a"])));

    let selection = select(&queue, &["a", "b"], DeliveryMode::Hold);
    assert_eq!(show(&selection), (vec![vec!["b"]], to_ids(&["a"])));
}

#[test]
fn what_was_held_at_the_last_quit_is_held_again() {
    let mut queue = PromptQueue::from_held(to_ids(&["b"]));
    queue.seed_baseline(to_ids(&["a", "b"]));

    let selection = select(&queue, &["a", "b"], DeliveryMode::Hold);

    assert_eq!(show(&selection), (vec![], to_ids(&["b"])));
}

#[test]
fn an_item_on_its_way_is_in_no_selection() {
    let mut queue = started_queue();
    queue.mark_pending(SendId::new(1), to_ids(&["a"]));
    queue.request_now(to_ids(&["a"]));

    for mode in EVERY_MODE {
        assert_eq!(show(&select(&queue, &["a"], mode)), (vec![], vec![]));
    }
}

#[test]
fn a_sent_item_is_never_selected_again_not_even_when_asked_for() {
    let mut queue = started_queue();
    queue.mark_pending(SendId::new(1), to_ids(&["a", "b"]));

    let outcome = queue.settle(to_result(1, SendOutcome::Written));

    let item_ids = to_ids(&["a", "b"]);
    assert_eq!(outcome, Some(PromptOutcome::Sent { item_ids }));
    queue.request_now(to_ids(&["a"]));
    for mode in EVERY_MODE {
        assert_eq!(show(&select(&queue, &["a", "b"], mode)), (vec![], vec![]));
    }
}

#[test]
fn a_returned_item_is_selected_again_and_its_request_still_stands() {
    let mut queue = started_queue();
    queue.request_now(to_ids(&["a"]));
    queue.mark_pending(SendId::new(1), to_ids(&["a"]));

    let outcome = queue.settle(to_result(1, SendOutcome::NotSent));

    let item_ids = to_ids(&["a"]);
    assert_eq!(outcome, Some(PromptOutcome::Returned { item_ids }));
    let selection = select(&queue, &["a", "b"], DeliveryMode::Hold);
    assert_eq!(show(&selection), (vec![vec!["a"]], to_ids(&["b"])));
}

#[test]
fn an_uncertain_item_waits_for_a_person() {
    let mut queue = started_queue();
    queue.mark_pending(SendId::new(1), to_ids(&["a"]));

    let outcome = queue.settle(to_result(1, SendOutcome::PartlySent));

    let item_ids = to_ids(&["a"]);
    assert_eq!(outcome, Some(PromptOutcome::Uncertain { item_ids }));
    for mode in EVERY_MODE {
        assert_eq!(show(&select(&queue, &["a"], mode)), (vec![], vec![]));
    }

    queue.put_back(to_ids(&["a"]));
    queue.request_now(to_ids(&["a"]));
    let selection = select(&queue, &["a"], DeliveryMode::Hold);
    assert_eq!(show(&selection), (vec![vec!["a"]], vec![]));
}

#[test]
fn a_result_that_is_not_the_queues_changes_nothing() {
    let mut queue = started_queue();
    queue.mark_pending(SendId::new(1), to_ids(&["a"]));

    assert_eq!(queue.settle(to_result(2, SendOutcome::NotSent)), None);

    let selection = select(&queue, &["a"], DeliveryMode::Eager);
    assert_eq!(show(&selection), (vec![], vec![]));
}

#[test]
fn debug_shows_counts_and_ids_and_needs_no_debug_of_the_items() {
    struct Comment {
        id: String,
        #[expect(dead_code, reason = "text that must not be shown")]
        body: &'static str,
    }
    let to_comment = |id: &str| Comment {
        id: id.to_owned(),
        body: "MARKER-7f3a",
    };
    let comments = [to_comment("a"), to_comment("b")];
    let mut queue = started_queue();
    queue.request_now(to_ids(&["a"]));

    let selection = queue.select(&comments, |comment| &comment.id, DeliveryMode::Hold);

    let shown = format!("{selection:?}");
    assert_eq!(
        shown,
        "QueueSelection { prompt_item_counts: [1], held_ids: [\"b\"] }"
    );
    assert!(!format!("{selection:#?}").contains("MARKER"));
}

type Controller = AgentController<RecordingTransport>;

fn agent_spec() -> LaunchSpec {
    let command = LaunchCommand::Direct {
        program: "agent".into(),
        arguments: Vec::new(),
    };
    LaunchSpec::new(command, "work")
}

fn started_controller() -> Controller {
    let adapter = Arc::new(ClaudeCodeAdapter::new());
    let mut controller = AgentController::new(adapter, RecordingTransport::new());
    controller.spawn(&agent_spec(), Instant::now()).unwrap();
    controller
}

/// One turn of an app's loop: results first, then new prompts.
fn deliver(
    queue: &mut PromptQueue,
    controller: &mut Controller,
    open_items: &[&'static str],
    mode: DeliveryMode,
) -> Vec<PromptOutcome> {
    let outcomes = controller
        .take_send_results()
        .into_iter()
        .filter_map(|result| queue.settle(result))
        .collect();
    let selection = queue.select(open_items, |item| item, mode);
    for items in &selection.prompts {
        let words: Vec<&str> = items.iter().map(|item| **item).collect();
        let Ok(send_id) = controller.send_prompt(&words.join(" and "), Instant::now()) else {
            break;
        };
        queue.mark_pending(send_id, to_ids(&words));
    }
    outcomes
}

#[test]
fn an_agent_that_dies_between_text_and_key_leaves_one_uncertain_and_one_returned() {
    let mut queue = started_queue();
    let mut controller = started_controller();
    deliver(
        &mut queue,
        &mut controller,
        &["a", "b"],
        DeliveryMode::Eager,
    );
    let ended = AgentStatus::Exited(AgentExit {
        is_success: false,
        code: Some(1),
    });
    controller.transport_mut().end_agent(ended);

    let outcomes = deliver(
        &mut queue,
        &mut controller,
        &["a", "b"],
        DeliveryMode::Eager,
    );

    let expected = [
        PromptOutcome::Uncertain {
            item_ids: to_ids(&["a"]),
        },
        PromptOutcome::Returned {
            item_ids: to_ids(&["b"]),
        },
    ];
    assert_eq!(outcomes, expected);
    // Nothing runs, so the prompt was refused and its item is still queued.
    let selection = select(&queue, &["a", "b"], DeliveryMode::Eager);
    assert_eq!(show(&selection), (vec![vec!["b"]], vec![]));
}

#[test]
fn overlapping_prompts_settle_their_own_items() {
    let mut queue = started_queue();
    let mut controller = started_controller();
    deliver(
        &mut queue,
        &mut controller,
        &["a", "b"],
        DeliveryMode::Eager,
    );
    for mode in EVERY_MODE {
        assert_eq!(show(&select(&queue, &["a", "b"], mode)), (vec![], vec![]));
    }
    let transport = controller.transport_mut();
    transport.settle_next(SendOutcome::Written);
    transport.settle_next(SendOutcome::Written);

    let outcomes = deliver(&mut queue, &mut controller, &[], DeliveryMode::Hold);

    let expected = ["a", "b"].map(|item| PromptOutcome::Sent {
        item_ids: to_ids(&[item]),
    });
    assert_eq!(outcomes, expected);
}

#[test]
fn a_late_result_of_an_earlier_agent_settles_its_own_prompt_alone() {
    let mut queue = started_queue();
    let mut controller = started_controller();
    let first_id = controller.send_prompt("a", Instant::now()).unwrap();
    queue.mark_pending(first_id, to_ids(&["a"]));
    controller.shutdown().unwrap();
    controller.spawn(&agent_spec(), Instant::now()).unwrap();
    let second_id = controller.send_prompt("b", Instant::now()).unwrap();
    queue.mark_pending(second_id, to_ids(&["b"]));
    controller.transport_mut().settle_next(SendOutcome::Written);

    let outcomes = deliver(&mut queue, &mut controller, &[], DeliveryMode::Hold);

    assert_ne!(first_id, second_id);
    let expected = [
        PromptOutcome::Returned {
            item_ids: to_ids(&["a"]),
        },
        PromptOutcome::Sent {
            item_ids: to_ids(&["b"]),
        },
    ];
    assert_eq!(outcomes, expected);
}

#[test]
fn a_transport_whose_ids_start_over_settles_only_its_own_prompts() {
    let mut queue = started_queue();
    let mut first_controller = started_controller();
    deliver(
        &mut queue,
        &mut first_controller,
        &["a"],
        DeliveryMode::Eager,
    );
    drop(first_controller);

    assert_eq!(queue.abandon_pending(), ["a"]);
    assert_eq!(queue.abandon_pending(), Vec::<String>::new());

    let mut second_controller = started_controller();
    let open_items = ["a", "b"];
    deliver(
        &mut queue,
        &mut second_controller,
        &open_items,
        DeliveryMode::Eager,
    );
    let transport = second_controller.transport_mut();
    assert_eq!(transport.sent.len(), 1, "the uncertain item stays out");
    assert_eq!(transport.sent[0].0, SendId::new(1), "the ids start over");
    transport.settle_next(SendOutcome::Written);
    let outcomes = deliver(
        &mut queue,
        &mut second_controller,
        &open_items,
        DeliveryMode::Eager,
    );
    let item_ids = to_ids(&["b"]);
    assert_eq!(outcomes, [PromptOutcome::Sent { item_ids }]);
}
```

In `crates/avandar-tui-agent/src/lib.rs`, replace:

```rust
mod pane;
```

with:

```rust
mod pane;
mod queue;
```

In `crates/avandar-tui-agent/tests/pane/main.rs`, replace:

```rust

mod input;
```

with:

```rust

mod delivery;
mod input;
```

Create `crates/avandar-tui-agent/tests/pane/delivery.rs`:

```rust
//! An app's items on their way to a real agent, through the queue.

use std::{sync::Arc, time::Instant};

use avandar_tui_agent::{
    ClaudeCodeAdapter, CodexAdapter, DeliveryMode, PromptOutcome, PromptQueue,
};

use crate::support::{
    Controller, ENDLESS_SETTLE, StubRun, TestDirectory, create_controller, start_asking, wait_for,
};

const EVERY_MODE: [DeliveryMode; 3] = [
    DeliveryMode::Eager,
    DeliveryMode::Hold,
    DeliveryMode::SendAll,
];
const ITEMS: [&str; 2] = ["one", "two"];

/// A queue in which every item is new.
fn started_queue() -> PromptQueue {
    let mut queue = PromptQueue::new();
    queue.seed_baseline([]);
    queue
}

/// Sends every open item that the queue selects, as an app's loop does.
fn send_selected(queue: &mut PromptQueue, controller: &mut Controller, now: Instant) {
    let selection = queue.select(&ITEMS, |item| item, DeliveryMode::Eager);
    for items in &selection.prompts {
        let item_ids = items.iter().map(|item| (**item).to_owned());
        let send_id = controller.send_prompt(items[0], now).unwrap();
        queue.mark_pending(send_id, item_ids);
    }
}

fn count_selected(queue: &PromptQueue, mode: DeliveryMode) -> usize {
    let selection = queue.select(&ITEMS, |item| item, mode);
    selection.prompts.len() + selection.held_ids.len()
}

fn wait_for_outcomes(queue: &mut PromptQueue, controller: &mut Controller) -> Vec<PromptOutcome> {
    let mut outcomes = Vec::new();
    wait_for("both prompts to be settled", || {
        let results = controller.take_send_results();
        outcomes.extend(
            results
                .into_iter()
                .filter_map(|result| queue.settle(result)),
        );
        (outcomes.len() == ITEMS.len()).then_some(())
    });
    outcomes
}

fn to_ids(item: &str) -> Vec<String> {
    vec![item.to_owned()]
}

#[test]
fn overlapping_items_are_selected_once_and_each_is_settled_by_its_own_result() {
    let directory = TestDirectory::new();
    let run = StubRun::new(&directory, "log", "");
    let mut controller = create_controller(Arc::new(CodexAdapter::new()));
    let now = start_asking(&mut controller, &run, &run.create_stub_request(&directory));
    let mut queue = started_queue();

    send_selected(&mut queue, &mut controller, now);
    for mode in EVERY_MODE {
        assert_eq!(count_selected(&queue, mode), 0, "{mode:?}");
    }
    let outcomes = wait_for_outcomes(&mut queue, &mut controller);

    let expected = ITEMS.map(|item| PromptOutcome::Sent {
        item_ids: to_ids(item),
    });
    assert_eq!(outcomes, expected);
    assert_eq!(
        run.wait_for_input_end("two\x1b[201~\t"),
        "\x1b[200~one\x1b[201~\t\x1b[200~two\x1b[201~\t"
    );
}

#[test]
fn the_next_agent_gets_what_never_left_and_nothing_that_may_have() {
    let directory = TestDirectory::new();
    let first_run = StubRun::new(&directory, "first", "exit-on-text");
    let second_run = StubRun::new(&directory, "second", "");
    let adapter = ClaudeCodeAdapter::new().with_submit_settle(ENDLESS_SETTLE);
    let mut controller = create_controller(Arc::new(adapter));
    let request = first_run.create_stub_request(&directory);
    let now = start_asking(&mut controller, &first_run, &request);
    let mut queue = started_queue();

    send_selected(&mut queue, &mut controller, now);
    let outcomes = wait_for_outcomes(&mut queue, &mut controller);

    let expected = [
        PromptOutcome::Uncertain {
            item_ids: to_ids("one"),
        },
        PromptOutcome::Returned {
            item_ids: to_ids("two"),
        },
    ];
    assert_eq!(outcomes, expected);
    controller.shutdown().unwrap();
    let request = second_run.create_stub_request(&directory);
    let now = start_asking(&mut controller, &second_run, &request);
    send_selected(&mut queue, &mut controller, now);
    assert_eq!(
        second_run.wait_for_input_end("\x1b[201~"),
        "\x1b[200~two\x1b[201~"
    );
}
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p avandar-tui-agent --all-features --lib queue`

Expected: FAIL. The crate does not compile: use of undeclared type `PromptQueue`,
`DeliveryMode`, `ReplyWatcher` and others.

- [ ] **Step 3: Write the queue**

An item leaves the queue for good only by its own prompt's result. A request to
send it at once is kept until then too, so a prompt that never left goes out at
once again.

In `crates/avandar-tui-agent/src/queue/mod.rs`, replace:

```rust
mod tests;
```

with:

```rust
mod tests;

use std::{
    collections::{BTreeMap, HashSet},
    fmt,
};

use crate::{SendId, SendOutcome, SendResult};

pub use reply_watcher::ReplyWatcher;

/// What to do with open items now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryMode {
    /// One prompt per item, as soon as it is open.
    Eager,
    /// Keep them, except the ones asked for.
    Hold,
    /// All of them in one prompt.
    SendAll,
}

/// What [`PromptQueue::select`] picked. Nothing is marked yet. `Debug` shows
/// counts and ids, never the items.
#[derive(Clone, PartialEq, Eq)]
#[must_use]
pub struct QueueSelection<'a, T> {
    /// The items of each prompt, in order. The app writes the words.
    pub prompts: Vec<Vec<&'a T>>,
    /// The ids still held, in the order given. Save these. An item whose
    /// prompt is on its way is in neither list.
    pub held_ids: Vec<String>,
}

impl<T> fmt::Debug for QueueSelection<'_, T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let item_counts: Vec<usize> = self.prompts.iter().map(Vec::len).collect();
        formatter
            .debug_struct("QueueSelection")
            .field("prompt_item_counts", &item_counts)
            .field("held_ids", &self.held_ids)
            .finish()
    }
}

/// What a result means for the items of its prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
#[must_use]
pub enum PromptOutcome {
    /// Written to the end. The items are never selected again.
    Sent {
        /// The prompt's items.
        item_ids: Vec<String>,
    },
    /// Nothing left. The items are back in the queue.
    Returned {
        /// The prompt's items.
        item_ids: Vec<String>,
    },
    /// Some of it left, so the agent may have it. The items are not selected
    /// again unless the app calls [`PromptQueue::put_back`]. Show them to a
    /// person.
    Uncertain {
        /// The prompt's items.
        item_ids: Vec<String>,
    },
}

/// Remembers which items were handled, held, asked for or are on their way.
///
/// It never selects an item again by itself once a byte of its prompt may have
/// left. It does not know whether the agent read it.
#[derive(Debug, Clone, Default)]
pub struct PromptQueue {
    has_baseline: bool,
    /// What was held when the app last quit, until the baseline is set.
    restored_ids: HashSet<String>,
    /// Never selected: there before the app started, sent, or perhaps sent.
    handled_ids: HashSet<String>,
    /// Asked for at once. A request stands until its item was sent.
    requested_ids: HashSet<String>,
    pending: BTreeMap<SendId, Vec<String>>,
}

impl PromptQueue {
    /// A queue with nothing held.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A queue that remembers what was held when the app last quit.
    #[must_use]
    pub fn from_held(held_ids: impl IntoIterator<Item = String>) -> Self {
        Self {
            restored_ids: held_ids.into_iter().collect(),
            ..Self::default()
        }
    }

    /// Marks everything that exists when the app starts as already handled,
    /// except what was held. Only the first call does anything.
    ///
    /// Give it every id, not only the open ones. An item that was closed at
    /// the start and is opened again is not new.
    pub fn seed_baseline(&mut self, existing_ids: impl IntoIterator<Item = String>) {
        if self.has_baseline {
            return;
        }
        self.has_baseline = true;
        let restored_ids = std::mem::take(&mut self.restored_ids);
        self.handled_ids.extend(
            existing_ids
                .into_iter()
                .filter(|id| !restored_ids.contains(id)),
        );
    }

    /// Asks for these items at once, even while the others are held. An id
    /// that is not open yet waits for its item. One that was sent, or is on
    /// its way, is ignored.
    pub fn request_now(&mut self, item_ids: impl IntoIterator<Item = String>) {
        for item_id in item_ids {
            if !self.handled_ids.contains(&item_id) && !self.is_pending(&item_id) {
                self.requested_ids.insert(item_id);
            }
        }
    }

    /// Picks from the items that are open now, except those that were sent or
    /// are on their way. Selects nothing before the baseline is set.
    pub fn select<'a, T>(
        &self,
        open_items: &'a [T],
        to_id: impl Fn(&T) -> &str,
        mode: DeliveryMode,
    ) -> QueueSelection<'a, T> {
        let mut chosen_items = Vec::new();
        let mut held_ids = Vec::new();
        for item in open_items {
            let item_id = to_id(item);
            if !self.is_selectable(item_id) {
                continue;
            }
            if mode == DeliveryMode::Hold && !self.requested_ids.contains(item_id) {
                held_ids.push(item_id.to_owned());
            } else {
                chosen_items.push(item);
            }
        }
        let prompts = match mode {
            DeliveryMode::SendAll if chosen_items.is_empty() => Vec::new(),
            DeliveryMode::SendAll => vec![chosen_items],
            DeliveryMode::Eager | DeliveryMode::Hold => {
                chosen_items.into_iter().map(|item| vec![item]).collect()
            }
        };
        QueueSelection { prompts, held_ids }
    }

    /// Records that a prompt with these items was queued as `send_id`. They
    /// are out of every selection until its result.
    pub fn mark_pending(&mut self, send_id: SendId, item_ids: impl IntoIterator<Item = String>) {
        self.pending.insert(send_id, item_ids.into_iter().collect());
    }

    /// Applies one result to the prompt it belongs to. `None`, and no change,
    /// for a sequence that is not one of this queue's prompts, such as text a
    /// person sent.
    pub fn settle(&mut self, result: SendResult) -> Option<PromptOutcome> {
        let item_ids = self.pending.remove(&result.id)?;
        Some(match result.outcome {
            SendOutcome::NotSent => PromptOutcome::Returned { item_ids },
            SendOutcome::Written => {
                self.mark_handled(&item_ids);
                PromptOutcome::Sent { item_ids }
            }
            SendOutcome::PartlySent => {
                self.mark_handled(&item_ids);
                PromptOutcome::Uncertain { item_ids }
            }
        })
    }

    /// Makes items selectable again although the agent may have them. Only
    /// for a person who asked for it.
    pub fn put_back(&mut self, item_ids: impl IntoIterator<Item = String>) {
        for item_id in item_ids {
            self.handled_ids.remove(&item_id);
        }
    }

    /// Gives up on every result that is still missing, because the transport
    /// was dropped. Its prompts count as [`PromptOutcome::Uncertain`], and
    /// these are their items. Call it before using the queue with another
    /// transport, whose ids start over.
    pub fn abandon_pending(&mut self) -> Vec<String> {
        let item_ids: Vec<String> = std::mem::take(&mut self.pending)
            .into_values()
            .flatten()
            .collect();
        self.mark_handled(&item_ids);
        item_ids
    }

    fn mark_handled(&mut self, item_ids: &[String]) {
        for item_id in item_ids {
            self.requested_ids.remove(item_id);
            self.handled_ids.insert(item_id.clone());
        }
    }

    fn is_selectable(&self, item_id: &str) -> bool {
        self.has_baseline && !self.handled_ids.contains(item_id) && !self.is_pending(item_id)
    }

    fn is_pending(&self, item_id: &str) -> bool {
        self.pending.values().flatten().any(|id| id == item_id)
    }
}
```

In `crates/avandar-tui-agent/src/queue/reply_watcher.rs`, replace:

```rust
//! Replies that arrived since the app started.
```

with:

```rust
//! Replies that arrived since the app started.

use std::collections::HashSet;

/// Notices replies that arrived since the app started, each one once.
#[derive(Debug, Clone, Default)]
pub struct ReplyWatcher {
    /// `None` until the baseline is taken.
    seen_ids: Option<HashSet<String>>,
}

impl ReplyWatcher {
    /// A watcher with no baseline yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The replies not seen before, in order. The first call only takes the
    /// baseline and returns none.
    pub fn observe<'a, T>(&mut self, replies: &'a [T], to_id: impl Fn(&T) -> &str) -> Vec<&'a T> {
        let Some(seen_ids) = &mut self.seen_ids else {
            self.seen_ids = Some(
                replies
                    .iter()
                    .map(|reply| to_id(reply).to_owned())
                    .collect(),
            );
            return Vec::new();
        };
        replies
            .iter()
            .filter(|reply| seen_ids.insert(to_id(reply).to_owned()))
            .collect()
    }
}
```

In `crates/avandar-tui-agent/src/lib.rs`, replace:

```rust
pub use pane::{PaneLaunch, PaneTransport};
```

with:

```rust
pub use pane::{PaneLaunch, PaneTransport};
pub use queue::{DeliveryMode, PromptOutcome, PromptQueue, QueueSelection, ReplyWatcher};
```

- [ ] **Step 4: Run the tests**

Run: `cargo test -p avandar-tui-agent --all-features --lib queue`

Expected: PASS, 18 tests.

Run: `cargo test -p avandar-tui-agent --all-features`

Expected: PASS. 173 tests in the crate, 13 in `pane`, and the others as before.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-agent
git commit -m "feat(agent): turn an app's items into prompts, each settled by its own result"
```

### Task 7: The lab

The tests so far read the pane itself. These five scenarios go through the outer
terminal as well, where A3 can only be seen. The lab types what `input_script`
printed, so it knows nothing of agents.

**Files:**

- Create: `rig/xterm/src/labs/pane_lab/agent_programs.mjs`,
  `rig/xterm/src/labs/pane_lab/agents.mjs`,
  `crates/avandar-tui-agent/examples/input_script.rs`,
  `rig/iterm2/driver/labs/pane_agents/{__init__,programs,scenarios}.py`,
  `rig/iterm2/tests/test_pane_agents_unit.py`
- Change: `rig/xterm/src/labs/pane_lab.mjs`,
  `rig/iterm2/driver/labs/pane_lab.py`,
  `crates/avandar-tui-pty/examples/pane_lab/{app,args}.rs`, `docs/terminals.md`

- [ ] **Step 1: Write the scenarios for xterm.js and tmux**

`agents.mjs` compares the whole input with what the agent spec says, and the
waits on the lab's own clock. It never asks in how many reads the bytes came.

Create `rig/xterm/src/labs/pane_lab/agent_programs.mjs`:

```js
/** The agent crate's two programs: a stub agent, and what an adapter writes for an intent. */

import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const MANIFEST_PATH = fileURLToPath(new URL('../../../../../Cargo.toml', import.meta.url));
const MAX_BUILD_OUTPUT_BYTES = 64 * 1024 * 1024;

/** Builds both and returns `{ stubAgent, inputScript }`, their paths. */
export function buildAgentPrograms() {
  const build = spawnSync(
    'cargo',
    [
      'build', '--quiet', '--message-format=json', '--manifest-path', MANIFEST_PATH, '-p', 'avandar-tui-agent',
      '--example', 'stub_agent', '--example', 'input_script',
    ],
    { encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'], maxBuffer: MAX_BUILD_OUTPUT_BYTES },
  );
  assert.equal(build.status, 0, 'cargo could not build the programs of the agent crate');
  const messages = build.stdout.split('\n').filter(Boolean).map((line) => JSON.parse(line));
  const findExecutable = (name) =>
    messages.find((message) => message.executable && message.target.name === name).executable;
  return { stubAgent: findExecutable('stub_agent'), inputScript: findExecutable('input_script') };
}

/** Returns the writes that `inputArgs` become, as `[{ settle_ms, hex }]`. */
export function readInputScript({ inputScript }, inputArgs) {
  const script = spawnSync(inputScript, inputArgs, { encoding: 'utf8' });
  assert.equal(script.status, 0, script.stderr);
  return script.stdout.trim().split('\n').map((line) => JSON.parse(line));
}

/** Runs `run(path)` with a file of `writes` that the laboratory's `--writes` takes. */
export async function withWritesFile(writes, run) {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'tuikit-agent-'));
  const writesPath = path.join(directory, 'writes.jsonl');
  fs.writeFileSync(writesPath, writes.map((write) => `${JSON.stringify(write)}\n`).join(''));
  try {
    return await run(writesPath);
  } finally {
    fs.rmSync(directory, { recursive: true, force: true });
  }
}
```

Create `rig/xterm/src/labs/pane_lab/agents.mjs`:

```js
/**
 * A1 to A5: what a coding agent gets for a prompt, a command and a new session.
 * The agent crate decides the writes, the pane makes them, and a stub agent
 * says what arrived.
 */

import assert from 'node:assert/strict';

import { buildAgentPrograms, readInputScript, withWritesFile } from './agent_programs.mjs';
import { IS_WINDOWS, withPaneLab } from './session.mjs';

const MIN_SETTLE_MS = 400;
// Long enough for a slow machine to deliver two keys.
const TYPING_SETTLE_MS = 5000;
const PROMPT = 'Fix the first one.\nThen 漢字 and 👩‍👩‍👧.';
const PASTE_END = '\x1b[201~';
const SUBMIT_KEYS = Object.freeze({
  claude: '\r', codex: '\t', opencode: '\r', pi: IS_WINDOWS ? '\x11' : '\x1b[13;3u',
});

function toPaste(text) {
  return `\x1b[200~${text.replaceAll('\n', '\r')}${PASTE_END}`;
}

/** Joins the bytes of everything that has them, in whatever pieces. */
function joinText(records) {
  return Buffer.from(records.map((record) => record.hex ?? '').join(''), 'hex').toString('utf8');
}

/** Waits until everything the stub got ends with `ending`, and returns all of it. */
function waitForInputEnd(lab, ending) {
  return lab.waitForChild((records) => {
    const input = joinText(records);
    return input.endsWith(ending) ? input : null;
  }, `input that ends with ${JSON.stringify(ending)}`);
}

/** Starts the stub in the laboratory, with `writes` for its command `w`, and gives that command. */
function withQueuedWrites(runtime, { label, programs, writes, stubArgs = [] }, run) {
  return withWritesFile(writes, (writesPath) => {
    const labArgs = ['--writes', writesPath, '--child', programs.stubAgent, ...stubArgs];
    return withPaneLab(runtime, { label, labArgs }, async (lab) => {
      await lab.waitForChildReady();
      await lab.command('w');
      return { ...(await run(lab)), shutdown: await lab.quit() };
    });
  });
}

/** Checks, by the laboratory's own clock, that every write went out and none before its time. */
async function checkWrites(lab, writes) {
  const { logged, result } = await lab.waitForLab((records) => {
    const found = records.filter((record) => record.kind === 'write' && record.id !== null);
    const last = records.find((record) => record.kind === 'result');
    return last !== undefined && found.length >= writes.length ? { logged: found, result: last } : null;
  }, 'every write of the sequence, and its result');
  assert.equal(result.outcome, 'Written');
  assert.deepEqual(logged.map((record) => record.byte_count), writes.map((write) => write.hex.length / 2));
  const waitsMs = logged.slice(1).map((record, index) => record.at_ms - logged[index].at_ms);
  waitsMs.forEach((waitedMs, index) => {
    // Both times are cut to whole milliseconds.
    const settleMs = writes[index + 1].settle_ms;
    assert.ok(waitedMs >= settleMs - 1, `a write went out after ${waitedMs} of ${settleMs} ms`);
  });
  return { waitsMs, submittedAtMs: logged.at(-1).at_ms };
}

/** Sends one sequence, and checks what the agent crate decided and what the stub got. */
function checkSequence(runtime, programs, { label, inputArgs, expectedParts, stubArgs }) {
  const writes = readInputScript(programs, inputArgs);
  assert.deepEqual(writes.map((write) => joinText([write])), expectedParts);
  assert.ok(writes.at(-1).settle_ms >= MIN_SETTLE_MS, 'the key has to come later than the text');
  return withQueuedWrites(runtime, { label, programs, writes, stubArgs }, async (lab) => {
    const input = await waitForInputEnd(lab, expectedParts.at(-1));
    assert.equal(input, expectedParts.join(''));
    return checkWrites(lab, writes);
  });
}

/** Sends a prompt to every agent, one after another. */
async function checkPrompts(runtime, scenarioName, { inputOptions, stubArgs, promptPart }) {
  const programs = buildAgentPrograms();
  const agents = {};
  for (const [agent, submitKey] of Object.entries(SUBMIT_KEYS)) {
    agents[agent] = await checkSequence(runtime, programs, {
      label: `${scenarioName}-${agent}`,
      inputArgs: [...inputOptions, agent, 'send-prompt', PROMPT],
      expectedParts: [promptPart, submitKey],
      stubArgs,
    });
  }
  return { scenario: scenarioName, agents };
}

/** A1: a prompt of two lines is one paste, and then that agent's key. */
export function runPrompts(runtime) {
  return checkPrompts(runtime, 'a1', { inputOptions: [], stubArgs: [], promptPart: toPaste(PROMPT) });
}

/** A2: a command is its name as plain keys, its text as a paste, and the key. */
export function runCommandWithText(runtime) {
  const text = 'the last change';
  return checkSequence(runtime, buildAgentPrograms(), {
    label: 'a2',
    inputArgs: ['claude', 'run-command', '/review', text],
    expectedParts: ['/review ', toPaste(text), SUBMIT_KEYS.claude],
  });
}

function isTypedKey(record) {
  return record.kind === 'event' && record.event.kind === 'key'
    && record.event.key_kind === 'Press' && ["Char('x')", "Char('y')"].includes(record.event.code);
}

/** A3: what a person types while the key that submits still waits arrives behind it. */
export function runTypingDuringWait(runtime) {
  const programs = buildAgentPrograms();
  const [paste, key] = readInputScript(programs, ['codex', 'send-prompt', PROMPT]);
  const writes = [paste, { ...key, settle_ms: TYPING_SETTLE_MS }];
  return withQueuedWrites(runtime, { label: 'a3', programs, writes }, async (lab) => {
    await lab.waitForChild((records) => joinText(records).includes(PASTE_END) || null, 'the paste');
    await lab.press('x');
    await lab.press('y');
    assert.equal(await waitForInputEnd(lab, 'xy'), `${toPaste(PROMPT)}${SUBMIT_KEYS.codex}xy`);
    const evidence = await checkWrites(lab, writes);
    const typedKeys = lab.records().filter(isTypedKey);
    assert.equal(typedKeys.length, 2);
    const isDuringWait = typedKeys.every((typed) => typed.at_ms < evidence.submittedAtMs);
    assert.ok(isDuringWait, 'the keys came too late to show anything');
    return evidence;
  });
}

/** A4: a new session in OpenCode is a command, and Enter as a later write. */
export function runNewSession(runtime) {
  return checkSequence(runtime, buildAgentPrograms(), {
    label: 'a4', inputArgs: ['opencode', 'start-new-session'], expectedParts: ['/new', '\r'],
  });
}

/** A5: an agent that never asked for bracketed paste gets both lines typed, and then the key. */
export function runTypedPrompts(runtime) {
  return checkPrompts(runtime, 'a5', {
    inputOptions: ['--typed'], stubArgs: ['--mode', 'no-paste'], promptPart: PROMPT,
  });
}
```

In `rig/xterm/src/labs/pane_lab.mjs`, replace:

```js

import { runCopies, runCursor, runMarks, runScrolling } from './pane_lab/drawing.mjs';
```

with:

```js

import {
  runCommandWithText, runNewSession, runPrompts, runTypedPrompts, runTypingDuringWait,
} from './pane_lab/agents.mjs';
import { runCopies, runCursor, runMarks, runScrolling } from './pane_lab/drawing.mjs';
```

In `rig/xterm/src/labs/pane_lab.mjs`, replace:

```js
    p19: createScenario('A scrolled view stays while output goes on', runScrolling, { tmux: EVERY_TMUX }),
```

with:

```js
    p19: createScenario('A scrolled view stays while output goes on', runScrolling, { tmux: EVERY_TMUX }),
    a1: createScenario('A prompt for each agent: one paste, then its key', runPrompts, { tmux: EVERY_TMUX }),
    a2: createScenario('A command with text: typed name, paste, key', runCommandWithText, { tmux: EVERY_TMUX }),
    a3: createScenario('Keys typed before the submit arrive behind it', runTypingDuringWait, { tmux: EVERY_TMUX }),
    a4: createScenario('A new session of OpenCode: command, then Enter', runNewSession, { tmux: EVERY_TMUX }),
    a5: createScenario('A prompt for an agent that never asks for pastes', runTypedPrompts, { tmux: EVERY_TMUX }),
```

- [ ] **Step 2: Run one and see it fail**

Run: `./rig/xterm/run.sh pane_lab a1`

Expected: FAIL: "no example target named `input_script`", then "cargo could not
build the programs of the agent crate".

- [ ] **Step 3: Write the program, and let the lab tell its child where to log**

The lab gives a child of its own `--log`. A child from `--child` takes the
arguments of whoever wrote the scenario, and the harness keeps `--log` for the
program it starts. So the path goes to the child in a variable.

Create `crates/avandar-tui-agent/examples/input_script.rs`:

```rust
//! Prints what an adapter writes for an intent, as a file of writes for the
//! pty crate's lab.
//!
//! ```sh
//! cargo run -p avandar-tui-agent --example input_script -- codex send-prompt "Fix the first one."
//! ```
//!
//! `input_script [--typed] <agent> <intent> [text]...`, where the intent is
//! `type-text`, `submit`, `send-prompt`, `run-command <name>` or
//! `start-new-session`. `--typed` is the form for an agent that never asked
//! for bracketed paste. One JSON object per line:
//! `{"hex":"0d","settle_ms":400}`.

use std::{env, fmt::Write as _, process::ExitCode};

use avandar_tui_agent::{AgentIntent, InputSequence, InputWrite, PasteMode, reference_adapters};
use serde_json::{Value, json};

fn main() -> ExitCode {
    let mut arguments: Vec<String> = env::args().skip(1).collect();
    let is_typed = arguments.first().is_some_and(|first| first == "--typed");
    if is_typed {
        arguments.remove(0);
    }
    let paste_mode = if is_typed {
        PasteMode::Typed
    } else {
        PasteMode::Bracketed
    };
    match create_input(&arguments, paste_mode) {
        Ok(input) => {
            for write in input.writes() {
                println!("{}", to_script_line(write));
            }
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn create_input(arguments: &[String], paste_mode: PasteMode) -> Result<InputSequence, String> {
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let [agent_key, intent_words @ ..] = words.as_slice() else {
        return Err("name an agent and an intent".to_owned());
    };
    let intent = match intent_words {
        ["type-text", text] => AgentIntent::TypeText(text),
        ["submit"] => AgentIntent::Submit,
        ["send-prompt", text] => AgentIntent::SendPrompt(text),
        ["run-command", name] => AgentIntent::RunCommand { name, text: "" },
        ["run-command", name, text] => AgentIntent::RunCommand { name, text },
        ["start-new-session"] => AgentIntent::StartNewSession,
        _ => return Err("this is not an intent with its text".to_owned()),
    };
    let adapters = reference_adapters();
    let adapter = adapters
        .iter()
        .find(|adapter| adapter.key() == *agent_key)
        .ok_or_else(|| format!("no agent has the key \"{agent_key}\""))?;
    adapter
        .input_for(intent, paste_mode)
        .map_err(|error| error.to_string())
}

fn to_script_line(write: &InputWrite) -> Value {
    let mut hex = String::new();
    for byte in &write.bytes {
        // Writing to a `String` cannot fail.
        let _ = write!(hex, "{byte:02x}");
    }
    let settle_ms = u64::try_from(write.settle.as_millis()).unwrap_or(u64::MAX);
    json!({"settle_ms": settle_ms, "hex": hex})
}
```

In `crates/avandar-tui-pty/examples/pane_lab/app.rs`, replace:

```rust
        if self.args.should_inherit {
            command.with_environment(PaneEnvironment::inherited())
        } else {
            command
        }
```

with:

```rust
        let environment = if self.args.should_inherit {
            PaneEnvironment::inherited()
        } else {
            PaneEnvironment::default()
        };
        command.with_environment(environment.with_variable("PANE_LAB_CHILD_LOG", child_log))
```

In `crates/avandar-tui-pty/examples/pane_lab/args.rs`, replace:

```rust
                      program belongs to it.
```

with:

```rust
                      program belongs to it. The variable PANE_LAB_CHILD_LOG
                      holds the path <path>.child-1, where it may log.
```

- [ ] **Step 4: Run all five, alone and through tmux**

Run:

```sh
for scenario in a1 a2 a3 a4 a5; do
  ./rig/xterm/run.sh pane_lab "$scenario" || break
  ./rig/xterm/run-tmux.sh stock pane_lab "$scenario" || break
  ./rig/xterm/run-tmux.sh full pane_lab "$scenario" || break
done
ps -A | grep -E '[s]tub_agent|[p]ane_lab'
```

Expected: fifteen reports of one line, each with its `scenario`, and nothing from
`ps`. A run that fails prints no report.

Run the same in the Linux container, one configuration after another:

```sh
just linux node rig/xterm/src/run_labs.mjs --log-dir target/labs-linux
just linux node rig/xterm/src/run_labs.mjs --tmux stock --log-dir target/labs-linux-stock
just linux node rig/xterm/src/run_labs.mjs --tmux full --log-dir target/labs-linux-full
```

Expected: every lab passes. `pane_lab` has `a1` to `a5` in its report.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-agent crates/avandar-tui-pty/examples/pane_lab rig/xterm
git commit -m "test(agent): type prompts into a stub agent through xterm.js and tmux"
```

- [ ] **Step 6: Write the driver's test for iTerm2**

Create `rig/iterm2/tests/test_pane_agents_unit.py`:

```python
"""The agents' scenarios, against a laboratory that makes its writes at once."""

from __future__ import annotations

from collections.abc import Callable, Iterator, Sequence
from contextlib import contextmanager
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from driver.cli_args import DriverRuntimeError  # noqa: E402
from driver.labs.pane_agents import scenarios  # noqa: E402
from driver.labs.pane_agents.programs import AgentPrograms, InputWrite  # noqa: E402
from driver.tart_vm import GUEST_SHARED_ROOT  # noqa: E402

Record = dict[str, object]


def _decide(_programs: AgentPrograms, arguments: Sequence[str]) -> list[InputWrite]:
    """What the agent crate decides for the arguments the scenarios use."""
    is_typed = arguments[0] == "--typed"
    agent, intent, *texts = arguments[1:] if is_typed else arguments
    key = InputWrite(400, scenarios.SUBMIT_KEYS[agent])
    if intent == "start-new-session":
        return [InputWrite(0, b"/new"), key]
    if intent == "run-command":
        return [InputWrite(0, texts[0].encode() + b" "), InputWrite(400, scenarios.to_paste(texts[1])), key]
    return [InputWrite(0, texts[0].encode() if is_typed else scenarios.to_paste(texts[0])), key]


class _ScriptedLab:
    """Makes the writes of its file with a clock of its own, and hands them to a stub."""

    def __init__(self, writes: Sequence[Record], alter: Callable[[bytes], bytes]) -> None:
        self._writes = writes
        self._alter = alter
        self._records: list[Record] = []
        self._inputs: list[Record] = []

    def lab_records(self) -> list[Record]:
        return self._records

    def child_records(self) -> list[Record]:
        return self._inputs

    def wait_for(self, condition: Callable[[], object], description: str) -> object:
        outcome = condition()
        if not outcome:
            raise DriverRuntimeError(f"Never saw {description}.", "This is a test.")
        return outcome

    def send_key(self, tokens: Sequence[str]) -> None:
        if tuple(tokens) == scenarios.QUEUE_WRITES:
            now_ms = 0
            for write in self._writes:
                now_ms += int(str(write["settle_ms"]))
                data = bytes.fromhex(str(write["hex"]))
                self._records.append({"kind": "write", "id": "1", "at_ms": now_ms, "byte_count": len(data)})
                self._inputs.append({"kind": "read", "hex": self._alter(data).hex()})
            self._records.append({"kind": "result", "outcome": "Written"})
        else:
            for character in tokens[1::2]:
                self._records.append({"kind": "event", "at_ms": 1, "event": {"code": f"Char('{character}')"}})
                self._inputs.append({"kind": "read", "hex": character.encode().hex()})

    def quit(self) -> Record:
        return {"exitCode": 0}


class AgentScenarioTests(unittest.TestCase):
    def setUp(self) -> None:
        temporary_directory = tempfile.TemporaryDirectory()
        self.addCleanup(temporary_directory.cleanup)
        self.shared_dir = Path(temporary_directory.name)
        self.context = mock.Mock()
        self.context.vm.shared_dir = self.shared_dir
        self.stub_arguments: list[Sequence[str]] = []
        for name, replacement in (("build_agent_programs", mock.Mock()), ("read_input_script", _decide)):
            patch = mock.patch.object(scenarios, name, replacement)
            patch.start()
            self.addCleanup(patch.stop)

    def _run(self, name: str, alter: Callable[[bytes], bytes] = bytes) -> Record:
        @contextmanager
        def _open(_context: object, _label: str, arguments: Sequence[str]) -> Iterator[_ScriptedLab]:
            option, writes_path, *rest = arguments
            self.assertEqual((option, rest[:2]), ("--writes", ["--child", "/tmp/stub_agent"]))
            self.stub_arguments.append(rest[2:])
            text = Path(writes_path.replace(GUEST_SHARED_ROOT, str(self.shared_dir))).read_text("utf-8")
            yield _ScriptedLab([json.loads(line) for line in text.splitlines()], alter)

        return scenarios.create_agent_scenarios(_open)[name](self.context)

    def test_every_scenario_passes_when_the_stub_gets_what_was_written(self) -> None:
        for name in ("a1", "a2", "a3", "a4", "a5"):
            with self.subTest(name):
                self.assertEqual(self._run(name)["scenario"], name)
        self.assertEqual(self.stub_arguments[-1], ["--mode", "no-paste"])

    def test_a_line_break_that_submits_half_a_prompt_fails(self) -> None:
        def _submit_early(data: bytes) -> bytes:
            return data.replace(b"\rThen", b"\x1b[201~\r\x1b[200~Then")

        with self.assertRaises(DriverRuntimeError):
            self._run("a1", _submit_early)


class CheckWritesTests(unittest.TestCase):
    WRITES = (InputWrite(0, b"text"), InputWrite(400, b"\r"))

    @staticmethod
    def _log(key_at_ms: int, outcome: str = "Written") -> list[Record]:
        return [
            {"kind": "write", "id": "1", "at_ms": 100, "byte_count": 4},
            {"kind": "write", "id": "1", "at_ms": key_at_ms, "byte_count": 1},
            {"kind": "result", "outcome": outcome},
        ]

    def test_waits_for_the_result_and_for_every_write(self) -> None:
        log = self._log(500)
        self.assertIsNone(scenarios.check_writes(log[:2], self.WRITES))
        self.assertIsNone(scenarios.check_writes([log[0], log[2]], self.WRITES))
        self.assertEqual(scenarios.check_writes(log, self.WRITES), log[:2])

    def test_a_key_before_its_time_and_a_sequence_cut_short_fail(self) -> None:
        for log in (self._log(498), self._log(500, "PartlySent")):
            with self.assertRaises(DriverRuntimeError):
                scenarios.check_writes(log, self.WRITES)


if __name__ == "__main__":
    unittest.main()
```

Run: `python3 -B -m unittest discover -s rig/iterm2/tests -p "test_*.py"`

Expected: FAIL with one error: "No module named 'driver.labs.pane_agents'".

- [ ] **Step 7: Write the scenarios for iTerm2**

`pane_lab.py` hands its own function that opens the lab to
`create_agent_scenarios`, because two modules that import each other do not load.

Create `rig/iterm2/driver/labs/pane_agents/__init__.py`:

```python
"""What a coding agent gets in a pane inside iTerm2, with a stub agent in its place."""
```

Create `rig/iterm2/driver/labs/pane_agents/programs.py`:

```python
"""The agent crate's two programs: a stub agent, and what an adapter writes for an intent."""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass
import json
import os
from pathlib import Path
import subprocess

from driver.cli_args import DriverRuntimeError
from driver.tart_vm import GUEST_SHARED_ROOT, TartVmSession
from driver.tart_vm.host_tools import resolve_host_binary

REPOSITORY_ROOT = Path(__file__).resolve().parents[5]
GUEST_STUB_PATH = "/tmp/stub_agent"


@dataclass(frozen=True)
class InputWrite:
    """One write of a sequence, and the least time between it and the one before."""

    settle_ms: int
    data: bytes


@dataclass(frozen=True)
class AgentPrograms:
    """Where the two programs are on the host."""

    stub_agent: Path
    input_script: Path


def build_agent_programs() -> AgentPrograms:
    """Builds both on the host, whose programs the guest can run."""
    completed = subprocess.run(
        [
            resolve_host_binary("cargo", os.environ), "build", "--quiet", "--message-format=json",
            "--manifest-path", str(REPOSITORY_ROOT / "Cargo.toml"), "-p", "avandar-tui-agent",
            "--example", "stub_agent", "--example", "input_script",
        ],
        stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, text=True, check=False,
    )
    if completed.returncode != 0:
        raise DriverRuntimeError("Cargo could not build the stub agent.", "Fix the errors above, then retry.")
    messages = [json.loads(line) for line in completed.stdout.splitlines()]
    paths = {
        message["target"]["name"]: Path(message["executable"])
        for message in messages
        if message.get("executable")
    }
    return AgentPrograms(paths["stub_agent"], paths["input_script"])


def read_input_script(programs: AgentPrograms, arguments: Sequence[str]) -> list[InputWrite]:
    """Returns the writes an adapter decides for `arguments`."""
    completed = subprocess.run(
        [str(programs.input_script), *arguments], capture_output=True, text=True, encoding="utf-8", check=False,
    )
    if completed.returncode != 0:
        raise DriverRuntimeError(f"No input for {arguments}: {completed.stderr}", "Correct the scenario.")
    records = [json.loads(line) for line in completed.stdout.splitlines()]
    return [InputWrite(record["settle_ms"], bytes.fromhex(record["hex"])) for record in records]


def stage_stub_agent(vm: TartVmSession, programs: AgentPrograms) -> str:
    """Copies the stub into the guest and returns its path there."""
    vm.stage_host_file(programs.stub_agent, "stub_agent", is_executable=True)
    vm.exec_guest(f'cp "{GUEST_SHARED_ROOT}/stub_agent" {GUEST_STUB_PATH} && chmod +x {GUEST_STUB_PATH}')
    return GUEST_STUB_PATH


def stage_writes(vm: TartVmSession, label: str, writes: Sequence[InputWrite]) -> str:
    """Writes the file for the laboratory's `--writes` and returns its path in the guest."""
    lines = [json.dumps({"settle_ms": write.settle_ms, "hex": write.data.hex()}) for write in writes]
    (vm.shared_dir / f"{label}.writes.jsonl").write_text("\n".join(lines) + "\n", encoding="utf-8")
    return f"{GUEST_SHARED_ROOT}/{label}.writes.jsonl"
```

Create `rig/iterm2/driver/labs/pane_agents/scenarios.py`:

```python
"""A1 to A5: a prompt, a command and a new session, as each agent gets them."""

from __future__ import annotations

from collections.abc import Callable, Sequence
from contextlib import AbstractContextManager
import dataclasses
from functools import wraps
from typing import Protocol

from driver.cli_args import DriverRuntimeError
from driver.labs.pane_agents.programs import (
    AgentPrograms,
    InputWrite,
    build_agent_programs,
    read_input_script,
    stage_stub_agent,
    stage_writes,
)
from driver.scenarios.runtime_context import ScenarioRuntimeContext
from driver.vnc_input import build_chord_tokens

Record = dict[str, object]

MIN_SETTLE_MS = 400
# Long enough for two keys over VNC.
TYPING_SETTLE_MS = 15_000
PROMPT = "Fix the first one.\nThen 漢字 and 👩‍👩‍👧."
COMMAND_TEXT = "the last change"
PASTE_START, PASTE_END = b"\x1b[200~", b"\x1b[201~"
SUBMIT_KEYS = {"claude": b"\r", "codex": b"\t", "opencode": b"\r", "pi": b"\x1b[13;3u"}
QUEUE_WRITES = (*build_chord_tokens("]", ("ctrl",)), "key", "w")


class PaneLab(Protocol):
    """What these scenarios use of a running laboratory."""

    def lab_records(self) -> list[Record]:
        """Every record of the laboratory."""

    def child_records(self) -> list[Record]:
        """Every record of the stub agent."""

    def wait_for(self, condition: Callable[[], object], description: str) -> object:
        """Waits until `condition` returns something."""

    def send_key(self, tokens: Sequence[str]) -> None:
        """Presses keys."""

    def quit(self) -> dict[str, object]:
        """Ends the laboratory."""


OpenLab = Callable[[ScenarioRuntimeContext, str, Sequence[str]], AbstractContextManager[PaneLab]]


def require(is_met: bool, message: str) -> None:
    """Raises a driver error with `message` when a requirement is not met."""
    if not is_met:
        raise DriverRuntimeError(message, "Read the logs that RIG_ITERM2_LOG_DIR keeps.")


def to_paste(text: str) -> bytes:
    """Returns the one paste that holds `text`."""
    return PASTE_START + text.replace("\n", "\r").encode() + PASTE_END


def join_input(records: Sequence[Record]) -> bytes:
    """Joins the bytes of everything that reached the stub, in whatever pieces."""
    return bytes.fromhex("".join(str(record.get("hex", "")) for record in records))


def _wait_for_input_end(lab: PaneLab, ending: bytes) -> bytes:
    lab.wait_for(lambda: join_input(lab.child_records()).endswith(ending), f"input that ends with {ending!r}")
    return join_input(lab.child_records())


def check_writes(records: Sequence[Record], writes: Sequence[InputWrite]) -> list[Record] | None:
    """Returns the logged writes once all of them and their result are there.

    Fails when one went out before its time, by the laboratory's own clock.
    """
    logged = [record for record in records if record.get("kind") == "write" and record.get("id") is not None]
    result = next((record for record in records if record.get("kind") == "result"), None)
    if result is None or len(logged) < len(writes):
        return None
    require(result["outcome"] == "Written", f"The sequence ended with {result}.")
    require([record["byte_count"] for record in logged] == [len(write.data) for write in writes], f"{logged}")
    times_ms = [int(str(record["at_ms"])) for record in logged]
    for write, earlier_ms, at_ms in zip(writes[1:], times_ms, times_ms[1:]):
        # Both times are cut to whole milliseconds.
        require(at_ms - earlier_ms >= write.settle_ms - 1, f"A write went out after {at_ms - earlier_ms} ms.")
    return logged


def _open_with_writes(
    context: ScenarioRuntimeContext, open_lab: OpenLab, label: str, programs: AgentPrograms,
    writes: Sequence[InputWrite], stub_arguments: Sequence[str] = (),
) -> AbstractContextManager[PaneLab]:
    guest_stub = stage_stub_agent(context.vm, programs)
    guest_writes = stage_writes(context.vm, label, writes)
    return open_lab(context, label, ["--writes", guest_writes, "--child", guest_stub, *stub_arguments])


def _check_sequence(
    context: ScenarioRuntimeContext, open_lab: OpenLab, label: str, input_arguments: Sequence[str],
    expected_parts: Sequence[bytes], stub_arguments: Sequence[str] = (),
) -> dict[str, object]:
    programs = build_agent_programs()
    writes = read_input_script(programs, input_arguments)
    require([write.data for write in writes] == list(expected_parts), f"The agent crate decided {writes}.")
    require(writes[-1].settle_ms >= MIN_SETTLE_MS, "The key has to come later than the text.")
    with _open_with_writes(context, open_lab, label, programs, writes, stub_arguments) as lab:
        lab.send_key(QUEUE_WRITES)
        arrived = _wait_for_input_end(lab, expected_parts[-1])
        require(arrived == b"".join(expected_parts), f"The stub got {arrived!r}.")
        logged = lab.wait_for(lambda: check_writes(lab.lab_records(), writes), "every write and the result")
        return {"scenario": label, "writes": logged, **lab.quit()}


def run_prompts(context: ScenarioRuntimeContext, open_lab: OpenLab) -> dict[str, object]:
    """A1: a prompt of two lines is one paste, and then that agent's key"""
    return {"scenario": "a1", **{
        agent: _check_sequence(
            context, open_lab, f"a1_{agent}", [agent, "send-prompt", PROMPT], [to_paste(PROMPT), submit_key],
        )
        for agent, submit_key in SUBMIT_KEYS.items()
    }}


def run_command_with_text(context: ScenarioRuntimeContext, open_lab: OpenLab) -> dict[str, object]:
    """A2: a command is its name as plain keys, its text as a paste, and the key"""
    return _check_sequence(
        context, open_lab, "a2", ["claude", "run-command", "/review", COMMAND_TEXT],
        [b"/review ", to_paste(COMMAND_TEXT), SUBMIT_KEYS["claude"]],
    )


def run_typing_during_wait(context: ScenarioRuntimeContext, open_lab: OpenLab) -> dict[str, object]:
    """A3: what a person types while the key that submits still waits arrives behind it"""
    programs = build_agent_programs()
    paste, key = read_input_script(programs, ["codex", "send-prompt", PROMPT])
    writes = [paste, dataclasses.replace(key, settle_ms=TYPING_SETTLE_MS)]
    with _open_with_writes(context, open_lab, "a3", programs, writes) as lab:
        lab.send_key(QUEUE_WRITES)
        lab.wait_for(lambda: PASTE_END in join_input(lab.child_records()), "the paste")
        lab.send_key(("key", "x", "key", "y"))
        arrived = _wait_for_input_end(lab, b"xy")
        require(arrived == to_paste(PROMPT) + SUBMIT_KEYS["codex"] + b"xy", f"The stub got {arrived!r}.")
        logged = lab.wait_for(lambda: check_writes(lab.lab_records(), writes), "every write and the result")
        typed = [record for record in lab.lab_records() if _is_typed_key(record)]
        is_during_wait = len(typed) == 2 and all(record["at_ms"] < logged[-1]["at_ms"] for record in typed)
        require(is_during_wait, f"The keys came too late to show anything: {typed}.")
        return {"scenario": "a3", "writes": logged, **lab.quit()}


def _is_typed_key(record: Record) -> bool:
    event = record.get("event")
    return isinstance(event, dict) and event.get("code") in ("Char('x')", "Char('y')")


def run_new_session(context: ScenarioRuntimeContext, open_lab: OpenLab) -> dict[str, object]:
    """A4: a new session in OpenCode is a command, and Enter as a later write"""
    return _check_sequence(context, open_lab, "a4", ["opencode", "start-new-session"], [b"/new", b"\r"])


def run_typed_prompts(context: ScenarioRuntimeContext, open_lab: OpenLab) -> dict[str, object]:
    """A5: an agent that never asked for bracketed paste gets both lines typed, and then the key"""
    return {"scenario": "a5", **{
        agent: _check_sequence(
            context, open_lab, f"a5_{agent}", ["--typed", agent, "send-prompt", PROMPT],
            [PROMPT.encode(), submit_key], ("--mode", "no-paste"),
        )
        for agent, submit_key in SUBMIT_KEYS.items()
    }}


def create_agent_scenarios(open_lab: OpenLab) -> dict[str, Callable[..., dict[str, object]]]:
    """Returns the scenarios by name, each opening the laboratory with `open_lab`."""

    def _bind(run: Callable[..., dict[str, object]]) -> Callable[..., dict[str, object]]:
        @wraps(run)
        def _run_bound(context: ScenarioRuntimeContext) -> dict[str, object]:
            return run(context, open_lab)

        return _run_bound

    return {
        "a1": _bind(run_prompts),
        "a2": _bind(run_command_with_text),
        "a3": _bind(run_typing_during_wait),
        "a4": _bind(run_new_session),
        "a5": _bind(run_typed_prompts),
    }
```

In `rig/iterm2/driver/labs/pane_lab.py`, replace:

```python
)
from driver.labs.pane_scenarios import (
```

with:

```python
)
from driver.labs.pane_agents.scenarios import create_agent_scenarios
from driver.labs.pane_scenarios import (
```

In `rig/iterm2/driver/labs/pane_lab.py`, replace:

```python
    **create_view_scenarios(open_pane_lab),
```

with:

```python
    **create_view_scenarios(open_pane_lab),
    **create_agent_scenarios(open_pane_lab),
```

Run: `python3 -B -m unittest discover -s rig/iterm2/tests -p "test_*.py"`

Expected: PASS. Four of the tests are new.

- [ ] **Step 8: Run them in iTerm2, in the virtual machine**

Run:

```sh
for scenario in a1 a2 a3 a4 a5; do
  ./rig/iterm2/run.sh pane_lab "$scenario" || break
  ./rig/iterm2/run.sh pane_lab "$scenario" --tmux stock || break
  ./rig/iterm2/run.sh pane_lab "$scenario" --tmux full || break
done
```

Expected: fifteen reports, as in Step 4. If A3 says that the keys came too
late, the virtual machine was slower than `TYPING_SETTLE_MS` in `scenarios.py`:
raise that number. It is the length of the wait the scenario needs, not a wait
of the test.

- [ ] **Step 9: Commit, and run the five through the Windows console**

```sh
git add rig/iterm2
git commit -m "test(agent): type prompts into a stub agent through iTerm2"
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
./rig/windows/run.sh --run-id "$run" --wait
python3 -c 'import json, sys; print([name for name in json.load(open(sys.argv[1])) if name[0] == "a" and name[1:].isdigit()])' \
  "target/windows-ci/$run/artifacts/windows-event-logs/labs/pane_lab/report.json"
```

Expected: `"conclusion":"success"`, then `['a1', 'a2', 'a3', 'a4', 'a5']`. A5 there is the fifth point of the second proof, through a real terminal.

If only A3 fails there, the console handed the typed keys to the child before
the lab's write. Compare `at_ms` of the lab's `write` and `event` records in
`target/windows-ci/`. The order at the pane is the pty crate's
promise, so a real difference is a fault to fix there, not here.

- [ ] **Step 10: Record what was measured**

Every cell is what the tests and scenarios above have just asserted. If one of
them had to change on Windows, its cell changes with it.

In `docs/terminals.md`, before:

```markdown
## The capability probe
```

add:

```markdown
### A prompt for an agent in a pane

What a coding agent in a pane of `avandar-tui-pty` gets, with a stub in its place.
The tests in `crates/avandar-tui-agent/tests/pane/` measure it at the pane, and
the scenarios `a1` to `a5` of `pane_lab` through the outer terminal: in xterm.js
on all three platforms, and on macOS and Linux through tmux with both
configurations. iTerm2 runs them too, alone and through both.

| Area | macOS and Linux | Windows |
| --- | --- | --- |
| A prompt of two lines with CJK and emoji | One paste between its marks with `CR` for the line break, every character once. The agent's key comes 400 ms later: Enter, Tab for Codex, `ESC [ 13 ; 3 u` for pi. | The same bytes cross the console. pi's key is Ctrl+Q there. |
| The same for an agent that never asks for bracketed paste | Typed, with `LF` for the line break, which no reference agent takes for Enter | The same, as key events: the line break is Ctrl+J |
| Keys typed while the submit waits | They arrive behind it | The same |
| An agent installed as a `.cmd` file | There are none | It gets every argument, from a one-line file and from one npm wrote, by name and by path. A line break, a `NUL` or a line over 8,191 units cannot pass, and nothing is started. |
| What a shutdown leaves | Neither the agent nor a process it started in its session | Neither `cmd.exe` nor the agent below it |

```

```sh
git add docs/terminals.md
git commit -m "docs: record what an agent in a pane gets in every terminal"
```

### Task 8: The umbrella

Only after both proofs of Task 5 and every layer of Task 7 have passed: joining
the umbrella also ends `publish = false`, because CI packages the two together.

**Files:**

- Create: `crates/avandar-tui-kit/tests/agent.rs`
- Change: `crates/avandar-tui-kit/Cargo.toml`,
  `crates/avandar-tui-kit/src/lib.rs`, `crates/avandar-tui-agent/Cargo.toml`,
  and `Cargo.toml`, `Cargo.lock` and `README.md` in the root

- [ ] **Step 1: Write the failing test**

Create `crates/avandar-tui-kit/tests/agent.rs`:

```rust
//! The umbrella's agent features reach the agent crate.
#![cfg(feature = "agent")]

use avandar_tui_kit::agent::reference_adapters;

#[test]
fn umbrella_agent_reexport_is_usable() {
    let adapters = reference_adapters();
    let keys: Vec<&str> = adapters.iter().map(|adapter| adapter.key()).collect();
    assert_eq!(keys, ["claude", "codex", "opencode", "pi"]);
}

#[cfg(feature = "pty")]
#[test]
fn agent_and_pty_together_put_an_agent_in_a_pane() {
    use std::sync::Arc;

    use avandar_tui_kit::agent::{AgentController, AgentStatus, CodexAdapter, PaneTransport};
    use avandar_tui_kit::pty::{Pane, PaneEnvironment, PaneSettings};

    let pane = Pane::new(PaneSettings::default());
    let transport = PaneTransport::new(pane, PaneEnvironment::cleared());
    let controller = AgentController::new(Arc::new(CodexAdapter::new()), transport);
    assert_eq!(controller.status(), AgentStatus::NotStarted);
}

#[cfg(feature = "resume-evidence")]
#[test]
fn the_resume_evidence_feature_brings_the_search_for_a_session() {
    use std::path::Path;

    use avandar_tui_kit::agent::{
        EvidenceSources, ResumeEvidence, SessionId, find_resume_evidence,
    };

    let session_id = SessionId::new("0197-a1").expect("a session id");
    let sources = EvidenceSources::new(Path::new("."), None, &|_name| None);
    let evidence = find_resume_evidence("an-agent-of-the-app", &session_id, &sources);
    assert_eq!(evidence, ResumeEvidence::Missing);
}

#[cfg(feature = "uuid")]
#[test]
fn the_uuid_feature_brings_random_session_ids() {
    use avandar_tui_kit::agent::SessionId;

    assert_ne!(SessionId::new_random(), SessionId::new_random());
}
```

- [ ] **Step 2: Run it**

Run: `cargo test -p avandar-tui-kit --features agent,pty,resume-evidence,uuid --test agent`

Expected: FAIL: "the package 'avandar-tui-kit' does not contain these features:
agent, resume-evidence, uuid".

- [ ] **Step 3: Add the features**

`agent` and `pty` know nothing of each other in an app's manifest. The row of
`pty` joins them: `avandar-tui-agent?/pty` counts only when `agent` is on.

In `Cargo.toml`, before:

```toml
# The rendering library every crate here builds on.
```

add:

```toml
avandar-tui-agent = { path = "crates/avandar-tui-agent", version = "0.1.0" }
```

In `crates/avandar-tui-kit/Cargo.toml`, after:

```toml
default = []
```

add:

```toml
agent = ["dep:avandar-tui-agent"]
```

In `crates/avandar-tui-kit/Cargo.toml`, replace:

```toml
pty = ["dep:avandar-tui-pty"]
```

with:

```toml
# With `agent` on as well, an agent can run in a pane.
pty = ["dep:avandar-tui-pty", "avandar-tui-agent?/pty"]
# Parts of `agent` that bring a dependency of their own.
resume-evidence = ["agent", "avandar-tui-agent/resume-evidence"]
uuid = ["agent", "avandar-tui-agent/uuid"]
```

In `crates/avandar-tui-kit/Cargo.toml`, after:

```toml
[dependencies]
```

add:

```toml
avandar-tui-agent = { workspace = true, optional = true }
```

In `crates/avandar-tui-kit/src/lib.rs`, after:

```rust
struct ReadmeExamples;
```

add:

```rust

/// Coding agents: launching, resuming, prompts and their keys. In a pane with
/// the `pty` feature. Session files with `resume-evidence`, and random session
/// ids with `uuid`.
#[cfg(feature = "agent")]
pub use avandar_tui_agent as agent;
```

In `crates/avandar-tui-agent/Cargo.toml`, delete:

```toml
# Not publishable until its transport, controller and queue exist.
publish = false
```

In `README.md`, replace:

```markdown
| [`ratatui-mouse`](crates/ratatui-mouse/README.md) | `mouse` | Mouse reporting, hit areas, text selection, and mouse input for embedded panes |
```

with:

```markdown
| [`ratatui-mouse`](crates/ratatui-mouse/README.md) | `mouse` | Mouse reporting, hit areas, text selection, and mouse input for embedded panes |
| [`avandar-tui-agent`](crates/avandar-tui-agent/README.md) | `agent`, with `resume-evidence` and `uuid` for more, and with `pty` in a pane | Coding agents: launching, resuming, prompts as each agent wants them, and a queue that sends nothing twice by itself |
```

- [ ] **Step 4: Run it again**

Run: `cargo test -p avandar-tui-kit --features agent,pty,resume-evidence,uuid --test agent`

Expected: PASS, 4 tests.

Run: `cargo test -p avandar-tui-kit --features agent --test agent`

Expected: PASS, 1 test.

- [ ] **Step 5: Commit**

```sh
git add Cargo.toml Cargo.lock README.md crates/avandar-tui-kit crates/avandar-tui-agent
git commit -m "feat(kit): bring coding agents into the umbrella"
```

### Task 9: Finish

**Files:**

- Change: `crates/avandar-tui-agent/README.md`,
  `crates/avandar-tui-agent/src/lib.rs`, `docs/agent.md`,
  `docs/architecture.md`, `docs/testing.md`
- Delete: `docs/plans/m8-agent-control.md`

- [ ] **Step 1: Write the documentation**

In `crates/avandar-tui-agent/README.md`, replace:

```markdown
agent in a pane with a command line you write yourself, you do not need it:** an
embedded terminal is enough.
```

with:

```markdown
agent in a pane with a command line you write yourself, you do not need it:**
[`avandar-tui-pty`](https://github.com/AvandarLabs/avandar-tui-kit/tree/main/crates/avandar-tui-pty)
is enough.
```

In `crates/avandar-tui-agent/README.md`, replace:

```markdown
- **A registry** of the agents an app offers, with whatever it keeps for each.
```

with:

```markdown
- **A registry** of the agents an app offers, with whatever it keeps for each.
- **A controller** for one agent in one transport: it starts the agent, waits
  until text can be sent, sends it, says what became of each prompt, and stops
  the agent. A pane is a transport (feature `pty`), and yours can be one.
- **A queue** that turns an app's items into prompts: at once, held until asked
  for, or all together. It never sends an item twice by itself.
```

In `crates/avandar-tui-agent/README.md`, replace:

```markdown

## Features
```

with:

````markdown

## In a pane

With the feature `pty`. The app keeps its own loop and calls this from it.

```rust,no_run
use std::{sync::Arc, time::Instant};

use avandar_tui_agent::{
    AgentController, CodexAdapter, LaunchRequest, PaneTransport, SendOutcome, SessionPlan,
};
use avandar_tui_pty::{Pane, PaneEnvironment, PaneSettings};

let pane = Pane::new(PaneSettings::default());
let transport = PaneTransport::new(pane, PaneEnvironment::cleared());
let mut controller = AgentController::new(Arc::new(CodexAdapter::new()), transport);
let request = LaunchRequest::new("/work/project", SessionPlan::Fresh { session_id: None });
controller.launch(&request, Instant::now())?;

// In each turn of the loop, once there is something to send:
let now = Instant::now();
if controller.paste_mode(now).is_some() {
    controller.send_prompt("Fix the first one.", now)?;
}
for result in controller.take_send_results() {
    if result.outcome == SendOutcome::PartlySent {
        // The agent ended with half of it. Ask a person before sending it again.
    }
}
# Ok::<(), avandar_tui_agent::AgentError>(())
```

`Written` means that the terminal took every byte. That the agent read it, or
acted on it, is something only the agent can tell you.

## Features
````

In `crates/avandar-tui-agent/README.md`, replace:

```markdown
| `resume-evidence` | `find_resume_evidence`, which reads the agents' session files | `serde_json` |
| `uuid` | `SessionId::new_random` | `uuid` |
```

with:

```markdown
| `pty` | `PaneTransport` and `PaneLaunch`: an agent in a terminal pane | `avandar-tui-pty` |
| `resume-evidence` | `find_resume_evidence`, which reads the agents' session files | `serde_json` |
| `uuid` | `SessionId::new_random` | `uuid` |

The `avandar-tui-kit` umbrella has this crate as `avandar_tui_kit::agent`, behind
its `agent` feature. There `pty` turns on this crate's `pty` as well.
```

In `crates/avandar-tui-agent/src/lib.rs`, replace:

```rust
//! The core uses the standard library only. It starts no process, writes no
//! file, and reads one environment variable, `SHELL`. No feature is on by
//! default: `resume-evidence` reads the agents' own session files, and `uuid`
//! makes session ids.
```

with:

```rust
//! An [`AgentController`] puts an adapter and an [`AgentTransport`] together,
//! and keeps the rules that hold for every agent. A [`PromptQueue`] decides
//! which of an app's items become prompts, and never sends one twice by
//! itself.
//!
//! | Feature | Adds |
//! | --- | --- |
//! | `pty` | `PaneTransport`: an agent in a terminal pane |
//! | `resume-evidence` | `find_resume_evidence`: whether a saved session is still there |
//! | `uuid` | `SessionId::new_random` |
//!
//! None is on by default. Without them the crate uses the standard library
//! only, starts no process, writes no file, and reads one environment
//! variable, `SHELL`.
```

In `crates/avandar-tui-agent/src/lib.rs`, replace:

```rust
/// Compiles the README's example.
#[cfg(doctest)]
```

with:

```rust
/// Compiles the README's examples with the feature one of them uses.
#[cfg(all(doctest, feature = "pty"))]
```

In `docs/agent.md`, replace:

```markdown
its composer, and which key sends it. The crate decides, and something else
does. In its core nothing is started, drawn or written.
```

with:

```markdown
its composer, and which key sends it. The crate decides, and a transport does:
the app's own, or a terminal pane with the feature `pty`.
```

In `docs/agent.md`, replace:

```markdown
| `status` | What is known about the agent's process |
```

with:

```markdown
| `status` | What is known about the agent's process |
| `transport` | What an agent runs in has to do, and what becomes of each sequence sent there |
| `controller` | One adapter and one transport: when to start, when text can be sent, what counts as submitted |
| `queue` | Which of an app's items become prompts, and when |
| `pane` | A terminal pane as a transport, behind `pty` |
```

In `docs/agent.md`, replace:

```markdown

## What is never printed
```

with:

```markdown

## Running an agent

`AgentController` puts one adapter and one transport together. It is generic
over the transport and lends it out, so an app draws the pane it gave.

A launch has two halves. `prepare` returns the spec and starts nothing. The app
looks at it, changes it, writes what it must, and calls `spawn`, which starts
exactly that. An app that must check again afterwards does so when `spawn` has
returned, and calls `shutdown` if something changed. `launch` is both halves for
an app with no checks.

| The agent | Another start | Text | Keys | `shutdown` |
| --- | --- | --- | --- | --- |
| Was never started, or was shut down | Works | `NotRunning` | `NotRunning` | `Ok` |
| Runs, or may, and is still starting | `AlreadyRunning` | `NotReady` | Queued | Stops it |
| Runs, or may, and takes text | `AlreadyRunning` | Queued | Queued | Stops it |
| Ended | Works. `CleanupPending` while something it started may be alive | `NotRunning` | `NotRunning` | Ends what is left |
| Could not be stopped | `CleanupPending` | `NotRunning` | `NotRunning` | Tries again |

- `Unknown` is never taken as an end.
- `Lost` means that something else collected the process. What it left cannot be
  found any more, so a shutdown says so with an error, and still does not stand
  in the way of the next start. Trying again would change nothing.
- Every input method scrolls to the live screen first, so a person sees what
  was sent.

### When text can be sent

An agent asks for bracketed paste when its composer is ready. Text that comes
earlier can be lost, or taken as keys. Some agents never ask, so the wait has an
end: five seconds after the start, unless the app sets another. From then on
text is typed without markers. An agent that asks late gets marked pastes again.

`paste_mode` answers for one moment, and `next_deadline` says when to ask again.
The controller holds no text back: one place keeps text that waits, and that is
the app or its queue. `submit` and `forward_input` never wait, because they are
a person's own keys.

### What became of it

Three facts are easy to mix up:

| Fact | How the app learns it |
| --- | --- |
| Queued | The call returned a `SendId` |
| Written | A `SendResult` with `Written`: the terminal took every byte, the key included |
| Read by the agent | Never from this crate. The agent's own hooks can say so |

`NotSent` means that not one byte left, and `PartlySent` that the agent may have
half of it. Every `SendId` gets exactly one result, also when the agent ends or
is stopped while something waits, and also when another agent has been started
since.

`has_submitted` says whether anything was submitted to the latest agent. A
refused resume counts only when nothing was.

## The queue

`PromptQueue` decides which of an app's items (comments, messages, tasks) become
prompts. It holds ids, never texts: the app passes the open items each time, so
an edit made while an item waits is sent as edited, and a deleted one is not
sent.

| An item is | Selected again | Until |
| --- | --- | --- |
| Queued | Yes | Its prompt is queued with the transport |
| On its way | No, in any mode | Its own result arrives |
| Sent (`Written`) | Never | |
| Returned (`NotSent`) | Yes, and a request to send it at once still stands | Its next prompt |
| Uncertain (`PartlySent`) | No | A person asks, and the app calls `put_back` |

- The queue never selects an item again by itself once a byte of its prompt may
  have left. It does not promise that the agent got it, or got it once.
- Results are matched by `SendId` alone. One that arrives after the agent was
  replaced settles its own prompt and touches no other. Before the queue is used
  with another transport, whose ids start over, `abandon_pending` closes what is
  open.
- The baseline is every id that exists when the app starts, not only the open
  ones. An item that is opened again later is not new.
- At exit an app stops the agent, settles the last results, selects with `Hold`,
  and saves the ids of the prompts and the held ones. The next start begins with
  `from_held`.

`ReplyWatcher` is the other direction: it names each reply once that arrived
since the app started.

## In a pane

`PaneTransport` is an agent in a pane of [`avandar-tui-pty`](pty.md). `send` is a
tracked write and `forward` an untracked one, so nothing lands between a prompt
and its key. Its `SendId`s count on across agents.

- After a sequence that did not get through whole, `send` fails until the next
  start. Half a prompt may sit in the composer, and the next one must not join
  it.
- The pane's environment is where the agent's variables start from. The launch
  adds the names and prefixes the agent reads to a cleared one, and its values
  win in both kinds.
- An error of the pane is the `source()` of an `AgentError::Transport`. A start
  that meets something of an earlier agent is `CleanupPending`.
- `PaneLaunch::from_spec` gives an app that runs the pane itself the same
  command.

On Windows many agents are installed as a `.cmd` file. The pane finds it by its
bare name, and every argument arrives as given. What `cmd.exe` cannot carry (a
line break, a `NUL`, a line over 8,191 units) is `Unsupported`, and nothing is
started. An app then launches without the first prompt, and sends it with
`send_prompt`.

## What is never printed
```

In `docs/agent.md`, replace:

```markdown
Everything here is layer 1 and 2 of [`testing.md`](testing.md): the core reads
and writes no terminal. No test starts an agent, needs a login or uses the
network. Two tests ask the real system: words quoted for `sh` go through
`/bin/sh`, and words quoted for a `.cmd` file go through `cmd.exe` on Windows.
```

with:

```markdown
No test starts an agent, needs a login or uses the network. The core reads and
writes no terminal, so layers 1 and 2 of [`testing.md`](testing.md) prove it.
Two of its tests ask the real system: words quoted for `sh` go through
`/bin/sh`, and words quoted for a `.cmd` file go through `cmd.exe` on Windows.

The controller and the queue are tested twice: with a transport that records
calls and answers when the test says so, and in `tests/pane/` with a real pane.

There the agent is `examples/stub_agent.rs`. It sets its terminal up as an agent
does, and writes down its arguments, the names of its variables and everything
it reads. `STUB_AGENT_MODE` makes it refuse to resume, end at a certain point,
never read, never ask for bracketed paste, or leave a second process behind.
Tests wait for its log or its ready file, never for a time.

`tests/pane/shim.rs` runs on Windows only. It starts the stub through a `.cmd`
file of one line and through one that npm wrote, each by its bare name and by
its path, for every adapter.

The same stub is the child of `pane_lab` for scenarios A1 to A5.
[`testing.md`](testing.md#the-agents-of-pane_lab) says what each one proves, and
[`terminals.md`](terminals.md#a-prompt-for-an-agent-in-a-pane) what was measured.
```

In `docs/architecture.md`, replace:

```markdown
| Dependency | Agent crate use |
| --- | --- |
```

with:

```markdown
Around the core, a transport is what an agent runs in, an `AgentController` puts
one adapter and one transport together, and a `PromptQueue` decides which of an
app's items become prompts. With the feature `pty` a terminal pane is a
transport. The umbrella has the crate as `agent`, and turns that feature on when
`agent` and `pty` are both on.

| Dependency | Agent crate use |
| --- | --- |
| `avandar-tui-pty` | The pane an agent runs in, behind feature `pty` |
```

In `docs/testing.md`, before:

```markdown
## How to run each layer
```

add:

````markdown
### The agents of `pane_lab`

The scenarios `a1` to `a5` put a coding agent into the pane. It is never a real
one: `stub_agent`, an example of the agent crate, sets its terminal up as an
agent does and logs every byte it gets. `input_script`, another example, prints
what the crate decided for an agent and an intent, and `pane_lab --writes` types
it. So the lab knows nothing of agents, and still proves what one gets.

| Scenario | What the stub has to get |
| --- | --- |
| `a1` | For each reference agent, a prompt of two lines as one paste, then that agent's key, 400 ms later or more |
| `a2` | A command: its name as keys, its text as a paste, the key |
| `a3` | What a person types while the key waits, behind the key |
| `a4` | The command that starts a new OpenCode session, then Enter as a later write |
| `a5` | `a1` for an agent that never asks for bracketed paste: both lines typed, then the key |

```sh
./rig/xterm/run.sh pane_lab a1
./rig/xterm/run-tmux.sh stock pane_lab a1
./rig/xterm/run-tmux.sh full pane_lab a1
./rig/iterm2/run.sh pane_lab a1
```

`all`, and with it CI, runs them behind the pane's own. They pass their arguments
to the stub, so `pane_lab` tells its child where to log in the variable
`PANE_LAB_CHILD_LOG`.

````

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

Expected: all succeed. `avandar-tui-agent` has 173 tests in the crate, 13 with a
pane, 6 from outside, 2 on its manifest and 2 in its README. `check-features.sh`
checks it with no feature, with `pty`, `resume-evidence` and `uuid`, and with
every one. Fix what they report, then run all of them again. CI's Linux job lints
with Rust 1.88 and the others with stable, so run the second command with
`cargo +1.88.0` and with `cargo +stable`.

- [ ] **Step 3: Look for races, and run the terminal layers once more**

```sh
for run in $(seq 1 20); do
  cargo test -q -p avandar-tui-agent --all-features --test pane >/dev/null 2>&1 || echo "run $run failed"
done
ps -A | grep -E '[s]tub_agent|[p]ane_lab'
node rig/xterm/src/run_labs.mjs --log-dir target/labs
node rig/xterm/src/run_labs.mjs --tmux stock --log-dir target/labs-stock
node rig/xterm/src/run_labs.mjs --tmux full --log-dir target/labs-full
```

Expected: nothing from the loop and from `ps`, and every lab passes in all three
configurations. Layer 6 ran in Task 7. Run its loop again if `src/`, `examples/`
or `rig/` changed since. The Orca layer has no scenario of this slice: the pane's
own `p3` covers a paste there. Layer 7 is CI in Step 5.

- [ ] **Step 4: Delete the plan**

```sh
git rm docs/plans/m8-agent-control.md
```

- [ ] **Step 5: Commit, push and read CI**

```sh
git add crates/avandar-tui-agent docs/agent.md docs/architecture.md docs/testing.md
git commit -m "docs(agent): document the controller, the queue and the pane, and close the plan"
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: every job succeeds. The Windows job runs 17 tests in `tests/pane/`, with
each toolchain, and `a1` to `a5` of `pane_lab`. "Package every publishable crate
together" packs `avandar-tui-agent` before the umbrella.

For this repository, landing means that these commits are on `main` with the
workspace green on all three platforms. It completes the agent crate: the next
release may publish it, and the apps can move their agents onto it.
