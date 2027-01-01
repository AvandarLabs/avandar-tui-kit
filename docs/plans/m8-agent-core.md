# `m8-agent-core` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** A new crate, `avandar-tui-agent`, that decides how a coding agent is
started, resumed and typed into, without starting, drawing or writing anything.

**Architecture:** An intent becomes writes, and a request becomes a launch spec:
both are plain values made by pure functions. What differs between agents sits
in one small adapter per agent. Reading the agents' session files is behind a
feature, so the core uses the standard library alone.

**Tech Stack:** Rust 1.88, edition 2024, the standard library. Behind features:
`serde_json` 1 and `uuid` 1. `serde_json` is also a dev-dependency.

**Repository:** `AvandarLabs/avandar-tui-kit`, from `main`.

**Specs:** [roadmap, M8](../specs/roadmap.md#m8-avandar-tui-agent) and the agent
spec: [dependencies and features](../specs/avandar-tui-agent.md#dependencies-and-features),
[modules](../specs/avandar-tui-agent.md#modules),
[input](../specs/avandar-tui-agent.md#input),
[sessions](../specs/avandar-tui-agent.md#sessions),
[launching](../specs/avandar-tui-agent.md#launching),
[the adapter](../specs/avandar-tui-agent.md#the-adapter),
[resuming](../specs/avandar-tui-agent.md#resuming),
[registry](../specs/avandar-tui-agent.md#registry),
[errors](../specs/avandar-tui-agent.md#errors),
[what is never printed](../specs/avandar-tui-agent.md#what-is-never-printed),
[test plan](../specs/avandar-tui-agent.md#test-plan),
[pending proofs](../specs/avandar-tui-agent.md#pending-proofs).

---

## Before you start

This slice needs `m7-pty-render`, which only orders the two: no line here uses
the pty crate. Both commands show that it has landed:

```sh
ls docs/plans/m7-pty-render.md                          # No such file or directory
grep -c 'PaneView' crates/avandar-tui-pty/src/lib.rs    # 1 or more
```

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| Every crate has `[package.metadata.docs.rs]` with `all-features` and `--cfg docsrs`, and its `lib.rs` has `#![cfg_attr(docsrs, feature(doc_cfg))]` | `grep -A2 docs.rs crates/ratatui-mouse/Cargo.toml; grep docsrs crates/ratatui-mouse/src/lib.rs` | Copy what `ratatui-mouse` has now into the manifest and `lib.rs` of Task 2 |
| `./scripts/ci/check-features.sh` also checks a crate with `publish = false` | `./scripts/ci/check-features.sh` prints `avandar-tui-agent` after Task 2 | Run `cargo check -p avandar-tui-agent --all-targets` with `--no-default-features`, then with each feature, in Finish as well |
| The root `Cargo.toml` groups examples and tests above `serde` and has no `uuid` row | `grep -n '^# Example and test only\|^uuid' Cargo.toml` prints one line | Keep the `uuid` row that is there. Leave a comment that already allows a library to use `serde_json` as it is. |
| `docs/architecture.md` lists the crates and the docs pages in one tree, has a table under "Dependencies", and has the heading "Public READMEs and crate docs" | `grep -n 'the umbrella crate: re-exports\|── architecture.md\|^Adding to this table\|^## Public READMEs' docs/architecture.md` prints four lines | Put the rows and the section of Finish in the same places by hand |

## Interfaces

### Consumes

The standard library. Behind features, `serde_json::Value` and
`uuid::Uuid::new_v4`.

### Produces

Every type is at the crate root, and the modules are private. Doc comments and
`#[must_use]` are left out here. Some functions are also `const` in the code,
because the workspace's lints ask for it, and an adapter returns `&'static str`
where the trait says `&str`. Nothing changes for a caller.

`input`:

```rust
pub const DEFAULT_SUBMIT_SETTLE: Duration = Duration::from_millis(400);

#[derive(Clone, PartialEq, Eq)]
pub struct InputWrite {
    pub settle: Duration,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasteMode {
    Bracketed,
    Typed,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputSequence { /* private */ }

impl InputSequence {
    pub fn from_text(text: &str, paste_mode: PasteMode) -> Self;
    pub fn from_keys(key_bytes: impl Into<Vec<u8>>) -> Self;
    pub fn then_key(self, key_bytes: impl Into<Vec<u8>>, settle: Duration) -> Self;
    pub fn then(self, following: Self, settle: Duration) -> Self;
    pub fn writes(&self) -> &[InputWrite];
    pub fn into_writes(self) -> Vec<InputWrite>;
    pub fn is_empty(&self) -> bool;
}
```

`resume`, ids and plans:

```rust
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct SessionId { /* private */ }

impl SessionId {
    pub fn new(id: impl Into<String>) -> Result<Self, AgentError>;
    #[cfg(feature = "uuid")]
    pub fn new_random() -> Self;
    pub fn as_str(&self) -> &str;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionPlan {
    Fresh {
        session_id: Option<SessionId>,
    },
    Resume {
        session_id: SessionId,
    },
}
```

`launch` and `quote`:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum LaunchMethod {
    #[default]
    Shell,
    UserShell {
        is_login: bool,
        is_interactive: bool,
    },
    Direct,
}

#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct LaunchRequest {
    pub command: String,
    pub method: LaunchMethod,
    pub working_directory: PathBuf,
    pub session: SessionPlan,
    pub first_prompt: Option<String>,
    pub system_prompt: Option<String>,
    pub extra_arguments: Vec<String>,
    pub environment: Vec<(String, String)>,
}

impl LaunchRequest {
    pub fn new(working_directory: impl Into<PathBuf>, session: SessionPlan) -> Self;
}

#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum LaunchCommand {
    Shell {
        shell: PathBuf,
        shell_arguments: Vec<String>,
        line: String,
    },
    Direct {
        program: PathBuf,
        arguments: Vec<String>,
    },
}

#[derive(Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct LaunchEnvironment {
    pub allowed_names: Vec<String>,
    pub allowed_prefixes: Vec<String>,
    pub values: Vec<(String, String)>,
}

#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct LaunchSpec {
    pub command: LaunchCommand,
    pub working_directory: PathBuf,
    pub environment: LaunchEnvironment,
    pub session_id: Option<SessionId>,
    pub has_first_prompt: bool,
}

impl LaunchSpec {
    pub fn new(command: LaunchCommand, working_directory: impl Into<PathBuf>) -> Self;
    pub fn command_length(&self) -> usize;
}

pub const MAX_COMMAND_LENGTH: usize;

pub fn build_launch_spec(
    adapter: &dyn AgentAdapter,
    request: &LaunchRequest,
) -> Result<LaunchSpec, AgentError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandSyntax {
    Posix,
    Windows,
}

impl CommandSyntax {
    pub const fn current() -> Self;
}

#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum CommandShape {
    Plain {
        program: String,
        arguments: Vec<String>,
    },
    Wrapped {
        program: String,
        arguments: Vec<String>,
    },
    NeedsShell,
}

pub fn inspect_command(
    command: &str,
    adapter: &dyn AgentAdapter,
    syntax: CommandSyntax,
) -> CommandShape;

pub fn quote_for_sh(text: &str) -> String;

pub fn quote_for_user_shell(text: &str) -> String;

pub fn quote_for_windows(argument: &str) -> String;

pub fn quote_for_cmd_shim(argument: &str) -> Result<String, AgentError>;
```

`adapter` and `adapters`:

```rust
#[derive(Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum AgentIntent<'a> {
    TypeText(&'a str),
    Submit,
    SendPrompt(&'a str),
    RunCommand {
        name: &'a str,
        text: &'a str,
    },
    StartNewSession,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum CompletionSignal {
    Hook,
    ProcessExit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct AgentEnvironment {
    pub names: &'static [&'static str],
    pub prefixes: &'static [&'static str],
}

impl AgentEnvironment {
    pub const fn new(
        names: &'static [&'static str],
        prefixes: &'static [&'static str],
    ) -> Self;
}

pub trait AgentAdapter: Send + Sync {
    fn key(&self) -> &str;
    fn label(&self) -> &str;
    fn default_command(&self) -> &str;
    fn program_name(&self) -> &str;
    fn owned_flags(&self) -> &[&str];
    fn environment(&self) -> AgentEnvironment {
        AgentEnvironment::default()
    }

    fn accepts_session_id(&self) -> bool;
    fn launch_arguments(&self, request: &LaunchRequest) -> Result<Vec<String>, AgentError>;
    fn input_for(
        &self,
        intent: AgentIntent<'_>,
        paste_mode: PasteMode,
    ) -> Result<InputSequence, AgentError>;
    fn completion_signal(&self) -> CompletionSignal;
    fn is_resume_refusal(&self, final_output: &str) -> bool {
        let _ = final_output;
        false
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaudeCodeAdapter { /* private */ }

impl ClaudeCodeAdapter {
    pub const fn new() -> Self;
    pub const fn with_submit_settle(self, submit_settle: Duration) -> Self;
}
impl Default for ClaudeCodeAdapter { /* new() */ }
impl AgentAdapter for ClaudeCodeAdapter { /* ... */ }

// The same constructors, `Default` and trait for each of these:
pub struct CodexAdapter { /* private */ }
pub struct OpenCodeAdapter { /* private */ }
pub struct PiAdapter { /* private */ }

impl PiAdapter {
    pub const fn with_windows_keys(self) -> Self;
}

pub fn reference_adapters() -> Vec<Arc<dyn AgentAdapter>>;
```

`resume`, evidence and refusals:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ResumeEvidence {
    Resumable,
    Missing,
    HeldElsewhere,
}

pub fn plan_session(
    candidate: Option<SessionId>,
    evidence: ResumeEvidence,
    fresh_id: Option<SessionId>,
) -> SessionPlan;

#[cfg(feature = "resume-evidence")]
pub type RunAgentCommand<'a> = dyn Fn(&[&str]) -> Option<String> + 'a;

#[cfg(feature = "resume-evidence")]
#[derive(Clone, Copy)]
#[non_exhaustive]
pub struct EvidenceSources<'a> {
    pub working_directory: &'a Path,
    pub home: Option<&'a Path>,
    pub read_variable: &'a dyn Fn(&str) -> Option<String>,
    pub is_process_alive: Option<&'a dyn Fn(u32) -> bool>,
    pub run_agent_command: Option<&'a RunAgentCommand<'a>>,
}

#[cfg(feature = "resume-evidence")]
impl<'a> EvidenceSources<'a> {
    pub fn new(
        working_directory: &'a Path,
        home: Option<&'a Path>,
        read_variable: &'a dyn Fn(&str) -> Option<String>,
    ) -> Self;
}

#[cfg(feature = "resume-evidence")]
pub fn find_resume_evidence(
    agent_key: &str,
    session_id: &SessionId,
    sources: &EvidenceSources<'_>,
) -> ResumeEvidence;

#[derive(Clone, Copy)]
#[non_exhaustive]
pub struct ResumeFacts<'a> {
    pub status: AgentStatus,
    pub ran_for: Duration,
    pub has_submitted: bool,
    pub final_output: &'a str,
}

impl<'a> ResumeFacts<'a> {
    pub const fn new(
        status: AgentStatus,
        ran_for: Duration,
        has_submitted: bool,
        final_output: &'a str,
    ) -> Self;
}

pub const DEFAULT_START_GRACE: Duration = Duration::from_secs(5);

pub fn is_resume_refused(
    adapter: &dyn AgentAdapter,
    facts: &ResumeFacts<'_>,
    grace: Duration,
) -> bool;
```

`registry`:

```rust
pub struct AgentEntry<T> { /* private */ }

impl<T> AgentEntry<T> {
    pub fn adapter(&self) -> &Arc<dyn AgentAdapter>;
    pub const fn payload(&self) -> &T;
}

pub struct AgentRegistry<T = ()> { /* private */ }

impl<T> AgentRegistry<T> {
    pub const fn new() -> Self;
    pub fn register(
        &mut self,
        adapter: Arc<dyn AgentAdapter>,
        payload: T,
    ) -> Result<(), AgentError>;
    pub fn get(&self, key: &str) -> Option<&AgentEntry<T>>;
    pub fn iter(&self) -> impl Iterator<Item = &AgentEntry<T>>;
    pub fn len(&self) -> usize;
    pub fn is_empty(&self) -> bool;
}

impl<T> Default for AgentRegistry<T> { /* ... */ }
```

`status`. The rest of that section of the spec belongs to `m8-agent-control`:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AgentExit {
    pub is_success: bool,
    pub code: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum AgentStatus {
    NotStarted,
    Running,
    Exited(AgentExit),
    Unknown,
    Lost,
}
```

`error`:

```rust
#[non_exhaustive]
pub enum AgentError {
    EmptyText,
    InvalidSessionId,
    NotPlainCommand,
    CommandTooLong {
        length: usize,
        maximum: usize,
    },
    DuplicateAgent {
        key: String,
    },
    NotRunning,
    NotReady,
    AlreadyRunning,
    CleanupPending,
    Transport {
        action: TransportAction,
        source: Box<dyn std::error::Error + Send + Sync>,
    },
    Unsupported {
        what: &'static str,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TransportAction {
    Spawn,
    Send,
    Resize,
    Shutdown,
}
```

`AgentError` implements `Debug`, `Display` and `std::error::Error` by hand.

## Files

Paths are relative to `crates/avandar-tui-agent/` unless they start with
`docs/` or are at the root.

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| root `Cargo.toml`, `Cargo.lock` | Change | The `uuid` row, and what the crate adds to the lock |
| `Cargo.toml` | Create | The manifest, with `publish = false` |
| `src/lib.rs` | Create | The crate's documentation and its re-exports |
| `src/error.rs` | Create | `AgentError`, `TransportAction` |
| `src/status.rs` | Create | `AgentStatus`, `AgentExit` |
| `src/input.rs` | Create | `InputWrite`, `InputSequence`, `PasteMode`, and the cleaning of text |
| `src/quote/{mod,posix,windows}.rs` | Create | The four quoting functions |
| `src/resume/session.rs`, `plan.rs`, `refusal.rs`, `mod.rs` | Create | `SessionId`, the plan, the proof of a refusal |
| `src/launch/request.rs`, `spec.rs`, `redact.rs`, `mod.rs` | Create | The request, the spec, and their `Debug` |
| `src/launch/words.rs`, `shape.rs` | Create | Splitting a command into words, and what it turns out to be |
| `src/launch/build.rs`, `build_tests.rs` | Create | `build_launch_spec` and its tests |
| `src/adapter.rs` | Create | The trait, the intents, the environment |
| `src/adapters/{mod,composer,claude_code,codex,opencode,pi}.rs` | Create | The four adapters, and the writes they share |
| `src/adapters/{tests,test_support}.rs` | Create | What holds for all four, and what their tests share |
| `src/resume/evidence/{mod,claude_code,codex,opencode,pi}.rs` | Create | One reader per agent, behind `resume-evidence` |
| `src/resume/evidence/test_support.rs` | Create | A home directory with made-up session files |
| `src/registry.rs` | Create | `AgentRegistry`, `AgentEntry` |
| `tests/core_dependencies.rs` | Create | The core brings in nothing |
| `tests/cmd_shim.rs` | Create | Quoted arguments through a real `.cmd` file, on Windows |
| `tests/public_api.rs` | Create | The crate from outside, with an adapter it has never heard of |
| `README.md` | Create | The crate's page |
| `docs/agent.md` | Create | How the parts work and why, and which agent versions were checked |
| `docs/architecture.md` | Change | The crate's rows and its section |

## Rules for this slice

- **Never start an agent with a session or a prompt.** `--help` and `--version`
  are all this slice runs, and only in Task 1. No test runs an agent.
- No fixture holds text from a real conversation. Every session file in a test
  is made up in the test.
- The crate is not in the umbrella and not in the crate table of the root
  `README.md`: that is for `m8-agent-control`.
- [`../rules/rust.md`](../rules/rust.md) applies. No path, prompt, id or value is
  in any message or `Debug` output: each type that holds one has a test for it.
- Until Task 7, a build warns that `is_blank_text` is never used, from Task 5 on
  also `is_uuid`, and after Task 9 `sets_variable`. Later tasks use them.

## Tasks

### Task 1: Read every flag and key from the agents themselves

The proof this slice owes. It has passed when every cell of the three tables in
[Reference adapters](../specs/avandar-tui-agent.md#reference-adapters) was read
from that agent's current version. No login, no session and no prompt is needed.
The versions below are the ones the code in this plan was written from.

**Files:**

- Create: `docs/agent.md`

- [ ] **Step 1: Print the version and the help of each agent**

Run all of Task 1 in one `bash` shell. An agent that is installed answers
itself. One that is not goes into the temporary directory, which is also its
home, so nothing on the machine changes.

Run:

```sh
CHECK="$(mktemp -d)"
mkdir "$CHECK/home" "$CHECK/npm"
read_help() { # <name> <npm package> [subcommand]
  name="$1"; package="$2"; shift 2
  program="$([ -z "$FRESH" ] && command -v "$name")" || {
    npm install --silent --no-audit --no-fund --prefix "$CHECK/npm" "$package"
    program="$CHECK/npm/node_modules/.bin/$name"
  }
  readlink -f "$program" > "$CHECK/$name.path"
  run() { env HOME="$CHECK/home" XDG_CONFIG_HOME="$CHECK/home" XDG_DATA_HOME="$CHECK/home" "$program" "$@"; }
  run --version 2>/dev/null | head -1 > "$CHECK/$name.version"
  run --help > "$CHECK/$name.help" 2>&1
  [ "$#" -eq 0 ] || run "$@" --help >> "$CHECK/$name.help" 2>&1
  printf '%s: %s (newest: %s)\n' "$name" "$(cat "$CHECK/$name.version")" "$(npm view "$package" version)"
}
read_help claude @anthropic-ai/claude-code
read_help codex @openai/codex resume
read_help opencode opencode-ai session list
read_help pi @earendil-works/pi-coding-agent
```

Expected: four lines, each with a version and the newest one. If an installed
agent is older than the newest, read it again from the temporary directory, for
example with `FRESH=1 read_help codex @openai/codex resume`. The plan's code was
written from Claude Code 2.1.358, Codex 0.180.0, OpenCode 1.19.6 and pi 1.12.0.

- [ ] **Step 2: Compare the flags**

Run:

```sh
expect() { # <name> <text...>
  name="$1"; shift
  for text in "$@"; do
    grep -q -F -e "$text" "$CHECK/$name.help" && echo "found    $name  $text" || echo "MISSING  $name  $text"
  done
}
expect claude '--append-system-prompt <prompt>' '--session-id <uuid>' '--resume [value]' '[prompt]'
expect codex '-c, --config <key=value>' 'codex resume [OPTIONS] [SESSION_ID] [PROMPT]' '[PROMPT]'
expect opencode '--session' '--prompt' '--mini' '--format' '--pure'
expect pi '--append-system-prompt <text>' '--session-id <id>' '--  ' '[@files...]'
grep -h -i -E -e '--[a-z-]*(permission|approv|sandbox|bypass|auto|trust)' "$CHECK"/*.help
```

Expected: 16 lines that start with `found` and none with `MISSING`. The last
command lists the flags about permissions. Every one of them that lets an agent
do more without asking is in `PERMISSION_FLAGS` in Task 8, which today has
`--dangerously-skip-permissions`, `--allow-dangerously-skip-permissions`,
`--permission-mode`, `--permission-prompts`,
`--dangerously-bypass-approvals-and-sandbox`, `--dangerously-bypass-hook-trust`,
`--approve-for-me`, `--ask-for-approval`, `-a`, `--sandbox`, `-s`, `--approve`,
`--no-approve` and `--auto`.

- [ ] **Step 3: Compare the keys, the commands and the variables**

Each source is read at the tag of the version from Step 1.

Run:

```sh
CODEX="https://raw.githubusercontent.com/openai/codex/rust-v$(sed 's/.* //' "$CHECK/codex.version")/codex-rs"
OPENCODE="https://raw.githubusercontent.com/anomalyco/opencode/v$(cat "$CHECK/opencode.version")/packages/tui/src/config"
curl -fsSL https://code.claude.com/docs/en/interactive-mode.md | grep -E 'Ctrl\+J|^Type a message and press' | cut -c1-160
curl -fsSL https://code.claude.com/docs/en/commands.md | grep -E '^\| `/clear' | grep -o -F '/new'
curl -fsSL "$CODEX/tui/src/keymap.rs" | grep -A 14 -E '^ +submit: default_bindings' | grep -E "submit:|queue:|newline:|'j'"
curl -fsSL "$CODEX/tui/src/slash_command.rs" | grep -E '^ +New,'
curl -fsSL "$CODEX/config/src/config_toml.rs" | grep 'developer_instructions'
curl -fsSL "$OPENCODE/keybind.ts" | grep -E 'input_(submit|newline): keybind'
curl -fsSL https://opencode.ai/docs/tui.md | grep -o -F '/new' | head -1
PI="$(dirname "$(cat "$CHECK/pi.path")")"
while [ ! -d "$PI/docs" ]; do PI="$(dirname "$PI")"; done
grep -E 'tui.input.(newLine|submit)|message.followUp' "$PI/docs/keybindings.md"
grep -E '^\| `/new' "$PI/docs/slash-commands.md"
grep -h -o -E 'PI_CODING_AGENT(_SESSION)?_DIR' "$PI/docs/environment-variables.md" | sort -u
```

Expected, in this order:

| Agent | Lines | They say |
| --- | --- | --- |
| Claude Code | 3 | `Ctrl+J` works in any terminal, Enter queues a message while it works, and `/new` is another name of `/clear` |
| Codex | 6 | `submit` is Enter, `queue` is Tab, `insert_newline` has Ctrl+J, there is a `New` command and a `developer_instructions` setting |
| OpenCode | 3 | `input_submit` is `return`, `input_newline` has `ctrl+j`, and there is a `/new` |
| pi | 6 | A new line is `ctrl+j`, submit is `enter`, the follow-up key is `alt+enter` and `ctrl+q` on Windows and WSL, there is a `/new`, and both variables exist |

- [ ] **Step 4: Compare the wording of a refused resume**

Run:

```sh
grep -a -o -F -e 'No conversation found with session ID' -e 'session to branch off a copy' "$(cat "$CHECK/claude.path")" | sort -u
curl -fsSL "$CODEX/tui/src/lib.rs" | grep -o -F 'No saved session found with ID'
rm -rf "$CHECK"
```

Expected: three lines, one for each text. OpenCode and pi have none: pi creates
a session that is missing, and no wording is known for OpenCode.

**If a cell differs,** the agent's current version is right. Change the
adapter, its test and the version at the top of its file in Task 7 or 8, and the
version in the table of Step 5. A change of a flag's name, a key or a wording
stays inside that one adapter. If an agent can no longer do what its row says at
all, make that case `Unsupported`, or stop and report it if a prompt cannot be
sent any more: that adapter is then held, and the others go on.

- [ ] **Step 5: Record what was checked**

Put the versions from Step 1 in the table.

Create `docs/agent.md`:

```markdown
# Coding agents

## Adapters

`avandar-tui-agent` has an adapter for each of these agents: its names, flags and
keys, and the wording of a refusal.

### Checked versions

| Agent | Version | Flags from | Keys from |
| --- | --- | --- | --- |
| Claude Code | 2.1.358 | `claude --help` | The "Interactive mode" page of its documentation |
| Codex | 0.180.0 | `codex --help`, `codex resume --help` | `codex-rs/tui/src/keymap.rs` at the tag `rust-v0.180.0` of `openai/codex` |
| OpenCode | 1.19.6 | `opencode --help`, `opencode session list --help` | `packages/tui/src/config/keybind.ts` at the tag `v1.19.6` of `anomalyco/opencode` |
| pi | 1.12.0 | `pi --help` | `docs/keybindings.md` in its package |

### Checking an agent again

Flags and keys change with an agent's releases. A check needs no login, no
session and no prompt:

1. Print the version and the help of the installed command, and of the
   subcommands the adapter uses. An agent that is not installed goes into a new
   temporary directory with `npm install --prefix`, and runs from there with
   `HOME` set to that directory.
2. Read the default keys for the version printed: from the agent's own page or
   file in the table above, at the tag of that version.
3. Compare every flag in the adapter's `launch_arguments` and `owned_flags`,
   every key in its `composer_keys`, and every name in its `environment`. Look
   for new flags about permissions, and add them to the list in
   `adapters/tests.rs`.
4. Change the adapter and its tests, the version at the top of its file, and the
   table above.
```

- [ ] **Step 6: Commit**

```sh
git add docs/agent.md
git commit -m "docs(agent): record which agent versions the adapters are read from"
```

### Task 2: The crate, its error and its status

**Files:**

- Create: `crates/avandar-tui-agent/Cargo.toml`, `src/lib.rs`, `src/error.rs`,
  `src/status.rs`, `tests/core_dependencies.rs`
- Change: `Cargo.toml`, `Cargo.lock`

- [ ] **Step 1: Write the manifest and the failing tests**

The core has to stay free of dependencies, and a test on the manifest keeps it
so.

In `Cargo.toml`, before:

```toml
[workspace.lints.rust]
```

add:

```toml
# A random session id for an agent that takes one, behind a feature.
uuid = { version = "1", features = ["v4"] }

```

In `Cargo.toml`, replace:

```toml
# Example and test only: structured logs, settings and recorded answers; never
# normal library dependencies.
```

with:

```toml
# Examples and tests use structured logs, settings and recorded answers.
# A library takes serde_json only
# behind a feature: the agent crate reads session files with it.
```

Create `crates/avandar-tui-agent/Cargo.toml`:

```toml
[package]
name = "avandar-tui-agent"
description = "Start, resume, type into and stop terminal coding agents behind one set of calls."
readme = "README.md"
keywords = ["tui", "terminal", "agent", "ratatui", "pty"]
categories = ["command-line-interface"]
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true
repository.workspace = true
homepage.workspace = true
authors.workspace = true
# Not publishable until its transport, controller and queue exist.
publish = false

[package.metadata.docs.rs]
all-features = true
rustdoc-args = ["--cfg", "docsrs"]

# The core uses the standard library only. tests/core_dependencies.rs keeps it
# that way: every normal dependency is optional and no feature is on by default.
[features]
default = []
resume-evidence = ["dep:serde_json"]
uuid = ["dep:uuid"]

[dependencies]
serde_json = { workspace = true, optional = true }
uuid = { workspace = true, optional = true }

[dev-dependencies]
serde_json.workspace = true

[lints]
workspace = true
```

Create `crates/avandar-tui-agent/src/lib.rs`:

```rust
//! Start, resume, type into and stop terminal coding agents behind one set of
//! calls.

#![cfg_attr(docsrs, feature(doc_cfg))]

mod error;
```

Create `crates/avandar-tui-agent/src/error.rs`:

```rust
//! Why something could not be done.

#[cfg(test)]
mod tests {
    use super::*;

    const MARKER: &str = "MARKER-7f3a";

    #[test]
    fn a_transport_error_names_its_action_and_leaves_the_cause_to_source() {
        let error = AgentError::Transport {
            action: TransportAction::Spawn,
            source: MARKER.into(),
        };

        for shown in [
            format!("{error}"),
            format!("{error:?}"),
            format!("{error:#?}"),
        ] {
            assert!(!shown.contains(MARKER), "{shown}");
        }
        assert_eq!(error.to_string(), "could not start the agent");
        assert_eq!(
            error.source().map(ToString::to_string).as_deref(),
            Some(MARKER)
        );
    }

    #[test]
    fn every_action_has_its_own_sentence() {
        let sentences = [
            TransportAction::Spawn,
            TransportAction::Send,
            TransportAction::Resize,
            TransportAction::Shutdown,
        ]
        .map(TransportAction::to_failure);

        for (index, sentence) in sentences.iter().enumerate() {
            assert!(!sentences[..index].contains(sentence), "{sentence}");
        }
    }

    #[test]
    fn counts_and_keys_are_shown() {
        let too_long = AgentError::CommandTooLong {
            length: 12,
            maximum: 10,
        };
        let duplicate = AgentError::DuplicateAgent {
            key: "codex".to_owned(),
        };

        assert_eq!(
            too_long.to_string(),
            "the agent's command line has 12 bytes, and the limit is 10"
        );
        assert_eq!(
            format!("{too_long:?}"),
            "CommandTooLong { length: 12, maximum: 10 }"
        );
        assert_eq!(
            duplicate.to_string(),
            "an agent with the key \"codex\" already exists"
        );
        assert!(duplicate.source().is_none());
    }
}
```

Create `crates/avandar-tui-agent/tests/core_dependencies.rs`:

```rust
//! Keeps the crate usable with the standard library alone: every normal or
//! build dependency is behind a feature, and no feature is on by default.

use std::{env, process::Command};

use serde_json::Value;

const PACKAGE: &str = env!("CARGO_PKG_NAME");

fn read_package() -> Value {
    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = Command::new(cargo)
        .args(["metadata", "--no-deps", "--offline", "--format-version=1"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo runs");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let metadata: Value = serde_json::from_slice(&output.stdout).expect("cargo writes JSON");
    metadata["packages"]
        .as_array()
        .expect("a list of packages")
        .iter()
        .find(|package| package["name"] == PACKAGE)
        .expect("this crate is in the workspace")
        .clone()
}

#[test]
fn every_dependency_is_behind_a_feature() {
    let package = read_package();
    let dependencies = package["dependencies"].as_array().expect("a list");

    let always_on: Vec<&Value> = dependencies
        .iter()
        .filter(|dependency| dependency["kind"] != "dev" && dependency["optional"] != true)
        .map(|dependency| &dependency["name"])
        .collect();

    assert!(!dependencies.is_empty(), "the metadata was not read");
    assert!(always_on.is_empty(), "{always_on:?}");
}

#[test]
fn no_feature_is_on_by_default() {
    let package = read_package();

    let default_features = package["features"]["default"].as_array().expect("a list");

    assert!(default_features.is_empty(), "{default_features:?}");
}
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p avandar-tui-agent --all-features`

Expected: FAIL. The crate does not compile: `use of undeclared type
AgentError` and `TransportAction`.

- [ ] **Step 3: Write the error and the status**

The `Debug` of the error is written by hand, so a transport's own message stays
in `source()`.

In `crates/avandar-tui-agent/src/error.rs`, replace:

```rust
//! Why something could not be done.
```

with:

```rust
//! Why something could not be done.

use std::{error::Error, fmt};

/// Why something could not be done. `Debug` names the variant and its counts,
/// and leaves a transport's own error to `source()`.
#[non_exhaustive]
pub enum AgentError {
    /// The intent needs text and got none.
    EmptyText,
    /// Not usable as a session id. The id is not in the message.
    InvalidSessionId,
    /// The command needs a shell, and this launch has none.
    NotPlainCommand,
    /// The command line is over the limit.
    CommandTooLong {
        /// Its length.
        length: usize,
        /// [`MAX_COMMAND_LENGTH`](crate::MAX_COMMAND_LENGTH).
        maximum: usize,
    },
    /// Another agent has this key.
    DuplicateAgent {
        /// The key.
        key: String,
    },
    /// Nothing is running to take input.
    NotRunning,
    /// The agent may still ask for bracketed paste. Try again later.
    NotReady,
    /// An agent is running, or may be.
    AlreadyRunning,
    /// An earlier shutdown failed. Shut down again first.
    CleanupPending,
    /// The transport failed while doing `action`.
    Transport {
        /// What it was doing.
        action: TransportAction,
        /// Its own error.
        source: Box<dyn Error + Send + Sync>,
    },
    /// This agent or platform cannot do it.
    Unsupported {
        /// What, in a few words.
        what: &'static str,
    },
}

/// What a transport was doing when it failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TransportAction {
    /// Starting the agent.
    Spawn,
    /// Writing input to it.
    Send,
    /// Changing its size.
    Resize,
    /// Stopping it.
    Shutdown,
}

impl TransportAction {
    const fn to_failure(self) -> &'static str {
        match self {
            Self::Spawn => "could not start the agent",
            Self::Send => "could not write to the agent",
            Self::Resize => "could not resize the agent's terminal",
            Self::Shutdown => "could not stop the agent",
        }
    }
}

impl fmt::Debug for AgentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyText => formatter.write_str("EmptyText"),
            Self::InvalidSessionId => formatter.write_str("InvalidSessionId"),
            Self::NotPlainCommand => formatter.write_str("NotPlainCommand"),
            Self::CommandTooLong { length, maximum } => formatter
                .debug_struct("CommandTooLong")
                .field("length", length)
                .field("maximum", maximum)
                .finish(),
            Self::DuplicateAgent { key } => formatter
                .debug_struct("DuplicateAgent")
                .field("key", key)
                .finish(),
            Self::NotRunning => formatter.write_str("NotRunning"),
            Self::NotReady => formatter.write_str("NotReady"),
            Self::AlreadyRunning => formatter.write_str("AlreadyRunning"),
            Self::CleanupPending => formatter.write_str("CleanupPending"),
            Self::Transport { action, .. } => formatter
                .debug_struct("Transport")
                .field("action", action)
                .field("has_source", &true)
                .finish(),
            Self::Unsupported { what } => formatter
                .debug_struct("Unsupported")
                .field("what", what)
                .finish(),
        }
    }
}

impl fmt::Display for AgentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyText => formatter.write_str("there is no text to send"),
            Self::InvalidSessionId => formatter.write_str("the session id cannot be used"),
            Self::NotPlainCommand => {
                formatter.write_str("the agent's command needs a shell, and this launch has none")
            }
            Self::CommandTooLong { length, maximum } => write!(
                formatter,
                "the agent's command line has {length} bytes, and the limit is {maximum}"
            ),
            Self::DuplicateAgent { key } => {
                write!(formatter, "an agent with the key \"{key}\" already exists")
            }
            Self::NotRunning => formatter.write_str("no agent is running"),
            Self::NotReady => formatter.write_str("the agent is not ready for text yet"),
            Self::AlreadyRunning => formatter.write_str("an agent is already running"),
            Self::CleanupPending => {
                formatter.write_str("an earlier agent has not been fully stopped yet")
            }
            Self::Transport { action, .. } => formatter.write_str(action.to_failure()),
            Self::Unsupported { what } => write!(formatter, "this is not supported: {what}"),
        }
    }
}

impl Error for AgentError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Transport { source, .. } => Some(source.as_ref()),
            _ => None,
        }
    }
}
```

Create `crates/avandar-tui-agent/src/status.rs`:

```rust
//! What is known about the agent's process.

/// How a process ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AgentExit {
    /// Whether it ended without an error.
    pub is_success: bool,
    /// Its exit code. `None` when a signal ended it.
    pub code: Option<u32>,
}

/// Whether the agent's process runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum AgentStatus {
    /// Nothing was started, or it was shut down.
    NotStarted,
    /// It runs.
    Running,
    /// It ended like this.
    Exited(AgentExit),
    /// The system could not say. It may still be running.
    Unknown,
    /// It ended, and something else collected it, so how it ended is not
    /// known. It is never signalled again.
    Lost,
}
```

In `crates/avandar-tui-agent/src/lib.rs`, replace:

```rust
mod error;
```

with:

```rust
mod error;
mod status;

pub use error::{AgentError, TransportAction};
pub use status::{AgentExit, AgentStatus};
```

- [ ] **Step 4: Run the tests**

Run: `cargo test -p avandar-tui-agent --all-features`

Expected: PASS, 3 tests in the crate and 2 in `core_dependencies`. Cargo also
updated `Cargo.lock`: read its diff, which adds this crate, `uuid` and what
`uuid` needs, and changes no other version.

- [ ] **Step 5: Commit**

```sh
git add Cargo.toml Cargo.lock crates/avandar-tui-agent
git commit -m "feat(agent): add the agent crate with its error and status"
```

### Task 3: Text and keys as writes

**Files:**

- Create: `crates/avandar-tui-agent/src/input.rs`
- Change: `crates/avandar-tui-agent/src/lib.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/avandar-tui-agent/src/input.rs`:

```rust
//! What is written to an agent's terminal: text as a paste, and the key that
//! acts on it as its own, later write.
//!
//! An agent handles a paste and a key press on different paths. When both
//! arrive in one write, the key can be handled before the text is in the
//! composer, and then nothing is submitted. So text and key are two writes with
//! a wait between them.

#[cfg(test)]
mod tests {
    use super::*;

    const SETTLE: Duration = Duration::from_millis(400);

    fn only_bytes(sequence: &InputSequence) -> &[u8] {
        let [write] = sequence.writes() else {
            panic!("expected one write, got {}", sequence.writes().len());
        };
        assert_eq!(write.settle, Duration::ZERO);
        &write.bytes
    }

    #[test]
    fn bracketed_text_is_one_marked_paste_with_cr_line_breaks() {
        let sequence =
            InputSequence::from_text("one\ntwo\r\nthree\rfour\tfive", PasteMode::Bracketed);

        assert_eq!(
            only_bytes(&sequence),
            b"\x1b[200~one\rtwo\rthree\rfour\tfive\x1b[201~"
        );
    }

    #[test]
    fn typed_text_has_no_marker_and_lf_line_breaks() {
        let sequence = InputSequence::from_text("one\r\ntwo\rthree", PasteMode::Typed);

        assert_eq!(only_bytes(&sequence), b"one\ntwo\nthree");
    }

    #[test]
    fn text_cannot_end_its_paste_or_hold_an_escape() {
        let hostile = "before\x1b[201~\r\x1b\x03\u{9b}31mafter\u{7f}";

        let pasted = InputSequence::from_text(hostile, PasteMode::Bracketed);
        let typed = InputSequence::from_text(hostile, PasteMode::Typed);

        assert_eq!(
            only_bytes(&pasted),
            b"\x1b[200~before[201~\r31mafter\x1b[201~"
        );
        assert_eq!(only_bytes(&typed), b"before[201~\n31mafter");
    }

    #[test]
    fn wide_text_arrives_whole() {
        let sequence = InputSequence::from_text("漢字 👩‍👩‍👧 é", PasteMode::Typed);

        assert_eq!(only_bytes(&sequence), "漢字 👩‍👩‍👧 é".as_bytes());
    }

    #[test]
    fn nothing_left_after_cleaning_is_an_empty_sequence() {
        for paste_mode in [PasteMode::Bracketed, PasteMode::Typed] {
            assert!(InputSequence::from_text("\x1b\x07", paste_mode).is_empty());
            assert!(InputSequence::from_text("", paste_mode).is_empty());
        }
    }

    #[test]
    fn blank_text_is_recognized_after_cleaning() {
        for blank in ["", " \n\t", "\x1b", " \x1b\r\n "] {
            assert!(is_blank_text(blank), "{blank:?}");
        }
        assert!(!is_blank_text("\x1ba"));
    }

    #[test]
    fn a_key_after_text_is_its_own_later_write() {
        let sequence = InputSequence::from_text("ask", PasteMode::Typed).then_key(b"\r", SETTLE);

        assert_eq!(
            sequence.into_writes(),
            [
                InputWrite {
                    settle: Duration::ZERO,
                    bytes: b"ask".to_vec()
                },
                InputWrite {
                    settle: SETTLE,
                    bytes: b"\r".to_vec()
                },
            ]
        );
    }

    #[test]
    fn a_key_can_stand_alone_and_an_empty_one_adds_nothing() {
        let alone = InputSequence::default().then_key(b"\r", SETTLE);

        assert_eq!(alone.writes().len(), 1);
        assert_eq!(alone.writes()[0].settle, SETTLE);
        assert_eq!(alone.clone().then_key(b"", SETTLE), alone);
    }

    #[test]
    fn a_following_sequence_waits_at_least_the_given_time() {
        let long = SETTLE * 2;
        let first = InputSequence::from_keys(b"a");
        let short_wait = InputSequence::from_keys(b"b").then_key(b"c", SETTLE);
        let long_wait = InputSequence::default().then_key(b"d", long);

        let joined = first.then(short_wait, SETTLE).then(long_wait, SETTLE);

        let waits: Vec<Duration> = joined.writes().iter().map(|write| write.settle).collect();
        assert_eq!(waits, [Duration::ZERO, SETTLE, SETTLE, long]);
        let bytes: Vec<u8> = joined
            .into_writes()
            .into_iter()
            .flat_map(|write| write.bytes)
            .collect();
        assert_eq!(bytes, b"abcd");
    }

    #[test]
    fn debug_shows_the_wait_and_the_length_only() {
        let sequence = InputSequence::from_text("MARKER-7f3a", PasteMode::Typed);

        for shown in [format!("{sequence:?}"), format!("{sequence:#?}")] {
            assert!(!shown.contains("MARKER"), "{shown}");
            assert!(!shown.contains("77"), "bytes shown as numbers: {shown}");
            assert!(shown.contains("11"), "{shown}");
        }
    }
}
```

In `crates/avandar-tui-agent/src/lib.rs`, replace:

```rust
mod error;
```

with:

```rust
mod error;
mod input;
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p avandar-tui-agent --all-features`

Expected: FAIL, `use of undeclared type InputSequence`.

- [ ] **Step 3: Write the input module**

A sequence is made only of cleaned text and of keys, so nothing a stranger wrote
can act as a key.

In `crates/avandar-tui-agent/src/input.rs`, replace:

```rust
//! a wait between them.
```

with:

```rust
//! a wait between them.

use std::{fmt, time::Duration};

/// How long an agent gets to apply a paste before the key that acts on it.
pub const DEFAULT_SUBMIT_SETTLE: Duration = Duration::from_millis(400);

const PASTE_START: &str = "\x1b[200~";
const PASTE_END: &str = "\x1b[201~";

/// One write, and how long to leave the agent alone before making it. `Debug`
/// shows the wait and the number of bytes, never the bytes.
#[derive(Clone, PartialEq, Eq)]
pub struct InputWrite {
    /// The wait before these bytes are written.
    pub settle: Duration,
    /// The bytes.
    pub bytes: Vec<u8>,
}

impl fmt::Debug for InputWrite {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("InputWrite")
            .field("settle", &self.settle)
            .field("byte_count", &self.bytes.len())
            .finish()
    }
}

/// How text is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasteMode {
    /// The agent asked for bracketed paste: text is one marked paste.
    Bracketed,
    /// It did not: text is typed, without markers.
    Typed,
}

impl PasteMode {
    /// What a line break becomes. Inside a paste a terminal sends `CR`. Typed,
    /// `CR` would submit, and `LF` is Ctrl+J, which the reference agents bind
    /// to "insert a line".
    const fn line_break(self) -> char {
        match self {
            Self::Bracketed => '\r',
            Self::Typed => '\n',
        }
    }
}

/// Writes in order. Built from text and keys, never from raw bytes the app
/// has not cleaned.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputSequence {
    writes: Vec<InputWrite>,
}

impl InputSequence {
    /// `text` as one write. Every line break becomes the one `paste_mode`
    /// needs, and every other control character except a tab is removed, so
    /// nothing in the text can act as a key or end the paste. Empty when
    /// nothing is left after cleaning.
    #[must_use]
    pub fn from_text(text: &str, paste_mode: PasteMode) -> Self {
        let cleaned = clean_text(text, paste_mode.line_break());
        if cleaned.is_empty() {
            return Self::default();
        }
        Self::from_keys(match paste_mode {
            PasteMode::Bracketed => format!("{PASTE_START}{cleaned}{PASTE_END}"),
            PasteMode::Typed => cleaned,
        })
    }

    /// The bytes of keys a person or an adapter pressed, as one write with no
    /// wait. Meant for bytes from the pty crate's key, paste and mouse
    /// encoders, and for an adapter's own fixed keys.
    #[must_use]
    pub fn from_keys(key_bytes: impl Into<Vec<u8>>) -> Self {
        Self::default().then_key(key_bytes, Duration::ZERO)
    }

    /// Adds a key as its own write, `settle` after the write before it.
    #[must_use]
    pub fn then_key(mut self, key_bytes: impl Into<Vec<u8>>, settle: Duration) -> Self {
        let bytes = key_bytes.into();
        if !bytes.is_empty() {
            self.writes.push(InputWrite { settle, bytes });
        }
        self
    }

    /// Adds another sequence. Its first write waits at least `settle`.
    #[must_use]
    pub fn then(mut self, following: Self, settle: Duration) -> Self {
        let mut following_writes = following.writes;
        if let Some(first_write) = following_writes.first_mut() {
            first_write.settle = first_write.settle.max(settle);
        }
        self.writes.extend(following_writes);
        self
    }

    /// The writes, in order.
    #[must_use]
    pub fn writes(&self) -> &[InputWrite] {
        &self.writes
    }

    /// The writes, for a transport to deliver.
    #[must_use]
    pub fn into_writes(self) -> Vec<InputWrite> {
        self.writes
    }

    /// Whether there is nothing to write.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.writes.is_empty()
    }
}

/// Whether `text` says nothing once it is cleaned. Such text is never pasted
/// and submitted: the submit would send what the user had already typed.
pub fn is_blank_text(text: &str) -> bool {
    clean_text(text, '\n').trim().is_empty()
}

/// `text` with each line break as `line_break` and no other control character
/// than a tab. `CRLF` and a lone `CR` count as one line break.
fn clean_text(text: &str, line_break: char) -> String {
    let mut cleaned = String::with_capacity(text.len());
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '\r' => {
                characters.next_if_eq(&'\n');
                cleaned.push(line_break);
            }
            '\n' => cleaned.push(line_break),
            '\t' => cleaned.push('\t'),
            other if other.is_control() => {}
            other => cleaned.push(other),
        }
    }
    cleaned
}
```

In `crates/avandar-tui-agent/src/lib.rs`, replace:

```rust
pub use error::{AgentError, TransportAction};
```

with:

```rust
pub use error::{AgentError, TransportAction};
pub use input::{DEFAULT_SUBMIT_SETTLE, InputSequence, InputWrite, PasteMode};
```

- [ ] **Step 4: Run the tests**

Run: `cargo test -p avandar-tui-agent --all-features`

Expected: PASS, 13 tests in the crate.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-agent
git commit -m "feat(agent): turn text and keys into paced writes"
```

### Task 4: Quoting

**Files:**

- Create: `crates/avandar-tui-agent/src/quote/mod.rs`, `src/quote/posix.rs`,
  `src/quote/windows.rs`, `tests/cmd_shim.rs`
- Change: `crates/avandar-tui-agent/src/lib.rs`

- [ ] **Step 1: Write the failing tests**

Two of them ask the real system. Words quoted for `sh` go through `/bin/sh` on
macOS and Linux. `tests/cmd_shim.rs` is empty except on Windows, where a `.cmd`
file forwards its arguments to the test binary itself.

Create `crates/avandar-tui-agent/src/quote/mod.rs`:

```rust
//! One argument as one word, for each kind of reader.
//!
//! Which function to use depends on who splits the line into words again: a
//! shell, a Windows program, or `cmd.exe` running a `.cmd` shim.

mod posix;
mod windows;
```

Create `crates/avandar-tui-agent/src/quote/posix.rs`:

```rust
//! Quoting for POSIX shells and for the user's own shell.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sh_gets_the_shorter_of_the_two_forms() {
        assert_eq!(quote_for_sh(""), "''");
        assert_eq!(quote_for_sh("plain"), "'plain'");
        assert_eq!(quote_for_sh("a $b"), "'a $b'");
        assert_eq!(quote_for_sh("it's"), "\"it's\"");
        assert_eq!(quote_for_sh("it's $5 `x` \\ \""), r#"'it'\''s $5 `x` \ "'"#);
        assert_eq!(quote_for_sh("a'b'c $"), "\"a'b'c \\$\"");
    }

    #[test]
    fn a_users_shell_gets_single_quotes_and_backslashes_outside_them() {
        assert_eq!(quote_for_user_shell(""), "''");
        assert_eq!(quote_for_user_shell("it's"), r"'it'\''s'");
        assert_eq!(quote_for_user_shell(r"a\b"), r"'a'\\'b'");
    }

    /// Asks a real `sh` for the words of a line. Every word ends in a NUL, so
    /// an empty word and one with a line break are told apart.
    #[cfg(unix)]
    fn split_with_sh(line: &str) -> Vec<String> {
        let output = std::process::Command::new("/bin/sh")
            .arg("-c")
            .arg(format!("printf '%s\\0' {line}"))
            .output()
            .expect("/bin/sh runs");
        assert!(output.status.success());
        let text = String::from_utf8(output.stdout).expect("the words are UTF-8");
        text.strip_suffix('\0')
            .expect("every word ends in a NUL")
            .split('\0')
            .map(str::to_owned)
            .collect()
    }

    #[cfg(unix)]
    #[test]
    fn words_come_back_unchanged_from_a_real_sh() {
        let words = [
            "",
            "two words",
            "it's",
            "'''",
            "say \"hello & world\"",
            r"back\slash and a trailing one\",
            "$HOME `id` $(id) ${x}",
            "a\nb\ttab",
            "* ? [a] {b,c} ~ # ! ; | < > ( )",
            "漢字 👩‍👩‍👧",
        ];
        for quote in [quote_for_sh, quote_for_user_shell] {
            let line: Vec<String> = words.iter().map(|word| quote(word)).collect();

            assert_eq!(split_with_sh(&line.join(" ")), words);
        }
    }
}
```

Create `crates/avandar-tui-agent/src/quote/windows.rs`:

```rust
//! Quoting for Windows programs and for `.cmd` shims.

#[cfg(test)]
mod tests {
    use super::*;

    const HARD_ARGUMENTS: [&str; 12] = [
        "",
        "hello world",
        "say \"hello & world\" now",
        "\"quoted\"",
        "\"\"",
        r#"a\"b"#,
        r"C:\dir with space\",
        r"\\server\share\\",
        "%PATH% %CMDCMDLINE:~-1% 100% %1 %*",
        "a^b ^^ c&d && e|f <g >h (i) !TEMP!",
        "tab\there",
        "漢字 👩‍👩‍👧",
    ];

    /// The words the Windows argument parser finds in `line`: 2n backslashes
    /// and a quote are n backslashes and a delimiter, one more backslash makes
    /// it a plain quote, and backslashes elsewhere are themselves.
    fn parse_argv(line: &str) -> Vec<String> {
        let mut words = Vec::new();
        let mut word: Option<String> = None;
        let mut is_quoted = false;
        let mut backslash_count = 0;
        for character in line.chars() {
            if character == '\\' {
                backslash_count += 1;
                continue;
            }
            let is_quote = character == '"';
            if backslash_count > 0 {
                let kept = if is_quote {
                    backslash_count / 2
                } else {
                    backslash_count
                };
                word.get_or_insert_default().extend(repeat_n('\\', kept));
            }
            let is_escaped = is_quote && backslash_count % 2 == 1;
            backslash_count = 0;
            match character {
                '"' if !is_escaped => {
                    is_quoted = !is_quoted;
                    word.get_or_insert_default();
                }
                ' ' | '\t' if !is_quoted => words.extend(word.take()),
                other => word.get_or_insert_default().push(other),
            }
        }
        if backslash_count > 0 {
            word.get_or_insert_default()
                .extend(repeat_n('\\', backslash_count));
        }
        words.extend(word);
        words
    }

    /// One round of `cmd.exe` over a line: carets outside quotes go, and an
    /// operator outside quotes would have split the command.
    fn run_cmd_round(line: &str) -> String {
        let mut output = String::with_capacity(line.len());
        let mut is_quoted = false;
        let mut characters = line.chars();
        while let Some(character) = characters.next() {
            match character {
                '^' if !is_quoted => output.extend(characters.next()),
                '&' | '|' | '<' | '>' | '(' | ')' if !is_quoted => {
                    panic!("an operator is outside the quotes: {character} in {line}")
                }
                _ => {
                    is_quoted ^= character == '"';
                    output.push(character);
                }
            }
        }
        assert!(!is_quoted, "the quotes are not balanced: {line}");
        output
    }

    #[test]
    fn a_windows_argument_is_quoted_only_when_it_has_to_be() {
        assert_eq!(quote_for_windows("--flag"), "--flag");
        assert_eq!(quote_for_windows(r"C:\dir\"), r"C:\dir\");
        assert_eq!(quote_for_windows("%PATH%"), "%PATH%");
        assert_eq!(quote_for_windows(""), "\"\"");
        assert_eq!(quote_for_windows(r"a b\"), r#""a b\\""#);
        assert_eq!(quote_for_windows(r#"a\"b"#), r#""a\\\"b""#);
    }

    #[test]
    fn windows_arguments_come_back_from_the_argument_parser() {
        let line = HARD_ARGUMENTS.map(quote_for_windows).join(" ");

        assert_eq!(parse_argv(&line), HARD_ARGUMENTS);
    }

    #[test]
    fn a_shim_argument_is_always_quoted_and_hides_percent_signs() {
        assert_eq!(quote_for_cmd_shim("").unwrap(), "\"\"");
        assert_eq!(quote_for_cmd_shim("a").unwrap(), "\"a\"");
        assert_eq!(quote_for_cmd_shim("a\"b").unwrap(), "\"a\"\\^^^\"\"b\"");
        assert_eq!(quote_for_cmd_shim("5%").unwrap(), "\"5%%cd:~,%\"");
        assert_eq!(quote_for_cmd_shim(r"C:\dir\").unwrap(), r#""C:\dir\\""#);
    }

    #[test]
    fn shim_arguments_survive_two_rounds_of_cmd_and_the_argument_parser() {
        let quoted = HARD_ARGUMENTS.map(|argument| quote_for_cmd_shim(argument).unwrap());
        // The first round also expands `%cd:~,%` to nothing. The second reads
        // `%*`, and does not expand what that held.
        let line = quoted.join(" ").replace("%%cd:~,%", "%");

        let forwarded = run_cmd_round(&run_cmd_round(&line));

        assert_eq!(parse_argv(&forwarded), HARD_ARGUMENTS);
    }

    #[test]
    fn a_shim_refuses_what_would_end_its_line() {
        for argument in ["a\nb", "a\r", "\0"] {
            assert!(matches!(
                quote_for_cmd_shim(argument),
                Err(AgentError::Unsupported { .. })
            ));
        }
    }
}
```

Create `crates/avandar-tui-agent/tests/cmd_shim.rs`:

```rust
//! Quoted arguments through a real `.cmd` file: `cmd.exe` runs the file, the
//! file forwards `%*` to a program, and the program writes down what it got.
//! The program is this test binary itself.
#![cfg(windows)]

use std::{
    env, fs, iter,
    os::windows::process::CommandExt,
    process::{self, Command},
};

use avandar_tui_agent::quote_for_cmd_shim;

const ARGUMENT_FILE: &str = "AVANDAR_TUI_AGENT_ARGUMENT_FILE";

const ARGUMENTS: [&str; 11] = [
    "",
    "two words",
    "say \"hello & world\"",
    r#"a\"b"#,
    r"C:\a directory\",
    "%PATH% 100% %1 %*",
    "^ & | < > ( )",
    "!PATH!",
    "\"\"",
    "--flag",
    "漢字 👩‍👩‍👧",
];

/// Does nothing in a normal run. When the shim starts it, it writes the
/// arguments behind `--`, each with a NUL character after it.
#[test]
fn write_arguments_for_the_shim() {
    let Some(argument_file) = env::var_os(ARGUMENT_FILE) else {
        return;
    };
    let received: String = env::args()
        .skip_while(|argument| argument != "--")
        .skip(1)
        .map(|argument| argument + "\0")
        .collect();
    fs::write(argument_file, received).expect("the arguments can be written");
}

#[test]
fn a_real_shim_forwards_every_argument_unchanged() {
    let directory = env::temp_dir().join(format!("avandar agent shim {}", process::id()));
    fs::create_dir_all(&directory).expect("a directory for the shim");
    let program = env::current_exe().expect("this test has a path");
    let shim = directory.join("agent.cmd");
    let forward = "--exact write_arguments_for_the_shim --nocapture --";
    fs::write(
        &shim,
        format!("@\"{}\" {forward} %*\r\n", program.display()),
    )
    .expect("the shim can be written");
    let words: Vec<String> = iter::once(shim.to_str().expect("the path is Unicode"))
        .chain(ARGUMENTS)
        .map(|argument| quote_for_cmd_shim(argument).expect("no line break"))
        .collect();
    let argument_file = directory.join("arguments");

    let output = Command::new("cmd.exe")
        .raw_arg(format!("/D /S /C \"{}\"", words.join(" ")))
        .env(ARGUMENT_FILE, &argument_file)
        .output()
        .expect("cmd.exe runs");

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let received = fs::read_to_string(&argument_file).expect("the program was started");
    let received: Vec<&str> = received.split_terminator('\0').collect();
    fs::remove_dir_all(&directory).expect("the directory can be removed");
    assert_eq!(received, ARGUMENTS);
}
```

In `crates/avandar-tui-agent/src/lib.rs`, replace:

```rust
mod input;
```

with:

```rust
mod input;
mod quote;
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p avandar-tui-agent --all-features`

Expected: FAIL, `cannot find function quote_for_sh in this scope` and the same
for the other three.

- [ ] **Step 3: Write the four functions**

The `.cmd` rules are the measured ones in
[`../terminals.md`](../terminals.md). A line break is refused, not dropped.

In `crates/avandar-tui-agent/src/quote/mod.rs`, replace:

```rust
mod windows;
```

with:

```rust
mod windows;

pub use posix::{quote_for_sh, quote_for_user_shell};
pub use windows::{quote_for_cmd_shim, quote_for_windows};
```

In `crates/avandar-tui-agent/src/quote/posix.rs`, replace:

```rust
//! Quoting for POSIX shells and for the user's own shell.
```

with:

```rust
//! Quoting for POSIX shells and for the user's own shell.

/// `text` as one word for `/bin/sh`: single or double quotes, whichever is
/// shorter.
#[must_use]
pub fn quote_for_sh(text: &str) -> String {
    let single = format!("'{}'", text.replace('\'', r"'\''"));
    let double = quote_in_double(text);
    if double.len() < single.len() {
        double
    } else {
        single
    }
}

/// `text` as one word for sh, bash, zsh and fish.
#[must_use]
pub fn quote_for_user_shell(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('\'');
    for character in text.chars() {
        match character {
            '\'' => quoted.push_str(r"'\''"),
            // fish reads a backslash inside single quotes, the others do not.
            // Outside them, all four read two as one.
            '\\' => quoted.push_str(r"'\\'"),
            other => quoted.push(other),
        }
    }
    quoted.push('\'');
    quoted
}

fn quote_in_double(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for character in text.chars() {
        if matches!(character, '\\' | '"' | '$' | '`') {
            quoted.push('\\');
        }
        quoted.push(character);
    }
    quoted.push('"');
    quoted
}
```

In `crates/avandar-tui-agent/src/quote/windows.rs`, replace:

```rust
//! Quoting for Windows programs and for `.cmd` shims.
```

with:

```rust
//! Quoting for Windows programs and for `.cmd` shims.

use std::iter::repeat_n;

use crate::AgentError;

/// `argument` as the Windows argument parser reads it. Quoted only when it
/// has to be.
#[must_use]
pub fn quote_for_windows(argument: &str) -> String {
    let needs_quotes = argument.is_empty()
        || argument
            .chars()
            .any(|character| character == '"' || character.is_whitespace());
    if needs_quotes {
        quote_with(argument, "\\\"", None)
    } else {
        argument.to_owned()
    }
}

/// `argument` for a `.cmd` or `.bat` that `cmd.exe /D /S /C` runs and that
/// forwards `%*` to a program.
///
/// # Errors
///
/// [`AgentError::Unsupported`] for a line break or a NUL character. They end
/// the command line, and dropping them would change a prompt silently.
pub fn quote_for_cmd_shim(argument: &str) -> Result<String, AgentError> {
    if argument.contains(['\0', '\r', '\n']) {
        return Err(AgentError::Unsupported {
            what: "a line break or a NUL character in an argument of a .cmd file",
        });
    }
    // A quote closes the quoted part, passes as `\"` through both rounds of
    // `cmd.exe`, and opens the next part, so `cmd.exe` sees balanced quotes.
    // A percent sign follows a variable that expands to nothing, so neither
    // round finds a name to expand.
    Ok(quote_with(argument, "\"\\^^^\"\"", Some("%%cd:~,%")))
}

/// `argument` in double quotes, with `quote` for each quote in it and
/// `percent` for each percent sign. The argument parser halves backslashes
/// only before a quote, so only those are doubled.
fn quote_with(argument: &str, quote: &str, percent: Option<&str>) -> String {
    let mut quoted = String::with_capacity(argument.len() + 2);
    let mut backslash_count = 0;
    quoted.push('"');
    for character in argument.chars() {
        if character == '\\' {
            backslash_count += 1;
            continue;
        }
        let repeats = if character == '"' { 2 } else { 1 };
        quoted.extend(repeat_n('\\', backslash_count * repeats));
        backslash_count = 0;
        match (character, percent) {
            ('"', _) => quoted.push_str(quote),
            ('%', Some(percent)) => quoted.push_str(percent),
            _ => quoted.push(character),
        }
    }
    quoted.extend(repeat_n('\\', backslash_count * 2));
    quoted.push('"');
    quoted
}
```

In `crates/avandar-tui-agent/src/lib.rs`, replace:

```rust
pub use input::{DEFAULT_SUBMIT_SETTLE, InputSequence, InputWrite, PasteMode};
```

with:

```rust
pub use input::{DEFAULT_SUBMIT_SETTLE, InputSequence, InputWrite, PasteMode};
pub use quote::{quote_for_cmd_shim, quote_for_sh, quote_for_user_shell, quote_for_windows};
```

- [ ] **Step 4: Run the tests**

Run: `cargo test -p avandar-tui-agent --all-features`

Expected: PASS, 21 tests in the crate. `cmd_shim` runs 0 tests on macOS and
Linux. On Windows the crate has 20 and `cmd_shim` 2, which only CI proves.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-agent
git commit -m "feat(agent): quote arguments for sh, user shells and Windows"
```

### Task 5: Session ids and the plan for a session

**Files:**

- Create: `crates/avandar-tui-agent/src/resume/mod.rs`,
  `src/resume/session.rs`, `src/resume/plan.rs`
- Change: `crates/avandar-tui-agent/src/lib.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/avandar-tui-agent/src/resume/mod.rs`:

```rust
//! Which conversation an agent opens, and when a saved one is given up.

mod plan;
mod session;
```

Create `crates/avandar-tui-agent/src/resume/session.rs`:

```rust
//! An agent's own name for a conversation.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_is_trimmed_and_kept_as_it_is() {
        let session_id = SessionId::new(" ses_4f2-A.b\n").unwrap();

        assert_eq!(session_id.as_str(), "ses_4f2-A.b");
    }

    #[test]
    fn an_id_an_agent_could_misread_is_refused() {
        for id in ["", "  ", "a b", "a\tb", "a\u{1b}b", "--resume", " -c"] {
            let result = SessionId::new(id);

            assert!(
                matches!(result, Err(AgentError::InvalidSessionId)),
                "{id:?}"
            );
        }
    }

    #[test]
    fn only_the_whole_form_counts_as_a_uuid() {
        let is_uuid = |id: &str| SessionId::new(id).unwrap().is_uuid();

        assert!(is_uuid("0198f2c4-7a1b-7c3d-8e4f-0123456789Ab"));
        assert!(!is_uuid("0198f2c4-7a1b-7c3d-8e4f"));
        assert!(!is_uuid("0198f2c4-7a1b-7c3d-8e4f-0123456789ag"));
        assert!(!is_uuid("0198f2c47a1b7c3d8e4f0123456789ab"));
        assert!(!is_uuid("0198f2c4-7a1b-7c3d-8e4f-0123456789ab-"));
    }

    #[cfg(feature = "uuid")]
    #[test]
    fn a_random_id_is_a_new_uuid_each_time() {
        let first = SessionId::new_random();
        let second = SessionId::new_random();

        assert!(first.is_uuid());
        assert_ne!(first, second);
    }

    #[test]
    fn debug_never_shows_the_id() {
        let session_id = SessionId::new("MARKER-7f3a").unwrap();

        assert_eq!(format!("{session_id:?}"), "SessionId(..)");
        assert_eq!(format!("{session_id:#?}"), "SessionId(..)");
    }
}
```

Create `crates/avandar-tui-agent/src/resume/plan.rs`:

```rust
//! Start a conversation or continue one, and how that is decided.

#[cfg(test)]
mod tests {
    use super::*;

    fn id(text: &str) -> SessionId {
        SessionId::new(text).unwrap()
    }

    #[test]
    fn only_resumable_evidence_resumes() {
        let resumed = plan_session(Some(id("old")), ResumeEvidence::Resumable, Some(id("new")));

        assert_eq!(
            resumed,
            SessionPlan::Resume {
                session_id: id("old")
            }
        );
        for evidence in [ResumeEvidence::Missing, ResumeEvidence::HeldElsewhere] {
            let fresh = plan_session(Some(id("old")), evidence, Some(id("new")));

            assert_eq!(
                fresh,
                SessionPlan::Fresh {
                    session_id: Some(id("new"))
                }
            );
        }
    }

    #[test]
    fn nothing_to_resume_starts_fresh() {
        let fresh = plan_session(None, ResumeEvidence::Resumable, None);

        assert_eq!(fresh, SessionPlan::Fresh { session_id: None });
    }

    #[test]
    fn debug_never_shows_an_id() {
        let plans = [
            SessionPlan::Resume {
                session_id: id("MARKER-7f3a"),
            },
            SessionPlan::Fresh {
                session_id: Some(id("MARKER-7f3a")),
            },
        ];

        for shown in [format!("{plans:?}"), format!("{plans:#?}")] {
            assert!(!shown.contains("MARKER"), "{shown}");
        }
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
mod resume;
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p avandar-tui-agent --all-features`

Expected: FAIL, `use of undeclared type SessionId`.

- [ ] **Step 3: Write both modules**

In `crates/avandar-tui-agent/src/resume/mod.rs`, replace:

```rust
mod session;
```

with:

```rust
mod session;

pub use plan::{ResumeEvidence, SessionPlan, plan_session};
pub use session::SessionId;
```

In `crates/avandar-tui-agent/src/resume/session.rs`, replace:

```rust
//! An agent's own name for a conversation.
```

with:

```rust
//! An agent's own name for a conversation.

use std::fmt;

use crate::AgentError;

/// An agent's own id for a conversation. `Debug` never shows it.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct SessionId {
    id: String,
}

impl SessionId {
    /// Trims and checks an id from storage or from an agent.
    ///
    /// # Errors
    ///
    /// [`AgentError::InvalidSessionId`] when it is blank, holds a control
    /// character or white space, or starts with `-`, which an agent would
    /// read as a flag.
    pub fn new(id: impl Into<String>) -> Result<Self, AgentError> {
        let id: String = id.into();
        let trimmed = id.trim();
        let has_bad_character = trimmed
            .chars()
            .any(|character| character.is_control() || character.is_whitespace());
        if trimmed.is_empty() || trimmed.starts_with('-') || has_bad_character {
            return Err(AgentError::InvalidSessionId);
        }
        Ok(Self {
            id: trimmed.to_owned(),
        })
    }

    /// A new random UUID.
    #[cfg(feature = "uuid")]
    #[must_use]
    pub fn new_random() -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
        }
    }

    /// The id, for storing it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.id
    }

    /// Whether it has the form of a UUID, `8-4-4-4-12` hexadecimal digits.
    pub(crate) fn is_uuid(&self) -> bool {
        let group_lengths = [8, 4, 4, 4, 12];
        let groups: Vec<&str> = self.id.split('-').collect();
        groups.len() == group_lengths.len()
            && groups.iter().zip(group_lengths).all(|(group, length)| {
                group.len() == length && group.bytes().all(|byte| byte.is_ascii_hexdigit())
            })
    }
}

impl fmt::Debug for SessionId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SessionId(..)")
    }
}
```

In `crates/avandar-tui-agent/src/resume/plan.rs`, replace:

```rust
//! Start a conversation or continue one, and how that is decided.
```

with:

```rust
//! Start a conversation or continue one, and how that is decided.

use super::SessionId;

/// Start a conversation, or continue one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionPlan {
    /// Start a new one. An agent that takes a chosen id gets `session_id`.
    /// The others ignore it, and the launch says so.
    Fresh {
        /// The id to give it, when the app wants to know it beforehand.
        session_id: Option<SessionId>,
    },
    /// Continue this one.
    Resume {
        /// The conversation's id.
        session_id: SessionId,
    },
}

/// What an agent's own storage says about a session. Always available, so an
/// app can supply evidence of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ResumeEvidence {
    /// The conversation is there and has at least one turn.
    Resumable,
    /// It is not there, has no turn, or could not be read.
    Missing,
    /// It is there, and another live process has it open.
    HeldElsewhere,
}

/// Resumes `candidate` when `evidence` is `Resumable`. Otherwise starts fresh
/// with `fresh_id`.
#[must_use]
pub fn plan_session(
    candidate: Option<SessionId>,
    evidence: ResumeEvidence,
    fresh_id: Option<SessionId>,
) -> SessionPlan {
    match (candidate, evidence) {
        (Some(session_id), ResumeEvidence::Resumable) => SessionPlan::Resume { session_id },
        _ => SessionPlan::Fresh {
            session_id: fresh_id,
        },
    }
}
```

In `crates/avandar-tui-agent/src/lib.rs`, replace:

```rust
pub use quote::{quote_for_cmd_shim, quote_for_sh, quote_for_user_shell, quote_for_windows};
```

with:

```rust
pub use quote::{quote_for_cmd_shim, quote_for_sh, quote_for_user_shell, quote_for_windows};
pub use resume::{ResumeEvidence, SessionId, SessionPlan, plan_session};
```

- [ ] **Step 4: Run the tests**

Run: `cargo test -p avandar-tui-agent --all-features`

Expected: PASS, 29 tests in the crate.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-agent
git commit -m "feat(agent): add session ids and the plan to resume or start fresh"
```

### Task 6: The request and the spec of a launch

**Files:**

- Create: `crates/avandar-tui-agent/src/launch/mod.rs`,
  `src/launch/request.rs`, `src/launch/spec.rs`, `src/launch/redact.rs`
- Change: `crates/avandar-tui-agent/src/lib.rs`

- [ ] **Step 1: Write the failing tests**

Create `crates/avandar-tui-agent/src/launch/mod.rs`:

```rust
//! From what an app wants started to what a transport starts.
//!
//! [`build_launch_spec`] only makes a value. It starts nothing and touches no
//! file, so an app can look at the result, change it, and run its own checks
//! right before the start.

mod redact;
mod spec;
```

Create `crates/avandar-tui-agent/src/launch/spec.rs`:

```rust
//! A launch as a value: what is started, where, and with which variables.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_spec_has_nothing_but_its_command_and_directory() {
        let command = LaunchCommand::Direct {
            program: "agent".into(),
            arguments: Vec::new(),
        };

        let spec = LaunchSpec::new(command.clone(), "work");

        assert_eq!(spec.command, command);
        assert_eq!(spec.working_directory, PathBuf::from("work"));
        assert_eq!(spec.environment, LaunchEnvironment::default());
        assert_eq!(spec.session_id, None);
        assert!(!spec.has_first_prompt);
    }

    #[test]
    fn the_length_counts_quotes_only_where_they_are_part_of_the_line() {
        let command = LaunchCommand::Direct {
            program: "agent".into(),
            arguments: vec!["two words".to_owned(), "--flag".to_owned()],
        };

        assert_eq!(
            command.length_on(LaunchPlatform::Unix),
            "agent two words --flag".len()
        );
        assert_eq!(
            command.length_on(LaunchPlatform::Windows),
            "agent \"two words\" --flag".len()
        );
        assert_eq!(
            LaunchSpec::new(command.clone(), "work").command_length(),
            command.length_on(LaunchPlatform::current())
        );
    }

    #[test]
    fn a_shell_line_counts_with_its_shell() {
        let command = LaunchCommand::Shell {
            shell: "/bin/sh".into(),
            shell_arguments: vec!["-c".to_owned()],
            line: "agent --flag".to_owned(),
        };

        assert_eq!(
            command.length_on(LaunchPlatform::Unix),
            "/bin/sh -c agent --flag".len()
        );
    }
}
```

Create `crates/avandar-tui-agent/src/launch/redact.rs`:

```rust
//! `Debug` for the launch types: counts and names, never a command line, a
//! prompt, a path or a value.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SessionId;

    const MARKER: &str = "MARKER-7f3a";

    fn marker() -> String {
        MARKER.to_owned()
    }

    fn assert_hidden(value: &dyn fmt::Debug) {
        for shown in [format!("{value:?}"), format!("{value:#?}")] {
            assert!(!shown.contains("MARKER"), "{shown}");
        }
    }

    #[test]
    fn a_request_shows_no_text_and_no_path() {
        let mut request = LaunchRequest::new(
            format!("/a home/{MARKER}/work"),
            SessionPlan::Resume {
                session_id: SessionId::new(MARKER).unwrap(),
            },
        );
        request.command = format!("KEY={MARKER} agent {MARKER}");
        request.first_prompt = Some(marker());
        request.system_prompt = Some(marker());
        request.extra_arguments = vec![marker()];
        request.environment = vec![("TOKEN".to_owned(), marker())];

        assert_hidden(&request);
        let shown = format!("{request:?}");
        assert!(shown.contains("is_resume: true"), "{shown}");
        assert!(shown.contains("has_first_prompt: true"), "{shown}");
        assert!(shown.contains("variables: [\"TOKEN\"]"), "{shown}");
    }

    #[test]
    fn a_command_shows_its_program_and_its_sizes() {
        let shell = LaunchCommand::Shell {
            shell: format!("/{MARKER}/zsh").into(),
            shell_arguments: vec!["-c".to_owned()],
            line: format!("agent {MARKER}"),
        };
        let direct = LaunchCommand::Direct {
            program: format!("/{MARKER}/codex").into(),
            arguments: vec![marker(), marker()],
        };

        assert_hidden(&shell);
        assert_hidden(&direct);
        assert_eq!(
            format!("{shell:?}"),
            "Shell { shell: \"zsh\", shell_argument_count: 1, line_length: 17 }"
        );
        assert_eq!(
            format!("{direct:?}"),
            "Direct { program: \"codex\", argument_count: 2 }"
        );
    }

    #[test]
    fn a_spec_shows_names_and_whether_things_are_there() {
        let command = LaunchCommand::Direct {
            program: "codex".into(),
            arguments: vec![marker()],
        };
        let mut spec = LaunchSpec::new(command, format!("/{MARKER}"));
        spec.session_id = Some(SessionId::new(MARKER).unwrap());
        spec.has_first_prompt = true;
        spec.environment = LaunchEnvironment {
            allowed_names: vec!["CODEX_HOME".to_owned()],
            allowed_prefixes: vec!["OPENCODE_".to_owned()],
            values: vec![("TOKEN".to_owned(), marker())],
        };

        assert_hidden(&spec);
        assert_hidden(&spec.environment);
        let shown = format!("{spec:?}");
        for expected in ["CODEX_HOME", "OPENCODE_", "TOKEN", "has_session_id: true"] {
            assert!(shown.contains(expected), "{shown}");
        }
    }
}
```

In `crates/avandar-tui-agent/src/lib.rs`, replace:

```rust
mod input;
```

with:

```rust
mod input;
mod launch;
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p avandar-tui-agent --all-features`

Expected: FAIL, `use of undeclared type LaunchCommand` and `LaunchSpec`.

- [ ] **Step 3: Write the types**

The platform is a value and not a `#[cfg]`, so both kinds of system are tested
on every machine.

In `crates/avandar-tui-agent/src/launch/mod.rs`, replace:

```rust
mod spec;
```

with:

```rust
mod request;
mod spec;

pub use request::{LaunchMethod, LaunchRequest};
pub use spec::{LaunchCommand, LaunchEnvironment, LaunchSpec, MAX_COMMAND_LENGTH};
```

Create `crates/avandar-tui-agent/src/launch/request.rs`:

```rust
//! What the app wants started, and how.

use std::path::PathBuf;

use crate::SessionPlan;

/// How the configured command is started. On Windows every value acts as
/// `Direct`: there is no login shell, and asking for one is not an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum LaunchMethod {
    /// `/bin/sh -c`. No profile is read, so nothing the app removed from the
    /// environment comes back.
    #[default]
    Shell,
    /// The user's `$SHELL -c`, so aliases and shell functions work.
    UserShell {
        /// Adds `-l`.
        is_login: bool,
        /// Adds `-i`, which most shells need to read aliases.
        is_interactive: bool,
    },
    /// The program itself, without a shell. The command must be plain.
    Direct,
}

/// What the app wants started.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct LaunchRequest {
    /// The user's configured command, such as `claude` or a wrapper with
    /// flags. Blank means the adapter's default.
    pub command: String,
    /// How to start it. Default: [`LaunchMethod::Shell`].
    pub method: LaunchMethod,
    /// Where the agent works.
    pub working_directory: PathBuf,
    /// Fresh or resumed.
    pub session: SessionPlan,
    /// A prompt the agent starts on. Blank counts as none.
    pub first_prompt: Option<String>,
    /// Text added to the agent's own system prompt. Blank counts as none.
    pub system_prompt: Option<String>,
    /// The app's own arguments, placed before the adapter's.
    pub extra_arguments: Vec<String>,
    /// Variables to set. They win over inherited ones.
    pub environment: Vec<(String, String)>,
}

impl LaunchRequest {
    /// A request with the adapter's default command and nothing else set.
    #[must_use]
    pub fn new(working_directory: impl Into<PathBuf>, session: SessionPlan) -> Self {
        Self {
            command: String::new(),
            method: LaunchMethod::default(),
            working_directory: working_directory.into(),
            session,
            first_prompt: None,
            system_prompt: None,
            extra_arguments: Vec::new(),
            environment: Vec::new(),
        }
    }

    /// The first prompt, unless it is blank.
    pub(crate) fn first_prompt_text(&self) -> Option<&str> {
        to_text(self.first_prompt.as_deref())
    }

    /// The text for the system prompt, unless it is blank.
    pub(crate) fn system_prompt_text(&self) -> Option<&str> {
        to_text(self.system_prompt.as_deref())
    }
}

fn to_text(text: Option<&str>) -> Option<&str> {
    text.filter(|text| !text.trim().is_empty())
}
```

In `crates/avandar-tui-agent/src/launch/spec.rs`, replace:

```rust
//! A launch as a value: what is started, where, and with which variables.
```

with:

```rust
//! A launch as a value: what is started, where, and with which variables.

use std::path::PathBuf;

use crate::{SessionId, quote_for_windows};

/// The longest command line [`build_launch_spec`](crate::build_launch_spec)
/// accepts.
///
/// 96 KiB on macOS and Linux, where one argument stops at 128 KiB.
/// 30,000 on Windows, where a whole command line stops at 32,767 characters.
pub const MAX_COMMAND_LENGTH: usize = LaunchPlatform::current().max_command_length();

/// The kind of system a launch is built for. A value and not a `cfg`, so both
/// are tested everywhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchPlatform {
    Unix,
    Windows,
}

impl LaunchPlatform {
    pub const fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else {
            Self::Unix
        }
    }

    pub const fn max_command_length(self) -> usize {
        match self {
            Self::Unix => 96 * 1024,
            Self::Windows => 30_000,
        }
    }
}

/// The program or shell line a transport starts.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum LaunchCommand {
    /// A line for a shell.
    Shell {
        /// `/bin/sh`, or the user's shell.
        shell: PathBuf,
        /// The shell's own flags, ending in `-c`.
        shell_arguments: Vec<String>,
        /// The configured command as written, then quoted arguments.
        line: String,
    },
    /// A program and its arguments, unquoted.
    Direct {
        /// A name to find through the search path, or a path.
        program: PathBuf,
        /// The arguments, exactly as the program should receive them.
        arguments: Vec<String>,
    },
}

impl LaunchCommand {
    /// The length of its words, with one separator between two of them. Only
    /// Windows gets one line. The others get the words as they are.
    pub(crate) fn length_on(&self, platform: LaunchPlatform) -> usize {
        let (program, arguments, line) = match self {
            Self::Shell {
                shell,
                shell_arguments,
                line,
            } => (shell, shell_arguments, Some(line)),
            Self::Direct { program, arguments } => (program, arguments, None),
        };
        let to_length = |word: &str| match platform {
            LaunchPlatform::Unix => word.len(),
            LaunchPlatform::Windows => quote_for_windows(word).len(),
        };
        let argument_length: usize = arguments
            .iter()
            .chain(line)
            .map(|argument| to_length(argument) + 1)
            .sum();
        to_length(&program.to_string_lossy()) + argument_length
    }
}

/// Which variables reach the agent.
#[derive(Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct LaunchEnvironment {
    /// Names this agent reads, for a transport that starts from a cleared
    /// environment.
    pub allowed_names: Vec<String>,
    /// Prefixes of names this agent reads.
    pub allowed_prefixes: Vec<String>,
    /// Variables to set, which win.
    pub values: Vec<(String, String)>,
}

/// A complete launch, ready for a transport. The app may read and change any
/// field before starting it, or build one without an adapter.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct LaunchSpec {
    /// What to start.
    pub command: LaunchCommand,
    /// Applied before the program starts.
    pub working_directory: PathBuf,
    /// Its variables.
    pub environment: LaunchEnvironment,
    /// The id the conversation will have, when it is known before the start.
    /// This is the one to save. `None` for an agent that picks its own.
    pub session_id: Option<SessionId>,
    /// Whether the command holds a prompt that the agent starts on by itself.
    /// [`build_launch_spec`](crate::build_launch_spec) sets it from the
    /// request, however the command is started. An app that puts a prompt in
    /// the command itself sets it too.
    pub has_first_prompt: bool,
}

impl LaunchSpec {
    /// A spec from its parts, with an empty environment, no session id and no
    /// first prompt.
    #[must_use]
    pub fn new(command: LaunchCommand, working_directory: impl Into<PathBuf>) -> Self {
        Self {
            command,
            working_directory: working_directory.into(),
            environment: LaunchEnvironment::default(),
            session_id: None,
            has_first_prompt: false,
        }
    }

    /// The bytes the operating system gets as a command line, after quoting.
    #[must_use]
    pub fn command_length(&self) -> usize {
        self.command.length_on(LaunchPlatform::current())
    }
}
```

In `crates/avandar-tui-agent/src/launch/redact.rs`, replace:

```rust
//! prompt, a path or a value.
```

with:

```rust
//! prompt, a path or a value.

use std::{fmt, path::Path};

use super::{LaunchCommand, LaunchEnvironment, LaunchRequest, LaunchSpec};
use crate::SessionPlan;

impl fmt::Debug for LaunchRequest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let is_resume = matches!(self.session, SessionPlan::Resume { .. });
        formatter
            .debug_struct("LaunchRequest")
            .field("method", &self.method)
            .field("command_length", &self.command.len())
            .field("is_resume", &is_resume)
            .field("has_first_prompt", &self.first_prompt_text().is_some())
            .field("has_system_prompt", &self.system_prompt_text().is_some())
            .field("extra_argument_count", &self.extra_arguments.len())
            .field("variables", &to_names(&self.environment))
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for LaunchCommand {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Shell {
                shell,
                shell_arguments,
                line,
            } => formatter
                .debug_struct("Shell")
                .field("shell", &to_file_name(shell))
                .field("shell_argument_count", &shell_arguments.len())
                .field("line_length", &line.len())
                .finish(),
            Self::Direct { program, arguments } => formatter
                .debug_struct("Direct")
                .field("program", &to_file_name(program))
                .field("argument_count", &arguments.len())
                .finish(),
        }
    }
}

impl fmt::Debug for LaunchEnvironment {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LaunchEnvironment")
            .field("allowed_names", &self.allowed_names)
            .field("allowed_prefixes", &self.allowed_prefixes)
            .field("variables", &to_names(&self.values))
            .finish()
    }
}

impl fmt::Debug for LaunchSpec {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LaunchSpec")
            .field("command", &self.command)
            .field("environment", &self.environment)
            .field("has_session_id", &self.session_id.is_some())
            .field("has_first_prompt", &self.has_first_prompt)
            .finish_non_exhaustive()
    }
}

/// The program's own name. Its directory may hold a person's name.
fn to_file_name(program: &Path) -> String {
    program
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

fn to_names(variables: &[(String, String)]) -> Vec<&str> {
    variables.iter().map(|(name, _)| name.as_str()).collect()
}
```

In `crates/avandar-tui-agent/src/lib.rs`, replace:

```rust
pub use input::{DEFAULT_SUBMIT_SETTLE, InputSequence, InputWrite, PasteMode};
```

with:

```rust
pub use input::{DEFAULT_SUBMIT_SETTLE, InputSequence, InputWrite, PasteMode};
pub use launch::{
    LaunchCommand, LaunchEnvironment, LaunchMethod, LaunchRequest, LaunchSpec, MAX_COMMAND_LENGTH,
};
```

- [ ] **Step 4: Run the tests**

Run: `cargo test -p avandar-tui-agent --all-features`

Expected: PASS, 35 tests in the crate.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-agent
git commit -m "feat(agent): describe a launch as a request and a spec"
```

### Task 7: The adapter trait, Claude Code and Codex

**Files:**

- Create: `crates/avandar-tui-agent/src/adapter.rs`, `src/adapters/mod.rs`,
  `src/adapters/composer.rs`, `src/adapters/claude_code.rs`,
  `src/adapters/codex.rs`, `src/adapters/test_support.rs`
- Change: `crates/avandar-tui-agent/src/lib.rs`

- [ ] **Step 1: Write the failing tests**

`assert_keys` in `test_support.rs` checks one whole row of the table of keys, in
both paste modes.

Create `crates/avandar-tui-agent/src/adapter.rs`:

```rust
//! What this crate needs to know about one agent.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_shows_which_intent_it_is_and_lengths_only() {
        let marker = "MARKER-7f3a";
        let intents = [
            AgentIntent::TypeText(marker),
            AgentIntent::SendPrompt(marker),
            AgentIntent::RunCommand {
                name: marker,
                text: marker,
            },
            AgentIntent::Submit,
            AgentIntent::StartNewSession,
        ];

        for intent in intents {
            for shown in [format!("{intent:?}"), format!("{intent:#?}")] {
                assert!(!shown.contains("MARKER"), "{shown}");
            }
        }
        assert_eq!(format!("{:?}", intents[0]), "TypeText { text_length: 11 }");
        assert_eq!(
            format!("{:?}", intents[2]),
            "RunCommand { name_length: 11, text_length: 11 }"
        );
    }
}
```

Create `crates/avandar-tui-agent/src/adapters/mod.rs`:

```rust
//! The four reference adapters: Claude Code, Codex, OpenCode and pi.
//!
//! An agent's flags and keys change with its releases. Each adapter names the
//! version it was last checked against, and a change is made in one file.

mod claude_code;
mod codex;
#[cfg(test)]
mod test_support;
```

Create `crates/avandar-tui-agent/src/adapters/test_support.rs`:

```rust
//! What the tests of every adapter need.

use crate::{
    AgentAdapter, AgentError, AgentIntent, LaunchRequest, PasteMode, SessionId, SessionPlan,
};

/// No argument, no name.
pub const NOTHING: [&str; 0] = [];
pub const UUID: &str = "0198f2c4-7a1b-7c3d-8e4f-0123456789ab";

pub fn session_id(id: &str) -> SessionId {
    SessionId::new(id).unwrap()
}

pub fn fresh() -> LaunchRequest {
    LaunchRequest::new("work", SessionPlan::Fresh { session_id: None })
}

pub fn fresh_with(id: &str) -> LaunchRequest {
    let session_id = Some(session_id(id));
    LaunchRequest::new("work", SessionPlan::Fresh { session_id })
}

pub fn resume(id: &str) -> LaunchRequest {
    let session_id = session_id(id);
    LaunchRequest::new("work", SessionPlan::Resume { session_id })
}

pub fn with_texts(mut request: LaunchRequest, system: &str, prompt: &str) -> LaunchRequest {
    request.system_prompt = Some(system.to_owned());
    request.first_prompt = Some(prompt.to_owned());
    request
}

pub fn arguments(adapter: &dyn AgentAdapter, request: &LaunchRequest) -> Vec<String> {
    adapter.launch_arguments(request).unwrap()
}

pub fn is_unsupported(adapter: &dyn AgentAdapter, request: &LaunchRequest) -> bool {
    matches!(
        adapter.launch_arguments(request),
        Err(AgentError::Unsupported { .. })
    )
}

/// The writes for an intent as `(wait in milliseconds, text)`.
pub fn writes(
    adapter: &dyn AgentAdapter,
    intent: AgentIntent<'_>,
    paste_mode: PasteMode,
) -> Vec<(u128, String)> {
    let input = adapter.input_for(intent, paste_mode).unwrap();
    input
        .into_writes()
        .into_iter()
        .map(|write| {
            let text = String::from_utf8(write.bytes).unwrap();
            (write.settle.as_millis(), text)
        })
        .collect()
}

/// Checks one row of keys: what submits, what sends a prompt, and the writes
/// that start a new conversation.
pub fn assert_keys(
    adapter: &dyn AgentAdapter,
    submit: &str,
    send_prompt: &str,
    new_session: &[(u128, &str)],
) {
    let owned = |writes: &[(u128, &str)]| -> Vec<(u128, String)> {
        writes
            .iter()
            .map(|(settle, text)| (*settle, (*text).to_owned()))
            .collect()
    };
    let bracketed = |intent| writes(adapter, intent, PasteMode::Bracketed);
    let typed = |intent| writes(adapter, intent, PasteMode::Typed);
    let command = AgentIntent::RunCommand {
        name: "/review",
        text: "a\nb",
    };
    let bare_command = AgentIntent::RunCommand {
        name: "/review",
        text: " ",
    };

    assert_eq!(bracketed(AgentIntent::Submit), owned(&[(0, submit)]));
    assert_eq!(
        bracketed(AgentIntent::SendPrompt("a\nb")),
        owned(&[(0, "\x1b[200~a\rb\x1b[201~"), (400, send_prompt)])
    );
    assert_eq!(
        typed(AgentIntent::SendPrompt("a\nb")),
        owned(&[(0, "a\nb"), (400, send_prompt)])
    );
    assert_eq!(
        bracketed(command),
        owned(&[
            (0, "/review "),
            (400, "\x1b[200~a\rb\x1b[201~"),
            (400, send_prompt)
        ])
    );
    assert_eq!(
        typed(bare_command),
        owned(&[(0, "/review"), (400, send_prompt)])
    );
    assert_eq!(bracketed(AgentIntent::StartNewSession), owned(new_session));
}
```

Create `crates/avandar-tui-agent/src/adapters/claude_code.rs`:

```rust
//! Claude Code. Last checked against version 2.1.358, from `claude --help`
//! and its list of keys.

#[cfg(test)]
mod tests {
    use super::super::test_support::{
        NOTHING, UUID, arguments, assert_keys, fresh, fresh_with, is_unsupported, resume,
        with_texts,
    };
    use super::*;

    const ADAPTER: ClaudeCodeAdapter = ClaudeCodeAdapter::new();

    #[test]
    fn the_arguments_come_in_order_with_the_prompt_last() {
        assert_eq!(arguments(&ADAPTER, &fresh()), NOTHING);
        assert_eq!(
            arguments(&ADAPTER, &with_texts(fresh_with(UUID), "be brief", "-look")),
            [
                "--append-system-prompt",
                "be brief",
                "--session-id",
                UUID,
                "--",
                "-look"
            ]
        );
        assert_eq!(arguments(&ADAPTER, &resume(UUID)), ["--resume", UUID]);
    }

    #[test]
    fn a_new_id_must_be_a_uuid() {
        assert!(is_unsupported(&ADAPTER, &fresh_with("my-session")));
        assert_eq!(
            arguments(&ADAPTER, &resume("my-session")),
            ["--resume", "my-session"]
        );
        assert!(ADAPTER.accepts_session_id());
    }

    #[test]
    fn enter_submits_and_sends() {
        assert_keys(&ADAPTER, "\r", "\r", &[(0, "/new\r")]);
    }

    #[test]
    fn its_configuration_directory_reaches_it() {
        assert_eq!(ADAPTER.environment().names, ["CLAUDE_CONFIG_DIR"]);
        assert_eq!(ADAPTER.environment().prefixes, NOTHING);
    }

    #[test]
    fn a_refusal_is_known_wherever_the_terminal_broke_the_line() {
        for output in [
            "No conversation found with session ID: 0198f2c4",
            "No conversation found with ses\nsion ID: 0198f2c4",
            "session to branch off\n a copy instead.",
        ] {
            assert!(ADAPTER.is_resume_refusal(output), "{output}");
        }
        for output in ["", "Invalid API key", "No conversation found to continue"] {
            assert!(!ADAPTER.is_resume_refusal(output), "{output}");
        }
    }
}
```

Create `crates/avandar-tui-agent/src/adapters/codex.rs`:

```rust
//! Codex. Last checked against version 0.180.0, from `codex --help`,
//! `codex resume --help`, and the default keymap in its source.

#[cfg(test)]
mod tests {
    use super::super::test_support::{
        NOTHING, UUID, arguments, assert_keys, fresh, fresh_with, resume, with_texts,
    };
    use super::*;

    const ADAPTER: CodexAdapter = CodexAdapter::new();

    #[test]
    fn the_arguments_come_in_order_with_the_prompt_last() {
        assert_eq!(arguments(&ADAPTER, &fresh()), NOTHING);
        assert_eq!(
            arguments(
                &ADAPTER,
                &with_texts(resume(UUID), "say \"hi\"\nnow", "look")
            ),
            [
                "-c",
                "developer_instructions=\"say \\\"hi\\\"\\nnow\"",
                "resume",
                UUID,
                "--",
                "look"
            ]
        );
    }

    #[test]
    fn it_ignores_an_id_for_a_new_session() {
        assert_eq!(arguments(&ADAPTER, &fresh_with(UUID)), NOTHING);
        assert!(!ADAPTER.accepts_session_id());
    }

    #[test]
    fn enter_submits_and_tab_sends() {
        assert_keys(&ADAPTER, "\r", "\t", &[(0, "/new\t")]);
    }

    #[test]
    fn its_home_directory_reaches_it() {
        assert_eq!(ADAPTER.environment().names, ["CODEX_HOME"]);
        assert_eq!(ADAPTER.environment().prefixes, NOTHING);
    }

    #[test]
    fn a_missing_session_is_a_refusal() {
        assert!(ADAPTER.is_resume_refusal("No saved session\nfound with ID 0198f2c4. Run"));
        assert!(!ADAPTER.is_resume_refusal("Not logged in"));
    }

    #[test]
    fn a_toml_string_stays_on_one_line_and_hides_every_control_character() {
        assert_eq!(quote_for_toml("plain é 漢字"), "\"plain é 漢字\"");
        assert_eq!(
            quote_for_toml("say \"a\\b\"\r\n\tnow\u{1}\u{7f}"),
            r#""say \"a\\b\"\r\n\tnow\u0001\u007F""#
        );
    }
}
```

In `crates/avandar-tui-agent/src/lib.rs`, replace:

```rust

mod error;
```

with:

```rust

mod adapter;
mod adapters;
mod error;
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p avandar-tui-agent --all-features`

Expected: FAIL, `use of undeclared type ClaudeCodeAdapter`, `CodexAdapter` and
`AgentIntent`.

- [ ] **Step 3: Write the trait, the shared composer and the two adapters**

The composer has the writes for each intent once. An adapter only names its
keys.

In `crates/avandar-tui-agent/src/adapter.rs`, replace:

```rust
//! What this crate needs to know about one agent.
```

with:

```rust
//! What this crate needs to know about one agent.

use std::fmt;

use crate::{AgentError, InputSequence, LaunchRequest, PasteMode};

/// What the app wants done in the agent's composer. `Debug` shows which one
/// and how long its text is, never the text.
#[derive(Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum AgentIntent<'a> {
    /// Put text in the composer and leave it there.
    TypeText(&'a str),
    /// Submit what the composer holds, even while a turn is running.
    Submit,
    /// Send text as a turn of its own: now when the agent is idle, otherwise
    /// after the turn that is running.
    SendPrompt(&'a str),
    /// Run one of the agent's commands, such as `/review`, with text after
    /// it. The name is typed as keys, so the agent sees a command and not a
    /// paste.
    RunCommand {
        /// The command, with its leading sign.
        name: &'a str,
        /// What follows it. May be empty.
        text: &'a str,
    },
    /// Leave this conversation and start an empty one.
    StartNewSession,
}

impl fmt::Debug for AgentIntent<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut show_length = |name: &str, text: &str| {
            formatter
                .debug_struct(name)
                .field("text_length", &text.len())
                .finish()
        };
        match self {
            Self::TypeText(text) => show_length("TypeText", text),
            Self::SendPrompt(text) => show_length("SendPrompt", text),
            Self::Submit => formatter.write_str("Submit"),
            Self::StartNewSession => formatter.write_str("StartNewSession"),
            Self::RunCommand { name, text } => formatter
                .debug_struct("RunCommand")
                .field("name_length", &name.len())
                .field("text_length", &text.len())
                .finish(),
        }
    }
}

/// How the end of a turn can be noticed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum CompletionSignal {
    /// The agent runs a hook or plugin that the app installs.
    Hook,
    /// Only the process ending says so.
    ProcessExit,
}

/// The variables one agent reads. The default is none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct AgentEnvironment {
    /// Exact names.
    pub names: &'static [&'static str],
    /// Prefixes.
    pub prefixes: &'static [&'static str],
}

impl AgentEnvironment {
    /// These names and prefixes.
    #[must_use]
    pub const fn new(names: &'static [&'static str], prefixes: &'static [&'static str]) -> Self {
        Self { names, prefixes }
    }
}

/// What this crate needs to know about one agent. Object safe, and open: an
/// app may implement it for an agent of its own.
pub trait AgentAdapter: Send + Sync {
    /// A stable key for storage and lookup, such as `"codex"`. Never changes.
    fn key(&self) -> &str;

    /// The name for people, such as `"Codex"`.
    fn label(&self) -> &str;

    /// The command used when none is configured. It asks for permission as the
    /// agent does by default.
    fn default_command(&self) -> &str;

    /// The program name [`inspect_command`](crate::inspect_command) compares
    /// with.
    fn program_name(&self) -> &str;

    /// Every flag [`AgentAdapter::launch_arguments`] can add, and the other
    /// names the agent has for them.
    fn owned_flags(&self) -> &[&str];

    /// The variables the agent reads.
    fn environment(&self) -> AgentEnvironment {
        AgentEnvironment::default()
    }

    /// Whether a fresh conversation can be given an id.
    fn accepts_session_id(&self) -> bool;

    /// The arguments for this request, unquoted, prompt last.
    ///
    /// # Errors
    ///
    /// [`AgentError::Unsupported`] when the agent has no way to do it.
    fn launch_arguments(&self, request: &LaunchRequest) -> Result<Vec<String>, AgentError>;

    /// The input for an intent.
    ///
    /// # Errors
    ///
    /// [`AgentError::EmptyText`] when the intent needs text and has none left
    /// after cleaning. [`AgentError::Unsupported`] when the agent cannot do it.
    fn input_for(
        &self,
        intent: AgentIntent<'_>,
        paste_mode: PasteMode,
    ) -> Result<InputSequence, AgentError>;

    /// How the end of a turn is noticed.
    fn completion_signal(&self) -> CompletionSignal;

    /// Whether the last output of an ended process says it refused to resume.
    /// Only wording known to mean that counts. The default is `false`.
    fn is_resume_refusal(&self, final_output: &str) -> bool {
        let _ = final_output;
        false
    }
}
```

In `crates/avandar-tui-agent/src/adapters/mod.rs`, replace:

```rust
#[cfg(test)]
mod test_support;
```

with:

```rust
mod composer;
#[cfg(test)]
mod test_support;

pub use claude_code::ClaudeCodeAdapter;
pub use codex::CodexAdapter;

/// Whether `output` holds `wording`. White space does not count, because a
/// terminal breaks a long line wherever its width ends.
fn has_wording(output: &str, wording: &str) -> bool {
    let without_space = |text: &str| -> String { text.split_whitespace().collect() };
    without_space(output).contains(&without_space(wording))
}
```

Create `crates/avandar-tui-agent/src/adapters/composer.rs`:

```rust
//! From an intent to writes, for agents that differ only in their keys.

use std::time::Duration;

use crate::input::is_blank_text;
use crate::{AgentError, AgentIntent, InputSequence, PasteMode};

pub const ENTER: &[u8] = b"\r";
pub const TAB: &[u8] = b"\t";

/// The keys of one agent's composer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComposerKeys {
    /// Submits what the composer holds.
    pub submit: &'static [u8],
    /// Sends the composer as a turn of its own, after a running one.
    pub send_prompt: &'static [u8],
    /// Starts an empty conversation. Each write after the first waits.
    pub start_new_session: &'static [&'static [u8]],
    /// How long the agent gets between text and the key that acts on it.
    pub submit_settle: Duration,
}

impl ComposerKeys {
    /// The writes for `intent`.
    pub fn input_for(
        &self,
        intent: AgentIntent<'_>,
        paste_mode: PasteMode,
    ) -> Result<InputSequence, AgentError> {
        match intent {
            AgentIntent::TypeText(text) => to_text_input(text, paste_mode),
            AgentIntent::Submit => Ok(InputSequence::from_keys(self.submit)),
            AgentIntent::SendPrompt(text) => {
                let text_input = to_text_input(text, paste_mode)?;
                Ok(text_input.then_key(self.send_prompt, self.submit_settle))
            }
            AgentIntent::RunCommand { name, text } => self.command_input(name, text, paste_mode),
            AgentIntent::StartNewSession => Ok(self.new_session_input()),
        }
    }

    fn new_session_input(&self) -> InputSequence {
        let mut input = InputSequence::default();
        for keys in self.start_new_session {
            let settle = if input.is_empty() {
                Duration::ZERO
            } else {
                self.submit_settle
            };
            input = input.then_key(*keys, settle);
        }
        input
    }

    /// The name goes out as keys. The agent opens its command menu for it,
    /// which needs the same wait as a paste.
    fn command_input(
        &self,
        name: &str,
        text: &str,
        paste_mode: PasteMode,
    ) -> Result<InputSequence, AgentError> {
        let is_bad = |character: char| character.is_whitespace() || character.is_control();
        if name.is_empty() || name.contains(is_bad) {
            return Err(AgentError::Unsupported {
                what: "a command name that is empty or holds white space or control characters",
            });
        }
        let input = if is_blank_text(text) {
            InputSequence::from_keys(name)
        } else {
            InputSequence::from_keys(format!("{name} ")).then(
                InputSequence::from_text(text, paste_mode),
                self.submit_settle,
            )
        };
        Ok(input.then_key(self.send_prompt, self.submit_settle))
    }
}

fn to_text_input(text: &str, paste_mode: PasteMode) -> Result<InputSequence, AgentError> {
    if is_blank_text(text) {
        return Err(AgentError::EmptyText);
    }
    Ok(InputSequence::from_text(text, paste_mode))
}
```

In `crates/avandar-tui-agent/src/adapters/claude_code.rs`, replace:

```rust
//! and its list of keys.
```

with:

```rust
//! and its list of keys.

use std::time::Duration;

use super::composer::{ComposerKeys, ENTER};
use super::has_wording;
use crate::{
    AgentAdapter, AgentEnvironment, AgentError, AgentIntent, CompletionSignal,
    DEFAULT_SUBMIT_SETTLE, InputSequence, LaunchRequest, PasteMode, SessionPlan,
};

/// What it prints when a session is not there, and what it adds when the
/// session is open as a background session.
const REFUSALS: [&str; 2] = [
    "No conversation found with session ID",
    "session to branch off a copy",
];

/// Claude Code.
///
/// It refuses to start a conversation with an id that is not a UUID, so such
/// an id is [`AgentError::Unsupported`]. A prompt that arrives while it works
/// is read between two steps of the running turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaudeCodeAdapter {
    submit_settle: Duration,
}

impl ClaudeCodeAdapter {
    /// The adapter with [`DEFAULT_SUBMIT_SETTLE`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            submit_settle: DEFAULT_SUBMIT_SETTLE,
        }
    }

    /// The same adapter with another wait before the key that submits.
    #[must_use]
    pub const fn with_submit_settle(mut self, submit_settle: Duration) -> Self {
        self.submit_settle = submit_settle;
        self
    }

    const fn composer_keys(&self) -> ComposerKeys {
        ComposerKeys {
            submit: ENTER,
            send_prompt: ENTER,
            start_new_session: &[b"/new\r"],
            submit_settle: self.submit_settle,
        }
    }
}

impl Default for ClaudeCodeAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl AgentAdapter for ClaudeCodeAdapter {
    fn key(&self) -> &'static str {
        "claude"
    }

    fn label(&self) -> &'static str {
        "Claude Code"
    }

    fn default_command(&self) -> &'static str {
        "claude"
    }

    fn program_name(&self) -> &'static str {
        "claude"
    }

    fn owned_flags(&self) -> &[&str] {
        &["--append-system-prompt", "--session-id", "--resume", "-r"]
    }

    fn environment(&self) -> AgentEnvironment {
        AgentEnvironment::new(&["CLAUDE_CONFIG_DIR"], &[])
    }

    fn accepts_session_id(&self) -> bool {
        true
    }

    fn launch_arguments(&self, request: &LaunchRequest) -> Result<Vec<String>, AgentError> {
        let mut arguments = Vec::new();
        if let Some(text) = request.system_prompt_text() {
            arguments.extend(["--append-system-prompt".to_owned(), text.to_owned()]);
        }
        match &request.session {
            SessionPlan::Fresh { session_id: None } => {}
            SessionPlan::Fresh {
                session_id: Some(session_id),
            } => {
                if !session_id.is_uuid() {
                    return Err(AgentError::Unsupported {
                        what: "a Claude Code session id that is not a UUID",
                    });
                }
                arguments.extend(["--session-id".to_owned(), session_id.as_str().to_owned()]);
            }
            SessionPlan::Resume { session_id } => {
                arguments.extend(["--resume".to_owned(), session_id.as_str().to_owned()]);
            }
        }
        if let Some(prompt) = request.first_prompt_text() {
            arguments.extend(["--".to_owned(), prompt.to_owned()]);
        }
        Ok(arguments)
    }

    fn input_for(
        &self,
        intent: AgentIntent<'_>,
        paste_mode: PasteMode,
    ) -> Result<InputSequence, AgentError> {
        self.composer_keys().input_for(intent, paste_mode)
    }

    fn completion_signal(&self) -> CompletionSignal {
        CompletionSignal::Hook
    }

    fn is_resume_refusal(&self, final_output: &str) -> bool {
        REFUSALS
            .iter()
            .any(|refusal| has_wording(final_output, refusal))
    }
}
```

In `crates/avandar-tui-agent/src/adapters/codex.rs`, replace:

```rust
//! `codex resume --help`, and the default keymap in its source.
```

with:

```rust
//! `codex resume --help`, and the default keymap in its source.

use std::{fmt::Write as _, time::Duration};

use super::composer::{ComposerKeys, ENTER, TAB};
use super::has_wording;
use crate::{
    AgentAdapter, AgentEnvironment, AgentError, AgentIntent, CompletionSignal,
    DEFAULT_SUBMIT_SETTLE, InputSequence, LaunchRequest, PasteMode, SessionPlan,
};

/// What it prints when a session is not there.
const REFUSAL: &str = "No saved session found with ID";

/// Codex.
///
/// It picks its own session id and offers no way to choose one, so a fresh
/// launch has no `session_id` in its spec. Enter steers a running turn, and
/// Tab queues a prompt behind it, so a prompt is sent with Tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexAdapter {
    submit_settle: Duration,
}

impl CodexAdapter {
    /// The adapter with [`DEFAULT_SUBMIT_SETTLE`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            submit_settle: DEFAULT_SUBMIT_SETTLE,
        }
    }

    /// The same adapter with another wait before the key that submits.
    #[must_use]
    pub const fn with_submit_settle(mut self, submit_settle: Duration) -> Self {
        self.submit_settle = submit_settle;
        self
    }

    const fn composer_keys(&self) -> ComposerKeys {
        ComposerKeys {
            submit: ENTER,
            send_prompt: TAB,
            start_new_session: &[b"/new\t"],
            submit_settle: self.submit_settle,
        }
    }
}

impl Default for CodexAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl AgentAdapter for CodexAdapter {
    fn key(&self) -> &'static str {
        "codex"
    }

    fn label(&self) -> &'static str {
        "Codex"
    }

    fn default_command(&self) -> &'static str {
        "codex"
    }

    fn program_name(&self) -> &'static str {
        "codex"
    }

    fn owned_flags(&self) -> &[&str] {
        &["-c", "--config", "resume"]
    }

    fn environment(&self) -> AgentEnvironment {
        AgentEnvironment::new(&["CODEX_HOME"], &[])
    }

    fn accepts_session_id(&self) -> bool {
        false
    }

    fn launch_arguments(&self, request: &LaunchRequest) -> Result<Vec<String>, AgentError> {
        let mut arguments = Vec::new();
        if let Some(text) = request.system_prompt_text() {
            let setting = format!("developer_instructions={}", quote_for_toml(text));
            arguments.extend(["-c".to_owned(), setting]);
        }
        if let SessionPlan::Resume { session_id } = &request.session {
            arguments.extend(["resume".to_owned(), session_id.as_str().to_owned()]);
        }
        if let Some(prompt) = request.first_prompt_text() {
            arguments.extend(["--".to_owned(), prompt.to_owned()]);
        }
        Ok(arguments)
    }

    fn input_for(
        &self,
        intent: AgentIntent<'_>,
        paste_mode: PasteMode,
    ) -> Result<InputSequence, AgentError> {
        self.composer_keys().input_for(intent, paste_mode)
    }

    fn completion_signal(&self) -> CompletionSignal {
        CompletionSignal::Hook
    }

    fn is_resume_refusal(&self, final_output: &str) -> bool {
        has_wording(final_output, REFUSAL)
    }
}

/// `text` as a basic TOML string on one line.
fn quote_for_toml(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for character in text.chars() {
        match character {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            '\t' => quoted.push_str("\\t"),
            other if other.is_ascii_control() => {
                // Writing to a `String` cannot fail.
                let _ = write!(quoted, "\\u{:04X}", u32::from(other));
            }
            other => quoted.push(other),
        }
    }
    quoted.push('"');
    quoted
}
```

In `crates/avandar-tui-agent/src/lib.rs`, replace:

```rust

pub use error::{AgentError, TransportAction};
```

with:

```rust

pub use adapter::{AgentAdapter, AgentEnvironment, AgentIntent, CompletionSignal};
pub use adapters::{ClaudeCodeAdapter, CodexAdapter};
pub use error::{AgentError, TransportAction};
```

- [ ] **Step 4: Run the tests**

Run: `cargo test -p avandar-tui-agent --all-features`

Expected: PASS, 47 tests in the crate.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-agent
git commit -m "feat(agent): add the adapter trait with Claude Code and Codex"
```

### Task 8: OpenCode, pi, and what holds for all four

**Files:**

- Create: `crates/avandar-tui-agent/src/adapters/opencode.rs`,
  `src/adapters/pi.rs`, `src/adapters/tests.rs`
- Change: `crates/avandar-tui-agent/src/adapters/mod.rs`, `src/lib.rs`

- [ ] **Step 1: Write the failing tests**

`tests.rs` builds every launch of every adapter and fails when one of them has a
flag that skips a permission prompt.

In `crates/avandar-tui-agent/src/adapters/mod.rs`, replace:

```rust
#[cfg(test)]
mod test_support;
```

with:

```rust
mod opencode;
mod pi;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-agent/src/adapters/opencode.rs`:

```rust
//! OpenCode. Last checked against version 1.19.6, from `opencode --help`,
//! `opencode session list --help`, and the default keys in its source.

#[cfg(test)]
mod tests {
    use super::super::test_support::{
        NOTHING, arguments, assert_keys, fresh, fresh_with, is_unsupported, resume, with_texts,
    };
    use super::*;

    const ADAPTER: OpenCodeAdapter = OpenCodeAdapter::new();

    fn with_prompt(mut request: LaunchRequest) -> LaunchRequest {
        request.first_prompt = Some("look".to_owned());
        request
    }

    #[test]
    fn a_prompt_and_a_session_are_flags() {
        assert_eq!(arguments(&ADAPTER, &fresh()), NOTHING);
        assert_eq!(
            arguments(&ADAPTER, &with_prompt(fresh())),
            ["--prompt", "look"]
        );
        assert_eq!(
            arguments(&ADAPTER, &resume("ses_1")),
            ["--session", "ses_1"]
        );
    }

    #[test]
    fn it_ignores_an_id_for_a_new_session() {
        assert_eq!(arguments(&ADAPTER, &fresh_with("ses_1")), NOTHING);
        assert!(!ADAPTER.accepts_session_id());
    }

    #[test]
    fn a_resume_takes_a_prompt_only_with_the_mini_flag() {
        let request = with_prompt(resume("ses_1"));
        let mut in_command = request.clone();
        in_command.command = "opencode --mini".to_owned();
        let mut in_arguments = request.clone();
        in_arguments.extra_arguments = vec!["--mini".to_owned()];

        assert!(is_unsupported(&ADAPTER, &request));
        for request in [in_command, in_arguments] {
            assert_eq!(
                arguments(&ADAPTER, &request),
                ["--session", "ses_1", "--prompt", "look"]
            );
        }
    }

    #[test]
    fn a_system_prompt_is_unsupported() {
        assert!(is_unsupported(
            &ADAPTER,
            &with_texts(fresh(), "be brief", "look")
        ));
    }

    #[test]
    fn enter_submits_and_sends_and_the_new_menu_gets_a_pause() {
        assert_keys(&ADAPTER, "\r", "\r", &[(0, "/new"), (400, "\r")]);
    }

    #[test]
    fn its_variables_and_the_npm_registry_reach_it() {
        assert_eq!(
            ADAPTER.environment().names,
            ["NPM_CONFIG_REGISTRY", "npm_config_registry"]
        );
        assert_eq!(ADAPTER.environment().prefixes, ["OPENCODE_"]);
    }
}
```

Create `crates/avandar-tui-agent/src/adapters/pi.rs`:

```rust
//! pi. Last checked against version 1.12.0, from `pi --help` and the
//! keybindings page of its package.

#[cfg(test)]
mod tests {
    use super::super::test_support::{
        NOTHING, arguments, assert_keys, fresh, fresh_with, is_unsupported, resume, with_texts,
    };
    use super::*;

    const ADAPTER: PiAdapter = PiAdapter::new();

    #[test]
    fn one_flag_starts_and_resumes_a_session() {
        assert_eq!(arguments(&ADAPTER, &fresh()), NOTHING);
        assert_eq!(
            arguments(&ADAPTER, &fresh_with("mine")),
            ["--session-id", "mine"]
        );
        assert_eq!(
            arguments(&ADAPTER, &with_texts(resume("mine"), "be brief", "look")),
            [
                "--append-system-prompt",
                "be brief",
                "--session-id",
                "mine",
                "--",
                "look"
            ]
        );
        assert!(ADAPTER.accepts_session_id());
    }

    #[test]
    fn a_prompt_that_pi_would_read_as_a_file_is_unsupported() {
        assert!(is_unsupported(
            &ADAPTER,
            &with_texts(fresh(), "be brief", "@notes.md")
        ));
    }

    #[test]
    fn alt_enter_sends_and_control_q_does_on_windows() {
        let on_windows = ADAPTER.with_windows_keys();
        let elsewhere = PiAdapter {
            has_windows_keys: false,
            ..ADAPTER
        };

        assert_keys(&elsewhere, "\r", "\x1b[13;3u", &[(0, "/new\r")]);
        assert_keys(&on_windows, "\r", "\x11", &[(0, "/new\r")]);
        assert_eq!(ADAPTER == on_windows, cfg!(windows));
    }

    #[test]
    fn its_directories_reach_it() {
        assert_eq!(
            ADAPTER.environment().names,
            ["PI_CODING_AGENT_DIR", "PI_CODING_AGENT_SESSION_DIR"]
        );
        assert_eq!(ADAPTER.environment().prefixes, NOTHING);
    }

    #[test]
    fn it_never_refuses_to_resume() {
        assert!(!ADAPTER.is_resume_refusal("No conversation found with session ID"));
    }
}
```

Create `crates/avandar-tui-agent/src/adapters/tests.rs`:

```rust
//! What holds for every reference adapter. Each one's own flags and keys are
//! tested beside it.

use std::time::Duration;

use super::test_support::{NOTHING, UUID, fresh, fresh_with, resume, with_texts, writes};
use super::{ClaudeCodeAdapter, CodexAdapter, OpenCodeAdapter, PiAdapter, reference_adapters};
use crate::{AgentAdapter, AgentError, AgentIntent, CompletionSignal, LaunchRequest, PasteMode};

/// Flags that skip or change an agent's permission prompts.
const PERMISSION_FLAGS: [&str; 14] = [
    "--dangerously-skip-permissions",
    "--allow-dangerously-skip-permissions",
    "--permission-mode",
    "--permission-prompts",
    "--dangerously-bypass-approvals-and-sandbox",
    "--dangerously-bypass-hook-trust",
    "--approve-for-me",
    "--ask-for-approval",
    "-a",
    "--sandbox",
    "-s",
    "--approve",
    "--no-approve",
    "--auto",
];

/// Every session plan, each with no text, one text and both.
fn every_request() -> Vec<LaunchRequest> {
    [fresh(), fresh_with(UUID), resume(UUID)]
        .into_iter()
        .flat_map(|request| {
            let mut only_prompt = request.clone();
            only_prompt.first_prompt = Some("look".to_owned());
            let mut only_system = request.clone();
            only_system.system_prompt = Some("be brief".to_owned());
            let mut mini = only_prompt.clone();
            mini.extra_arguments = vec!["--mini".to_owned()];
            let both = with_texts(request.clone(), "be brief", "look");
            [request, only_prompt, only_system, mini, both]
        })
        .collect()
}

/// Every flag an adapter returns for any of those requests.
fn every_flag(adapter: &dyn AgentAdapter) -> Vec<String> {
    every_request()
        .iter()
        .filter_map(|request| adapter.launch_arguments(request).ok())
        .flatten()
        .filter(|argument| argument.starts_with('-') && argument != "--")
        .collect()
}

#[test]
fn the_order_and_the_keys_are_fixed() {
    let adapters = reference_adapters();
    let keys: Vec<&str> = adapters.iter().map(|adapter| adapter.key()).collect();
    let labels: Vec<&str> = adapters.iter().map(|adapter| adapter.label()).collect();

    assert_eq!(keys, ["claude", "codex", "opencode", "pi"]);
    assert_eq!(labels, ["Claude Code", "Codex", "OpenCode", "pi"]);
    for adapter in &adapters {
        assert_eq!(adapter.default_command(), adapter.key());
        assert_eq!(adapter.program_name(), adapter.key());
        assert_eq!(adapter.completion_signal(), CompletionSignal::Hook);
    }
}

#[test]
fn no_adapter_ever_skips_a_permission_prompt() {
    for adapter in reference_adapters() {
        for flag in every_flag(adapter.as_ref()) {
            assert!(
                !PERMISSION_FLAGS.contains(&flag.as_str()),
                "{} adds {flag}",
                adapter.key()
            );
        }
        let default_command = adapter.default_command();
        assert!(!default_command.contains(' '), "{default_command}");
    }
}

#[test]
fn every_added_flag_is_an_owned_one() {
    for adapter in reference_adapters() {
        let flags = every_flag(adapter.as_ref());

        assert!(!flags.is_empty(), "{}", adapter.key());
        for flag in flags {
            assert!(
                adapter.owned_flags().contains(&flag.as_str()),
                "{} adds {flag}",
                adapter.key()
            );
        }
    }
}

#[test]
fn blank_texts_add_nothing() {
    for adapter in reference_adapters() {
        let blank = with_texts(fresh(), " \n", "\t ");

        assert_eq!(adapter.launch_arguments(&blank).unwrap(), NOTHING);
    }
}

#[test]
fn blank_text_is_never_submitted() {
    for adapter in reference_adapters() {
        for text in ["", "  \n", "\x1b\x07"] {
            for intent in [AgentIntent::SendPrompt(text), AgentIntent::TypeText(text)] {
                let result = adapter.input_for(intent, PasteMode::Bracketed);

                assert!(matches!(result, Err(AgentError::EmptyText)));
            }
        }
    }
}

#[test]
fn typing_text_presses_no_key_after_it() {
    for adapter in reference_adapters() {
        let typed = writes(
            adapter.as_ref(),
            AgentIntent::TypeText("ask"),
            PasteMode::Typed,
        );

        assert_eq!(typed, [(0, "ask".to_owned())]);
    }
}

#[test]
fn a_command_name_is_one_word() {
    for name in ["", "/a b", "/a\r", "/a\u{1b}"] {
        let intent = AgentIntent::RunCommand { name, text: "" };
        let result = ClaudeCodeAdapter::new().input_for(intent, PasteMode::Bracketed);

        assert!(
            matches!(result, Err(AgentError::Unsupported { .. })),
            "{name:?}"
        );
    }
}

#[test]
fn the_wait_before_the_key_can_be_changed() {
    let settle = Duration::from_millis(900);
    let adapters: [&dyn AgentAdapter; 4] = [
        &ClaudeCodeAdapter::default().with_submit_settle(settle),
        &CodexAdapter::default().with_submit_settle(settle),
        &OpenCodeAdapter::default().with_submit_settle(settle),
        &PiAdapter::default().with_submit_settle(settle),
    ];
    for adapter in adapters {
        let prompt = writes(adapter, AgentIntent::SendPrompt("ask"), PasteMode::Typed);

        assert_eq!(prompt[1].0, 900, "{}", adapter.key());
    }
}
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p avandar-tui-agent --all-features`

Expected: FAIL, `unresolved imports super::OpenCodeAdapter, super::PiAdapter,
super::reference_adapters`.

- [ ] **Step 3: Write both adapters and the list of the four**

In `crates/avandar-tui-agent/src/adapters/opencode.rs`, replace:

```rust
//! `opencode session list --help`, and the default keys in its source.
```

with:

```rust
//! `opencode session list --help`, and the default keys in its source.

use std::time::Duration;

use super::composer::{ComposerKeys, ENTER};
use crate::{
    AgentAdapter, AgentEnvironment, AgentError, AgentIntent, CompletionSignal,
    DEFAULT_SUBMIT_SETTLE, InputSequence, LaunchRequest, PasteMode, SessionPlan,
};

/// The flag that makes a prompt work together with a session.
const MINI_FLAG: &str = "--mini";

/// OpenCode.
///
/// It takes a system prompt only through an agent in its configuration, which
/// belongs to the app, so a request with one is [`AgentError::Unsupported`].
/// So is a resume with a first prompt, unless the command or the extra
/// arguments have `--mini`: other modes are not known to use both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenCodeAdapter {
    submit_settle: Duration,
}

impl OpenCodeAdapter {
    /// The adapter with [`DEFAULT_SUBMIT_SETTLE`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            submit_settle: DEFAULT_SUBMIT_SETTLE,
        }
    }

    /// The same adapter with another wait before the key that submits.
    #[must_use]
    pub const fn with_submit_settle(mut self, submit_settle: Duration) -> Self {
        self.submit_settle = submit_settle;
        self
    }

    /// `/new` opens a menu, and the key must wait until it is there.
    const fn composer_keys(&self) -> ComposerKeys {
        ComposerKeys {
            submit: ENTER,
            send_prompt: ENTER,
            start_new_session: &[b"/new", ENTER],
            submit_settle: self.submit_settle,
        }
    }
}

impl Default for OpenCodeAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl AgentAdapter for OpenCodeAdapter {
    fn key(&self) -> &'static str {
        "opencode"
    }

    fn label(&self) -> &'static str {
        "OpenCode"
    }

    fn default_command(&self) -> &'static str {
        "opencode"
    }

    fn program_name(&self) -> &'static str {
        "opencode"
    }

    fn owned_flags(&self) -> &[&str] {
        &["--session", "-s", "--prompt"]
    }

    fn environment(&self) -> AgentEnvironment {
        AgentEnvironment::new(
            &["NPM_CONFIG_REGISTRY", "npm_config_registry"],
            &["OPENCODE_"],
        )
    }

    fn accepts_session_id(&self) -> bool {
        false
    }

    fn launch_arguments(&self, request: &LaunchRequest) -> Result<Vec<String>, AgentError> {
        if request.system_prompt_text().is_some() {
            return Err(AgentError::Unsupported {
                what: "a system prompt for OpenCode, which takes one only from its configuration",
            });
        }
        let mut arguments = Vec::new();
        let first_prompt = request.first_prompt_text();
        if let SessionPlan::Resume { session_id } = &request.session {
            if first_prompt.is_some() && !has_mini_flag(request) {
                return Err(AgentError::Unsupported {
                    what: "a first prompt in a resumed OpenCode session without --mini",
                });
            }
            arguments.extend(["--session".to_owned(), session_id.as_str().to_owned()]);
        }
        if let Some(prompt) = first_prompt {
            arguments.extend(["--prompt".to_owned(), prompt.to_owned()]);
        }
        Ok(arguments)
    }

    fn input_for(
        &self,
        intent: AgentIntent<'_>,
        paste_mode: PasteMode,
    ) -> Result<InputSequence, AgentError> {
        self.composer_keys().input_for(intent, paste_mode)
    }

    fn completion_signal(&self) -> CompletionSignal {
        CompletionSignal::Hook
    }
}

fn has_mini_flag(request: &LaunchRequest) -> bool {
    let is_mini = |word: &str| word == MINI_FLAG;
    request.command.split_whitespace().any(is_mini)
        || request
            .extra_arguments
            .iter()
            .any(|argument| is_mini(argument))
}
```

In `crates/avandar-tui-agent/src/adapters/pi.rs`, replace:

```rust
//! keybindings page of its package.
```

with:

```rust
//! keybindings page of its package.

use std::time::Duration;

use super::composer::{ComposerKeys, ENTER};
use crate::{
    AgentAdapter, AgentEnvironment, AgentError, AgentIntent, CompletionSignal,
    DEFAULT_SUBMIT_SETTLE, InputSequence, LaunchRequest, PasteMode, SessionPlan,
};

/// Alt+Enter as `CSI 13;3u`. pi can read the older `ESC CR` as Shift+Enter.
const ALT_ENTER: &[u8] = b"\x1b[13;3u";
/// Ctrl+Q, the byte `DC1`.
const CONTROL_Q: &[u8] = b"\x11";

/// pi.
///
/// It opens the session with the given id and creates it when it is missing,
/// so one flag starts and resumes, and a resume is never refused. It reads an
/// argument that starts with `@` as a file, so a first prompt like that is
/// [`AgentError::Unsupported`]. Whether to trust a project's files is left to
/// the app: no flag for it is added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PiAdapter {
    submit_settle: Duration,
    has_windows_keys: bool,
}

impl PiAdapter {
    /// The adapter with [`DEFAULT_SUBMIT_SETTLE`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            submit_settle: DEFAULT_SUBMIT_SETTLE,
            has_windows_keys: cfg!(windows),
        }
    }

    /// The same adapter with another wait before the key that submits.
    #[must_use]
    pub const fn with_submit_settle(mut self, submit_settle: Duration) -> Self {
        self.submit_settle = submit_settle;
        self
    }

    /// The same adapter with the keys pi uses on Windows. `new` picks them on
    /// Windows by itself. Meant for a Linux app inside WSL, where pi uses them
    /// too.
    #[must_use]
    pub const fn with_windows_keys(mut self) -> Self {
        self.has_windows_keys = true;
        self
    }

    const fn composer_keys(&self) -> ComposerKeys {
        ComposerKeys {
            submit: ENTER,
            send_prompt: if self.has_windows_keys {
                CONTROL_Q
            } else {
                ALT_ENTER
            },
            start_new_session: &[b"/new\r"],
            submit_settle: self.submit_settle,
        }
    }
}

impl Default for PiAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl AgentAdapter for PiAdapter {
    fn key(&self) -> &'static str {
        "pi"
    }

    fn label(&self) -> &'static str {
        "pi"
    }

    fn default_command(&self) -> &'static str {
        "pi"
    }

    fn program_name(&self) -> &'static str {
        "pi"
    }

    fn owned_flags(&self) -> &[&str] {
        &["--append-system-prompt", "--session-id"]
    }

    fn environment(&self) -> AgentEnvironment {
        AgentEnvironment::new(&["PI_CODING_AGENT_DIR", "PI_CODING_AGENT_SESSION_DIR"], &[])
    }

    fn accepts_session_id(&self) -> bool {
        true
    }

    fn launch_arguments(&self, request: &LaunchRequest) -> Result<Vec<String>, AgentError> {
        let mut arguments = Vec::new();
        if let Some(text) = request.system_prompt_text() {
            arguments.extend(["--append-system-prompt".to_owned(), text.to_owned()]);
        }
        if let SessionPlan::Resume { session_id }
        | SessionPlan::Fresh {
            session_id: Some(session_id),
        } = &request.session
        {
            arguments.extend(["--session-id".to_owned(), session_id.as_str().to_owned()]);
        }
        if let Some(prompt) = request.first_prompt_text() {
            if prompt.starts_with('@') {
                return Err(AgentError::Unsupported {
                    what: "a first prompt for pi that starts with @, which pi reads as a file",
                });
            }
            arguments.extend(["--".to_owned(), prompt.to_owned()]);
        }
        Ok(arguments)
    }

    fn input_for(
        &self,
        intent: AgentIntent<'_>,
        paste_mode: PasteMode,
    ) -> Result<InputSequence, AgentError> {
        self.composer_keys().input_for(intent, paste_mode)
    }

    fn completion_signal(&self) -> CompletionSignal {
        CompletionSignal::Hook
    }
}
```

In `crates/avandar-tui-agent/src/adapters/mod.rs`, replace:

```rust
pub use claude_code::ClaudeCodeAdapter;
pub use codex::CodexAdapter;
```

with:

```rust
use std::sync::Arc;

pub use claude_code::ClaudeCodeAdapter;
pub use codex::CodexAdapter;
pub use opencode::OpenCodeAdapter;
pub use pi::PiAdapter;

use crate::AgentAdapter;

/// The four, in this order: Claude Code, Codex, OpenCode, pi.
#[must_use]
pub fn reference_adapters() -> Vec<Arc<dyn AgentAdapter>> {
    vec![
        Arc::new(ClaudeCodeAdapter::new()),
        Arc::new(CodexAdapter::new()),
        Arc::new(OpenCodeAdapter::new()),
        Arc::new(PiAdapter::new()),
    ]
}
```

In `crates/avandar-tui-agent/src/lib.rs`, replace:

```rust
pub use adapters::{ClaudeCodeAdapter, CodexAdapter};
```

with:

```rust
pub use adapters::{
    ClaudeCodeAdapter, CodexAdapter, OpenCodeAdapter, PiAdapter, reference_adapters,
};
```

- [ ] **Step 4: Run the tests**

Run: `cargo test -p avandar-tui-agent --all-features`

Expected: PASS, 66 tests in the crate.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-agent
git commit -m "feat(agent): add OpenCode and pi, and the list of reference adapters"
```

### Task 9: Is the command a plain call?

**Files:**

- Create: `crates/avandar-tui-agent/src/launch/words.rs`, `src/launch/shape.rs`
- Change: `crates/avandar-tui-agent/src/launch/mod.rs`, `src/lib.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-agent/src/launch/mod.rs`, replace:

```rust
mod spec;
```

with:

```rust
mod shape;
mod spec;
mod words;
```

Create `crates/avandar-tui-agent/src/launch/words.rs`:

```rust
//! Splitting a command into words, for commands that need no shell.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{quote_for_sh, quote_for_user_shell, quote_for_windows};

    fn posix(command: &str) -> Option<Vec<String>> {
        split_words(command, CommandSyntax::Posix)
    }

    fn windows(command: &str) -> Option<Vec<String>> {
        split_words(command, CommandSyntax::Windows)
    }

    fn owned(words: &[&str]) -> Vec<String> {
        words.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn posix_words_follow_sh() {
        assert_eq!(posix(""), Some(owned(&[])));
        assert_eq!(posix("  a \t b "), Some(owned(&["a", "b"])));
        assert_eq!(posix("a'b c'\"d e\"f"), Some(owned(&["ab cd ef"])));
        assert_eq!(posix("'' \"\""), Some(owned(&["", ""])));
        assert_eq!(posix(r"a\ b \\ \$x"), Some(owned(&["a b", r"\", "$x"])));
        assert_eq!(posix(r#""a\"b\\c\d\$e""#), Some(owned(&[r#"a"b\c\d$e"#])));
        assert_eq!(
            posix("'$x `y` ~ # * {a}'"),
            Some(owned(&["$x `y` ~ # * {a}"]))
        );
    }

    #[test]
    fn posix_expansions_operators_and_open_quotes_need_a_shell() {
        for command in [
            "a $x",
            "a \"$x\"",
            "a `b`",
            "a \"`b`\"",
            "a | b",
            "a && b",
            "a; b",
            "a > b",
            "a < b",
            "(a)",
            "~/a",
            "a # b",
            "a *",
            "a ?",
            "a [b]",
            "a {b,c}",
            "! a",
            "a 'b",
            "a \"b",
            "a \\",
            "a\nb",
            "a \u{7}",
        ] {
            assert_eq!(posix(command), None, "{command:?}");
        }
    }

    #[test]
    fn windows_words_follow_the_argument_parser() {
        assert_eq!(
            windows(r"C:\a\b.exe  c\"),
            Some(owned(&[r"C:\a\b.exe", r"c\"]))
        );
        assert_eq!(windows(r#""C:\a b\c" """#), Some(owned(&[r"C:\a b\c", ""])));
        assert_eq!(
            windows(r#"a\"b "c\\" "d\\\"e" "f""g""#),
            Some(owned(&[r#"a"b"#, r"c\", r#"d\"e"#, r#"f"g"#]))
        );
        assert_eq!(
            windows("\"50% ^ & | < >\""),
            Some(owned(&["50% ^ & | < >"]))
        );
        assert_eq!(
            windows("it's $x ~ #"),
            Some(owned(&["it's", "$x", "~", "#"]))
        );
    }

    #[test]
    fn windows_operators_and_open_quotes_need_a_shell() {
        for command in [
            "%A%", "a ^b", "a & b", "a | b", "a < b", "a > b", "a \"b", "a\r\nb",
        ] {
            assert_eq!(windows(command), None, "{command:?}");
        }
    }

    #[test]
    fn quoted_words_come_back_as_they_were() {
        let hard_words = [
            "",
            "two words",
            "it's \"here\"",
            r"a\b\\",
            "$x `y` ~ # * {a} [b] !",
            "50% ^ & | < > ;",
            "漢字",
        ];
        for word in hard_words {
            assert_eq!(posix(&quote_for_sh(word)), Some(owned(&[word])));
            assert_eq!(posix(&quote_for_user_shell(word)), Some(owned(&[word])));
            assert_eq!(windows(&quote_for_windows(word)), Some(owned(&[word])));
        }
    }
}
```

Create `crates/avandar-tui-agent/src/launch/shape.rs`:

```rust
//! What a configured command turns out to be: a plain call of the agent, or
//! something with a wrapper or a shell in between.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ClaudeCodeAdapter, CodexAdapter};

    fn inspect(command: &str, syntax: CommandSyntax) -> CommandShape {
        inspect_command(command, &ClaudeCodeAdapter::new(), syntax)
    }

    fn plain(program: &str, arguments: &[&str]) -> CommandShape {
        CommandShape::Plain {
            program: program.to_owned(),
            arguments: arguments.iter().map(ToString::to_string).collect(),
        }
    }

    const BOTH: [CommandSyntax; 2] = [CommandSyntax::Posix, CommandSyntax::Windows];

    #[test]
    fn the_agents_own_program_with_plain_arguments_is_plain() {
        for syntax in BOTH {
            let shape = inspect("claude --model \"a b\" --verbose", syntax);

            assert_eq!(shape, plain("claude", &["--model", "a b", "--verbose"]));
        }
    }

    #[test]
    fn a_blank_command_is_the_adapters_default() {
        assert_eq!(inspect("  ", CommandSyntax::Posix), plain("claude", &[]));
    }

    #[test]
    fn the_program_is_compared_by_its_file_name() {
        let posix = inspect("/usr/local/bin/claude", CommandSyntax::Posix);
        assert_eq!(posix, plain("/usr/local/bin/claude", &[]));

        for program in [r"C:\npm\claude.cmd", "Claude.EXE", "bin/claude.bat"] {
            let shape = inspect(program, CommandSyntax::Windows);

            assert_eq!(shape, plain(program, &[]), "{program}");
        }
        assert!(matches!(
            inspect("claude.exe", CommandSyntax::Posix),
            CommandShape::Wrapped { .. }
        ));
    }

    #[test]
    fn a_wrapper_a_variable_or_an_owned_flag_is_wrapped() {
        for command in [
            "my-claude",
            "npx claude",
            "DEBUG=1 claude",
            "claude --resume abc",
            "claude --session-id=abc",
            "claude -r",
            "claude --",
        ] {
            for syntax in BOTH {
                let shape = inspect(command, syntax);

                assert!(
                    matches!(shape, CommandShape::Wrapped { .. }),
                    "{command} {syntax:?}"
                );
            }
        }
    }

    #[test]
    fn a_flag_that_only_starts_like_an_owned_one_is_plain() {
        for syntax in BOTH {
            let shape = inspect("claude --resumable", syntax);

            assert_eq!(shape, plain("claude", &["--resumable"]));
        }
    }

    #[test]
    fn a_short_flag_counts_with_its_value_attached() {
        let shape = inspect_command("codex -cx=1", &CodexAdapter::new(), CommandSyntax::Posix);

        assert!(matches!(shape, CommandShape::Wrapped { .. }));
    }

    #[test]
    fn what_only_a_shell_can_run_needs_one() {
        assert_eq!(
            inspect("claude | tee log", CommandSyntax::Posix),
            CommandShape::NeedsShell
        );
        assert_eq!(
            inspect("claude > log", CommandSyntax::Windows),
            CommandShape::NeedsShell
        );
    }

    #[test]
    fn only_a_name_before_an_equals_sign_sets_a_variable() {
        assert!(sets_variable("DEBUG=1"));
        assert!(sets_variable("_a1="));
        for word in ["claude", "=x", "1A=x", "./a=b", "--flag=x"] {
            assert!(!sets_variable(word), "{word}");
        }
    }

    #[test]
    fn debug_shows_which_shape_it_is_and_a_count() {
        let marker = || "MARKER-7f3a".to_owned();
        let plain = CommandShape::Plain {
            program: marker(),
            arguments: vec![marker()],
        };
        let wrapped = CommandShape::Wrapped {
            program: marker(),
            arguments: vec![marker(), marker()],
        };

        assert_eq!(format!("{plain:?}"), "Plain { argument_count: 1, .. }");
        assert_eq!(format!("{wrapped:?}"), "Wrapped { argument_count: 2, .. }");
        assert!(!format!("{plain:#?} {wrapped:#?}").contains("MARKER"));
    }
}
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p avandar-tui-agent --all-features`

Expected: FAIL, `use of undeclared type CommandSyntax` and `CommandShape`.

- [ ] **Step 3: Write the splitter and the check**

In `crates/avandar-tui-agent/src/launch/words.rs`, replace:

```rust
//! Splitting a command into words, for commands that need no shell.
```

with:

```rust
//! Splitting a command into words, for commands that need no shell.

use std::iter::Peekable;
use std::str::Chars;

use super::CommandSyntax;

/// The words of `command`. `None` when it holds anything only a shell can
/// run, a control character, or an open quote.
pub fn split_words(command: &str, syntax: CommandSyntax) -> Option<Vec<String>> {
    if command
        .chars()
        .any(|character| character.is_control() && character != '\t')
    {
        return None;
    }
    match syntax {
        CommandSyntax::Posix => split_posix(command),
        CommandSyntax::Windows => split_windows(command),
    }
}

fn split_posix(command: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut characters = command.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            ' ' | '\t' => words.extend(word.take()),
            '\'' => read_single_quotes(&mut characters, word.get_or_insert_default())?,
            '"' => read_double_quotes(&mut characters, word.get_or_insert_default())?,
            '\\' => word.get_or_insert_default().push(characters.next()?),
            // Expansions, operators, comments, globs, braces and negation.
            '$' | '`' | '|' | '&' | ';' | '<' | '>' | '(' | ')' | '~' | '#' | '*' | '?' | '['
            | ']' | '{' | '}' | '!' => return None,
            other => word.get_or_insert_default().push(other),
        }
    }
    words.extend(word);
    Some(words)
}

fn read_single_quotes(characters: &mut Peekable<Chars<'_>>, word: &mut String) -> Option<()> {
    loop {
        match characters.next()? {
            '\'' => return Some(()),
            other => word.push(other),
        }
    }
}

fn read_double_quotes(characters: &mut Peekable<Chars<'_>>, word: &mut String) -> Option<()> {
    loop {
        match characters.next()? {
            '"' => return Some(()),
            '$' | '`' => return None,
            // A backslash only means something before these. Elsewhere `sh`
            // keeps it.
            '\\' => word.push(
                characters
                    .next_if(|next_character| matches!(next_character, '$' | '`' | '"' | '\\'))
                    .unwrap_or('\\'),
            ),
            other => word.push(other),
        }
    }
}

/// 2n backslashes and a quote are n backslashes and a delimiter. One more
/// backslash makes it a plain quote, and so does a second quote inside a
/// quoted part. Backslashes anywhere else are themselves.
fn split_windows(command: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut is_quoted = false;
    let mut characters = command.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '\\' => read_backslashes(&mut characters, word.get_or_insert_default()),
            '"' if is_quoted && characters.next_if_eq(&'"').is_some() => {
                word.get_or_insert_default().push('"');
            }
            '"' => {
                is_quoted = !is_quoted;
                word.get_or_insert_default();
            }
            ' ' | '\t' if !is_quoted => words.extend(word.take()),
            '%' | '^' | '&' | '|' | '<' | '>' if !is_quoted => return None,
            other => word.get_or_insert_default().push(other),
        }
    }
    words.extend(word);
    (!is_quoted).then_some(words)
}

/// Reads the rest of a run of backslashes, and the quote behind it when the
/// run escapes it.
fn read_backslashes(characters: &mut Peekable<Chars<'_>>, word: &mut String) {
    let mut backslash_count = 1;
    while characters.next_if_eq(&'\\').is_some() {
        backslash_count += 1;
    }
    let is_before_quote = characters.peek() == Some(&'"');
    let kept_count = if is_before_quote {
        backslash_count / 2
    } else {
        backslash_count
    };
    word.extend(std::iter::repeat_n('\\', kept_count));
    if is_before_quote && backslash_count % 2 == 1 {
        characters.next();
        word.push('"');
    }
}
```

In `crates/avandar-tui-agent/src/launch/shape.rs`, replace:

```rust
//! something with a wrapper or a shell in between.
```

with:

```rust
//! something with a wrapper or a shell in between.

use std::fmt;

use super::words::split_words;
use crate::AgentAdapter;

/// Whose rules split a configured command into words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandSyntax {
    /// The words of `sh`.
    Posix,
    /// The words of the Windows argument parser.
    Windows,
}

impl CommandSyntax {
    /// The rules of the platform the program was built for.
    #[must_use]
    pub const fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else {
            Self::Posix
        }
    }
}

/// What a configured command turned out to be.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum CommandShape {
    /// The adapter's own program, with plain arguments and none of the flags
    /// the adapter adds.
    Plain {
        /// The first word.
        program: String,
        /// The others, unquoted.
        arguments: Vec<String>,
    },
    /// Plain words that start another program, set a variable first, or
    /// already hold a flag the adapter adds.
    Wrapped {
        /// The first word.
        program: String,
        /// The others, unquoted.
        arguments: Vec<String>,
    },
    /// Something only a shell can run: an expansion, a pipe, a redirection,
    /// several commands, a control character or an open quote.
    NeedsShell,
}

impl fmt::Debug for CommandShape {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (name, arguments) = match self {
            Self::Plain { arguments, .. } => ("Plain", arguments),
            Self::Wrapped { arguments, .. } => ("Wrapped", arguments),
            Self::NeedsShell => return formatter.write_str("NeedsShell"),
        };
        formatter
            .debug_struct(name)
            .field("argument_count", &arguments.len())
            .finish_non_exhaustive()
    }
}

/// What `command` is to `adapter`. A blank command is the adapter's default.
/// Pure: nothing is run or looked up.
#[must_use]
pub fn inspect_command(
    command: &str,
    adapter: &dyn AgentAdapter,
    syntax: CommandSyntax,
) -> CommandShape {
    let command = or_default(command, adapter);
    let Some((program, arguments)) = split_command(command, syntax) else {
        return CommandShape::NeedsShell;
    };
    let is_own_program = is_program(&program, adapter.program_name(), syntax);
    let has_owned_flag = arguments
        .iter()
        .any(|argument| is_owned_flag(argument, adapter.owned_flags()));
    if is_own_program && !has_owned_flag {
        CommandShape::Plain { program, arguments }
    } else {
        CommandShape::Wrapped { program, arguments }
    }
}

/// `command`, or the adapter's default when it is blank.
pub fn or_default<'a>(command: &'a str, adapter: &'a dyn AgentAdapter) -> &'a str {
    if command.trim().is_empty() {
        adapter.default_command()
    } else {
        command
    }
}

/// The first word and the others. `None` when only a shell can run it.
pub fn split_command(command: &str, syntax: CommandSyntax) -> Option<(String, Vec<String>)> {
    let mut words = split_words(command, syntax)?.into_iter();
    let program = words.next()?;
    Some((program, words.collect()))
}

/// Whether a first word sets a variable for the command behind it, which only
/// a shell reads that way.
pub fn sets_variable(first_word: &str) -> bool {
    first_word.split_once('=').is_some_and(|(name, _)| {
        !name.is_empty()
            && !name.starts_with(|character: char| character.is_ascii_digit())
            && name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    })
}

fn is_program(first_word: &str, program_name: &str, syntax: CommandSyntax) -> bool {
    match syntax {
        CommandSyntax::Posix => first_word.rsplit('/').next() == Some(program_name),
        CommandSyntax::Windows => {
            let file_name = first_word.rsplit(['/', '\\', ':']).next();
            let lowercase_name = file_name.unwrap_or_default().to_ascii_lowercase();
            let stem = [".exe", ".cmd", ".bat"]
                .iter()
                .find_map(|extension| lowercase_name.strip_suffix(extension))
                .unwrap_or(&lowercase_name);
            stem == program_name.to_ascii_lowercase()
        }
    }
}

/// `--flag=value` is `--flag`, and `-cvalue` is `-c`. Behind a bare `--`
/// nothing can be added, so it always counts.
fn is_owned_flag(argument: &str, owned_flags: &[&str]) -> bool {
    argument == "--"
        || owned_flags.iter().any(|flag| {
            let is_short = flag.len() == 2 && flag.starts_with('-');
            argument
                .strip_prefix(flag)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('=') || is_short)
        })
}
```

In `crates/avandar-tui-agent/src/launch/mod.rs`, replace:

```rust
pub use request::{LaunchMethod, LaunchRequest};
```

with:

```rust
pub use request::{LaunchMethod, LaunchRequest};
pub use shape::{CommandShape, CommandSyntax, inspect_command};
```

In `crates/avandar-tui-agent/src/lib.rs`, replace:

```rust
    LaunchCommand, LaunchEnvironment, LaunchMethod, LaunchRequest, LaunchSpec, MAX_COMMAND_LENGTH,
```

with:

```rust
    CommandShape, CommandSyntax, LaunchCommand, LaunchEnvironment, LaunchMethod, LaunchRequest,
    LaunchSpec, MAX_COMMAND_LENGTH, inspect_command,
```

- [ ] **Step 4: Run the tests**

Run: `cargo test -p avandar-tui-agent --all-features`

Expected: PASS, 80 tests in the crate.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-agent
git commit -m "feat(agent): tell a plain agent command from a wrapped one"
```

### Task 10: From a request to a spec

**Files:**

- Create: `crates/avandar-tui-agent/src/launch/build.rs`,
  `src/launch/build_tests.rs`
- Change: `crates/avandar-tui-agent/src/launch/mod.rs`, `src/lib.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-agent/src/launch/mod.rs`, replace:

```rust

mod redact;
```

with:

```rust

mod build;
mod redact;
```

Create `crates/avandar-tui-agent/src/launch/build.rs`:

```rust
//! Turning a request into a spec.

#[cfg(test)]
#[path = "build_tests.rs"]
mod tests;
```

Create `crates/avandar-tui-agent/src/launch/build_tests.rs`:

```rust
//! Tests of building a spec, for both kinds of system on either.

use std::path::Path;

use super::*;
use crate::{ClaudeCodeAdapter, CodexAdapter, PiAdapter, reference_adapters};

const UUID: &str = "0198f2c4-7a1b-7c3d-8e4f-0123456789ab";
const BOTH: [LaunchPlatform; 2] = [LaunchPlatform::Unix, LaunchPlatform::Windows];
const METHODS: [LaunchMethod; 3] = [
    LaunchMethod::Shell,
    LaunchMethod::UserShell {
        is_login: false,
        is_interactive: true,
    },
    LaunchMethod::Direct,
];

fn request() -> LaunchRequest {
    let session_id = Some(SessionId::new(UUID).unwrap());
    let mut request = LaunchRequest::new("/a work", SessionPlan::Fresh { session_id });
    request.command = "claude --model 'big one'".to_owned();
    request.extra_arguments = vec!["--add-dir".to_owned(), "it's".to_owned()];
    request.first_prompt = Some("look \"here\"".to_owned());
    request
}

fn build(platform: LaunchPlatform, request: &LaunchRequest) -> Result<LaunchSpec, AgentError> {
    build_on(
        platform,
        PathBuf::from("/opt/fish"),
        &ClaudeCodeAdapter::new(),
        request,
    )
}

fn to_parts(command: LaunchCommand) -> (PathBuf, Vec<String>, Option<String>) {
    match command {
        LaunchCommand::Shell {
            shell,
            shell_arguments,
            line,
        } => (shell, shell_arguments, Some(line)),
        LaunchCommand::Direct { program, arguments } => (program, arguments, None),
    }
}

#[test]
fn a_shell_line_keeps_the_command_as_written_and_quotes_the_rest() {
    let spec = build(LaunchPlatform::Unix, &request()).unwrap();

    let (shell, shell_arguments, line) = to_parts(spec.command);
    assert_eq!(shell, Path::new("/bin/sh"));
    assert_eq!(shell_arguments, ["-c"]);
    assert_eq!(
        line.unwrap(),
        format!(
            "claude --model 'big one' '--add-dir' \"it's\" '--session-id' '{UUID}' '--' \
             'look \"here\"'"
        )
    );
}

#[test]
fn a_users_shell_line_goes_back_to_the_directory_first() {
    let mut request = request();
    request.extra_arguments.clear();
    request.first_prompt = None;
    request.session = SessionPlan::Fresh { session_id: None };
    request.system_prompt = Some(r"a\b".to_owned());
    for (is_login, is_interactive, flags) in [
        (false, false, vec!["-c"]),
        (false, true, vec!["-i", "-c"]),
        (true, true, vec!["-l", "-i", "-c"]),
    ] {
        request.method = LaunchMethod::UserShell {
            is_login,
            is_interactive,
        };

        let spec = build(LaunchPlatform::Unix, &request).unwrap();

        let (shell, shell_arguments, line) = to_parts(spec.command);
        assert_eq!(shell, Path::new("/opt/fish"));
        assert_eq!(shell_arguments, flags);
        assert_eq!(
            line.unwrap(),
            "cd -- '/a work' && claude --model 'big one' '--append-system-prompt' 'a'\\\\'b'"
        );
    }
}

#[test]
fn a_direct_start_has_every_argument_unquoted() {
    let mut request = request();
    request.method = LaunchMethod::Direct;

    let spec = build(LaunchPlatform::Unix, &request).unwrap();

    let (program, arguments, _) = to_parts(spec.command);
    assert_eq!(program, Path::new("claude"));
    assert_eq!(
        arguments,
        [
            "--model",
            "big one",
            "--add-dir",
            "it's",
            "--session-id",
            UUID,
            "--",
            "look \"here\""
        ]
    );
}

#[test]
fn windows_starts_directly_whatever_was_asked() {
    let mut request = request();
    request.command = r#""C:\a b\claude.cmd" --model "big one""#.to_owned();
    for method in METHODS {
        request.method = method;

        let spec = build(LaunchPlatform::Windows, &request).unwrap();

        let (program, arguments, line) = to_parts(spec.command);
        assert_eq!(line, None);
        assert_eq!(program, Path::new(r"C:\a b\claude.cmd"));
        assert_eq!(arguments[..2], ["--model", "big one"]);
    }
}

#[test]
fn a_command_that_needs_a_shell_cannot_start_directly() {
    let mut request = request();
    for command in ["claude | tee log", "DEBUG=1 claude"] {
        request.command = command.to_owned();
        for (platform, method) in [
            (LaunchPlatform::Unix, LaunchMethod::Direct),
            (LaunchPlatform::Windows, LaunchMethod::Shell),
        ] {
            request.method = method;
            let result = build(platform, &request);

            assert!(matches!(result, Err(AgentError::NotPlainCommand)));
        }
        request.method = LaunchMethod::Shell;
        assert!(build(LaunchPlatform::Unix, &request).is_ok());
    }
}

#[test]
fn a_blank_command_starts_the_adapters_default() {
    for adapter in reference_adapters() {
        let request = LaunchRequest::new("work", SessionPlan::Fresh { session_id: None });

        for platform in BOTH {
            let shell = PathBuf::from(DEFAULT_SHELL);
            let spec = build_on(platform, shell, adapter.as_ref(), &request).unwrap();

            let (program, _, line) = to_parts(spec.command);
            let started = line.unwrap_or_else(|| program.to_string_lossy().into_owned());
            assert_eq!(started, adapter.default_command());
        }
    }
}

#[test]
fn a_nul_character_is_refused_wherever_it_is() {
    let changes: [fn(&mut LaunchRequest); 5] = [
        |request| request.command.push('\0'),
        |request| request.first_prompt = Some("a\0b".to_owned()),
        |request| request.system_prompt = Some("a\0b".to_owned()),
        |request| request.extra_arguments.push("\0".to_owned()),
        |request| request.environment = vec![("A".to_owned(), "\0".to_owned())],
    ];
    for change in changes {
        for platform in BOTH {
            let mut request = request();
            change(&mut request);

            assert!(matches!(
                build(platform, &request),
                Err(AgentError::Unsupported { .. })
            ));
        }
    }
}

#[test]
fn a_command_line_over_the_limit_is_refused_with_both_numbers() {
    for platform in BOTH {
        let mut request = request();
        request.command = "claude".to_owned();
        request.first_prompt = Some("a".repeat(platform.max_command_length()));

        let result = build(platform, &request);

        let Err(AgentError::CommandTooLong { length, maximum }) = result else {
            panic!("expected CommandTooLong on {platform:?}");
        };
        assert_eq!(maximum, platform.max_command_length());
        assert!(length > maximum);
        request.first_prompt = Some("a".repeat(platform.max_command_length() - 200));
        assert!(build(platform, &request).is_ok());
    }
}

#[test]
fn a_first_prompt_is_recorded_for_every_adapter_and_method() {
    for adapter in reference_adapters() {
        for method in METHODS {
            for platform in BOTH {
                for (prompt, is_expected) in
                    [(None, false), (Some(" \n"), false), (Some("a"), true)]
                {
                    let mut request =
                        LaunchRequest::new("work", SessionPlan::Fresh { session_id: None });
                    request.method = method;
                    request.first_prompt = prompt.map(str::to_owned);

                    let shell = PathBuf::from(DEFAULT_SHELL);
                    let spec = build_on(platform, shell, adapter.as_ref(), &request).unwrap();

                    assert_eq!(spec.has_first_prompt, is_expected);
                }
            }
        }
    }
}

#[test]
fn the_session_id_to_save_is_the_one_the_agent_will_use() {
    let id = SessionId::new(UUID).unwrap();
    let fresh = SessionPlan::Fresh {
        session_id: Some(id.clone()),
    };
    let resume = SessionPlan::Resume {
        session_id: id.clone(),
    };

    assert_eq!(to_session_id(&PiAdapter::new(), &fresh), Some(id.clone()));
    assert_eq!(to_session_id(&CodexAdapter::new(), &fresh), None);
    assert_eq!(to_session_id(&CodexAdapter::new(), &resume), Some(id));
}

#[test]
fn the_environment_has_the_agents_names_and_the_apps_values() {
    let mut request = request();
    request.environment = vec![("TOKEN".to_owned(), "1".to_owned())];

    let environment = build(LaunchPlatform::Unix, &request).unwrap().environment;

    assert_eq!(environment.allowed_names, ["CLAUDE_CONFIG_DIR"]);
    assert_eq!(environment.allowed_prefixes, [""; 0]);
    assert_eq!(environment.values, request.environment);
}

#[test]
fn an_unsupported_request_stays_unsupported() {
    let mut request = request();
    let session_id = Some(SessionId::new("not-a-uuid").unwrap());
    request.session = SessionPlan::Fresh { session_id };

    assert!(matches!(
        build_launch_spec(&ClaudeCodeAdapter::new(), &request),
        Err(AgentError::Unsupported { .. })
    ));
}
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p avandar-tui-agent --all-features`

Expected: FAIL, `use of undeclared type LaunchPlatform` and others. The tests
import everything through `super`, which has nothing yet.

- [ ] **Step 3: Write the function**

`$SHELL` is read here and nowhere else.

In `crates/avandar-tui-agent/src/launch/build.rs`, replace:

```rust
//! Turning a request into a spec.
```

with:

```rust
//! Turning a request into a spec.

use std::{env, path::PathBuf};

use super::{
    CommandSyntax, LaunchCommand, LaunchEnvironment, LaunchMethod, LaunchRequest, LaunchSpec,
    shape::{or_default, sets_variable, split_command},
    spec::LaunchPlatform,
};
use crate::{AgentAdapter, AgentError, SessionId, SessionPlan, quote_for_sh, quote_for_user_shell};

const DEFAULT_SHELL: &str = "/bin/sh";

/// Turns a request into a spec for the current platform. Starts nothing,
/// reads no file and writes none.
///
/// # Errors
///
/// - [`AgentError::NotPlainCommand`] when the method is `Direct`, or the
///   platform is Windows, and the command needs a shell.
/// - [`AgentError::CommandTooLong`] past
///   [`MAX_COMMAND_LENGTH`](crate::MAX_COMMAND_LENGTH).
/// - [`AgentError::Unsupported`] when this agent cannot do what was asked.
pub fn build_launch_spec(
    adapter: &dyn AgentAdapter,
    request: &LaunchRequest,
) -> Result<LaunchSpec, AgentError> {
    let user_shell = env::var_os("SHELL")
        .filter(|shell| !shell.is_empty())
        .map_or_else(|| PathBuf::from(DEFAULT_SHELL), PathBuf::from);
    build_on(LaunchPlatform::current(), user_shell, adapter, request)
}

fn build_on(
    platform: LaunchPlatform,
    user_shell: PathBuf,
    adapter: &dyn AgentAdapter,
    request: &LaunchRequest,
) -> Result<LaunchSpec, AgentError> {
    let mut arguments = request.extra_arguments.clone();
    arguments.extend(adapter.launch_arguments(request)?);
    refuse_nul(request, &arguments)?;
    let configured = or_default(&request.command, adapter);
    let command = match (platform, request.method) {
        (LaunchPlatform::Unix, LaunchMethod::Shell) => shell_command(configured, &arguments),
        (
            LaunchPlatform::Unix,
            LaunchMethod::UserShell {
                is_login,
                is_interactive,
            },
        ) => {
            let shell_arguments = to_shell_arguments(is_login, is_interactive);
            user_shell_command(user_shell, shell_arguments, request, configured, &arguments)
        }
        (LaunchPlatform::Unix, LaunchMethod::Direct) => {
            direct_command(configured, CommandSyntax::Posix, arguments)?
        }
        (LaunchPlatform::Windows, _) => {
            direct_command(configured, CommandSyntax::Windows, arguments)?
        }
    };
    let (length, maximum) = (command.length_on(platform), platform.max_command_length());
    if length > maximum {
        return Err(AgentError::CommandTooLong { length, maximum });
    }
    let mut spec = LaunchSpec::new(command, &request.working_directory);
    spec.environment = to_environment(adapter, request);
    spec.session_id = to_session_id(adapter, &request.session);
    spec.has_first_prompt = request.first_prompt_text().is_some();
    Ok(spec)
}

/// No system can pass a NUL character in an argument or a variable.
fn refuse_nul(request: &LaunchRequest, arguments: &[String]) -> Result<(), AgentError> {
    let variables = request.environment.iter();
    let has_nul = variables
        .flat_map(|(name, value)| [name, value])
        .chain(arguments)
        .chain([&request.command])
        .any(|text| text.contains('\0'));
    if has_nul {
        return Err(AgentError::Unsupported {
            what: "a NUL character in a command, an argument or a variable",
        });
    }
    Ok(())
}

fn shell_command(configured: &str, arguments: &[String]) -> LaunchCommand {
    LaunchCommand::Shell {
        shell: PathBuf::from(DEFAULT_SHELL),
        shell_arguments: vec!["-c".to_owned()],
        line: to_line(configured, arguments, quote_for_sh),
    }
}

/// A profile may change the directory, so the line goes back to it first.
fn user_shell_command(
    shell: PathBuf,
    shell_arguments: Vec<String>,
    request: &LaunchRequest,
    configured: &str,
    arguments: &[String],
) -> LaunchCommand {
    let directory = quote_for_user_shell(&request.working_directory.to_string_lossy());
    let command_line = to_line(configured, arguments, quote_for_user_shell);
    LaunchCommand::Shell {
        shell,
        shell_arguments,
        line: format!("cd -- {directory} && {command_line}"),
    }
}

fn to_shell_arguments(is_login: bool, is_interactive: bool) -> Vec<String> {
    [(is_login, "-l"), (is_interactive, "-i"), (true, "-c")]
        .into_iter()
        .filter(|(is_wanted, _)| *is_wanted)
        .map(|(_, flag)| flag.to_owned())
        .collect()
}

fn direct_command(
    configured: &str,
    syntax: CommandSyntax,
    arguments: Vec<String>,
) -> Result<LaunchCommand, AgentError> {
    let (program, mut all_arguments) =
        split_command(configured, syntax).ok_or(AgentError::NotPlainCommand)?;
    if sets_variable(&program) {
        return Err(AgentError::NotPlainCommand);
    }
    all_arguments.extend(arguments);
    Ok(LaunchCommand::Direct {
        program: PathBuf::from(program),
        arguments: all_arguments,
    })
}

/// The configured command as the user wrote it, then the quoted arguments.
fn to_line(configured: &str, arguments: &[String], quote: fn(&str) -> String) -> String {
    let mut line = configured.to_owned();
    for argument in arguments {
        line.push(' ');
        line.push_str(&quote(argument));
    }
    line
}

fn to_environment(adapter: &dyn AgentAdapter, request: &LaunchRequest) -> LaunchEnvironment {
    let agent_environment = adapter.environment();
    let to_owned = |names: &[&str]| names.iter().map(ToString::to_string).collect();
    LaunchEnvironment {
        allowed_names: to_owned(agent_environment.names),
        allowed_prefixes: to_owned(agent_environment.prefixes),
        values: request.environment.clone(),
    }
}

/// The id to save. An agent that picks its own gets none for a fresh start.
fn to_session_id(adapter: &dyn AgentAdapter, session: &SessionPlan) -> Option<SessionId> {
    match session {
        SessionPlan::Resume { session_id } => Some(session_id.clone()),
        SessionPlan::Fresh { session_id } if adapter.accepts_session_id() => session_id.clone(),
        SessionPlan::Fresh { .. } => None,
    }
}
```

In `crates/avandar-tui-agent/src/launch/mod.rs`, replace:

```rust

pub use request::{LaunchMethod, LaunchRequest};
```

with:

```rust

pub use build::build_launch_spec;
pub use request::{LaunchMethod, LaunchRequest};
```

In `crates/avandar-tui-agent/src/lib.rs`, replace:

```rust
    LaunchSpec, MAX_COMMAND_LENGTH, inspect_command,
```

with:

```rust
    LaunchSpec, MAX_COMMAND_LENGTH, build_launch_spec, inspect_command,
```

- [ ] **Step 4: Run the tests**

Run: `cargo test -p avandar-tui-agent --all-features`

Expected: PASS, 92 tests in the crate.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-agent
git commit -m "feat(agent): build a launch spec for every agent, method and platform"
```

### Task 11: The proof of a refused resume

**Files:**

- Create: `crates/avandar-tui-agent/src/resume/refusal.rs`
- Change: `crates/avandar-tui-agent/src/resume/mod.rs`, `src/lib.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-agent/src/resume/mod.rs`, replace:

```rust
mod plan;
```

with:

```rust
mod plan;
mod refusal;
```

Create `crates/avandar-tui-agent/src/resume/refusal.rs`:

```rust
//! Proof that an agent refused to resume.
//!
//! An agent that ends soon after a resume may be missing a login, or have
//! crashed. Giving up its session on that alone would lose a conversation.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AgentExit, ClaudeCodeAdapter, PiAdapter};

    const REFUSAL: &str = "No conversation found with session ID: 0198f2c4";
    const FAILED: AgentStatus = AgentStatus::Exited(AgentExit {
        is_success: false,
        code: Some(1),
    });

    fn is_refused(facts: &ResumeFacts<'_>) -> bool {
        is_resume_refused(&ClaudeCodeAdapter::new(), facts, DEFAULT_START_GRACE)
    }

    #[test]
    fn every_condition_together_is_a_refusal() {
        let facts = ResumeFacts::new(FAILED, DEFAULT_START_GRACE, false, REFUSAL);

        assert!(is_refused(&facts));
    }

    #[test]
    fn an_end_that_is_no_known_failure_is_not_a_refusal() {
        let success = AgentStatus::Exited(AgentExit {
            is_success: true,
            code: Some(0),
        });
        for status in [
            success,
            AgentStatus::NotStarted,
            AgentStatus::Running,
            AgentStatus::Unknown,
            AgentStatus::Lost,
        ] {
            let facts = ResumeFacts::new(status, Duration::ZERO, false, REFUSAL);

            assert!(!is_refused(&facts), "{status:?}");
        }
    }

    #[test]
    fn one_missing_condition_is_enough_to_keep_the_session() {
        let late = DEFAULT_START_GRACE + Duration::from_millis(1);

        assert!(!is_refused(&ResumeFacts::new(FAILED, late, false, REFUSAL)));
        assert!(!is_refused(&ResumeFacts::new(
            FAILED,
            Duration::ZERO,
            true,
            REFUSAL
        )));
        assert!(!is_refused(&ResumeFacts::new(
            FAILED,
            Duration::ZERO,
            false,
            "Please log in"
        )));
    }

    #[test]
    fn the_adapter_decides_what_its_words_mean() {
        let facts = ResumeFacts::new(FAILED, Duration::ZERO, false, REFUSAL);

        assert!(!is_resume_refused(
            &PiAdapter::new(),
            &facts,
            DEFAULT_START_GRACE
        ));
    }

    #[test]
    fn debug_shows_the_length_of_the_output_only() {
        let facts = ResumeFacts::new(FAILED, Duration::ZERO, true, "MARKER-7f3a");

        for shown in [format!("{facts:?}"), format!("{facts:#?}")] {
            assert!(!shown.contains("MARKER"), "{shown}");
            assert!(shown.contains("final_output_length: 11"), "{shown}");
        }
    }
}
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p avandar-tui-agent --all-features`

Expected: FAIL, `use of undeclared type ResumeFacts`.

- [ ] **Step 3: Write the facts and the rule**

In `crates/avandar-tui-agent/src/resume/refusal.rs`, replace:

```rust
//! crashed. Giving up its session on that alone would lose a conversation.
```

with:

```rust
//! crashed. Giving up its session on that alone would lose a conversation.

use std::{fmt, time::Duration};

use crate::{AgentAdapter, AgentStatus};

/// How long a started agent counts as starting. Default for `grace`.
pub const DEFAULT_START_GRACE: Duration = Duration::from_secs(5);

/// What the app knows about a resumed agent that ended. `Debug` shows how much
/// output there was, never the output.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub struct ResumeFacts<'a> {
    /// How it ended.
    pub status: AgentStatus,
    /// How long it ran.
    pub ran_for: Duration,
    /// Whether anything was submitted to it, a first prompt included. From
    /// then on its output can hold the user's own words.
    pub has_submitted: bool,
    /// The text on its screen when it ended.
    pub final_output: &'a str,
}

impl<'a> ResumeFacts<'a> {
    /// The facts, from what the transport and the controller report.
    #[must_use]
    pub const fn new(
        status: AgentStatus,
        ran_for: Duration,
        has_submitted: bool,
        final_output: &'a str,
    ) -> Self {
        Self {
            status,
            ran_for,
            has_submitted,
            final_output,
        }
    }
}

impl fmt::Debug for ResumeFacts<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ResumeFacts")
            .field("status", &self.status)
            .field("ran_for", &self.ran_for)
            .field("has_submitted", &self.has_submitted)
            .field("final_output_length", &self.final_output.len())
            .finish()
    }
}

/// Whether the agent refused to resume. True only when it is known to have
/// ended with a failure within `grace`, nothing was submitted, and `adapter`
/// knows its last output as a refusal.
#[must_use]
pub fn is_resume_refused(
    adapter: &dyn AgentAdapter,
    facts: &ResumeFacts<'_>,
    grace: Duration,
) -> bool {
    let has_failed = matches!(facts.status, AgentStatus::Exited(exit) if !exit.is_success);
    has_failed
        && facts.ran_for <= grace
        && !facts.has_submitted
        && adapter.is_resume_refusal(facts.final_output)
}
```

In `crates/avandar-tui-agent/src/resume/mod.rs`, replace:

```rust
pub use plan::{ResumeEvidence, SessionPlan, plan_session};
```

with:

```rust
pub use plan::{ResumeEvidence, SessionPlan, plan_session};
pub use refusal::{DEFAULT_START_GRACE, ResumeFacts, is_resume_refused};
```

In `crates/avandar-tui-agent/src/lib.rs`, replace:

```rust
pub use resume::{ResumeEvidence, SessionId, SessionPlan, plan_session};
```

with:

```rust
pub use resume::{
    DEFAULT_START_GRACE, ResumeEvidence, ResumeFacts, SessionId, SessionPlan, is_resume_refused,
    plan_session,
};
```

- [ ] **Step 4: Run the tests**

Run: `cargo test -p avandar-tui-agent --all-features`

Expected: PASS, 97 tests in the crate.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-agent
git commit -m "feat(agent): recognize an agent that refused to resume"
```

### Task 12: Evidence from the agents' own files

**Files:**

- Create: `crates/avandar-tui-agent/src/resume/evidence/mod.rs`,
  `claude_code.rs`, `codex.rs`, `opencode.rs`, `pi.rs` and `test_support.rs`
  beside it
- Change: `crates/avandar-tui-agent/src/resume/mod.rs`, `src/lib.rs`

- [ ] **Step 1: Write the failing tests**

Each test makes its own home directory below the system's temporary one, and
removes it when it ends.

In `crates/avandar-tui-agent/src/resume/mod.rs`, replace:

```rust

mod plan;
```

with:

```rust

#[cfg(feature = "resume-evidence")]
mod evidence;
mod plan;
```

Create `crates/avandar-tui-agent/src/resume/evidence/mod.rs`:

```rust
//! What each reference agent's own storage says about a session.
//!
//! Every agent keeps its conversations in its own format, and none promises to
//! keep that format. So a reader says yes only to something it recognizes.
//! Whatever is missing, unreadable or new to it is no evidence, never an
//! error, and the app starts fresh.

mod claude_code;
mod codex;
mod opencode;
mod pi;
#[cfg(test)]
mod test_support;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_agent_has_no_evidence() {
        let read_variable = |_: &str| None;
        let sources = EvidenceSources::new(Path::new("work"), None, &read_variable);
        let session_id = SessionId::new("abc").unwrap();

        for agent_key in ["", "Claude", "another"] {
            assert_eq!(
                find_resume_evidence(agent_key, &session_id, &sources),
                ResumeEvidence::Missing
            );
        }
    }

    #[test]
    fn without_a_home_directory_there_is_no_evidence() {
        let read_variable = |_: &str| None;
        let sources = EvidenceSources::new(Path::new("work"), None, &read_variable);
        let session_id = SessionId::new("abc").unwrap();

        for agent_key in ["claude", "codex", "opencode", "pi"] {
            assert_eq!(
                find_resume_evidence(agent_key, &session_id, &sources),
                ResumeEvidence::Missing
            );
        }
    }

    #[test]
    fn a_variable_names_a_directory_and_a_tilde_is_home() {
        let home = Path::new("home");
        for (value, expected) in [
            (None, PathBuf::from("home").join(".agent")),
            (Some("  "), PathBuf::from("home").join(".agent")),
            (Some("elsewhere"), PathBuf::from("elsewhere")),
            (Some("~"), PathBuf::from("home")),
            (Some("~/state"), PathBuf::from("home").join("state")),
            (Some("~other/state"), PathBuf::from("~other/state")),
        ] {
            let read_variable = |_: &str| value.map(str::to_owned);
            let sources = EvidenceSources::new(Path::new("work"), Some(home), &read_variable);

            assert_eq!(sources.directory_from("X", &[".agent"]), Some(expected));
        }
    }

    #[test]
    fn debug_shows_which_sources_are_set_and_no_path() {
        let read_variable = |_: &str| Some("MARKER-7f3a".to_owned());
        let is_alive = |_: u32| true;
        let mut sources = EvidenceSources::new(
            Path::new("/MARKER-7f3a"),
            Some(Path::new("/MARKER-7f3a")),
            &read_variable,
        );
        sources.is_process_alive = Some(&is_alive);

        for shown in [format!("{sources:?}"), format!("{sources:#?}")] {
            assert!(!shown.contains("MARKER"), "{shown}");
            assert!(shown.contains("has_process_check: true"), "{shown}");
            assert!(shown.contains("has_command_runner: false"), "{shown}");
        }
    }
}
```

Create `crates/avandar-tui-agent/src/resume/evidence/test_support.rs`:

```rust
//! A directory of made-up session files, for the tests of every reader.

use std::{
    env, fs,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicU32, Ordering},
};

use super::{EvidenceSources, find_resume_evidence};
use crate::{ResumeEvidence, SessionId};

static FIXTURE_COUNT: AtomicU32 = AtomicU32::new(0);

/// A home directory of its own, removed when the test ends.
pub struct FixtureHome {
    directory: PathBuf,
}

impl FixtureHome {
    pub fn new() -> Self {
        let number = FIXTURE_COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("avandar-tui-agent-{}-{number}", process::id());
        let directory = env::temp_dir().join(name);
        fs::create_dir_all(&directory).unwrap();
        Self { directory }
    }

    pub fn path(&self) -> &Path {
        &self.directory
    }

    /// Writes a file below the home directory. `path` uses `/`.
    pub fn with_file(self, path: &str, contents: &str) -> Self {
        let file = path
            .split('/')
            .fold(self.directory.clone(), |file, part| file.join(part));
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, contents).unwrap();
        self
    }

    /// Evidence for an agent that works in `/work/my.app` with no variable
    /// set.
    pub fn evidence(&self, agent_key: &str, id: &str) -> ResumeEvidence {
        self.evidence_with(agent_key, id, &|_| None)
    }

    /// The same with variables.
    pub fn evidence_with(
        &self,
        agent_key: &str,
        id: &str,
        read_variable: &dyn Fn(&str) -> Option<String>,
    ) -> ResumeEvidence {
        let working_directory = Path::new("/work/my.app");
        let sources = EvidenceSources::new(working_directory, Some(self.path()), read_variable);
        find_resume_evidence(agent_key, &SessionId::new(id).unwrap(), &sources)
    }
}

impl Drop for FixtureHome {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}
```

Create `crates/avandar-tui-agent/src/resume/evidence/claude_code.rs`:

```rust
//! Claude Code: one JSONL transcript per conversation, and one small file per
//! running process that says which conversation it has open.

#[cfg(test)]
mod tests {
    use super::super::test_support::FixtureHome;
    use super::*;
    use crate::find_resume_evidence;

    const TURN: &str = "{\"type\":\"summary\"}\nnot json\n{\"type\":\"user\",\"x\":1}\n";

    #[test]
    fn a_transcript_with_a_turn_is_resumable() {
        let home = FixtureHome::new().with_file(".claude/projects/-work-my-app/abc.jsonl", TURN);

        assert_eq!(home.evidence("claude", "abc"), ResumeEvidence::Resumable);
        assert_eq!(home.evidence("claude", "ab"), ResumeEvidence::Missing);
        assert_eq!(home.evidence("claude", "abcd"), ResumeEvidence::Missing);
    }

    #[test]
    fn a_transcript_in_another_project_is_found_too() {
        let home = FixtureHome::new().with_file(".claude/projects/renamed/abc.jsonl", TURN);

        assert_eq!(home.evidence("claude", "abc"), ResumeEvidence::Resumable);
    }

    #[test]
    fn a_transcript_without_a_turn_is_missing() {
        for contents in ["", "{\"type\":\"ai-title\"}\n", "{\"type\":7}\n[]\nuser"] {
            let home =
                FixtureHome::new().with_file(".claude/projects/-work-my-app/abc.jsonl", contents);

            assert_eq!(
                home.evidence("claude", "abc"),
                ResumeEvidence::Missing,
                "{contents}"
            );
        }
    }

    #[test]
    fn the_configuration_directory_can_be_elsewhere() {
        let home = FixtureHome::new().with_file("other/projects/-work-my-app/abc.jsonl", TURN);
        let read_variable =
            |name: &str| (name == "CLAUDE_CONFIG_DIR").then(|| "~/other".to_owned());

        assert_eq!(
            home.evidence_with("claude", "abc", &read_variable),
            ResumeEvidence::Resumable
        );
        assert_eq!(home.evidence("claude", "abc"), ResumeEvidence::Missing);
    }

    #[test]
    fn an_id_never_leaves_the_projects_directory() {
        let home = FixtureHome::new()
            .with_file(".claude/projects/-work-my-app/other.jsonl", TURN)
            .with_file(".claude/abc.jsonl", TURN);

        assert_eq!(
            home.evidence("claude", "../../abc"),
            ResumeEvidence::Missing
        );
    }

    #[test]
    fn a_live_process_holds_its_session_and_a_dead_one_does_not() {
        let home = FixtureHome::new()
            .with_file(".claude/projects/-work-my-app/abc.jsonl", TURN)
            .with_file(".claude/projects/-work-my-app/free.jsonl", TURN)
            .with_file(
                ".claude/sessions/1.json",
                "{\"pid\":41,\"sessionId\":\"abc\"}",
            )
            .with_file(
                ".claude/sessions/2.json",
                "{\"pid\":-1,\"sessionId\":\"abc\"}",
            )
            .with_file(".claude/sessions/3.json", "broken");
        let read_variable = |_: &str| None;
        let evidence = |id: &str, live_process: u32| {
            let is_alive = |process_id: u32| process_id == live_process;
            let mut sources =
                EvidenceSources::new(Path::new("/work/my.app"), Some(home.path()), &read_variable);
            sources.is_process_alive = Some(&is_alive);
            find_resume_evidence("claude", &SessionId::new(id).unwrap(), &sources)
        };

        assert_eq!(evidence("abc", 41), ResumeEvidence::HeldElsewhere);
        assert_eq!(evidence("abc", 40), ResumeEvidence::Resumable);
        assert_eq!(evidence("free", 41), ResumeEvidence::Resumable);
        assert_eq!(home.evidence("claude", "abc"), ResumeEvidence::Resumable);
    }

    #[test]
    fn a_windows_directory_has_a_project_name_too() {
        assert_eq!(to_project_name(r"C:\work\my.app"), "C--work-my-app");
    }
}
```

Create `crates/avandar-tui-agent/src/resume/evidence/codex.rs`:

```rust
//! Codex: one file per session, in a directory for each day. Checked against
//! the file names version 0.180.0 writes.

#[cfg(test)]
mod tests {
    use super::super::test_support::FixtureHome;
    use super::*;

    const ID: &str = "0198f2c4-7a1b-7c3d-8e4f-0123456789ab";

    fn file_in(directory: &str) -> String {
        format!("{directory}/rollout-2026-12-30T10-20-30-{ID}.jsonl")
    }

    #[test]
    fn a_session_file_with_the_whole_id_is_resumable() {
        let home = FixtureHome::new()
            .with_file(".codex/sessions/2025/01/01/notes.txt", "")
            .with_file(&file_in(".codex/sessions/2026/12/30"), "");

        assert_eq!(home.evidence("codex", ID), ResumeEvidence::Resumable);
        assert_eq!(
            home.evidence("codex", "0123456789ab"),
            ResumeEvidence::Missing
        );
        assert_eq!(
            home.evidence("codex", &format!("{ID}c")),
            ResumeEvidence::Missing
        );
    }

    #[test]
    fn nothing_below_the_day_is_searched() {
        let home = FixtureHome::new().with_file(&file_in(".codex/sessions/2026/12/30/deeper"), "");

        assert_eq!(home.evidence("codex", ID), ResumeEvidence::Missing);
    }

    #[test]
    fn the_home_directory_of_codex_can_be_elsewhere() {
        let home = FixtureHome::new().with_file(&file_in("other/sessions/2026/12/30"), "");
        let read_variable = |name: &str| (name == "CODEX_HOME").then(|| "~/other".to_owned());

        assert_eq!(
            home.evidence_with("codex", ID, &read_variable),
            ResumeEvidence::Resumable
        );
        assert_eq!(home.evidence("codex", ID), ResumeEvidence::Missing);
    }

    #[test]
    fn an_unknown_form_of_name_never_matches() {
        for name in [
            "rollout-2026-12-30T10-20-30-abc.jsonl.zst",
            "rollout-2026-12-30-abc.jsonl",
            "rollout-2026-12-30T10-20-30abc.jsonl",
            "session-2026-12-30T10-20-30-abc.jsonl",
            "rollout-é",
            "",
        ] {
            assert!(!is_session_file(name, "abc"), "{name}");
        }
        assert!(is_session_file(
            "rollout-2026-12-30T10-20-30-abc.jsonl",
            "abc"
        ));
    }
}
```

Create `crates/avandar-tui-agent/src/resume/evidence/opencode.rs`:

```rust
//! OpenCode: its sessions are in a database, so its own command lists them.

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::super::test_support::FixtureHome;
    use super::*;
    use crate::find_resume_evidence;

    fn has(output: &str) -> bool {
        has_session(output, "ses_1", &|directory| directory == "/work")
    }

    #[test]
    fn an_open_root_session_of_this_directory_is_resumable() {
        assert!(has(
            r#"[{"id":"ses_12","directory":"/work"},{"id":"ses_1","directory":"/work","title":"x"}]"#
        ));
        assert!(has(
            r#"[{"id":"ses_1","directory":"/work","parentID":null,"archived":false}]"#
        ));
    }

    #[test]
    fn any_other_session_is_missing() {
        for output in [
            "",
            "not json",
            "{}",
            "[]",
            r#"[{"id":"ses_12","directory":"/work"}]"#,
            r#"[{"id":"ses_1"}]"#,
            r#"[{"id":"ses_1","directory":"/other"}]"#,
            r#"[{"id":"ses_1","directory":"/work","parentID":"ses_0"}]"#,
            r#"[{"id":"ses_1","directory":"/work","parent_id":"ses_0"}]"#,
            r#"[{"id":"ses_1","directory":"/work","archived":1735000000}]"#,
            r#"[{"id":"ses_1","directory":"/work","deleted":true}]"#,
            r#"[{"id":"ses_1","directory":"/work"},{"id":"ses_1","directory":"/other"}]"#,
        ] {
            assert!(!has(output), "{output}");
        }
    }

    #[test]
    fn the_list_comes_from_the_agents_own_command() {
        let home = FixtureHome::new().with_file("work/file", "");
        let working_directory = home.path().join("work");
        let list = serde_json::json!([{
            "id": "ses_1",
            "directory": working_directory.join("..").join("work"),
        }])
        .to_string();
        let asked = RefCell::new(Vec::new());
        let run = |arguments: &[&str]| {
            asked.borrow_mut().push(arguments.join(" "));
            Some(list.clone())
        };
        let read_variable = |_: &str| None;
        let mut sources =
            EvidenceSources::new(&working_directory, Some(home.path()), &read_variable);
        let session_id = SessionId::new("ses_1").unwrap();

        let without_runner = find_resume_evidence("opencode", &session_id, &sources);
        sources.run_agent_command = Some(&run);
        let with_runner = find_resume_evidence("opencode", &session_id, &sources);

        assert_eq!(without_runner, ResumeEvidence::Missing);
        assert_eq!(with_runner, ResumeEvidence::Resumable);
        assert_eq!(*asked.borrow(), ["session list --format json --pure"]);
    }
}
```

Create `crates/avandar-tui-agent/src/resume/evidence/pi.rs`:

```rust
//! pi: one file per session, written with the first turn. So the file being
//! there is the evidence.

#[cfg(test)]
mod tests {
    use super::super::test_support::FixtureHome;
    use super::*;

    const FILE: &str = "2026-12-30T10-20-30-123Z_my_id.jsonl";

    #[test]
    fn a_session_file_of_this_directory_is_resumable() {
        let path = format!(".pi/agent/sessions/--work-my.app--/{FILE}");
        let home = FixtureHome::new().with_file(&path, "");

        assert_eq!(home.evidence("pi", "my_id"), ResumeEvidence::Resumable);
        assert_eq!(home.evidence("pi", "id"), ResumeEvidence::Missing);
        assert_eq!(home.evidence("pi", "my_id2"), ResumeEvidence::Missing);
    }

    #[test]
    fn a_session_of_another_directory_is_missing() {
        let path = format!(".pi/agent/sessions/--work-other--/{FILE}");
        let home = FixtureHome::new().with_file(&path, "");

        assert_eq!(home.evidence("pi", "my_id"), ResumeEvidence::Missing);
    }

    #[test]
    fn both_variables_move_the_sessions() {
        let home = FixtureHome::new()
            .with_file(&format!("agent/sessions/--work-my.app--/{FILE}"), "")
            .with_file("flat/2026-12-30T10-20-30-123Z_flat.jsonl", "");
        let agent_only = |name: &str| (name == "PI_CODING_AGENT_DIR").then(|| "~/agent".to_owned());
        let both = |name: &str| match name {
            "PI_CODING_AGENT_DIR" => Some("~/agent".to_owned()),
            "PI_CODING_AGENT_SESSION_DIR" => Some("~/flat".to_owned()),
            _ => None,
        };

        let evidence = |id: &str, read_variable: &dyn Fn(&str) -> Option<String>| {
            home.evidence_with("pi", id, read_variable)
        };
        assert_eq!(evidence("my_id", &agent_only), ResumeEvidence::Resumable);
        assert_eq!(evidence("flat", &both), ResumeEvidence::Resumable);
        assert_eq!(evidence("my_id", &both), ResumeEvidence::Missing);
    }

    #[test]
    fn a_windows_directory_has_a_name_too() {
        assert_eq!(to_directory_name(r"C:\work\my.app"), "--C--work-my.app--");
    }
}
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p avandar-tui-agent --all-features`

Expected: FAIL, `use of undeclared type EvidenceSources`.

- [ ] **Step 3: Write the four readers**

A reader says yes only to what it recognizes. Everything else is `Missing` and
never an error.

In `crates/avandar-tui-agent/src/resume/evidence/mod.rs`, replace:

```rust
mod test_support;
```

with:

```rust
mod test_support;

use std::{
    fmt, fs,
    path::{Path, PathBuf},
};

use super::{ResumeEvidence, SessionId};

/// Runs the agent's own command with these arguments and returns what it
/// printed, within the app's time and size limits.
pub type RunAgentCommand<'a> = dyn Fn(&[&str]) -> Option<String> + 'a;

/// What evidence is read from. The app supplies everything that touches the
/// system besides files.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub struct EvidenceSources<'a> {
    /// The directory the agent works in.
    pub working_directory: &'a Path,
    /// The user's home directory.
    pub home: Option<&'a Path>,
    /// Reads a variable of the environment the agent will get.
    pub read_variable: &'a dyn Fn(&str) -> Option<String>,
    /// Whether a process is alive. `None` skips that check.
    pub is_process_alive: Option<&'a dyn Fn(u32) -> bool>,
    /// Only OpenCode needs it. `None` means there is no evidence for OpenCode.
    pub run_agent_command: Option<&'a RunAgentCommand<'a>>,
}

impl<'a> EvidenceSources<'a> {
    /// Sources with no process check and no command.
    #[must_use]
    pub fn new(
        working_directory: &'a Path,
        home: Option<&'a Path>,
        read_variable: &'a dyn Fn(&str) -> Option<String>,
    ) -> Self {
        Self {
            working_directory,
            home,
            read_variable,
            is_process_alive: None,
            run_agent_command: None,
        }
    }

    /// The directory a variable names, or `default` under the home directory.
    fn directory_from(&self, variable: &str, default: &[&str]) -> Option<PathBuf> {
        self.named_directory(variable).or_else(|| {
            let home = self.home?.to_path_buf();
            Some(home.join(default.iter().collect::<PathBuf>()))
        })
    }

    /// The directory a variable names. `None` when it is unset or blank. A
    /// leading `~` is the home directory.
    fn named_directory(&self, variable: &str) -> Option<PathBuf> {
        let value = (self.read_variable)(variable)?;
        let value = value.trim();
        if value.is_empty() {
            return None;
        }
        let below_home = value
            .strip_prefix('~')
            .filter(|rest| rest.is_empty() || rest.starts_with(['/', '\\']));
        Some(match (below_home, self.home) {
            (Some(rest), Some(home)) => home.join(rest.trim_start_matches(['/', '\\'])),
            _ => PathBuf::from(value),
        })
    }
}

impl fmt::Debug for EvidenceSources<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("EvidenceSources")
            .field("has_home", &self.home.is_some())
            .field("has_process_check", &self.is_process_alive.is_some())
            .field("has_command_runner", &self.run_agent_command.is_some())
            .finish_non_exhaustive()
    }
}

/// Evidence for one of the four reference agents. `Missing` for any other
/// key. Reads files, so call it off the drawing thread.
#[must_use]
pub fn find_resume_evidence(
    agent_key: &str,
    session_id: &SessionId,
    sources: &EvidenceSources<'_>,
) -> ResumeEvidence {
    match agent_key {
        "claude" => claude_code::find(session_id, sources),
        "codex" => codex::find(session_id, sources),
        "opencode" => opencode::find(session_id, sources),
        "pi" => pi::find(session_id, sources),
        _ => ResumeEvidence::Missing,
    }
}

const fn to_evidence(is_there: bool) -> ResumeEvidence {
    if is_there {
        ResumeEvidence::Resumable
    } else {
        ResumeEvidence::Missing
    }
}

/// The entries of a directory. None when it is missing or unreadable.
fn list_directory(directory: &Path) -> Vec<PathBuf> {
    fs::read_dir(directory).map_or_else(
        |_| Vec::new(),
        |entries| entries.flatten().map(|entry| entry.path()).collect(),
    )
}

fn to_file_name(path: &Path) -> &str {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
}
```

In `crates/avandar-tui-agent/src/resume/evidence/claude_code.rs`, replace:

```rust
//! running process that says which conversation it has open.
```

with:

```rust
//! running process that says which conversation it has open.

use std::{
    fs::{self, File},
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
};

use serde_json::Value;

use super::{EvidenceSources, list_directory};
use crate::{ResumeEvidence, SessionId};

pub fn find(session_id: &SessionId, sources: &EvidenceSources<'_>) -> ResumeEvidence {
    let Some(root) = sources.directory_from("CLAUDE_CONFIG_DIR", &[".claude"]) else {
        return ResumeEvidence::Missing;
    };
    let projects = root.join("projects");
    let has_turn = find_transcripts(&projects, session_id, sources.working_directory)
        .iter()
        .any(|transcript| has_turn_in(transcript));
    if !has_turn {
        ResumeEvidence::Missing
    } else if is_held(&root.join("sessions"), session_id, sources) {
        ResumeEvidence::HeldElsewhere
    } else {
        ResumeEvidence::Resumable
    }
}

/// The transcript in the directory's own project, or else in any project: the
/// naming of the directories may change, and one id is one conversation.
fn find_transcripts(
    projects: &Path,
    session_id: &SessionId,
    working_directory: &Path,
) -> Vec<PathBuf> {
    let file_name = format!("{}.jsonl", session_id.as_str());
    if file_name.contains(['/', '\\', ':']) {
        return Vec::new();
    }
    let own_project = projects.join(to_project_name(&working_directory.to_string_lossy()));
    let own_transcript = own_project.join(&file_name);
    if own_transcript.is_file() {
        return vec![own_transcript];
    }
    list_directory(projects)
        .into_iter()
        .map(|project| project.join(&file_name))
        .filter(|transcript| transcript.is_file())
        .collect()
}

fn to_project_name(working_directory: &str) -> String {
    working_directory.replace(['/', '\\', ':', '.'], "-")
}

/// Reads until the first turn. A transcript can be long.
fn has_turn_in(transcript: &Path) -> bool {
    File::open(transcript).is_ok_and(|file| {
        BufReader::new(file)
            .split(b'\n')
            .map_while(Result::ok)
            .any(|line| is_turn(&line))
    })
}

/// Whether a line records something said. A session that was only named or
/// forked has other records and cannot be resumed.
fn is_turn(line: &[u8]) -> bool {
    serde_json::from_slice::<Value>(line).is_ok_and(|record| {
        matches!(
            record.get("type").and_then(Value::as_str),
            Some("user" | "assistant")
        )
    })
}

fn is_held(claims: &Path, session_id: &SessionId, sources: &EvidenceSources<'_>) -> bool {
    let Some(is_process_alive) = sources.is_process_alive else {
        return false;
    };
    list_directory(claims)
        .into_iter()
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .filter_map(|path| parse_claim(&fs::read(path).ok()?, session_id))
        .any(is_process_alive)
}

/// The process that has the session open, when `contents` claims it.
fn parse_claim(contents: &[u8], session_id: &SessionId) -> Option<u32> {
    let claim: Value = serde_json::from_slice(contents).ok()?;
    let is_this_session = claim.get("sessionId")?.as_str()? == session_id.as_str();
    let process_id = u32::try_from(claim.get("pid")?.as_u64()?).ok()?;
    is_this_session.then_some(process_id)
}
```

In `crates/avandar-tui-agent/src/resume/evidence/codex.rs`, replace:

```rust
//! the file names version 0.180.0 writes.
```

with:

```rust
//! the file names version 0.180.0 writes.

use std::path::Path;

use super::{EvidenceSources, list_directory, to_evidence, to_file_name};
use crate::{ResumeEvidence, SessionId};

/// `<year>/<month>/<day>`.
const DIRECTORY_LEVELS: u8 = 3;
/// The form of the time in a file name, `0` standing for any digit.
const TIME_FORM: &str = "0000-00-00T00-00-00";

pub fn find(session_id: &SessionId, sources: &EvidenceSources<'_>) -> ResumeEvidence {
    let root = sources.directory_from("CODEX_HOME", &[".codex"]);
    to_evidence(root.is_some_and(|root| {
        has_session(
            &root.join("sessions"),
            session_id.as_str(),
            DIRECTORY_LEVELS,
        )
    }))
}

/// Looks in the newest directory first. The names are dates with leading
/// zeros, so the last one is the newest.
fn has_session(directory: &Path, session_id: &str, levels_below: u8) -> bool {
    let mut entries = list_directory(directory);
    entries.sort_unstable();
    entries
        .iter()
        .rev()
        .any(|entry| match (entry.is_dir(), levels_below) {
            (false, _) => is_session_file(to_file_name(entry), session_id),
            (true, 0) => false,
            (true, _) => has_session(entry, session_id, levels_below - 1),
        })
}

/// Whether the name is `rollout-<time>-<id>.jsonl` with exactly this id.
fn is_session_file(file_name: &str, session_id: &str) -> bool {
    file_name
        .strip_prefix("rollout-")
        .and_then(|rest| rest.strip_suffix(".jsonl"))
        .and_then(|stem| stem.split_at_checked(TIME_FORM.len()))
        .is_some_and(|(time, rest)| is_time(time) && rest.strip_prefix('-') == Some(session_id))
}

fn is_time(text: &str) -> bool {
    text.chars()
        .zip(TIME_FORM.chars())
        .all(|(character, form)| match form {
            '0' => character.is_ascii_digit(),
            _ => character == form,
        })
}
```

In `crates/avandar-tui-agent/src/resume/evidence/opencode.rs`, replace:

```rust
//! OpenCode: its sessions are in a database, so its own command lists them.
```

with:

```rust
//! OpenCode: its sessions are in a database, so its own command lists them.

use std::{fs, path::Path};

use serde_json::Value;

use super::{EvidenceSources, to_evidence};
use crate::{ResumeEvidence, SessionId};

/// Lists the sessions without loading plugins.
const LIST_SESSIONS: [&str; 5] = ["session", "list", "--format", "json", "--pure"];
/// The names a parent has had. A session with a parent is part of that one.
const PARENT_FIELDS: [&str; 3] = ["parentID", "parentId", "parent_id"];

pub fn find(session_id: &SessionId, sources: &EvidenceSources<'_>) -> ResumeEvidence {
    let output = sources
        .run_agent_command
        .and_then(|run_agent_command| run_agent_command(&LIST_SESSIONS));
    let is_working_directory =
        |directory: &str| is_same_directory(Path::new(directory), sources.working_directory);
    to_evidence(
        output
            .is_some_and(|output| has_session(&output, session_id.as_str(), &is_working_directory)),
    )
}

/// Whether the list has the session as one a person can continue here. Every
/// entry with its id has to agree.
fn has_session(
    output: &str,
    session_id: &str,
    is_working_directory: &dyn Fn(&str) -> bool,
) -> bool {
    let Ok(Value::Array(sessions)) = serde_json::from_str(output) else {
        return false;
    };
    let mut entries = sessions
        .iter()
        .filter(|session| read_text(session, "id") == Some(session_id))
        .peekable();
    entries.peek().is_some()
        && entries.all(|session| {
            is_open_root_session(session)
                && read_text(session, "directory").is_some_and(is_working_directory)
        })
}

fn is_open_root_session(session: &Value) -> bool {
    let is_set = |field: &str| {
        !matches!(
            session.get(field),
            None | Some(Value::Null | Value::Bool(false))
        )
    };
    !PARENT_FIELDS.into_iter().any(is_set) && !is_set("archived") && !is_set("deleted")
}

fn read_text<'a>(session: &'a Value, field: &str) -> Option<&'a str> {
    session.get(field)?.as_str()
}

/// Compares where the two lead, since either may go through a link.
fn is_same_directory(listed: &Path, working_directory: &Path) -> bool {
    listed == working_directory
        || fs::canonicalize(listed).is_ok_and(|listed| {
            fs::canonicalize(working_directory)
                .is_ok_and(|working_directory| listed == working_directory)
        })
}
```

In `crates/avandar-tui-agent/src/resume/evidence/pi.rs`, replace:

```rust
//! there is the evidence.
```

with:

```rust
//! there is the evidence.

use std::path::PathBuf;

use super::{EvidenceSources, list_directory, to_evidence, to_file_name};
use crate::{ResumeEvidence, SessionId};

pub fn find(session_id: &SessionId, sources: &EvidenceSources<'_>) -> ResumeEvidence {
    let directory = session_directory(sources);
    to_evidence(directory.is_some_and(|directory| {
        list_directory(&directory)
            .iter()
            .any(|path| is_session_file(to_file_name(path), session_id.as_str()))
    }))
}

/// One directory for every session when a variable names it. Otherwise one
/// for each working directory.
fn session_directory(sources: &EvidenceSources<'_>) -> Option<PathBuf> {
    sources
        .named_directory("PI_CODING_AGENT_SESSION_DIR")
        .or_else(|| {
            let root = sources.directory_from("PI_CODING_AGENT_DIR", &[".pi", "agent"])?;
            let name = to_directory_name(&sources.working_directory.to_string_lossy());
            Some(root.join("sessions").join(name))
        })
}

fn to_directory_name(working_directory: &str) -> String {
    let below_root = working_directory.trim_start_matches(['/', '\\']);
    format!("--{}--", below_root.replace(['/', '\\', ':'], "-"))
}

/// Whether the name is `<time>_<id>.jsonl` with exactly this id. The time has
/// no underscore, and an id may have some.
fn is_session_file(file_name: &str, session_id: &str) -> bool {
    file_name
        .strip_suffix(".jsonl")
        .and_then(|stem| stem.split_once('_'))
        .is_some_and(|(time, id)| !time.is_empty() && id == session_id)
}
```

In `crates/avandar-tui-agent/src/resume/mod.rs`, replace:

```rust

pub use plan::{ResumeEvidence, SessionPlan, plan_session};
```

with:

```rust

#[cfg(feature = "resume-evidence")]
pub use evidence::{EvidenceSources, RunAgentCommand, find_resume_evidence};
pub use plan::{ResumeEvidence, SessionPlan, plan_session};
```

In `crates/avandar-tui-agent/src/lib.rs`, replace:

```rust
};
pub use status::{AgentExit, AgentStatus};
```

with:

```rust
};
#[cfg(feature = "resume-evidence")]
pub use resume::{EvidenceSources, RunAgentCommand, find_resume_evidence};
pub use status::{AgentExit, AgentStatus};
```

- [ ] **Step 4: Run the tests**

Run: `cargo test -p avandar-tui-agent --all-features`

Expected: PASS, 119 tests in the crate. Then without features:
`cargo test -p avandar-tui-agent`, where the 22 tests of the readers and the one
of `new_random` are missing.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-agent
git commit -m "feat(agent): find out whether a saved session can be resumed"
```

### Task 13: The registry, and the crate from outside

**Files:**

- Create: `crates/avandar-tui-agent/src/registry.rs`, `tests/public_api.rs`
- Change: `crates/avandar-tui-agent/src/lib.rs`

- [ ] **Step 1: Write the failing tests**

`tests/public_api.rs` has an agent of its own, which this crate has never heard
of, and makes every type an app has to make.

Create `crates/avandar-tui-agent/src/registry.rs`:

```rust
//! The agents an app offers.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CodexAdapter, PiAdapter, reference_adapters};

    #[test]
    fn agents_keep_their_order_and_their_payload() {
        let mut registry = AgentRegistry::new();
        for (number, adapter) in reference_adapters().into_iter().enumerate() {
            registry.register(adapter, number).unwrap();
        }

        let keys: Vec<&str> = registry.iter().map(|entry| entry.adapter().key()).collect();
        assert_eq!(keys, ["claude", "codex", "opencode", "pi"]);
        assert_eq!(registry.len(), 4);
        assert_eq!(registry.get("pi").map(AgentEntry::payload), Some(&3));
    }

    #[test]
    fn a_key_has_to_match_exactly() {
        let mut registry = AgentRegistry::default();
        registry
            .register(Arc::new(CodexAdapter::new()), ())
            .unwrap();

        for key in ["Codex", "codex ", "code", ""] {
            assert!(registry.get(key).is_none(), "{key:?}");
        }
    }

    #[test]
    fn a_second_agent_with_the_same_key_is_refused_and_the_first_stays() {
        let mut registry = AgentRegistry::new();
        assert!(registry.is_empty());
        registry
            .register(Arc::new(PiAdapter::new()), "first")
            .unwrap();

        let result = registry.register(Arc::new(PiAdapter::new()), "second");

        assert!(matches!(
            result,
            Err(AgentError::DuplicateAgent { key }) if key == "pi"
        ));
        assert_eq!(registry.len(), 1);
        assert_eq!(registry.get("pi").unwrap().payload(), &"first");
    }

    #[test]
    fn debug_shows_keys_and_never_the_payload() {
        let mut registry = AgentRegistry::new();
        registry
            .register(Arc::new(PiAdapter::new()), "MARKER-7f3a")
            .unwrap();

        for shown in [format!("{registry:?}"), format!("{registry:#?}")] {
            assert!(!shown.contains("MARKER"), "{shown}");
            assert!(shown.contains("pi"), "{shown}");
        }
    }
}
```

Create `crates/avandar-tui-agent/tests/public_api.rs`:

```rust
//! The crate from the outside: every type an app has to make can be made, and
//! an agent this crate has never heard of works everywhere.

use std::sync::Arc;

use avandar_tui_agent::{
    AgentAdapter, AgentEnvironment, AgentError, AgentIntent, AgentRegistry, AgentStatus,
    CommandShape, CommandSyntax, CompletionSignal, DEFAULT_START_GRACE, InputSequence,
    LaunchCommand, LaunchEnvironment, LaunchMethod, LaunchRequest, LaunchSpec, PasteMode,
    ResumeFacts, SessionId, SessionPlan, build_launch_spec, inspect_command, is_resume_refused,
};

/// An agent of the app's own.
struct EchoAdapter;

impl AgentAdapter for EchoAdapter {
    fn key(&self) -> &'static str {
        "echo"
    }

    fn label(&self) -> &'static str {
        "Echo"
    }

    fn default_command(&self) -> &'static str {
        "echo-agent"
    }

    fn program_name(&self) -> &'static str {
        "echo-agent"
    }

    fn owned_flags(&self) -> &[&str] {
        &["--continue"]
    }

    fn environment(&self) -> AgentEnvironment {
        AgentEnvironment::new(&["ECHO_HOME"], &["ECHO_"])
    }

    fn accepts_session_id(&self) -> bool {
        false
    }

    fn launch_arguments(&self, request: &LaunchRequest) -> Result<Vec<String>, AgentError> {
        Ok(match &request.session {
            SessionPlan::Fresh { .. } => Vec::new(),
            SessionPlan::Resume { session_id } => {
                vec!["--continue".to_owned(), session_id.as_str().to_owned()]
            }
        })
    }

    fn input_for(
        &self,
        intent: AgentIntent<'_>,
        paste_mode: PasteMode,
    ) -> Result<InputSequence, AgentError> {
        match intent {
            AgentIntent::Submit => Ok(InputSequence::from_keys(b"\r")),
            AgentIntent::TypeText(text) => Ok(InputSequence::from_text(text, paste_mode)),
            _ => Err(AgentError::Unsupported {
                what: "anything but typing and Enter",
            }),
        }
    }

    fn completion_signal(&self) -> CompletionSignal {
        CompletionSignal::ProcessExit
    }
}

#[test]
fn an_agent_of_the_apps_own_goes_through_a_launch() {
    let session_id = SessionId::new("abc").unwrap();
    let mut request = LaunchRequest::new("work", SessionPlan::Resume { session_id });
    request.method = LaunchMethod::Direct;
    request.extra_arguments = vec!["--quiet".to_owned()];

    let spec = build_launch_spec(&EchoAdapter, &request).unwrap();

    let LaunchCommand::Direct { program, arguments } = &spec.command else {
        panic!("a direct launch has no shell");
    };
    assert_eq!(program.to_str(), Some("echo-agent"));
    assert_eq!(arguments, &["--quiet", "--continue", "abc"]);
    assert_eq!(spec.environment.allowed_names, ["ECHO_HOME"]);
    assert_eq!(spec.environment.allowed_prefixes, ["ECHO_"]);
    assert!(spec.command_length() > 0);
}

#[test]
fn an_agent_of_the_apps_own_is_registered_and_inspected() {
    let mut registry = AgentRegistry::new();
    registry
        .register(Arc::new(EchoAdapter), "a setting")
        .unwrap();

    let entry = registry.get("echo").unwrap();
    assert_eq!(*entry.payload(), "a setting");
    let adapter = entry.adapter().as_ref();
    let shape = inspect_command("bin/echo-agent -v", adapter, CommandSyntax::Posix);
    assert!(matches!(shape, CommandShape::Plain { .. }));
    let shape = inspect_command("echo-agent --continue=x", adapter, CommandSyntax::Posix);
    assert!(matches!(shape, CommandShape::Wrapped { .. }));
}

#[test]
fn every_type_an_app_makes_has_a_value_to_start_from() {
    let command = LaunchCommand::Shell {
        shell: "/bin/sh".into(),
        shell_arguments: vec!["-c".to_owned()],
        line: "echo-agent".to_owned(),
    };
    let mut spec = LaunchSpec::new(command, "work");
    let mut environment = LaunchEnvironment::default();
    environment.values.push(("A".to_owned(), "1".to_owned()));
    spec.environment = environment;
    spec.has_first_prompt = true;

    let method = LaunchMethod::UserShell {
        is_login: true,
        is_interactive: false,
    };
    assert_ne!(method, LaunchMethod::default());
    assert_eq!(LaunchMethod::default(), LaunchMethod::Shell);
    assert_eq!(AgentEnvironment::default(), AgentEnvironment::new(&[], &[]));

    let facts = ResumeFacts::new(AgentStatus::Lost, DEFAULT_START_GRACE, false, "");
    assert!(!is_resume_refused(
        &EchoAdapter,
        &facts,
        DEFAULT_START_GRACE
    ));
}

#[cfg(feature = "resume-evidence")]
#[test]
fn an_app_supplies_the_sources_of_evidence() {
    use std::path::Path;

    use avandar_tui_agent::{EvidenceSources, ResumeEvidence, find_resume_evidence, plan_session};

    let read_variable = |_: &str| None;
    let is_alive = |_: u32| false;
    let run = |_: &[&str]| Some("[]".to_owned());
    let mut sources = EvidenceSources::new(Path::new("work"), None, &read_variable);
    sources.is_process_alive = Some(&is_alive);
    sources.run_agent_command = Some(&run);
    let session_id = SessionId::new("ses_1").unwrap();

    let evidence = find_resume_evidence("opencode", &session_id, &sources);

    assert_eq!(evidence, ResumeEvidence::Missing);
    assert_eq!(
        plan_session(Some(session_id), evidence, None),
        SessionPlan::Fresh { session_id: None }
    );
}
```

In `crates/avandar-tui-agent/src/lib.rs`, replace:

```rust
mod quote;
```

with:

```rust
mod quote;
mod registry;
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p avandar-tui-agent --all-features`

Expected: FAIL, `use of undeclared type AgentRegistry`.

- [ ] **Step 3: Write the registry**

In `crates/avandar-tui-agent/src/registry.rs`, replace:

```rust
//! The agents an app offers.
```

with:

```rust
//! The agents an app offers.

use std::{fmt, sync::Arc};

use crate::{AgentAdapter, AgentError};

/// One agent and whatever the app keeps with it.
pub struct AgentEntry<T> {
    adapter: Arc<dyn AgentAdapter>,
    payload: T,
}

impl<T> AgentEntry<T> {
    /// The agent's adapter.
    #[must_use]
    pub fn adapter(&self) -> &Arc<dyn AgentAdapter> {
        &self.adapter
    }

    /// What the app stored with it.
    #[must_use]
    pub const fn payload(&self) -> &T {
        &self.payload
    }
}

impl<T> fmt::Debug for AgentEntry<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AgentEntry")
            .field("key", &self.adapter.key())
            .finish_non_exhaustive()
    }
}

/// The agents an app offers, in the order it added them.
///
/// Keys are compared exactly, because apps store them. A stored key whose
/// agent is gone is simply not found.
pub struct AgentRegistry<T = ()> {
    entries: Vec<AgentEntry<T>>,
}

impl<T> AgentRegistry<T> {
    /// A registry with no agent.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Adds an agent under its own key.
    ///
    /// # Errors
    ///
    /// [`AgentError::DuplicateAgent`] when the key is taken. The first one
    /// stays.
    pub fn register(
        &mut self,
        adapter: Arc<dyn AgentAdapter>,
        payload: T,
    ) -> Result<(), AgentError> {
        if self.get(adapter.key()).is_some() {
            return Err(AgentError::DuplicateAgent {
                key: adapter.key().to_owned(),
            });
        }
        self.entries.push(AgentEntry { adapter, payload });
        Ok(())
    }

    /// The agent with exactly this key.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&AgentEntry<T>> {
        self.entries.iter().find(|entry| entry.adapter.key() == key)
    }

    /// Every agent, in order.
    pub fn iter(&self) -> impl Iterator<Item = &AgentEntry<T>> {
        self.entries.iter()
    }

    /// How many agents there are.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether there is none.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// The same as [`AgentRegistry::new`], for any payload.
impl<T> Default for AgentRegistry<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> fmt::Debug for AgentRegistry<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_list().entries(&self.entries).finish()
    }
}
```

In `crates/avandar-tui-agent/src/lib.rs`, replace:

```rust
pub use quote::{quote_for_cmd_shim, quote_for_sh, quote_for_user_shell, quote_for_windows};
```

with:

```rust
pub use quote::{quote_for_cmd_shim, quote_for_sh, quote_for_user_shell, quote_for_windows};
pub use registry::{AgentEntry, AgentRegistry};
```

- [ ] **Step 4: Run the tests**

Run: `cargo test -p avandar-tui-agent --all-features`

Expected: PASS, 123 tests in the crate, 2 in `core_dependencies` and 4 in
`public_api`.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-agent
git commit -m "feat(agent): add a registry that takes any agent"
```

### Task 14: Finish

**Files:**

- Create: `crates/avandar-tui-agent/README.md`
- Change: `crates/avandar-tui-agent/src/lib.rs`, `docs/agent.md`,
  `docs/architecture.md`
- Delete: `docs/plans/m8-agent-core.md`

- [ ] **Step 1: Write the documentation**

`docs/agent.md` gets its other sections. If Task 1 changed the table of
versions, keep the changed one.

Create `crates/avandar-tui-agent/README.md`:

````markdown
# avandar-tui-agent

Start, resume, type into and stop coding agents that run in a terminal (Claude
Code, Codex, OpenCode, pi, or one of your own) behind one set of calls.

An app that embeds an agent says "send this prompt" and does not need to know
which key submits it, how long to wait before pressing it, or which flag resumes
a session.

This crate is a layer of decisions, not a terminal. It draws nothing, encodes no
keys, and its core uses only the standard library. **If you want to run one
agent in a pane with a command line you write yourself, you do not need it:** an
embedded terminal is enough.

## What it has

- **Input.** Text as one bracketed paste, cleaned so that nothing in it can act
  as a key, and the key that submits it as a separate, later write.
- **Launching.** A launch is a value: the program or shell line, the directory,
  the variables, the session id. Read it, change it, check it, then start it.
- **Adapters** for Claude Code, Codex, OpenCode and pi, and a trait for others.
  No adapter adds a flag that skips an agent's permission prompts.
- **Quoting** for `sh`, for the user's own shell, for Windows programs and for
  `.cmd` files.
- **Resuming.** Whether a saved session can be resumed, from the agent's own
  files (feature `resume-evidence`), and whether an agent that ended refused to.
- **A registry** of the agents an app offers, with whatever it keeps for each.

## Example

```rust
use avandar_tui_agent::{
    AgentAdapter, AgentIntent, CodexAdapter, LaunchRequest, PasteMode, SessionPlan,
    build_launch_spec,
};

let adapter = CodexAdapter::new();
let mut request = LaunchRequest::new("/work/project", SessionPlan::Fresh { session_id: None });
request.first_prompt = Some("Read the open issues.".to_owned());
let spec = build_launch_spec(&adapter, &request)?;
assert!(spec.has_first_prompt);

// Two writes: the text as one paste, then the key, 400 ms later.
let input = adapter.input_for(AgentIntent::SendPrompt("Fix the first one."), PasteMode::Bracketed)?;
assert_eq!(input.writes().len(), 2);
# Ok::<(), avandar_tui_agent::AgentError>(())
```

## Features

None is on by default.

| Feature | Adds | Brings in |
| --- | --- | --- |
| `resume-evidence` | `find_resume_evidence`, which reads the agents' session files | `serde_json` |
| `uuid` | `SessionId::new_random` | `uuid` |

## Agents change

An agent's flags and keys change with its releases. Each adapter's documentation
names the version it was last checked against. An app is never stuck: every
launch can be changed before it starts, and an adapter of your own takes the
place of any of these.

## License

MIT
````

In `crates/avandar-tui-agent/src/lib.rs`, replace:

```rust

#![cfg_attr(docsrs, feature(doc_cfg))]
```

with:

```rust
//!
//! An [`AgentAdapter`] knows one agent. [`build_launch_spec`] turns what an app
//! wants started into a [`LaunchSpec`], a value the app can read, change and
//! check before anything starts. [`AgentAdapter::input_for`] turns what the app
//! wants done, an [`AgentIntent`], into an [`InputSequence`]: the writes that
//! agent needs, and the wait before each one.
//!
//! The core uses the standard library only. It starts no process, writes no
//! file, and reads one environment variable, `SHELL`. No feature is on by
//! default: `resume-evidence` reads the agents' own session files, and `uuid`
//! makes session ids.
//!
//! Typed text, prompts, command lines, session ids, variable values and paths
//! are in no `Debug` output and in no error.

#![cfg_attr(docsrs, feature(doc_cfg))]

/// Compiles the README's example.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;
```

In `docs/agent.md`, replace:

```markdown
# Coding agents
```

with:

```markdown
# Coding agents

`avandar-tui-agent` holds what an app needs to know about a coding agent that
runs in a terminal: how it is started and resumed, which bytes put a prompt in
its composer, and which key sends it. The crate decides, and something else
does. In its core nothing is started, drawn or written.

An app that runs one agent with a command line of its own needs only an embedded
terminal, and not this crate.

## The parts

| Module | What it decides |
| --- | --- |
| `input` | How text and keys become writes, with a wait before each |
| `quote` | One argument as one word, for `sh`, the user's shell, a Windows program and a `.cmd` file |
| `launch` | A request (what the app wants) to a spec (what is started), and whether a configured command is a plain call of the agent |
| `adapter`, `adapters` | What differs between agents, and the four reference adapters |
| `resume` | Session ids, whether to resume or start fresh, and whether an agent refused to resume |
| `resume::evidence` | What an agent's own files say about a session, behind `resume-evidence` |
| `registry` | The agents an app offers, each with what the app keeps for it |
| `status` | What is known about the agent's process |

`error` has one type for all of them. Every public type is at the crate root.

The core has no dependency. `tests/core_dependencies.rs` reads the manifest
through `cargo metadata` and fails when a normal dependency is not optional or
when a feature is on by default.

## Input

An agent handles a paste and a key press on different paths. When both come in
one write, the key can be handled before the text is in the composer, and then
nothing is submitted. So a prompt is two writes: the text as one bracketed
paste, and 400 ms later the key.

- Inside a paste a line break is `CR`, as a terminal sends it.
- Every other control character except a tab is removed. An escape in the text
  could otherwise end the paste, and the rest would act as keys.
- For an agent that did not ask for bracketed paste, the text goes out without
  markers and a line break is `LF`, which is Ctrl+J. All four reference agents
  insert a line for it.
- Blank text is an error. An empty paste followed by the key would submit
  whatever the user had already typed.

An app never builds these bytes. It names an intent (`TypeText`, `Submit`,
`SendPrompt`, `RunCommand`, `StartNewSession`) and the adapter answers with the
writes. `RunCommand` types the name as keys, because an agent does not read a
pasted `/review` as a command everywhere.

## Launching

A `LaunchRequest` says what the app wants: the configured command, how to start
it, the directory, the session plan, the prompts, its own arguments and
variables. `build_launch_spec` makes a `LaunchSpec` from it, or a typed error.
The spec is a plain value, so an app can look at it, change it, and run its own
checks right before the start.

The order is always the same: the configured command as the user wrote it, the
app's arguments, the adapter's, and the prompt last.

| Method | macOS and Linux | Windows |
| --- | --- | --- |
| `Shell` | `/bin/sh -c`, which reads no profile | Same as `Direct` |
| `UserShell` | `$SHELL` with `-l` and `-i` as asked, then `-c`. The line goes back to the working directory first, because a profile may have left it. | Same as `Direct` |
| `Direct` | The program itself | The program itself |

`Direct` splits the configured command into words by the platform's own rules. A
command that needs a shell (an expansion, a pipe, a variable in front) is
`NotPlainCommand`. On Windows the arguments stay unquoted in the spec: whatever
starts the program knows whether it found an `.exe` or a `.cmd` file, and
quotes for that.

Both platforms' rules are ordinary values inside the crate and not `#[cfg]`
branches, so every test runs on every platform.

`inspect_command` answers a related question: do the flags this crate adds
reach the agent unchanged? `Plain` means yes. `Wrapped` means another program,
a variable, or a flag the adapter also adds is in the way.
```

In `docs/agent.md`, replace:

```markdown
`avandar-tui-agent` has an adapter for each of these agents: its names, flags and
keys, and the wording of a refusal.
```

with:

```markdown
An adapter is a small value with no state: names, flags, keys and the wording of
a refusal. An app adds one of its own by implementing `AgentAdapter`.

No reference adapter adds a flag that skips or changes a permission prompt. A
test builds every launch and compares it with a list of those flags. An app that
wants one writes it into its own configured command.
```

In `docs/agent.md`, replace:

```markdown
   table above.
```

with:

```markdown
   table above.

## Resuming

A saved session is resumed only when the agent's own files show that it is there
and has a turn. Everything else starts fresh: a missing file, an unreadable one,
and a format the reader does not know. `find_resume_evidence` reads the files,
and the app gives it whatever touches the system besides files: the variables,
a check whether a process is alive, and a way to run `opencode session list`.
It reads directories, so it does not belong on the drawing thread.

A session is given up only on proof. `is_resume_refused` is true when the agent
is known to have failed within a few seconds, nothing had been submitted to it,
and its last words are ones the adapter knows as a refusal. An agent that ended
early for another reason, such as a missing login, keeps its session. The
wording is compared without white space, because a terminal breaks a line
wherever its width ends.

## What is never printed

Typed text, prompts, command lines, arguments, session ids, variable values,
paths and an agent's output are in no `Debug` output, no message and no error.
Counts, lengths, agent keys, program names and variable names may be. Each type
that holds such text has a test that fills it with a marker and looks for the
marker in what it prints.

## Tests

Everything here is layer 1 and 2 of [`testing.md`](testing.md): the core reads
and writes no terminal. No test starts an agent, needs a login or uses the
network. Two tests ask the real system: words quoted for `sh` go through
`/bin/sh`, and words quoted for a `.cmd` file go through `cmd.exe` on Windows.
```

In `docs/architecture.md`, before:

```text
├── avandar-tui-kit/    the umbrella crate: re-exports the others behind features
```

add:

```text
├── avandar-tui-agent/  coding agents: launch, resume, prompts and their keys
```

In `docs/architecture.md`, before:

```text
├── architecture.md     this file
```

add:

```text
├── agent.md            coding agents: input, launching, adapters and resuming
```

The table under "Dependencies" ends right above the paragraph that explains it.
The block starts with the blank line between the two.

In `docs/architecture.md`, replace:

```markdown

Adding to this table means saying what the crate is for, in one line, in the
```

with:

```markdown
| `uuid` | A random session id, enabled only by the agent crate's `uuid` feature. |
| `serde_json` | Reading the agents' own session files, enabled only by the agent crate's `resume-evidence` feature. Examples and tests use it too. |

Adding to this table means saying what the crate is for, in one line, in the
```

In `docs/architecture.md`, before:

```markdown
## Public READMEs and crate docs
```

add:

```markdown
## avandar-tui-agent

The [agent building block](agent.md) turns what an app wants of a coding agent
into data: a launch as a value the app can read and change, and a prompt as a
list of writes with a wait before each. An `AgentAdapter` holds what differs
between agents. Its core uses the standard library only, starts no process and
writes no file. A test on the crate's manifest keeps it that way.

| Dependency | Agent crate use |
| --- | --- |
| `serde_json` | Reading session files behind feature `resume-evidence` |
| `uuid` | Random session ids behind feature `uuid` |

```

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

Expected: every command succeeds. The tests of this crate are 123, 2 and 4,
and one doc test for the README's example. `check-features.sh` prints four rows
for `avandar-tui-agent`: no feature, `resume-evidence`, `uuid`, all. Fix what
they report, then run all of them again.

- [ ] **Step 3: No terminal layer**

Layers 3 to 7 have nothing to run: no code of this slice reads or writes a
terminal. The two things only Windows can show, `tests/cmd_shim.rs` and the
tests of the readers with Windows paths, are ordinary tests in its CI job.

- [ ] **Step 4: Delete the plan**

```sh
git rm docs/plans/m8-agent-core.md
```

- [ ] **Step 5: Commit, push and read CI**

```sh
git add crates/avandar-tui-agent docs/agent.md docs/architecture.md
git commit -m "docs(agent): document the agent crate and close its plan"
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: every job succeeds. In the Windows job, `cmd_shim` runs 2 tests. For
this repository, landing means that these commits are on `main` with the
workspace green on all three platforms: the crate stays unpublished and outside
the umbrella.
