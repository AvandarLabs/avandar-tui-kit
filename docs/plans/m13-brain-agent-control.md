# `m13-brain-agent-control` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** the toolkit's registry holds brain's agents, and the toolkit's
controller starts them, types into them and stops them. brain keeps its checks
around a start.

**Architecture:** `src/agent/registry.rs` builds one `AgentRegistry` from the
toolkit's adapters, with brain's `FrontendRegistration` as the payload.
brain's `AgentController` keeps its name and its methods and holds the toolkit's
controller. `Preparation::spawn` runs brain's checks, starts through it, and
checks again. brain's `AgentTransport` is a trait on top of the toolkit's, with
what brain asks about the pane inside. A prompt waits in brain's tab until the
agent takes text.

**Tech Stack:** Rust 1.88 (edition 2024), `avandar-tui-kit` with `agent`, `pty`,
`resume-evidence` and `term`.

**Repository:** `jpsyx/brain`, from `main`.

**Specs:** [`avandar-tui-agent`, brain's adoption](../specs/avandar-tui-agent.md#brain-m13-brain-agent-input-and-m13-brain-agent-control),
[registry](../specs/avandar-tui-agent.md#registry),
[status and transport](../specs/avandar-tui-agent.md#status-and-transport),
[the controller](../specs/avandar-tui-agent.md#the-controller),
[when text can be sent](../specs/avandar-tui-agent.md#when-text-can-be-sent),
[the pane transport](../specs/avandar-tui-agent.md#the-pane-transport),
[roadmap, M13](../specs/roadmap.md#m13-brain),
[inventory](../inventory/brain.md).

---

## Before you start

`m13-brain-agent-input` is on brain's `main`.

```sh
git fetch origin && git switch -c feat/toolkit-agent-control origin/main
ls src/agent/reference.rs src/agent/evidence.rs
grep -c '"resume-evidence"' Cargo.toml
grep -c 'fn input_for' src/agent/reference.rs
```

Expected: both files, `1` and `1`.

The checkout has no space in its path, no `CLAUDE_*`, `CODEX_HOME` or `BRAIN_*`
variable is set, and `markdown-to-pdf`, `rclone`, `node` and `python3` are on
`PATH`. brain's suite cannot pass without these.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| brain has the four agents Claude Code, Codex, OpenCode and pi, and stores `claude`, `codex`, `opencode` and `pi` | `AgentKind::ALL` and `AgentKind::as_str` in `src/agent/session.rs` | An agent the toolkit has no adapter for gets a type that implements the toolkit's `AgentAdapter`. Add it to the adapters that `REGISTRY` starts from, and its key to the test of Task 1 |
| `reference_adapters()` has an adapter under each of those keys | Task 1's test | Map brain's key to the toolkit's in `REGISTRY`. The key brain stores never changes |
| `AgentController::spawn` cleans up after a start that failed, and `has_pending_cleanup` says whether that worked | Task 2's test `a_start_that_left_something_keeps_its_bundle_until_that_is_gone` | The fix is a slice in the toolkit |
| brain asks every 50 ms whether queued prompts can go out | `tick_manual_sessions` in `src/tui/app_manual_session/` | Wake the loop at `next_deadline` of the toolkit's controller |

## Interfaces

### Consumes

From `avandar_tui_kit::agent`:

```rust
reference_adapters() -> Vec<Arc<dyn AgentAdapter>>
AgentRegistry<T>::{new, register(Arc<dyn AgentAdapter>, T), get(&str), iter}, AgentEntry<T>::{adapter, payload}
trait AgentTransport: Send { spawn, send, forward, take_send_results, status, shutdown, snapshot, .. }   // also for Box<T>
PaneTransport::{new(Pane), pane, pane_mut}
AgentController<T: AgentTransport>::{new(Arc<dyn AgentAdapter>, T), spawn(&LaunchSpec, Instant), shutdown,
    has_pending_cleanup, status, transport, transport_mut, paste_mode(Instant) -> Option<PasteMode>,
    type_text(&str, Instant), submit, send_prompt(&str, Instant), start_new_session(Instant),
    forward_input(Vec<u8>), take_send_results}
AgentStatus::{NotStarted, Running, Exited(AgentExit), Lost, Unknown},
SendResult { id, outcome }, SendOutcome::{Written, PartlySent}
AgentError::{EmptyText, NotRunning, NotReady, AlreadyRunning, CleanupPending, Transport { source, .. }}
```

From `m13-brain-agent-input`: `reference::{build_launch, to_agent_error}`,
`LaunchSpec::launch` and `LaunchSpec::from(avandar_tui_kit::agent::LaunchSpec)`.

### Produces

```rust
// brain::agent, public
pub trait AgentTransport: avandar_tui_kit::agent::AgentTransport {
    fn pane(&self) -> Option<&Pane>;
    fn rows(&self) -> u16;
    fn exit_observation(&self) -> Option<PaneStatus>;
    fn forward_paste(&mut self, text: &str) -> Result<(), AgentError>;
    fn take_error(&mut self) -> Option<AgentError>;
}
pub fn create_agent_transport() -> Box<dyn AgentTransport>;    // was create_agent_pane() -> Pane
AgentController::takes_text(&self) -> bool;                    // new
AgentError::IncompleteText                                     // new, from AgentController::take_error
AgentController::launch(&mut self, &LaunchRequest) -> Result<LaunchSpec, AgentError>;   // was Result<(), _>
AgentController::resize(..) -> Result<(), AgentError>;         // reports a size the terminal refused

// inside brain
agent::registry::adapter(kind: AgentKind) -> &'static Arc<dyn AgentAdapter>;
agent::registry::registrations() -> impl Iterator<Item = &'static FrontendRegistration>;   // was an array
agent::reference::from_toolkit(error: avandar_tui_kit::agent::AgentError) -> AgentError;

// for tests, tests/support/scripted_agent.rs
pub trait ScriptedAgent: Send { spawn, send, snapshot, is_alive, shutdown, .. }
ScriptedTransport::create(agent: impl ScriptedAgent) -> Box<dyn AgentTransport>;
```

Every other method of `AgentController` keeps its name and its signature.
Gone: `reference_adapter`, `reference::input_for`, `AgentAction`,
`AgentFrontend::input_for`, `create_agent_pane`, `create_pane_from_command` and
`AgentController::scroll_to_bottom`.

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/agent/registry.rs` | change | The registry: the toolkit's adapter and brain's record for each agent |
| `src/agent/controller/terminal.rs` | create | The controller's methods that write to a terminal and read from it |
| `src/agent/controller/terminal/tests.rs` | create | Those methods with real programs |
| `src/agent/controller/mod.rs`, `controller/preparation.rs` | change | The start, the end and the bundle around the toolkit's controller |
| `src/agent/pane.rs` | change | brain's transport trait, the pane it starts with, and the log lines |
| `src/agent/reference.rs`, `frontend.rs`, `direct_command.rs`, `mod.rs` | change | The toolkit's errors in brain's words, and the names that go |
| `src/tui/app_brain/launch.rs`, `launch/session.rs` | change | A prompt waits until the agent takes text |
| `src/tui/app_manual_session/lifecycle.rs`, `src/tui/state/brain.rs` | change | A prompt that was cut is said first, also after its agent ended |
| `src/tui/app_brain/receiver/launch/mod.rs`, `app_manual_session/launch.rs`, `app_skill_session/lifecycle.rs`, `handlers/input.rs` | change | The new names |
| `src/skills/command.rs`, `src/tasks/doctor/{mod,frontend}.rs`, `src/command/server/receiver/hooks.rs` | change | `registrations()` is an iterator |
| `tests/support/scripted_agent.rs` | create | An agent that a test plays, for unit and integration tests |
| About 40 test files | change | Their fakes play an agent instead of a transport |
| `Cargo.toml`, `Cargo.lock` | change | The toolkit's commit and brain's version |
| 4 files in `docs/` | change | The registry, the controller, and when text is sent |

No file is deleted. What left brain with its tests: which key submits, queues or
starts a new conversation, the pauses between writes, and that nothing is typed
into an agent that does not run. The toolkit tests them. brain keeps one test
that each of its agents gets its own keys.

## Rules for this slice

- Every commit bumps the patch number of brain's version. Nothing here is
  something new a person can do.
- brain's checks around a start stay where they are and keep their order: the
  last look at the command and its inputs, the grant, the start, the look after
  it. The toolkit's controller does nothing between them.
- These change on purpose. The two sides of the 5 seconds, typed text and an agent
  that asks for marked pastes later are tested in the toolkit, the rest here:
  - A prompt waits in its queue until the agent takes text, at most 5 seconds after
    its start.
  - A new conversation is never queued. Asked for before the agent takes text, it is
    refused at once with a message, and does not happen later by itself.
  - An agent that never asks for marked pastes gets its text as typed keys after the 5
    seconds, with `Ctrl+J` for a line break.
  - A prompt that did not get to the agent whole is said in the status line, without
    its text, also when something else fails in the same tick or the agent has ended.
    It is never sent again.
  - A start that failed and could not be cleaned up keeps its bundle and its lock, and
    no other start is made, until a shutdown works.
- An agent whose state nobody knows counts as running, as its pane does since
  `m13-brain-pane`.
- No log line, error or `Debug` output holds a command, a prompt, a session id or
  typed text.
- Do not run `cargo fmt` over the repository: many files of `main` are not in
  rustfmt's form. Format only what this plan says.
- If the toolkit is wrong, the fix is a slice there. Never patch it from here.

---

### Task 1: The toolkit's registry holds brain's agents

**Files:** Change `src/agent/registry.rs`, `src/agent/reference.rs`,
`src/agent/direct_command.rs`, `src/tasks/doctor/{mod,frontend,tests}.rs`,
`src/skills/command.rs`, `src/command/server/receiver/hooks.rs`, `Cargo.toml`,
`Cargo.lock`, `docs/architecture.md`, `docs/adding-an-agent-frontend.md`.

- [ ] **Step 1: Move the pin**

```sh
TOOLKIT_REV="$(git ls-remote https://github.com/AvandarLabs/avandar-tui-kit refs/heads/main | cut -f1)"
TOOLKIT_REV="$TOOLKIT_REV" perl -pi -e 's/(avandar-tui-kit", rev = ")[0-9a-f]{40}/$1$ENV{TOOLKIT_REV}/' Cargo.toml
cargo update -p avandar-tui-kit
cargo test --profile fast-test --lib agent::
```

Expected: PASS: the new commit runs the same agents.

- [ ] **Step 2: Write the failing test**

These four words are in people's files and databases, so they never change.

In `src/agent/registry.rs`, replace:

```rust
    }

    #[test]
    fn lifecycle_installation_ids_are_globally_unique() {
```

with:

```rust
    }

    /// These keys are in brain's files and databases.
    #[test]
    fn every_agent_is_registered_under_the_key_brain_stores() {
        let keys: Vec<&str> = AgentKind::ALL.map(|kind| adapter(kind).key()).into();

        assert_eq!(keys, ["claude", "codex", "opencode", "pi"]);
    }

    #[test]
    fn lifecycle_installation_ids_are_globally_unique() {
```

- [ ] **Step 3: Watch it fail**

Run:

```sh
cargo test --profile fast-test --lib agent::registry
```

Expected: FAIL to compile: `cannot find function `adapter` in this scope`.

- [ ] **Step 4: Pair each registration with the toolkit's adapter**

In `src/agent/registry.rs`, replace:

```rust
use std::path::Path;
```

with:

```rust
use std::{
    path::Path,
    sync::{Arc, LazyLock},
};

use avandar_tui_kit::agent::{AgentAdapter, AgentEntry, AgentRegistry, reference_adapters};
```

In `src/agent/registry.rs`, replace:

```rust
static REGISTRATIONS: [FrontendRegistration; 4] = [
```

with:

```rust
const REGISTRATIONS: [FrontendRegistration; 4] = [
```

In `src/agent/registry.rs`, replace:

```rust
/// Every frontend registration in stable display order.
#[must_use]
pub(crate) const fn registrations() -> &'static [FrontendRegistration; 4] {
    &REGISTRATIONS
```

with:

```rust
/// The agents brain runs, under the keys it stores: what the toolkit knows about
/// each one, with what only brain needs to know.
static REGISTRY: LazyLock<AgentRegistry<FrontendRegistration>> = LazyLock::new(|| {
    let mut adapters = reference_adapters();
    let mut registry = AgentRegistry::new();
    for registration in REGISTRATIONS {
        let key = registration.kind.as_str();
        let index = adapters
            .iter()
            .position(|adapter| adapter.key() == key)
            .expect("the toolkit knows every agent brain runs");
        registry
            .register(adapters.remove(index), registration)
            .expect("every agent has a key of its own");
    }
    registry
});

fn entry(kind: AgentKind) -> &'static AgentEntry<FrontendRegistration> {
    REGISTRY
        .get(kind.as_str())
        .expect("AgentKind::ALL and the frontend registry stay exhaustive")
}

/// The toolkit's adapter for one selected frontend.
#[must_use]
pub(super) fn adapter(kind: AgentKind) -> &'static Arc<dyn AgentAdapter> {
    entry(kind).adapter()
}

/// Every frontend registration in stable display order.
pub(crate) fn registrations() -> impl Iterator<Item = &'static FrontendRegistration> {
    REGISTRY.iter().map(AgentEntry::payload)
```

In `src/agent/registry.rs`, replace:

```rust
    REGISTRATIONS
        .iter()
        .find(|registration| registration.kind == kind)
        .expect("AgentKind::ALL and the frontend registry stay exhaustive")
```

with:

```rust
    entry(kind).payload()
```

In `src/agent/registry.rs`, replace:

```rust
pub(crate) fn primary_session_health_check() -> Option<HealthCheckDescriptor> {
    REGISTRATIONS
        .iter()
```

with:

```rust
pub(crate) fn primary_session_health_check() -> Option<HealthCheckDescriptor> {
    registrations()
```

In `src/agent/registry.rs`, replace:

```rust
        let registrations = registrations();
        assert_eq!(registrations.len(), AgentKind::ALL.len());
        assert_eq!(
            registrations
                .iter()
```

with:

```rust
        assert_eq!(
            registrations()
```

In `src/agent/registry.rs`, replace:

```rust
        for registration in registrations {
```

with:

```rust
        for registration in registrations() {
```

In `src/agent/registry.rs`, replace:

```rust
        let installations = registrations()
            .iter()
```

with:

```rust
        let installations = registrations()
```

In `src/agent/reference.rs`, replace:

```rust
    AgentAdapter, AgentError as ToolkitError, AgentIntent, ClaudeCodeAdapter, CodexAdapter,
    LaunchCommand, LaunchRequest, LaunchSpec, OpenCodeAdapter, PasteMode, PiAdapter, SessionId,
    SessionPlan as ToolkitPlan, build_launch_spec, quote_for_sh,
};

use super::{AgentAction, AgentError, AgentKind, AgentSession, InputSequence, SessionPlan};

static CLAUDE: ClaudeCodeAdapter = ClaudeCodeAdapter::new();
static CODEX: CodexAdapter = CodexAdapter::new();
static OPENCODE: OpenCodeAdapter = OpenCodeAdapter::new();
static PI: PiAdapter = PiAdapter::new();

/// The toolkit's adapter for one of brain's agents.
pub(super) fn reference_adapter(kind: AgentKind) -> &'static dyn AgentAdapter {
    match kind {
        AgentKind::Claude => &CLAUDE,
        AgentKind::Codex => &CODEX,
        AgentKind::OpenCode => &OPENCODE,
        AgentKind::Pi => &PI,
    }
}
```

with:

```rust
    AgentAdapter as _, AgentError as ToolkitError, AgentIntent, LaunchCommand, LaunchRequest,
    LaunchSpec, PasteMode, SessionId, SessionPlan as ToolkitPlan, build_launch_spec, quote_for_sh,
};

use super::{
    AgentAction, AgentError, AgentKind, AgentSession, InputSequence, SessionPlan, registry,
};
```

In `src/agent/reference.rs`, replace:

```rust
    reference_adapter(kind)
```

with:

```rust
    registry::adapter(kind)
```

In `src/agent/reference.rs`, replace:

```rust
    let adapter = reference_adapter(kind);
```

with:

```rust
    let adapter = registry::adapter(kind).as_ref();
```

In `src/agent/direct_command.rs`, replace:

```rust
    let adapter = super::reference::reference_adapter(kind);
```

with:

```rust
    let adapter = super::registry::adapter(kind).as_ref();
```

`registrations()` is an iterator now, so its callers ask for one no more.

Run:

```sh
perl -0pi -e 's/(crate::agent::registrations\(\))\n\s+\.iter\(\)/$1/g' src/tasks/doctor/mod.rs \
  src/tasks/doctor/tests.rs src/tasks/doctor/frontend.rs src/skills/command.rs src/command/server/receiver/hooks.rs
grep -rn -A1 'agent::registrations()$' src | grep -cE -- '-[0-9]+- +\.iter\(\)'
```

Expected: `0`.

- [ ] **Step 5: Watch it pass**

Run:

```sh
cargo test --profile fast-test --lib agent::
cargo test --profile fast-test --lib doctor
cargo test --profile fast-test --lib skills::
cargo test --profile fast-test --test agent_registry_boundary --test workspace_docs
```

Expected: PASS.

- [ ] **Step 6: Bring the docs along**

In `docs/architecture.md`, replace:

```markdown
toolkit's own. `reference` holds the toolkit's adapter for each agent, which
knows that agent's keys and flags. `session` and `hooks` own the validated
```

with:

```markdown
toolkit's own. `reference` turns brain's launches into the toolkit's, and the
toolkit's errors into brain's. `session` and `hooks` own the validated
```

In `docs/architecture.md`, replace:

```markdown
exhaustive table of frontend constructors, command metadata, command grammars, lifecycle
installations, exact health
```

with:

```markdown
toolkit's `AgentRegistry`. Under the key brain stores for an agent it has the
toolkit's adapter, which knows that agent's keys and flags, and brain's own record:
the exhaustive table of frontend constructors, command metadata, command grammars,
lifecycle installations, exact health
```

In `docs/adding-an-agent-frontend.md`, replace:

```markdown
| What are its **keystrokes** for submit, for a follow-up while a turn is running, and for starting a new conversation? | `AgentAction` | the toolkit's adapter, in `reference.rs` |
```

with:

```markdown
| What are its **keystrokes** for submit, for a follow-up while a turn is running, and for starting a new conversation? | `AgentAction` | the toolkit's adapter, in `registry.rs` |
```

In `docs/adding-an-agent-frontend.md`, replace:

```markdown
| `input_for` | nothing to write: the default asks the toolkit's adapter that `reference.rs` names for this kind |
```

with:

```markdown
| `input_for` | nothing to write: the default asks the toolkit's adapter for this kind |
```

In `docs/adding-an-agent-frontend.md`, replace:

```markdown

## 6. Selection surfaces
```

with:

```markdown

The registry pairs each registration with the toolkit's adapter whose key is this
kind's `as_str()`. The toolkit has one for each agent brain runs today. For another
agent, write a type that implements the toolkit's `AgentAdapter` and add it to the
adapters that the registry starts from.

## 6. Selection surfaces
```

In `docs/adding-an-agent-frontend.md`, replace:

```markdown
| The toolkit's adapter for each kind | `src/agent/reference.rs` |
```

with:

```markdown
| The toolkit's adapter for each kind | `src/agent/registry.rs` |
```

- [ ] **Step 7: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add Cargo.toml Cargo.lock src docs
git commit -m "refactor: keep brain's agents in the toolkit's registry (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 2: The toolkit's controller runs the agent

**Files:** Create `src/agent/controller/terminal.rs`,
`src/agent/controller/terminal/tests.rs`, `tests/support/scripted_agent.rs`.
Change `src/agent/{pane,reference,frontend,mod,input_test_support}.rs`,
`src/agent/controller/{mod,preparation}.rs`,
`src/tui/app_brain/receiver/launch/mod.rs`,
`src/tui/app_manual_session/launch.rs`,
`src/tui/app_skill_session/lifecycle.rs`, `src/tui/handlers/input.rs`,
`docs/architecture.md`, `docs/decisions.md`, `docs/adding-an-agent-frontend.md`,
and every test that plays a transport.

- [ ] **Step 1: Write the failing tests**

Tests play an agent now. `ScriptedTransport` puts it behind the toolkit's trait,
in one file that brain's unit tests and its integration tests share.

Create `tests/support/scripted_agent.rs`:

```rust
//! An agent that a test plays, behind the transport brain's controller drives.
//!
//! The parent module brings brain's own names into scope, so brain's unit tests
//! and its integration tests share this file.

use avandar_tui_kit::{
    agent::{
        AgentError as ToolkitError, AgentExit, AgentStatus, AgentTransport as ToolkitTransport,
        LaunchSpec as ToolkitLaunch, SendId, SendOutcome, SendResult, TransportAction,
    },
    pty::{Pane, PaneStatus},
};

use super::{AgentError, AgentTransport, InputSequence, LaunchSpec};

/// What the agent of a test does.
pub trait ScriptedAgent: Send {
    fn spawn(&mut self, spec: &LaunchSpec) -> Result<(), AgentError>;

    /// Takes what brain writes, and what a person types.
    fn send(&mut self, input: InputSequence) -> Result<(), AgentError>;

    fn snapshot(&self) -> String;

    fn is_alive(&self) -> bool;

    fn shutdown(&mut self) -> Result<(), AgentError>;

    /// Whether it runs before brain launches one.
    fn starts_running(&self) -> bool {
        false
    }

    /// How the cleanup ends that the toolkit does by itself after a start that
    /// failed. What brain asks for after that is a `shutdown`.
    fn clean_up_failed_start(&mut self) -> Result<(), AgentError> {
        Ok(())
    }

    /// How it ended, when that matters.
    fn exit_observation(&self) -> Option<PaneStatus> {
        Some(if self.is_alive() {
            PaneStatus::Running
        } else {
            PaneStatus::Lost
        })
    }

    /// Whether it has asked for marked pastes, as an agent does when it is
    /// ready for text.
    fn takes_pastes(&self) -> bool {
        true
    }

    /// Whether an input did not get to it whole since the last call.
    fn has_cut_an_input(&mut self) -> bool {
        false
    }

    /// Takes what a person pastes.
    fn forward_paste(&mut self, _text: &str) -> Result<(), AgentError> {
        Ok(())
    }

    fn take_error(&mut self) -> Option<AgentError> {
        None
    }

    fn child_pid(&self) -> Option<u32> {
        None
    }

    fn resize(&mut self, _rows: u16, _cols: u16) {}

    /// Negative rows are toward the start of the history.
    fn scroll_by(&mut self, _rows: i32) {}

    fn rows(&self) -> u16 {
        0
    }
}

/// Puts a [`ScriptedAgent`] behind brain's transport.
pub struct ScriptedTransport<T> {
    agent: T,
    is_started: bool,
    has_failed_start: bool,
    sent_count: u64,
}

impl<T: ScriptedAgent + 'static> ScriptedTransport<T> {
    pub fn create(agent: T) -> Box<dyn AgentTransport> {
        Box::new(Self {
            is_started: agent.starts_running(),
            agent,
            has_failed_start: false,
            sent_count: 0,
        })
    }
}

impl<T: ScriptedAgent> ToolkitTransport for ScriptedTransport<T> {
    fn spawn(&mut self, launch: &ToolkitLaunch) -> Result<(), ToolkitError> {
        let started = self.agent.spawn(&LaunchSpec::from(launch.clone()));
        self.is_started = true;
        self.has_failed_start = started.is_err();
        started.map_err(|error| to_toolkit_error(TransportAction::Spawn, error))
    }

    fn send(&mut self, input: InputSequence) -> Result<SendId, ToolkitError> {
        self.forward(input)?;
        self.sent_count += 1;
        Ok(SendId::new(self.sent_count))
    }

    fn forward(&mut self, input: InputSequence) -> Result<(), ToolkitError> {
        self.agent
            .send(input)
            .map_err(|error| to_toolkit_error(TransportAction::Send, error))
    }

    fn take_send_results(&mut self) -> Vec<SendResult> {
        let has_cut_an_input = self.agent.has_cut_an_input();
        let cut_result = has_cut_an_input.then(|| SendResult {
            id: SendId::new(self.sent_count),
            outcome: SendOutcome::PartlySent,
        });
        cut_result.into_iter().collect()
    }

    fn status(&self) -> AgentStatus {
        if !self.is_started {
            return AgentStatus::NotStarted;
        }
        match self.agent.exit_observation() {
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

    fn shutdown(&mut self) -> Result<(), ToolkitError> {
        let ended = if std::mem::take(&mut self.has_failed_start) {
            self.agent.clean_up_failed_start()
        } else {
            self.agent.shutdown()
        };
        // Whatever the agent says of itself, one that was stopped is gone.
        self.is_started &= ended.is_err();
        ended.map_err(|error| to_toolkit_error(TransportAction::Shutdown, error))
    }

    fn snapshot(&self) -> String {
        self.agent.snapshot()
    }

    fn is_paste_bracketed(&self) -> bool {
        self.agent.takes_pastes()
    }

    fn child_pid(&self) -> Option<u32> {
        self.agent.child_pid()
    }

    fn resize(&mut self, rows: u16, columns: u16) -> Result<(), ToolkitError> {
        self.agent.resize(rows, columns);
        Ok(())
    }

    fn scroll_by(&mut self, rows: i32) -> i32 {
        self.agent.scroll_by(rows);
        rows
    }
}

impl<T: ScriptedAgent> AgentTransport for ScriptedTransport<T> {
    fn pane(&self) -> Option<&Pane> {
        None
    }

    fn rows(&self) -> u16 {
        self.agent.rows()
    }

    fn exit_observation(&self) -> Option<PaneStatus> {
        self.agent.exit_observation()
    }

    fn forward_paste(&mut self, text: &str) -> Result<(), AgentError> {
        self.agent.forward_paste(text)
    }

    fn take_error(&mut self) -> Option<AgentError> {
        self.agent.take_error()
    }
}

fn to_toolkit_error(action: TransportAction, error: AgentError) -> ToolkitError {
    let source = match error {
        AgentError::Transport(message) => message,
        other => other.to_string(),
    };
    ToolkitError::Transport {
        action,
        source: source.into(),
    }
}
```

What each agent's terminal gets, asked through brain's controller:

Replace all of `src/agent/adapter_tests/input.rs` with:

```rust
//! What each agent's terminal gets, whichever of brain's methods sends it.

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use avandar_tui_kit::agent::DEFAULT_SUBMIT_SETTLE;

use super::{contract::frontend_contracts, *};
use crate::agent::{
    AgentController, AgentError, AgentKind, LaunchSpec,
    scripted_agent::{ScriptedAgent, ScriptedTransport},
};

/// Keeps every input as it came.
#[derive(Clone, Default)]
struct Listener(Arc<Mutex<Vec<InputSequence>>>);

impl ScriptedAgent for Listener {
    fn spawn(&mut self, _spec: &LaunchSpec) -> Result<(), AgentError> {
        Ok(())
    }

    fn send(&mut self, input: InputSequence) -> Result<(), AgentError> {
        self.0.lock().expect("inputs").push(input);
        Ok(())
    }

    fn snapshot(&self) -> String {
        String::new()
    }

    fn is_alive(&self) -> bool {
        true
    }

    fn starts_running(&self) -> bool {
        true
    }

    fn shutdown(&mut self) -> Result<(), AgentError> {
        Ok(())
    }
}

/// What the running agent of `kind` gets from `act`.
fn input_of(
    kind: AgentKind,
    act: impl FnOnce(&mut AgentController) -> Result<(), AgentError>,
) -> Result<Vec<InputSequence>, AgentError> {
    let listener = Listener::default();
    let contract = frontend_contracts()
        .into_iter()
        .find(|contract| contract.kind == kind)
        .expect("a contract for every agent");
    let mut controller = AgentController::new(
        workspace(),
        actor(),
        (contract.frontend)(contract.configured_value),
        ScriptedTransport::create(listener.clone()),
    );
    act(&mut controller)?;
    let inputs = listener.0.lock().expect("inputs").clone();
    Ok(inputs)
}

/// Each write of the only input of `act`, with its wait.
fn writes_of(
    kind: AgentKind,
    act: impl FnOnce(&mut AgentController) -> Result<(), AgentError>,
) -> Vec<(Duration, Vec<u8>)> {
    let mut inputs = input_of(kind, act).expect("an agent that takes input");
    assert_eq!(inputs.len(), 1, "{kind:?}");
    inputs
        .remove(0)
        .into_writes()
        .into_iter()
        .map(|write| (write.settle, write.bytes))
        .collect()
}

/// The bytes are the agent's own keys. Codex queues with Tab, and pi with
/// Alt+Enter, which it reads in this form whether or not it asked for it.
#[test]
fn every_agent_gets_its_own_keys() {
    const NOW: Duration = Duration::ZERO;
    let agents: [(AgentKind, &[u8], &[u8]); 4] = [
        (AgentKind::Claude, b"\r", b"/new\r"),
        (AgentKind::Codex, b"\t", b"/new\t"),
        (AgentKind::OpenCode, b"\r", b"/new\r"),
        (AgentKind::Pi, b"\x1b[13;3u", b"/new\r"),
    ];

    for (kind, queue_key, new_session) in agents {
        assert_eq!(
            writes_of(kind, AgentController::submit_now),
            [(NOW, b"\r".to_vec())],
            "{kind:?}"
        );
        assert_eq!(
            writes_of(kind, |agent| agent.queue_after_active_turn("follow")),
            [
                (NOW, b"\x1b[200~follow\x1b[201~".to_vec()),
                (DEFAULT_SUBMIT_SETTLE, queue_key.to_vec()),
            ],
            "{kind:?}"
        );
        let writes = writes_of(kind, AgentController::start_new_session);
        // OpenCode's list of commands has to settle before Enter picks one.
        assert_eq!(
            writes.len(),
            if kind == AgentKind::OpenCode { 2 } else { 1 }
        );
        let bytes: Vec<u8> = writes.into_iter().flat_map(|(_, bytes)| bytes).collect();
        assert_eq!(bytes, new_session, "{kind:?}");
    }
}

#[test]
fn a_prompt_keeps_every_line_break_and_gets_its_own_submit() {
    for kind in AgentKind::ALL {
        let writes = writes_of(kind, |agent| {
            agent.queue_after_active_turn("one\r\ntwo\rthree\n")
        });

        assert_eq!(writes.len(), 2, "{kind:?}");
        assert_eq!(
            writes[0].1, b"\x1b[200~one\rtwo\rthree\r\x1b[201~",
            "{kind:?}"
        );
    }
}

/// pi opens a launch argument that starts with `@` as a file. What is typed to a
/// running agent is no argument.
#[test]
fn text_for_a_running_agent_may_start_with_an_at_sign() {
    for kind in AgentKind::ALL {
        let writes = writes_of(kind, |agent| {
            agent.queue_after_active_turn("@sam, are you there?")
        });

        assert_eq!(
            writes[0].1, b"\x1b[200~@sam, are you there?\x1b[201~",
            "{kind:?}"
        );
    }
}

/// Its submit would send what the person has already typed.
#[test]
fn a_prompt_of_control_characters_alone_is_refused() {
    for kind in AgentKind::ALL {
        let mut refused = Ok(());
        let inputs = input_of(kind, |agent| {
            refused = agent.queue_after_active_turn("\x1b\x07 \n");
            Ok(())
        });

        assert_eq!(refused, Err(AgentError::EmptyInput), "{kind:?}");
        assert_eq!(inputs.expect("the inputs").len(), 0, "{kind:?}");
    }
}

#[test]
fn a_prompt_is_in_no_debug_output() {
    for kind in AgentKind::ALL {
        let inputs = input_of(kind, |agent| agent.queue_after_active_turn("MARKER-7f3a"));

        let shown = format!("{inputs:?}");
        assert!(
            !shown.contains("MARKER") && !shown.contains("77, 65"),
            "{shown}"
        );
    }
}
```

The same controller with real programs in its pane:

Create `src/agent/controller/terminal/tests.rs`:

```rust
//! brain's controller with real programs in its pane.

use std::{path::Path, sync::Arc};

use avandar_tui_kit::agent::PaneTransport;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::{
    agent::{
        AgentController, AgentError, AgentKind, AgentTransport, create_agent_transport,
        pane::test_support::{start_command, wait_for_end, wait_for_text, wait_until},
    },
    workspace::{WorkspaceContext, WorkspaceId, WorkspaceName},
};

fn controller_of(transport: Box<dyn AgentTransport>) -> AgentController {
    let workspace = WorkspaceContext::new(
        Path::new("/workspaces/home"),
        WorkspaceId::parse("8ccd7c41-1b6e-4a3c-b91e-1b0117b77a2b").expect("workspace id"),
        WorkspaceName::parse("family").expect("workspace name"),
        Path::new("/workspaces/family"),
        "tester",
        Path::new("/workspaces"),
    )
    .expect("workspace context");
    AgentController::for_workspace_with_command(
        Arc::new(workspace),
        AgentKind::Claude,
        "claude".to_owned(),
        crate::actor::test_actor("tester"),
        transport,
    )
}

fn start(command: &str) -> PaneTransport {
    start_command(command, &[], Path::new("/"))
}

const fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn assert_takes_no_input(controller: &mut AgentController) {
    let refusals = [
        controller.forward_key(&key(KeyCode::Up)).map(drop),
        controller.forward_paste("late"),
        controller.submit_now(),
        controller.type_text("late"),
        controller.queue_after_active_turn("late"),
        controller.start_new_session(),
    ];
    for refusal in refusals {
        assert!(matches!(refusal, Err(AgentError::Transport(_))), "{refusal:?}");
    }
}

#[test]
fn input_without_a_running_agent_is_an_error() {
    let mut never_started = controller_of(create_agent_transport());
    assert_eq!(never_started.is_alive(), Ok(false));
    assert_takes_no_input(&mut never_started);
    assert_eq!(never_started.shutdown(), Ok(()));

    let program = start("true");
    wait_for_end(&program);
    let mut ended = controller_of(Box::new(program));
    assert_eq!(ended.is_alive(), Ok(false));
    assert_takes_no_input(&mut ended);
}

#[test]
fn a_key_has_the_bytes_the_program_asked_for() {
    let program =
        start("stty raw -echo; printf '\\033[?1hready'; dd bs=1 count=3 2>/dev/null | od -An -c");
    wait_for_text(&program, "ready");
    let mut controller = controller_of(Box::new(program));

    assert_eq!(controller.forward_key(&key(KeyCode::CapsLock)), Ok(false));
    assert_eq!(controller.forward_key(&key(KeyCode::Up)), Ok(true));

    let received = || -> String {
        let screen = controller.snapshot().expect("a snapshot");
        screen.split_whitespace().collect()
    };
    wait_until("the program shows the key", || received().ends_with("033OA"));
}

/// Far more than a terminal holds for a program that does not read.
fn long_prompt() -> String {
    "a prompt ".repeat(100_000)
}

/// The program reads one byte and ends, so most of the prompt never leaves.
#[test]
fn a_prompt_that_did_not_get_through_whole_is_reported_once() {
    let program =
        start("stty raw -echo; printf '\\033[?2004hready'; dd bs=1 count=1 >/dev/null 2>&1");
    wait_for_text(&program, "ready");
    let mut controller = controller_of(Box::new(program));

    controller
        .queue_after_active_turn(&long_prompt())
        .expect("a running program");

    let mut reported = Vec::new();
    wait_until("the prompt is reported", || {
        reported.extend(controller.take_error());
        reported.last() == Some(&AgentError::IncompleteText)
    });
    assert_eq!(controller.take_error(), None);
    let said: String = reported.iter().map(ToString::to_string).collect();
    assert!(!said.contains("a prompt"), "{said}");
}

/// A tab goes with its agent, and asks once more when that is gone.
#[test]
fn a_prompt_cut_by_the_end_is_known_after_the_shutdown() {
    let program = start("stty raw -echo; printf '\\033[?2004hready'; exec sleep 600");
    wait_for_text(&program, "ready");
    let mut controller = controller_of(Box::new(program));
    controller
        .queue_after_active_turn(&long_prompt())
        .expect("a running program");

    controller.shutdown().expect("the end of the program");

    let mut errors = std::iter::from_fn(|| controller.take_error());
    assert!(errors.any(|error| error == AgentError::IncompleteText));
}
```

- [ ] **Step 2: Watch them fail**

Run:

```sh
cargo test --profile fast-test --lib adapter_tests::input
```

Expected: FAIL to compile: `unresolved import `crate::agent::scripted_agent``.

- [ ] **Step 3: Put brain's transport on top of the toolkit's**

Replace all of `src/agent/pane.rs` with:

```rust
//! What an agent runs in.
//!
//! The toolkit owns the process, its terminal, its screen and its end. This
//! file says what brain puts in: a pane whose child gets the variables its
//! launch lists and no others, and the two colors an agent asks about. It also
//! writes brain's log lines, which hold counts and never a command, a value or
//! typed text.

use std::{error::Error, time::Duration};

use avandar_tui_kit::{
    agent::{
        AgentError as ToolkitError, AgentTransport as ToolkitTransport,
        LaunchSpec as ToolkitLaunch, PaneTransport,
    },
    pty::{Pane, PaneColors, PaneEnvironment, PaneSettings, PaneStatus, PtyError},
};
use ratatui::style::Color;

use super::{AgentError, reference::to_agent_error};

/// What brain's controller drives: the toolkit's transport, with what brain
/// needs to know about the pane inside it.
pub trait AgentTransport: ToolkitTransport {
    /// The pane, for drawing. Only a test's transport has none.
    fn pane(&self) -> Option<&Pane>;

    /// How many rows the agent's screen has.
    fn rows(&self) -> u16;

    /// What is known about the child. `None` before the first one. Never infer
    /// a refused resume from an ended child alone.
    fn exit_observation(&self) -> Option<PaneStatus>;

    /// Gives the agent what a person pasted, as one paste when it can take it
    /// that way. One that is still starting gets it when it is ready.
    fn forward_paste(&mut self, text: &str) -> Result<(), AgentError>;

    /// The oldest failed read or write that nobody has taken yet.
    fn take_error(&mut self) -> Option<AgentError>;
}

impl AgentTransport for PaneTransport {
    fn pane(&self) -> Option<&Pane> {
        Some(Self::pane(self))
    }

    fn rows(&self) -> u16 {
        Self::pane(self).size().height
    }

    fn exit_observation(&self) -> Option<PaneStatus> {
        Self::pane(self).status()
    }

    fn forward_paste(&mut self, text: &str) -> Result<(), AgentError> {
        self.pane_mut().write_paste(text).map_err(from_pane)
    }

    fn take_error(&mut self) -> Option<AgentError> {
        self.pane_mut().take_error().map(from_pane)
    }
}

/// A pane without a program, for one agent session.
#[must_use]
pub fn create_agent_transport() -> Box<dyn AgentTransport> {
    Box::new(create_pane_transport())
}

/// An agent asks its terminal for its two colors and waits for the answer.
/// brain does not know the real ones, so it says white on black.
fn create_pane_transport() -> PaneTransport {
    let mut settings = PaneSettings::default();
    settings.colors = PaneColors {
        foreground: Some(Color::Rgb(0xff, 0xff, 0xff)),
        background: Some(Color::Rgb(0, 0, 0)),
    };
    PaneTransport::new(Pane::new(settings), PaneEnvironment::cleared())
}

/// What went wrong, with the system's own words when there are any. The
/// toolkit's errors hold no command, no directory and no text.
pub(super) fn describe(error: &(dyn Error + 'static)) -> String {
    error
        .source()
        .map_or_else(|| error.to_string(), |source| format!("{error}: {source}"))
}

/// A pane's own error in brain's words.
#[expect(clippy::needless_pass_by_value, reason = "it is given to `map_err`")]
fn from_pane(error: PtyError) -> AgentError {
    AgentError::Transport(describe(&error))
}

/// Logs what `result` failed with and passes it on.
pub(super) fn report<T>(action: &str, result: Result<T, AgentError>) -> Result<T, AgentError> {
    result.inspect_err(|error| {
        crate::logging::log(format!("pty {action} failed error={error}"));
    })
}

/// Logs a start: the size, how many variables, and what became of it.
pub(super) fn log_start(
    transport: &dyn AgentTransport,
    launch: &ToolkitLaunch,
    started: &Result<(), ToolkitError>,
) {
    let Some(pane) = transport.pane() else {
        return;
    };
    let size = pane.size();
    let outcome = match started {
        Ok(()) => format!("pid={}", pane.child_pid().unwrap_or_default()),
        Err(error) => format!("failed error={}", to_agent_error(error)),
    };
    crate::logging::log(format!(
        "pty spawn rows={} cols={} env_keys={} {outcome}",
        size.height,
        size.width,
        launch.environment.values.len(),
    ));
}

/// Logs how a child ended that is known to be gone.
pub(super) fn log_end(transport: &dyn AgentTransport, elapsed: Duration) {
    if let Some(PaneStatus::Exited(exit)) = transport.pane().and_then(Pane::status) {
        crate::logging::log(format!(
            "pty child exited code={:?} signal={:?} elapsed_ms={}",
            exit.code,
            exit.signal,
            elapsed.as_millis()
        ));
    }
}

#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod tests;
```

In `src/agent/reference.rs`, replace:

```rust
    AgentAdapter as _, AgentError as ToolkitError, AgentIntent, LaunchCommand, LaunchRequest,
    LaunchSpec, PasteMode, SessionId, SessionPlan as ToolkitPlan, build_launch_spec, quote_for_sh,
};

use super::{
    AgentAction, AgentError, AgentKind, AgentSession, InputSequence, SessionPlan, registry,
};

/// What is written to an agent's terminal for `action`.
///
/// Text always goes in as a marked paste: brain sends none before the agent has
/// said that it is ready.
pub(super) fn input_for(
    kind: AgentKind,
    action: AgentAction<'_>,
) -> Result<InputSequence, AgentError> {
    let intent = match action {
        AgentAction::TypeText(text) => AgentIntent::TypeText(text),
        AgentAction::SubmitNow => AgentIntent::Submit,
        AgentAction::FollowUpAfterActiveTurn(text) => AgentIntent::SendPrompt(text),
        AgentAction::StartNewSession => AgentIntent::StartNewSession,
    };
    registry::adapter(kind)
        .input_for(intent, PasteMode::Bracketed)
        .map_err(|error| to_agent_error(&error))
}
```

with:

```rust
    AgentError as ToolkitError, LaunchCommand, LaunchRequest, LaunchSpec, SessionId,
    SessionPlan as ToolkitPlan, build_launch_spec, quote_for_sh,
};

use super::{AgentError, AgentKind, AgentSession, SessionPlan, pane::describe, registry};
```

In `src/agent/reference.rs`, replace:

```rust
fn to_agent_error(error: &ToolkitError) -> AgentError {
    match error {
        ToolkitError::EmptyText => AgentError::EmptyInput,
```

with:

```rust
pub(super) fn to_agent_error(error: &ToolkitError) -> AgentError {
    match error {
        ToolkitError::EmptyText => AgentError::EmptyInput,
        ToolkitError::Transport { source, .. } => AgentError::Transport(describe(source.as_ref())),
        ToolkitError::NotRunning
        | ToolkitError::NotReady
        | ToolkitError::AlreadyRunning
        | ToolkitError::CleanupPending => AgentError::Transport(error.to_string()),
```

In `src/agent/reference.rs`, replace:

```rust
        other => AgentError::Frontend(other.to_string()),
    }
}
```

with:

```rust
        other => AgentError::Frontend(other.to_string()),
    }
}

/// [`to_agent_error`] for `map_err`.
#[expect(clippy::needless_pass_by_value, reason = "it is given to `map_err`")]
pub(super) fn from_toolkit(error: ToolkitError) -> AgentError {
    to_agent_error(&error)
}
```

In `src/agent/frontend.rs`, replace:

```rust
        AgentObservationResult, AgentSession, CompletionStrategy, HookMetadata, InputSequence,
        SessionPlan,
```

with:

```rust
        AgentObservationResult, AgentSession, CompletionStrategy, HookMetadata, SessionPlan,
```

In `src/agent/frontend.rs`, delete:

```rust

/// Frontend-neutral input intent translated atomically by one adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AgentAction<'a> {
    /// Type literal text without submitting it.
    TypeText(&'a str),
    /// Submit the text already present in the frontend composer.
    SubmitNow,
    /// Send a follow-up using the frontend's native busy-turn behavior.
    FollowUpAfterActiveTurn(&'a str),
    /// Begin a fresh conversation through the frontend's own command surface.
    StartNewSession,
}
```

In `src/agent/frontend.rs`, delete:

```rust
    /// Translate one semantic input action into an atomic terminal sequence. The
    /// toolkit knows each agent's keys, so only a test double says its own.
    fn input_for(&self, action: AgentAction<'_>) -> Result<InputSequence, AgentError> {
        super::reference::input_for(self.kind(), action)
    }

```

In `src/agent/mod.rs`, replace:

```rust
    /// A transport could not start or communicate with its child process.
    Transport(String),
```

with:

```rust
    /// A transport could not start or communicate with its child process.
    Transport(String),
    /// Text for the agent was written in part, or not at all.
    IncompleteText,
```

In `src/agent/mod.rs`, replace:

```rust
            Self::Transport(message) => write!(formatter, "transport error: {message}"),
```

with:

```rust
            Self::Transport(message) => write!(formatter, "transport error: {message}"),
            Self::IncompleteText => {
                formatter.write_str("the agent did not get all of the text")
            }
```

In `src/agent/mod.rs`, replace:

```rust
mod instructions;
```

with:

```rust
mod instructions;
#[cfg(test)]
#[path = "../../tests/support/scripted_agent.rs"]
pub(crate) mod scripted_agent;
```

In `src/agent/mod.rs`, replace:

```rust
pub use controller::{AgentController, AgentTransport};
```

with:

```rust
pub use controller::AgentController;
```

In `src/agent/mod.rs`, replace:

```rust
pub use pane::{create_agent_pane, create_pane_from_command};
```

with:

```rust
pub use pane::{AgentTransport, create_agent_transport};
```

In `src/agent/mod.rs`, replace:

```rust
pub(crate) use frontend::{AgentAction, AgentFrontend};
```

with:

```rust
pub(crate) use frontend::AgentFrontend;
```

- [ ] **Step 4: Put the toolkit's controller inside brain's**

Create `src/agent/controller/terminal.rs`:

```rust
//! What goes to a running agent's terminal, and what comes back.

use std::time::Instant;

use avandar_tui_kit::{
    agent::{AgentStatus, AgentTransport as _, SendOutcome},
    pty::{Pane, PaneModes, PaneStatus, key_to_bytes},
};
use crossterm::event::KeyEvent;

use super::AgentController;
use crate::agent::{
    AgentError,
    pane::report,
    reference::from_toolkit,
};

/// Input. Each method shows the live screen first, so a person sees what was
/// sent.
impl AgentController {
    /// Whether the agent takes text now. One that was just started may still ask
    /// for marked pastes, and text sent before that can be lost.
    #[must_use]
    pub fn takes_text(&self) -> bool {
        self.agent.paste_mode(Instant::now()).is_some()
    }

    /// Type literal text into the active agent without submitting it.
    ///
    /// # Errors
    ///
    /// Returns an error when the agent takes no text now or the transport cannot
    /// deliver it. Nothing was typed then.
    pub fn type_text(&mut self, text: &str) -> Result<(), AgentError> {
        let sent = self.agent.type_text(text, Instant::now());
        report("send", sent.map(drop).map_err(from_toolkit))
    }

    /// Forward a key that is not a semantic submit. `false` when the key has no
    /// bytes in a terminal.
    ///
    /// # Errors
    ///
    /// Returns an error when the transport cannot deliver the key.
    pub fn forward_key(&mut self, key: &KeyEvent) -> Result<bool, AgentError> {
        let Some(bytes) = key_to_bytes(key, self.modes()) else {
            return Ok(false);
        };
        let sent = self.agent.forward_input(bytes);
        report("key", sent.map(|()| true).map_err(from_toolkit))
    }

    /// Forward pasted text as one paste, so its line breaks submit nothing. One
    /// for an agent that is still starting waits until it is ready.
    ///
    /// # Errors
    ///
    /// Returns an error when the transport cannot deliver the text.
    pub fn forward_paste(&mut self, text: &str) -> Result<(), AgentError> {
        let sent = self.agent.transport_mut().forward_paste(text);
        report("paste", sent)
    }

    /// Immediately submit the active agent input.
    ///
    /// # Errors
    ///
    /// Returns an error when the transport cannot deliver the frontend input.
    pub fn submit_now(&mut self) -> Result<(), AgentError> {
        report("send", self.agent.submit().map(drop).map_err(from_toolkit))
    }

    /// Queue non-blank text after the frontend's active turn.
    ///
    /// # Errors
    ///
    /// Returns [`AgentError::EmptyInput`] for blank text or an error when the
    /// agent takes no text now or the transport cannot deliver it. Nothing was
    /// sent then.
    pub fn queue_after_active_turn(&mut self, text: &str) -> Result<(), AgentError> {
        let sent = self.agent.send_prompt(text, Instant::now());
        report("send", sent.map_err(from_toolkit))?;
        crate::logging::log(format!("agent follow-up queued: {} bytes", text.len()));
        Ok(())
    }

    /// Request a new session through the selected frontend.
    ///
    /// # Errors
    ///
    /// Returns an error when the agent takes no text now or the transport cannot
    /// deliver the frontend input.
    pub fn start_new_session(&mut self) -> Result<(), AgentError> {
        let frontend = self.frontend.kind().as_str();
        let sent = self.agent.start_new_session(Instant::now());
        report("send", sent.map_err(from_toolkit))?;
        crate::logging::log(format!("agent start_new_session ok frontend={frontend}"));
        Ok(())
    }

    /// The oldest failed read or write that nobody has taken yet. After the last of
    /// them comes [`AgentError::IncompleteText`], when text did not get to the agent
    /// whole. That text is never sent again: the agent may have a part of it.
    pub fn take_error(&mut self) -> Option<AgentError> {
        if let Some(error) = self.agent.transport_mut().take_error() {
            crate::logging::log(format!("pty transfer failed error={error}"));
            return Some(error);
        }
        let is_all_written = self
            .agent
            .take_send_results()
            .iter()
            .all(|result| result.outcome == SendOutcome::Written);
        (!is_all_written).then(|| {
            crate::logging::log("agent text incomplete");
            AgentError::IncompleteText
        })
    }

    fn modes(&self) -> PaneModes {
        self.agent
            .transport()
            .pane()
            .map_or_else(PaneModes::default, Pane::modes)
    }
}

/// The screen and the child.
impl AgentController {
    /// Snapshot the transport's visible output.
    pub fn snapshot(&self) -> Result<String, AgentError> {
        Ok(self.agent.transport().snapshot())
    }

    /// Whether the selected frontend child is running, or may be.
    pub fn is_alive(&self) -> Result<bool, AgentError> {
        Ok(matches!(
            self.agent.status(),
            AgentStatus::Running | AgentStatus::Unknown
        ))
    }

    /// What the underlying transport knows about its child.
    #[must_use]
    pub fn exit_observation(&self) -> Option<PaneStatus> {
        self.agent.transport().exit_observation()
    }

    /// The pane to draw, for an interactive transport.
    pub fn terminal_screen(&self) -> Result<Option<&Pane>, AgentError> {
        Ok(self.agent.transport().pane())
    }

    /// Resize the interactive transport.
    ///
    /// # Errors
    ///
    /// Returns an error when the terminal rejects the size.
    pub fn resize(&mut self, rows: u16, cols: u16) -> Result<(), AgentError> {
        let resized = self.agent.transport_mut().resize(rows, cols);
        report("resize", resized.map_err(from_toolkit))
    }

    /// Scroll the interactive transport up.
    pub fn scroll_up(&mut self, rows: usize) -> Result<(), AgentError> {
        self.agent.transport_mut().scroll_by(-to_row_count(rows));
        Ok(())
    }

    /// Scroll the interactive transport down.
    pub fn scroll_down(&mut self, rows: usize) -> Result<(), AgentError> {
        self.agent.transport_mut().scroll_by(to_row_count(rows));
        Ok(())
    }

    /// Current interactive terminal row count.
    pub fn terminal_rows(&self) -> Result<u16, AgentError> {
        Ok(self.agent.transport().rows())
    }
}

fn to_row_count(rows: usize) -> i32 {
    i32::try_from(rows).unwrap_or(i32::MAX)
}

#[cfg(test)]
mod tests;
```

In `src/agent/controller/mod.rs`, replace:

```rust
pub(crate) mod readiness;
```

with:

```rust
pub(crate) mod readiness;
mod terminal;
```

In `src/agent/controller/mod.rs`, replace:

```rust
use avandar_tui_kit::pty::{Pane, PaneModes, PaneStatus, key_to_bytes, paste_to_bytes};
use crossterm::event::KeyEvent;
```

with:

```rust
use avandar_tui_kit::agent::AgentController as ToolkitController;
```

In `src/agent/controller/mod.rs`, replace:

```rust
        AgentAction, AgentError, AgentFrontend, AgentObservationError, AgentObservationRequest,
        AgentObservationResult, AgentSession, CompletionStrategy, InputSequence, LaunchRequest,
        LaunchSpec,
```

with:

```rust
        AgentError, AgentFrontend, AgentObservationError, AgentObservationRequest,
        AgentObservationResult, AgentSession, AgentTransport, CompletionStrategy, LaunchRequest,
        LaunchSpec, pane::log_end, reference::from_toolkit, registry,
```

In `src/agent/controller/mod.rs`, replace:

```rust
/// Transport implementation owned by a live agent panel.
pub trait AgentTransport: Send {
    /// Start a child from a complete frontend launch spec.
    fn spawn(&mut self, spec: &LaunchSpec) -> Result<(), AgentError>;

    /// Deliver an input sequence to the active frontend.
    fn send(&mut self, input: InputSequence) -> Result<(), AgentError>;

    /// Return the transport's current visible output.
    fn snapshot(&self) -> String;

    /// Whether the frontend child is still running.
    fn is_alive(&self) -> bool;

    /// What is known about the child. `None` before the first one. Never infer
    /// refusal or clean exit from `is_alive() == false` alone.
    fn exit_observation(&self) -> Option<PaneStatus> {
        Some(if self.is_alive() {
            PaneStatus::Running
        } else {
            PaneStatus::Unknown
        })
    }

    /// Deliver a key the way the child expects it now. `false` when the key has
    /// no bytes.
    fn forward_key(&mut self, key: &KeyEvent) -> Result<bool, AgentError> {
        let Some(bytes) = key_to_bytes(key, PaneModes::default()) else {
            return Ok(false);
        };
        self.send(InputSequence::from_keys(bytes)).map(|()| true)
    }

    /// Deliver a paste as one piece when the child can take it that way.
    fn forward_paste(&mut self, text: &str) -> Result<(), AgentError> {
        self.send(InputSequence::from_keys(paste_to_bytes(
            text,
            PaneModes::default(),
        )))
    }

    /// The oldest failed read or write that nobody has taken yet.
    fn take_error(&mut self) -> Option<AgentError> {
        None
    }

    /// End the active frontend child and confirm that the exact child exited.
    fn shutdown(&mut self) -> Result<(), AgentError>;

    /// The pane to draw, for transports that have one.
    fn terminal_screen(&self) -> Option<&Pane> {
        None
    }

    /// Resize an interactive terminal transport.
    fn resize(&mut self, _rows: u16, _cols: u16) {}

    /// Scroll an interactive terminal transport up through retained output.
    fn scroll_up(&mut self, _rows: usize) {}

    /// Scroll an interactive terminal transport down toward live output.
    fn scroll_down(&mut self, _rows: usize) {}

    /// Snap an interactive terminal transport to its live output.
    fn scroll_to_bottom(&mut self) {}

    /// Current interactive terminal row count.
    fn terminal_rows(&self) -> u16 {
        0
    }

    /// OS process ID of the active frontend child, when known.
    fn child_pid(&self) -> Option<u32> {
        None
    }
}

/// Frontend-neutral semantic control of one live agent.
```

with:

```rust
/// Frontend-neutral semantic control of one live agent.
///
/// The toolkit's controller runs the agent and types into it. This one adds
/// what brain asks around it: the workspace and actor it is bound to, the
/// checked launch, the bundle of a running child, and what can be observed.
```

In `src/agent/controller/mod.rs`, replace:

```rust
    transport: Box<dyn AgentTransport>,
```

with:

```rust
    agent: ToolkitController<Box<dyn AgentTransport>>,
```

In `src/agent/controller/mod.rs`, replace:

```rust
    ) -> Self {
        Self {
```

with:

```rust
    ) -> Self {
        let adapter = Arc::clone(registry::adapter(frontend.kind()));
        Self {
```

In `src/agent/controller/mod.rs`, replace:

```rust
            frontend,
            transport,
```

with:

```rust
            frontend,
            agent: ToolkitController::new(adapter, transport),
```

In `src/agent/controller/mod.rs`, replace:

```rust
    ) -> Result<(), AgentError> {
        preparation::Preparation::spawn(
```

with:

```rust
    ) -> Result<(), AgentError> {
        self.shutdown = false;
        preparation::Preparation::spawn(
```

In `src/agent/controller/mod.rs`, replace:

```rust
            &mut *self.transport,
```

with:

```rust
            &mut self.agent,
```

In `src/agent/controller/mod.rs`, replace:

```rust
    /// Build a frontend launch spec and start it through the transport.
```

with:

```rust
    /// Build a frontend launch spec and start it. Returns what was started, with
    /// brain's records about it.
```

In `src/agent/controller/mod.rs`, replace:

```rust
    pub fn launch(&mut self, request: &LaunchRequest) -> Result<(), AgentError> {
```

with:

```rust
    pub fn launch(&mut self, request: &LaunchRequest) -> Result<LaunchSpec, AgentError> {
```

In `src/agent/controller/mod.rs`, replace:

```rust
        let result = (|| -> Result<(), AgentError> {
            let prepared = self.prepare_launch(request)?;
            self.spawn_prepared(prepared)
        })();
        let elapsed_ms = started.elapsed().as_millis();
        match &result {
            Ok(()) => crate::logging::log(format!(
```

with:

```rust
        let result = self.prepare_launch(request).and_then(|prepared| {
            let spec = prepared.spec.clone();
            self.spawn_prepared(prepared).map(|()| spec)
        });
        let elapsed_ms = started.elapsed().as_millis();
        match &result {
            Ok(_) => crate::logging::log(format!(
```

In `src/agent/controller/mod.rs`, delete:

```rust
            )),
        }
        result
    }

    /// Type literal text into the active agent without submitting it.
    ///
    /// # Errors
    ///
    /// Returns an error when the transport cannot deliver the text.
    pub fn type_text(&mut self, text: &str) -> Result<(), AgentError> {
        self.transport
            .send(self.frontend.input_for(AgentAction::TypeText(text))?)
    }

    /// Forward a key that is not a semantic submit. `false` when the key has no
    /// bytes in a terminal.
    ///
    /// # Errors
    ///
    /// Returns an error when the transport cannot deliver the key.
    pub fn forward_key(&mut self, key: &KeyEvent) -> Result<bool, AgentError> {
        self.transport.forward_key(key)
    }

    /// Forward pasted text as one paste, so its line breaks submit nothing.
    ///
    /// # Errors
    ///
    /// Returns an error when the transport cannot deliver the text.
    pub fn forward_paste(&mut self, text: &str) -> Result<(), AgentError> {
        self.transport.forward_paste(text)
    }

    /// The oldest failed read or write that nobody has taken yet.
    pub fn take_error(&mut self) -> Option<AgentError> {
        self.transport.take_error()
    }

    /// Immediately submit the active agent input.
    ///
    /// # Errors
    ///
    /// Returns an error when the transport cannot deliver the frontend input.
    pub fn submit_now(&mut self) -> Result<(), AgentError> {
        self.transport
            .send(self.frontend.input_for(AgentAction::SubmitNow)?)
    }

    /// Queue non-blank text after the frontend's active turn.
    ///
    /// # Errors
    ///
    /// Returns [`AgentError::EmptyInput`] for blank text or an error when the
    /// transport cannot deliver the frontend input.
    pub fn queue_after_active_turn(&mut self, text: &str) -> Result<(), AgentError> {
        if text.trim().is_empty() {
            return Err(AgentError::EmptyInput);
        }
        let sequence = self
            .frontend
            .input_for(AgentAction::FollowUpAfterActiveTurn(text))?;
        let writes = sequence.writes();
        let byte_count: usize = writes.iter().map(|write| write.bytes.len()).sum();
        crate::logging::log(format!(
            "agent follow-up delivery: {byte_count} bytes in {} write(s)",
            writes.len(),
        ));
        self.transport.send(sequence)
    }

    /// Request a new session through the selected frontend.
    ///
    /// # Errors
    ///
    /// Returns an error when the transport cannot deliver the frontend input.
    pub fn start_new_session(&mut self) -> Result<(), AgentError> {
        let frontend = self.frontend.kind().as_str();
        let result = self
            .frontend
            .input_for(AgentAction::StartNewSession)
            .and_then(|input| self.transport.send(input));
        match &result {
            Ok(()) => {
                crate::logging::log(format!("agent start_new_session ok frontend={frontend}"));
            }
            Err(error) => crate::logging::log(format!(
                "agent start_new_session failed frontend={frontend} error={error}"
```

In `src/agent/controller/mod.rs`, delete:

```rust
    /// Snapshot the transport's visible output.
    pub fn snapshot(&self) -> Result<String, AgentError> {
        Ok(self.transport.snapshot())
    }

    /// Whether the selected frontend child is still running.
    pub fn is_alive(&self) -> Result<bool, AgentError> {
        Ok(self.transport.is_alive())
    }

    /// What the underlying transport knows about its child.
    #[must_use]
    pub fn exit_observation(&self) -> Option<PaneStatus> {
        self.transport.exit_observation()
    }

```

In `src/agent/controller/mod.rs`, replace:

```rust
        let transport_result = self.transport.shutdown();
        let elapsed_ms = started.elapsed().as_millis();
        match &transport_result {
            Ok(()) => crate::logging::log(format!(
                "agent shutdown ok frontend={frontend} elapsed_ms={elapsed_ms}"
            )),
```

with:

```rust
        let transport_result = self.agent.shutdown().map_err(from_toolkit);
        let elapsed_ms = started.elapsed().as_millis();
        match &transport_result {
            Ok(()) => {
                log_end(self.agent.transport().as_ref(), started.elapsed());
                crate::logging::log(format!(
                    "agent shutdown ok frontend={frontend} elapsed_ms={elapsed_ms}"
                ));
            }
```

In `src/agent/controller/mod.rs`, replace:

```rust
        if let Err(error) = transport_result {
            if let Some(bundle) = self.active_bundle.as_mut() {
                bundle.mark_cleanup_pending();
            }
            return Err(error);
        }
        if let Some(error) = revoke_err {
```

with:

```rust
        if let Err(error) = transport_result.and_then(|()| revoke_err.map_or(Ok(()), Err)) {
```

In `src/agent/controller/mod.rs`, delete:

```rust

    /// The pane to draw, for an interactive transport.
    pub fn terminal_screen(&self) -> Result<Option<&Pane>, AgentError> {
        Ok(self.transport.terminal_screen())
    }

    /// Resize the interactive transport.
    pub fn resize(&mut self, rows: u16, cols: u16) -> Result<(), AgentError> {
        self.transport.resize(rows, cols);
        Ok(())
    }

    /// Scroll the interactive transport up.
    pub fn scroll_up(&mut self, rows: usize) -> Result<(), AgentError> {
        self.transport.scroll_up(rows);
        Ok(())
    }

    /// Scroll the interactive transport down.
    pub fn scroll_down(&mut self, rows: usize) -> Result<(), AgentError> {
        self.transport.scroll_down(rows);
        Ok(())
    }

    /// Snap the interactive transport to live output.
    pub fn scroll_to_bottom(&mut self) -> Result<(), AgentError> {
        self.transport.scroll_to_bottom();
        Ok(())
    }

    /// Current interactive terminal row count.
    pub fn terminal_rows(&self) -> Result<u16, AgentError> {
        Ok(self.transport.terminal_rows())
    }
```

In `src/agent/controller/preparation.rs`, replace:

```rust
    sync::Arc,
};
```

with:

```rust
    sync::Arc,
    time::Instant,
};

use avandar_tui_kit::agent::{AgentController as ToolkitController, AgentTransport as _};
```

In `src/agent/controller/preparation.rs`, replace:

```rust
        preflight::files::{VerifiedInputs, verify_workspace_files},
```

with:

```rust
        pane::log_start,
        preflight::files::{VerifiedInputs, verify_workspace_files},
        reference::from_toolkit,
```

In `src/agent/controller/preparation.rs`, replace:

```rust
/// Validated, single-use launch state ready to hand to `AgentTransport::spawn`.
```

with:

```rust
/// Validated, single-use launch state ready to hand to the toolkit's controller.
```

In `src/agent/controller/preparation.rs`, replace:

```rust
    /// recording bundle ownership before and after `transport.spawn`, and
```

with:

```rust
    /// recording bundle ownership before and after the start, and
```

In `src/agent/controller/preparation.rs`, replace:

```rust
        transport: &mut dyn AgentTransport,
```

with:

```rust
        agent: &mut ToolkitController<Box<dyn AgentTransport>>,
```

In `src/agent/controller/preparation.rs`, replace:

```rust
        // and immediately before `transport.spawn`.
```

with:

```rust
        // and immediately before the start.
```

In `src/agent/controller/preparation.rs`, replace:

```rust
        if let Err(spawn_error) = transport.spawn(&prepared.spec) {
            let rollback = frontend.rollback_launch(&prepared.prepared_request);
            if let Some(bundle) = prepared.bundle.take() {
                let _ = bundle.revoke_grant();
                let _ = bundle.cleanup_before_spawn();
```

with:

```rust
        let started = agent.spawn(&prepared.spec.launch, Instant::now());
        log_start(agent.transport().as_ref(), &prepared.spec.launch, &started);
        if let Err(spawn_error) = started.map_err(from_toolkit) {
            let rollback = frontend.rollback_launch(&prepared.prepared_request);
            if let Some(mut bundle) = prepared.bundle.take() {
                let _ = bundle.revoke_grant();
                if agent.has_pending_cleanup() {
                    // Something that had begun may still run, so its bundle and
                    // lock stay until `shutdown()` confirms the end.
                    bundle.mark_cleanup_pending();
                    *active_bundle = Some(bundle);
                } else {
                    let _ = bundle.cleanup_before_spawn();
                }
```

In `src/agent/controller/preparation.rs`, replace:

```rust
            if transport.shutdown().is_ok() {
```

with:

```rust
            if agent.shutdown().is_ok() {
```

In `src/agent/controller/preparation.rs`, replace:

```rust
                let _ = bundle.mark_spawned(transport.child_pid());
```

with:

```rust
                let _ = bundle.mark_spawned(agent.transport().child_pid());
```

In `src/agent/controller/preparation.rs`, replace:

```rust
            && let Err(mark_err) = bundle.mark_spawned(transport.child_pid())
```

with:

```rust
            && let Err(mark_err) = bundle.mark_spawned(agent.transport().child_pid())
```

- [ ] **Step 5: Follow the new names in the shell**

The toolkit's controller shows the live screen before it writes, so Enter has
nothing to scroll.

In `src/tui/app_brain/receiver/launch/mod.rs`, replace:

```rust
use crate::agent::{AgentController, HookMetadata, create_agent_pane};
```

with:

```rust
use crate::agent::{AgentController, HookMetadata, create_agent_transport};
```

In `src/tui/app_brain/receiver/launch/mod.rs`, replace:

```rust
    Box::new(create_agent_pane())
```

with:

```rust
    create_agent_transport()
```

In `src/tui/app_brain/receiver/launch/mod.rs`, replace:

```rust
        .unwrap_or_else(|| Box::new(create_agent_pane()))
```

with:

```rust
        .unwrap_or_else(create_agent_transport)
```

In `src/tui/app_manual_session/launch.rs`, replace:

```rust
    Box::new(crate::agent::create_agent_pane())
```

with:

```rust
    crate::agent::create_agent_transport()
```

In `src/tui/app_skill_session/lifecycle.rs`, replace:

```rust
use crate::agent::{AgentSession, HookMetadata, LaunchRequest, SessionPlan, create_agent_pane};
```

with:

```rust
use crate::agent::{
    AgentSession, HookMetadata, LaunchRequest, SessionPlan, create_agent_transport,
};
```

In `src/tui/app_skill_session/lifecycle.rs`, replace:

```rust
fn session_transport(_app: &mut App) -> Box<dyn crate::agent::AgentTransport> {
    Box::new(create_agent_pane())
```

with:

```rust
fn session_transport(_app: &mut App) -> Box<dyn crate::agent::AgentTransport> {
    create_agent_transport()
```

In `src/tui/app_skill_session/lifecycle.rs`, replace:

```rust
    }
    Box::new(create_agent_pane())
```

with:

```rust
    }
    create_agent_transport()
```

In `src/tui/handlers/input.rs`, replace:

```rust
            Self::Key(_) if self.starts_turn() => {
                let _ = controller.scroll_to_bottom();
                controller.submit_now()
            }
```

with:

```rust
            Self::Key(_) if self.starts_turn() => controller.submit_now(),
```

- [ ] **Step 6: Let the tests' fakes play an agent**

Every fake keeps its methods and changes its trait. The last line removes the test
of brain's own key strings, which the toolkit has now.

Run:

```sh
git grep -lE 'impl (crate::agent::)?AgentTransport for' -- src tests |
  grep -v -e src/agent/pane.rs -e tests/support/scripted_agent.rs > target/fakes
xargs perl -pi -e 's/impl (?:crate::agent::)?AgentTransport for/impl ScriptedAgent for/' < target/fakes
names="$(xargs sed -nE 's/.*impl ScriptedAgent for ([A-Za-z]+).*/\1/p' < target/fakes | sort -u | paste -s -d '|' -)"
git grep -l 'Box::new(' -- 'src/*.rs' 'tests/*.rs' |
  xargs perl -pi -e "s/Box::new\(((?:super::)?(?:$names)\b)/ScriptedTransport::create(\$1/g"
git grep -l 'Box::new(' -- 'src/*.rs' 'tests/*.rs' |
  xargs perl -pi -e 's/Box::new\(((?:\w+_)?transport2?(?:\.clone\(\))?)\)/ScriptedTransport::create($1)/g'
perl -pi -e 's/ \xE2\x80\x94 the pacing/: the pacing/' src/agent/adapter_tests/contract.rs
perl -0pi -e 's/#\[test\]\nfn adapters_translate_submit_queue_and_new_session_input\(\) \{\n.*?\n\}\n\n?//s' src/agent/adapter_tests.rs
git grep -nE 'impl (crate::agent::)?AgentTransport for' -- src tests | grep -v '^src/agent/pane.rs' | wc -l
```

Expected: `0`. A fake that came to brain after this plan is changed with the
others.

The rest are imports, and the places where a test meant something else:

- An agent that a test hands to brain while it runs says so with
  `starts_running`.
- A second start needs a shutdown in between.
- The toolkit cleans up by itself after a start that failed. A test's `shutdown`
  is what brain asks for after that.
- An agent that ended without a trace is `Lost`. `Unknown` counts as running.

In `src/agent/adapter_tests.rs`, replace:

```rust
        AccessPolicy, AgentAction, AgentFrontend, AgentSession, ClaudeFrontend, CodexFrontend,
```

with:

```rust
        AccessPolicy, AgentFrontend, AgentSession, ClaudeFrontend, CodexFrontend,
```

In `src/agent/adapter_tests.rs`, delete:

```rust
        input_test_support::paste_then_key,
```

In `src/agent/adapter_tests/contract.rs`, replace:

```rust
        AgentObservationPhase, AgentObservationRequest, AgentObservationResult, AgentTransport,
        LaunchSpec, OpenCodeFrontend, PiFrontend, SessionScope, SessionStore,
        input_test_support::to_bytes,
```

with:

```rust
        AgentObservationPhase, AgentObservationRequest, AgentObservationResult, LaunchSpec,
        OpenCodeFrontend, PiFrontend, SessionScope, SessionStore,
        scripted_agent::{ScriptedAgent, ScriptedTransport},
```

In `src/agent/adapter_tests/contract.rs`, replace:

```rust
    kind: AgentKind,
```

with:

```rust
    pub(super) kind: AgentKind,
```

In `src/agent/adapter_tests/contract.rs`, delete:

```rust
    submit: &'static [u8],
    busy_turn_follow_up: &'static [u8],
    new_session: &'static [u8],
```

In `src/agent/adapter_tests/contract.rs`, replace:

```rust
            frontend: claude_frontend,
            submit: b"\r",
            busy_turn_follow_up: b"\x1b[200~follow\x1b[201~\r",
            new_session: b"/new\r",
```

with:

```rust
            frontend: claude_frontend,
```

In `src/agent/adapter_tests/contract.rs`, delete:

```rust
            submit: b"\r",
            busy_turn_follow_up: b"\x1b[200~follow\x1b[201~\t",
            new_session: b"/new\t",
```

In `src/agent/adapter_tests/contract.rs`, replace:

```rust
            frontend: opencode_frontend,
            submit: b"\r",
            busy_turn_follow_up: b"\x1b[200~follow\x1b[201~\r",
            new_session: b"/new\r",
```

with:

```rust
            frontend: opencode_frontend,
```

In `src/agent/adapter_tests/contract.rs`, delete:

```rust
            submit: b"\r",
            // Alt+Enter, as the CSI u sequence pi decodes whether or not its
            // kitty keyboard protocol is active.
            busy_turn_follow_up: b"\x1b[200~follow\x1b[201~\x1b[13;3u",
            new_session: b"/new\r",
```

In `src/agent/adapter_tests/contract.rs`, delete:

```rust
        assert_eq!(
            frontend.input_for(AgentAction::SubmitNow),
            Ok(InputSequence::from_keys(case.submit)),
            "{} submit",
            case.label
        );
        let follow_up = frontend
            .input_for(AgentAction::FollowUpAfterActiveTurn("follow"))
            .expect("busy-turn follow-up");
        assert_eq!(
            to_bytes(&follow_up),
            case.busy_turn_follow_up.to_vec(),
            "{} busy-turn follow-up",
            case.label
        );
        // Only Claude was measured losing the submit when the key shares the
        // paste's write; Codex and OpenCode submitted either way. Every
        // frontend is paced anyway: the pacing costs one injected follow-up
        // 400ms, and which frontends have the flaw is a fact about their
        // current builds, not something to re-derive after each upgrade.
        assert_eq!(
            follow_up.writes().len(),
            2,
            "{} must submit a follow-up in its own write",
            case.label
        );
        assert!(
            follow_up.writes()[1].settle > std::time::Duration::ZERO,
            "{} must let the paste land before the submit key",
            case.label
        );
        let new_session = frontend
            .input_for(AgentAction::StartNewSession)
            .expect("new session");
        assert_eq!(
            to_bytes(&new_session),
            case.new_session.to_vec(),
            "{} new session",
            case.label
        );
        if case.kind == AgentKind::OpenCode {
            assert_eq!(
                new_session.writes().len(),
                2,
                "OpenCode must pace /new and submit in separate writes so autocomplete settles"
            );
            assert_eq!(new_session.writes()[0].bytes, b"/new");
            assert_eq!(new_session.writes()[1].bytes, b"\r");
            assert!(
                new_session.writes()[1].settle > std::time::Duration::ZERO,
                "OpenCode must settle between /new and Enter"
            );
        } else {
            assert_eq!(
                new_session,
                InputSequence::from_keys(case.new_session),
                "{} new session single write",
                case.label
            );
        }
```

In `src/agent/input_test_support.rs`, replace:

```rust
//! What a test double makes of an input.
//!
//! A double stands in for an agent's terminal, so it reads a paste the way a
//! real one does and compares what was said, not how it was framed or timed.

use avandar_tui_kit::agent::{DEFAULT_SUBMIT_SETTLE, PasteMode};

use super::InputSequence;

/// `text` as one paste.
pub(crate) fn paste(text: &str) -> InputSequence {
    InputSequence::from_text(text, PasteMode::Bracketed)
}

/// `text` as one paste, and then `key` as its own later write.
pub(crate) fn paste_then_key(text: &str, key: &[u8]) -> InputSequence {
    paste(text).then_key(key, DEFAULT_SUBMIT_SETTLE)
}
```

with:

```rust
//! What a test's agent makes of an input.
//!
//! It stands in for an agent's terminal, so it reads a paste the way a real one
//! does and compares what was said, not how it was framed or timed.

use super::InputSequence;
```

In `src/agent/pane/test_support.rs`, replace:

```rust
use avandar_tui_kit::pty::{Pane, PaneStatus};

use super::create_pane_from_command;
```

with:

```rust
use avandar_tui_kit::{
    agent::{AgentTransport as _, LaunchCommand, LaunchSpec as ToolkitLaunch, PaneTransport},
    pty::PaneStatus,
};

use super::create_pane_transport;

/// A pane that runs `command` with `/bin/sh -c`, in `directory`.
pub(crate) fn start_command(
    command: &str,
    environment: &[(String, String)],
    directory: &Path,
) -> PaneTransport {
    let shell = LaunchCommand::Shell {
        shell: "/bin/sh".into(),
        shell_arguments: vec!["-c".to_owned()],
        line: command.to_owned(),
    };
    let mut launch = ToolkitLaunch::new(shell, directory);
    launch.environment.values = environment.to_vec();
    let mut transport = create_pane_transport();
    transport.spawn(&launch).expect("start a program");
    transport
}
```

In `src/agent/pane/test_support.rs`, replace:

```rust
    let pane = create_pane_from_command(command, &[], Path::new("/")).expect("start a program");
    wait_until("the program ends", || {
        matches!(pane.status(), Some(PaneStatus::Exited(_)))
    });
    pane.status().expect("a status")
}

/// Waits until `text` is on the screen of `pane`.
pub(crate) fn wait_for_text(pane: &Pane, text: &str) {
    wait_until(text, || pane.live_text().contains(text));
}
```

with:

```rust
    let transport = start_command(command, &[], Path::new("/"));
    wait_for_end(&transport);
    transport.pane().status().expect("a status")
}

/// Waits until the program of `transport` has ended.
pub(crate) fn wait_for_end(transport: &PaneTransport) {
    wait_until("the program ends", || {
        matches!(transport.pane().status(), Some(PaneStatus::Exited(_)))
    });
}

/// Waits until `text` is on the screen of `transport`.
pub(crate) fn wait_for_text(transport: &PaneTransport, text: &str) {
    wait_until(text, || transport.snapshot().contains(text));
}
```

Replace all of `src/agent/pane/tests.rs` with:

```rust
use std::{path::Path, time::Duration};

use avandar_tui_kit::{
    agent::{AgentTransport as _, PaneTransport},
    pty::PaneWrite,
};

use super::{
    create_pane_transport,
    test_support::{start_command, wait_for_end, wait_for_text, wait_until},
};
use crate::agent::{AgentError, AgentTransport, HookMetadata, LaunchSpec};

fn start(command: &str) -> PaneTransport {
    start_command(command, &[], Path::new("/"))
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
    let mut transport = create_pane_transport();
    transport.resize(24, 200).expect("a size");

    transport
        .spawn(&spec.launch)
        .expect("start from a launch spec");
    wait_for_text(&transport, "|end");

    let output = transport.snapshot();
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

    assert!(pane.snapshot().contains("absent|absent|end"));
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

    let pane = start_command(
        "printf '%s|end' \"${OTHER_WORKSPACE_SECRET-absent}\"",
        &environment,
        Path::new("/"),
    );
    wait_for_text(&pane, "|end");

    assert!(pane.snapshot().contains("absent|end"));
}

/// Several lines arrive in one piece between the marks. Before, each line
/// break was an Enter, and an agent took the first line as a whole prompt.
#[test]
fn a_paste_of_several_lines_arrives_as_one() {
    let mut pane = start(
        "stty raw -echo; printf '\\033[?2004hready'; dd bs=1 count=24 2>/dev/null | od -An -c",
    );
    wait_for_text(&pane, "ready");

    pane.forward_paste("first\nsecond")
        .expect("a running program");

    wait_for_end(&pane);
    let received: String = pane.snapshot().split_whitespace().collect();
    assert!(
        received.ends_with("033[200~first\\rsecond033[201~"),
        "{received}"
    );
}

/// A job of an interactive shell has a process group of its own, which a
/// hang-up of the program's group alone does not reach.
#[test]
fn dropping_a_pane_ends_a_job_the_program_left_behind() {
    let directory = tempfile::tempdir().expect("a directory");
    let marker = directory.path().join("job");
    let environment = [("MARKER".to_owned(), marker.display().to_string())];
    let pane = start_command(
        "set -m; sh -c 'trap \"\" HUP; echo $$ > \"$MARKER.new\"; mv \"$MARKER.new\" \"$MARKER\"; \
         while :; do sleep 1; done' & wait",
        &environment,
        directory.path(),
    );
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

    pane.pane_mut()
        .write(&[PaneWrite::new("a line\r"), never_written])
        .expect("a running program");
    wait_for_end(&pane);

    wait_until("the failure is reported", || {
        matches!(pane.take_error(), Some(AgentError::Transport(_)))
    });
}
```

In `src/agent/controller/test_support.rs`, replace:

```rust
        AccessPolicy, AgentAction, AgentController, AgentError, AgentFrontend, AgentKind,
        AgentSession, AgentTransport, CompletionStrategy, HookMetadata, InputSequence,
        LaunchRequest, LaunchSpec, SessionPlan,
        input_test_support::{paste, paste_then_key, to_bytes, to_pasted_text},
```

with:

```rust
        AccessPolicy, AgentController, AgentError, AgentFrontend, AgentKind, AgentSession,
        CompletionStrategy, HookMetadata, InputSequence, LaunchRequest, LaunchSpec, SessionPlan,
        input_test_support::{to_bytes, to_pasted_text},
        scripted_agent::{ScriptedAgent, ScriptedTransport},
```

In `src/agent/controller/test_support.rs`, delete:

```rust

const QUEUE_MARKER: &[u8] = b"\x1dqueue";
const NEW_SESSION_MARKER: &[u8] = b"\x1dnew";
```

In `src/agent/controller/test_support.rs`, replace:

```rust
    FrontendNewSession,
    TransportNewSession(InputSequence),
```

with:

```rust
    NewSession,
```

In `src/agent/controller/test_support.rs`, delete:

```rust
    fn input_for(&self, action: AgentAction<'_>) -> Result<InputSequence, AgentError> {
        Ok(match action {
            AgentAction::TypeText(text) => paste(text),
            AgentAction::SubmitNow => {
                self.recording.record(Event::Submit);
                InputSequence::from_keys(b"\x1dsubmit")
            }
            AgentAction::FollowUpAfterActiveTurn(text) => paste_then_key(text, QUEUE_MARKER),
            AgentAction::StartNewSession => {
                self.recording.record(Event::FrontendNewSession);
                InputSequence::from_keys(NEW_SESSION_MARKER)
            }
        })
    }

```

In `src/agent/controller/test_support.rs`, replace:

```rust
    pending_text: Option<String>,
```

with:

```rust
    starts_running: bool,
```

In `src/agent/controller/test_support.rs`, replace:

```rust
        if input == InputSequence::from_keys(NEW_SESSION_MARKER) {
            self.recording.record(Event::TransportNewSession(input));
            return Ok(());
        }

        let bytes = to_bytes(&input);
        if let Some(text) = bytes.strip_suffix(QUEUE_MARKER) {
            let text = if text.is_empty() {
                self.pending_text.take().unwrap_or_default()
            } else {
                to_pasted_text(text)
            };
            self.recording.record(Event::Queue(text));
        } else if bytes != b"\x1dsubmit" {
            let text = to_pasted_text(&bytes);
            self.pending_text = Some(text.clone());
            self.recording.record(Event::Type(text));
        }
```

with:

```rust
        let bytes = to_bytes(&input);
        self.recording.record(match bytes.strip_suffix(b"\r") {
            None => Event::Type(to_pasted_text(&bytes)),
            Some(b"") => Event::Submit,
            Some(b"/new") => Event::NewSession,
            Some(text) => Event::Queue(to_pasted_text(text)),
        });
```

In `src/agent/controller/test_support.rs`, replace:

```rust
        "snapshot".to_owned()
```

with:

```rust
        "snapshot".to_owned()
    }

    fn starts_running(&self) -> bool {
        self.starts_running
```

In `src/agent/controller/test_support.rs`, replace:

```rust
fn controller() -> (
```

with:

```rust
type Fixture = (
```

In `src/agent/controller/test_support.rs`, replace:

```rust
) {
```

with:

```rust
);

fn controller() -> Fixture {
    create_fixture(false)
}

/// A controller whose agent runs already, for a test about its input.
fn running_controller() -> Fixture {
    create_fixture(true)
}

fn create_fixture(starts_running: bool) -> Fixture {
```

In `src/agent/controller/test_support.rs`, replace:

```rust
            pending_text: None,
```

with:

```rust
            starts_running,
```

In `src/agent/controller/tests.rs`, replace:

```rust
include!("test_support.rs");
```

with:

```rust
use avandar_tui_kit::agent::AgentController as ToolkitController;

use crate::agent::registry;

include!("test_support.rs");
```

In `src/agent/controller/tests.rs`, replace:

```rust
            recording: recording.clone(),
            pending_text: None,
```

with:

```rust
            recording: recording.clone(),
            starts_running: false,
```

In `src/agent/controller/tests.rs`, replace:

```rust
        command,
        actor,
        ScriptedTransport::create(RecordingTransport {
            recording,
            pending_text: None,
        }),
    );

```

with:

```rust
        command,
        actor,
        ScriptedTransport::create(RecordingTransport {
            recording,
            starts_running: true,
        }),
    );

```

In `src/agent/controller/tests.rs`, replace:

```rust
        actor.clone(),
        ScriptedTransport::create(RecordingTransport {
            recording,
            pending_text: None,
        }),
    );
```

with:

```rust
        actor.clone(),
        ScriptedTransport::create(RecordingTransport {
            recording,
            starts_running: false,
        }),
    );
```

In `src/agent/controller/tests.rs`, delete:

```rust
    let _ = controller.scroll_to_bottom();
```

In `src/agent/controller/tests.rs`, replace:

```rust
fn semantic_operations_deliver_follow_up_without_timer_ticks() {
    let (mut controller, recording, _, _) = controller();
```

with:

```rust
fn semantic_operations_deliver_follow_up_without_timer_ticks() {
    let (mut controller, recording, _, _) = running_controller();
```

In `src/agent/controller/tests.rs`, replace:

```rust
fn repeated_follow_ups_preserve_fifo_order_before_new_session_and_shutdown() {
    let (mut controller, recording, _, _) = controller();
```

with:

```rust
fn repeated_follow_ups_preserve_fifo_order_before_new_session_and_shutdown() {
    let (mut controller, recording, _, _) = running_controller();
```

In `src/agent/controller/tests.rs`, replace:

```rust
            Event::Queue("second".to_owned()),
            Event::FrontendNewSession,
            Event::TransportNewSession(InputSequence::from_keys(NEW_SESSION_MARKER)),
```

with:

```rust
            Event::Queue("second".to_owned()),
            Event::NewSession,
```

In `src/agent/controller/tests.rs`, replace:

```rust
    controller.transport = ScriptedTransport::create(FailingSpawnTransport {
        recording: recording.clone(),
    });
```

with:

```rust
    controller.agent = ToolkitController::new(
        Arc::clone(registry::adapter(AgentKind::Claude)),
        ScriptedTransport::create(FailingSpawnTransport {
            recording: recording.clone(),
        }),
    );
```

In `src/agent/controller/tests.rs`, replace:

```rust
        AgentKind::OpenCode,
        actor,
        ScriptedTransport::create(RecordingTransport {
            recording,
            pending_text: None,
        }),
    );

```

with:

```rust
        AgentKind::OpenCode,
        actor,
        ScriptedTransport::create(RecordingTransport {
            recording,
            starts_running: false,
        }),
    );

```

In `src/agent/controller/tests.rs`, replace:

```rust
        .expect("fresh launch");
```

with:

```rust
        .expect("fresh launch");
    controller.shutdown().expect("end the first agent");
```

In `src/agent/controller/tests.rs`, replace:

```rust
            Event::Spawn,
            Event::Launch(resume),
```

with:

```rust
            Event::Spawn,
            Event::Shutdown,
            Event::Launch(resume),
```

In `src/agent/controller/tests.rs`, replace:

```rust
fn queueing_rejects_empty_text_before_calling_the_frontend_or_transport() {
    let (mut controller, recording, _, _) = controller();
```

with:

```rust
fn queueing_rejects_empty_text_before_calling_the_frontend_or_transport() {
    let (mut controller, recording, _, _) = running_controller();
```

In `src/agent/controller/tests.rs`, replace:

```rust
fn starting_a_new_session_delegates_to_the_frontend() {
    let (mut controller, recording, _, _) = controller();
```

with:

```rust
fn starting_a_new_session_sends_the_agents_own_command() {
    let (mut controller, recording, _, _) = running_controller();
```

In `src/agent/controller/tests.rs`, replace:

```rust
    assert_eq!(
        recording.events(),
        vec![
            Event::FrontendNewSession,
            Event::TransportNewSession(InputSequence::from_keys(NEW_SESSION_MARKER)),
        ]
    );
```

with:

```rust
    assert_eq!(recording.events(), vec![Event::NewSession,]);
```

In `src/agent/controller/instructions_tests.rs`, replace:

```rust
        AgentController, AgentError, AgentSession, AgentTransport, CodexFrontend, InputSequence,
        LaunchRequest, LaunchSpec, SessionPlan,
```

with:

```rust
        AgentController, AgentError, AgentSession, CodexFrontend, InputSequence, LaunchRequest,
        LaunchSpec, SessionPlan,
        scripted_agent::{ScriptedAgent, ScriptedTransport},
```

In `src/agent/controller/instructions_tests.rs`, replace:

```rust
        Box::new(captured.clone()),
```

with:

```rust
        ScriptedTransport::create(captured.clone()),
```

In `src/agent/controller/preparation/tests.rs`, replace:

```rust
use std::sync::Arc;
```

with:

```rust
use std::sync::Arc;

use avandar_tui_kit::agent::{AgentController as ToolkitController, AgentStatus};
```

In `src/agent/controller/preparation/tests.rs`, replace:

```rust
        AgentError, AgentFrontend, AgentKind, AgentSession, AgentTransport, CompletionStrategy,
        HookMetadata, InputSequence, LaunchRequest, LaunchSpec, SessionPlan,
```

with:

```rust
        AgentError, AgentFrontend, AgentKind, AgentSession, CompletionStrategy, HookMetadata,
        InputSequence, LaunchRequest, LaunchSpec, SessionPlan,
        scripted_agent::{ScriptedAgent, ScriptedTransport},
```

In `src/agent/controller/preparation/tests.rs`, delete:

```rust
    fn input_for(&self, _action: crate::agent::AgentAction<'_>) -> Result<InputSequence, AgentError> {
        Ok(InputSequence::default())
    }

```

In `src/agent/controller/preparation/tests.rs`, replace:

```rust
struct NoopTransport {
    spawned: usize,
}
```

with:

```rust
struct NoopTransport;
```

In `src/agent/controller/preparation/tests.rs`, delete:

```rust
        self.spawned += 1;
```

In `src/agent/controller/preparation/tests.rs`, replace:

```rust
    let mut transport = NoopTransport { spawned: 0 };
    let mut active_bundle = None;
    let spawn_err = Preparation::spawn(prepared, &StubFrontend, &mut transport, &mut active_bundle)
```

with:

```rust
    let adapter = Arc::clone(crate::agent::registry::adapter(StubFrontend.kind()));
    let mut agent = ToolkitController::new(adapter, ScriptedTransport::create(NoopTransport));
    let mut active_bundle = None;
    let spawn_err = Preparation::spawn(prepared, &StubFrontend, &mut agent, &mut active_bundle)
```

In `src/agent/controller/preparation/tests.rs`, replace:

```rust
    assert_eq!(transport.spawned, 0, "transport.spawn must not run on recheck failure");
```

with:

```rust
    assert_eq!(
        agent.status(),
        AgentStatus::NotStarted,
        "nothing may start on recheck failure"
    );
```

In `src/agent/controller/preparation/binding_tests.rs`, replace:

```rust
        AgentController, AgentError, AgentKind, AgentSession, AgentTransport, InputSequence,
        LaunchRequest, LaunchSpec, SessionPlan, compiled_fixture,
```

with:

```rust
        AgentController, AgentError, AgentKind, AgentSession, InputSequence, LaunchRequest,
        LaunchSpec, SessionPlan, compiled_fixture,
        scripted_agent::{ScriptedAgent, ScriptedTransport},
```

In `src/agent/controller/preparation/binding_tests.rs`, replace:

```rust
    assert!(!bundle_dir.exists(), "bundle must be cleaned after shutdown");
}
```

with:

```rust
    assert!(!bundle_dir.exists(), "bundle must be cleaned after shutdown");
}

/// Fails to start and leaves something that does not stop at once.
struct HalfStartedTransport;

impl ScriptedAgent for HalfStartedTransport {
    fn spawn(&mut self, _spec: &LaunchSpec) -> Result<(), AgentError> {
        Err(AgentError::Transport("half started".to_owned()))
    }

    fn clean_up_failed_start(&mut self) -> Result<(), AgentError> {
        Err(AgentError::Transport("still running".to_owned()))
    }

    fn send(&mut self, _input: InputSequence) -> Result<(), AgentError> {
        Ok(())
    }

    fn snapshot(&self) -> String {
        String::new()
    }

    fn is_alive(&self) -> bool {
        true
    }

    fn shutdown(&mut self) -> Result<(), AgentError> {
        Ok(())
    }
}

#[test]
fn a_start_that_left_something_keeps_its_bundle_until_that_is_gone() {
    let temporary = tempfile::tempdir().unwrap();
    let home = temporary.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let workspace = make_workspace(&temporary.path().join("workspace"), &home);
    let mut controller = AgentController::for_workspace_with_command(
        Arc::clone(&workspace),
        AgentKind::Codex,
        compiled_fixture::fake_codex_bin().display().to_string(),
        test_actor(),
        ScriptedTransport::create(HalfStartedTransport),
    );
    let request = LaunchRequest::from_trusted_context(
        Arc::clone(&workspace),
        test_actor(),
        SessionPlan::fresh(AgentSession::new("codex-half-1").unwrap()),
        None,
        AccessMode::Unrestricted,
    );
    let bundle_count = || {
        fs::read_dir(workspace.paths().launches_dir())
            .unwrap()
            .count()
    };

    let failed = controller.launch(&request).expect_err("no start");
    assert!(failed.to_string().contains("half started"), "{failed}");
    assert!(controller.has_pending_cleanup());
    assert_eq!(bundle_count(), 1);

    let refused = controller.launch(&request).expect_err("no second start");
    assert!(
        refused.to_string().contains("cleanup is still pending"),
        "{refused}"
    );
    assert_eq!(bundle_count(), 1);

    controller.shutdown().expect("it is gone now");
    assert!(!controller.has_pending_cleanup());
    assert_eq!(bundle_count(), 0);

    let started_again = controller.launch(&request).expect_err("the same agent");
    assert!(
        started_again.to_string().contains("half started"),
        "{started_again}"
    );
}
```

In `src/tui/app_brain/tests/mod.rs`, replace:

```rust
    HookMetadata, InputSequence, LaunchRequest, LaunchSpec, SessionStore,
```

with:

```rust
    HookMetadata, InputSequence, LaunchRequest, LaunchSpec, SessionStore,
    scripted_agent::{ScriptedAgent, ScriptedTransport},
```

In `src/tui/app_brain/tests/fixtures.rs`, delete:

```rust
    assert_eq!(
        spec.capabilities.skills.enforcement("todo"),
        Some(crate::access::CapabilityEnforcement::AdvisoryOnly)
    );
```

In `src/tui/app_brain/tests/fixtures/recording.rs`, replace:

```rust
use crate::agent::{
    input_test_support::{paste, paste_then_key, to_bytes},
    pane::test_support::ended_status,
};
```

with:

```rust
use crate::agent::{input_test_support::to_bytes, pane::test_support::ended_status};
```

In `src/tui/app_brain/tests/fixtures/recording.rs`, replace:

```rust
    QueueAfterActiveTurn,
    QueueDelivered,
    StartNewSession,
    ScrollUp(usize),
    ScrollDown(usize),
```

with:

```rust
    QueueDelivered,
    StartNewSession,
    /// Negative rows are toward the start of the history.
    Scroll(i32),
```

In `src/tui/app_brain/tests/fixtures/recording.rs`, replace:

```rust
    kind: AgentKind,
    recording: ControllerRecording,
```

with:

```rust
    kind: AgentKind,
```

In `src/tui/app_brain/tests/fixtures/recording.rs`, delete:

```rust
    }

    fn input_for(
        &self,
        action: crate::agent::AgentAction<'_>,
    ) -> Result<InputSequence, AgentError> {
        Ok(match action {
            crate::agent::AgentAction::TypeText(text) => paste(text),
            crate::agent::AgentAction::SubmitNow => {
                self.recording.record(ControllerEvent::SubmitNow);
                InputSequence::from_keys(b"\r")
            }
            crate::agent::AgentAction::FollowUpAfterActiveTurn(text) => {
                self.recording.record(ControllerEvent::QueueAfterActiveTurn);
                paste_then_key(text, b"\x1dqueue")
            }
            crate::agent::AgentAction::StartNewSession => {
                self.recording.record(ControllerEvent::StartNewSession);
                InputSequence::from_keys(b"/new\r")
            }
        })
```

In `src/tui/app_brain/tests/fixtures/recording.rs`, replace:

```rust
        if to_bytes(&input).ends_with(b"\x1dqueue") {
```

with:

```rust
        let bytes = to_bytes(&input);
        if bytes == b"\r" {
            self.recording.record(ControllerEvent::SubmitNow);
        } else if bytes.starts_with(b"/new") {
            self.recording.record(ControllerEvent::StartNewSession);
        } else if bytes.starts_with(b"\x1b[200~") {
```

In `src/tui/app_brain/tests/fixtures/recording.rs`, replace:

```rust
        self.snapshot.clone()
    }

    fn is_alive(&self) -> bool {
        self.alive
    }

```

with:

```rust
        self.snapshot.clone()
    }

    fn is_alive(&self) -> bool {
        self.alive
    }

    fn starts_running(&self) -> bool {
        self.alive
    }

```

In `src/tui/app_brain/tests/fixtures/recording.rs`, replace:

```rust
    fn scroll_up(&mut self, rows: usize) {
        self.recording.record(ControllerEvent::ScrollUp(rows));
    }

    fn scroll_down(&mut self, rows: usize) {
        self.recording.record(ControllerEvent::ScrollDown(rows));
    }

    fn terminal_rows(&self) -> u16 {
```

with:

```rust
    fn scroll_by(&mut self, rows: i32) {
        self.recording.record(ControllerEvent::Scroll(rows));
    }

    fn rows(&self) -> u16 {
```

In `src/tui/app_brain/tests/fixtures/recording.rs`, replace:

```rust
    }

    fn exit_observation(&self) -> Option<PaneStatus> {
        if self.is_alive() {
```

with:

```rust
    }

    /// A test can say that it runs before the first launch.
    fn starts_running(&self) -> bool {
        let state = self.recording.0.lock().expect("transport recording");
        state.alive && state.launch_specs.is_empty()
    }

    fn exit_observation(&self) -> Option<PaneStatus> {
        if self.is_alive() {
```

In `src/tui/app_brain/tests/fixtures/recording.rs`, replace:

```rust
            kind: app.context.agent_kind(),
            recording: recording.clone(),
```

with:

```rust
            kind: app.context.agent_kind(),
```

In `src/tui/app_brain/tests/fixtures/session_support.rs`, replace:

```rust
use avandar_tui_kit::pty::Pane;

use super::super::*;
use crate::agent::create_pane_from_command;

pub(crate) fn live_panel(root: &Path) -> Pane {
    create_pane_from_command("cat", &[], root).expect("spawn panel")
}

pub(crate) fn panel_controller(app: &App, panel: Pane) -> AgentController {
```

with:

```rust
use avandar_tui_kit::agent::PaneTransport;

use super::super::*;
use crate::agent::pane::test_support::start_command;

pub(crate) fn live_panel(root: &Path) -> PaneTransport {
    start_command("cat", &[], root)
}

pub(crate) fn panel_controller(app: &App, panel: PaneTransport) -> AgentController {
```

In `src/tui/app_brain/tests/fixtures/session_support.rs`, replace:

```rust
    panel: Pane,
```

with:

```rust
    panel: PaneTransport,
```

In `src/tui/app_brain/tests/fixtures/session_support.rs`, replace:

```rust
pub(crate) fn capture_panel(root: &Path) -> Pane {
    create_pane_from_command(
        "stty raw -echo; printf READY; dd bs=1 count=5 2>/dev/null | od -An -t x1",
```

with:

```rust
/// Asks for marked pastes, as an agent does when it is ready for text.
pub(crate) fn capture_panel(root: &Path) -> PaneTransport {
    start_command(
        "stty raw -echo; printf '\\033[?2004hREADY'; dd bs=1 count=5 2>/dev/null | od -An -t x1",
```

In `src/tui/app_brain/tests/fixtures/session_support.rs`, delete:

```rust
    .expect("spawn capture panel")
```

In `src/tui/app_brain/tests/lifecycle.rs`, replace:

```rust
        vec![
            ControllerEvent::SubmitNow,
            ControllerEvent::QueueAfterActiveTurn,
            ControllerEvent::QueueDelivered,
        ]
```

with:

```rust
        vec![ControllerEvent::SubmitNow, ControllerEvent::QueueDelivered,]
```

In `src/tui/app_brain/tests/lifecycle.rs`, replace:

```rust
        vec![
            ControllerEvent::SubmitNow,
            ControllerEvent::QueueAfterActiveTurn,
            ControllerEvent::QueueDelivered,
            ControllerEvent::Shutdown,
```

with:

```rust
        vec![
            ControllerEvent::SubmitNow,
            ControllerEvent::QueueDelivered,
            ControllerEvent::Shutdown,
```

In `src/tui/app_brain/tests/lifecycle.rs`, replace:

```rust
        vec![
            ControllerEvent::ScrollUp(20),
            ControllerEvent::ScrollDown(20)
        ]
```

with:

```rust
        vec![ControllerEvent::Scroll(-20), ControllerEvent::Scroll(20)]
```

In `src/tui/app_brain/tests/manual_session/launch_races.rs`, replace:

```rust
    AgentError, AgentTransport, InputSequence, LaunchSpec, compiled_fixture,
```

with:

```rust
    AgentError, InputSequence, LaunchSpec, compiled_fixture,
    scripted_agent::{ScriptedAgent, ScriptedTransport},
```

In `src/tui/app_brain/tests/manual_session/launch_races.rs`, replace:

```rust
    app.brain
        .replace_brain_transport(ScriptedTransport::create(PostSpawnSwapFailShutdownTransport {
```

with:

```rust
    app.brain.replace_brain_transport(ScriptedTransport::create(
        PostSpawnSwapFailShutdownTransport {
```

In `src/tui/app_brain/tests/manual_session/launch_races.rs`, replace:

```rust
        .replace_session_transport(ScriptedTransport::create(PostSpawnSwapFailShutdownTransport {
            link,
            replacement: bad,
            fail_shutdown: Arc::clone(&skill_fail),
        }));
```

with:

```rust
        .replace_session_transport(ScriptedTransport::create(
            PostSpawnSwapFailShutdownTransport {
                link,
                replacement: bad,
                fail_shutdown: Arc::clone(&skill_fail),
            },
        ));
```

In `src/tui/app_brain/tests/manual_session/readiness_queue/failures.rs`, replace:

```rust
    // Case A: Child reports !is_alive() with Unknown exit observation -> discards immediately,
    // surfaces AbsentEvent remedy, and blocks later ticks from draining.
```

with:

```rust
    // Case A: The child is gone and nobody can say how it ended -> discards immediately,
    // retires Main once, and blocks later ticks from draining.
```

In `src/tui/app_brain/tests/manual_session/readiness_queue/failures.rs`, replace:

```rust
        *exit_obs.lock().unwrap() = Some(PaneStatus::Unknown);
```

with:

```rust
        *exit_obs.lock().unwrap() = Some(PaneStatus::Lost);
```

In `src/tui/app_brain/tests/manual_session/readiness_queue/failures.rs`, replace:

```rust
            app.status
                .error()
                .is_some_and(|err| err.contains("Verify managed lifecycle hooks are enabled")),
            "ExitedBeforeReady with Unknown exit must surface AbsentEvent remedy, got: {:?}",
            app.status.error()
```

with:

```rust
            app.brain.main_controller().is_none(),
            "a child that is gone must retire Main"
```

In `src/tui/app_brain/tests/manual_session/readiness_queue/failures.rs`, replace:

```rust
        app.brain
            .replace_brain_transport(ScriptedTransport::create(CountingFailingSendTransport {
```

with:

```rust
        app.brain.replace_brain_transport(ScriptedTransport::create(
            CountingFailingSendTransport {
```

In `src/tui/app_brain/tests/manual_session/readiness_queue/mod.rs`, replace:

```rust
use crate::agent::{AgentError, AgentTransport, InputSequence, LaunchSpec};
```

with:

```rust
use crate::agent::{
    AgentError, InputSequence, LaunchSpec,
    scripted_agent::{ScriptedAgent, ScriptedTransport},
};
```

In `src/tui/app_brain/tests/manual_session/retry_registry.rs`, replace:

```rust
use crate::agent::{AgentError, AgentTransport, InputSequence, LaunchSpec, compiled_fixture};
```

with:

```rust
use crate::agent::{
    AgentError, InputSequence, LaunchSpec, compiled_fixture,
    scripted_agent::{ScriptedAgent, ScriptedTransport},
};
```

In `src/tui/app_brain/tests/panel_geometry.rs`, replace:

```rust
    scrolls: Arc<Mutex<Vec<isize>>>,
```

with:

```rust
    scrolls: Arc<Mutex<Vec<i32>>>,
```

In `src/tui/app_brain/tests/panel_geometry.rs`, replace:

```rust
    fn scrolls(&self) -> Vec<isize> {
```

with:

```rust
    fn scrolls(&self) -> Vec<i32> {
```

In `src/tui/app_brain/tests/panel_geometry.rs`, replace:

```rust
    fn scroll_up(&mut self, rows: usize) {
        self.scrolls
            .lock()
            .expect("scrolls")
            .push(isize::try_from(rows).unwrap_or(isize::MAX));
    }

    fn scroll_down(&mut self, rows: usize) {
        self.scrolls
            .lock()
            .expect("scrolls")
            .push(-isize::try_from(rows).unwrap_or(isize::MAX));
```

with:

```rust
    fn scroll_by(&mut self, rows: i32) {
        self.scrolls.lock().expect("scrolls").push(rows);
```

In `src/tui/app_brain/tests/panel_geometry.rs`, replace:

```rust
    assert_eq!(transport.scrolls(), vec![3]);
```

with:

```rust
    assert_eq!(transport.scrolls(), vec![-3]);
```

In `src/tui/app_brain/tests/panel_geometry.rs`, replace:

```rust
        vec![3],
```

with:

```rust
        vec![-3],
```

In `src/tui/app_brain/tests/panel_screen.rs`, replace:

```rust
use crate::agent::create_pane_from_command;
```

with:

```rust
use crate::agent::pane::test_support::start_command;
```

In `src/tui/app_brain/tests/panel_screen.rs`, replace:

```rust
        let panel =
            create_pane_from_command(&command, &[], temporary.path()).expect("start a program");
```

with:

```rust
        let panel = start_command(&command, &[], temporary.path());
```

In `src/tui/app_brain/tests/panel_screen.rs`, replace:

```rust
    screen.agent().scroll_to_bottom().expect("scroll");
```

with:

```rust
    screen.agent().scroll_down(4).expect("scroll");
```

In `src/tui/app_brain/tests/receiver_durable_launch.rs`, replace:

```rust
            .contains(&ControllerEvent::QueueAfterActiveTurn)
```

with:

```rust
            .contains(&ControllerEvent::QueueDelivered)
```

In `src/tui/app_brain/tests/receiver_durable_slow_launch_effects.rs`, replace:

```rust
        .replace_receiver_transport(ScriptedTransport::create(ShutdownAdvancingActiveTransport {
            clock,
            alive: Arc::clone(&alive),
            shutdowns: Arc::clone(&shutdowns),
        }));
```

with:

```rust
        .replace_receiver_transport(ScriptedTransport::create(
            ShutdownAdvancingActiveTransport {
                clock,
                alive: Arc::clone(&alive),
                shutdowns: Arc::clone(&shutdowns),
            },
        ));
```

In `src/tui/app_brain/tests/receiver_retention/restart_matrix.rs`, replace:

```rust
                    .replace_receiver_transport(ScriptedTransport::create(RotatingFailingSpawnTransport {
                        state_db: state_db.clone(),
                        workspace_id,
                        native_n: native_n.clone(),
                        source: source.map(str::to_owned),
                        fail_shutdowns,
                    }));
```

with:

```rust
                    .replace_receiver_transport(ScriptedTransport::create(
                        RotatingFailingSpawnTransport {
                            state_db: state_db.clone(),
                            workspace_id,
                            native_n: native_n.clone(),
                            source: source.map(str::to_owned),
                            fail_shutdowns,
                        },
                    ));
```

In `src/tui/app_brain/tests/skill_session.rs`, replace:

```rust
        Box::new(self.clone())
```

with:

```rust
        ScriptedTransport::create(self.clone())
```

In `src/tui/receiver/failure_test_sections/diagnostics.rs`, replace:

```rust
            Err(AgentError::Frontend(
```

with:

```rust
            Err(AgentError::Transport(
```

In `src/tui/receiver/failure_test_sections/diagnostics.rs`, replace:

```rust
    let Some(AgentError::Frontend(message)) = error.downcast_ref::<AgentError>() else {
```

with:

```rust
    let Some(AgentError::Transport(message)) = error.downcast_ref::<AgentError>() else {
```

In `src/tui/receiver/failure_tests.rs`, replace:

```rust
    AgentAction, AgentController, AgentError, AgentFrontend, AgentKind, AgentSession,
    AgentTransport, CompletionStrategy, HookMetadata, InputSequence, LaunchRequest, LaunchSpec,
    SessionScope, SessionStore,
```

with:

```rust
    AgentController, AgentError, AgentFrontend, AgentKind, AgentSession, CompletionStrategy,
    HookMetadata, InputSequence, LaunchRequest, LaunchSpec, SessionScope, SessionStore,
    scripted_agent::{ScriptedAgent, ScriptedTransport},
```

In `src/tui/receiver/failure_tests.rs`, delete:

```rust
    }

    fn input_for(&self, _action: AgentAction<'_>) -> Result<InputSequence, AgentError> {
        Ok(InputSequence::default())
```

In `src/tui/state/brain/tests.rs`, replace:

```rust
use crate::agent::{AgentController, AgentError, AgentKind, AgentTransport, InputSequence};
```

with:

```rust
use crate::agent::{
    AgentController, AgentError, AgentKind, InputSequence,
    scripted_agent::{ScriptedAgent, ScriptedTransport},
};
```

In `tests/agent_access_adapter.rs`, replace:

```rust
use std::path::{Path, PathBuf};
```

with:

```rust
use std::path::{Path, PathBuf};

#[path = "support/scripted_agent.rs"]
mod scripted_agent;

use scripted_agent::{ScriptedAgent, ScriptedTransport};

```

In `tests/agent_and_tui_logging.rs`, replace:

```rust
    LaunchRequest, LaunchSpec, SessionPlan, create_pane_from_command,
```

with:

```rust
    LaunchRequest, LaunchSpec, SessionPlan, create_agent_transport,
```

In `tests/agent_and_tui_logging.rs`, replace:

```rust
use brain::workspace::{WorkspaceContext, WorkspaceId, WorkspaceName};
```

with:

```rust
use brain::workspace::{WorkspaceContext, WorkspaceId, WorkspaceName};

#[path = "support/scripted_agent.rs"]
mod scripted_agent;

use scripted_agent::{ScriptedAgent, ScriptedTransport};
```

In `tests/agent_and_tui_logging.rs`, replace:

```rust
    // --- PTY: spawn logs size and env key count, never env values.
    let cwd = selected.root().to_path_buf();
    let env = vec![("BRAIN_TEST_SECRET".to_owned(), CANARY.to_owned())];
    let mut pane = create_pane_from_command("exit 3", &env, &cwd).expect("pty spawn");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while AgentTransport::is_alive(&pane) && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(!AgentTransport::is_alive(&pane), "pty child should exit");
    AgentTransport::shutdown(&mut pane).expect("nothing is left to end");
    let log_after_pty = read_log();
    assert!(
        log_after_pty.contains("pty spawn"),
```

with:

```rust
    // --- PTY: spawn logs the size and how many variables, never a value.
    std::fs::create_dir_all(home.join("third")).expect("third dir");
    let command = fake_claude_command(&home.join("third"));
    let mut real = AgentController::for_workspace_with_command(
        Arc::clone(&selected),
        AgentKind::Claude,
        command,
        actor(),
        create_agent_transport(),
    );
    real.launch(&request).expect("start the fake claude");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while real.is_alive().expect("a known state") && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(
        !real.is_alive().expect("a known state"),
        "the fake should exit"
    );
    real.shutdown().expect("nothing is left to end");
    let log_after_pty = read_log();
    assert!(
        log_after_pty.contains("pty spawn rows="),
```

In `tests/agent_and_tui_logging.rs`, replace:

```rust
        log_after_pty.contains("pty child exited code=Some(3)"),
```

with:

```rust
        log_after_pty.contains("pty child exited code=Some("),
```

In `tests/agent_and_tui_logging.rs`, replace:

```rust
        "env values must never reach the log:\n{log_after_pty}"
```

with:

```rust
        "the command must never reach the log:\n{log_after_pty}"
```

In `tests/agent_registry_boundary.rs`, replace:

```rust
        "pub use frontend::{AgentAction, AgentFrontend",
```

with:

```rust
        "pub use frontend::AgentFrontend",
```

In `tests/m1_release_launch_wiring.rs`, replace:

```rust
//!   and pi `--extension` pointing at the private bundle file.
```

with:

```rust
//!   and pi `--extension` pointing at the private bundle file.

#[path = "support/scripted_agent.rs"]
mod scripted_agent;

use scripted_agent::{ScriptedAgent, ScriptedTransport};
```

In `tests/multi_workspace_acceptance/access.rs`, replace:

```rust
use super::setup::{Scenario, command_context};
```

with:

```rust
use super::setup::{Scenario, command_context};

#[path = "../support/scripted_agent.rs"]
mod scripted_agent;

use scripted_agent::{ScriptedAgent, ScriptedTransport};
```

In `tests/multi_workspace_acceptance/access.rs`, replace:

```rust
        let mut controller =
            AgentController::configured(&context, kind, actor.clone(), ScriptedTransport::create(transport));
```

with:

```rust
        let mut controller = AgentController::configured(
            &context,
            kind,
            actor.clone(),
            ScriptedTransport::create(transport),
        );
```

In `tests/pi_acceptance.rs`, replace:

```rust
//! the bytes its terminal actually gets, and the environment it runs in.
```

with:

```rust
//! the bytes its terminal actually gets, and the environment it runs in.

#[path = "support/scripted_agent.rs"]
mod scripted_agent;

use scripted_agent::{ScriptedAgent, ScriptedTransport};
```

In `tests/workspace_capabilities/support.rs`, replace:

```rust
use std::sync::{Arc, Mutex};
```

with:

```rust
use std::sync::Arc;
```

In `tests/workspace_capabilities/support.rs`, replace:

```rust
use brain::workspace::{WorkspaceContext, WorkspaceId, WorkspaceName};
```

with:

```rust
use brain::workspace::{WorkspaceContext, WorkspaceId, WorkspaceName};

#[path = "../support/scripted_agent.rs"]
mod scripted_agent;

use scripted_agent::{ScriptedAgent, ScriptedTransport};
```

In `tests/workspace_capabilities/support.rs`, delete:

```rust
    let captured = Arc::new(Mutex::new(None));
    let transport = RecordingTransport {
        launch: Arc::clone(&captured),
    };
```

In `tests/workspace_capabilities/support.rs`, replace:

```rust
        ScriptedTransport::create(transport),
    );
    controller.launch(request)?;
    captured
        .lock()
        .expect("recorded launch")
        .take()
        .ok_or_else(|| AgentError::Transport("launch was not recorded".to_owned()))
```

with:

```rust
        ScriptedTransport::create(QuietTransport),
    );
    controller.launch(request)
```

In `tests/workspace_capabilities/support.rs`, replace:

```rust
        ScriptedTransport::create(FailingTransport),
    );
    controller.launch(request)
}
```

with:

```rust
        ScriptedTransport::create(FailingTransport),
    );
    controller.launch(request).map(drop)
}
```

In `tests/workspace_capabilities/support.rs`, replace:

```rust
struct RecordingTransport {
    launch: Arc<Mutex<Option<LaunchSpec>>>,
}

impl ScriptedAgent for RecordingTransport {
    fn spawn(&mut self, spec: &LaunchSpec) -> Result<(), AgentError> {
        *self.launch.lock().expect("recording transport") = Some(spec.clone());
```

with:

```rust
struct QuietTransport;

impl ScriptedAgent for QuietTransport {
    fn spawn(&mut self, _spec: &LaunchSpec) -> Result<(), AgentError> {
```

- [ ] **Step 7: Watch them pass**

Run:

```sh
cargo test --profile fast-test --lib
cargo test --profile fast-test --test agent_access_adapter --test agent_and_tui_logging \
  --test agent_registry_boundary --test agent_characterization --test access_boundary \
  --test workspace_capabilities --test multi_workspace_acceptance --test m1_release_launch_wiring \
  --test pi_acceptance --test receiver_observation_privacy --test tui_construction_boundary \
  --test tui_receiver_dispatch_architecture --test tui_state_aggregates_architecture
```

Expected: PASS.

- [ ] **Step 8: Bring the docs along**

In `docs/architecture.md`, replace:

```markdown
`AgentController` facade and the transport trait, so callers can type, submit,
queue, start sessions, launch, inspect completion and session eligibility, snapshot,
observe bounded receiver lifecycle facts, and shut down without constructing
frontend keystrokes. `observation` owns the opaque cursor and neutral
```

with:

```markdown
`AgentController` facade around the toolkit's controller, so callers can type, submit,
queue, start sessions, launch, inspect completion and session eligibility, snapshot,
observe bounded receiver lifecycle facts, and shut down without constructing
frontend keystrokes. The toolkit's controller starts an agent, types into it and
stops it. brain's prepares and checks a launch before it, checks once more after the
start, and keeps the bundle of a child that may still run. `controller/terminal.rs`
has the methods that write to an agent's terminal and read from it. `observation` owns the opaque cursor and neutral
```

In `docs/architecture.md`, replace:

```markdown
crate-private frontend trait and adapter operation enum plus complete launch
```

with:

```markdown
crate-private frontend trait plus complete launch
```

In `docs/architecture.md`, replace:

```markdown
The toolkit's `Pane` implements `AgentTransport`. The main panel stores an
```

with:

```markdown
The toolkit's `PaneTransport` implements `AgentTransport`. The main panel stores an
```

In `docs/architecture.md`, replace:

```markdown
each adapter returns the complete native text and final-key sequence.
```

with:

```markdown
the toolkit's adapter for the agent returns the complete native text and final-key
sequence.
```

In `docs/architecture.md`, replace:

```markdown
cleans up its bundle; if `transport.shutdown()` itself fails, Brain records the
```

with:

```markdown
cleans up its bundle; if that shutdown itself fails, Brain records the
```

In `docs/architecture.md`, replace:

```markdown
An agent runs in a `Pane` of `avandar-tui-kit`. The toolkit owns the
pseudoterminal, the screen and its history, the bytes of keys and pastes, and
the end of everything the program started. This file is what brain adds:
```

with:

```markdown
An agent runs in a `PaneTransport` of `avandar-tui-kit`. The toolkit owns the
pseudoterminal, the screen and its history, the bytes of keys and pastes, and
the end of everything the program started. brain's `AgentTransport` is the
toolkit's trait with what brain asks about the pane inside. This file is what brain
adds:
```

In `docs/architecture.md`, replace:

```markdown
  line.
```

with:

```markdown
  line. A prompt that did not get to the agent whole comes before them, also when its
  agent has ended, and is never sent again.
```

In `docs/decisions.md`, replace:

```markdown
  one of those flags. That changes what brain reports, never what it starts.
```

with:

```markdown
  one of those flags. That changes what brain reports, never what it starts.
- **The toolkit's controller runs the agent.** It decides which keys an agent gets,
  refuses text for one that does not run, and starts no second agent over one that
  may still run. brain's controller keeps its name and its methods, because every
  caller speaks to it, and wraps the start in its own checks. A start that failed
  and could not be cleaned up keeps its bundle and lock, as any other child does that
  may still run.
```

In `docs/adding-an-agent-frontend.md`, replace:

```markdown
| What are its **keystrokes** for submit, for a follow-up while a turn is running, and for starting a new conversation? | `AgentAction` | the toolkit's adapter, in `registry.rs` |
```

with:

```markdown
| What are its **keystrokes** for submit, for a follow-up while a turn is running, and for starting a new conversation? | `AgentIntent` | the toolkit's adapter, in `registry.rs` |
```

In `docs/adding-an-agent-frontend.md`, delete:

```markdown
| `input_for` | nothing to write: the default asks the toolkit's adapter for this kind |
```

In `docs/adding-an-agent-frontend.md`, replace:

```markdown
  and without a prompt, quote-heavy prompt bounds, input sequences, completion
  strategy, receiver resume, controller integration).
```

with:

```markdown
  and without a prompt, quote-heavy prompt bounds, completion
  strategy, receiver resume, controller integration).
- `src/agent/adapter_tests/input.rs`: add the keys that queue a prompt and start a
  new conversation. A test's own agent is a `ScriptedAgent` of
  `tests/support/scripted_agent.rs`.
```

- [ ] **Step 9: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add Cargo.toml Cargo.lock src docs tests
git commit -m "refactor: run agents with the toolkit's controller (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 3: A prompt waits until the agent takes text, and a cut one is said

**Files:** Change `src/tui/app_brain/launch.rs`,
`src/tui/app_brain/launch/session.rs`,
`src/tui/app_manual_session/lifecycle.rs`, `src/tui/state/brain.rs`,
`src/tui/app_brain/tests/fixtures/recording.rs`,
`src/tui/app_brain/tests/manual_session/requests.rs`,
`tests/tui_state_aggregates_architecture/support/constants.rs`,
`docs/architecture.md`, `docs/decisions.md`, `docs/integrations.md`.

- [ ] **Step 1: Write the failing tests**

An agent says that its session started before its composer is open. Text sent in
between was lost. A prompt that was cut has to be seen: the status line has room for
one message, and a tab that goes takes its agent's results along.

In `src/tui/app_brain/tests/fixtures/recording.rs`, replace:

```rust
    alive: bool,
    spawn_errors: std::collections::VecDeque<String>,
```

with:

```rust
    alive: bool,
    is_opening: bool,
    has_cut_an_input: bool,
    cuts_an_input_at_the_end: bool,
    spawn_errors: std::collections::VecDeque<String>,
```

In `src/tui/app_brain/tests/fixtures/recording.rs`, replace:

```rust

    pub(crate) fn set_alive(&self, alive: bool) {
```

with:

```rust

    /// Whether the agent runs but does not take text yet.
    pub(crate) fn set_opening(&self, is_opening: bool) {
        self.0.lock().expect("transport recording").is_opening = is_opening;
    }

    /// The last input did not get to the agent whole.
    pub(crate) fn cut_the_last_input(&self) {
        self.0.lock().expect("transport recording").has_cut_an_input = true;
    }

    /// The agent ends by itself, and only its shutdown shows that the last input was
    /// cut.
    pub(crate) fn end_in_an_input(&self) {
        let mut state = self.0.lock().expect("transport recording");
        state.alive = false;
        state.cuts_an_input_at_the_end = true;
    }

    pub(crate) fn set_alive(&self, alive: bool) {
```

In `src/tui/app_brain/tests/fixtures/recording.rs`, replace:

```rust
            .push(to_bytes(&input));
        Ok(())
    }
```

with:

```rust
            .push(to_bytes(&input));
        Ok(())
    }

    fn takes_pastes(&self) -> bool {
        !self
            .recording
            .0
            .lock()
            .expect("transport recording")
            .is_opening
    }

    fn has_cut_an_input(&mut self) -> bool {
        let mut state = self.recording.0.lock().expect("transport recording");
        std::mem::take(&mut state.has_cut_an_input)
    }
```

In `src/tui/app_brain/tests/fixtures/recording.rs`, replace:

```rust
        state.shutdowns += 1;
```

with:

```rust
        state.shutdowns += 1;
        state.has_cut_an_input |= state.cuts_an_input_at_the_end;
```

In `src/tui/app_brain/tests/manual_session/requests.rs`, replace:

```rust

struct FailingSendTransport;
```

with:

```rust

/// The agent has said that its session started, and its composer is not open
/// yet. Text sent now would be lost.
#[test]
fn a_request_waits_until_the_agent_takes_text() {
    let temporary = tempfile::tempdir().unwrap();
    let cli = Cli::parse_from(["tasks"]);
    let mut app = test_app(&temporary, &cli, AgentKind::Claude);
    let recording = TransportRecording::default();
    recording.set_opening(true);
    app.brain.replace_brain_transport(recording.transport());
    assert!(app.open_or_focus_brain(None));
    publish_claude_ready(&mut app);

    assert!(app.open_or_focus_brain(Some("too early")));
    app.tick_manual_sessions();

    assert_eq!(recording.inputs().len(), 0);
    assert_eq!(app.status.error(), None);

    recording.set_opening(false);
    app.tick_manual_sessions();
    app.tick_manual_sessions();

    let sent = recording.inputs();
    assert_eq!(sent.len(), 1, "sent {} times", sent.len());
    assert!(String::from_utf8_lossy(&sent[0]).contains("too early"));
}

#[test]
fn a_new_conversation_is_refused_until_the_agent_takes_text() {
    let temporary = tempfile::tempdir().unwrap();
    let cli = Cli::parse_from(["tasks"]);
    let mut app = test_app(&temporary, &cli, AgentKind::Claude);
    let recording = TransportRecording::default();
    recording.set_opening(true);
    app.brain.replace_brain_transport(recording.transport());
    assert!(app.open_or_focus_brain(None));
    publish_claude_ready(&mut app);

    app.start_new_conversation();

    assert_eq!(recording.inputs().len(), 0);
    assert_eq!(
        super::readiness_queue::flash_text(&app),
        Some("Session is not ready for a new conversation.")
    );

    recording.set_opening(false);
    app.tick_manual_sessions();
    app.tick_manual_sessions();
    assert_eq!(recording.inputs().len(), 0, "it happened later by itself");

    app.start_new_conversation();
    assert_eq!(recording.inputs().len(), 1);
}

const CUT_PROMPT_MESSAGE: &str = "Claude: the agent did not get all of the text";

fn app_with_a_prompt_on_its_way(temporary: &tempfile::TempDir) -> (App, TransportRecording) {
    let cli = Cli::parse_from(["tasks"]);
    let mut app = test_app(temporary, &cli, AgentKind::Claude);
    let recording = TransportRecording::default();
    app.brain.replace_brain_transport(recording.transport());
    assert!(app.open_or_focus_brain(None));
    publish_claude_ready(&mut app);
    assert!(app.open_or_focus_brain(Some("MARKER-7f3a")));
    app.tick_manual_sessions();
    assert_eq!(recording.inputs().len(), 1);
    (app, recording)
}

/// Another tab's failure comes after it in the same tick. Only the prompt needs a
/// person.
#[test]
fn a_cut_prompt_is_said_before_any_other_failure_and_never_sent_again() {
    let temporary = tempfile::tempdir().unwrap();
    let (mut app, recording) = app_with_a_prompt_on_its_way(&temporary);
    let other = TransportRecording::default();
    app.brain.replace_manual_transport(other.transport());
    app.start_manual_session(name("Atlas"));

    recording.cut_the_last_input();
    recording.fail_a_transfer("the program's input could not be written");
    other.fail_a_transfer("the program's output could not be read");
    app.tick_manual_sessions();

    let shown = super::readiness_queue::flash_text(&app);
    assert_eq!(shown, Some(CUT_PROMPT_MESSAGE));
    app.tick_manual_sessions();
    app.tick_manual_sessions();
    assert_eq!(recording.inputs().len(), 1);
}

#[test]
fn a_prompt_cut_by_the_end_of_its_agent_is_said() {
    let temporary = tempfile::tempdir().unwrap();
    let (mut app, recording) = app_with_a_prompt_on_its_way(&temporary);

    recording.end_in_an_input();
    app.tick_manual_sessions();
    app.tick_manual_sessions();

    assert_eq!(recording.shutdowns(), 1);
    let shown = super::readiness_queue::flash_text(&app);
    assert_eq!(shown, Some(CUT_PROMPT_MESSAGE));
}

struct FailingSendTransport;
```

- [ ] **Step 2: Watch them fail**

Run:

```sh
cargo test --profile fast-test --lib manual_session::requests
```

Expected: FAIL. The four new tests fail, the others pass. The controller refuses a
text that comes too early, and brain drops it. The other tab's failure stands where the
prompt's belongs, and nothing says that the ended agent had lost one.

- [ ] **Step 3: Ask before sending, and say what was cut**

The tick asks again 50 ms later.

In `src/tui/app_brain/launch/session.rs`, replace:

```rust
        }
        let mut all_ok = true;
```

with:

```rust
        }
        // Text sent before the composer is open can be lost, so it stays queued
        // and the next tick looks again.
        if !self
            .brain
            .main_controller()
            .is_some_and(crate::agent::AgentController::takes_text)
        {
            return true;
        }
        let mut all_ok = true;
```

In `src/tui/app_brain/launch.rs`, replace:

```rust
        if !matches!(
            self.brain.active_phase(active_tab),
            Some(crate::tui::state::AdmissionPhase::Live)
        ) {
```

with:

```rust
        let takes_text = self
            .active_brain_controller()
            .is_none_or(AgentController::takes_text);
        if !takes_text
            || !matches!(
                self.brain.active_phase(active_tab),
                Some(crate::tui::state::AdmissionPhase::Live)
            )
        {
```

An agent that ended is asked once more when its tab gives it up.

In `src/tui/state/brain.rs`, replace:

```rust
    session_actor: Option<ActorContext>,
    #[cfg(test)]
```

with:

```rust
    session_actor: Option<ActorContext>,
    /// Whether an agent that is gone did not get all of its text.
    has_incomplete_text: bool,
    #[cfg(test)]
```

In `src/tui/state/brain.rs`, replace:

```rust
            session_actor: None,
            #[cfg(test)]
```

with:

```rust
            session_actor: None,
            has_incomplete_text: false,
            #[cfg(test)]
```

A guard compares the fields of this struct with a list.

In `tests/tui_state_aggregates_architecture/support/constants.rs`, replace:

```rust
    "session_actor",
    "brain_transport_override",
```

with:

```rust
    "session_actor",
    "has_incomplete_text",
    "brain_transport_override",
```

In `src/tui/state/brain.rs`, replace:

```rust
    pub(in crate::tui) fn take_main_controller_only(&mut self) -> Option<AgentController> {
        self.session_actor = None;
        self.brain_turn_active = false;
        self.main.take()
    }
```

with:

```rust
    pub(in crate::tui) fn take_main_controller_only(&mut self) -> Option<AgentController> {
        self.session_actor = None;
        self.brain_turn_active = false;
        let mut controller = self.main.take();
        self.note_incomplete_text(&mut controller);
        controller
    }
```

In `src/tui/state/brain.rs`, replace:

```rust
        self.session_tabs.take_manual_controller_only(id)
    }
```

with:

```rust
        let mut controller = self.session_tabs.take_manual_controller_only(id);
        self.note_incomplete_text(&mut controller);
        controller
    }
```

In `src/tui/state/brain.rs`, replace:

```rust
    /// Failed reads and writes of every open agent since the last call.
    pub(crate) fn take_transfer_errors(&mut self) -> Vec<AgentError> {
        self.main
            .iter_mut()
            .chain(self.session_tabs.controllers_mut())
            .flat_map(|controller| std::iter::from_fn(|| controller.take_error()))
            .collect()
    }
```

with:

```rust
    /// Failed reads and writes of every open agent since the last call, and text that
    /// did not get to an agent whole, also one that is gone.
    pub(crate) fn take_transfer_errors(&mut self) -> Vec<AgentError> {
        let of_the_gone =
            std::mem::take(&mut self.has_incomplete_text).then_some(AgentError::IncompleteText);
        self.main
            .iter_mut()
            .chain(self.session_tabs.controllers_mut())
            .flat_map(|controller| std::iter::from_fn(|| controller.take_error()))
            .chain(of_the_gone)
            .collect()
    }

    /// Keeps what an agent that goes would have said about its text.
    fn note_incomplete_text(&mut self, controller: &mut Option<AgentController>) {
        self.has_incomplete_text |= controller.as_mut().is_some_and(|controller| {
            std::iter::from_fn(|| controller.take_error())
                .any(|error| error == AgentError::IncompleteText)
        });
    }
```

In `src/tui/app_manual_session/lifecycle.rs`, replace:

```rust
use crate::agent::SessionStore;
```

with:

```rust
use crate::agent::{AgentError, SessionStore};
```

In `src/tui/app_manual_session/lifecycle.rs`, replace:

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
```

with:

```rust
    /// Says when text did not get to an agent, or its output did not get here.
    /// There is room for one message, and the log has the others. Text that was cut
    /// comes first: only a person can see to that.
    fn report_transfer_errors(&mut self) {
        let errors = self.brain.take_transfer_errors();
        let shown = errors
            .iter()
            .find(|error| **error == AgentError::IncompleteText)
            .or_else(|| errors.last());
        if let Some(error) = shown {
            self.status.set_flash(FlashKind::Error(format!(
                "{}: {error}",
                self.context.agent_kind().label()
            )));
        }
    }
```

- [ ] **Step 4: Watch them pass**

Run:

```sh
cargo test --profile fast-test --lib app_brain
cargo test --profile fast-test --test tui_state_aggregates_architecture
```

Expected: PASS.

- [ ] **Step 5: Bring the docs along**

In `docs/architecture.md`, replace:

```markdown
loop so follow-ups wait until `lifecycle/ready` arrives.
```

with:

```markdown
loop so follow-ups wait until `lifecycle/ready` arrives. A queued prompt also waits
until `AgentController::takes_text()`. An agent asks for marked pastes when its
composer is open, and has 5 seconds from its start to do so.
```

In `docs/decisions.md`, replace:

```markdown
  may still run.
```

with:

```markdown
  may still run.
- **Text waits for an open composer.** `lifecycle/ready` says that a session started.
  An agent asks for marked pastes a moment later, when it reads its input, and text
  sent in between was lost. Prompts stay in the queue until then. A new conversation
  is refused at once with a message, and a person asks for it again: done later by
  itself, it would end one that went on. An agent that never asks gets its text
  without marks after 5 seconds, each line break as the key that adds a line.
- **A prompt that was cut is said, and never sent again.** The agent may have a part of
  it, or may have begun to work on it. The status line has one place, so this stands in
  it before any other failure of the same tick. The message holds no text of the prompt.
```

In `docs/integrations.md`, replace:

```markdown
deferred until that first turn begins). `poll_pending_launches()` drains
```

with:

```markdown
deferred until that first turn begins). Every payload also waits until
`AgentController::takes_text()`: the agent has asked for marked pastes, or 5 seconds
have passed since its start. The next tick looks again. `poll_pending_launches()` drains
```

In `docs/integrations.md`, replace:

```markdown
its submit key would send what the person has already typed.
```

with:

```markdown
its submit key would send what the person has already typed. An agent that has not
asked for mode 2004 5 seconds after its start gets the text as typed keys instead,
with `Ctrl+J` for a line break, which all four bind to a new line.
```

- [ ] **Step 6: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add Cargo.toml Cargo.lock src tests docs
git commit -m "fix: keep a prompt until the agent takes text (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 4: Finish

**Files:** none.

- [ ] **Step 1: Check what is left**

```sh
rg -n 'reference_adapter\b|AgentAction|create_agent_pane|create_pane_from_command|scroll_to_bottom' \
  src tests docs --glob '!docs/superpowers'
rg -n '\bAgentTransport for' src tests
```

Expected: nothing from the first: `docs/superpowers` keeps old plans as they
were. The second finds `PaneTransport` in `src/agent/pane.rs` and
`ScriptedTransport` in `tests/support/scripted_agent.rs`.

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
  --supported-dir "$SUPPORTED" --results "$RESULTS/toolkit-agent-control-m1.jsonl"
python3 -B scripts/check_m2_sessions.py --matrix all --brain target/release/brain \
  --lease-brain target/test-leases/fast-test/brain \
  --supported-dir "$SUPPORTED" --results "$RESULTS/toolkit-agent-control-m2.jsonl"
```

Expected: every case `PASS`. For one flaky case, `--cases <name>` runs it alone.

- [ ] **Step 4: Needs a person: use it once**

This holds nothing back. The matrices use throwaway homes. Someone whose agents
are signed in opens brain with `target/release/brain -w <workspace>` and, for
each agent they use,

- sends a prompt from the tasks view the moment the agent's tab opens: it waits
  for the composer and then arrives whole;
- starts a new session from the panel: the old text is gone;
- quits brain while the agent works: brain ends at once, and no agent is left in
  `ps`.

- [ ] **Step 5: Push**

```sh
git push -u origin HEAD
git log --oneline origin/main..HEAD
```

Expected: three commits, each with its version. The repository has no CI
workflow, so Steps 2 and 3 are the checks.

Landing means brain's agents run on the toolkit from the launch to the last key,
and `m13-brain-style` can follow.
