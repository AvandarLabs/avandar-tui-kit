# `m8-dif-agent` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** dif starts, resumes and types to Claude Code and Codex through the
toolkit, and the toolkit's queue decides which review comments are due.

**Architecture:** `App.llm` becomes an `AgentController` around the agent's
pane. `src/agent.rs` says which two agents there are and how one is started, and
two new files hold what `App` does with the session: `app/session.rs` starts it,
and `app/prompts.rs` types into it. A request of the reviewer waits in a short
list until the session can take text. A review comment is in the toolkit's
`PromptQueue` until its prompt was written.

**Tech Stack:** Rust edition 2024, `avandar-tui-kit` with `agent`, `mouse`,
`pty`, `resume-evidence`, `tasks`, `term`, `uuid` and `widgets`, from one commit
of `AvandarLabs/avandar-tui-kit`.

**Repository:** `AvandarLabs/avandar`. Every path is relative to the
repository's root, and the app is in `apps/difit-wrapper/`.

**Specs:** [roadmap, M8](../specs/roadmap.md#m8-avandar-tui-agent),
[the adoption](../specs/avandar-tui-agent.md#dif-m8-dif-agent),
[evidence](../specs/avandar-tui-agent.md#evidence),
[the controller](../specs/avandar-tui-agent.md#the-controller),
[when text can be sent](../specs/avandar-tui-agent.md#when-text-can-be-sent),
[the queue](../specs/avandar-tui-agent.md#the-queue) and
[the pane transport](../specs/avandar-tui-agent.md#the-pane-transport).

---

## Before you start

Work on a branch from `develop`, for example `feat/dif-agent`. While the pull
request of `m7-dif-panes` is open, start from its branch instead, and rebase
when it is merged.

| Needs | Command | Expected |
| --- | --- | --- |
| `m8-agent-control`, on the toolkit's `main` | `git clone --quiet --depth 1 https://github.com/AvandarLabs/avandar-tui-kit "$TOOLKIT" && grep -nE '^(agent\|resume-evidence\|uuid) = ' "$TOOLKIT/crates/avandar-tui-kit/Cargo.toml"`, after `export TOOLKIT="$(mktemp -d)/avandar-tui-kit"` | Three lines |
| `m7-dif-panes` | `grep -rn 'fn type_prompt' apps/difit-wrapper/src/tui/app/llm.rs` | One line |
| dif at its base passes | `cargo test --lib` in `apps/difit-wrapper` | PASS, 615 tests |

Tests that run a program in a pane start `$SHELL -ic` and wait up to 10 seconds.
A slow shell profile fails them. With zsh, `export ZDOTDIR="$(mktemp -d)"` gives
the tests an empty profile.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| The items under [Consumes](#consumes) exist with these signatures, at the root of `avandar_tui_kit::agent` | Read `$TOOLKIT/crates/avandar-tui-agent/src/lib.rs` and the files it names | Use the name the crate has. A missing item or another meaning is a toolkit change: stop and say so. |
| `take_send_results` still has the results of the old session after a shutdown and a new launch | Its documentation in `$TOOLKIT/crates/avandar-tui-agent/src/controller/mod.rs` | `send_all_gives_a_new_session_the_comment_the_last_one_has_in_part` fails. Take the results in `restart_llm`, before the launch. |
| An ended pane stays, and nothing starts a session in it again | `an_ended_session_takes_no_input_and_ctrl_n_does_nothing` in `src/tui/app/pane_tests.rs` | Stop. That behavior stays as it is. |
| The dif files have the shape `m7-dif-panes` left | Every edit below finds its text once | Apply the edit by its meaning |

## Interfaces

### Consumes

```rust
// avandar_tui_kit::agent
pub trait AgentAdapter { fn key(&self) -> AgentKey; /* and what the crate asks it */ }
impl ClaudeCodeAdapter {
    pub const fn new() -> Self;
    pub fn with_submit_settle(self, submit_settle: Duration) -> Self;
}
impl CodexAdapter { pub const fn new() -> Self; }
impl SessionId {
    pub fn new(id: impl Into<String>) -> Result<Self, AgentError>;
    pub fn new_random() -> Self; // with `uuid`
    pub fn as_str(&self) -> &str;
}
pub enum SessionPlan {
    Fresh { session_id: Option<SessionId> },
    Resume { session_id: SessionId },
}
impl LaunchRequest { pub fn new(working_directory: impl Into<PathBuf>, session: SessionPlan) -> Self; }
// Fields dif sets: command, method, first_prompt
pub enum LaunchMethod { UserShell { is_login: bool, is_interactive: bool }, /* others */ }
pub struct LaunchSpec { pub session_id: Option<SessionId>, pub command: LaunchCommand, /* others */ }
pub fn quote_for_user_shell(text: &str) -> String;
// with `resume-evidence`
impl<'a> EvidenceSources<'a> {
    pub fn new(
        working_directory: &'a Path,
        home: Option<&'a Path>,
        read_variable: &'a dyn Fn(&str) -> Option<String>,
    ) -> Self;
}
pub fn find_resume_evidence(
    agent: AgentKey,
    session_id: &SessionId,
    sources: &EvidenceSources<'_>,
) -> ResumeEvidence;
pub fn plan_session(
    saved_id: Option<SessionId>,
    evidence: ResumeEvidence,
    fresh_id: Option<SessionId>,
) -> SessionPlan;

impl PaneTransport {
    pub fn new(pane: Pane, environment: PaneEnvironment) -> Self;
    pub const fn pane(&self) -> &Pane;
    pub const fn pane_mut(&mut self) -> &mut Pane;
}
impl<T: AgentTransport> AgentController<T> {
    pub fn new(adapter: Arc<dyn AgentAdapter>, transport: T) -> Self;
    pub fn adapter(&self) -> &Arc<dyn AgentAdapter>;
    pub const fn transport(&self) -> &T;
    pub const fn transport_mut(&mut self) -> &mut T;
    pub fn prepare(&self, request: &LaunchRequest) -> Result<LaunchSpec, AgentError>;
    pub fn launch(&mut self, request: &LaunchRequest, now: Instant) -> Result<LaunchSpec, AgentError>;
    pub fn status(&self) -> AgentStatus;
    pub fn paste_mode(&self, now: Instant) -> Option<PasteMode>;
    pub fn send_prompt(&mut self, text: &str, now: Instant) -> Result<SendId, AgentError>;
    pub fn run_command(&mut self, name: &str, text: &str, now: Instant) -> Result<SendId, AgentError>;
    pub fn take_send_results(&mut self) -> Vec<SendResult>;
    pub fn shutdown(&mut self) -> Result<(), AgentError>;
}

pub enum DeliveryMode { Eager, Hold, SendAll }
pub struct QueueSelection<'a, T> { pub prompts: Vec<Vec<&'a T>>, pub held_ids: Vec<String> }
pub enum PromptOutcome {
    Sent { item_ids: Vec<String> },
    Returned { item_ids: Vec<String> },
    Uncertain { item_ids: Vec<String> },
}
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
    pub fn mark_pending(&mut self, send_id: SendId, item_ids: impl IntoIterator<Item = String>);
    pub fn settle(&mut self, result: SendResult) -> Option<PromptOutcome>;
    pub fn put_back(&mut self, item_ids: impl IntoIterator<Item = String>);
}
impl ReplyWatcher {
    pub fn new() -> Self;
    pub fn observe<'a, T>(&mut self, replies: &'a [T], to_id: impl Fn(&T) -> &str) -> Vec<&'a T>;
}
```

### Produces

```rust
// src/agent.rs
pub type LlmSession = AgentController<PaneTransport>;
pub enum AgentKind { Claude, Codex }
impl AgentKind {
    pub const fn label(self) -> &'static str;
    pub fn create_adapter(self) -> Arc<dyn AgentAdapter>;
}
pub fn create_llm_session(adapter: Arc<dyn AgentAdapter>) -> LlmSession;
pub fn create_launch_request(repo_root: &Path, command: &str, session: SessionPlan) -> LaunchRequest;
pub fn plan_launch(
    adapter: &dyn AgentAdapter,
    repo_root: &Path,
    saved_id: Option<SessionId>,
    read_variable: &dyn Fn(&str) -> Option<String>,
) -> SessionPlan;
// src/inject/prompt.rs
pub struct Prompt { pub skill: Option<String>, pub text: String }
impl Prompt { pub const fn from_text(text: String) -> Self; }
impl PromptTarget {
    pub fn prepare(&self) -> Prompt;
    pub fn critique(&self) -> Prompt;
    pub fn regenerate_guide(&self) -> Prompt;
    pub fn respond(&self, comments: &[&PendingComment]) -> Prompt;
}
// src/inject/dispatch.rs
pub fn open_comments(doc: &ThreadsDoc) -> Vec<PendingComment>;
pub fn human_message_ids(doc: &ThreadsDoc) -> impl Iterator<Item = String> + '_;
pub struct AgentReply<'a> { pub id: &'a str, pub location: String }
pub fn agent_replies(snapshot: &Snapshot) -> Vec<AgentReply<'_>>;
// src/tui/app
pub struct App {
    pub llm: LlmSession,
    pub waiting_prompts: VecDeque<Prompt>,
    pub comment_queue: PromptQueue,
    pub uncertain_comments: Vec<String>,
    pub reply_watcher: ReplyWatcher, // the toolkit's
    /* and what it had, without `dispatcher` */
}
impl App {
    pub const fn llm_pane(&self) -> &Pane;
    pub const fn llm_pane_mut(&mut self) -> &mut Pane;
    pub fn llm_alive(&self) -> bool;
    pub(crate) fn launch_llm(&mut self);
    pub(crate) fn restart_llm(&mut self, prompt: &str) -> anyhow::Result<()>;
    pub(crate) fn type_prompt(&mut self, prompt: Prompt);
    pub fn send_waiting_prompts(&mut self, now: Instant);
    pub fn inject_pending(&mut self, now: Instant);
}
```

## Files

| File, under `apps/difit-wrapper/` | Create, change or delete | What it holds |
| --- | --- | --- |
| `Cargo.toml`, `Cargo.lock` | Change | Three more features of the toolkit |
| `src/agent.rs`, `src/agent_tests.rs`, `src/lib.rs` | Create, change | dif's two agents, a launch request, and resume or fresh |
| `src/session.rs`, `src/tui/startup/llm_command.rs`, `src/tui/keymap.rs` | Delete | The toolkit builds the command line, looks for a conversation, and types prompts |
| `src/inject/dispatcher.rs`, `src/inject/reply_watcher.rs`, `src/inject/mod.rs` | Delete, change | The toolkit's `PromptQueue` and `ReplyWatcher` |
| `src/tui/app/session.rs`, `app/session_tests.rs` | Create | The session's pane, the idle first launch, and starting again |
| `src/tui/app/prompts.rs`, `app/prompts_tests.rs` | Create | What is typed into the session, and what became of it |
| `src/inject/prompt.rs`, `src/inject/dispatch.rs`, `src/inject/mode.rs` | Change | A prompt is a skill and its words. Open comments and replies are only picked here. |
| `src/shell_pane.rs`, `src/difit/server.rs`, `src/tui/open_target.rs` | Change | The environment of a pane has a name, and quoting is the toolkit's |
| `src/tui/app/llm.rs`, `app/mod.rs`, `app/review_surface.rs`, `app/scroll.rs`, `app/select.rs`, `src/tui/draw.rs`, `src/tui/event_loop.rs`, `src/tui/mod.rs`, `src/tui/shortcuts.rs`, `src/tui/start_review/control.rs`, `start_review/draw.rs`, `start_review/modal.rs`, `src/tui/startup/mod.rs`, `src/viewer_state/paths.rs` | Change | They use the session, its pane, or the new names |
| `src/tui/app/color_tests.rs`, `app/forward_tests.rs`, `app/llm_tests.rs`, `app/pane_tests.rs`, `app/select_tests.rs`, `app/typing_tests.rs`, `tests/protocol_git_addressing.rs` | Change | An agent in a test is started the way dif starts one |
| `docs/architecture.md`, `docs/data-model.md`, `docs/features.md`, `docs/integrations.md`, `docs/testing.md`, `AGENTS.md` | Change | The session, the queue, and what is typed |

What becomes of the tests that go: the command line, its quoting, the saved
conversation's file, the baseline, bulk and eager selection and "once only" are
tests of the toolkit. dif keeps one test for each place where it uses them.

## Rules for this slice

- The rules are in the repository's `AGENTS.md` and in
  `apps/difit-wrapper/AGENTS.md`. Comments never mention a plan or an earlier
  version of the code.
- The words of every prompt, the choice of open comments and the wording of the
  panes stay dif's. `AgentKind` stays for that: dif says "Claude" where the
  toolkit says "Claude Code", and each agent has its own sign before a skill.
- After the agent has ended nothing starts another one: `Ctrl+N` does nothing,
  a review reports that no LLM pane is running, and comments made after that are
  neither counted nor typed. The one exception is a comment the session did not
  get: it is held for the next launch.
- A person's own keys, pastes and mouse go straight to the pane, not through the
  controller. The pane waits for marked pastes by itself.
- `select_tests.rs` is just under the app's limit of 400 lines. New tests go in
  the new files.
- Tests wait for what a pane shows or for a file, with a deadline, and give the
  session a later time instead of sleeping.
- No real agent program is started. The agents in the tests are shell commands.

## Tasks

Commands run in `apps/difit-wrapper` unless a step says otherwise.

### Task 1: The agents and how they start

**Files:** `src/agent_tests.rs`, `src/tui/app/session_tests.rs`,
`src/tui/app/select_tests.rs`, `src/tui/app/color_tests.rs`,
`src/tui/app/forward_tests.rs`, `src/tui/app/pane_tests.rs`,
`tests/protocol_git_addressing.rs`, `Cargo.toml`, `Cargo.lock`, `src/agent.rs`,
`src/session.rs`, `src/lib.rs`, `src/shell_pane.rs`, `src/difit/server.rs`,
`src/inject/dispatcher.rs`, `src/inject/prompt.rs`, `src/tui/app/session.rs`,
`src/tui/app/llm.rs`, `src/tui/app/mod.rs`, `src/tui/app/review_surface.rs`,
`src/tui/app/scroll.rs`, `src/tui/app/select.rs`, `src/tui/draw.rs`,
`src/tui/event_loop.rs`, `src/tui/keymap.rs`, `src/tui/open_target.rs`,
`src/tui/start_review/control.rs`, `src/tui/start_review/draw.rs`,
`src/tui/start_review/modal.rs`, `src/tui/startup/mod.rs`,
`src/tui/startup/llm_command.rs`, `src/viewer_state/paths.rs`

- [ ] **Step 1: Write the failing tests**

The configured command runs in the user's shell, a conversation goes on only
when something was said in it, and an id is saved only when dif chose it. The
agent of the second file is a shell function that writes down its arguments.

Create `apps/difit-wrapper/src/agent_tests.rs`:

```rust
//! How dif starts an agent, and when it continues a conversation.

use std::fs;

use avandar_tui_kit::agent::LaunchCommand;

use super::*;

#[test]
fn the_configured_command_runs_in_the_users_interactive_shell() {
    let session = SessionPlan::Resume {
        session_id: SessionId::new("saved").unwrap(),
    };
    let request =
        create_launch_request(Path::new("/work/it's here"), "claude --model opus", session);

    let llm = create_llm_session(AgentKind::Claude.create_adapter());
    let spec = llm.prepare(&request).unwrap();

    let LaunchCommand::Shell {
        shell_arguments,
        line,
        ..
    } = spec.command
    else {
        panic!("not a shell command");
    };
    assert_eq!(shell_arguments, ["-i", "-c"]);
    let start = r"cd -- '/work/it'\''s here' && claude --model opus ";
    assert!(line.starts_with(start) && line.contains("saved"), "{line}");
}

#[test]
fn a_saved_conversation_goes_on_only_once_something_was_said_in_it() {
    let config = tempfile::tempdir().unwrap();
    let project = config.path().join("projects/-work-app");
    fs::create_dir_all(&project).unwrap();
    let read_variable = |name: &str| {
        (name == "CLAUDE_CONFIG_DIR").then(|| config.path().to_string_lossy().into_owned())
    };
    let saved_id = SessionId::new("saved").unwrap();
    let adapter = ClaudeCodeAdapter::new();
    let plan = || {
        let saved_id = Some(saved_id.clone());
        plan_launch(&adapter, Path::new("/work/app"), saved_id, &read_variable)
    };

    for contents in [None, Some("{\"type\":\"summary\"}\n")] {
        if let Some(contents) = contents {
            fs::write(project.join("saved.jsonl"), contents).unwrap();
        }
        let SessionPlan::Fresh { session_id } = plan() else {
            panic!("continues a conversation with {contents:?}");
        };
        assert!(session_id.is_some_and(|id| id != saved_id));
    }

    fs::write(project.join("saved.jsonl"), "{\"type\":\"user\"}\n").unwrap();
    assert_eq!(
        plan(),
        SessionPlan::Resume {
            session_id: saved_id.clone()
        }
    );
}
```

Create `apps/difit-wrapper/src/tui/app/session_tests.rs`:

```rust
//! How the LLM session starts, and what the next launch remembers of it.

use std::fs;

use super::super::select::tests::fixture;
use super::App;
use crate::agent::{AgentKind, create_llm_session};
use crate::shell_pane::tests::wait_until;

/// A shell function in the place of the agent. It writes its arguments to the
/// file `arguments`, one in a row.
const AGENT: &str = "\
    agent() { printf '%s\\n' \"$@\" > new; mv new arguments; exec sleep 30; }; agent";

/// Run `command` as the agent, without the arguments a real one gets.
pub(in super::super) fn run_agent(app: &mut App, command: &str) {
    app.llm_cmd = format!("{command} #");
    app.restart_llm("").unwrap();
}

/// The arguments the agent of `app` was started with. The next one starts with
/// none seen.
fn take_arguments(app: &App) -> Vec<String> {
    let file = app.repo_root.join("arguments");
    wait_until("the agent's arguments", || file.exists());
    let arguments = fs::read_to_string(&file).unwrap();
    fs::remove_file(file).unwrap();
    arguments.lines().map(str::to_owned).collect()
}

#[test]
fn a_launch_starts_idle_and_saves_the_id_for_the_next_one() {
    let (dir, mut app) = fixture();
    let saved = dir.path().join("claude-session");
    app.session_id_path = Some(saved.clone());
    app.llm = create_llm_session(AgentKind::Claude.create_adapter());
    app.llm_cmd = AGENT.into();

    app.launch_llm();

    let id = fs::read_to_string(saved).unwrap();
    assert_eq!(take_arguments(&app), ["--session-id", id.as_str()]);
}

#[test]
fn ctrl_n_starts_a_conversation_of_its_own_with_the_orientation() {
    let (dir, mut app) = fixture();
    let saved = dir.path().join("claude-session");
    app.session_id_path = Some(saved.clone());
    app.prompts.comparison = "develop".into();
    app.llm_cmd = AGENT.into();
    let mut earlier_id = String::new();

    for _ in 0..2 {
        app.new_llm_session();

        let id = fs::read_to_string(&saved).unwrap();
        assert_ne!(id, earlier_id);
        let arguments = take_arguments(&app);
        assert_eq!(arguments[..3], ["--session-id", id.as_str(), "--"]);
        assert!(arguments[3].contains("review-respond"), "{arguments:?}");
        assert!(arguments[3].contains("comparison develop"), "{arguments:?}");
        earlier_id = id;
    }
}

#[test]
fn codex_picks_its_own_ids_so_none_is_saved() {
    let (dir, mut app) = fixture();
    let saved = dir.path().join("codex-session");
    app.session_id_path = Some(saved.clone());
    app.agent_kind = AgentKind::Codex;
    app.llm = create_llm_session(AgentKind::Codex.create_adapter());
    app.llm_cmd = AGENT.into();

    app.restart_llm("$review-prep .").unwrap();

    assert_eq!(take_arguments(&app), ["--", "$review-prep ."]);
    assert!(!saved.exists());
}
```

- [ ] **Step 2: Start the agents of the other tests like dif does**

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust

use crate::bridge::live::BridgeLive;
```

with:

```rust

use crate::agent::{AgentKind, create_llm_session};
use crate::bridge::live::BridgeLive;
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, delete:

```rust
use crate::session::AgentKind;
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
use crate::tui::app::create_change_debouncer;
```

with:

```rust
use crate::tui::app::{create_change_debouncer, session::tests::run_agent};
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, delete:

```rust
    let pane = || spawn_shell_pane("exec sleep 30", &repo_root).unwrap();
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
    let app = App {
        prompts: prompts.clone(),
        llm: pane(),
        difit: pane(),
```

with:

```rust
    let mut app = App {
        prompts: prompts.clone(),
        llm: create_llm_session(prompts.agent.create_adapter()),
        difit: spawn_shell_pane("exec sleep 30", dir.path()).unwrap(),
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
    };
    (dir, app)
```

with:

```rust
    };
    run_agent(&mut app, "exec sleep 30");
    (dir, app)
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
    app.llm.write_to_screen(&"history\n".repeat(64).into());
```

with:

```rust
    app.llm_pane_mut()
        .write_to_screen(&"history\n".repeat(64).into());
```

In `apps/difit-wrapper/src/tui/app/color_tests.rs`, delete:

```rust
use avandar_tui_kit::pty::{Pane, PaneSettings};
```

In `apps/difit-wrapper/src/tui/app/color_tests.rs`, replace:

```rust
use super::{App, fixture, frame};
```

with:

```rust
use super::{App, fixture, frame};
use crate::agent::create_llm_session;
```

In `apps/difit-wrapper/src/tui/app/color_tests.rs`, replace:

```rust
    app.llm = Pane::new(PaneSettings::default());
```

with:

```rust
    app.llm = create_llm_session(app.agent_kind.create_adapter());
```

In `apps/difit-wrapper/src/tui/app/forward_tests.rs`, replace:

```rust
use super::{App, Panel, fixture, frame};
```

with:

```rust
use super::{App, Panel, fixture, frame, run_agent};
```

In `apps/difit-wrapper/src/tui/app/forward_tests.rs`, replace:

```rust
    app.llm = spawn_shell_pane(&command, dir.path()).unwrap();
    let input = dir.path().join("input");
    wait_until("the agent's input file", || input.exists());
    wait_for_text(&app.llm, "ready");
```

with:

```rust
    run_agent(&mut app, &command);
    let input = dir.path().join("input");
    wait_until("the agent's input file", || input.exists());
    wait_for_text(app.llm_pane(), "ready");
```

In `apps/difit-wrapper/src/tui/app/forward_tests.rs`, replace:

```rust
    app.llm.write(&[PaneWrite::new(*b"~")]).unwrap();
```

with:

```rust
    app.llm_pane_mut().write(&[PaneWrite::new(*b"~")]).unwrap();
```

In `apps/difit-wrapper/src/tui/app/forward_tests.rs`, replace:

```rust
    wait_for_text(&app.llm, "second");
```

with:

```rust
    wait_for_text(app.llm_pane(), "second");
```

In `apps/difit-wrapper/src/tui/app/forward_tests.rs`, replace:

```rust
    assert!(app.llm.live_text().contains("file.rs:12 other"));
```

with:

```rust
    assert!(app.llm_pane().live_text().contains("file.rs:12 other"));
```

In `apps/difit-wrapper/src/tui/app/forward_tests.rs`, replace:

```rust
        app.llm.write_to_screen(&"file.rs:12 other".into());
```

with:

```rust
        app.llm_pane_mut()
            .write_to_screen(&"file.rs:12 other".into());
```

In `apps/difit-wrapper/src/tui/app/forward_tests.rs`, replace:

```rust
    app.llm.write_to_screen(&"file.rs:12".into());
```

with:

```rust
    app.llm_pane_mut().write_to_screen(&"file.rs:12".into());
```

In `apps/difit-wrapper/src/tui/app/pane_tests.rs`, replace:

```rust
use super::App;
use crate::shell_pane::spawn_shell_pane;
```

with:

```rust
use super::super::session::tests::run_agent;
use super::App;
```

In `apps/difit-wrapper/src/tui/app/pane_tests.rs`, replace:

```rust
    app.llm.write_to_screen(&family.into());
```

with:

```rust
    app.llm_pane_mut().write_to_screen(&family.into());
```

In `apps/difit-wrapper/src/tui/app/pane_tests.rs`, replace:

```rust
    let (dir, mut app) = fixture();
    let command = "exec sh -c 'trap \"\" HUP TERM; echo stubborn; while :; do sleep 1; done'";
    app.llm = spawn_shell_pane(command, dir.path()).unwrap();
    wait_for_text(&app.llm, "stubborn");
    let [agent, difit] = [&app.llm, &app.difit].map(|pane| pane.child_pid().unwrap());
```

with:

```rust
    let (_dir, mut app) = fixture();
    let command = "exec sh -c 'trap \"\" HUP TERM; echo stubborn; while :; do sleep 1; done'";
    run_agent(&mut app, command);
    wait_for_text(app.llm_pane(), "stubborn");
    let [agent, difit] = [app.llm_pane(), &app.difit].map(|pane| pane.child_pid().unwrap());
```

In `apps/difit-wrapper/tests/protocol_git_addressing.rs`, replace:

```rust
use avandar_tui_kit::pty::{Pane, PaneStatus};
```

with:

```rust
use avandar_tui_kit::agent::SessionPlan;
use avandar_tui_kit::pty::{Pane, PaneStatus};
use dif::agent::{AgentKind, create_launch_request, create_llm_session};
```

In `apps/difit-wrapper/tests/protocol_git_addressing.rs`, delete:

```rust
use dif::session::{AgentKind, Plan, build_llm_command};
```

In `apps/difit-wrapper/tests/protocol_git_addressing.rs`, replace:

```rust
    let llm = build_llm_command(
        root,
        AgentKind::Codex,
        "difit",
        &Plan::Fresh(String::new()),
        None,
    );
    let difit = build_command(root, &ComparisonKey::Uncommitted, 12345, "localhost", false);
    for (first, second) in [(&llm, &difit), (&difit, &llm)] {
        let command = format!("{first} > pty-output");
        let mut pane = spawn_shell_pane(&command, root).unwrap();
        assert_pty_output(&pane, root);
        let command = format!("{second} > pty-output");
        pane.spawn(&shell_command(&command, root)).unwrap();
        assert_pty_output(&pane, root);
```

with:

```rust
    let difit = build_command(root, &ComparisonKey::Uncommitted, 12345, "localhost", false);
    let command = format!("{difit} > pty-output");
    let mut pane = spawn_shell_pane(&command, root).unwrap();
    assert_pty_output(&pane, root);
    pane.spawn(&shell_command(&command, root)).unwrap();
    assert_pty_output(&pane, root);

    let mut llm = create_llm_session(AgentKind::Codex.create_adapter());
    for _ in 0..2 {
        let fresh = SessionPlan::Fresh { session_id: None };
        let request = create_launch_request(root, "difit > pty-output #", fresh);
        llm.launch(&request, std::time::Instant::now()).unwrap();
        assert_pty_output(llm.transport().pane(), root);
```

In `apps/difit-wrapper/tests/protocol_git_addressing.rs`, replace:

```rust
        &format!("#!/bin/sh\n{check}case \"$2\" in *unset*) exit 1;; esac\nexec /bin/sh \"$@\"\n"),
```

with:

```rust
        &format!("#!/bin/sh\n{check}case \"$*\" in *unset*) exit 1;; esac\nexec /bin/sh \"$@\"\n"),
```

- [ ] **Step 3: Run them**

Run:

```sh
cargo test --lib
```

Expected: FAIL to compile, with ``unresolved import `crate::agent` ``,
``cannot find `session` in `app` `` and
``no method named `llm_pane` found for struct `app::App` ``.

- [ ] **Step 4: Turn on the toolkit's agent parts**

In `apps/difit-wrapper/Cargo.toml`, replace:

```toml
# The terminal, the panes and their programs, the mouse, colors by role, text
# measured in cells, and work on threads of its own.
```

with:

```toml
# The terminal, the panes and their programs, the agents, the mouse, colors by
# role, text measured in cells, and work on threads of its own.
```

In `apps/difit-wrapper/Cargo.toml`, replace:

```toml
  "mouse",
  "pty",
  "tasks",
  "term",
  "widgets",
```

with:

```toml
  "agent",
  "mouse",
  "pty",
  "resume-evidence",
  "tasks",
  "term",
  "uuid",
  "widgets",
```

- [ ] **Step 5: Pin the toolkit to the newest commit of its `main`**

Run:

```sh
TOOLKIT_REV="$(git ls-remote https://github.com/AvandarLabs/avandar-tui-kit refs/heads/main | cut -f1)"
TOOLKIT_REV="$TOOLKIT_REV" perl -pi -e 's/(avandar-tui-kit", rev = ")[0-9a-f]{40}/$1$ENV{TOOLKIT_REV}/' Cargo.toml
cargo update -p avandar-tui-kit
git diff Cargo.toml Cargo.lock
```

Expected: a new commit in the toolkit's line of `Cargo.toml`. In the lockfile
`avandar-tui-agent` is new, every toolkit crate has that commit, and no other
package changes its version.

- [ ] **Step 6: Say which agents there are**

`plan_launch` gets its reader of the environment as an argument, so a test can
name a directory of its own.

Create `apps/difit-wrapper/src/agent.rs`:

```rust
//! The agents dif can run beside the diff, and how it starts one.
//!
//! The toolkit knows each agent's flags, keys and session files. This module
//! says which two agents there are, that they run in the user's own shell, and
//! whether the conversation of the last launch goes on.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use avandar_tui_kit::agent::{
    AgentAdapter, AgentController, ClaudeCodeAdapter, CodexAdapter, EvidenceSources, LaunchMethod,
    LaunchRequest, PaneTransport, ResumeEvidence, SessionId, SessionPlan, find_resume_evidence,
    plan_session,
};
use avandar_tui_kit::pty::{Pane, PaneSettings};

use crate::shell_pane::shell_environment;

/// The LLM session and the pane it runs in.
pub type LlmSession = AgentController<PaneTransport>;

/// Which LLM frontend the right pane is running.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentKind {
    /// Claude Code.
    Claude,
    /// OpenAI Codex.
    Codex,
}

impl AgentKind {
    /// Human label for UI copy.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Claude => "Claude",
            Self::Codex => "Codex",
        }
    }

    /// How this agent is started, resumed and typed into.
    #[must_use]
    pub fn create_adapter(self) -> Arc<dyn AgentAdapter> {
        match self {
            Self::Claude => Arc::new(ClaudeCodeAdapter::new()),
            Self::Codex => Arc::new(CodexAdapter::new()),
        }
    }
}

/// A session with nothing started yet, in an empty pane. The first draw gives
/// the pane its real size.
#[must_use]
pub fn create_llm_session(adapter: Arc<dyn AgentAdapter>) -> LlmSession {
    let pane = Pane::new(PaneSettings::default());
    AgentController::new(adapter, PaneTransport::new(pane, shell_environment()))
}

/// The configured `command` in the root of the review. It runs in the user's
/// interactive shell, so an alias for the agent works as it does at the prompt.
#[must_use]
pub fn create_launch_request(
    repo_root: &Path,
    command: &str,
    session: SessionPlan,
) -> LaunchRequest {
    let mut request = LaunchRequest::new(repo_root, session);
    command.clone_into(&mut request.command);
    request.method = LaunchMethod::UserShell {
        is_login: false,
        is_interactive: true,
    };
    request
}

/// Continues the conversation `saved_id` when the agent's own files show it
/// with at least one turn, and otherwise starts a new one. `read_variable`
/// reads the environment the agent gets.
#[must_use]
pub fn plan_launch(
    adapter: &dyn AgentAdapter,
    repo_root: &Path,
    saved_id: Option<SessionId>,
    read_variable: &dyn Fn(&str) -> Option<String>,
) -> SessionPlan {
    let home = read_variable("HOME").map(PathBuf::from);
    let sources = EvidenceSources::new(repo_root, home.as_deref(), read_variable);
    let evidence = saved_id.as_ref().map_or(ResumeEvidence::Missing, |id| {
        find_resume_evidence(adapter.key(), id, &sources)
    });
    plan_session(saved_id, evidence, Some(SessionId::new_random()))
}

#[cfg(test)]
#[path = "agent_tests.rs"]
mod tests;
```

Delete `apps/difit-wrapper/src/session.rs`.

In `apps/difit-wrapper/src/lib.rs`, replace:

```rust
//!   - [`session`]: pure builders for the LLM child command.
```

with:

```rust
//!   - [`agent`]: the agents dif can run, and how it starts one.
```

In `apps/difit-wrapper/src/lib.rs`, replace:

```rust

pub mod bridge;
```

with:

```rust

pub mod agent;
pub mod bridge;
```

In `apps/difit-wrapper/src/lib.rs`, delete:

```rust
pub mod session;
```

In `apps/difit-wrapper/src/shell_pane.rs`, replace:

```rust
//! resolve as they do at the prompt. dif uses two of these panes: one for the
//! difit server, whose output is a log, and one for the LLM session.
```

with:

```rust
//! resolve as they do at the prompt. The difit server runs in one, and its
//! output is the log.
```

In `apps/difit-wrapper/src/shell_pane.rs`, replace:

```rust
/// `$SHELL -ic <command>` in `cwd`, with dif's environment except the Git
/// variables that would point the child at another repository.
```

with:

```rust
/// `$SHELL -ic <command>` in `cwd`, with [`shell_environment`].
```

In `apps/difit-wrapper/src/shell_pane.rs`, replace:

```rust
        .with_environment(PaneEnvironment::inherited().with_excluded_names(CLEARED_GIT_ENV))
```

with:

```rust
        .with_environment(shell_environment())
}

/// dif's environment except the Git variables that would point a child at
/// another repository.
#[must_use]
pub fn shell_environment() -> PaneEnvironment {
    PaneEnvironment::inherited().with_excluded_names(CLEARED_GIT_ENV)
```

- [ ] **Step 7: Start the session, and start it again**

A launch looks for the saved conversation and types nothing. `Ctrl+N` always
starts a new one, with the orientation as its first prompt.

Create `apps/difit-wrapper/src/tui/app/session.rs`:

```rust
//! The LLM session: its pane, its first start, and starting it again.

use std::time::Instant;

use anyhow::Result;
use avandar_tui_kit::agent::{AgentError, AgentStatus, SessionId, SessionPlan};
use avandar_tui_kit::pty::Pane;
use avandar_tui_kit::widgets::style::theme::Role;

use crate::agent::{create_launch_request, plan_launch};
use crate::tui::mouse::Target;
use crate::viewer_state::llm_session::{read_session_id, write_session_id};

use super::App;

impl App {
    /// The pane of the LLM session. It stays when the session ends.
    #[must_use]
    pub const fn llm_pane(&self) -> &Pane {
        self.llm.transport().pane()
    }

    /// The pane of the LLM session, to scroll it or write to it.
    pub const fn llm_pane_mut(&mut self) -> &mut Pane {
        self.llm.transport_mut().pane_mut()
    }

    /// Whether the LLM session is running, as far as the system can say.
    #[must_use]
    pub fn llm_alive(&self) -> bool {
        matches!(
            self.llm.status(),
            AgentStatus::Running | AgentStatus::Unknown
        )
    }

    /// Start the LLM session of this launch: the one the last launch left, when
    /// its agent can still continue it, and otherwise a new one.
    ///
    /// Nothing is typed into it either way. A launch is not a request to review:
    /// `dif`'s job on startup is to show the diff, and a review only begins when
    /// the reviewer asks for one (the start-review modal, or a review skill
    /// invoked by hand). A resumed session keeps whatever context it already had.
    pub(crate) fn launch_llm(&mut self) {
        let saved_id = self.session_id_path.as_deref().and_then(read_session_id);
        let plan = plan_launch(
            self.llm.adapter().as_ref(),
            &self.repo_root,
            saved_id.and_then(|id| SessionId::new(id).ok()),
            &|name| std::env::var(name).ok(),
        );
        if let Err(error) = self.start_llm(plan, None) {
            let label = self.agent_kind.label();
            let error = anyhow::Error::from(error);
            let failure = format!("[dif] Failed to start {label}: {error:#}");
            self.log(Role::Error, &failure);
        }
    }

    /// End the LLM session and start a new one in its pane, which keeps its
    /// size and what it showed. The new session begins by working on `prompt`.
    /// A mouse gesture of the old session ends with it.
    pub(crate) fn restart_llm(&mut self, prompt: &str) -> Result<()> {
        self.mouse.forget_target(&Target::Agent);
        // The start refuses while anything of the old session is left.
        let _ = self.llm.shutdown();
        let plan = SessionPlan::Fresh {
            session_id: Some(SessionId::new_random()),
        };
        Ok(self.start_llm(plan, Some(prompt))?)
    }

    /// Start the session `plan` names and remember its id for the next launch.
    /// An agent that picks its own ids has none to remember.
    fn start_llm(&mut self, plan: SessionPlan, prompt: Option<&str>) -> Result<(), AgentError> {
        let mut request = create_launch_request(&self.repo_root, &self.llm_cmd, plan);
        request.first_prompt = prompt.map(str::to_owned);
        let started = self.llm.launch(&request, Instant::now())?;
        if let (Some(path), Some(id)) = (&self.session_id_path, &started.session_id) {
            let _ = write_session_id(path, id.as_str());
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "session_tests.rs"]
pub(super) mod tests;
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust

use crate::comparison::ComparisonKey;
```

with:

```rust

use crate::agent::{AgentKind, LlmSession};
use crate::comparison::ComparisonKey;
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, delete:

```rust
use crate::session::AgentKind;
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
mod select;
```

with:

```rust
mod select;
mod session;
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
    /// The LLM session on the right. The pane stays when the session ends.
    pub llm: Pane,
    /// Which LLM frontend the right pane is running.
    pub agent_kind: AgentKind,
    /// Configured command used to relaunch the LLM pane.
```

with:

```rust
    /// The LLM session on the right. Its pane stays when the session ends.
    pub llm: LlmSession,
    /// Which LLM frontend the right pane is running.
    pub agent_kind: AgentKind,
    /// Configured command that starts the LLM session.
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, delete:

```rust
use avandar_tui_kit::pty::{PaneStatus, PtyError};
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
use crate::shell_pane::shell_command;
use crate::tui::change_alert::{change_alert_for, change_author};
use crate::tui::keymap::send_prompt_to_pty;
use crate::tui::mouse::Target;
```

with:

```rust
use crate::tui::change_alert::{change_alert_for, change_author};
use crate::tui::keymap::send_prompt_to_pty;
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, delete:

```rust
    /// Whether the LLM session is running, as far as the system can say.
    #[must_use]
    pub fn llm_alive(&self) -> bool {
        matches!(
            self.llm.status(),
            Some(PaneStatus::Running | PaneStatus::Unknown)
        )
    }

```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
            send_prompt_to_pty(&mut self.llm, prompt, self.agent_kind);
            self.last_inject_at = Some(Instant::now());
        }
    }

    /// End the LLM session and run `command` in its pane, which keeps its size
    /// and what it showed. A mouse gesture of the old session ends with it.
    pub(crate) fn restart_llm(&mut self, command: &str) -> Result<(), PtyError> {
        self.mouse.forget_target(&Target::Agent);
        // The start refuses while anything of the old session is left.
        let _ = self.llm.shutdown();
        self.llm.spawn(&shell_command(command, &self.repo_root))
```

with:

```rust
            let agent_kind = self.agent_kind;
            send_prompt_to_pty(self.llm_pane_mut(), prompt, agent_kind);
            self.last_inject_at = Some(Instant::now());
        }
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
use crate::shell_pane::shell_command;
use crate::tui::startup::fresh_llm_command;
```

with:

```rust
use crate::inject::prompt::orientation_prompt;
use crate::shell_pane::shell_command;
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
    /// again with the orientation prompt from [`fresh_llm_command`]. The pane
    /// keeps its size and scrollback. Initial launch and resume start idle, and
    /// a session that has ended stays ended.
```

with:

```rust
    /// again on a new session that begins with the [`orientation_prompt`]. The
    /// pane keeps its size and scrollback. The first launch starts idle, and a
    /// session that has ended stays ended.
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
        write_log(&mut self.llm, &self.theme, Role::Warning, &starting);
        let command = fresh_llm_command(
            &self.repo_root,
            self.session_id_path.as_deref(),
            self.agent_kind,
            &self.llm_cmd,
            &self.prompts.comparison,
        );
        if let Err(error) = self.restart_llm(&command) {
            let failure = format!("[dif] Failed to start a new {label} session: {error}");
```

with:

```rust
        let theme = self.theme;
        write_log(self.llm_pane_mut(), &theme, Role::Warning, &starting);
        let prompt = orientation_prompt(&self.prompts.comparison);
        if let Err(error) = self.restart_llm(&prompt) {
            let failure = format!("[dif] Failed to start a new {label} session: {error:#}");
```

In `apps/difit-wrapper/src/tui/start_review/control.rs`, replace:

```rust
        write_log(&mut self.llm, &self.theme, Role::Info, starting);
```

with:

```rust
        let theme = self.theme;
        write_log(self.llm_pane_mut(), &theme, Role::Info, starting);
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust

use crate::bridge::live::BridgeLive;
```

with:

```rust

use crate::agent::{AgentKind, create_llm_session};
use crate::bridge::live::BridgeLive;
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, delete:

```rust
use crate::session::AgentKind;
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
mod llm_command;
mod surface;

pub(crate) use llm_command::fresh_llm_command;
use llm_command::spawn_llm;
```

with:

```rust
mod surface;

```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
    let mut app = create_app(target, surface, panes);
```

with:

```rust
    let mut app = create_app(target, surface, panes);
    app.launch_llm();
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, delete:

```rust
    llm: Pane,
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, delete:

```rust
        llm: spawn_llm(
            &target.repo_root,
            session_id_path.as_deref(),
            target.agent_kind,
            &target.llm_cmd,
        ),
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
        llm: panes.llm,
```

with:

```rust
        llm: create_llm_session(target.agent_kind.create_adapter()),
```

Delete `apps/difit-wrapper/src/tui/startup/llm_command.rs`.

- [ ] **Step 8: Use the session's pane**

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust
            Panel::Llm => &mut self.llm,
```

with:

```rust
            Panel::Llm => self.llm_pane_mut(),
```

In `apps/difit-wrapper/src/tui/app/select.rs`, replace:

```rust
                let _ = self.llm.write(&[PaneWrite::new(bytes)]);
```

with:

```rust
                let _ = self.llm_pane_mut().write(&[PaneWrite::new(bytes)]);
```

In `apps/difit-wrapper/src/tui/app/select.rs`, replace:

```rust
            agent: is_agent_shown.then(|| self.llm.surface()),
```

with:

```rust
            agent: is_agent_shown.then(|| self.llm.transport_mut().pane_mut().surface()),
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
use crate::session::AgentKind;
```

with:

```rust
use crate::agent::AgentKind;
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
    fit_pane(&mut app.llm, content);
    let view = PaneView::new(&app.llm)
```

with:

```rust
    fit_pane(app.llm_pane_mut(), content);
    let view = PaneView::new(app.llm_pane())
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
    use crate::session::AgentKind;
```

with:

```rust
    use crate::agent::AgentKind;
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, replace:

```rust
        let _ = app.llm.write_paste(text);
```

with:

```rust
        let _ = app.llm_pane_mut().write_paste(text);
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, replace:

```rust
    let _ = app.llm.write_key(k);
```

with:

```rust
    let _ = app.llm_pane_mut().write_key(k);
```

- [ ] **Step 9: Use the new names**

In `apps/difit-wrapper/src/difit/server.rs`, replace:

```rust
use crate::session::shell_quote;
use crate::shell_pane::spawn_shell_pane;
```

with:

```rust
use crate::shell_pane::spawn_shell_pane;
use avandar_tui_kit::agent::quote_for_user_shell;
```

In `apps/difit-wrapper/src/difit/server.rs`, replace:

```rust
        shell_quote(&local.display().to_string())
```

with:

```rust
        quote_for_user_shell(&local.display().to_string())
```

In `apps/difit-wrapper/src/difit/server.rs`, replace:

```rust
        shell_quote(&repo_root.display().to_string()),
```

with:

```rust
        quote_for_user_shell(&repo_root.display().to_string()),
```

In `apps/difit-wrapper/src/difit/server.rs`, replace:

```rust
        parts.push(shell_quote(&arg));
```

with:

```rust
        parts.push(quote_for_user_shell(&arg));
```

In `apps/difit-wrapper/src/difit/server.rs`, replace:

```rust
    parts.push(shell_quote(host));
```

with:

```rust
    parts.push(quote_for_user_shell(host));
```

In `apps/difit-wrapper/src/difit/server.rs`, replace:

```rust
                shell_quote(&local.display().to_string())
```

with:

```rust
                quote_for_user_shell(&local.display().to_string())
```

In `apps/difit-wrapper/src/tui/open_target.rs`, replace:

```rust
use crate::session::shell_quote;
```

with:

```rust
use avandar_tui_kit::agent::quote_for_user_shell;
```

In `apps/difit-wrapper/src/tui/open_target.rs`, replace:

```rust
    let nvim_cmd = format!("nvim '+{line}' {}", shell_quote(path));
```

with:

```rust
    let nvim_cmd = format!("nvim '+{line}' {}", quote_for_user_shell(path));
```

In `apps/difit-wrapper/src/inject/dispatcher.rs`, replace:

```rust
            agent: crate::session::AgentKind::Claude,
```

with:

```rust
            agent: crate::agent::AgentKind::Claude,
```

In `apps/difit-wrapper/src/inject/prompt.rs`, replace:

```rust
use crate::session::AgentKind;
```

with:

```rust
use crate::agent::AgentKind;
```

In `apps/difit-wrapper/src/tui/keymap.rs`, replace:

```rust
use crate::session::AgentKind;
```

with:

```rust
use crate::agent::AgentKind;
```

In `apps/difit-wrapper/src/tui/start_review/draw.rs`, replace:

```rust
                agent: crate::session::AgentKind::Claude,
```

with:

```rust
                agent: crate::agent::AgentKind::Claude,
```

In `apps/difit-wrapper/src/tui/start_review/modal.rs`, replace:

```rust
    use crate::inject::prompt::PromptTarget;
    use crate::session::AgentKind;
```

with:

```rust
    use crate::agent::AgentKind;
    use crate::inject::prompt::PromptTarget;
```

In `apps/difit-wrapper/src/viewer_state/paths.rs`, replace:

```rust
use crate::session::AgentKind;
```

with:

```rust
use crate::agent::AgentKind;
```

- [ ] **Step 10: Run the tests**

Run:

```sh
cargo test --lib
cargo test --test protocol_git_addressing
```

Expected: PASS, 603 tests in the library and 9 in the other file.

- [ ] **Step 11: Commit**

```sh
git add -A Cargo.toml Cargo.lock src tests
git commit -m "feat(difit-wrapper): start and resume the agent with avandar-tui-kit"
```

### Task 2: What dif says to the session

**Files:** `src/tui/app/typing_tests.rs`, `src/tui/app/forward_tests.rs`,
`src/tui/app/select_tests.rs`, `src/inject/prompt.rs`,
`src/tui/start_review/modal.rs`, `src/tui/app/prompts.rs`,
`src/inject/dispatcher.rs`, `src/tui/app/mod.rs`, `src/tui/app/session.rs`,
`src/tui/app/llm.rs`, `src/tui/app/review_surface.rs`,
`src/tui/start_review/control.rs`, `src/tui/event_loop.rs`,
`src/tui/startup/mod.rs`, `src/tui/keymap.rs`, `src/tui/mod.rs`,
`src/tui/shortcuts.rs`

- [ ] **Step 1: Write the failing tests**

A prompt is one paste, and the key that submits it comes 400 ms later. A prompt
waits for the composer of a session that starts, and `Ctrl+N` forgets what
waited for the old one. The recording agent now stops at a byte that no paste
has: the end mark of a paste contains the `~` it stopped at before.

In `apps/difit-wrapper/src/tui/app/typing_tests.rs`, replace:

```rust
//! What a person types and pastes, and who gets it.

use std::time::Instant;
```

with:

```rust
//! What a person types and pastes, what dif types, and who gets it.

use std::time::{Duration, Instant};
```

In `apps/difit-wrapper/src/tui/app/typing_tests.rs`, replace:

```rust
use super::{App, Panel};
```

with:

```rust
use super::{App, Panel};
use crate::inject::prompt::Prompt;
```

In `apps/difit-wrapper/src/tui/app/typing_tests.rs`, replace:

```rust
        "only the palette takes it"
    );
}
```

with:

```rust
        "only the palette takes it"
    );
}

#[test]
fn a_prompt_is_one_paste_and_the_key_that_submits_it_comes_400_ms_later() {
    let (dir, mut app) = with_recording_agent(PASTE_MODE);
    app.type_prompt(Prompt::from_text("one\ntwo".into()));
    app.critique_diff();

    app.send_waiting_prompts(Instant::now());

    assert_eq!(
        take_agent_input(&mut app, &dir.path().join("input")),
        b"\x1b[200~one\rtwo\x1b[201~\r/review-critique \x1b[200~.\x1b[201~\r"
    );
    let writes = app.llm_pane().recent_writes();
    let waits: Vec<Duration> = writes
        .windows(2)
        .map(|pair| pair[1].at.duration_since(pair[0].at))
        .collect();
    // The text and its key, then the skill, its text and its key.
    for wait in [waits[0], waits[2], waits[3]] {
        assert!(wait >= Duration::from_millis(400), "{waits:?}");
    }
}

#[test]
fn a_prompt_waits_for_the_composer_and_is_typed_plainly_when_it_never_asks() {
    let (dir, mut app) = with_recording_agent("");
    let now = Instant::now();
    app.type_prompt(Prompt::from_text("one\ntwo".into()));

    app.send_waiting_prompts(now);
    assert!(app.llm_pane().recent_writes().is_empty());

    app.send_waiting_prompts(now + Duration::from_secs(5));
    assert_eq!(
        take_agent_input(&mut app, &dir.path().join("input")),
        b"one\ntwo\r"
    );
}

#[test]
fn a_new_session_does_not_get_what_waited_for_the_old_one() {
    let (_dir, mut app) = with_recording_agent("");
    app.critique_diff();
    assert_eq!(app.waiting_prompts.len(), 1);

    app.new_llm_session();

    assert!(app.waiting_prompts.is_empty());
}
```

In `apps/difit-wrapper/src/tui/app/forward_tests.rs`, replace:

```rust
/// What the recording agent was sent before `marker`, which is sent now.
pub(super) fn take_agent_input(app: &mut App, input: &Path) -> Vec<u8> {
    app.llm_pane_mut().write(&[PaneWrite::new(*b"~")]).unwrap();
    wait_until("the agent's input", || {
        fs::read(input).unwrap().ends_with(b"~")
```

with:

```rust
/// A byte that nothing else sends.
const END: [u8; 1] = [0x05];

/// What the recording agent was sent before [`END`], which is sent now.
pub(super) fn take_agent_input(app: &mut App, input: &Path) -> Vec<u8> {
    app.llm_pane_mut().write(&[PaneWrite::new(END)]).unwrap();
    wait_until("the agent's input", || {
        fs::read(input).unwrap().ends_with(&END)
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
use super::{App, Panel};
use crate::tui::app::{create_change_debouncer, session::tests::run_agent};
```

with:

```rust
use crate::tui::app::{App, Panel, create_change_debouncer, session::tests::run_agent};
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
        storage,
```

with:

```rust
        storage,
        waiting_prompts: [].into(),
```

- [ ] **Step 2: Expect a skill and its words**

The lines a person would type stay the same, so the tests compare them as text.

In `apps/difit-wrapper/src/inject/prompt.rs`, replace:

```rust
        assert_eq!(claude().prepare(), "/review-prep develop");
        assert_eq!(claude().critique(), "/review-critique develop");
        assert_eq!(claude().regenerate_guide(), "/review-prep guide develop");
        assert_eq!(codex().prepare(), "$review-prep .");
        assert_eq!(codex().critique(), "$review-critique .");
        assert_eq!(codex().regenerate_guide(), "$review-prep guide .");
```

with:

```rust
        assert_eq!(claude().prepare().to_string(), "/review-prep develop");
        assert_eq!(claude().critique().to_string(), "/review-critique develop");
        assert_eq!(
            claude().regenerate_guide().to_string(),
            "/review-prep guide develop"
        );
        assert_eq!(codex().prepare().to_string(), "$review-prep .");
        assert_eq!(codex().critique().to_string(), "$review-critique .");
        assert_eq!(
            codex().regenerate_guide().to_string(),
            "$review-prep guide ."
        );
```

In `apps/difit-wrapper/src/inject/prompt.rs`, replace:

```rust
            target.prepare(),
```

with:

```rust
            target.prepare().to_string(),
```

In `apps/difit-wrapper/src/inject/prompt.rs`, replace:

```rust
            claude().respond(&[comment("thr-1", "drop this fallback")]),
```

with:

```rust
            claude()
                .respond(&[&comment("thr-1", "drop this fallback")])
                .to_string(),
```

In `apps/difit-wrapper/src/inject/prompt.rs`, replace:

```rust
                .respond(&[comment("thr-1", "x")])
```

with:

```rust
                .respond(&[&comment("thr-1", "x")])
                .to_string()
```

In `apps/difit-wrapper/src/inject/prompt.rs`, replace:

```rust
        let prompt = claude().respond(&[comment("thr-1", "a"), comment("thr-2", "b")]);
```

with:

```rust
        let prompt = claude()
            .respond(&[&comment("thr-1", "a"), &comment("thr-2", "b")])
            .to_string();
```

In `apps/difit-wrapper/src/inject/prompt.rs`, replace:

```rust
            claude().respond(&[comment("thr-1", "a")]),
            codex().respond(&[comment("thr-1", "a"), comment("thr-2", "b")]),
            orientation_prompt("develop"),
        ];
```

with:

```rust
            claude().respond(&[&comment("thr-1", "a")]),
            codex().respond(&[&comment("thr-1", "a"), &comment("thr-2", "b")]),
            Prompt::from_text(orientation_prompt("develop")),
        ]
        .map(|prompt| prompt.to_string());
```

In `apps/difit-wrapper/src/tui/start_review/modal.rs`, replace:

```rust
    fn modal() -> StartReviewModal {
        let target = PromptTarget {
            agent: AgentKind::Claude,
            comparison: "develop".to_owned(),
        };
        StartReviewModal::new(&target, "@ develop".to_owned())
```

with:

```rust
    fn target() -> PromptTarget {
        PromptTarget {
            agent: AgentKind::Claude,
            comparison: "develop".to_owned(),
        }
    }

    fn modal() -> StartReviewModal {
        StartReviewModal::new(&target(), "@ develop".to_owned())
```

In `apps/difit-wrapper/src/tui/start_review/modal.rs`, replace:

```rust
        assert_eq!(
            modal().confirm(),
            Outcome::Inject("/review-prep develop".to_owned())
        );
```

with:

```rust
        assert_eq!(modal().confirm(), Outcome::Inject(target().prepare()));
```

In `apps/difit-wrapper/src/tui/start_review/modal.rs`, replace:

```rust
            start_review_modal.confirm(),
            Outcome::Inject("/review-critique develop".to_owned())
```

with:

```rust
            start_review_modal.confirm(),
            Outcome::Inject(target().critique())
```

In `apps/difit-wrapper/src/tui/start_review/modal.rs`, replace:

```rust
            start_review_modal.answer(Choice::Critique),
            Outcome::Inject("/review-critique develop".to_owned())
```

with:

```rust
            start_review_modal.answer(Choice::Critique),
            Outcome::Inject(target().critique())
```

- [ ] **Step 3: Run them**

Run:

```sh
cargo test --lib
```

Expected: FAIL to compile, with
``unresolved import `crate::inject::prompt::Prompt` ``,
``no field `waiting_prompts` on type `app::App` `` and
``no method named `send_waiting_prompts` found for struct `app::App` ``.

- [ ] **Step 4: Make a prompt a skill and its words**

The skill's name is typed as keys, so the agent takes it for a command.

In `apps/difit-wrapper/src/inject/prompt.rs`, replace:

```rust
//! Build review skill prompts for Claude Code and Codex.
```

with:

```rust
//! Build review skill prompts for Claude Code and Codex.

use std::fmt;
```

In `apps/difit-wrapper/src/inject/prompt.rs`, replace:

```rust
use crate::agent::AgentKind;
```

with:

```rust
use crate::agent::AgentKind;

/// What dif says to the LLM in one turn. As text it is what a person would type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prompt {
    /// The skill it calls, such as `/review-prep`. Its name goes to the agent as
    /// keys, so that the agent sees a command and not a paste.
    pub skill: Option<String>,
    /// The words, after the skill if there is one.
    pub text: String,
}

impl Prompt {
    /// Words that call no skill.
    #[must_use]
    pub const fn from_text(text: String) -> Self {
        Self { skill: None, text }
    }
}

impl fmt::Display for Prompt {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(skill) = &self.skill {
            write!(formatter, "{skill} ")?;
        }
        formatter.write_str(&self.text)
    }
}
```

In `apps/difit-wrapper/src/inject/prompt.rs`, replace:

```rust
    fn skill(&self, name: &str) -> String {
        match self.agent {
            AgentKind::Claude => format!("/{name}"),
            AgentKind::Codex => format!("${name}"),
```

with:

```rust
    fn call(&self, name: &str, text: String) -> Prompt {
        let skill = match self.agent {
            AgentKind::Claude => format!("/{name}"),
            AgentKind::Codex => format!("${name}"),
        };
        Prompt {
            skill: Some(skill),
            text,
```

In `apps/difit-wrapper/src/inject/prompt.rs`, replace:

```rust
    pub fn prepare(&self) -> String {
        let skill = self.skill("review-prep");
        let comparison = &self.comparison;
        match comparison.as_str() {
            "walkthrough" | "guide" | "summary" | "cleanup" => {
                format!("{skill} Prepare the review for comparison {comparison}.")
            }
            _ => format!("{skill} {comparison}"),
        }
```

with:

```rust
    pub fn prepare(&self) -> Prompt {
        let comparison = &self.comparison;
        let text = match comparison.as_str() {
            "walkthrough" | "guide" | "summary" | "cleanup" => {
                format!("Prepare the review for comparison {comparison}.")
            }
            _ => comparison.clone(),
        };
        self.call("review-prep", text)
```

In `apps/difit-wrapper/src/inject/prompt.rs`, replace:

```rust
    pub fn critique(&self) -> String {
        format!("{} {}", self.skill("review-critique"), self.comparison)
```

with:

```rust
    pub fn critique(&self) -> Prompt {
        self.call("review-critique", self.comparison.clone())
```

In `apps/difit-wrapper/src/inject/prompt.rs`, replace:

```rust
    pub fn regenerate_guide(&self) -> String {
        format!("{} guide {}", self.skill("review-prep"), self.comparison)
```

with:

```rust
    pub fn regenerate_guide(&self) -> Prompt {
        self.call("review-prep", format!("guide {}", self.comparison))
```

In `apps/difit-wrapper/src/inject/prompt.rs`, replace:

```rust
    pub fn respond(&self, comments: &[PendingComment]) -> String {
        let invocation = self.skill("review-respond");
        if let [only] = comments {
            return format!(
                "{invocation} Comparison: {}. Handle only thread {}.\nNew review comment on {}:\n\"{}\"",
```

with:

```rust
    pub fn respond(&self, comments: &[&PendingComment]) -> Prompt {
        if let [only] = comments {
            let text = format!(
                "Comparison: {}. Handle only thread {}.\nNew review comment on {}:\n\"{}\"",
```

In `apps/difit-wrapper/src/inject/prompt.rs`, replace:

```rust
            );
```

with:

```rust
            );
            return self.call("review-respond", text);
```

In `apps/difit-wrapper/src/inject/prompt.rs`, replace:

```rust
        format!(
            "{invocation} Comparison: {}. Handle only threads {}.\n{} new review comments:\n\n{}",
```

with:

```rust
        let text = format!(
            "Comparison: {}. Handle only threads {}.\n{} new review comments:\n\n{}",
```

In `apps/difit-wrapper/src/inject/prompt.rs`, replace:

```rust
        )
```

with:

```rust
        );
        self.call("review-respond", text)
```

In `apps/difit-wrapper/src/inject/dispatcher.rs`, replace:

```rust
            Delivery::SendAll if !open.is_empty() => vec![self.target.respond(&open)],
            _ => open
                .iter()
                .map(|comment| self.target.respond(std::slice::from_ref(comment)))
```

with:

```rust
            Delivery::SendAll if !open.is_empty() => {
                vec![
                    self.target
                        .respond(&open.iter().collect::<Vec<_>>())
                        .to_string(),
                ]
            }
            _ => open
                .iter()
                .map(|comment| self.target.respond(&[comment]).to_string())
```

In `apps/difit-wrapper/src/tui/start_review/modal.rs`, replace:

```rust
use crate::inject::prompt::PromptTarget;
```

with:

```rust
use crate::inject::prompt::{Prompt, PromptTarget};
```

In `apps/difit-wrapper/src/tui/start_review/modal.rs`, replace:

```rust
    Inject(String),
```

with:

```rust
    Inject(Prompt),
```

In `apps/difit-wrapper/src/tui/start_review/modal.rs`, replace:

```rust
    prepare: String,
    critique: String,
```

with:

```rust
    prepare: Prompt,
    critique: Prompt,
```

- [ ] **Step 5: Type it when the session can take it**

Create `apps/difit-wrapper/src/tui/app/prompts.rs`:

```rust
//! What dif says to the LLM session, each prompt as a turn of its own.

use std::time::Instant;

use avandar_tui_kit::agent::{AgentError, SendId};

use crate::inject::prompt::Prompt;

use super::App;

impl App {
    /// Say `prompt` to the LLM session as soon as it can take text. A session
    /// that has ended takes none.
    pub(crate) fn type_prompt(&mut self, prompt: Prompt) {
        if self.llm_alive() {
            self.waiting_prompts.push_back(prompt);
        }
    }

    /// Type the prompts that wait, in order, once the session's composer is
    /// ready. A new session needs a moment for that, at most five seconds.
    pub fn send_waiting_prompts(&mut self, now: Instant) {
        while let Some(prompt) = self.waiting_prompts.pop_front() {
            if self.send_prompt(&prompt, now).is_err() {
                self.waiting_prompts.push_front(prompt);
                return;
            }
        }
    }

    /// Type `prompt` and submit it, and credit the next code changes to it. The
    /// pane writes both, so the event loop never waits, and nothing else that
    /// is typed lands between them.
    fn send_prompt(&mut self, prompt: &Prompt, now: Instant) -> Result<SendId, AgentError> {
        let send_id = match &prompt.skill {
            Some(skill) => self.llm.run_command(skill, &prompt.text, now),
            None => self.llm.send_prompt(&prompt.text, now),
        }?;
        self.last_inject_at = Some(now);
        Ok(send_id)
    }
}
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust

use std::path::PathBuf;
```

with:

```rust

use std::collections::VecDeque;
use std::path::PathBuf;
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
use crate::inject::dispatcher::Dispatcher;
```

with:

```rust
use crate::inject::dispatcher::Dispatcher;
use crate::inject::prompt::Prompt;
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
pub(crate) mod log;
```

with:

```rust
pub(crate) mod log;
mod prompts;
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust

    /// Turns difit snapshots into LLM prompts, once per comment.
```

with:

```rust

    /// What was asked of the LLM session before its composer was ready.
    pub waiting_prompts: VecDeque<Prompt>,
    /// Turns difit snapshots into LLM prompts, once per comment.
```

In `apps/difit-wrapper/src/tui/app/session.rs`, replace:

```rust
    /// A mouse gesture of the old session ends with it.
    pub(crate) fn restart_llm(&mut self, prompt: &str) -> Result<()> {
        self.mouse.forget_target(&Target::Agent);
```

with:

```rust
    /// A mouse gesture of the old session ends with it, and so do the prompts
    /// that waited for it.
    pub(crate) fn restart_llm(&mut self, prompt: &str) -> Result<()> {
        self.mouse.forget_target(&Target::Agent);
        self.waiting_prompts.clear();
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
use crate::inject::dispatcher::Delivery;
```

with:

```rust
use crate::inject::dispatcher::Delivery;
use crate::inject::prompt::Prompt;
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, delete:

```rust
use crate::tui::keymap::send_prompt_to_pty;
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, delete:

```rust
    /// Type `prompt` into the LLM pane while its session runs, and credit the
    /// next code changes to it.
    pub(crate) fn type_prompt(&mut self, prompt: &str) {
        if self.llm_alive() {
            let agent_kind = self.agent_kind;
            send_prompt_to_pty(self.llm_pane_mut(), prompt, agent_kind);
            self.last_inject_at = Some(Instant::now());
        }
    }

```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
            self.type_prompt(&prompt);
```

with:

```rust
            self.type_prompt(Prompt::from_text(prompt));
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
use crate::inject::prompt::orientation_prompt;
```

with:

```rust
use crate::inject::prompt::{Prompt, orientation_prompt};
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
        self.type_prompt(&resolve_prompt(&files));
```

with:

```rust
        self.type_prompt(Prompt::from_text(resolve_prompt(&files)));
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
        self.type_prompt(&self.prompts.regenerate_guide());
```

with:

```rust
        self.type_prompt(self.prompts.regenerate_guide());
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
        self.type_prompt(&self.prompts.critique());
```

with:

```rust
        self.type_prompt(self.prompts.critique());
```

In `apps/difit-wrapper/src/tui/start_review/control.rs`, replace:

```rust
        self.type_prompt(&prompt);
```

with:

```rust
        self.type_prompt(prompt);
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, replace:

```rust
        app.poll_web_shell_requests();
```

with:

```rust
        app.poll_web_shell_requests();
        app.send_waiting_prompts(Instant::now());
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust

use std::path::PathBuf;
```

with:

```rust

use std::collections::VecDeque;
use std::path::PathBuf;
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
        storage: target.storage,
```

with:

```rust
        storage: target.storage,
        waiting_prompts: VecDeque::new(),
```

Delete `apps/difit-wrapper/src/tui/keymap.rs`.

In `apps/difit-wrapper/src/tui/mod.rs`, delete:

```rust
pub mod keymap;
```

In `apps/difit-wrapper/src/tui/shortcuts.rs`, replace:

```rust
//! *handling* lives in `event_loop` / `keymap`; this table is the human-facing
```

with:

```rust
//! *handling* lives in `event_loop`; this table is the human-facing
```

- [ ] **Step 6: Run the tests**

Run:

```sh
cargo test --lib
```

Expected: PASS, 604 tests.

- [ ] **Step 7: Commit**

```sh
git add -A src
git commit -m "feat(difit-wrapper): type prompts through the agent controller"
```

### Task 3: Review comments

**Files:** `src/tui/app/prompts_tests.rs`, `src/tui/app/prompts.rs`,
`src/tui/app/select_tests.rs`, `src/tui/app/forward_tests.rs`,
`src/tui/app/typing_tests.rs`, `src/inject/dispatch.rs`,
`src/inject/dispatcher.rs`, `src/inject/mode.rs`, `src/inject/mod.rs`,
`src/tui/app/mod.rs`, `src/tui/app/llm.rs`, `src/tui/app/review_surface.rs`,
`src/tui/event_loop.rs`, `src/tui/startup/mod.rs`

- [ ] **Step 1: Write the failing tests**

Comments are held for one prompt, and one marked "send now" goes alone. A "Send
all" waits for a session that starts. The other three make the pause inside a
prompt a minute long, so that the session ends, is replaced, or dif quits while
the first of two comments is being typed.

Create `apps/difit-wrapper/src/tui/app/prompts_tests.rs`:

```rust
//! How review comments reach the LLM session.

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use avandar_tui_kit::agent::ClaudeCodeAdapter;

use super::super::select::tests::fixture;
use super::super::select::tests::forwarding::{take_agent_input, with_recording_agent};
use super::super::select::tests::typing::PASTE_MODE;
use super::super::session::tests::run_agent;
use super::App;
use crate::agent::create_llm_session;
use crate::protocol::threads::{
    Anchor, AnchorKind, AuthorRole, Category, Message, Side, Thread, ThreadState, ThreadsDoc,
};
use crate::shell_pane::tests::{wait_for_text, wait_until};
use crate::viewer_state::held::HeldComments;

/// An open thread with one comment of the reviewer, `body <id>`.
fn thread(id: &str) -> Thread {
    let at = "2026-12-07T00:00:00Z";
    Thread {
        id: format!("thread-{id}"),
        anchor: Anchor {
            kind: AnchorKind::Line,
            file: Some(Some("a.rs".into())),
            side: Side::Right,
            start: Some(Some(1)),
            end: Some(Some(1)),
            commit: None,
            snapshot: None,
        },
        state: ThreadState::Open,
        outdated: false,
        category: Category::Comment,
        severity: None,
        messages: vec![Message {
            id: id.into(),
            author: "reviewer".into(),
            author_role: AuthorRole::Human,
            body: format!("body {id}"),
            created_at: at.into(),
            updated_at: at.into(),
        }],
    }
}

/// Make the comments with `ids` the open ones of the review.
fn show_comments(app: &App, ids: &[&str]) {
    let doc = ThreadsDoc {
        version: 1,
        threads: ids.iter().map(|id| thread(id)).collect(),
    };
    let live = &app.comment_channels.live;
    live.update(|live| live.canonical = Some(doc));
}

/// Which of the comments `m0` to `m3` are in what the agent got, prompt by
/// prompt.
fn take_prompts(app: &mut App, directory: &Path) -> Vec<Vec<&'static str>> {
    let input = take_agent_input(app, &directory.join("input"));
    let input = String::from_utf8(input).unwrap();
    let prompts = input.split("/review-respond ").skip(1);
    prompts
        .map(|prompt| {
            assert!(prompt.ends_with("\x1b[201~\r"), "{prompt:?}");
            let is_in_prompt = |id: &&str| prompt.contains(&format!("\"body {id}\""));
            ["m0", "m1", "m2", "m3"]
                .into_iter()
                .filter(is_in_prompt)
                .collect()
        })
        .collect()
}

#[test]
fn comments_are_held_for_one_prompt_and_one_marked_send_now_goes_alone() {
    let (dir, mut app) = with_recording_agent(PASTE_MODE);
    let dispatch = Arc::clone(&app.comment_channels.dispatch);
    let now = Instant::now();
    show_comments(&app, &["m0"]);
    app.inject_pending(now);
    assert_eq!(dispatch.queued(), 0, "m0 was there before dif");

    show_comments(&app, &["m0", "m1", "m2", "m3"]);
    dispatch.request_send_now(vec!["m2".into()]);
    app.inject_pending(now);
    assert_eq!(dispatch.queued(), 2);
    assert_eq!(app.held_comments.ids(), ["m1", "m3"]);
    dispatch.request_send_all();
    app.inject_pending(now);
    assert_eq!(dispatch.queued(), 0);
    dispatch.set_bulk(false);
    app.inject_pending(now);

    assert_eq!(
        take_prompts(&mut app, dir.path()),
        [vec!["m2"], vec!["m1", "m3"]],
        "each comment once"
    );
}

#[test]
fn a_send_all_during_the_start_waits_for_the_composer() {
    let (dir, mut app) = with_recording_agent("");
    let dispatch = Arc::clone(&app.comment_channels.dispatch);
    let now = Instant::now();
    show_comments(&app, &[]);
    app.inject_pending(now);
    show_comments(&app, &["m1"]);
    dispatch.request_send_all();

    app.inject_pending(now);
    assert_eq!(dispatch.queued(), 1);
    assert!(app.llm_pane().recent_writes().is_empty());

    app.inject_pending(now + Duration::from_secs(5));
    assert_eq!(dispatch.queued(), 0);
    let input = take_agent_input(&mut app, &dir.path().join("input"));
    assert!(input.ends_with(b"\"body m1\"\r"));
}

/// An app whose agent waits a minute between the parts of a prompt, so that
/// what happens meanwhile happens inside one. Two comments are on their way.
fn with_two_comments_on_their_way(agent: &str) -> (tempfile::TempDir, App) {
    let (dir, mut app) = fixture();
    let adapter = ClaudeCodeAdapter::new().with_submit_settle(Duration::from_secs(60));
    app.llm = create_llm_session(Arc::new(adapter));
    app.held_comments = HeldComments::load(Some(dir.path().join("held.json")));
    app.comment_channels.dispatch.set_bulk(false);
    run_agent(
        &mut app,
        &format!("stty raw -echo; printf '{PASTE_MODE}ready'; {agent}"),
    );
    wait_for_text(app.llm_pane(), "ready");
    show_comments(&app, &[]);
    app.inject_pending(Instant::now());
    show_comments(&app, &["m1", "m2"]);
    app.inject_pending(Instant::now());
    assert_eq!(app.comment_channels.dispatch.queued(), 0);
    (dir, app)
}

#[test]
fn a_session_that_ends_inside_a_prompt_is_reported_and_the_rest_is_held() {
    let (_dir, mut app) = with_two_comments_on_their_way("exec head -c 1 >/dev/null");

    wait_until("the end of the agent", || {
        app.inject_pending(Instant::now());
        app.notice.is_some()
    });

    let notice = app.notice.take().unwrap().0;
    assert_eq!(notice, "Claude may have only part of 1 review comment(s)");
    assert!(!app.difit.live_text().contains("Send all"));
    assert_eq!(app.held_comments.ids(), ["m2"]);
    assert_eq!(app.comment_channels.dispatch.queued(), 1);

    show_comments(&app, &["m1", "m2", "m3"]);
    app.inject_pending(Instant::now());
    assert_eq!(
        app.held_comments.ids(),
        ["m2"],
        "nothing goes on after the end"
    );
}

#[test]
fn send_all_gives_a_new_session_the_comment_the_last_one_has_in_part() {
    let (dir, mut app) = with_two_comments_on_their_way("exec cat");
    wait_for_text(app.llm_pane(), "/review-respond");
    let dispatch = Arc::clone(&app.comment_channels.dispatch);
    dispatch.set_bulk(true);

    app.new_llm_session();
    app.inject_pending(Instant::now());

    assert!(app.notice.is_some());
    assert!(app.difit.live_text().contains("\"Send all\""));
    assert_eq!(app.held_comments.ids(), ["m2"]);
    assert_eq!(dispatch.queued(), 2);

    app.llm = create_llm_session(app.agent_kind.create_adapter());
    let recording = format!("stty raw -echo; printf '{PASTE_MODE}ready'; exec cat > input");
    run_agent(&mut app, &recording);
    let input = dir.path().join("input");
    wait_until("the agent's input file", || input.exists());
    dispatch.request_send_all();
    wait_until("the composer", || {
        app.inject_pending(Instant::now());
        dispatch.queued() == 0
    });
    assert_eq!(take_prompts(&mut app, dir.path()), [["m1", "m2"]]);
}

#[test]
fn quitting_holds_the_comments_the_session_did_not_get_for_the_next_launch() {
    let (dir, mut app) = with_two_comments_on_their_way("exec cat");
    let held = dir.path().join("held.json");
    assert!(!held.exists());
    wait_for_text(app.llm_pane(), "/review-respond");

    app.end_panes().unwrap();

    assert_eq!(fs::read_to_string(held).unwrap(), "[\n  \"m2\"\n]");
}
```

In `apps/difit-wrapper/src/tui/app/prompts.rs`, replace:

```rust
}
```

with:

```rust
}

#[cfg(test)]
#[path = "prompts_tests.rs"]
mod tests;
```

- [ ] **Step 2: Let them use the recording agent**

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust

use avandar_tui_kit::term::clipboard::CopyDelivery;
```

with:

```rust

use avandar_tui_kit::agent::PromptQueue;
use avandar_tui_kit::mouse::HitAreas;
use avandar_tui_kit::term::clipboard::CopyDelivery;
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
use crate::inject::{dispatcher::Dispatcher, prompt::PromptTarget, reply_watcher::ReplyWatcher};
use crate::protocol::addressing::{AddressInputs, create_review_paths_from_inputs};
use crate::shell_pane::spawn_shell_pane;
```

with:

```rust
use crate::inject::{prompt::PromptTarget, reply_watcher::ReplyWatcher};
use crate::protocol::addressing::{AddressInputs, create_review_paths_from_inputs};
use crate::shell_pane::spawn_shell_pane;
use crate::tui::app::{App, Panel, create_change_debouncer, session::tests::run_agent};
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, delete:

```rust

use crate::tui::app::{App, Panel, create_change_debouncer, session::tests::run_agent};
use avandar_tui_kit::mouse::HitAreas;
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
    let prompts = PromptTarget {
        agent: AgentKind::Claude,
        comparison: ".".into(),
    };
    let mut app = App {
        prompts: prompts.clone(),
        llm: create_llm_session(prompts.agent.create_adapter()),
        difit: spawn_shell_pane("exec sleep 30", dir.path()).unwrap(),
        agent_kind: prompts.agent,
```

with:

```rust
    let mut app = App {
        prompts: PromptTarget {
            agent: AgentKind::Claude,
            comparison: ".".into(),
        },
        llm: create_llm_session(AgentKind::Claude.create_adapter()),
        difit: spawn_shell_pane("exec sleep 30", dir.path()).unwrap(),
        agent_kind: AgentKind::Claude,
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
        dispatcher: Dispatcher::new(prompts),
```

with:

```rust
        comment_queue: PromptQueue::new(),
        uncertain_comments: Vec::new(),
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
mod forwarding;
#[path = "typing_tests.rs"]
mod typing;
```

with:

```rust
pub(in crate::tui::app) mod forwarding;
#[path = "typing_tests.rs"]
pub(in crate::tui::app) mod typing;
```

In `apps/difit-wrapper/src/tui/app/forward_tests.rs`, replace:

```rust
pub(super) fn with_recording_agent(modes: &str) -> (TempDir, App) {
```

with:

```rust
pub(in crate::tui::app) fn with_recording_agent(modes: &str) -> (TempDir, App) {
```

In `apps/difit-wrapper/src/tui/app/forward_tests.rs`, replace:

```rust
pub(super) fn take_agent_input(app: &mut App, input: &Path) -> Vec<u8> {
```

with:

```rust
pub(in crate::tui::app) fn take_agent_input(app: &mut App, input: &Path) -> Vec<u8> {
```

In `apps/difit-wrapper/src/tui/app/typing_tests.rs`, replace:

```rust
const PASTE_MODE: &str = "\\033[?2004h";
```

with:

```rust
pub(in crate::tui::app) const PASTE_MODE: &str = "\\033[?2004h";
```

- [ ] **Step 3: Run them**

Run:

```sh
cargo test --lib
```

Expected: FAIL to compile, with
``struct `app::App` has no field named `comment_queue` `` and
`this method takes 0 arguments but 1 argument was supplied` for
`inject_pending`.

- [ ] **Step 4: Leave the choice of what is due to the queue**

dif only picks the open comments and the ids that make the baseline.

In `apps/difit-wrapper/src/inject/dispatch.rs`, delete:

```rust
use std::hash::BuildHasher;
```

In `apps/difit-wrapper/src/inject/dispatch.rs`, replace:

```rust
/// Open threads whose last message is human, minus `dispatched`.
#[must_use]
pub fn pending_dispatches<S: BuildHasher>(
    doc: &ThreadsDoc,
    dispatched: &HashSet<String, S>,
) -> Vec<PendingComment> {
```

with:

```rust
/// The open threads whose last message is human, whether the LLM has it or not.
#[must_use]
pub fn open_comments(doc: &ThreadsDoc) -> Vec<PendingComment> {
```

In `apps/difit-wrapper/src/inject/dispatch.rs`, replace:

```rust
            (!dispatched.contains(&last.id)).then(|| PendingComment {
```

with:

```rust
            Some(PendingComment {
```

In `apps/difit-wrapper/src/inject/dispatch.rs`, replace:

```rust
#[must_use]
pub fn human_message_ids(doc: &ThreadsDoc) -> HashSet<String> {
```

with:

```rust
pub fn human_message_ids(doc: &ThreadsDoc) -> impl Iterator<Item = String> + '_ {
```

In `apps/difit-wrapper/src/inject/dispatch.rs`, replace:

```rust
        .map(|message| message.id.clone())
        .collect()
```

with:

```rust
        .map(|message| message.id.clone())
```

In `apps/difit-wrapper/src/inject/dispatch.rs`, delete:

```rust
    use std::collections::HashSet;
```

In `apps/difit-wrapper/src/inject/dispatch.rs`, replace:

```rust
        let pending = pending_dispatches(&doc, &HashSet::<String>::new());
```

with:

```rust
        let pending = open_comments(&doc);
```

In `apps/difit-wrapper/src/inject/dispatch.rs`, replace:

```rust
    fn resolved_threads_and_dispatched_ids_are_skipped() {
```

with:

```rust
    fn resolved_threads_are_skipped_but_belong_to_the_baseline() {
```

In `apps/difit-wrapper/src/inject/dispatch.rs`, replace:

```rust
        assert!(pending_dispatches(&doc, &HashSet::from(["m2".to_owned()])).is_empty());
        assert_eq!(
            human_message_ids(&doc),
            HashSet::from(["m1".to_owned(), "m2".to_owned()])
        );
```

with:

```rust
        let open = open_comments(&doc);
        assert_eq!(open.len(), 1);
        assert_eq!(open[0].message_id, "m2");
        assert!(human_message_ids(&doc).eq(["m1", "m2"]));
```

Delete `apps/difit-wrapper/src/inject/dispatcher.rs`.

In `apps/difit-wrapper/src/inject/mode.rs`, replace:

```rust
use avandar_tui_kit::tasks::TakeOnce;

use super::dispatcher::Delivery;
```

with:

```rust
use avandar_tui_kit::agent::DeliveryMode;
use avandar_tui_kit::tasks::TakeOnce;
```

In `apps/difit-wrapper/src/inject/mode.rs`, replace:

```rust
    pub fn take_delivery(&self) -> Delivery {
        if !self.is_bulk() {
            Delivery::Eager
        } else if self.take_send_all() {
            Delivery::SendAll
        } else {
            Delivery::Hold
```

with:

```rust
    pub fn take_delivery(&self) -> DeliveryMode {
        if !self.is_bulk() {
            DeliveryMode::Eager
        } else if self.take_send_all() {
            DeliveryMode::SendAll
        } else {
            DeliveryMode::Hold
```

In `apps/difit-wrapper/src/inject/mode.rs`, replace:

```rust
        assert_eq!(control.take_delivery(), Delivery::Hold);
        control.request_send_all();
        assert_eq!(control.take_delivery(), Delivery::SendAll);
        assert_eq!(control.take_delivery(), Delivery::Hold);
        control.set_bulk(false);
        assert_eq!(control.take_delivery(), Delivery::Eager);
```

with:

```rust
        assert_eq!(control.take_delivery(), DeliveryMode::Hold);
        control.request_send_all();
        assert_eq!(control.take_delivery(), DeliveryMode::SendAll);
        assert_eq!(control.take_delivery(), DeliveryMode::Hold);
        control.set_bulk(false);
        assert_eq!(control.take_delivery(), DeliveryMode::Eager);
```

In `apps/difit-wrapper/src/inject/mod.rs`, delete:

```rust
pub mod dispatcher;
```

- [ ] **Step 5: Type what is due, and hear what became of it**

A comment is done when its prompt was written, not when it was handed over. The
browser's "send now" can only name a comment it has just saved, so a comment the
session may have in part waits for "Send all".

In `apps/difit-wrapper/src/tui/app/prompts.rs`, replace:

```rust
//! What dif says to the LLM session, each prompt as a turn of its own.

use std::time::Instant;

use avandar_tui_kit::agent::{AgentError, SendId};

```

with:

```rust
//! What dif says to the LLM session, each prompt as a turn of its own: what the
//! reviewer asks for, and the review comments.

use std::mem;
use std::time::Instant;

use avandar_tui_kit::agent::{AgentError, DeliveryMode, PromptOutcome, SendId};
use avandar_tui_kit::widgets::style::theme::Role;

use crate::inject::dispatch::{PendingComment, human_message_ids, open_comments};
```

In `apps/difit-wrapper/src/tui/app/prompts.rs`, replace:

```rust

    /// Type `prompt` and submit it, and credit the next code changes to it. The
```

with:

```rust

    /// Give the LLM session the review comments that are due: each one at once
    /// in eager mode, or all held ones together when the browser asks to "Send
    /// all" in bulk mode (a comment marked "send now" goes at once even then).
    /// A comment stays due until its prompt was typed, and is never typed twice.
    /// Pauses when canonical storage is unavailable, and once the session has
    /// ended and the comments it did not get are held.
    pub fn inject_pending(&mut self, now: Instant) {
        let has_unsent = self.settle_prompts(now);
        if !self.llm_alive() && !has_unsent {
            return;
        }
        let Some((comments, mode)) = self.read_open_comments(now) else {
            return;
        };
        let selection = self.comment_queue.select(&comments, message_id, mode);
        if mode == DeliveryMode::SendAll && !selection.prompts.is_empty() {
            self.log(
                Role::Info,
                "↪ Sending held review comments to the LLM (requested from the browser)…",
            );
        }
        let mut held_ids = selection.held_ids;
        for items in selection.prompts {
            let item_ids = items.iter().map(|comment| comment.message_id.clone());
            match self.send_prompt(&self.prompts.respond(&items), now) {
                Ok(send_id) => self.comment_queue.mark_pending(send_id, item_ids),
                Err(_) => held_ids.extend(item_ids),
            }
        }
        self.keep_held(&comments, &held_ids);
    }

    /// Read the open comments, and what the browser asked to do with them. A
    /// "Send all" is only taken while the session can take text, so it is never
    /// lost to a session that starts or has ended.
    fn read_open_comments(&mut self, now: Instant) -> Option<(Vec<PendingComment>, DeliveryMode)> {
        let is_ready = self.llm.paste_mode(now).is_some();
        let dispatch = &self.comment_channels.dispatch;
        let queue = &mut self.comment_queue;
        let live = &self.comment_channels.live;
        let (comments, mode, send_now) = live.read_dispatch_document(|doc| {
            queue.seed_baseline(human_message_ids(doc));
            let mode = if is_ready {
                dispatch.take_delivery()
            } else {
                DeliveryMode::Hold
            };
            (open_comments(doc), mode, dispatch.take_send_now())
        })?;
        queue.request_now(send_now);
        if mode == DeliveryMode::SendAll {
            queue.put_back(mem::take(&mut self.uncertain_comments));
        }
        Some((comments, mode))
    }

    /// Show the browser how many comments wait for a "Send all", and save the
    /// held ones for the next launch.
    fn keep_held(&mut self, comments: &[PendingComment], held_ids: &[String]) {
        let is_uncertain =
            |comment: &&PendingComment| self.uncertain_comments.contains(&comment.message_id);
        let num_uncertain = comments.iter().filter(is_uncertain).count();
        let num_waiting = held_ids.len() + num_uncertain;
        self.comment_channels.dispatch.set_queued(num_waiting);
        self.held_comments.save(held_ids);
    }

    /// Hear what became of the comments on their way, and whether a session did
    /// not get one of them whole. One of which nothing was typed is due again.
    fn settle_prompts(&mut self, now: Instant) -> bool {
        let mut has_unsent = false;
        for result in self.llm.take_send_results() {
            match self.comment_queue.settle(result) {
                Some(PromptOutcome::Uncertain { item_ids }) => {
                    self.report_uncertain(item_ids, now);
                    has_unsent = true;
                }
                Some(PromptOutcome::Returned { .. }) => has_unsent = true,
                _ => {}
            }
        }
        has_unsent
    }

    /// Say that the session may have only part of the comments `item_ids`. To
    /// send them again is the reviewer's choice, and needs a session that runs.
    fn report_uncertain(&mut self, item_ids: Vec<String>, now: Instant) {
        let label = self.agent_kind.label();
        let num_comments = item_ids.len();
        let notice = format!("{label} may have only part of {num_comments} review comment(s)");
        let mut line = format!("[dif] {notice}.");
        if self.llm_alive() {
            line.push_str(" \"Send all\" in the browser sends them again.");
            self.uncertain_comments.extend(item_ids);
        }
        self.log(Role::Warning, &line);
        self.notice = Some((notice, now));
    }

    /// Type `prompt` and submit it, and credit the next code changes to it. The
```

In `apps/difit-wrapper/src/tui/app/prompts.rs`, replace:

```rust

#[cfg(test)]
```

with:

```rust

fn message_id(comment: &PendingComment) -> &str {
    &comment.message_id
}

#[cfg(test)]
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
//! poller, and the injection [`Dispatcher`]. Pane spawning and teardown live
//! in [`super::startup`]; this module is the in-memory state machine.
```

with:

```rust
//! poller, and the review comments on their way to the LLM. Pane spawning and
//! teardown live in [`super::startup`]; this module is the in-memory state
//! machine.
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, delete:

```rust
use crate::inject::dispatcher::Dispatcher;
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
use super::main_diff_view::MainDiffView;
```

with:

```rust
use super::main_diff_view::MainDiffView;
use avandar_tui_kit::agent::PromptQueue;
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
    /// The difit port (shown in the title; used by the dispatcher).
```

with:

```rust
    /// The difit port (shown in the title).
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
    /// Turns difit snapshots into LLM prompts, once per comment.
    pub dispatcher: Dispatcher,
```

with:

```rust
    /// Which review comments the LLM has, and which wait for it.
    pub comment_queue: PromptQueue,
    /// Comments the LLM may have only in part. "Send all" sends them again.
    pub uncertain_comments: Vec<String>,
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
//! The difit log, session metadata, and the LLM pane: liveness, code-change
//! warnings, and typing reviewer comments into it.
```

with:

```rust
//! The difit log: agent replies, the prepared guide, and warnings about code
//! changes. Also what a launch writes down about itself.
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, delete:

```rust
use crate::inject::dispatcher::Delivery;
use crate::inject::prompt::Prompt;
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, delete:

```rust

    /// Type newly-open reviewer comments into the LLM pane: each one at once in
    /// eager mode, or all held ones together when the browser asks to "Send
    /// all" in bulk mode (a comment marked "send now" goes at once even then).
    /// Dispatch pauses when canonical storage is unavailable. Checks the pane
    /// is alive before consuming a send-all request so a dispatch
    /// is never lost to a dead pane.
    pub fn inject_pending(&mut self) {
        if !self.llm_alive() {
            return;
        }
        let dispatch = &self.comment_channels.dispatch;
        let Some((doc, delivery, send_now)) =
            self.comment_channels.live.read_dispatch_document(|doc| {
                (
                    doc.clone(),
                    dispatch.take_delivery(),
                    dispatch.take_send_now(),
                )
            })
        else {
            return;
        };
        self.dispatcher.send_now(send_now);
        let outcome = self.dispatcher.next_dispatch(&doc, delivery);
        self.comment_channels
            .dispatch
            .set_queued(outcome.held.len());
        self.held_comments.save(&outcome.held);
        let prompts = outcome.prompts;
        if delivery == Delivery::SendAll && !prompts.is_empty() {
            self.log(
                Role::Info,
                "↪ Sending held review comments to the LLM (requested from the browser)…",
            );
        }
        for prompt in prompts {
            self.type_prompt(Prompt::from_text(prompt));
        }
    }
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
use anyhow::Result;
```

with:

```rust
use anyhow::Result;
use avandar_tui_kit::agent::PromptQueue;
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, delete:

```rust
use crate::inject::dispatcher::Dispatcher;
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
        dispatcher: Dispatcher::restoring(panes.held.ids().to_vec(), panes.prompts.clone()),
```

with:

```rust
        comment_queue: PromptQueue::from_held(panes.held.ids().to_vec()),
        uncertain_comments: Vec::new(),
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, replace:

```rust
        app.inject_pending();
        app.poll_web_shell_requests();
        app.send_waiting_prompts(Instant::now());
```

with:

```rust
        app.poll_web_shell_requests();
        app.send_waiting_prompts(Instant::now());
        app.inject_pending(Instant::now());
```

- [ ] **Step 6: Hold what the session did not get when dif quits**

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
//! Handle browser requests and restart the review panes.
```

with:

```rust
//! Handle browser requests and restart the review panes.

use std::time::Instant;
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
        let session = self.llm.shutdown().context("ending the LLM session");
```

with:

```rust
        let session = self.llm.shutdown().context("ending the LLM session");
        // The comments it did not get are held for the next launch.
        self.inject_pending(Instant::now());
```

- [ ] **Step 7: Run the tests**

Run:

```sh
cargo test --lib
```

Expected: PASS, 599 tests: five new ones, and the ten of the dispatcher are
gone.

- [ ] **Step 8: Commit**

```sh
git add -A src
git commit -m "feat(difit-wrapper): queue review comments with avandar-tui-kit"
```

### Task 4: The agent's replies

**Files:** `src/tui/app/llm_tests.rs`, `src/inject/dispatch.rs`,
`src/inject/reply_watcher.rs`, `src/inject/mod.rs`, `src/tui/app/llm.rs`,
`src/tui/app/mod.rs`, `src/tui/app/select_tests.rs`, `src/tui/startup/mod.rs`

- [ ] **Step 1: Write the failing tests**

In `apps/difit-wrapper/src/tui/app/llm_tests.rs`, replace:

```rust
use super::super::select::tests::fixture;
use super::App;
```

with:

```rust
use serde_json::json;

use super::super::select::tests::fixture;
use super::App;
use crate::difit::imports::Snapshot;
```

In `apps/difit-wrapper/src/tui/app/llm_tests.rs`, replace:

```rust
    assert!(!app.diff_settlement.is_due(retry + SETTLE * 2));
}
```

with:

```rust
    assert!(!app.diff_settlement.is_due(retry + SETTLE * 2));
}

/// What difit has: a question of the reviewer, answered by the messages of the
/// agent in `replies`.
fn snapshot(replies: &[&str]) -> Snapshot {
    let question = json!({"id": "question", "body": "why?", "author": "reviewer"});
    let answers = replies
        .iter()
        .map(|id| json!({"id": id, "body": "because", "author": "claude"}));
    let messages: Vec<_> = std::iter::once(question).chain(answers).collect();
    serde_json::from_value(json!({
        "version": 1,
        "threads": [{
            "id": "t1",
            "filePath": "a.rs",
            "position": {"side": "new", "line": 42},
            "messages": messages,
        }],
    }))
    .unwrap()
}

#[test]
fn a_reply_after_the_launch_is_logged_once_with_its_place() {
    let (_dir, mut app) = fixture();
    let num_logged = |app: &App| {
        let line = "Added response to comment on a.rs:L42";
        app.difit.live_text().matches(line).count()
    };

    app.log_new_replies(&snapshot(&["r1"]));
    assert_eq!(num_logged(&app), 0, "r1 was there before dif");

    for _ in 0..2 {
        app.log_new_replies(&snapshot(&["r1", "r2"]));
        assert_eq!(num_logged(&app), 1);
    }
}
```

In `apps/difit-wrapper/src/inject/dispatch.rs`, replace:

```rust
        assert_eq!(line_label(Some(&position)), "L10-12");
    }
}
```

with:

```rust
        assert_eq!(line_label(Some(&position)), "L10-12");
    }

    #[test]
    fn only_what_the_agent_wrote_is_a_reply() {
        let snapshot = r#"{"version":2,"threads":[{"id":"t1","filePath":"a.rs",
            "position":{"side":"new","line":42},
            "messages":[
              {"id":"m1","body":"why?","author":"reviewer"},
              {"id":"m2","body":"because","author":"claude"},
              {"body":"no id yet","author":"claude"}]}]}"#;
        let snapshot: Snapshot = serde_json::from_str(snapshot).unwrap();

        let reply = AgentReply {
            id: "m2",
            location: "a.rs:L42".into(),
        };
        assert_eq!(agent_replies(&snapshot), [reply]);
    }
}
```

- [ ] **Step 2: Run them**

Run:

```sh
cargo test --lib
```

Expected: FAIL to compile, with
``cannot find function `agent_replies` in this scope`` and
``no method named `log_new_replies` found for struct `app::App` ``.

- [ ] **Step 3: Pick the replies and let the toolkit notice new ones**

In `apps/difit-wrapper/src/inject/dispatch.rs`, delete:

```rust

use std::collections::HashSet;
```

In `apps/difit-wrapper/src/inject/dispatch.rs`, replace:

```rust
/// Every `claude`-authored message id in a snapshot — used to seed the
/// reply-log baseline so only replies posted *after* launch are logged.
#[must_use]
pub fn claude_message_ids(snapshot: &Snapshot) -> HashSet<String> {
    message_ids(snapshot, |a| a == Some(AGENT))
}

/// Collect the ids of every message whose author satisfies `pred`.
fn message_ids(snapshot: &Snapshot, pred: impl Fn(Option<&str>) -> bool) -> HashSet<String> {
    let mut ids = HashSet::new();
    for thread in &snapshot.threads {
        for message in &thread.messages {
            if pred(message.author.as_deref())
                && let Some(id) = &message.id
            {
                ids.insert(id.clone());
            }
        }
    }
    ids
```

with:

```rust

/// A reply of the agent in a difit snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentReply<'a> {
    /// The message id.
    pub id: &'a str,
    /// Where its thread is, such as `src/a.rs:L42`.
    pub location: String,
}

/// The replies of the agent that difit has, in order.
#[must_use]
pub fn agent_replies(snapshot: &Snapshot) -> Vec<AgentReply<'_>> {
    let messages = snapshot
        .threads
        .iter()
        .flat_map(|thread| thread.messages.iter().map(move |message| (thread, message)));
    messages
        .filter(|(_, message)| message.author.as_deref() == Some(AGENT))
        .filter_map(|(thread, message)| {
            Some(AgentReply {
                id: message.id.as_deref()?,
                location: location_label(
                    thread.file_path.as_deref(),
                    &line_label(thread.position.as_ref()),
                ),
            })
        })
        .collect()
```

Delete `apps/difit-wrapper/src/inject/reply_watcher.rs`.

In `apps/difit-wrapper/src/inject/mod.rs`, delete:

```rust
pub mod reply_watcher;
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust

use crate::protocol::lock::LockOptions;
```

with:

```rust

use crate::difit::imports::Snapshot;
use crate::inject::dispatch::agent_replies;
use crate::protocol::lock::LockOptions;
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
            for location in self.reply_watcher.new_reply_locations(&snapshot) {
                self.log(
                    Role::Info,
                    &format!("💬 Added response to comment on {location}"),
                );
            }
```

with:

```rust
            self.log_new_replies(&snapshot);
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
        self.warn_if_code_changed();
```

with:

```rust
        self.warn_if_code_changed();
    }

    /// Say where the agent has replied since the last snapshot. What the first
    /// one has was there before `dif`.
    fn log_new_replies(&mut self, snapshot: &Snapshot) {
        let replies = agent_replies(snapshot);
        for reply in self.reply_watcher.observe(&replies, |reply| reply.id) {
            let line = format!("💬 Added response to comment on {}", reply.location);
            self.log(Role::Info, &line);
        }
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, delete:

```rust
use crate::inject::reply_watcher::ReplyWatcher;
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
use avandar_tui_kit::agent::PromptQueue;
```

with:

```rust
use avandar_tui_kit::agent::{PromptQueue, ReplyWatcher};
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
use avandar_tui_kit::agent::PromptQueue;
```

with:

```rust
use avandar_tui_kit::agent::{PromptQueue, ReplyWatcher};
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
use crate::inject::{prompt::PromptTarget, reply_watcher::ReplyWatcher};
```

with:

```rust
use crate::inject::prompt::PromptTarget;
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
use avandar_tui_kit::agent::PromptQueue;
```

with:

```rust
use avandar_tui_kit::agent::{PromptQueue, ReplyWatcher};
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, delete:

```rust
use crate::inject::reply_watcher::ReplyWatcher;
```

- [ ] **Step 4: Run the tests**

Run:

```sh
cargo test --lib
```

Expected: PASS, 597 tests: two new ones, and the four of dif's own watcher are
gone.

- [ ] **Step 5: Commit**

```sh
git add -A src
git commit -m "refactor(difit-wrapper): notice the agent's replies with avandar-tui-kit"
```

### Task 5: Finish

**Files:** `docs/architecture.md`, `docs/data-model.md`, `docs/features.md`,
`docs/integrations.md`, `docs/testing.md`, `AGENTS.md`

- [ ] **Step 1: Update the app's docs**

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
├── session.rs         pure LLM command builder (resume/fresh + prompt)
```

with:

```markdown
├── agent.rs           Claude or Codex: the toolkit's adapter, a launch request, and resume or fresh
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
│   ├── dispatch.rs    open-comment detection + line/location labels (pure)
│   ├── prompt.rs      minimal per-comment prompt text (pure)
│   ├── dispatcher.rs  stateful baseline-then-dispatch-once driver: eager, hold, or send-all (pure)
│   ├── mode.rs        DispatchControl: bulk vs eager, the send-all request, the held count (atomics and request slots)
│   └── reply_watcher.rs  baseline-then-log-once detector for new agent replies (pure)
```

with:

```markdown
│   ├── dispatch.rs    open comments, agent replies, and line/location labels (pure)
│   ├── prompt.rs      minimal prompt text: a skill to call and its words (pure)
│   └── mode.rs        DispatchControl: bulk vs eager, the send-all request, the held count (atomics and request slots)
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
    │   ├── surface.rs start difit, the comment poller, and the browser shell
    │   └── llm_command.rs  the LLM pane's launch command: resume or fresh, never seeding a review
```

with:

```markdown
    │   └── surface.rs start difit, the comment poller, and the browser shell
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
    │   ├── llm.rs     difit log, session meta, guide-ready transition, code-change warning, comment injection
```

with:

```markdown
    │   ├── session.rs the LLM session: its pane, the idle first launch, and Ctrl+N
    │   ├── prompts.rs what is typed into the LLM session: requests that wait for it, and review comments
    │   ├── llm.rs     difit log, session meta, guide-ready transition, code-change warning
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
    ├── mouse.rs       mouse targets and controller settings
    └── keymap.rs      prompt injection into the LLM pane
```

with:

```markdown
    └── mouse.rs       mouse targets and controller settings
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown

## Difit-pane activity log
```

with:

```markdown

## The LLM session

`App.llm` is the toolkit's `AgentController` around the agent's pane. It has one
`AgentAdapter`, chosen once by `AgentKind::create_adapter`, so nothing else in
`dif` asks which agent runs in order to type to it. `App::llm_pane` is the pane
itself: the person's own keys, pastes and mouse go straight to it.

What `dif` says goes through the controller. It writes a prompt as one paste and
presses the submit key 400 ms later, on the pane's own writer thread, so the
event loop never waits and nothing else that is typed lands in between.
`App::type_prompt` puts a request in a short list, and `send_waiting_prompts`
types it as soon as the agent has asked for marked pastes, or five seconds after
the start if it never does.

Review comments have a `PromptQueue` instead, because they can be held.
`App::inject_pending` gives it the open comments on every tick and types what it
selects. The controller reports later what became of each prompt:

| The session got | The comment |
| --- | --- |
| All of it | Is done, and never typed again |
| Nothing | Is due again, or held when nothing runs |
| A part, and then ended | Is reported in the statusline and the log. After `Ctrl+N`, "Send all" sends it again. |

`end_panes` asks once more after the session has ended, so that a comment it did
not get is in `held.json` for the next launch.

## Difit-pane activity log
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
pane again on a fresh session (via `startup::fresh_llm_command`) that auto-submits the
```

with:

```markdown
pane again on a fresh session (via `App::restart_llm`) that auto-submits the
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
  from one thread to another.
```

with:

```markdown
  from one thread to another. `agent` knows how Claude Code and Codex are
  started, resumed and typed to, and which comments they have. `resume-evidence`
  looks for a saved conversation, and `uuid` makes new session ids.
```

In `apps/difit-wrapper/docs/data-model.md`, replace:

```markdown
`held.json` saves local pending message IDs when bulk dispatch is active.
```

with:

```markdown
`held.json` saves the message IDs of the local comments that wait for the LLM:
the ones held in bulk mode, and any that a session which ended did not get.
```

In `apps/difit-wrapper/docs/features.md`, replace:

```markdown
  tooltip shows the shortcut while it applies.
```

with:

```markdown
  tooltip shows the shortcut while it applies.

If the LLM session ends while a comment is being typed into it, `dif` keeps the
ones it did not get for the next launch. When it may have only part of one, the
statusline and the log say so, because `dif` cannot know what the LLM read. If
`Ctrl+N` ended that session, **Send all** counts the comment again and sends it
to the new one.
```

In `apps/difit-wrapper/docs/features.md`, replace:

```markdown
`dif` for the same branch+scope resumes the same Claude session when possible.
```

with:

```markdown
`dif` for the same branch+scope resumes the same Claude session when possible.
A session in which nothing was ever said has nothing to resume, so the next
launch starts a new one.
```

In `apps/difit-wrapper/docs/integrations.md`, replace:

```markdown
touched; the poller just reconnects once difit answers again. The dispatcher's
once-each baseline means reseeded comments are not re-injected.
```

with:

```markdown
touched; the poller just reconnects once difit answers again. The comment
queue's once-each baseline means reseeded comments are not re-injected.
```

In `apps/difit-wrapper/docs/integrations.md`, replace:

```markdown
cd <repo> && <claude_cmd> (--resume <id> | --session-id <id>) [prompt]
cd <repo> && <codex_cmd> [prompt]
cd <repo> && <codex_cmd> resume <id> [prompt]
```

with:

```markdown
cd -- <repo> && <claude_cmd> (--resume <id> | --session-id <id>) [-- prompt]
cd -- <repo> && <codex_cmd> [-- prompt]
cd -- <repo> && <codex_cmd> resume <id> [-- prompt]
```

In `apps/difit-wrapper/docs/integrations.md`, replace:

```markdown
frontend submits on startup while staying interactive (the `prompt` parameter of
`session::build_llm_command`). **Launching `dif` never uses it**: the pane comes
```

with:

```markdown
frontend submits on startup while staying interactive (`first_prompt` of the
toolkit's `LaunchRequest`). **Launching `dif` never uses it**: the pane comes
```

In `apps/difit-wrapper/docs/integrations.md`, replace:

```markdown
`.difit-wrapper/claude-session`; a relaunch resumes it when its
conversation file still exists, else starts fresh. Codex can resume a saved id through
`codex resume <id>`, but the current Codex CLI does not expose a flag for `dif`
```

with:

```markdown
`.difit-wrapper/claude-session`; a relaunch resumes it when the toolkit finds
its conversation file with at least one turn in it, else starts fresh. Codex can
resume a saved id through `codex resume <id>` under the same condition, but the current Codex CLI does not expose a flag for `dif`
```

In `apps/difit-wrapper/docs/integrations.md`, replace:

```markdown
New comments are typed into the pane via the same keystroke-injection trick the
`tasks`/`brain` shells use (`send_prompt_to_pty`): characters typed, internal
newlines as `Alt+Enter`. The final submit/queue key is sent as a separate,
~200ms-delayed keystroke, not appended to the same burst. Claude receives a
delayed `Enter`; Claude Code coalesces a fast input burst and treats a newline
inside it as pasted text, whereas a discrete delayed `Enter` submits it. Codex
receives a delayed `Tab`, which queues the prompt behind any active work instead
of steering or interrupting the current turn.
```

with:

```markdown
A prompt that calls a skill is typed in two parts: the name of the skill as keys,
so that the frontend takes it for a command, and the words after it as one
marked paste, so that no line break in them submits. A frontend that did not ask
for marked pastes gets the words as keys, with `Ctrl+J` for a line break. The
submit key follows 400 ms later as a write of its own: a frontend that reads the
words and the key together takes the key for one more pasted character. Claude
receives `Enter`. Codex receives `Tab`, which queues the prompt behind any
active work instead of steering or interrupting the current turn.
```

In `apps/difit-wrapper/docs/integrations.md`, replace:

```markdown
queue for an individual message. A held comment uses its latest body.
Dispatch pauses when storage is unavailable. PR comments remain in the
```

with:

```markdown
queue for an individual message. A held comment uses its latest body. A
comment counts as sent once the pane has written its whole prompt.
Dispatch pauses when storage is unavailable, while the LLM session starts, and
once it has ended. PR comments remain in the
```

In `apps/difit-wrapper/docs/integrations.md`, replace:

```markdown
  dispatcher never sees them. An edit on GitHub replaces the local body unless
```

with:

```markdown
  comment queue never sees them. An edit on GitHub replaces the local body unless
```

In `apps/difit-wrapper/docs/testing.md`, replace:

```markdown
- `inject::dispatcher`: open human thread selection, the launch baseline,
  bulk and eager modes, and restoration of held comments.
```

with:

```markdown
- `agent`: the configured command runs in the user's interactive shell, and a
  saved conversation goes on only when something was said in it.
- `inject::dispatch`: open human threads, the launch baseline, and which
  messages are replies of the agent.
- `tui::app::session`: with a shell function in the place of the agent, the
  arguments of a first launch and of `Ctrl+N`, and which session ids are saved.
- `tui::app::prompts`: comments are held for one prompt, one marked "send now"
  goes alone, a "Send all" during the start waits for the session, and what
  happens to two comments when the session ends, is replaced, or `dif` quits
  while the first is being typed. The toolkit covers the queue itself.
```

In `apps/difit-wrapper/docs/testing.md`, replace:

```markdown
- `inject::reply_watcher`: baseline-then-log-once for new `claude` replies, with
  the `file:Lx` location; reviewer comments never logged as replies.
- `tui::keymap`: key→bytes encodings and injected prompt delivery, including
  frontend-specific delayed submit keys (`Enter` for Claude, `Tab` for Codex).
```

with:

```markdown
- `tui::app::llm`: a new reply of the agent is logged once, with its `file:Lx`
  location.
- `tui::app::select::typing`: a prompt waits for the session's composer, and its
  submit key comes 400 ms after the text. The toolkit covers which key that is.
```

In `apps/difit-wrapper/AGENTS.md`, replace:

```markdown
review document. Local comments reach the LLM pane through the dispatcher.
```

with:

```markdown
review document. Local comments reach the LLM pane through the comment queue.
```

- [ ] **Step 2: Run every check of the app, once**

Run:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Expected: no output from the first, no warning from the second, and every suite
passes. The library has 597 tests. If `tests/web_shell.rs` fails on macOS with
`Address already in use`, run it alone with `-- --test-threads=1`: its tests
pick free ports, and two of them can pick the same one.

- [ ] **Step 3: Check what is gone**

Run:

```sh
grep -rnE 'send_prompt_to_pty|llm_command|build_llm_command|project_dir_name|shell_quote|Dispatcher|pending_dispatches|new_reply_locations' src tests docs AGENTS.md
ls src/session.rs src/tui/keymap.rs src/tui/startup/llm_command.rs src/inject/dispatcher.rs src/inject/reply_watcher.rs
```

Expected: no line from the first command, and `No such file or directory` for
each of the five.

- [ ] **Step 4: Commit and push the branch**

```sh
git add docs AGENTS.md
git commit -m "docs(difit-wrapper): describe the LLM session and its queue"
git push -u origin HEAD
```

- [ ] **Step 5: Hand over the pull request's text**

Whoever owns the slice opens the pull request into `develop`, or into the branch
of `m7-dif-panes` while that one is open. Merging needs the maintainer's
approval, and the next dif slice may build on this branch until then.

Title: `feat(difit-wrapper): run the agent session with avandar-tui-kit`

```markdown
dif starts, resumes and types to Claude Code and Codex through the `agent` part
of `avandar-tui-kit`. dif's own command builder, search for a saved
conversation, prompt typing, comment dispatcher and reply watcher are deleted.

What a person sees:

- A prompt is submitted by a separate key press 400 ms after its text, instead
  of 200 ms. Its words arrive as one paste.
- A prompt that comes while another one waits for its submit key no longer lands
  inside it.
- A comment or a review asked for right after a start waits until the agent can
  take text, at most five seconds.
- When the agent ends while a comment is being typed, the comment stays in the
  queue if the agent got nothing of it. If it may have a part, the status line
  and the log say so. After `Ctrl+N`, "Send all" sends that one again.
- A saved session in which nothing was ever said starts fresh instead of failing
  to resume.

The words of the prompts, the choice of comments, bulk and eager mode and the
panes are the same. After the agent has ended nothing starts another one, as
before.

New tests run shell commands in the place of an agent: its arguments, a session
that starts slowly, and one that ends, is replaced or is left in the middle of a
prompt.

If you want to look at it: prepare a review in a signed-in Claude Code session
and in a Codex session, and see that the skill runs as a command. Nothing waits
for that.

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
