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
`PromptQueue` until its prompt was written. One that a session may have in part
is in dif's `UncertainComments`, apart from the held ones, and only the reviewer
can have it sent again.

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
[the queue](../specs/avandar-tui-agent.md#the-queue),
[the pane transport](../specs/avandar-tui-agent.md#the-pane-transport) and
[behavior that changes on purpose](../specs/roadmap.md#behavior-that-changes-on-purpose).

---

## Before you start

Work on a branch from `develop`, for example `feat/dif-agent`. While the pull
request of `m7-dif-panes` is open, start from its branch instead, and rebase
when it is merged.

| Needs | Command | Expected |
| --- | --- | --- |
| `m8-agent-control`, on the toolkit's `main` | `git clone --quiet --depth 1 https://github.com/AvandarLabs/avandar-tui-kit "$TOOLKIT" && grep -nE '^(agent\|resume-evidence\|uuid) = ' "$TOOLKIT/crates/avandar-tui-kit/Cargo.toml"`, after `export TOOLKIT="$(mktemp -d)/avandar-tui-kit"` | Three lines |
| `m7-dif-panes` | `grep -rn 'fn type_prompt' apps/difit-wrapper/src/tui/app/llm.rs` | One line |
| dif at its base passes | `cargo test --lib` in `apps/difit-wrapper` | PASS, 632 tests |

Tests that run a program in a pane start `$SHELL -ic` and wait up to 10 seconds.
A slow shell profile fails them. With zsh, `export ZDOTDIR="$(mktemp -d)"` gives
the tests an empty profile.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| The items under [Consumes](#consumes) exist with these signatures, at the root of `avandar_tui_kit::agent` | Read `$TOOLKIT/crates/avandar-tui-agent/src/lib.rs` and the files it names | Use the name the crate has. A missing item or another meaning is a toolkit change: stop and say so. |
| `take_send_results` still has the results of the old session after a shutdown and a new launch | Its documentation in `$TOOLKIT/crates/avandar-tui-agent/src/controller/mod.rs` | `a_replaced_session_is_reported_with_the_number_of_comments_that_can_be_sent_again` fails. Take the results in `restart_llm`, before the launch. |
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
pub struct SendResult { pub id: SendId, pub outcome: SendOutcome }
pub enum SendOutcome { Written, NotSent, PartlySent }
pub enum PromptOutcome {
    Sent { item_ids: Vec<String> },
    Returned { item_ids: Vec<String> },
    Uncertain { item_ids: Vec<String> },
}
impl PromptQueue { // and `Clone`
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
// src/inject/mode.rs
pub struct Delivery { pub mode: DeliveryMode, pub is_retry_allowed: bool }
impl DispatchControl {
    pub fn note_retry_offer(&self);
    pub fn take_delivery(&self) -> Delivery;
}
// src/inject/uncertain.rs
pub struct UncertainComments { /* by message id, private */ }
impl UncertainComments {
    pub fn add(&mut self, ids: impl IntoIterator<Item = String>);
    pub fn contains(&self, id: &str) -> bool;
    pub fn allow_retry(&mut self);
    pub fn withdraw_retry(&mut self) -> bool;
    pub fn count_waiting<'a>(&self, open_ids: impl IntoIterator<Item = &'a str>) -> usize;
    pub fn offer<'a>(&mut self, open_ids: impl IntoIterator<Item = &'a str>) -> usize;
    pub fn offered_ids(&self) -> Vec<String>;
    pub fn mark_sending(&mut self, send_id: SendId, ids: impl IntoIterator<Item = String>);
    pub fn settle(&mut self, result: SendResult) -> usize;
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
    pub uncertain_comments: UncertainComments,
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
    pub(crate) fn settle_replaced_session(&mut self, is_running: bool, now: Instant);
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
| `src/tui/app/prompts.rs`, `app/prompts_tests.rs`, `app/retry_tests.rs` | Create | What is typed into the session, what became of it, and what the reviewer is told |
| `src/inject/uncertain.rs`, `src/inject/uncertain_tests.rs` | Create | The comments that a session may have in part, and whether they can be sent again |
| `src/inject/prompt.rs`, `src/inject/dispatch.rs`, `src/inject/mode.rs` | Change | A prompt is a skill and its words. Open comments and replies are only picked here. |
| `src/shell_pane.rs`, `src/difit/server.rs`, `src/tui/open_target.rs` | Change | The environment of a pane has a name, and quoting is the toolkit's |
| `src/tui/app/llm.rs`, `app/mod.rs`, `app/review_surface.rs`, `app/scroll.rs`, `app/select.rs`, `src/tui/draw.rs`, `src/tui/event_loop.rs`, `src/tui/mod.rs`, `src/tui/shortcuts.rs`, `src/tui/start_review/control.rs`, `start_review/draw.rs`, `start_review/modal.rs`, `src/tui/startup/mod.rs`, `src/viewer_state/paths.rs` | Change | They use the session, its pane, or the new names |
| `src/tui/app/color_tests.rs`, `app/cursor_tests.rs`, `app/forward_tests.rs`, `app/leaving_tests.rs`, `app/llm_tests.rs`, `app/pane_tests.rs`, `app/select_tests.rs`, `app/typing_tests.rs`, `tests/protocol_git_addressing.rs` | Change | An agent in a test is started the way dif starts one |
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
- dif never sends again by itself what a session may have in part. Such a comment
  is neither held nor in `held.json`. After `Ctrl+N` has put a session that runs
  in the place of the old one, dif counts the ones still open, says so, and only
  a "Send all" asked for after that, in bulk mode, sends them once more. An
  earlier request, eager mode and a change of the mode never do.
- A warning names the agent and the number of comments, in the status line and in
  the log view. It never shows what a comment says, and says of no comment that
  the agent has read it.
- Prompts wait for marked pastes once, for at most five seconds from the launch.
  After that they are typed. The end of the wait proves nothing about the agent.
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
`src/tui/app/cursor_tests.rs`, `src/tui/app/leaving_tests.rs`,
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

The configured command runs in the user's shell. A conversation of Claude Code
goes on only when the user or the assistant said something in it, and one of
Codex only when a session file has the whole id. An id is saved only when dif
chose it, and a launch types nothing. The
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

    for turn in ["user", "assistant"] {
        let contents = format!("{{\"type\":\"summary\"}}\n{{\"type\":\"{turn}\"}}\n");
        fs::write(project.join("saved.jsonl"), contents).unwrap();
        let session_id = saved_id.clone();
        assert_eq!(plan(), SessionPlan::Resume { session_id }, "{turn}");
    }
}

#[test]
fn a_saved_codex_id_goes_on_only_with_the_session_file_that_has_all_of_it() {
    let home = tempfile::tempdir().unwrap();
    let day = home.path().join("sessions/2026/12/30");
    fs::create_dir_all(&day).unwrap();
    let read_variable =
        |name: &str| (name == "CODEX_HOME").then(|| home.path().to_string_lossy().into_owned());
    let saved_id = SessionId::new("0198f2c4-7a1b-7c3d-8e4f-0123456789ab").unwrap();
    let plan = || {
        let saved_id = Some(saved_id.clone());
        plan_launch(
            &CodexAdapter::new(),
            Path::new("/work/app"),
            saved_id,
            &read_variable,
        )
    };
    let write_session = |id: &str| {
        let name = format!("rollout-2026-12-30T10-20-30-{id}.jsonl");
        fs::write(day.join(name), "").unwrap();
    };

    assert!(matches!(plan(), SessionPlan::Fresh { .. }));
    write_session("0198f2c4-7a1b-7c3d-8e4f-0123456789a");
    assert!(matches!(plan(), SessionPlan::Fresh { .. }));

    // The file says nothing of a turn, and is not asked for one.
    write_session(saved_id.as_str());
    let session_id = saved_id.clone();
    assert_eq!(plan(), SessionPlan::Resume { session_id });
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
use super::super::select::tests::{fixture, frame};
```

with:

```rust
use super::super::select::tests::{fixture, frame};
use super::super::session::tests::run_agent;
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
    app.restart_llm(LEAVES_A_PROGRAM).unwrap();
    lose_child(&app.llm);

    app.restart_difit();
    app.restart_llm("exec sleep 30").unwrap();
```

with:

```rust
    run_agent(&mut app, LEAVES_A_PROGRAM);
    lose_child(app.llm_pane());

    app.restart_difit();
    run_agent(&mut app, "exec sleep 30");
```

In `apps/difit-wrapper/src/tui/app/pane_tests.rs`, replace:

```rust
        for pane in [&app.difit, &app.llm] {
```

with:

```rust
        for pane in [&app.difit, app.llm_pane()] {
```

In `apps/difit-wrapper/src/tui/app/pane_tests.rs`, replace:

```rust
    let (_dir, mut app) = fixture();
    app.restart_llm(LEAVES_A_PROGRAM).unwrap();
    lose_child(&app.llm);
```

with:

```rust
    let (_dir, mut app) = fixture();
    run_agent(&mut app, LEAVES_A_PROGRAM);
    lose_child(app.llm_pane());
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

In `apps/difit-wrapper/src/tui/app/cursor_tests.rs`, replace:

```rust
use super::select::tests::{fixture, frame};
```

with:

```rust
use super::select::tests::{fixture, frame};
use super::session::tests::run_agent;
```

In `apps/difit-wrapper/src/tui/app/cursor_tests.rs`, replace:

```rust
    app.restart_llm(&command).unwrap();
```

with:

```rust
    run_agent(&mut app, &command);
```

In `apps/difit-wrapper/src/tui/app/cursor_tests.rs`, replace:

```rust
            && app.llm.with_screen(|screen| screen.cursor()) == cursor.map(Position::from)
```

with:

```rust
            && app.llm_pane().with_screen(|screen| screen.cursor()) == cursor.map(Position::from)
```

In `apps/difit-wrapper/src/tui/app/leaving_tests.rs`, replace:

```rust
use super::select::tests::fixture;
```

with:

```rust
use super::select::tests::fixture;
use super::session::tests::run_agent;
```

In `apps/difit-wrapper/src/tui/app/leaving_tests.rs`, replace:

```rust
    app.restart_llm(&command("agent")).unwrap();
    app.difit = spawn_shell_pane(&command("difit"), dir.path()).unwrap();
    for pane in [&app.llm, &app.difit] {
```

with:

```rust
    run_agent(&mut app, &command("agent"));
    app.difit = spawn_shell_pane(&command("difit"), dir.path()).unwrap();
    for pane in [app.llm_pane(), &app.difit] {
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

use crate::shell_pane::{create_pane, shell_environment};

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
    let pane = create_pane();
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

/// Continues the conversation `saved_id` when the agent's own files show it,
/// and otherwise starts a new one.
///
/// For Claude Code that is a transcript with a turn of the user or the assistant
/// in it, and for Codex a session file with the whole id in its name.
/// `read_variable` reads the environment the agent gets.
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
        if let Err(error) = self.llm.shutdown() {
            let session = format!("the old {} session", self.agent_kind.label());
            self.report_failed_end(&session, error);
        }
        // The start refuses while anything of the old session is left.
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
        if let Err(error) = self.llm.shutdown() {
            let session = format!("the old {} session", self.agent_kind.label());
            self.report_failed_end(&session, error);
        }
        // The start refuses while anything of the old session is left.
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

Expected: PASS, 621 tests in the library and 9 in the other file.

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

A prompt is one paste, the key that submits it comes 400 ms later, and no other
prompt lands in between. The prompts of a session that starts wait until it asks
for marked pastes, five seconds from its launch at most and only once, and
`Ctrl+N` forgets what waited for the old one. The recording agent now stops at a byte that no paste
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
use super::{App, Panel, frame};
```

with:

```rust
use super::{App, Panel, frame};
use crate::inject::prompt::Prompt;
```

In `apps/difit-wrapper/src/tui/app/typing_tests.rs`, replace:

```rust
    assert_eq!(app.focus, Panel::Difit);
    assert_eq!(take_agent_input(&mut app, &dir.path().join("input")), b"");
}
```

with:

```rust
    assert_eq!(app.focus, Panel::Difit);
    assert_eq!(take_agent_input(&mut app, &dir.path().join("input")), b"");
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
fn prompts_are_typed_when_no_paste_was_asked_for_five_seconds_after_the_launch() {
    let before_launch = Instant::now();
    let (dir, mut app) = with_recording_agent("");
    let after_wait = Instant::now() + Duration::from_secs(5);

    app.type_prompt(Prompt::from_text("one\ntwo".into()));
    app.send_waiting_prompts(before_launch + Duration::from_millis(4_900));
    assert!(app.llm_pane().recent_writes().is_empty());
    app.send_waiting_prompts(after_wait);
    // The wait is over: a later prompt has none of its own.
    app.type_prompt(Prompt::from_text("three".into()));
    app.send_waiting_prompts(after_wait);

    assert!(app.waiting_prompts.is_empty());
    assert_eq!(
        take_agent_input(&mut app, &dir.path().join("input")),
        b"one\ntwo\rthree\r"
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

The controller's `NotReady` keeps a prompt in the list. There is no deadline of
dif's own: the toolkit counts the five seconds from the launch.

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

    /// Type the prompts that wait, in order, as soon as the session has asked for
    /// marked pastes. A session that has not done so five seconds after its
    /// launch gets them typed. No prompt waits longer than that, and the end of
    /// the wait does not say that the agent reads them.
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

Expected: PASS, 622 tests.

- [ ] **Step 7: Commit**

```sh
git add -A src
git commit -m "feat(difit-wrapper): type prompts through the agent controller"
```

### Task 3: Review comments

**Files:** `src/tui/app/prompts_tests.rs`, `src/tui/app/retry_tests.rs`,
`src/inject/uncertain_tests.rs`, `src/inject/uncertain.rs`,
`src/tui/app/prompts.rs`, `src/tui/app/select_tests.rs`,
`src/tui/app/forward_tests.rs`, `src/tui/app/typing_tests.rs`,
`src/inject/dispatch.rs`, `src/inject/dispatcher.rs`, `src/inject/mode.rs`,
`src/inject/mod.rs`, `src/tui/app/mod.rs`, `src/tui/app/llm.rs`,
`src/tui/app/review_surface.rs`, `src/tui/event_loop.rs`,
`src/tui/startup/mod.rs`

- [ ] **Step 1: Write the failing tests**

Comments are held for one prompt, and one marked "send now" goes alone. A "Send
all" waits for a session that starts. The others make the pause inside a prompt a
minute long, so that the session ends, is replaced, or dif quits while the first
of two comments is being typed.

Create `apps/difit-wrapper/src/tui/app/prompts_tests.rs`:

```rust
//! How review comments reach the LLM session.

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use avandar_tui_kit::agent::ClaudeCodeAdapter;
use tempfile::TempDir;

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
    show_threads(app, ids.iter().map(|id| thread(id)).collect());
}

fn show_threads(app: &App, threads: Vec<Thread>) {
    let doc = ThreadsDoc {
        version: 1,
        threads,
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
fn a_send_all_during_the_start_waits_until_the_session_takes_text() {
    let before_launch = Instant::now();
    let (dir, mut app) = with_recording_agent("");
    let after_wait = Instant::now() + Duration::from_secs(5);
    let dispatch = Arc::clone(&app.comment_channels.dispatch);
    show_comments(&app, &[]);
    app.inject_pending(before_launch);
    show_comments(&app, &["m1"]);
    dispatch.request_send_all();

    app.inject_pending(before_launch);
    assert_eq!(dispatch.queued(), 1);
    assert!(app.llm_pane().recent_writes().is_empty());

    app.inject_pending(after_wait);
    assert_eq!(dispatch.queued(), 0);
    let input = take_agent_input(&mut app, &dir.path().join("input"));
    assert!(input.ends_with(b"\"body m1\"\r"));
}

/// An app whose agent waits a minute between the parts of a prompt, so that
/// what happens meanwhile happens inside one. Two comments are on their way, in
/// one prompt in bulk mode and in two otherwise.
fn with_two_comments_on_their_way(agent: &str, is_bulk: bool) -> (TempDir, App) {
    let (dir, mut app) = fixture();
    let adapter = ClaudeCodeAdapter::new().with_submit_settle(Duration::from_secs(60));
    app.llm = create_llm_session(Arc::new(adapter));
    app.held_comments = HeldComments::load(Some(dir.path().join("held.json")));
    run_agent(
        &mut app,
        &format!("stty raw -echo; printf '{PASTE_MODE}ready'; {agent}"),
    );
    wait_for_text(app.llm_pane(), "ready");
    show_comments(&app, &[]);
    app.inject_pending(Instant::now());
    show_comments(&app, &["m1", "m2"]);
    let dispatch = &app.comment_channels.dispatch;
    dispatch.set_bulk(is_bulk);
    if is_bulk {
        dispatch.request_send_all();
    }
    app.inject_pending(Instant::now());
    assert_eq!(app.comment_channels.dispatch.queued(), 0);
    (dir, app)
}

/// The log view as one line, so that no text in it is broken.
fn read_log(app: &App) -> String {
    app.difit.live_text().replace('\n', "")
}

#[test]
fn a_session_that_ends_inside_a_prompt_is_reported_and_the_rest_is_held() {
    let (_dir, mut app) = with_two_comments_on_their_way("exec head -c 1 >/dev/null", false);

    wait_until("the end of the agent", || {
        app.inject_pending(Instant::now());
        app.notice.is_some()
    });

    let notice = app.notice.take().unwrap().0;
    assert_eq!(notice, "Claude may have only part of 1 review comment(s)");
    let log = read_log(&app);
    assert!(log.contains(&format!("[dif] {notice}. dif does not send")));
    assert!(!log.contains("Send all"));
    assert!(!log.contains("body m1"));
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
fn quitting_holds_the_comments_the_session_did_not_get_for_the_next_launch() {
    let (dir, mut app) = with_two_comments_on_their_way("exec cat", false);
    let held = dir.path().join("held.json");
    assert!(!held.exists());
    wait_for_text(app.llm_pane(), "/review-respond");

    app.end_panes().unwrap();

    assert_eq!(fs::read_to_string(held).unwrap(), "[\n  \"m2\"\n]");
}

#[path = "retry_tests.rs"]
mod retry;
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

What `Ctrl+N` leaves has a file of its own. A "Send all" from before the warning,
eager mode, a change of the mode, a replacement that fails, the next tick and the
next launch send nothing again. A new "Send all" during the start does, together
with what is held, as the comments read then, and once.

Create `apps/difit-wrapper/src/tui/app/retry_tests.rs`:

```rust
//! What becomes of comments that a session had only in part when `Ctrl+N` put
//! another one in its place.

use avandar_tui_kit::agent::PromptQueue;

use super::*;

const HINT: &str = "In Bulk mode, \"Send all\" in the browser sends them again.";

/// Do what `Ctrl+N` does while the first prompt is being typed. The new session
/// is one that starts and does not ask for pastes. The mode is bulk.
fn replace_session(app: &mut App) {
    wait_for_text(app.llm_pane(), "/review-respond");
    app.comment_channels.dispatch.set_bulk(true);
    app.llm_cmd = "exec sleep 30 #".into();
    app.new_llm_session();
}

/// An app after [`replace_session`]. The old session may have `m1` in part and
/// has nothing of `m2`.
fn with_replaced_session() -> (TempDir, App) {
    let (dir, mut app) = with_two_comments_on_their_way("exec cat", false);
    replace_session(&mut app);
    (dir, app)
}

/// Let the new session be one that records what it gets, with the usual pauses,
/// and tick until it takes text.
fn tick_until_ready(app: &mut App, directory: &Path) {
    app.llm = create_llm_session(app.agent_kind.create_adapter());
    let recording = format!("stty raw -echo; printf '{PASTE_MODE}ready'; exec cat > input");
    run_agent(app, &recording);
    let input = directory.join("input");
    wait_until("the agent's input file", || input.exists());
    wait_for_text(app.llm_pane(), "ready");
    app.inject_pending(Instant::now());
}

#[test]
fn a_replaced_session_is_reported_with_the_number_of_comments_that_can_be_sent_again() {
    let (_dir, mut app) = with_replaced_session();

    let notice = app.notice.take().unwrap().0;
    let expected = "Claude may have only part of 1 review comment(s): \"Send all\" can retry";
    assert_eq!(notice, expected);
    let log = read_log(&app);
    assert!(log.contains("nothing of 1 open review comment(s)"), "{log}");
    assert!(log.contains(HINT) && !log.contains("body m1"), "{log}");
    assert_eq!(app.comment_channels.dispatch.queued(), 2, "each once");
    assert_eq!(app.held_comments.ids(), ["m2"], "the other one is not held");

    app.inject_pending(Instant::now());
    assert!(app.notice.is_none(), "it is said once");
    assert_eq!(app.comment_channels.dispatch.queued(), 2);
}

#[test]
fn a_send_all_from_before_the_warning_sends_only_the_held_comments() {
    let (dir, mut app) = with_two_comments_on_their_way("exec cat", false);
    app.comment_channels.dispatch.request_send_all();
    replace_session(&mut app);

    tick_until_ready(&mut app, dir.path());

    assert_eq!(app.comment_channels.dispatch.queued(), 1);
    assert_eq!(take_prompts(&mut app, dir.path()), [["m2"]]);
}

#[test]
fn eager_mode_does_not_send_an_uncertain_comment_again() {
    let (dir, mut app) = with_replaced_session();
    app.comment_channels.dispatch.set_bulk(false);

    tick_until_ready(&mut app, dir.path());

    assert_eq!(app.comment_channels.dispatch.queued(), 1);
    assert_eq!(take_prompts(&mut app, dir.path()), [["m2"]]);
}

#[test]
fn a_change_of_the_mode_takes_uncertain_comments_out_of_a_send_all() {
    let (dir, mut app) = with_replaced_session();
    let dispatch = Arc::clone(&app.comment_channels.dispatch);
    dispatch.request_send_all();
    dispatch.set_bulk(false);
    dispatch.set_bulk(true);

    tick_until_ready(&mut app, dir.path());
    assert_eq!(dispatch.queued(), 1);
    dispatch.request_send_all();
    app.inject_pending(Instant::now());

    assert_eq!(dispatch.queued(), 0);
    assert_eq!(take_prompts(&mut app, dir.path()), [["m2"], ["m1"]]);
}

#[test]
fn a_replacement_that_fails_offers_no_retry() {
    let (dir, mut app) = with_two_comments_on_their_way("exec cat", false);
    app.repo_root = dir.path().join("gone");
    replace_session(&mut app);

    assert!(!app.llm_alive());
    let notice = app.notice.take().unwrap().0;
    assert_eq!(notice, "Claude may have only part of 1 review comment(s)");
    let log = read_log(&app);
    assert!(log.contains("[dif] Failed to start a new Claude session"));
    assert!(!log.contains("Send all"), "{log}");
    assert_eq!(app.comment_channels.dispatch.queued(), 1);
    assert_eq!(app.held_comments.ids(), ["m2"]);
}

#[test]
fn a_new_send_all_during_the_start_sends_all_that_waits_in_one_prompt_once() {
    let (dir, mut app) = with_replaced_session();
    let dispatch = Arc::clone(&app.comment_channels.dispatch);
    dispatch.request_send_all();
    app.inject_pending(Instant::now());
    assert_eq!(dispatch.queued(), 2, "the session has just started");

    tick_until_ready(&mut app, dir.path());
    assert_eq!(dispatch.queued(), 0);
    assert_eq!(take_prompts(&mut app, dir.path()), [["m1", "m2"]]);

    dispatch.request_send_all();
    app.inject_pending(Instant::now());
    assert_eq!(dispatch.queued(), 0);
    let input = take_agent_input(&mut app, &dir.path().join("input"));
    let prompts = String::from_utf8(input).unwrap();
    assert_eq!(prompts.matches("/review-respond").count(), 1);
}

#[test]
fn a_retry_sends_a_comment_as_it_reads_now_and_none_that_is_closed_or_gone() {
    for is_closed in [true, false] {
        let (dir, mut app) = with_two_comments_on_their_way("exec cat", true);
        replace_session(&mut app);
        let dispatch = Arc::clone(&app.comment_channels.dispatch);
        assert_eq!(dispatch.queued(), 2, "both were in the prompt");
        assert!(app.held_comments.ids().is_empty());

        let mut threads = vec![thread("m1")];
        threads[0].messages[0].body = "m1 in new words".into();
        if is_closed {
            threads.push(thread("m2"));
            threads[1].state = ThreadState::Resolved;
        }
        show_threads(&app, threads);
        dispatch.request_send_all();
        tick_until_ready(&mut app, dir.path());

        assert_eq!(dispatch.queued(), 0);
        let input = take_agent_input(&mut app, &dir.path().join("input"));
        let prompt = String::from_utf8(input).unwrap();
        assert_eq!(prompt.matches("/review-respond").count(), 1);
        assert!(prompt.contains("m1 in new words"), "{prompt}");
        assert!(!prompt.contains("body m"), "{prompt}");
    }
}

#[test]
fn an_uncertain_comment_waits_for_the_reviewer_on_every_tick_and_not_for_the_next_launch() {
    let (dir, mut app) = with_replaced_session();
    tick_until_ready(&mut app, dir.path());
    for _ in 0..3 {
        app.inject_pending(Instant::now());
    }
    assert_eq!(app.comment_channels.dispatch.queued(), 2);
    assert!(take_prompts(&mut app, dir.path()).is_empty());
    app.end_panes().unwrap();

    let (next_dir, mut next_app) = with_recording_agent(PASTE_MODE);
    let held = HeldComments::load(Some(dir.path().join("held.json")));
    next_app.comment_queue = PromptQueue::from_held(held.ids().iter().cloned());
    show_comments(&next_app, &["m1", "m2"]);
    next_app.comment_channels.dispatch.request_send_all();
    next_app.inject_pending(Instant::now());

    assert_eq!(take_prompts(&mut next_app, next_dir.path()), [["m2"]]);
}

#[test]
fn the_end_of_the_new_session_takes_the_offer_back() {
    let (_dir, mut app) = with_replaced_session();
    app.comment_channels.dispatch.request_send_all();
    app.llm.shutdown().unwrap();

    app.inject_pending(Instant::now());

    let notice = app.notice.take().unwrap().0;
    assert_eq!(notice, "\"Send all\" can no longer retry");
    assert!(read_log(&app).contains("\"Send all\" no longer covers them."));
    assert_eq!(app.comment_channels.dispatch.queued(), 1);
    assert_eq!(app.held_comments.ids(), ["m2"]);
}
```

The rules by themselves, without a session:

Create `apps/difit-wrapper/src/inject/uncertain_tests.rs`:

```rust
//! When a comment that a session may have in part can be sent again.

use super::*;

const OPEN: [&str; 2] = ["m1", "m2"];

fn result(number: u64, outcome: SendOutcome) -> SendResult {
    SendResult {
        id: SendId::new(number),
        outcome,
    }
}

/// `m1`, `m2` and the closed `m3`, told to the reviewer after a replacement.
fn offered_comments() -> UncertainComments {
    let mut comments = UncertainComments::default();
    comments.add(["m1", "m2", "m3"].map(str::to_owned));
    comments.allow_retry();
    assert_eq!(comments.offer(OPEN), 2);
    comments
}

#[test]
fn nothing_is_offered_before_another_session_runs() {
    let mut comments = UncertainComments::default();
    comments.add(["m1".to_owned()]);

    assert!(comments.contains("m1") && !comments.contains("m2"));
    assert_eq!((comments.count_waiting(OPEN), comments.offer(OPEN)), (0, 0));
    assert!(!comments.withdraw_retry(), "nothing was promised");

    comments.allow_retry();
    assert!(comments.offered_ids().is_empty(), "nobody was told yet");
    assert_eq!((comments.count_waiting(OPEN), comments.offer(OPEN)), (1, 1));
    assert_eq!(comments.offered_ids(), ["m1"]);
}

#[test]
fn each_open_comment_is_counted_and_offered_once() {
    let mut comments = offered_comments();
    assert_eq!((comments.count_waiting(OPEN), comments.offer(OPEN)), (2, 0));
    assert_eq!(comments.offered_ids(), OPEN);

    assert_eq!(comments.offer(["m3"]), 1, "it is open again");
}

#[test]
fn an_offer_ends_with_the_session_it_was_made_for() {
    let mut comments = offered_comments();
    assert!(comments.withdraw_retry());
    assert_eq!(comments.count_waiting(OPEN), 0);
    assert!(comments.offered_ids().is_empty());

    let mut comments = offered_comments();
    comments.allow_retry();
    assert!(comments.offered_ids().is_empty());
    assert_eq!(comments.offer(OPEN), 2, "the next session has none either");
}

#[test]
fn a_retry_is_forgotten_offered_again_or_reported_by_what_became_of_it() {
    for (outcome, num_uncertain, num_waiting) in [
        (SendOutcome::Written, 0, 0),
        (SendOutcome::NotSent, 0, 2),
        (SendOutcome::PartlySent, 2, 0),
    ] {
        let mut comments = offered_comments();
        comments.mark_sending(SendId::new(7), OPEN.map(str::to_owned));
        assert_eq!(comments.count_waiting(OPEN), 0, "they are on their way");

        assert_eq!(comments.settle(result(6, outcome)), 0, "another prompt");
        assert_eq!(comments.settle(result(7, outcome)), num_uncertain);

        assert_eq!(comments.count_waiting(OPEN), num_waiting, "{outcome:?}");
        assert_eq!(comments.offer(OPEN), 0, "{outcome:?}");
        assert_eq!(comments.contains("m1"), outcome != SendOutcome::Written);
    }
}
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
        assert_eq!(control.take_delivery().mode, DeliveryMode::Hold);
        control.request_send_all();
        assert_eq!(control.take_delivery().mode, DeliveryMode::SendAll);
        assert_eq!(control.take_delivery().mode, DeliveryMode::Hold);
        control.set_bulk(false);
        assert_eq!(control.take_delivery().mode, DeliveryMode::Eager);
    }

    /// Whether the pending "Send all" sends, and what it covers.
    fn take_send_all_with_retry(control: &DispatchControl) -> bool {
        let delivery = control.take_delivery();
        assert_eq!(delivery.mode, DeliveryMode::SendAll);
        delivery.is_retry_allowed
    }

    #[test]
    fn a_send_all_covers_a_retry_only_when_it_was_offered_before() {
        let control = DispatchControl::new();
        control.request_send_all();
        control.note_retry_offer();
        assert!(!take_send_all_with_retry(&control), "asked for too early");
        assert!(!control.take_delivery().is_retry_allowed);

        control.request_send_all();
        assert!(take_send_all_with_retry(&control));
        assert!(!control.take_delivery().is_retry_allowed, "only once");
    }

    #[test]
    fn a_change_of_the_mode_is_no_consent_to_a_retry() {
        let control = DispatchControl::new();
        control.note_retry_offer();
        control.request_send_all();
        control.set_bulk(false);
        assert!(!control.take_delivery().is_retry_allowed);
        control.set_bulk(true);
        assert!(!take_send_all_with_retry(&control));

        control.request_send_all();
        control.set_bulk(true);
        assert!(take_send_all_with_retry(&control), "nothing changed");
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
        uncertain_comments: crate::inject::uncertain::UncertainComments::default(),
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
``struct `app::App` has no field named `comment_queue` ``,
``cannot find `uncertain` in `inject` `` and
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

In `apps/difit-wrapper/src/inject/mod.rs`, delete:

```rust
pub mod dispatcher;
```

In `apps/difit-wrapper/src/inject/mod.rs`, replace:

```rust
pub mod reply_watcher;
```

with:

```rust
pub mod reply_watcher;
pub mod uncertain;
```

A "Send all" remembers when it was asked for. An offer to send comments again and
a change of the mode make it too old to cover them.

In `apps/difit-wrapper/src/inject/mode.rs`, replace:

```rust
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use avandar_tui_kit::tasks::TakeOnce;

use super::dispatcher::Delivery;
```

with:

```rust
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

use avandar_tui_kit::agent::DeliveryMode;
use avandar_tui_kit::tasks::TakeOnce;

/// What one tick does with the open comments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Delivery {
    /// Which of the comments go that no session has anything of.
    pub mode: DeliveryMode,
    /// Whether the ones an earlier session may have in part go with them.
    pub is_retry_allowed: bool,
}

impl Delivery {
    /// Nothing goes but what was marked "send now".
    pub const HOLD: Self = Self::without_retry(DeliveryMode::Hold);

    const fn without_retry(mode: DeliveryMode) -> Self {
        Self {
            mode,
            is_retry_allowed: false,
        }
    }
}
```

In `apps/difit-wrapper/src/inject/mode.rs`, replace:

```rust
    send_all: TakeOnce<()>,
```

with:

```rust
    /// Grows when the reviewer is offered a retry, and when the mode changes.
    consent_terms: AtomicU64,
    /// Holds the `consent_terms` a "Send all" was asked for under.
    send_all: TakeOnce<u64>,
```

In `apps/difit-wrapper/src/inject/mode.rs`, replace:

```rust
            bulk: AtomicBool::new(true),
```

with:

```rust
            bulk: AtomicBool::new(true),
            consent_terms: AtomicU64::new(0),
```

In `apps/difit-wrapper/src/inject/mode.rs`, replace:

```rust
        self.bulk.store(bulk, Ordering::Relaxed);
    }

    /// Ask the event loop to send every held comment on its next tick.
    pub fn request_send_all(&self) {
        self.send_all.put(());
```

with:

```rust
        if self.bulk.swap(bulk, Ordering::Relaxed) != bulk {
            self.renew_consent_terms();
        }
    }

    /// Ask the event loop to send every held comment on its next tick. That
    /// covers the comments an earlier session may have in part when the reviewer
    /// was offered to send them again before, and the mode stays until then.
    pub fn request_send_all(&self) {
        self.send_all
            .put(self.consent_terms.load(Ordering::Relaxed));
    }

    /// The reviewer was just told that "Send all" can send comments again. Only
    /// one asked for after this does.
    pub fn note_retry_offer(&self) {
        self.renew_consent_terms();
    }

    fn renew_consent_terms(&self) {
        self.consent_terms.fetch_add(1, Ordering::Relaxed);
```

In `apps/difit-wrapper/src/inject/mode.rs`, replace:

```rust
            Delivery::Eager
        } else if self.take_send_all() {
            Delivery::SendAll
        } else {
            Delivery::Hold
        }
```

with:

```rust
            return Delivery::without_retry(DeliveryMode::Eager);
        }
        self.send_all
            .take()
            .map_or(Delivery::HOLD, |terms| Delivery {
                mode: DeliveryMode::SendAll,
                is_retry_allowed: terms == self.consent_terms.load(Ordering::Relaxed),
            })
```

- [ ] **Step 5: Keep apart what a session may have in part**

Create `apps/difit-wrapper/src/inject/uncertain.rs`:

```rust
//! The review comments that a session may have in part.
//!
//! dif does not send them again by itself, so they are neither due nor held,
//! and the next launch knows nothing of them. When another session has taken the
//! place of the one that may have them, the reviewer is told how many are still
//! open. A "Send all" asked for after that sends them once more.

use std::collections::BTreeMap;

use avandar_tui_kit::agent::{SendId, SendOutcome, SendResult};

/// Where one of them stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Standing {
    /// There is no other session it could be sent to.
    Reported,
    /// There is one, and the reviewer was not told yet.
    Replaced,
    /// The reviewer was told that "Send all" sends it again.
    Offered,
    /// Its prompt is on its way to the other session.
    Sending(SendId),
}

/// Remembers them by message id, apart from the ones that are held.
#[derive(Debug, Default)]
pub struct UncertainComments {
    standings: BTreeMap<String, Standing>,
}

impl UncertainComments {
    /// The session that runs, or has just ended, may have these in part.
    pub fn add(&mut self, ids: impl IntoIterator<Item = String>) {
        let reported = ids.into_iter().map(|id| (id, Standing::Reported));
        self.standings.extend(reported);
    }

    /// Whether some session may have the comment `id` in part.
    #[must_use]
    pub fn contains(&self, id: &str) -> bool {
        self.standings.contains_key(id)
    }

    /// Another session runs in the place of the one that may have them.
    pub fn allow_retry(&mut self) {
        self.replace_waiting(Standing::Replaced);
    }

    /// No session runs that they could be sent to. Returns whether the reviewer
    /// had been told that there is one.
    pub fn withdraw_retry(&mut self) -> bool {
        let had_offer = !self.offered_ids().is_empty();
        self.replace_waiting(Standing::Reported);
        had_offer
    }

    fn replace_waiting(&mut self, standing: Standing) {
        let waiting = self.standings.values_mut();
        waiting
            .filter(|current| !matches!(current, Standing::Sending(_)))
            .for_each(|current| *current = standing);
    }

    /// How many of the open comments wait for the reviewer to send them again.
    #[must_use]
    pub fn count_waiting<'a>(&self, open_ids: impl IntoIterator<Item = &'a str>) -> usize {
        let standings = open_ids.into_iter().filter_map(|id| self.standings.get(id));
        standings
            .filter(|standing| matches!(standing, Standing::Replaced | Standing::Offered))
            .count()
    }

    /// Offer the open ones that the reviewer was not told of yet, and return
    /// how many these are.
    pub fn offer<'a>(&mut self, open_ids: impl IntoIterator<Item = &'a str>) -> usize {
        let mut num_offered = 0;
        for id in open_ids {
            if let Some(standing) = self.standings.get_mut(id)
                && *standing == Standing::Replaced
            {
                *standing = Standing::Offered;
                num_offered += 1;
            }
        }
        num_offered
    }

    /// The ones that a "Send all" sends again.
    #[must_use]
    pub fn offered_ids(&self) -> Vec<String> {
        let offered = self.standings.iter();
        offered
            .filter(|(_, standing)| **standing == Standing::Offered)
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// The prompt `send_id` with these is on its way.
    pub fn mark_sending(&mut self, send_id: SendId, ids: impl IntoIterator<Item = String>) {
        let sending = ids.into_iter().map(|id| (id, Standing::Sending(send_id)));
        self.standings.extend(sending);
    }

    /// Hear what became of a prompt, and return how many of these comments the
    /// new session may have in part as well. One it has whole is forgotten. One
    /// it has nothing of waits for another "Send all".
    pub fn settle(&mut self, result: SendResult) -> usize {
        let sending = Standing::Sending(result.id);
        let is_affected = |standing: &Standing| *standing == sending;
        let num_affected = self.standings.values().filter(|s| is_affected(s)).count();
        match result.outcome {
            SendOutcome::Written => {
                self.standings.retain(|_, standing| !is_affected(standing));
                0
            }
            SendOutcome::NotSent => {
                self.replace(sending, Standing::Offered);
                0
            }
            _ => {
                self.replace(sending, Standing::Reported);
                num_affected
            }
        }
    }

    fn replace(&mut self, from: Standing, to: Standing) {
        let standings = self.standings.values_mut();
        standings
            .filter(|standing| **standing == from)
            .for_each(|standing| *standing = to);
    }
}

#[cfg(test)]
#[path = "uncertain_tests.rs"]
mod tests;
```

- [ ] **Step 6: Type what is due, and hear what became of it**

A comment is done when its prompt was written, not when it was handed over. For a
retry the queue is asked on a copy, so that in the queue itself no comment that a
session may have in part is ever due again. `publish_waiting` shows the browser
the count first, then tells the reviewer, and only then lets a new "Send all"
cover them.

In `apps/difit-wrapper/src/tui/app/prompts.rs`, replace:

```rust
//! What dif says to the LLM session, each prompt as a turn of its own.
```

with:

```rust
//! What dif says to the LLM session, each prompt as a turn of its own: what the
//! reviewer asks for, and the review comments.
```

In `apps/difit-wrapper/src/tui/app/prompts.rs`, replace:

```rust
use avandar_tui_kit::agent::{AgentError, SendId};

```

with:

```rust
use avandar_tui_kit::agent::{AgentError, DeliveryMode, PromptOutcome, QueueSelection, SendId};
use avandar_tui_kit::widgets::style::theme::Role;

use crate::inject::dispatch::{PendingComment, human_message_ids, open_comments};
use crate::inject::mode::Delivery;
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
    /// A comment stays due until its prompt was typed, and is never typed again
    /// by itself. Pauses when canonical storage is unavailable, and once the
    /// session has ended and the comments it did not get are held.
    pub fn inject_pending(&mut self, now: Instant) {
        let num_uncertain = self.settle_prompts();
        let is_alive = self.llm_alive();
        let has_lost_retry = !is_alive && self.withdraw_retry(now);
        self.report_uncertain(num_uncertain.unwrap_or_default(), now);
        if is_alive || num_uncertain.is_some() || has_lost_retry {
            self.deliver_comments(now);
        }
    }

    /// Hear what the session that `Ctrl+N` has ended did not get. Only when
    /// another one `is_running` in its place can the reviewer send again what
    /// the old one may have in part.
    pub(crate) fn settle_replaced_session(&mut self, is_running: bool, now: Instant) {
        let num_uncertain = self.settle_prompts();
        if is_running {
            self.uncertain_comments.allow_retry();
        } else {
            self.withdraw_retry(now);
        }
        self.report_uncertain(num_uncertain.unwrap_or_default(), now);
        self.deliver_comments(now);
    }

    fn deliver_comments(&mut self, now: Instant) {
        let Some((comments, delivery)) = self.read_open_comments(now) else {
            return;
        };
        let selection = self.select_due(&comments, delivery);
        if delivery.mode == DeliveryMode::SendAll && !selection.prompts.is_empty() {
            self.log(
                Role::Info,
                "↪ Sending held review comments to the LLM (requested from the browser)…",
            );
        }
        let mut held_ids = selection.held_ids;
        for items in selection.prompts {
            let ids = items.iter().map(|comment| comment.message_id.clone());
            let (retried_ids, new_ids): (Vec<_>, Vec<_>) =
                ids.partition(|id| self.uncertain_comments.contains(id));
            match self.send_prompt(&self.prompts.respond(&items), now) {
                Ok(send_id) => {
                    self.comment_queue.mark_pending(send_id, new_ids);
                    self.uncertain_comments.mark_sending(send_id, retried_ids);
                }
                Err(_) => held_ids.extend(new_ids),
            }
        }
        self.publish_waiting(&comments, &held_ids, now);
    }

    /// Read the open comments, and what the browser asked to do with them. A
    /// "Send all" is only taken while the session can take text, so it is never
    /// lost to a session that starts or has ended.
    fn read_open_comments(&mut self, now: Instant) -> Option<(Vec<PendingComment>, Delivery)> {
        let is_ready = self.llm.paste_mode(now).is_some();
        let dispatch = &self.comment_channels.dispatch;
        let queue = &mut self.comment_queue;
        let live = &self.comment_channels.live;
        let (comments, delivery, send_now) = live.read_dispatch_document(|doc| {
            queue.seed_baseline(human_message_ids(doc));
            let delivery = if is_ready {
                dispatch.take_delivery()
            } else {
                Delivery::HOLD
            };
            (open_comments(doc), delivery, dispatch.take_send_now())
        })?;
        queue.request_now(send_now);
        Some((comments, delivery))
    }

    /// The prompts that are due. With a retry, the comments that an earlier
    /// session may have in part are in the one prompt with the held ones.
    fn select_due<'a>(
        &self,
        comments: &'a [PendingComment],
        delivery: Delivery,
    ) -> QueueSelection<'a, PendingComment> {
        if !delivery.is_retry_allowed {
            return self
                .comment_queue
                .select(comments, message_id, delivery.mode);
        }
        // In the queue itself they would be due from now on, asked for or not.
        let mut queue = self.comment_queue.clone();
        queue.put_back(self.uncertain_comments.offered_ids());
        queue.select(comments, message_id, delivery.mode)
    }

    /// Show the browser how many comments wait for a "Send all", and save the
    /// held ones for the next launch. Then offer the ones that can be sent
    /// again: only a "Send all" that comes after that covers them.
    fn publish_waiting(&mut self, comments: &[PendingComment], held_ids: &[String], now: Instant) {
        let open_ids = || comments.iter().map(message_id);
        let num_waiting = held_ids.len() + self.uncertain_comments.count_waiting(open_ids());
        self.comment_channels.dispatch.set_queued(num_waiting);
        self.held_comments.save(held_ids);
        let num_offered = self.uncertain_comments.offer(open_ids());
        if num_offered > 0 {
            self.report_offer(num_offered, now);
            self.comment_channels.dispatch.note_retry_offer();
        }
    }

    /// Hear what became of the comments on their way. `None` when nothing
    /// changed for what waits. Otherwise the number of comments that the session
    /// may have in part. One of which nothing was typed is due again.
    fn settle_prompts(&mut self) -> Option<usize> {
        let mut num_uncertain = None;
        for result in self.llm.take_send_results() {
            let mut num_in_part = self.uncertain_comments.settle(result);
            match self.comment_queue.settle(result) {
                None | Some(PromptOutcome::Sent { .. }) => continue,
                Some(PromptOutcome::Uncertain { item_ids }) => {
                    num_in_part += item_ids.len();
                    self.uncertain_comments.add(item_ids);
                }
                Some(_) => {}
            }
            *num_uncertain.get_or_insert(0) += num_in_part;
        }
        num_uncertain
    }

    /// Type `prompt` and submit it, and credit the next code changes to it. The
```

In `apps/difit-wrapper/src/tui/app/prompts.rs`, replace:

```rust

#[cfg(test)]
```

with:

```rust

/// What the reviewer is told in the status line and in the log view. Never what
/// a comment says.
impl App {
    fn report_uncertain(&mut self, num_comments: usize, now: Instant) {
        if num_comments == 0 {
            return;
        }
        let label = self.agent_kind.label();
        let notice = format!("{label} may have only part of {num_comments} review comment(s)");
        let line = format!("[dif] {notice}. dif does not send them again by itself.");
        self.warn(notice, &line, now);
    }

    fn report_offer(&mut self, num_comments: usize, now: Instant) {
        let label = self.agent_kind.label();
        let notice = format!(
            "{label} may have only part of {num_comments} review comment(s): \"Send all\" can retry"
        );
        let line = format!(
            "[dif] The new {label} session has nothing of {num_comments} open review comment(s) \
             that an earlier one may have in part. In Bulk mode, \"Send all\" in the browser \
             sends them again."
        );
        self.warn(notice, &line, now);
    }

    /// Take back what [`App::report_offer`] said, when it did, because no
    /// session runs any more. Returns whether it had.
    fn withdraw_retry(&mut self, now: Instant) -> bool {
        let had_offer = self.uncertain_comments.withdraw_retry();
        if had_offer {
            let line = "[dif] No session runs that could get the review comments an earlier one \
                        may have in part. \"Send all\" no longer covers them.";
            self.warn("\"Send all\" can no longer retry".into(), line, now);
        }
        had_offer
    }

    fn warn(&mut self, notice: String, line: &str, now: Instant) {
        self.log(Role::Warning, line);
        self.notice = Some((notice, now));
    }
}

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

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
use crate::inject::dispatcher::Dispatcher;
use crate::inject::prompt::Prompt;
use crate::inject::reply_watcher::ReplyWatcher;
```

with:

```rust
use crate::inject::prompt::Prompt;
use crate::inject::reply_watcher::ReplyWatcher;
use crate::inject::uncertain::UncertainComments;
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
    /// Comments an LLM session may have only in part, apart from the held ones.
    pub uncertain_comments: UncertainComments,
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
use crate::inject::reply_watcher::ReplyWatcher;
```

with:

```rust
use crate::inject::reply_watcher::ReplyWatcher;
use crate::inject::uncertain::UncertainComments;
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
        dispatcher: Dispatcher::restoring(panes.held.ids().to_vec(), panes.prompts.clone()),
```

with:

```rust
        comment_queue: PromptQueue::from_held(panes.held.ids().to_vec()),
        uncertain_comments: UncertainComments::default(),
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

- [ ] **Step 7: Settle after `Ctrl+N` and when dif quits**

What the session did not get at all is held for the next launch.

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
        if let Err(error) = self.restart_llm(&prompt) {
```

with:

```rust
        let restarted = self.restart_llm(&prompt);
        let is_running = restarted.is_ok();
        if let Err(error) = restarted {
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
            self.log(Role::Error, &failure);
        }
    }
```

with:

```rust
            self.log(Role::Error, &failure);
        }
        self.settle_replaced_session(is_running, Instant::now());
    }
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

- [ ] **Step 8: Run the tests**

Run:

```sh
cargo test --lib
```

Expected: PASS, 631 tests: 19 new ones, and the ten of the dispatcher are gone.

- [ ] **Step 9: Commit**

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

Expected: PASS, 629 tests: two new ones, and the four of dif's own watcher are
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
│   ├── mode.rs        DispatchControl: bulk vs eager, the send-all request, the held count (atomics and request slots)
│   └── uncertain.rs   comments a session may have in part, and whether "Send all" covers them (pure)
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
the start if it never does. That is one wait for all prompts, and its end does
not say that the agent reads them.

Review comments have a `PromptQueue` instead, because they can be held.
`App::inject_pending` gives it the open comments on every tick and types what it
selects. The controller reports later what became of each prompt:

| The session got | The comment |
| --- | --- |
| All of it | Is done, and never typed again |
| Nothing | Is due again, or held when nothing runs |
| A part, or `dif` cannot tell | Is reported in the statusline and the log, with the agent and the number of comments but not their text |

A comment of the last kind is in `UncertainComments`, apart from the held ones.
It is never typed again by itself, never in `held.json`, and unknown to the next
launch. When `Ctrl+N` has put another session in the place of the old one, `dif`
counts the ones that are still open, says that "Send all" can send them again,
and only then calls `DispatchControl::note_retry_offer`. A "Send all" remembers
under which offer and since which change of the mode it was asked for, so an
earlier one, eager mode or a switch of the mode never covers them. The one that
does puts them in one prompt with the held ones, as they read then. When a
replacement fails or the new session ends, the offer is taken back.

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
the ones held in bulk mode, and any that a session which ended did not get. One
that a session may have in part is not in it.
```

In `apps/difit-wrapper/docs/features.md`, replace:

```markdown
  tooltip shows the shortcut while it applies.
```

with:

```markdown
  tooltip shows the shortcut while it applies.

If the LLM session ends while a comment is being typed into it, `dif` keeps the
ones it did not get for the next launch. When it may have only part of some, the
statusline and the log say of how many, because `dif` cannot know what the LLM
read, and `dif` does not send them again by itself. If `Ctrl+N` ended that
session and a new one runs, they count as waiting while they are open, and the
log says so. A **Send all** pressed after that sends them once more, together
with the held ones and as they read then. One pressed before, or a switch to
Eager, does not.
```

In `apps/difit-wrapper/docs/features.md`, replace:

```markdown
`dif` for the same branch+scope resumes the same Claude session when possible.
```

with:

```markdown
`dif` for the same branch+scope resumes the same Claude session when possible.
A Claude session in which nothing was ever said has nothing to resume, so the
next launch starts a new one.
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
resume a saved id through `codex resume <id>` when it has a session file with the
whole id in its name, whatever is in it. But the current Codex CLI does not expose a flag for `dif`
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
comment counts as sent once the pane has written its whole prompt, which says
nothing of what the frontend does with it.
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
- `agent`: the configured command runs in the user's interactive shell. A saved
  Claude conversation goes on only when something was said in it, and a Codex one
  only when a session file has the whole id.
- `inject::dispatch`: open human threads, the launch baseline, and which
  messages are replies of the agent.
- `tui::app::session`: with a shell function in the place of the agent, the
  arguments of a first launch and of `Ctrl+N`, and which session ids are saved.
- `tui::app::prompts`: comments are held for one prompt, one marked "send now"
  goes alone, a "Send all" during the start waits for the session, and what
  happens to two comments when the session ends or `dif` quits while the first is
  being typed. The toolkit covers the queue itself.
- `tui::app::prompts::tests::retry` and `inject::uncertain`: after `Ctrl+N` the
  comments that the old session may have in part are counted once and sent again
  only by a "Send all" from after the warning: not by an earlier one, eager mode,
  a switch of the mode, the next tick or the next launch, and not after a
  replacement that failed.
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
- `tui::app::select::typing`: prompts wait until the session asks for marked
  pastes, once and for at most five seconds from its launch, and the submit key
  comes 400 ms after the text. The toolkit covers which key that is.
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
passes. The library has 629 tests. If `tests/web_shell.rs` fails on macOS with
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
  of 200 ms. Its words arrive as one paste, which an agent may show folded.
- A prompt that comes while another one waits for its submit key no longer lands
  inside it.
- A comment or a review asked for right after a start waits until the agent asks
  for marked pastes, five seconds after its launch at most. Then it is typed.
  That is one wait for all prompts, and it does not prove that the agent reads
  them.
- When the agent ends inside a prompt, comments it got nothing of stay held. How
  many it may have in part is said in the status line and the log, with the
  agent's name and never with a comment's text. Before, all counted as sent.
- After `Ctrl+N` started another session, comments that the old one may have in
  part and that are still open count as waiting. A "Send all" pressed after that,
  in Bulk mode, sends them once more with the held ones. One pressed before,
  Eager or a switch of the mode does not.
- A saved Claude Code session in which nothing was ever said starts fresh instead
  of failing to resume, and so does a saved Codex id without its session file.

The words of the prompts, the choice of comments, bulk and eager mode and the
panes are the same. After the agent has ended nothing starts another one, as
before.

New tests run shell commands in the place of an agent: its arguments, a session
that starts slowly, and one that ends, is replaced or is left in the middle of a
prompt, with every way in which a comment must not be sent twice.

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
