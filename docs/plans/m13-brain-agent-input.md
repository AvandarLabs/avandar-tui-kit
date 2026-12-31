# `m13-brain-agent-input` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** brain's agents are typed to, started and resumed with the toolkit's
knowledge of each agent, and brain keeps only what is its own.

**Architecture:** `src/agent/reference.rs` holds the toolkit's adapter for each
of brain's agents and is the only file that calls them. brain's four frontends
fill in `LaunchParts` with their own flags and get a toolkit `LaunchSpec` back.
brain's `LaunchSpec` holds it, next to the hook and capability records.
`src/agent/evidence.rs` asks the toolkit whether a session can be resumed.
brain's `AgentFrontend` trait, controller, grants, probes and checks stay.

**Tech Stack:** Rust 1.88 (edition 2024), `avandar-tui-kit` with `agent`, `pty`,
`resume-evidence` and `term`.

**Repository:** `jpsyx/brain`, from `main`.

**Specs:** [`avandar-tui-agent`, brain's adoption](../specs/avandar-tui-agent.md#brain-m13-brain-agent-input-and-m13-brain-agent-control),
[input](../specs/avandar-tui-agent.md#input),
[launching](../specs/avandar-tui-agent.md#launching),
[the reference adapters](../specs/avandar-tui-agent.md#reference-adapters),
[evidence](../specs/avandar-tui-agent.md#evidence),
[roadmap, M13](../specs/roadmap.md#m13-brain),
[inventory](../inventory/brain.md).

---

## Before you start

`m13-brain-pane` is on brain's `main`, and `m8-agent-control` is on the
toolkit's.

```sh
git fetch origin && git switch -c feat/toolkit-agent-input origin/main
ls src/agent/pane.rs src/agent/input.rs
grep -c 'features = \["pty", "term"\]' Cargo.toml
curl -s https://raw.githubusercontent.com/AvandarLabs/avandar-tui-kit/main/crates/avandar-tui-kit/Cargo.toml | grep -E '^(agent|resume-evidence) = '
```

Expected: both files, `1`, and one line each for `agent` and `resume-evidence`.

The checkout has no space in its path, no `CLAUDE_*`, `CODEX_HOME` or `BRAIN_*`
variable is set, and `markdown-to-pdf`, `rclone`, `node` and `python3` are on
`PATH`. brain's suite cannot pass without these.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| brain has the four agents Claude Code, Codex, OpenCode and pi | `AgentKind::ALL` in `src/agent/session.rs` | An agent the toolkit has no adapter for keeps its own command builder and keys, and gets no row in `reference_adapter` |
| The toolkit's keys are brain's own: `claude`, `codex`, `opencode`, `pi` | `find_resume_evidence` in the toolkit's docs | Map them in `find_evidence` |
| `build_launch_spec` puts `extra_arguments` before the agent's | Task 3's test in `tests/pi_acceptance.rs` | Change the expected order and nothing else |
| `quote_for_sh` quotes as brain does | The tests of `shell_quote` in `src/agent/adapter_tests.rs`, which stay | The fix is a slice in the toolkit |

## Interfaces

### Consumes

From `avandar_tui_kit::agent`:

```rust
trait AgentAdapter {
    fn launch_arguments(&self, &LaunchRequest) -> Result<Vec<String>, AgentError>;
    fn input_for(&self, AgentIntent<'_>, PasteMode) -> Result<InputSequence, AgentError>;
}
ClaudeCodeAdapter::new(), CodexAdapter::new(), OpenCodeAdapter::new(), PiAdapter::new()   // const
AgentIntent::{TypeText(&str), Submit, SendPrompt(&str), StartNewSession}
InputSequence::{from_keys, into_writes}, InputWrite { settle, bytes }, DEFAULT_SUBMIT_SETTLE
LaunchRequest::new(directory, SessionPlan)      // command, first_prompt, system_prompt, extra_arguments, environment
build_launch_spec(&dyn AgentAdapter, &LaunchRequest) -> Result<LaunchSpec, AgentError>
LaunchSpec { command: LaunchCommand, working_directory, environment, session_id, has_first_prompt }
LaunchSpec::{new, command_length}, LaunchCommand::Shell { shell, shell_arguments, line }, MAX_COMMAND_LENGTH
PaneLaunch::from_spec(&LaunchSpec, &PaneEnvironment) -> PaneLaunch      // .command: PaneCommand
inspect_command(&str, &dyn AgentAdapter, CommandSyntax) -> CommandShape
quote_for_sh(&str) -> String, quote_for_user_shell(&str) -> String
SessionId::new(..) -> Result<SessionId, AgentError>, SessionPlan::{Fresh { session_id }, Resume { session_id }}
EvidenceSources::new(directory, home, &read_variable)    // is_process_alive, run_agent_command
find_resume_evidence(&str, &SessionId, &EvidenceSources) -> ResumeEvidence
```

From `m13-brain-pane`: `create_agent_pane()` and `impl AgentTransport for Pane`.

### Produces

```rust
// brain::agent, public
pub use avandar_tui_kit::agent::{InputSequence, InputWrite};
pub struct LaunchSpec { pub launch: avandar_tui_kit::agent::LaunchSpec, pub hooks, pub capabilities }
impl LaunchSpec {
    pub fn command(&self) -> &str;
    pub fn cwd(&self) -> &Path;
    pub fn environment(&self) -> &[(String, String)];
}

// inside brain
agent::reference::{reference_adapter, input_for, LaunchParts, build_launch, build_shell_line, to_session_id};
agent::evidence::{find_evidence, is_resumable};
agent::direct_command::is_direct_invocation(kind: AgentKind, command: &str, brain_flags: &[&str]) -> bool;
agent::frontend::shell_quote;                                  // the toolkit's quote_for_sh
agent::build_command(..) -> Result<String, AgentError>;        // was String
AgentFrontend::input_for                                       // has a default body
```

`src/agent/input.rs`, `LaunchSpec`'s fields `command`, `cwd` and `environment`,
and every reader of an agent's stored sessions are gone.

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/agent/reference.rs` | create | The toolkit's adapters, brain's input, and how a launch is built |
| `src/agent/evidence.rs` | create | Whether a session can be resumed |
| `src/agent/pi/session_location.rs` | create | The two variables that move pi's sessions |
| `src/agent/input_test_support.rs`, `adapter_tests/input.rs`, `adapter_tests/launch.rs` | create | Tests |
| `src/agent/input.rs`, `claude/session_registry.rs`, `claude/transcript.rs`, `codex/sessions.rs`, `pi/sessions.rs` | delete | Replaced by the toolkit |
| `src/agent/{claude,codex,opencode,pi}.rs`, `opencode/session.rs` | change | brain's own flags, and where each agent keeps its sessions |
| `src/agent/frontend.rs`, `mod.rs`, `pane.rs`, `registry.rs`, `direct_command.rs` | change | The launch spec, the exports, the start, the plain-command question |
| `src/agent/controller/mod.rs`, `controller/preparation.rs`, `preflight/binding.rs` | change | They read and change a launch through its new methods |
| `src/open_target.rs`, `src/session/mod.rs` | change | Quoting, and an error instead of a bad command |
| About 60 test files | change | The new names, and session ids an agent would take |
| `Cargo.toml`, `Cargo.lock` | change | The `agent` and `resume-evidence` features |
| 5 files in `docs/` | change | Input, launches, evidence and dependencies |

What moved away with its tests: paste marks and their pacing, the quoting rule,
transcripts, live claims, rollouts and pi's session files. The toolkit tests
them. brain keeps the tests about its own part.

## Rules for this slice

- Every commit bumps the patch number of brain's version. Nothing here is
  something new a person can do.
- An agent gets the same keys and the same variables as before. The text of a
  command stays the same but for the order of brain's own flags.
- These change on purpose, each with a test:
  - A line break that is a lone CR reaches a running agent as one line break, as LF
    and CRLF do. It was dropped. A break at the end of the text stays, as before. The
    first prompt of a launch is an argument, and is still trimmed.
  - Text of which nothing but white space is left without its control characters is
    refused. Nothing is written, also no key that submits, and the error does not
    show the text.
  - A session id that starts with `-` is an error before the start, and so is a new
    Claude Code id that is no UUID. Any other id can still be resumed.
  - A launch of pi whose first prompt starts with `@` once it is trimmed is an error
    before the start. Text for a running pi may start with `@`.
  - A value in the configured command that looks like a flag brain adds makes brain say
    less: it no longer reports Claude's tool servers or pi's skills as strictly
    enforced. The launch is the same, with the configured command and all of brain's
    checked arguments.
  - A line of a Claude transcript that cannot be read counts for nothing. A turn of
    the user or the assistant in another line still makes a conversation.
- brain looks for sessions where it always did. `CODEX_HOME` and
  `CLAUDE_CONFIG_DIR` do not move that place: this slice changes who reads, not
  where.
- No log line, error or `Debug` output holds a command, a prompt, a session id or
  a path of a session.
- Do not run `cargo fmt` over the repository: many files of `main` are not in
  rustfmt's form. Format only what this plan says.
- If the toolkit is wrong, the fix is a slice there. Never patch it from here.

### Task 1: The toolkit writes what an agent is typed

**Files:** Create `src/agent/reference.rs`, `src/agent/input_test_support.rs`,
`src/agent/adapter_tests/input.rs`. Delete `src/agent/input.rs`. Change
`src/agent/{claude,codex,opencode,pi,frontend,mod}.rs`,
`src/agent/controller/mod.rs`, `src/open_target.rs`, their tests, `Cargo.toml`,
`Cargo.lock`, `docs/architecture.md`, `docs/integrations.md`,
`docs/decisions.md`, `docs/adding-an-agent-frontend.md`.

- [ ] **Step 1: Move the pin and turn on agents**

```sh
TOOLKIT_REV="$(git ls-remote https://github.com/AvandarLabs/avandar-tui-kit refs/heads/main | cut -f1)"
TOOLKIT_REV="$TOOLKIT_REV" perl -pi -e 's/(avandar-tui-kit", rev = ")[0-9a-f]{40}(", features = \[)"pty", "term"\]/$1$ENV{TOOLKIT_REV}$2"agent", "pty", "term"]/' Cargo.toml
cargo update -p avandar-tui-kit
grep -c 'features = \["agent", "pty", "term"\]' Cargo.toml
cargo test --profile fast-test --lib agent::pane
```

Expected: `1`, and PASS: the new commit starts the same panes.

- [ ] **Step 2: Write the failing tests**

Every agent goes through the same three questions, with the toolkit's own type as
the answer.

Create `src/agent/adapter_tests/input.rs`:

```rust
//! What every agent gets for a prompt, whichever adapter writes it.

use avandar_tui_kit::agent as toolkit;

use super::{contract::frontend_contracts, *};
use crate::agent::AgentError;

fn frontends() -> impl Iterator<Item = Box<dyn AgentFrontend>> {
    frontend_contracts()
        .into_iter()
        .map(|contract| (contract.frontend)(contract.configured_value))
}

/// The input is the toolkit's own value, so a toolkit transport takes it as it
/// is.
fn follow_up(
    frontend: &dyn AgentFrontend,
    text: &str,
) -> Result<toolkit::InputSequence, AgentError> {
    frontend.input_for(AgentAction::FollowUpAfterActiveTurn(text))
}

#[test]
fn a_prompt_keeps_every_line_break_and_gets_its_own_submit() {
    for frontend in frontends() {
        let writes = follow_up(frontend.as_ref(), "one\r\ntwo\rthree\n")
            .expect("a prompt")
            .into_writes();

        let kind = frontend.kind();
        assert_eq!(writes.len(), 2, "{kind:?}");
        assert_eq!(
            writes[0].bytes, b"\x1b[200~one\rtwo\rthree\r\x1b[201~",
            "{kind:?}"
        );
        assert_eq!(writes[0].settle, std::time::Duration::ZERO, "{kind:?}");
        assert_eq!(writes[1].settle, toolkit::DEFAULT_SUBMIT_SETTLE, "{kind:?}");
    }
}

/// pi opens a launch argument that starts with `@` as a file. What is typed to a
/// running agent is no argument.
#[test]
fn text_for_a_running_agent_may_start_with_an_at_sign() {
    for frontend in frontends() {
        let input = follow_up(frontend.as_ref(), "@sam, are you there?").expect("a prompt");

        assert_eq!(
            input.into_writes()[0].bytes,
            b"\x1b[200~@sam, are you there?\x1b[201~",
            "{:?}",
            frontend.kind()
        );
    }
}

/// Its submit would send what the person has already typed.
#[test]
fn a_prompt_of_control_characters_alone_is_refused() {
    for frontend in frontends() {
        let refused = follow_up(frontend.as_ref(), "\x1b\x07 \n");

        assert_eq!(
            refused,
            Err(AgentError::EmptyInput),
            "{:?}",
            frontend.kind()
        );
    }
}

#[test]
fn a_prompt_is_in_no_debug_output() {
    for frontend in frontends() {
        let input = follow_up(frontend.as_ref(), "MARKER-7f3a").expect("a prompt");

        let shown = format!("{input:?}");
        assert!(
            !shown.contains("MARKER") && !shown.contains("77, 65"),
            "{shown}"
        );
    }
}
```

In `src/agent/adapter_tests.rs`, replace:

```rust
mod contract;
```

with:

```rust
mod contract;
mod input;
```

In `src/agent/adapter_tests/contract.rs`, replace:

```rust
struct FrontendContract {
```

with:

```rust
pub(super) struct FrontendContract {
```

In `src/agent/adapter_tests/contract.rs`, replace:

```rust
    configured_value: &'static str,
    frontend: fn(&str) -> Box<dyn AgentFrontend>,
```

with:

```rust
    pub(super) configured_value: &'static str,
    pub(super) frontend: fn(&str) -> Box<dyn AgentFrontend>,
```

In `src/agent/adapter_tests/contract.rs`, replace:

```rust
fn frontend_contracts() -> [FrontendContract; 4] {
```

with:

```rust
pub(super) fn frontend_contracts() -> [FrontendContract; 4] {
```

- [ ] **Step 3: Watch them fail**

Run:

```sh
cargo test --profile fast-test --lib adapter_tests::input
```

Expected: FAIL to compile with `mismatched types`: `input_for` still returns
brain's own `InputSequence`.

- [ ] **Step 4: Ask the toolkit's adapters**

Create `src/agent/reference.rs`:

```rust
//! What the toolkit knows about the agents brain runs.
//!
//! The toolkit holds each agent's own keys and flags. brain's adapters add what
//! only brain needs: its hooks, its skills, its tool servers and its checks.

use avandar_tui_kit::agent::{
    AgentAdapter, AgentError as ToolkitError, AgentIntent, ClaudeCodeAdapter, CodexAdapter,
    OpenCodeAdapter, PasteMode, PiAdapter,
};

use super::{AgentAction, AgentError, AgentKind, InputSequence};

static CLAUDE: ClaudeCodeAdapter = ClaudeCodeAdapter::new();
static CODEX: CodexAdapter = CodexAdapter::new();
static OPENCODE: OpenCodeAdapter = OpenCodeAdapter::new();
static PI: PiAdapter = PiAdapter::new();

/// The toolkit's adapter for one of brain's agents.
fn reference_adapter(kind: AgentKind) -> &'static dyn AgentAdapter {
    match kind {
        AgentKind::Claude => &CLAUDE,
        AgentKind::Codex => &CODEX,
        AgentKind::OpenCode => &OPENCODE,
        AgentKind::Pi => &PI,
    }
}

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
    reference_adapter(kind)
        .input_for(intent, PasteMode::Bracketed)
        .map_err(|error| to_agent_error(&error))
}

/// The toolkit's error in brain's words. Its text holds no command, id or
/// prompt.
fn to_agent_error(error: &ToolkitError) -> AgentError {
    match error {
        ToolkitError::EmptyText => AgentError::EmptyInput,
        other => AgentError::Frontend(other.to_string()),
    }
}
```

Delete `src/agent/input.rs`.

Create `src/agent/input_test_support.rs`:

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

/// Every byte of `input`, without its waits.
pub(crate) fn to_bytes(input: &InputSequence) -> Vec<u8> {
    input
        .writes()
        .iter()
        .flat_map(|write| write.bytes.iter().copied())
        .collect()
}

/// The text a paste carries, with the line breaks a person would see.
pub(crate) fn to_pasted_text(bytes: &[u8]) -> String {
    let text = bytes
        .strip_prefix(b"\x1b[200~")
        .and_then(|rest| rest.strip_suffix(b"\x1b[201~"))
        .unwrap_or(bytes);
    String::from_utf8_lossy(text).replace('\r', "\n")
}
```

In `src/agent/mod.rs`, replace:

```rust
mod input;
```

with:

```rust
#[cfg(test)]
pub(crate) mod input_test_support;
```

In `src/agent/mod.rs`, replace:

```rust
mod preflight;
```

with:

```rust
mod preflight;
mod reference;
```

In `src/agent/mod.rs`, replace:

```rust
pub use crate::access::AccessPolicy;
```

with:

```rust
pub use crate::access::AccessPolicy;
pub use avandar_tui_kit::agent::{InputSequence, InputWrite};
```

In `src/agent/mod.rs`, delete:

```rust
pub use input::{InputSequence, InputWrite};
```

In `src/agent/frontend.rs`, replace:

```rust

use avandar_tui_kit::pty::PaneEnvironment;
```

with:

```rust

pub(crate) use avandar_tui_kit::agent::quote_for_sh as shell_quote;
use avandar_tui_kit::pty::PaneEnvironment;
```

In `src/agent/frontend.rs`, replace:

```rust
    /// Translate one semantic input action into an atomic terminal sequence.
    fn input_for(&self, action: AgentAction<'_>) -> Result<InputSequence, AgentError>;
```

with:

```rust
    /// Translate one semantic input action into an atomic terminal sequence. The
    /// toolkit knows each agent's keys, so only a test double says its own.
    fn input_for(&self, action: AgentAction<'_>) -> Result<InputSequence, AgentError> {
        super::reference::input_for(self.kind(), action)
    }
```

In `src/agent/frontend.rs`, delete:

```rust
}

pub(crate) fn shell_quote(value: &str) -> String {
    let single_quote_bytes = value
        .len()
        .saturating_add(
            value
                .bytes()
                .filter(|byte| *byte == b'\'')
                .count()
                .saturating_mul(3),
        )
        .saturating_add(2);
    let double_quote_bytes = value
        .len()
        .saturating_add(
            value
                .bytes()
                .filter(|byte| matches!(*byte, b'\\' | b'"' | b'$' | b'`'))
                .count(),
        )
        .saturating_add(2);

    if double_quote_bytes < single_quote_bytes {
        let mut quoted = String::with_capacity(double_quote_bytes);
        quoted.push('"');
        for character in value.chars() {
            if matches!(character, '\\' | '"' | '$' | '`') {
                quoted.push('\\');
            }
            quoted.push(character);
        }
        quoted.push('"');
        return quoted;
    }

    let escaped = value.replace('\'', "'\\''");
    format!("'{escaped}'")
```

In `src/agent/claude.rs`, replace:

```rust
    InputSequence, LaunchRequest, LaunchSpec, SessionPlan,
```

with:

```rust
    LaunchRequest, LaunchSpec, SessionPlan,
```

In `src/agent/claude.rs`, delete:

```rust
    fn input_for(
        &self,
        action: crate::agent::AgentAction<'_>,
    ) -> Result<InputSequence, AgentError> {
        Ok(match action {
            crate::agent::AgentAction::TypeText(text) => InputSequence::text(text),
            crate::agent::AgentAction::SubmitNow => InputSequence::bytes(b"\r"),
            crate::agent::AgentAction::FollowUpAfterActiveTurn(text) => {
                InputSequence::text_then_key(text, b"\r")
            }
            crate::agent::AgentAction::StartNewSession => InputSequence::bytes(b"/new\r"),
        })
    }

```

In `src/agent/codex.rs`, replace:

```rust
    InputSequence, LaunchRequest, LaunchSpec, SessionPlan,
```

with:

```rust
    LaunchRequest, LaunchSpec, SessionPlan,
```

In `src/agent/codex.rs`, delete:

```rust
    fn input_for(
        &self,
        action: crate::agent::AgentAction<'_>,
    ) -> Result<InputSequence, AgentError> {
        Ok(match action {
            crate::agent::AgentAction::TypeText(text) => InputSequence::text(text),
            crate::agent::AgentAction::SubmitNow => InputSequence::bytes(b"\r"),
            crate::agent::AgentAction::FollowUpAfterActiveTurn(text) => {
                InputSequence::text_then_key(text, b"\t")
            }
            crate::agent::AgentAction::StartNewSession => InputSequence::bytes(b"/new\t"),
        })
    }

```

In `src/agent/opencode.rs`, replace:

```rust
    InputSequence, LaunchRequest, LaunchSpec, SessionPlan,
```

with:

```rust
    LaunchRequest, LaunchSpec, SessionPlan,
```

In `src/agent/opencode.rs`, delete:

```rust
    fn input_for(
        &self,
        action: crate::agent::AgentAction<'_>,
    ) -> Result<InputSequence, AgentError> {
        Ok(match action {
            crate::agent::AgentAction::TypeText(text) => InputSequence::text(text),
            crate::agent::AgentAction::SubmitNow => InputSequence::bytes(b"\r"),
            crate::agent::AgentAction::FollowUpAfterActiveTurn(text) => {
                InputSequence::text_then_key(text, b"\r")
            }
            crate::agent::AgentAction::StartNewSession => InputSequence::bytes_then_key(b"/new", b"\r"),
        })
    }

```

In `src/agent/pi.rs`, replace:

```rust
    InputSequence, LaunchRequest, LaunchSpec, SessionPlan,
```

with:

```rust
    LaunchRequest, LaunchSpec, SessionPlan,
```

In `src/agent/pi.rs`, delete:

```rust

/// Alt+Enter as a kitty-protocol CSI u sequence (codepoint 13, modifier
/// `1 + alt`), which pi decodes as `alt+enter` with or without that protocol
/// active.
const ALT_ENTER: &[u8] = b"\x1b[13;3u";
```

In `src/agent/pi.rs`, delete:

```rust
    fn input_for(
        &self,
        action: crate::agent::AgentAction<'_>,
    ) -> Result<InputSequence, AgentError> {
        Ok(match action {
            crate::agent::AgentAction::TypeText(text) => InputSequence::text(text),
            crate::agent::AgentAction::SubmitNow => InputSequence::bytes(b"\r"),
            // Alt+Enter, pi's follow-up queue: delivered once the agent has
            // finished all of its work, and treated as an ordinary submit when
            // pi is idle. Enter would instead *steer* a running turn, folding
            // Brain's separate request into whatever pi is already doing.
            //
            // Sent as the CSI u encoding rather than `ESC CR`, because pi reads
            // `ESC CR` as shift+enter (a newline, not a submit) whenever its
            // kitty keyboard protocol is active.
            crate::agent::AgentAction::FollowUpAfterActiveTurn(text) => {
                InputSequence::text_then_key(text, ALT_ENTER)
            }
            crate::agent::AgentAction::StartNewSession => InputSequence::bytes(b"/new\r"),
        })
    }

```

In `src/agent/controller/mod.rs`, replace:

```rust
        self.send(InputSequence::bytes(bytes)).map(|()| true)
```

with:

```rust
        self.send(InputSequence::from_keys(bytes)).map(|()| true)
```

In `src/agent/controller/mod.rs`, replace:

```rust
        self.send(InputSequence::bytes(paste_to_bytes(
```

with:

```rust
        self.send(InputSequence::from_keys(paste_to_bytes(
```

In `src/agent/controller/mod.rs`, replace:

```rust
        let bytes = sequence.flattened();
        crate::logging::log(format!(
            "agent follow-up delivery: {} bytes in {} write(s) paste_opened={} paste_closed={}",
            bytes.len(),
            sequence.writes().len(),
            bytes.starts_with(b"\x1b[200~"),
            bytes.windows(6).any(|window| window == b"\x1b[201~"),
```

with:

```rust
        let writes = sequence.writes();
        let byte_count: usize = writes.iter().map(|write| write.bytes.len()).sum();
        crate::logging::log(format!(
            "agent follow-up delivery: {byte_count} bytes in {} write(s)",
            writes.len(),
```

- [ ] **Step 5: Quote a link for the person's own shell**

This line is typed into a shell the person has open, which may be fish. It is the
one place where `sh`'s shorter form is wrong.

In `src/open_target.rs`, replace:

```rust
use anyhow::{Result, bail};
```

with:

```rust
use anyhow::{Result, bail};
use avandar_tui_kit::agent::quote_for_user_shell;
```

In `src/open_target.rs`, delete:

```rust
/// Single-quote a string for safe inclusion in a `sh`/`zsh` command line.
fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

```

In `src/open_target.rs`, replace:

```rust
    let dir = shell_quote(&dir.display().to_string());
    let file = shell_quote(&file.display().to_string());
```

with:

```rust
    let dir = quote_for_user_shell(&dir.display().to_string());
    let file = quote_for_user_shell(&file.display().to_string());
```

In `src/open_target.rs`, replace:

```rust
                shell_quote(&protection.brain.display().to_string()),
                shell_quote(&protection.workspace),
```

with:

```rust
                quote_for_user_shell(&protection.brain.display().to_string()),
                quote_for_user_shell(&protection.workspace),
```

- [ ] **Step 6: Follow the new names in the tests**

In `src/agent/adapter_tests.rs`, replace:

```rust
        },
```

with:

```rust
        },
        input_test_support::paste_then_key,
```

In `src/agent/adapter_tests.rs`, replace:

```rust
        claude.input_for(AgentAction::SubmitNow),
        Ok(InputSequence::bytes(b"\r"))
```

with:

```rust
        claude.input_for(AgentAction::SubmitNow),
        Ok(InputSequence::from_keys(b"\r"))
```

In `src/agent/adapter_tests.rs`, replace:

```rust
        codex.input_for(AgentAction::SubmitNow),
        Ok(InputSequence::bytes(b"\r"))
```

with:

```rust
        codex.input_for(AgentAction::SubmitNow),
        Ok(InputSequence::from_keys(b"\r"))
```

In `src/agent/adapter_tests.rs`, replace:

```rust
        Ok(InputSequence::text_then_key("next", b"\r"))
```

with:

```rust
        Ok(paste_then_key("next", b"\r"))
```

In `src/agent/adapter_tests.rs`, replace:

```rust
        Ok(InputSequence::text_then_key("next", b"\t"))
```

with:

```rust
        Ok(paste_then_key("next", b"\t"))
```

In `src/agent/adapter_tests.rs`, replace:

```rust
        Ok(InputSequence::bytes(b"/new\r"))
```

with:

```rust
        Ok(InputSequence::from_keys(b"/new\r"))
```

In `src/agent/adapter_tests.rs`, replace:

```rust
        Ok(InputSequence::bytes(b"/new\t"))
```

with:

```rust
        Ok(InputSequence::from_keys(b"/new\t"))
```

In `src/agent/adapter_tests/contract.rs`, replace:

```rust
        LaunchSpec, OpenCodeFrontend, PiFrontend, SessionScope, SessionStore,
```

with:

```rust
        LaunchSpec, OpenCodeFrontend, PiFrontend, SessionScope, SessionStore,
        input_test_support::to_bytes,
```

In `src/agent/adapter_tests/contract.rs`, replace:

```rust
            Ok(InputSequence::bytes(case.submit)),
```

with:

```rust
            Ok(InputSequence::from_keys(case.submit)),
```

In `src/agent/adapter_tests/contract.rs`, replace:

```rust
            follow_up.flattened(),
```

with:

```rust
            to_bytes(&follow_up),
```

In `src/agent/adapter_tests/contract.rs`, replace:

```rust
            new_session.flattened(),
```

with:

```rust
            to_bytes(&new_session),
```

In `src/agent/adapter_tests/contract.rs`, replace:

```rust
                InputSequence::bytes(case.new_session),
```

with:

```rust
                InputSequence::from_keys(case.new_session),
```

In `src/agent/controller/preparation/tests.rs`, replace:

```rust
        Ok(InputSequence::bytes(b""))
```

with:

```rust
        Ok(InputSequence::default())
```

In `src/agent/controller/test_support.rs`, replace:

```rust
        LaunchRequest, LaunchSpec, SessionPlan,
```

with:

```rust
        LaunchRequest, LaunchSpec, SessionPlan,
        input_test_support::{paste, paste_then_key, to_bytes, to_pasted_text},
```

In `src/agent/controller/test_support.rs`, replace:

```rust
            AgentAction::TypeText(text) => InputSequence::text(text),
            AgentAction::SubmitNow => {
                self.recording.record(Event::Submit);
                InputSequence::bytes(b"\x1dsubmit")
            }
            AgentAction::FollowUpAfterActiveTurn(text) => {
                InputSequence::text_then_key(text, QUEUE_MARKER)
            }
            AgentAction::StartNewSession => {
                self.recording.record(Event::FrontendNewSession);
                InputSequence::bytes(NEW_SESSION_MARKER)
```

with:

```rust
            AgentAction::TypeText(text) => paste(text),
            AgentAction::SubmitNow => {
                self.recording.record(Event::Submit);
                InputSequence::from_keys(b"\x1dsubmit")
            }
            AgentAction::FollowUpAfterActiveTurn(text) => paste_then_key(text, QUEUE_MARKER),
            AgentAction::StartNewSession => {
                self.recording.record(Event::FrontendNewSession);
                InputSequence::from_keys(NEW_SESSION_MARKER)
```

In `src/agent/controller/test_support.rs`, replace:

```rust
        if input == InputSequence::bytes(NEW_SESSION_MARKER) {
```

with:

```rust
        if input == InputSequence::from_keys(NEW_SESSION_MARKER) {
```

In `src/agent/controller/test_support.rs`, replace:

```rust
        let bytes = input.flattened();
```

with:

```rust
        let bytes = to_bytes(&input);
```

In `src/agent/controller/test_support.rs`, replace:

```rust
                crate::agent::input::paste_payload(text)
```

with:

```rust
                to_pasted_text(text)
```

In `src/agent/controller/test_support.rs`, replace:

```rust
            let text = crate::agent::input::paste_payload(&bytes);
```

with:

```rust
            let text = to_pasted_text(&bytes);
```

In `src/agent/controller/tests.rs`, replace:

```rust
            Event::FrontendNewSession,
            Event::TransportNewSession(InputSequence::bytes(NEW_SESSION_MARKER)),
            Event::Shutdown,
```

with:

```rust
            Event::FrontendNewSession,
            Event::TransportNewSession(InputSequence::from_keys(NEW_SESSION_MARKER)),
            Event::Shutdown,
```

In `src/agent/controller/tests.rs`, replace:

```rust
            Event::FrontendNewSession,
            Event::TransportNewSession(InputSequence::bytes(NEW_SESSION_MARKER)),
        ]
```

with:

```rust
            Event::FrontendNewSession,
            Event::TransportNewSession(InputSequence::from_keys(NEW_SESSION_MARKER)),
        ]
```

In `src/agent/pane/tests.rs`, replace:

```rust
        pane.send(InputSequence::bytes(b"early")),
```

with:

```rust
        pane.send(InputSequence::from_keys(b"early")),
```

In `src/agent/pane/tests.rs`, replace:

```rust
        ended.send(InputSequence::bytes(b"late")),
```

with:

```rust
        ended.send(InputSequence::from_keys(b"late")),
```

In `src/tui/app_brain/tests/fixtures/recording.rs`, replace:

```rust
use crate::agent::pane::test_support::ended_status;
```

with:

```rust
use crate::agent::{
    input_test_support::{paste, paste_then_key, to_bytes},
    pane::test_support::ended_status,
};
```

In `src/tui/app_brain/tests/fixtures/recording.rs`, replace:

```rust
            crate::agent::AgentAction::TypeText(text) => InputSequence::text(text),
            crate::agent::AgentAction::SubmitNow => {
                self.recording.record(ControllerEvent::SubmitNow);
                InputSequence::bytes(b"\r")
```

with:

```rust
            crate::agent::AgentAction::TypeText(text) => paste(text),
            crate::agent::AgentAction::SubmitNow => {
                self.recording.record(ControllerEvent::SubmitNow);
                InputSequence::from_keys(b"\r")
```

In `src/tui/app_brain/tests/fixtures/recording.rs`, replace:

```rust
                InputSequence::text_then_key(text, b"\x1dqueue")
```

with:

```rust
                paste_then_key(text, b"\x1dqueue")
```

In `src/tui/app_brain/tests/fixtures/recording.rs`, replace:

```rust
                InputSequence::bytes(b"/new\r")
```

with:

```rust
                InputSequence::from_keys(b"/new\r")
```

In `src/tui/app_brain/tests/fixtures/recording.rs`, replace:

```rust
        if input.flattened().ends_with(b"\x1dqueue") {
```

with:

```rust
        if to_bytes(&input).ends_with(b"\x1dqueue") {
```

In `src/tui/app_brain/tests/fixtures/recording.rs`, replace:

```rust
            .push(input.flattened());
```

with:

```rust
            .push(to_bytes(&input));
```

In `src/tui/app_brain/tests/manual_session/readiness_queue/mod.rs`, replace:

```rust
        self.sends
            .lock()
            .unwrap()
            .push(String::from_utf8_lossy(&input.flattened()).into_owned());
```

with:

```rust
        self.sends.lock().unwrap().push(
            String::from_utf8_lossy(&crate::agent::input_test_support::to_bytes(&input))
                .into_owned(),
        );
```

In `src/tui/receiver/failure_tests.rs`, replace:

```rust
        Ok(InputSequence::bytes([]))
```

with:

```rust
        Ok(InputSequence::default())
```

In `tests/pi_acceptance.rs`, replace:

```rust
        stdin
            .write_all(&input.flattened())
```

with:

```rust
        input
            .writes()
            .iter()
            .try_for_each(|write| stdin.write_all(&write.bytes))
```

- [ ] **Step 7: Watch them pass**

Run:

```sh
cargo test --profile fast-test --lib agent::
cargo test --profile fast-test --lib open_target
cargo test --profile fast-test --lib app_brain
cargo test --profile fast-test --test pi_acceptance --test access_boundary
```

Expected: PASS.

- [ ] **Step 8: Bring the docs along**

In `docs/integrations.md`, replace:

```markdown
(`ESC[200~` … `ESC[201~`, DEC mode 2004, in `src/agent/input.rs`), exactly as a
```

with:

```markdown
(`ESC[200~` … `ESC[201~`, DEC mode 2004, built by the toolkit), exactly as a
```

In `docs/integrations.md`, replace:

```markdown
remainder execute as keystrokes.

The paste and the submit key are **two separate writes**, and the key waits
`PASTE_SETTLE` (400 ms, `src/agent/input.rs`) before it goes out. A frontend
```

with:

```markdown
remainder execute as keystrokes. A payload with nothing else in it is refused:
its submit key would send what the person has already typed.

The paste and the submit key are **two separate writes**, and the key waits
`DEFAULT_SUBMIT_SETTLE` (400 ms, in the toolkit) before it goes out. A frontend
```

In `docs/integrations.md`, replace:

```markdown
(`/new` + `CR`) uses the same two-write pacing (`InputSequence::bytes_then_key`)
```

with:

```markdown
(`/new` + `CR`) uses the same two-write pacing
```

In `docs/decisions.md`, replace:

```markdown
a paced `InputSequence` (bracketed paste followed after `PASTE_SETTLE` by the
```

with:

```markdown
a paced `InputSequence` (bracketed paste followed after the submit settle by the
```

In `docs/architecture.md`, replace:

```markdown
their adapter-side constructors remain internal. `input`,
`session`, and `hooks` own the shared input, validated session-plan, completion,
and hook metadata values. `session` owns the canonical `AgentKind` identity,
```

with:

```markdown
their adapter-side constructors remain internal. The input values are the
toolkit's own. `reference` holds the toolkit's adapter for each agent, which
knows that agent's keys and flags. `session` and `hooks` own the validated
session-plan, completion, and hook metadata values. `session` owns the canonical `AgentKind` identity,
```

In `docs/architecture.md`, replace:

```markdown
`opencode`, and `pi` own launch syntax, input sequences, completion, transcript
```

with:

```markdown
`opencode`, and `pi` own what brain adds to a launch, completion, transcript
```

In `docs/adding-an-agent-frontend.md`, replace:

```markdown
| What are its **keystrokes** for submit, for a follow-up while a turn is running, and for starting a new conversation? | `AgentAction` | `input_for` |
```

with:

```markdown
| What are its **keystrokes** for submit, for a follow-up while a turn is running, and for starting a new conversation? | `AgentAction` | the toolkit's adapter, in `reference.rs` |
```

In `docs/adding-an-agent-frontend.md`, replace:

```markdown
| `input_for` | one atomic terminal sequence per `AgentAction` |
```

with:

```markdown
| `input_for` | nothing to write: the default asks the toolkit's adapter that `reference.rs` names for this kind |
```

In `docs/adding-an-agent-frontend.md`, replace:

```markdown
| Adapter | `src/agent/<name>.rs` |
```

with:

```markdown
| Adapter | `src/agent/<name>.rs` |
| The toolkit's adapter for each kind | `src/agent/reference.rs` |
```

- [ ] **Step 9: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add Cargo.toml Cargo.lock src docs tests
git commit -m "refactor: let the toolkit write what an agent is typed (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 2: Is a command plain?

**Files:** Create `tests/workspace_capabilities/flag_like_values.rs`. Change
`src/agent/direct_command.rs`, `src/agent/direct_command/tests.rs`,
`src/agent/claude.rs`, `src/agent/pi.rs`, `src/agent/reference.rs`,
`tests/workspace_capabilities.rs`, `docs/architecture.md`.

- [ ] **Step 1: Write the failing tests**

The flags brain adds are the question now, and the toolkit knows the agent's own.
One answer changes: a value that looks like one of the flags counts as one. The
answer goes into brain's report and nowhere else. Every launch has the configured
command and brain's arguments, whatever the answer is.

Create `tests/workspace_capabilities/flag_like_values.rs`:

```rust
//! A value in the configured command that looks like a flag brain adds.

use std::sync::Arc;

use brain::{
    access::{AccessMode, CapabilityEnforcement, MachineCapabilityEnvironment, capability_plan},
    agent::{AgentKind, AgentSession, LaunchRequest, LaunchSpec, SessionPlan},
    config::Config,
    workspace::WorkspaceContext,
};

use super::support::{
    actor, compiled_fixture::repo_fake_bin, family_id, launch_spec, temporary_workspace,
};

/// A launch with one tool server and one skill that a person chose.
fn launch(workspace: &Arc<WorkspaceContext>, kind: AgentKind, command: &str) -> LaunchSpec {
    let config = Config {
        access_mode: AccessMode::WorkspaceOnly,
        allowed_mcps: vec!["notion".to_owned()],
        allowed_skills: vec!["todo".to_owned()],
        ..Config::default()
    };
    let servers = serde_json::json!({
        "mcps": [{"name": "notion", "url": "https://notion.example.test/mcp"}]
    });
    let machine = MachineCapabilityEnvironment::from_value(family_id(), servers)
        .expect("machine capability environment");
    let session = AgentSession::new("3f2b8c1e-7a44-4b0e-9d21-5c6f0a9b1e77").expect("session");
    let request = LaunchRequest::from_trusted_context(
        Arc::clone(workspace),
        actor(),
        SessionPlan::fresh(session),
        None,
        AccessMode::WorkspaceOnly,
    )
    .with_capability_plan(capability_plan(&config, &machine).expect("capability plan"));
    launch_spec(kind, command, &request).expect("a launch")
}

/// The flags after the configured command, which ends in `value`. Their values hold
/// the paths of one launch.
fn own_flags<'a>(launch: &'a str, value: &str) -> Vec<&'a str> {
    let (_, arguments) = launch.split_once(value).expect("the configured value");
    let words = arguments.split_whitespace();
    words.filter(|word| word.starts_with("--")).collect()
}

/// brain cannot tell the value from the flag, so it claims less. It starts the same
/// command, with all of its own arguments.
#[test]
fn a_claude_value_that_looks_like_a_flag_changes_the_report_and_not_the_launch() {
    let (_home, workspace) = temporary_workspace();
    let plain_spec = launch(&workspace, AgentKind::Claude, "claude --model sonnet");
    let flag_like_spec = launch(&workspace, AgentKind::Claude, "claude --model --bare");

    let enforced = |spec: &LaunchSpec| spec.capabilities.mcps.enforcement("notion");
    assert_eq!(
        [enforced(&plain_spec), enforced(&flag_like_spec)],
        [
            Some(CapabilityEnforcement::StrictlySelected),
            Some(CapabilityEnforcement::AdvisoryOnly)
        ]
    );
    assert!(flag_like_spec.command.contains("--model=--bare"));
    let flags = own_flags(&flag_like_spec.command, "--bare");
    assert!(flags.contains(&"--strict-mcp-config"), "{flags:?}");
    assert_eq!(flags, own_flags(&plain_spec.command, "sonnet"));
}

#[test]
fn a_pi_value_that_looks_like_a_flag_changes_the_report_and_not_the_launch() {
    let (_home, workspace) = temporary_workspace();
    let pi = repo_fake_bin("pi/fake_pi.sh", "pi").display().to_string();
    let plain_spec = launch(&workspace, AgentKind::Pi, &format!("{pi} --theme light"));
    let flag_like_spec = launch(
        &workspace,
        AgentKind::Pi,
        &format!("{pi} --theme --no-skills"),
    );

    let enforced = |spec: &LaunchSpec| spec.capabilities.skills.enforcement("todo");
    assert_eq!(
        [enforced(&plain_spec), enforced(&flag_like_spec)],
        [
            Some(CapabilityEnforcement::StrictlySelected),
            Some(CapabilityEnforcement::AdvisoryOnly)
        ]
    );
    assert!(flag_like_spec.command.contains("--theme=--no-skills"));
    let flags = own_flags(&flag_like_spec.command, "--no-skills");
    assert!(flags.contains(&"--no-skills"), "{flags:?}");
    assert_eq!(flags, own_flags(&plain_spec.command, "light"));
}
```

In `tests/workspace_capabilities.rs`, before:

```rust
#[path = "workspace_capabilities/frontend_claude.rs"]
```

add:

```rust
#[path = "workspace_capabilities/flag_like_values.rs"]
mod flag_like_values;
```

In `src/agent/direct_command/tests.rs`, replace:

```rust

const CLAUDE_FLAGS: [&str; 7] = [
    "--",
    "--mcp-config",
    "--strict-mcp-config",
    "--append-system-prompt",
    "--session-id",
    "--resume",
    "--bare",
];

const PI_FLAGS: [&str; 6] = [
    "--",
    "--session-id",
    "--append-system-prompt",
    "--skill",
    "--no-skills",
    "--extension",
];
```

with:

```rust
use crate::agent::AgentKind;

const CLAUDE_FLAGS: [&str; 3] = ["--mcp-config", "--strict-mcp-config", "--bare"];

const PI_FLAGS: [&str; 5] = ["--skill", "--no-skills", "-ns", "--extension", "-e"];
```

In `src/agent/direct_command/tests.rs`, replace:

```rust
    assert!(is_direct_invocation("claude", "claude", &CLAUDE_FLAGS));
    assert!(is_direct_invocation(
        "/opt/homebrew/bin/claude --dangerously-skip-permissions",
```

with:

```rust
    assert!(is_direct_invocation(
        AgentKind::Claude,
```

In `src/agent/direct_command/tests.rs`, replace:

```rust
    assert!(is_direct_invocation("pi", "pi", &PI_FLAGS));
    assert!(is_direct_invocation(
        "pi --model 'anthropic/claude-opus-5'",
        "pi",
```

with:

```rust
    assert!(is_direct_invocation(
        AgentKind::Claude,
        "/opt/homebrew/bin/claude --dangerously-skip-permissions",
        &CLAUDE_FLAGS
    ));
    assert!(is_direct_invocation(AgentKind::Pi, "pi", &PI_FLAGS));
    assert!(is_direct_invocation(
        AgentKind::Pi,
        "pi --model 'anthropic/claude-opus-5'",
```

In `src/agent/direct_command/tests.rs`, replace:

```rust
    assert!(!is_direct_invocation("pi --skill /skills", "pi", &PI_FLAGS));
    assert!(!is_direct_invocation("pi -ns", "pi", &PI_FLAGS));
    assert!(!is_direct_invocation("pi -e /custom.ts", "pi", &PI_FLAGS));
    assert!(is_direct_invocation(
        "pi --model --no-skills",
        "pi",
        &PI_FLAGS
    ));
    assert!(!is_direct_invocation("claude -r abc", "claude", &CLAUDE_FLAGS));
    assert!(is_direct_invocation(
        "claude --model --bare",
        "claude",
```

with:

```rust
    assert!(!is_direct_invocation(
        AgentKind::Pi,
        "pi --skill /skills",
        &PI_FLAGS
    ));
    assert!(!is_direct_invocation(AgentKind::Pi, "pi -ns", &PI_FLAGS));
    assert!(!is_direct_invocation(
        AgentKind::Pi,
        "pi -e /custom.ts",
        &PI_FLAGS
    ));
    assert!(!is_direct_invocation(
        AgentKind::Claude,
        "claude -r abc",
```

In `src/agent/direct_command/tests.rs`, replace:

```rust
        "claude --model sonnet",
        "claude",
```

with:

```rust
        AgentKind::Claude,
        "claude --model sonnet",
```

In `src/agent/direct_command/tests.rs`, replace:

```rust
        assert!(
            !is_direct_invocation(command, "pi", &PI_FLAGS),
            "{command} passes a flag Brain owns"
```

with:

```rust
        assert!(
            !is_direct_invocation(AgentKind::Pi, command, &PI_FLAGS),
            "{command} passes a flag Brain owns"
```

In `src/agent/direct_command/tests.rs`, replace:

```rust
#[test]
fn a_different_executable_is_never_direct() {
    assert!(!is_direct_invocation("pi-wrapper", "pi", &PI_FLAGS));
    assert!(!is_direct_invocation("npx pi", "pi", &PI_FLAGS));
```

with:

```rust
/// The question is asked of the words, not of a grammar. Where a value looks like
/// a flag, the answer is the cautious one: the report says less, never too much.
#[test]
fn a_value_that_looks_like_an_owned_flag_counts_as_one() {
    assert!(!is_direct_invocation(
        AgentKind::Pi,
        "pi --model --no-skills",
        &PI_FLAGS
    ));
    assert!(!is_direct_invocation(
        AgentKind::Claude,
        "claude --model --bare",
        &CLAUDE_FLAGS
    ));
}

#[test]
fn a_different_executable_is_never_direct() {
    assert!(!is_direct_invocation(
        AgentKind::Pi,
        "pi-wrapper",
        &PI_FLAGS
    ));
    assert!(!is_direct_invocation(AgentKind::Pi, "npx pi", &PI_FLAGS));
```

In `src/agent/direct_command/tests.rs`, replace:

```rust
        assert!(
            !is_direct_invocation(command, "pi", &PI_FLAGS),
            "{command} is not a plain word list"
```

with:

```rust
        assert!(
            !is_direct_invocation(AgentKind::Pi, command, &PI_FLAGS),
            "{command} is not a plain word list"
```

In `src/agent/direct_command/tests.rs`, replace:

```rust
    assert!(!is_direct_invocation("   ", "pi", &PI_FLAGS));
```

with:

```rust
    assert!(!is_direct_invocation(AgentKind::Pi, "   ", &PI_FLAGS));
```

- [ ] **Step 2: Watch them fail**

Run:

```sh
cargo test --profile fast-test --test workspace_capabilities flag_like_values
cargo test --profile fast-test --lib direct_command
```

Expected: FAIL. In the first, both flag-like values are reported as
`StrictlySelected`. The second does not compile, with `mismatched types`:
`is_direct_invocation` takes a command and a name.

- [ ] **Step 3: Ask the toolkit**

In `src/agent/direct_command.rs`, replace:

```rust
mod tests;
```

with:

```rust
mod tests;

use avandar_tui_kit::agent::{CommandShape, CommandSyntax, inspect_command};
```

In `src/agent/direct_command.rs`, replace:

```rust
/// Whether `command` is a direct invocation of `executable` that leaves every
/// flag in `owned_flags` for Brain to supply.
///
/// `--` is treated as owned whenever it appears in `owned_flags`: a command
/// that already ends option parsing cannot receive Brain's own arguments.
pub(super) fn is_direct_invocation(command: &str, executable: &str, owned_flags: &[&str]) -> bool {
    let kind = AgentKind::ALL
        .into_iter()
        .find(|candidate| crate::agent::registration(*candidate).command_grammar().executable == executable);
    if let Some(kind) = kind {
        let Ok(parsed) = parse_launch(kind, command) else {
            return false;
        };
        if parsed.is_wrapper() || !parsed.assignments.is_empty() {
            return false;
        }
        return !parsed.args.iter().any(|argument| {
            let head = argument.split_once('=').map_or(argument.as_str(), |(h, _)| h);
            owned_flags.contains(&head)
        });
    }
    let Some(arguments) = parse(command) else {
        return false;
    };
    let Some(program) = arguments.first() else {
        return false;
    };
    if std::path::Path::new(program)
        .file_name()
        .and_then(|name| name.to_str())
        != Some(executable)
    {
        return false;
    }
    !arguments.iter().skip(1).any(|argument| {
        owned_flags.iter().any(|flag| {
            argument == flag || (*flag != "--" && argument.starts_with(&format!("{flag}=")))
        })
    })
```

with:

```rust
/// Whether `command` starts `kind`'s own program and leaves to brain and the
/// toolkit every flag they add.
///
/// `brain_flags` has each flag only brain adds, in every spelling. The toolkit
/// knows the agent's own, and that nothing can be added behind a bare `--`.
pub(super) fn is_direct_invocation(kind: AgentKind, command: &str, brain_flags: &[&str]) -> bool {
    let adapter = super::reference::reference_adapter(kind);
    let CommandShape::Plain { arguments, .. } =
        inspect_command(command, adapter, CommandSyntax::Posix)
    else {
        return false;
    };
    !command.trim().is_empty()
        && !arguments.iter().any(|argument| {
            let flag = argument.split('=').next().unwrap_or_default();
            brain_flags.contains(&flag)
        })
```

In `src/agent/reference.rs`, replace:

```rust
fn reference_adapter(kind: AgentKind) -> &'static dyn AgentAdapter {
```

with:

```rust
pub(super) fn reference_adapter(kind: AgentKind) -> &'static dyn AgentAdapter {
```

In `src/agent/claude.rs`, replace:

```rust
    LaunchRequest, LaunchSpec, SessionPlan,
```

with:

```rust
    LaunchRequest, LaunchSpec, SessionPlan,
    direct_command::is_direct_invocation,
```

In `src/agent/claude.rs`, replace:

```rust
        if is_direct_claude_invocation(command) {
```

with:

```rust
        if is_direct_invocation(AgentKind::Claude, command, &BRAIN_FLAGS) {
```

In `src/agent/claude.rs`, replace:

```rust
/// Flags Brain appends to a Claude launch. A configured command that already
/// carries one of them is a wrapper Brain cannot reason about.
const CLAUDE_OWNED_FLAGS: [&str; 7] = [
    "--",
    "--mcp-config",
    "--strict-mcp-config",
    "--append-system-prompt",
    "--session-id",
    "--resume",
    "--bare",
];

fn is_direct_claude_invocation(command: &str) -> bool {
    crate::agent::direct_command::is_direct_invocation(command, "claude", &CLAUDE_OWNED_FLAGS)
}
```

with:

```rust
/// Flags only Brain appends to a Claude launch. A configured command that already
/// carries one of them is a wrapper Brain cannot reason about.
const BRAIN_FLAGS: [&str; 3] = ["--mcp-config", "--strict-mcp-config", "--bare"];
```

In `src/agent/pi.rs`, replace:

```rust
    LaunchRequest, LaunchSpec, SessionPlan,
```

with:

```rust
    LaunchRequest, LaunchSpec, SessionPlan,
    direct_command::is_direct_invocation,
```

In `src/agent/pi.rs`, replace:

```rust
/// Flags Brain appends to a pi launch. A configured command that already
/// carries one of them is a wrapper whose selection Brain cannot vouch for.
const PI_OWNED_FLAGS: [&str; 7] = [
    "--",
    "--session-id",
    "--append-system-prompt",
    "--skill",
    "--no-skills",
    "--no-approve",
    "--extension",
```

with:

```rust
/// Flags only Brain appends to a pi launch. A configured command that already
/// carries one of them is a wrapper whose selection Brain cannot vouch for.
const BRAIN_FLAGS: [&str; 7] = [
    "--skill",
    "--no-skills",
    "-ns",
    "--no-approve",
    "-na",
    "--extension",
    "-e",
```

In `src/agent/pi.rs`, replace:

```rust
        if is_direct_pi_invocation(command) {
```

with:

```rust
        if is_direct_invocation(AgentKind::Pi, command, &BRAIN_FLAGS) {
```

In `src/agent/pi.rs`, delete:

```rust
}

fn is_direct_pi_invocation(command: &str) -> bool {
    crate::agent::direct_command::is_direct_invocation(command, "pi", &PI_OWNED_FLAGS)
```

- [ ] **Step 4: Watch them pass**

Run:

```sh
cargo test --profile fast-test --lib agent::
cargo test --profile fast-test --test workspace_capabilities
```

Expected: PASS.

- [ ] **Step 5: Bring the docs along**

In `docs/architecture.md`, replace:

```markdown
is the single parser behind `parse_launch`, the compatibility builder
`session::build_llm_command`, and every "is this configured command a plain invocation
of the frontend's own executable, with none of the flags Brain appends" question, so
Claude's MCP evidence and pi's skill evidence cannot drift apart. `registry` (including
```

with:

```markdown
is the single parser behind `parse_launch` and the compatibility builder
`session::build_llm_command`. It also answers whether a configured command is a plain
invocation of the frontend's own executable with none of the flags Brain appends. The
toolkit's `inspect_command` reads the words for that one answer, so Claude's MCP evidence
and pi's skill evidence cannot drift apart. A flag's value that looks like one of
those flags counts as the flag: the report then claims no strict enforcement, and the
launch is the same. `registry` (including
```

- [ ] **Step 6: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add Cargo.toml Cargo.lock src docs tests
git commit -m "refactor: ask the toolkit whether a command is plain (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 3: The toolkit builds the launch

**Files:** Create `src/agent/adapter_tests/launch.rs`. Change
`src/agent/{claude,codex,opencode,pi,pane,frontend,reference,registry,mod}.rs`,
`src/agent/pi/frontend_tests.rs`, `src/agent/controller/preparation.rs`,
`src/agent/preflight/binding.rs`, `src/session/mod.rs`,
`docs/architecture.md`, `docs/integrations.md`, `docs/decisions.md`,
`docs/adding-an-agent-frontend.md`, and every test that reads a launch.

- [ ] **Step 1: Give the tests ids an agent takes**

Claude Code takes nothing but a UUID as a new session's id. brain always sends
one. Its tests sent `fresh-1`.

Run:

```sh
ID=3f2b8c1e-7a44-4b0e-9d21-5c6f0a9b1e77
perl -pi -e "s/\b(fresh-1|uuid-1)\b/$ID/g; s/\"u\"/\"$ID\"/; s/'u' --/'$ID' --/" \
  src/agent/adapter_tests.rs src/agent/adapter_tests/contract.rs src/session/tests.rs
perl -pi -e "s/AgentSession::new\(\"(generation-test|instruction-session|fresh-session|session-1|claude-(fresh|hostile|wire-1|plain-1|setup-1)|unrestricted|acceptance-session)\"\)/AgentSession::new(\"$ID\")/" \
  src/agent/generation_tests.rs src/agent/adapter_tests/instructions.rs src/tui/event_loop/setup/tests.rs \
  src/tui/receiver/planning_tests.rs \
  tests/agent_access_adapter.rs tests/m1_release_launch_wiring.rs tests/m1_release_launch_wiring/claude_user_setup.rs \
  tests/multi_workspace_acceptance/access.rs tests/workspace_capabilities/frontend*.rs
perl -pi -e 's/^( *)SessionPlan::fresh\((AgentSession::new\("'$ID'"\)\.expect\("session"\))\),$/$1SessionPlan::fresh(\n$1    $2,\n$1),/' \
  tests/agent_access_adapter.rs
for file in src/agent/adapter_tests.rs src/agent/adapter_tests/{contract,instructions}.rs \
  tests/multi_workspace_acceptance/access.rs \
  tests/workspace_capabilities/frontend{_claude,_lifecycle,_redaction,s}.rs; do
  rustfmt --edition 2024 --emit stdout < "$file" > target/formatted.rs && cp target/formatted.rs "$file"
done
cargo test --profile fast-test --lib agent::adapter_tests
cargo test --profile fast-test --test workspace_capabilities --test agent_access_adapter
```

Expected: PASS. The files go to rustfmt through its input, because it would also
rewrite a file's child modules, which are not in its form.

- [ ] **Step 2: Write the failing tests**

In `src/agent/adapter_tests.rs`, after:

```rust
mod input;
```

add:

```rust
mod launch;
```

Create `src/agent/adapter_tests/launch.rs`:

```rust
//! What every launch is, whichever adapter builds it.

use avandar_tui_kit::agent::{LaunchCommand, SessionId};

use super::{contract::frontend_contracts, *};
use crate::agent::{AgentError, AgentKind};

/// Claude Code takes nothing but a UUID.
const FRESH_ID: &str = "3f2b8c1e-7a44-4b0e-9d21-5c6f0a9b1e77";

fn frontends() -> impl Iterator<Item = Box<dyn AgentFrontend>> {
    frontend_contracts()
        .into_iter()
        .map(|contract| (contract.frontend)(contract.configured_value))
}

/// Its transports start it as it is. A shell without a profile cannot bring
/// back a variable that brain left out.
#[test]
fn a_launch_holds_the_toolkits_own_spec() {
    for frontend in frontends() {
        let kind = frontend.kind();
        let spec = frontend
            .launch_spec(&fresh_with_prompt("Start here"))
            .expect("a launch");

        let LaunchCommand::Shell {
            shell,
            shell_arguments,
            line,
        } = &spec.launch.command
        else {
            panic!("{kind:?} is not started through a shell");
        };
        assert_eq!(shell.as_path(), std::path::Path::new("/bin/sh"), "{kind:?}");
        assert_eq!(shell_arguments, &["-c"], "{kind:?}");
        assert_eq!(line, spec.command(), "{kind:?}");
        assert!(spec.launch.has_first_prompt, "{kind:?}");
        let environment = &spec.launch.environment;
        assert_eq!(environment.values, spec.environment(), "{kind:?}");
        assert!(environment.allowed_names.is_empty(), "{kind:?}");
        assert!(environment.allowed_prefixes.is_empty(), "{kind:?}");
    }
}

/// Two agents take the id brain chose. The others say theirs when they have
/// started.
#[test]
fn a_fresh_launch_knows_its_session_when_the_agent_takes_one() {
    for frontend in frontends() {
        let kind = frontend.kind();
        let spec = frontend.launch_spec(&fresh(FRESH_ID)).expect("a launch");

        let session = spec.launch.session_id.as_ref().map(SessionId::as_str);
        let expected = matches!(kind, AgentKind::Claude | AgentKind::Pi).then_some(FRESH_ID);
        assert_eq!(session, expected, "{kind:?}");
    }
}

/// It comes from storage and from an agent, and every agent would read it as a
/// flag.
#[test]
fn a_session_id_that_reads_as_a_flag_is_refused() {
    for frontend in frontends() {
        let refused = frontend.launch_spec(&resume("--dangerously"));

        assert!(
            matches!(refused, Err(AgentError::Frontend(_))),
            "{:?}",
            frontend.kind()
        );
    }
}

/// A conversation Claude Code already has is opened by whatever id it has.
#[test]
fn only_a_new_claude_session_needs_a_uuid() {
    let claude = ClaudeFrontend::without_projects_dir("claude", "/workspaces/family".into());

    let refused = claude.launch_spec(&fresh("notes-1"));
    let resumed = claude.launch_spec(&resume("notes-1")).expect("a resume");

    assert!(matches!(refused, Err(AgentError::Frontend(_))));
    assert!(resumed.command().contains("--resume 'notes-1'"));
}

/// pi opens what follows an `@` as a file, and ends when there is none. brain
/// trims a first prompt, so white space in front of it changes nothing.
#[test]
fn a_first_prompt_that_pi_reads_as_a_file_is_refused_before_the_start() {
    let pi = crate::agent::PiFrontend::new("pi");

    for prompt in ["@sam, are you there?", " \n@sam, are you there?"] {
        let refused = pi.launch_spec(&fresh_with_prompt(prompt));

        assert!(matches!(refused, Err(AgentError::Frontend(_))));
    }
}
```

- [ ] **Step 3: Watch them fail**

Run:

```sh
cargo test --profile fast-test --lib adapter_tests::launch
```

Expected: FAIL to compile: `no field `launch` on type `LaunchSpec``.

- [ ] **Step 4: Build a launch from its parts**

brain leaves a plain flag as it is, where the toolkit quotes every word. So the
command texts that brain's tests, docs and process lists show stay the same.

In `src/agent/reference.rs`, replace:

```rust
use avandar_tui_kit::agent::{
    AgentAdapter, AgentError as ToolkitError, AgentIntent, ClaudeCodeAdapter, CodexAdapter,
    OpenCodeAdapter, PasteMode, PiAdapter,
};

use super::{AgentAction, AgentError, AgentKind, InputSequence};
```

with:

```rust
use std::path::Path;

use avandar_tui_kit::agent::{
    AgentAdapter, AgentError as ToolkitError, AgentIntent, ClaudeCodeAdapter, CodexAdapter,
    LaunchCommand, LaunchRequest, LaunchSpec, OpenCodeAdapter, PasteMode, PiAdapter, SessionId,
    SessionPlan as ToolkitPlan, build_launch_spec, quote_for_sh,
};

use super::{AgentAction, AgentError, AgentKind, AgentSession, InputSequence, SessionPlan};
```

In `src/agent/reference.rs`, replace:

```rust

/// The toolkit's error in brain's words. Its text holds no command, id or
```

with:

```rust

/// What one launch puts after the configured command.
pub(super) struct LaunchParts<'a> {
    /// The configured command, with the person's own flags.
    pub(super) command: &'a str,
    pub(super) session: &'a SessionPlan,
    /// A prompt the agent starts on. Blank counts as none.
    pub(super) first_prompt: Option<&'a str>,
    /// Text added to the agent's own system prompt.
    pub(super) system_prompt: Option<&'a str>,
    /// brain's own flags, which come before the agent's.
    pub(super) own_arguments: Vec<String>,
    /// Every variable the agent gets.
    pub(super) environment: Vec<(String, String)>,
}

impl<'a> LaunchParts<'a> {
    /// The parts every launch has.
    pub(super) const fn new(
        command: &'a str,
        session: &'a SessionPlan,
        first_prompt: Option<&'a str>,
    ) -> Self {
        Self {
            command,
            session,
            first_prompt,
            system_prompt: None,
            own_arguments: Vec::new(),
            environment: Vec::new(),
        }
    }
}

/// How to start an agent in `directory`. Starts nothing.
///
/// The toolkit names the variables each agent reads. brain has already picked
/// them and lists them one by one, so its launch passes nothing else on.
pub(super) fn build_launch(
    kind: AgentKind,
    directory: &Path,
    parts: LaunchParts<'_>,
) -> Result<LaunchSpec, AgentError> {
    let adapter = reference_adapter(kind);
    let mut request = LaunchRequest::new(directory, to_toolkit_plan(parts.session)?);
    parts.command.trim().clone_into(&mut request.command);
    request.first_prompt = parts.first_prompt.map(|prompt| prompt.trim().to_owned());
    request.system_prompt = parts.system_prompt.map(str::to_owned);
    request.extra_arguments = parts.own_arguments;
    request.environment = parts.environment;
    let mut launch =
        build_launch_spec(adapter, &request).map_err(|error| to_agent_error(&error))?;
    let LaunchCommand::Shell { line, .. } = &mut launch.command else {
        return Err(AgentError::Frontend(
            "agents are started through a shell".to_owned(),
        ));
    };
    let own = adapter
        .launch_arguments(&request)
        .map_err(|error| to_agent_error(&error))?;
    *line = to_line(&request.command, request.extra_arguments.iter().chain(&own));
    launch.environment.allowed_names.clear();
    launch.environment.allowed_prefixes.clear();
    Ok(launch)
}

/// The shell line of a launch without a directory or variables.
pub(super) fn build_shell_line(
    kind: AgentKind,
    parts: LaunchParts<'_>,
) -> Result<String, AgentError> {
    let launch = build_launch(kind, Path::new("."), parts)?;
    Ok(super::frontend::to_shell_line(&launch).to_owned())
}

fn to_toolkit_plan(plan: &SessionPlan) -> Result<ToolkitPlan, AgentError> {
    let session_id = to_session_id(plan.session())?;
    Ok(match plan {
        SessionPlan::Fresh(_) => ToolkitPlan::Fresh {
            session_id: Some(session_id),
        },
        SessionPlan::Resume(_) => ToolkitPlan::Resume { session_id },
    })
}

/// An id that starts with `-` would be read as a flag, so there is none.
pub(super) fn to_session_id(session: &AgentSession) -> Result<SessionId, AgentError> {
    SessionId::new(session.as_str()).map_err(|error| to_agent_error(&error))
}

/// The configured command as it was written, then the arguments. The toolkit
/// quotes every one of them. Here a flag and a plain word that no shell reads
/// stay as they are, so a process list shows a command that can be read.
fn to_line<'a>(configured: &str, arguments: impl Iterator<Item = &'a String>) -> String {
    arguments.fold(configured.to_owned(), |mut line, argument| {
        line.push(' ');
        if is_flag(argument) || matches!(argument.as_str(), "resume" | "brain") {
            line.push_str(argument);
        } else {
            line.push_str(&quote_for_sh(argument));
        }
        line
    })
}

fn is_flag(argument: &str) -> bool {
    argument.starts_with('-')
        && argument
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

/// The toolkit's error in brain's words. Its text holds no command, id or
```

In `src/agent/frontend.rs`, replace:

```rust
use std::{ffi::OsString, path::PathBuf, sync::Arc};

pub(crate) use avandar_tui_kit::agent::quote_for_sh as shell_quote;
```

with:

```rust
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    sync::Arc,
};

pub(crate) use avandar_tui_kit::agent::quote_for_sh as shell_quote;
use avandar_tui_kit::agent::{LaunchCommand, LaunchSpec as ToolkitLaunch};
```

In `src/agent/frontend.rs`, replace:

```rust
pub(crate) const SHELL_COMMAND_ARGUMENT_BUDGET_BYTES: usize = 96 * 1024;
```

with:

```rust
/// The longest command an agent is started with. The toolkit refuses more.
pub(crate) const SHELL_COMMAND_ARGUMENT_BUDGET_BYTES: usize =
    avandar_tui_kit::agent::MAX_COMMAND_LENGTH;
```

In `src/agent/frontend.rs`, replace:

```rust
/// A complete, frontend-specific launch description for a transport.
```

with:

```rust
/// A complete, frontend-specific launch description for a transport: what the
/// toolkit starts, with brain's records about it.
```

In `src/agent/frontend.rs`, replace:

```rust
    /// Executable shell command, including frontend-specific arguments.
    pub command: String,
    /// Working directory applied before the child process starts.
    pub cwd: PathBuf,
    /// Explicit minimal environment passed to the frontend child.
    pub environment: Vec<(String, String)>,
```

with:

```rust
    /// The shell line, its directory and every variable of the child.
    pub launch: ToolkitLaunch,
```

In `src/agent/frontend.rs`, replace:

```rust
            .field("cwd", &self.cwd)
```

with:

```rust
            .field("cwd", &self.cwd())
```

In `src/agent/frontend.rs`, replace:

```rust
                    .environment
```

with:

```rust
                    .environment()
```

In `src/agent/frontend.rs`, replace:

```rust
            .finish()
```

with:

```rust
            .finish_non_exhaustive()
    }
}

impl From<ToolkitLaunch> for LaunchSpec {
    fn from(launch: ToolkitLaunch) -> Self {
        Self {
            launch,
            hooks: HookMetadata::none(),
            capabilities: crate::access::CapabilityEnforcementReport::default(),
        }
```

In `src/agent/frontend.rs`, replace:

```rust
    /// Construct the complete transport launch description.
```

with:

```rust
    /// A launch without an adapter, for a test's own frontend.
    #[cfg(test)]
```

In `src/agent/frontend.rs`, replace:

```rust
        Self {
            command: command.into(),
            cwd,
            environment,
            hooks,
            capabilities: crate::access::CapabilityEnforcementReport::default(),
```

with:

```rust
        let command = LaunchCommand::Shell {
            shell: PathBuf::from("/bin/sh"),
            shell_arguments: vec!["-c".to_owned()],
            line: command.into(),
        };
        let mut launch = ToolkitLaunch::new(command, cwd);
        launch.environment.values = environment;
        Self {
            hooks,
            ..Self::from(launch)
        }
    }

    /// The shell line: the configured command, then its arguments.
    #[must_use]
    pub fn command(&self) -> &str {
        to_shell_line(&self.launch)
    }

    /// Where the child starts.
    #[must_use]
    pub fn cwd(&self) -> &Path {
        &self.launch.working_directory
    }

    /// Every variable the child gets.
    #[must_use]
    pub fn environment(&self) -> &[(String, String)] {
        &self.launch.environment.values
    }

    pub(crate) const fn environment_mut(&mut self) -> &mut Vec<(String, String)> {
        &mut self.launch.environment.values
    }

    /// Puts `line` in the place of the shell line.
    pub(crate) fn set_command(&mut self, new_line: String) {
        if let LaunchCommand::Shell { line, .. } = &mut self.launch.command {
            *line = new_line;
```

In `src/agent/frontend.rs`, replace:

```rust
        self.capabilities = capabilities;
        self
    }
```

with:

```rust
        self.capabilities = capabilities;
        self
    }
}

/// The line of a launch. brain starts every agent through a shell, so there
/// always is one.
pub(super) fn to_shell_line(launch: &ToolkitLaunch) -> &str {
    match &launch.command {
        LaunchCommand::Shell { line, .. } => line,
        _ => "",
    }
```

In `src/agent/frontend.rs`, delete:

```rust
}

pub(crate) const fn shell_command_is_transport_safe(command: &str) -> bool {
    command.len() <= SHELL_COMMAND_ARGUMENT_BUDGET_BYTES
```

- [ ] **Step 5: Let each frontend fill in its parts**

In `src/agent/claude.rs`, replace:

```rust
    AgentError, AgentFrontend, AgentKind, AgentSession, CompletionStrategy, HookMetadata,
    LaunchRequest, LaunchSpec, SessionPlan,
    direct_command::is_direct_invocation,
    frontend::{launch_environment, shell_quote},
```

with:

```rust
    AgentError, AgentFrontend, AgentKind, AgentSession, CompletionStrategy, LaunchRequest,
    LaunchSpec, SessionPlan,
    direct_command::is_direct_invocation,
    frontend::launch_environment,
    reference::{LaunchParts, build_launch, build_shell_line},
```

In `src/agent/claude.rs`, replace:

```rust
    pub(super) fn command_for(command: &str, plan: &SessionPlan, prompt: Option<&str>) -> String {
        Self::command_for_with_policy(command, plan, prompt, None, None)
    }

    fn command_for_with_policy(
```

with:

```rust
    pub(super) fn command_for(
```

In `src/agent/claude.rs`, replace:

```rust
        policy: Option<&str>,
        mcp_config: Option<&std::path::Path>,
    ) -> String {
        let mut parts = vec![command.trim().to_owned()];
        if let Some(path) = mcp_config {
            parts.push("--mcp-config".to_owned());
            parts.push(shell_quote(&path.display().to_string()));
            parts.push("--strict-mcp-config".to_owned());
        }
        if let Some(policy) = policy {
            parts.push("--append-system-prompt".to_owned());
            parts.push(shell_quote(policy));
        }
        match plan {
            SessionPlan::Fresh(session) => {
                parts.push("--session-id".to_owned());
                parts.push(shell_quote(session.as_str()));
            }
            SessionPlan::Resume(session) => {
                parts.push("--resume".to_owned());
                parts.push(shell_quote(session.as_str()));
            }
        }
        append_prompt(&mut parts, prompt);
        parts.join(" ")
```

with:

```rust
    ) -> Result<String, AgentError> {
        build_shell_line(AgentKind::Claude, LaunchParts::new(command, plan, prompt))
```

In `src/agent/claude.rs`, replace:

```rust
        Ok(LaunchSpec::new(
            Self::command_for_with_policy(
                &command,
                request.session_plan(),
                request.initial_prompt(),
                instruction_text,
                mcp_config.as_deref(),
            ),
            request.workspace().root().to_path_buf(),
            environment,
            HookMetadata::none(),
        )
        .with_capabilities(report))
```

with:

```rust
        let parts = LaunchParts {
            system_prompt: instruction_text,
            own_arguments: mcp_config.as_deref().map_or_else(Vec::new, mcp_arguments),
            environment,
            ..LaunchParts::new(&command, request.session_plan(), request.initial_prompt())
        };
        let launch = build_launch(self.kind(), request.workspace().root(), parts)?;
        Ok(LaunchSpec::from(launch).with_capabilities(report))
```

In `src/agent/claude.rs`, replace:

```rust
fn append_prompt(parts: &mut Vec<String>, prompt: Option<&str>) {
    if let Some(prompt) = prompt {
        let prompt = prompt.trim();
        if !prompt.is_empty() {
            parts.push("--".to_owned());
            parts.push(shell_quote(prompt));
        }
    }
```

with:

```rust
/// The flags that give Claude the servers of `config` and no others.
fn mcp_arguments(config: &std::path::Path) -> Vec<String> {
    vec![
        "--mcp-config".to_owned(),
        config.display().to_string(),
        "--strict-mcp-config".to_owned(),
    ]
```

In `src/agent/codex.rs`, replace:

```rust
    AgentError, AgentFrontend, AgentKind, AgentSession, CompletionStrategy, HookMetadata,
    LaunchRequest, LaunchSpec, SessionPlan,
    frontend::{launch_environment, shell_quote},
```

with:

```rust
    AgentError, AgentFrontend, AgentKind, AgentSession, CompletionStrategy, LaunchRequest,
    LaunchSpec, SessionPlan,
    frontend::launch_environment,
    reference::{LaunchParts, build_launch, build_shell_line},
```

In `src/agent/codex.rs`, replace:

```rust
    pub(super) fn command_for(command: &str, plan: &SessionPlan, prompt: Option<&str>) -> String {
        Self::command_for_with_policy(command, plan, prompt, None, &[])
    }

    fn command_for_with_policy(
```

with:

```rust
    pub(super) fn command_for(
```

In `src/agent/codex.rs`, replace:

```rust
        policy: Option<&str>,
        capability_overrides: &[String],
    ) -> String {
        let mut parts = vec![command.trim().to_owned()];
        if let Some(policy) = policy {
            let policy = serde_json::to_string(policy)
                .expect("serializing a Rust string as JSON cannot fail");
            parts.push("-c".to_owned());
            parts.push(shell_quote(&format!("developer_instructions={policy}")));
        }
        for capability_override in capability_overrides {
            parts.push("-c".to_owned());
            parts.push(shell_quote(capability_override));
        }
        if let SessionPlan::Resume(session) = plan {
            parts.push("resume".to_owned());
            parts.push(shell_quote(session.as_str()));
        }
        if let Some(prompt) = prompt {
            let prompt = prompt.trim();
            if !prompt.is_empty() {
                parts.push("--".to_owned());
                parts.push(shell_quote(prompt));
            }
        }
        parts.join(" ")
```

with:

```rust
    ) -> Result<String, AgentError> {
        build_shell_line(AgentKind::Codex, LaunchParts::new(command, plan, prompt))
```

In `src/agent/codex.rs`, replace:

```rust
        Ok(LaunchSpec::new(
            Self::command_for_with_policy(
```

with:

```rust
        let parts = LaunchParts {
            system_prompt: instruction_text.as_deref(),
            own_arguments: overrides
                .into_iter()
                .flat_map(|setting| ["-c".to_owned(), setting])
                .collect(),
            environment,
            ..LaunchParts::new(
```

In `src/agent/codex.rs`, replace:

```rust
                instruction_text.as_deref(),
                &overrides,
            ),
            request.workspace().root().to_path_buf(),
            environment,
            HookMetadata::none(),
        )
        .with_capabilities(report))
```

with:

```rust
            )
        };
        let launch = build_launch(self.kind(), request.workspace().root(), parts)?;
        Ok(LaunchSpec::from(launch).with_capabilities(report))
```

In `src/agent/codex.rs`, replace:

```rust
        let command = CodexFrontend::command_for("codex", &plan, None);
```

with:

```rust
        let command = CodexFrontend::command_for("codex", &plan, None).unwrap();
```

In `src/agent/opencode.rs`, replace:

```rust
    AgentError, AgentFrontend, AgentKind, AgentSession, CompletionStrategy, HookMetadata,
    LaunchRequest, LaunchSpec, SessionPlan,
    frontend::{launch_environment, shell_quote},
```

with:

```rust
    AgentError, AgentFrontend, AgentKind, AgentSession, CompletionStrategy, LaunchRequest,
    LaunchSpec, SessionPlan,
    frontend::launch_environment,
    reference::{LaunchParts, build_launch, build_shell_line},
```

In `src/agent/opencode.rs`, replace:

```rust
    pub(super) fn command_for(command: &str, plan: &SessionPlan, prompt: Option<&str>) -> String {
        Self::command_for_with_mode(command, plan, prompt, false)
    }

    fn command_for_with_mode(
```

with:

```rust
    pub(super) fn command_for(
```

In `src/agent/opencode.rs`, replace:

```rust
        use_mini: bool,
    ) -> String {
        let mut parts = vec![command.trim().to_owned()];
        if use_mini && !command.split_whitespace().any(|token| token == "--mini") {
            parts.push("--mini".to_owned());
        }
        parts.push("--agent".to_owned());
        parts.push("brain".to_owned());
        if let SessionPlan::Resume(session) = plan {
            parts.push("--session".to_owned());
            parts.push(shell_quote(session.as_str()));
        }
        if let Some(prompt) = prompt.map(str::trim).filter(|prompt| !prompt.is_empty()) {
            parts.push("--prompt".to_owned());
            parts.push(shell_quote(prompt));
        }
        parts.join(" ")
```

with:

```rust
    ) -> Result<String, AgentError> {
        let parts = LaunchParts {
            own_arguments: own_arguments(command, is_prompted_resume(plan, prompt)),
            ..LaunchParts::new(command, plan, prompt)
        };
        build_shell_line(AgentKind::OpenCode, parts)
```

In `src/agent/opencode.rs`, replace:

```rust
        if !matches!(plan, SessionPlan::Resume(_))
            || prompt.is_none_or(|text| text.trim().is_empty())
        {
```

with:

```rust
        if !is_prompted_resume(plan, prompt) {
```

In `src/agent/opencode.rs`, replace:

```rust
        }
    }
}
```

with:

```rust
        }
    }
}

/// A resumed session takes a first prompt only in `OpenCode`'s small mode.
fn is_prompted_resume(plan: &SessionPlan, prompt: Option<&str>) -> bool {
    matches!(plan, SessionPlan::Resume(_)) && prompt.is_some_and(|text| !text.trim().is_empty())
}

/// brain's own flags: its agent, and the small mode when `use_mini` and the
/// configured command does not ask for it already.
fn own_arguments(command: &str, use_mini: bool) -> Vec<String> {
    let has_mini = command.split_whitespace().any(|token| token == "--mini");
    (use_mini && !has_mini)
        .then_some("--mini")
        .into_iter()
        .chain(["--agent", "brain"])
        .map(str::to_owned)
        .collect()
}
```

In `src/agent/opencode.rs`, replace:

```rust
            let is_prompted_resume = matches!(request.session_plan(), SessionPlan::Resume(_))
                && request
                    .initial_prompt()
                    .is_some_and(|text| !text.trim().is_empty());
            if is_prompted_resume {
```

with:

```rust
            if is_prompted_resume(request.session_plan(), request.initial_prompt()) {
```

In `src/agent/opencode.rs`, replace:

```rust
        Ok(LaunchSpec::new(
            Self::command_for_with_mode(
```

with:

```rust
        let parts = LaunchParts {
            own_arguments: own_arguments(&self.command, use_mini),
            environment,
            ..LaunchParts::new(
```

In `src/agent/opencode.rs`, replace:

```rust
                use_mini,
            ),
            request.workspace().root().to_path_buf(),
            environment,
            HookMetadata::none(),
        )
        .with_capabilities(capabilities))
```

with:

```rust
            )
        };
        let launch = build_launch(self.kind(), request.workspace().root(), parts)?;
        Ok(LaunchSpec::from(launch).with_capabilities(capabilities))
```

In `src/agent/pi.rs`, replace:

```rust
    AgentError, AgentFrontend, AgentKind, AgentSession, CompletionStrategy, HookMetadata,
    LaunchRequest, LaunchSpec, SessionPlan,
    direct_command::is_direct_invocation,
    frontend::{launch_environment, shell_quote},
```

with:

```rust
    AgentError, AgentFrontend, AgentKind, AgentSession, CompletionStrategy, LaunchRequest,
    LaunchSpec, SessionPlan,
    direct_command::is_direct_invocation,
    frontend::launch_environment,
    reference::{LaunchParts, build_launch, build_shell_line},
```

In `src/agent/pi.rs`, replace:

```rust
    pub(super) fn command_for(command: &str, plan: &SessionPlan, prompt: Option<&str>) -> String {
        Self::command_for_with_capabilities(
            command,
            plan,
            prompt,
            None,
            &SkillSelection::Discovered,
            None,
        )
    }

    /// pi opens the named session and creates it when missing, so one flag
    /// serves both plans and Brain's chosen id stays authoritative either way.
    fn command_for_with_capabilities(
```

with:

```rust
    pub(super) fn command_for(
```

In `src/agent/pi.rs`, replace:

```rust
        policy: Option<&str>,
        skills: &SkillSelection<'_>,
        extension: Option<&Path>,
    ) -> String {
        // Brain's own workspace resources are passed explicitly below, so
        // declining project-local trust costs nothing and keeps an unattended
        // panel from ever stopping on pi's trust prompt.
        let base_command = deduplicate_pi_prefix(command.trim(), extension);
        let mut parts = vec![base_command, "--no-approve".to_owned()];
        match skills {
            SkillSelection::Exactly(directory) => {
                parts.push("--no-skills".to_owned());
                parts.push("--skill".to_owned());
                parts.push(shell_quote(&directory.display().to_string()));
            }
            SkillSelection::WorkspaceAndDiscovered(directory) => {
                parts.push("--skill".to_owned());
                parts.push(shell_quote(&directory.display().to_string()));
            }
            SkillSelection::Discovered => {}
        }
        if let Some(policy) = policy {
            parts.push("--append-system-prompt".to_owned());
            parts.push(shell_quote(policy));
        }
        if let Some(extension) = extension {
            parts.push("--extension".to_owned());
            parts.push(shell_quote(&extension.display().to_string()));
        }
        parts.push("--session-id".to_owned());
        parts.push(shell_quote(plan.session().as_str()));
        if let Some(prompt) = prompt.map(str::trim).filter(|prompt| !prompt.is_empty()) {
            parts.push("--".to_owned());
            parts.push(shell_quote(prompt));
        }
        parts.join(" ")
```

with:

```rust
    ) -> Result<String, AgentError> {
        let command = deduplicate_pi_prefix(command.trim(), None);
        let parts = LaunchParts {
            own_arguments: own_arguments(&SkillSelection::Discovered, None),
            ..LaunchParts::new(&command, plan, prompt)
        };
        build_shell_line(AgentKind::Pi, parts)
```

In `src/agent/pi.rs`, replace:

```rust
        directory.is_dir().then_some(directory)
    }
}
```

with:

```rust
        directory.is_dir().then_some(directory)
    }
}

/// brain's own flags. It passes its workspace resources here, so declining a
/// project's own costs nothing, and an unattended panel never stops at pi's
/// question about trust.
fn own_arguments(skills: &SkillSelection<'_>, extension: Option<&Path>) -> Vec<String> {
    let mut arguments = vec!["--no-approve".to_owned()];
    let directory = match skills {
        SkillSelection::Exactly(directory) => {
            arguments.push("--no-skills".to_owned());
            Some(*directory)
        }
        SkillSelection::WorkspaceAndDiscovered(directory) => Some(directory.as_path()),
        SkillSelection::Discovered => None,
    };
    let own_paths = [("--skill", directory), ("--extension", extension)];
    for (flag, path) in own_paths {
        if let Some(path) = path {
            arguments.extend([flag.to_owned(), path.display().to_string()]);
        }
    }
    arguments
}
```

In `src/agent/pi.rs`, replace:

```rust
        Ok(LaunchSpec::new(
            Self::command_for_with_capabilities(
                &self.command,
                request.session_plan(),
                request.initial_prompt(),
                request.instruction_text().as_deref(),
                &skills,
                Some(&extension_path),
            ),
            request.workspace().root().to_path_buf(),
            launch_environment(request, self.kind()),
            HookMetadata::none(),
        )
        .with_capabilities(report))
```

with:

```rust
        let command = deduplicate_pi_prefix(&self.command, Some(&extension_path));
        let instruction_text = request.instruction_text();
        let parts = LaunchParts {
            system_prompt: instruction_text.as_deref(),
            own_arguments: own_arguments(&skills, Some(&extension_path)),
            environment: launch_environment(request, self.kind()),
            ..LaunchParts::new(&command, request.session_plan(), request.initial_prompt())
        };
        let launch = build_launch(self.kind(), request.workspace().root(), parts)?;
        Ok(LaunchSpec::from(launch).with_capabilities(report))
```

In `src/agent/registry.rs`, replace:

```rust
type CommandBuilder = fn(&str, &SessionPlan, Option<&str>) -> String;
```

with:

```rust
type CommandBuilder =
    fn(&str, &SessionPlan, Option<&str>) -> Result<String, crate::agent::AgentError>;
```

In `src/agent/registry.rs`, replace:

```rust

    #[must_use]
    pub(crate) fn build_command(
```

with:

```rust

    pub(crate) fn build_command(
```

In `src/agent/registry.rs`, replace:

```rust
    ) -> String {
```

with:

```rust
    ) -> Result<String, crate::agent::AgentError> {
```

In `src/agent/mod.rs`, replace:

```rust
    prompt: Option<&str>,
) -> String {
```

with:

```rust
    prompt: Option<&str>,
) -> Result<String, AgentError> {
```

In `src/session/mod.rs`, replace:

```rust
/// when `llm_cmd` fails literal command validation for `agent_kind`.
```

with:

```rust
/// when `llm_cmd` fails literal command validation for `agent_kind` or the agent
/// cannot start with that session or prompt.
```

In `src/session/mod.rs`, replace:

```rust
        crate::agent::build_command(agent_kind, &parsed.render_shell(), &session_plan, prompt);
```

with:

```rust
        crate::agent::build_command(agent_kind, &parsed.render_shell(), &session_plan, prompt)?;
```

- [ ] **Step 6: Start and check the launch through the toolkit's value**

In `src/agent/pane.rs`, replace:

```rust
use std::{error::Error as _, path::Path, time::Instant};

use avandar_tui_kit::pty::{
    Pane, PaneColors, PaneCommand, PaneEnvironment, PaneSettings, PaneStatus, PaneWrite, PtyError,
```

with:

```rust
use std::{
    error::Error as _,
    path::{Path, PathBuf},
    time::Instant,
};

use avandar_tui_kit::{
    agent::{LaunchCommand, LaunchSpec as ToolkitLaunch, PaneLaunch},
    pty::{Pane, PaneColors, PaneEnvironment, PaneSettings, PaneStatus, PaneWrite, PtyError},
```

In `src/agent/pane.rs`, replace:

```rust
    let mut pane = create_agent_pane();
    start_shell_command(&mut pane, command, environment, directory)?;
```

with:

```rust
    let mut launch = ToolkitLaunch::new(
        LaunchCommand::Shell {
            shell: PathBuf::from("/bin/sh"),
            shell_arguments: vec!["-c".to_owned()],
            line: command.to_owned(),
        },
        directory,
    );
    launch.environment.values = environment.to_vec();
    let mut pane = create_agent_pane();
    start(&mut pane, &launch)?;
```

In `src/agent/pane.rs`, replace:

```rust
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
```

with:

```rust
/// Starts `launch` with the variables it lists and no others.
fn start(pane: &mut Pane, launch: &ToolkitLaunch) -> Result<(), AgentError> {
    let started = pane.spawn(&PaneLaunch::from_spec(launch, &PaneEnvironment::cleared()).command);
```

In `src/agent/pane.rs`, replace:

```rust
        environment.len(),
```

with:

```rust
        launch.environment.values.len(),
```

In `src/agent/pane.rs`, replace:

```rust
        start_shell_command(self, &spec.command, &spec.environment, &spec.cwd)
```

with:

```rust
        start(self, &spec.launch)
```

In `src/agent/controller/preparation.rs`, replace:

```rust
        spec.environment
```

with:

```rust
        spec.environment_mut()
```

In `src/agent/controller/preparation.rs`, replace:

```rust
            spec.environment.push((
```

with:

```rust
            spec.environment_mut().push((
```

In `src/agent/controller/preparation.rs`, replace:

```rust
        let instance_id = spec
            .environment
```

with:

```rust
        let instance_id = spec
            .environment()
```

In `src/agent/controller/preparation.rs`, replace:

```rust
        let pid = spec
            .environment
```

with:

```rust
        let pid = spec
            .environment()
```

In `src/agent/controller/preparation.rs`, replace:

```rust
        let response_id = spec
            .environment
```

with:

```rust
        let response_id = spec
            .environment()
```

In `src/agent/controller/preparation.rs`, replace:

```rust
        let state_db = spec
            .environment
```

with:

```rust
        let state_db = spec
            .environment()
```

In `src/agent/controller/preparation.rs`, replace:

```rust
        // the pre-spawn immediate DB boundary after ownership is acquired.
        spec.environment.push((
```

with:

```rust
        // the pre-spawn immediate DB boundary after ownership is acquired.
        spec.environment_mut().push((
```

In `src/agent/controller/preparation.rs`, replace:

```rust
        ));
        spec.environment.push((
```

with:

```rust
        ));
        spec.environment_mut().push((
```

In `src/agent/controller/preparation.rs`, replace:

```rust
        if !crate::agent::frontend::shell_command_is_transport_safe(&spec.command) {
```

with:

```rust
        if spec.launch.command_length() > avandar_tui_kit::agent::MAX_COMMAND_LENGTH {
```

In `src/agent/preflight/binding.rs`, replace:

```rust
        set_env(&mut spec.environment, "PATH".to_owned(), self.path_env.clone());
        for (name, value) in &self.pinned_assignments {
            set_env(&mut spec.environment, name.clone(), value.clone());
```

with:

```rust
        let environment = spec.environment_mut();
        set_env(environment, "PATH".to_owned(), self.path_env.clone());
        for (name, value) in &self.pinned_assignments {
            set_env(environment, name.clone(), value.clone());
```

In `src/agent/preflight/binding.rs`, replace:

```rust
        let spec_trimmed = spec.command.trim_start();
```

with:

```rust
        let spec_trimmed = spec.command().trim_start();
```

In `src/agent/preflight/binding.rs`, replace:

```rust
            spec.command = format!("{pinned_prefix}{rest}");
```

with:

```rust
            let pinned_command = format!("{pinned_prefix}{rest}");
            spec.set_command(pinned_command);
```

- [ ] **Step 7: Follow the new names in the tests**

`LaunchParts` and `build_launch` replace the private builder one test called.

In `src/agent/pi/frontend_tests.rs`, replace:

```rust
use super::{PiFrontend, SkillSelection};
```

with:

```rust
use super::{PiFrontend, SkillSelection, own_arguments};
```

In `src/agent/pi/frontend_tests.rs`, replace:

```rust
    assert_eq!(fresh, "pi --no-approve --session-id 'fresh-1'");
    assert_eq!(resumed, "pi --no-approve --session-id 'resume-1'");
```

with:

```rust
    assert_eq!(
        fresh.as_deref(),
        Ok("pi --no-approve --session-id 'fresh-1'")
    );
    assert_eq!(
        resumed.as_deref(),
        Ok("pi --no-approve --session-id 'resume-1'")
    );
```

In `src/agent/pi/frontend_tests.rs`, replace:

```rust
    let exact = PiFrontend::command_for_with_capabilities(
        "pi",
        &SessionPlan::fresh(AgentSession::new("fresh-1").unwrap()),
        None,
        Some("stay inside the workspace"),
        &SkillSelection::Exactly(Path::new("/cache/selected skills")),
        Some(Path::new("/root/.brain/hooks/pi_brain_extension.ts")),
    );
    let additive = PiFrontend::command_for_with_capabilities(
        "pi",
        &SessionPlan::fresh(AgentSession::new("fresh-1").unwrap()),
        None,
        None,
```

with:

```rust
    let extension = Path::new("/root/.brain/hooks/pi_brain_extension.ts");
    let exact = own_arguments(
        &SkillSelection::Exactly(Path::new("/cache/selected skills")),
        Some(extension),
    );
    let additive = own_arguments(
```

In `src/agent/pi/frontend_tests.rs`, replace:

```rust
        "pi --no-approve --no-skills --skill '/cache/selected skills' \
         --append-system-prompt 'stay inside the workspace' \
         --extension '/root/.brain/hooks/pi_brain_extension.ts' --session-id 'fresh-1'"
```

with:

```rust
        [
            "--no-approve",
            "--no-skills",
            "--skill",
            "/cache/selected skills",
            "--extension",
            "/root/.brain/hooks/pi_brain_extension.ts",
        ]
```

In `src/agent/pi/frontend_tests.rs`, replace:

```rust
        "pi --no-approve --skill '/root/.agents/skills' --session-id 'fresh-1'"
```

with:

```rust
        ["--no-approve", "--skill", "/root/.agents/skills"]
```

In `src/tui/app_brain/tests/receiver_durable_observation_continuity.rs`, replace:

```rust
        let command = &transport.launch_specs()[0].command;
```

with:

```rust
        let specs = transport.launch_specs();
        let command = &specs[0].command;
```

In `src/tui/receiver/planning_tests.rs`, replace:

```rust
                Some(prompt),
            );
```

with:

```rust
                Some(prompt),
            )
            .expect("a command");
```

In `tests/pi_acceptance.rs`, replace:

```rust
    assert!(log.contains("arg|3|--append-system-prompt"), "{log}");
    assert!(log.contains("Acceptance workspace guidance."), "{log}");
    assert!(log.contains("arg|5|--extension"), "{log}");
    assert!(log.contains("/lifecycle/pi_brain_extension.ts"), "{log}");
```

with:

```rust
    assert!(log.contains("arg|3|--extension"), "{log}");
    assert!(log.contains("/lifecycle/pi_brain_extension.ts"), "{log}");
    assert!(log.contains("arg|5|--append-system-prompt"), "{log}");
    assert!(log.contains("Acceptance workspace guidance."), "{log}");
```

The rest reads three fields that are methods now.

Run:

```sh
grep -rlE 'spec|launch' src/agent src/tui/app_brain/tests tests --include='*.rs' \
  | grep -vE '^src/agent/(claude|codex|opencode|pi|pane|frontend|reference|command_probe/.*|controller/preparation|adapter_tests/launch|preflight/.*)\.rs$' \
  | xargs perl -0pi -e '
    my $spec = qr/\b(?:prepared\.)?(?:spec|first|second|launch|\w+_spec|\w+\[\d+\]|\w*specs\(\)\[\w+\]|specification)|&request\)|launch"\)|launch\(\)|\.unwrap\(\)|\.expect\("[^"]*"\)/;
    s/&($spec)(\s*)\.(command|cwd|environment)\b(?!\()/$1$2.$3()/g;
    s/($spec)(\s*)\.command\.(?:as_str\(\)|as_ref\(\))/$1$2.command()/g;
    s/($spec)(\s*)\.command\s*\.clone\(\)/$1$2.command().to_owned()/g;
    s/($spec)(\s*)\.(command|cwd|environment)\b(?!\()/$1$2.$3()/g;'
for file in src/agent/adapter_tests/contract.rs src/tui/app_brain/tests/launch.rs \
  src/tui/app_brain/tests/receiver_recovery_effects.rs \
  src/tui/app_brain/tests/skill_session/configured.rs tests/workspace_capabilities/frontend_claude.rs; do
  rustfmt --edition 2024 --emit stdout < "$file" > target/formatted.rs && cp target/formatted.rs "$file"
done
cargo check --profile fast-test --all-targets
```

Expected: it compiles. A test that came to brain after this plan may read a field
the command does not find: add the parentheses there.

- [ ] **Step 8: Watch them pass**

Run:

```sh
cargo test --profile fast-test --lib agent::
cargo test --profile fast-test --lib session::
cargo test --profile fast-test --lib app_brain
cargo test --profile fast-test --lib planning_tests
cargo test --profile fast-test --test agent_access_adapter --test agent_registry_boundary \
  --test agent_characterization --test access_boundary --test workspace_capabilities \
  --test multi_workspace_acceptance --test m1_release_launch_wiring --test pi_acceptance \
  --test receiver_observation_privacy
```

Expected: PASS.

- [ ] **Step 9: Bring the docs along**

In `docs/integrations.md`, replace:

```markdown
| Codex | `codex_cmd` in brain env, default `codex` | `<codex_cmd> [-c projects={...}] [-c hooks.state={...}] [-c <capability-override>...] resume <id>` when the exact session rollout remains on disk; otherwise the same base launch without `resume <id>` starts fresh |
| OpenCode | `opencode_cmd` in brain env, default `opencode` | `<opencode_cmd> [--mini] --agent brain [--session <validated-id>] [--prompt <initial-prompt>]` (`--mini` is added once only for validated OpenCode `1.19.5` prompted resumes; lifecycle loads the verified private-bundle `opencode_brain_plugin.js` via an explicit RFC 8089 `file://` URI in `OPENCODE_CONFIG_CONTENT`). |
| pi | `pi_cmd` in brain env, default `pi` | `<pi_cmd> --no-approve [--no-skills] [--skill <dir>] [--append-system-prompt <policy>] --extension <BRAIN_LIFECYCLE_DIR>/pi_brain_extension.ts --session-id <id> [-- <initial-prompt>]`. Brain deduplicates `-na`/`--no-approve` and equivalent managed `-e`/`--extension` entries, rejects `-a`/`--approve`, and resolves hooks from `BRAIN_LIFECYCLE_DIR` when set. One flag serves both plans: `--session-id` opens an existing project session and creates a missing one. |
```

with:

```markdown
| Codex | `codex_cmd` in brain env, default `codex` | `<codex_cmd> [-c projects={...}] [-c hooks.state={...}] [-c <capability-override>...] [-c developer_instructions=<text>] resume <id>` when the exact session rollout remains on disk; otherwise the same base launch without `resume <id>` starts fresh |
| OpenCode | `opencode_cmd` in brain env, default `opencode` | `<opencode_cmd> [--mini] --agent brain [--session <validated-id>] [--prompt <initial-prompt>]` (`--mini` is added once only for validated OpenCode `1.19.5` prompted resumes; lifecycle loads the verified private-bundle `opencode_brain_plugin.js` via an explicit RFC 8089 `file://` URI in `OPENCODE_CONFIG_CONTENT`). |
| pi | `pi_cmd` in brain env, default `pi` | `<pi_cmd> --no-approve [--no-skills] [--skill <dir>] --extension <BRAIN_LIFECYCLE_DIR>/pi_brain_extension.ts [--append-system-prompt <policy>] --session-id <id> [-- <initial-prompt>]`. Brain deduplicates `-na`/`--no-approve` and equivalent managed `-e`/`--extension` entries, rejects `-a`/`--approve`, and resolves hooks from `BRAIN_LIFECYCLE_DIR` when set. One flag serves both plans: `--session-id` opens an existing project session and creates a missing one. |
```

In `docs/integrations.md`, replace:

```markdown
`agent::OpenCodeFrontend`, and `agent::PiFrontend` adapters own these command
shapes and splice the
configured base command in verbatim so it may carry its own flags. Shared and
```

with:

```markdown
`agent::OpenCodeFrontend`, and `agent::PiFrontend` adapters own what brain adds to
these commands. The toolkit adds each agent's own arguments after brain's, and
refuses what an agent would misread before anything starts: a session id that
starts with `-`, a new Claude id that is no UUID, and a first prompt for pi that
starts with `@`, which pi opens as a file. The configured base command is spliced
in verbatim so it may carry its own flags. Shared and
```

In `docs/adding-an-agent-frontend.md`, replace:

```markdown
- **Every interpolated value is shell-quoted** with `frontend::shell_quote`.
  The command string is handed to `sh -c`.
```

with:

```markdown
- **`reference::build_launch` writes the command.** An adapter fills in
  `LaunchParts`: the configured command, the session plan, the prompts, brain's
  own arguments and the environment. The toolkit adds the agent's own flags and
  quotes every value, because the line is handed to `sh -c`. An adapter never
  joins or quotes words itself.
```

In `docs/adding-an-agent-frontend.md`, replace:

```markdown
  in a richer private builder that `launch_spec` calls. Keep the two consistent:
  with no capability plan and no policy, they must produce the same string,
  because the adapter contract suite asserts exactly that.
```

with:

```markdown
  in the parts that `launch_spec` fills in. Keep the two consistent: with no
  capability plan and no policy, they must produce the same string, because the
  adapter contract suite asserts exactly that.
```

In `docs/architecture.md`, replace:

```markdown
request and launch spec types. Concrete Claude, Codex, OpenCode, and pi adapters
```

with:

```markdown
request and launch spec types. A launch spec holds the toolkit's own, which the
pane starts, with brain's hook and capability records. Concrete Claude, Codex, OpenCode, and pi adapters
```

In `docs/architecture.md`, replace:

```markdown
- `avandar-tui-kit` (`term`, `pty`): borrows the terminal and gives it back, also
  after a crash, and runs each agent in a pane. It is built on ratatui and
```

with:

```markdown
- `avandar-tui-kit` (`term`, `pty`, `agent`): borrows the terminal and gives it
  back, also after a crash, runs each agent in a pane, and knows how each agent is
  started and typed to. It is built on ratatui and
```

In `docs/decisions.md`, replace:

```markdown

## Why launch bundle cleanup and grants pin `(dev, ino, uid)` via descriptor-confined `openat` (`0.122.56`)
```

with:

```markdown

## Why the toolkit writes each agent's command and keys

brain and dif each knew how to start the same agents, how to quote for a shell and
which keys submit a prompt. The two copies drifted: one dropped a line break that was
a lone CR, the other quoted for one shell only. `avandar-tui-kit` now holds an
adapter for each agent, checked against the real programs, and brain calls it from
`agent::reference`. brain keeps its own part: hooks, skills, tool servers, trust,
probes and grants.

- **brain's arguments come first**, then the agent's. So Codex reads brain's
  overrides before its instructions, and pi its extension before the system prompt.
  Neither cares about that order.
- **An unusable launch fails before it starts.** Each agent has something it
  misreads without a word: a session id that starts with `-` is a flag, a new Claude
  session takes nothing but a UUID, and a first prompt that starts with `@` is a file
  to pi. These are errors now. Any other id can still be resumed, and text for a
  running pi may start with `@`.
- **The command can still be read.** The toolkit quotes every word. brain leaves
  plain flags unquoted, so a process list shows a command a person can follow. A
  value is always quoted.
- **A command brain cannot read is no plain command.** Tool servers and skills count
  as enforced only when the configured command is the agent itself with none of
  brain's flags. When in doubt the answer is no, also for a value that looks like
  one of those flags. That changes what brain reports, never what it starts.

## Why launch bundle cleanup and grants pin `(dev, ino, uid)` via descriptor-confined `openat` (`0.122.56`)
```

- [ ] **Step 10: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add Cargo.toml Cargo.lock src docs tests
git commit -m "refactor: build launches with the toolkit (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 4: The toolkit reads what an agent stored

**Files:** Create `src/agent/evidence.rs`, `src/agent/pi/session_location.rs`.
Delete `src/agent/claude/session_registry.rs`, `src/agent/claude/transcript.rs`,
`src/agent/codex/sessions.rs`, `src/agent/codex/sessions/tests.rs`,
`src/agent/pi/sessions.rs`, `src/agent/pi/sessions/tests.rs`. Change
`src/agent/{claude,codex,opencode,pi,mod}.rs`, `src/agent/opencode/session.rs`,
their tests, `Cargo.toml`, `Cargo.lock`, `docs/architecture.md`,
`docs/data-model.md`, `docs/decisions.md`.

- [ ] **Step 1: Write the failing test**

A tool's output lands in Claude's transcript as it was. brain read the whole file
as text, so one odd byte hid a conversation from its person. A line is evidence only
when it can be read.

In `src/agent/adapter_tests/claude_resume.rs`, replace:

```rust
    AgentFrontend, AgentSession, ClaudeFrontend,
```

with:

```rust
    AgentError, AgentFrontend, AgentSession, ClaudeFrontend,
```

In `src/agent/adapter_tests/claude_resume.rs`, replace:

```rust
}

#[test]
fn a_session_is_held_only_when_its_own_claim_belongs_to_a_live_process() {
```

with:

```rust
}

/// A turn with a byte that is no text, and one that was cut.
const BAD_LINES: &[u8] = b"{\"type\":\"user\",\"message\":{\"content\":\"\xff\"}}\n\
    {\"type\":\"assistant\",\"message\":{\"con\n";

fn can_resume_a_transcript_of(parts: &[&[u8]]) -> Result<bool, AgentError> {
    let home = claude_home("odd", &[]);
    let transcript = home
        .path()
        .join("projects/-workspaces-family brain/odd.jsonl");
    std::fs::write(transcript, parts.concat()).expect("odd transcript");
    frontend(&home, never_alive)
        .resume_candidate_exists(&AgentSession::new("odd").expect("odd session"))
}

/// Tool output lands in a transcript as it was. A line that cannot be read says
/// nothing about the turns around it.
#[test]
fn a_transcript_with_a_byte_that_is_no_text_is_still_a_conversation() {
    let turns = CONVERSATION.as_bytes();

    assert_eq!(can_resume_a_transcript_of(&[BAD_LINES, turns]), Ok(true));
    assert_eq!(can_resume_a_transcript_of(&[turns, BAD_LINES]), Ok(true));
}

#[test]
fn lines_that_cannot_be_read_are_no_conversation() {
    assert_eq!(can_resume_a_transcript_of(&[BAD_LINES]), Ok(false));
}

#[test]
fn a_session_is_held_only_when_its_own_claim_belongs_to_a_live_process() {
```

- [ ] **Step 2: Watch it fail**

Run:

```sh
cargo test --profile fast-test --lib claude_resume
```

Expected: FAIL. `a_transcript_with_a_byte_that_is_no_text_is_still_a_conversation`
gets `Ok(false)`. The others pass.

- [ ] **Step 3: Say where each agent keeps its sessions**

Run:

```sh
perl -pi -e 's/features = \["agent", "pty", "term"\]/features = ["agent", "pty", "resume-evidence", "term"]/' Cargo.toml
grep -c '"resume-evidence"' Cargo.toml
```

Expected: `1`.

Create `src/agent/evidence.rs`:

```rust
//! Whether an agent can still open a conversation.
//!
//! The toolkit reads what each agent stores about its sessions. An adapter says
//! where that is on this computer. Whatever is missing, unreadable or new to the
//! toolkit is no evidence, and brain starts fresh. The log says why a session
//! was turned down, and holds no id, no path and no text.

use avandar_tui_kit::agent::{EvidenceSources, ResumeEvidence, find_resume_evidence};

use super::{AgentKind, AgentSession, reference::to_session_id};

/// What `kind` has stored about `session`.
pub(super) fn find_evidence(
    kind: AgentKind,
    session: &AgentSession,
    sources: &EvidenceSources<'_>,
) -> ResumeEvidence {
    to_session_id(session).map_or(ResumeEvidence::Missing, |session_id| {
        find_resume_evidence(kind.as_str(), &session_id, sources)
    })
}

/// Whether `evidence` lets brain resume. Logs the reason when it does not.
pub(super) fn is_resumable(kind: AgentKind, evidence: ResumeEvidence) -> bool {
    let reason = match evidence {
        ResumeEvidence::Resumable => return true,
        ResumeEvidence::HeldElsewhere => "held_by_a_live_process",
        _ => "no_conversation",
    };
    crate::logging::log(format!(
        "{} resume candidate rejected reason={reason}",
        kind.as_str()
    ));
    false
}
```

In `src/agent/claude.rs`, replace:

```rust

use crate::agent::{
```

with:

```rust

use avandar_tui_kit::agent::EvidenceSources;

use crate::agent::{
```

In `src/agent/claude.rs`, replace:

```rust
    direct_command::is_direct_invocation,
```

with:

```rust
    direct_command::is_direct_invocation,
    evidence::{find_evidence, is_resumable},
```

In `src/agent/claude.rs`, replace:

```rust
mod session_registry;
pub(crate) mod settings;
mod transcript;
mod user_setup;

#[cfg(test)]
pub(crate) use session_registry::SessionClaim;
use session_registry::read_session_claims;
pub(crate) use session_registry::session_is_held_by_live_process;
pub(crate) use transcript::transcript_has_conversation;
```

with:

```rust
pub(crate) mod settings;
mod user_setup;
```

In `src/agent/claude.rs`, replace:

```rust
    projects_dir: Option<PathBuf>,
    sessions_dir: Option<PathBuf>,
```

with:

```rust
    /// `~/.claude`, or `None` when this machine has no home directory to
    /// resolve. Then no session is resumable.
    config_dir: Option<PathBuf>,
```

In `src/agent/claude.rs`, replace:

```rust
    /// Construct a Claude adapter from its effective command and transcript roots.
    #[must_use]
    pub fn new(command: impl Into<String>, workspace_root: PathBuf, projects_dir: PathBuf) -> Self {
        let command = command.into();
        let command = command.trim_matches([' ', '\t']);
        // Claude keeps its per-process session registry next to the transcript
        // projects tree, both under `~/.claude`.
        let sessions_dir = projects_dir
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .map(|parent| parent.join("sessions"));
```

with:

```rust
    /// Construct a Claude adapter from its effective command and the directory
    /// of its transcripts, `~/.claude/projects`.
    #[must_use]
    pub fn new(
        command: impl Into<String>,
        workspace_root: PathBuf,
        mut projects_dir: PathBuf,
    ) -> Self {
        projects_dir.pop();
        let command = command.into();
        let command = command.trim_matches([' ', '\t']);
```

In `src/agent/claude.rs`, replace:

```rust
            projects_dir: Some(projects_dir),
            sessions_dir,
```

with:

```rust
            config_dir: Some(projects_dir).filter(|directory| !directory.as_os_str().is_empty()),
```

In `src/agent/claude.rs`, replace:

```rust
        let mut frontend = Self::new(command, workspace_root, PathBuf::new());
        frontend.projects_dir = None;
        frontend.sessions_dir = None;
        frontend
```

with:

```rust
        Self::new(command, workspace_root, PathBuf::new())
```

In `src/agent/claude.rs`, replace:

```rust
    fn transcript_path(&self, session: &AgentSession) -> Option<PathBuf> {
        let project = project_dir_name(&self.workspace_root);
        Some(
            self.projects_dir
                .as_ref()?
                .join(project)
                .join(format!("{}.jsonl", session.as_str())),
        )
    }

    /// A transcript Claude can actually resume: present *and* holding at least
    /// one real turn.
    fn resumable_transcript(&self, session: &AgentSession) -> Option<PathBuf> {
        // Transcript contents never reach the log; only the rejection reason.
        let Some(path) = self.existing_transcript(session) else {
            crate::logging::log("claude resume candidate rejected reason=missing_transcript");
            return None;
        };
        let contents = match std::fs::read_to_string(&path) {
            Ok(contents) => contents,
            Err(error) => {
                crate::logging::log(format!(
                    "claude resume candidate rejected reason=transcript_unreadable error={error}"
                ));
                return None;
            }
        };
        if transcript_has_conversation(&contents) {
            Some(path)
        } else {
            crate::logging::log("claude resume candidate rejected reason=no_turns");
            None
        }
    }

    fn existing_transcript(&self, session: &AgentSession) -> Option<PathBuf> {
        let primary = self.transcript_path(session)?;
        if primary.is_file() {
            return Some(primary);
        }
        let file = format!("{}.jsonl", session.as_str());
        let entries = match std::fs::read_dir(self.projects_dir.as_ref()?) {
            Ok(entries) => entries,
            Err(error) => {
                if error.kind() != std::io::ErrorKind::NotFound {
                    crate::logging::log(format!("claude transcript search failed error={error}"));
                }
                return None;
            }
        };
        entries
            .flatten()
            .map(|entry| entry.path().join(&file))
            .find(|candidate| candidate.is_file())
    }

    /// Whether another live process still owns the session. Claude refuses
    /// `--resume` for one of those, so brain must not offer it as a candidate
    /// however complete its transcript is.
    fn session_is_held_elsewhere(&self, session: &AgentSession) -> bool {
        self.sessions_dir.as_ref().is_some_and(|directory| {
            session_is_held_by_live_process(
                &read_session_claims(directory),
                session.as_str(),
                self.pid_alive,
            )
        })
```

with:

```rust
    /// Whether Claude has a conversation under this id that nobody else has
    /// open. It refuses `--resume` for one that a live process owns.
    fn can_resume(&self, session: &AgentSession) -> bool {
        let read_variable = |name: &str| {
            let config_dir = self.config_dir.as_deref()?.to_str()?;
            (name == "CLAUDE_CONFIG_DIR").then(|| config_dir.to_owned())
        };
        let is_process_alive = |pid: u32| i32::try_from(pid).is_ok_and(self.pid_alive);
        let mut sources = EvidenceSources::new(&self.workspace_root, None, &read_variable);
        sources.is_process_alive = Some(&is_process_alive);
        is_resumable(self.kind(), find_evidence(self.kind(), session, &sources))
```

In `src/agent/claude.rs`, replace:

```rust
            .projects_dir
            .as_deref()
            .and_then(std::path::Path::parent)
```

with:

```rust
            .config_dir
            .as_deref()
```

In `src/agent/claude.rs`, replace:

```rust
        if self.resumable_transcript(session).is_none() {
            return Ok(false);
        }
        if self.session_is_held_elsewhere(session) {
            crate::logging::log("claude resume candidate rejected reason=live_pid_lock");
            return Ok(false);
        }
        Ok(true)
```

with:

```rust
        Ok(self.can_resume(session))
```

Run:

```sh
perl -CSD -pi -e 's/ \x{2014} in which case no session is treated as resumable\./, and then no session is resumable./' src/agent/codex.rs
grep -c 'and then no session is resumable' src/agent/codex.rs
```

Expected: `1`.

In `src/agent/codex.rs`, delete:

```rust

use std::path::PathBuf;
```

In `src/agent/codex.rs`, replace:

```rust
use std::cell::RefCell;
```

with:

```rust
use std::cell::RefCell;
use std::path::{Path, PathBuf};

use avandar_tui_kit::agent::EvidenceSources;
```

In `src/agent/codex.rs`, replace:

```rust
    LaunchSpec, SessionPlan,
```

with:

```rust
    LaunchSpec, SessionPlan,
    evidence::{find_evidence, is_resumable},
```

In `src/agent/codex.rs`, delete:

```rust
mod sessions;
```

In `src/agent/codex.rs`, replace:

```rust
    /// Where Codex records its rollouts, or `None` when this machine has no home
    /// directory to resolve, and then no session is resumable.
    sessions_dir: Option<PathBuf>,
```

with:

```rust
    /// `~/.codex`, or `None` when this machine has no home directory to resolve.
    /// Then no session is resumable.
    home_dir: Option<PathBuf>,
```

In `src/agent/codex.rs`, replace:

```rust
            sessions_dir: default_sessions_dir(),
```

with:

```rust
            home_dir: default_home_dir(),
```

In `src/agent/codex.rs`, replace:

```rust
    /// Point the resume check at a specific rollout tree, for tests.
    #[cfg(test)]
    pub(super) fn with_sessions_dir(mut self, sessions_dir: Option<PathBuf>) -> Self {
        self.sessions_dir = sessions_dir;
```

with:

```rust
    /// Point the resume check at another Codex home, for tests.
    #[cfg(test)]
    pub(super) fn with_home_dir(mut self, home_dir: Option<PathBuf>) -> Self {
        self.home_dir = home_dir;
```

In `src/agent/codex.rs`, replace:

```rust
    /// Whether Codex still holds a rollout for this session.
    fn rollout_exists(&self, session: &AgentSession) -> bool {
        let Some(root) = self.sessions_dir.as_deref() else {
            crate::logging::log("codex resume candidate rejected reason=no_sessions_dir");
            return false;
        };
        let found = sessions::find_rollout(root, session.as_str()).is_some();
        if !found {
            crate::logging::log("codex resume candidate rejected reason=missing_rollout");
        }
        found
```

with:

```rust
    /// Whether Codex still holds a rollout for this session. It has no list of
    /// its sessions that a program can read, so the file is the evidence.
    fn can_resume(&self, session: &AgentSession) -> bool {
        let read_variable = |name: &str| {
            let home_dir = self.home_dir.as_deref()?.to_str()?;
            (name == "CODEX_HOME").then(|| home_dir.to_owned())
        };
        let sources = EvidenceSources::new(Path::new("."), None, &read_variable);
        is_resumable(self.kind(), find_evidence(self.kind(), session, &sources))
```

In `src/agent/codex.rs`, replace:

```rust
    fn resume_candidate_exists(&self, session: &AgentSession) -> Result<bool, AgentError> {
        Ok(self.rollout_exists(session))
```

with:

```rust
    fn resume_candidate_exists(&self, session: &AgentSession) -> Result<bool, AgentError> {
        Ok(self.can_resume(session))
```

In `src/agent/codex.rs`, replace:

```rust
    fn can_resume_response_session(&self, session: &AgentSession) -> Result<bool, AgentError> {
        Ok(self.rollout_exists(session))
```

with:

```rust
    fn can_resume_response_session(&self, session: &AgentSession) -> Result<bool, AgentError> {
        Ok(self.can_resume(session))
```

In `src/agent/codex.rs`, replace:

```rust
/// `~/.codex/sessions`, Codex's own rollout location.
fn default_sessions_dir() -> Option<PathBuf> {
    #[cfg(test)]
    if let Some(sessions_dir) = TEST_SESSIONS_DIR.with(|current| current.borrow().clone()) {
        return Some(sessions_dir);
```

with:

```rust
/// `~/.codex`, where Codex keeps its rollouts in `sessions`.
fn default_home_dir() -> Option<PathBuf> {
    #[cfg(test)]
    if let Some(home_dir) = TEST_HOME_DIR.with(|current| current.borrow().clone()) {
        return Some(home_dir);
```

In `src/agent/codex.rs`, replace:

```rust
        .map(|home| home.join(".codex").join("sessions"))
```

with:

```rust
        .map(|home| home.join(".codex"))
```

In `src/agent/codex.rs`, replace:

```rust
    static TEST_SESSIONS_DIR: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
```

with:

```rust
    static TEST_HOME_DIR: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

/// Gives every Codex adapter built on this thread the home whose `sessions`
/// directory is `sessions_dir`.
#[cfg(test)]
pub(crate) fn override_sessions_dir_for_test(sessions_dir: &Path) -> impl Drop {
    assert!(
        sessions_dir.ends_with("sessions"),
        "Codex always looks in `sessions`"
    );
    let home_dir = sessions_dir.parent().map(PathBuf::from);
    let previous = TEST_HOME_DIR.with(|current| current.replace(home_dir));
    TestHomeDirOverride { previous }
```

In `src/agent/codex.rs`, replace:

```rust
pub(crate) fn override_sessions_dir_for_test(sessions_dir: &std::path::Path) -> impl Drop {
    let previous =
        TEST_SESSIONS_DIR.with(|current| current.replace(Some(sessions_dir.to_path_buf())));
    TestSessionsDirOverride { previous }
}

#[cfg(test)]
struct TestSessionsDirOverride {
```

with:

```rust
struct TestHomeDirOverride {
```

In `src/agent/codex.rs`, replace:

```rust
impl Drop for TestSessionsDirOverride {
    fn drop(&mut self) {
        TEST_SESSIONS_DIR.with(|current| {
```

with:

```rust
impl Drop for TestHomeDirOverride {
    fn drop(&mut self) {
        TEST_HOME_DIR.with(|current| {
```

In `src/agent/codex.rs`, replace:

```rust
    use super::{CodexFrontend, sessions};
```

with:

```rust
    use super::CodexFrontend;
```

In `src/agent/codex.rs`, replace:

```rust
        let day = root.path().join("2026/08/11");
```

with:

```rust
        let day = root.path().join("sessions/2026/08/11");
```

In `src/agent/codex.rs`, replace:

```rust
        let root = tree_with_rollout();
        let frontend =
            CodexFrontend::new("codex").with_sessions_dir(Some(root.path().to_path_buf()));
```

with:

```rust
        let root = tree_with_rollout();
        let frontend = CodexFrontend::new("codex").with_home_dir(Some(root.path().to_path_buf()));
```

In `src/agent/codex.rs`, replace:

```rust
        let root = tempfile::tempdir().unwrap();
        let frontend =
            CodexFrontend::new("codex").with_sessions_dir(Some(root.path().to_path_buf()));
```

with:

```rust
        let root = tempfile::tempdir().unwrap();
        let frontend = CodexFrontend::new("codex").with_home_dir(Some(root.path().to_path_buf()));
```

In `src/agent/codex.rs`, replace:

```rust
    fn no_sessions_directory_means_nothing_is_resumable() {
        let frontend = CodexFrontend::new("codex").with_sessions_dir(None);
```

with:

```rust
    fn no_home_directory_means_nothing_is_resumable() {
        let frontend = CodexFrontend::new("codex").with_home_dir(None);
```

In `src/agent/codex.rs`, delete:

```rust
        assert!(sessions::rollout_matches(
            &format!("rollout-2026-08-11T09-49-49-{ID}.jsonl"),
            ID
        ));
```

Create `src/agent/pi/session_location.rs`:

```rust
//! Where pi keeps its sessions, when a person has moved them.

/// The two variables that move them, as brain found them when it started.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct SessionLocation {
    /// `PI_CODING_AGENT_DIR`: pi's whole configuration directory.
    agent_dir: Option<String>,
    /// `PI_CODING_AGENT_SESSION_DIR`: one flat directory for every session.
    session_dir: Option<String>,
}

impl SessionLocation {
    pub(super) fn from_environment() -> Self {
        #[cfg(test)]
        if let Some(session_dir) = TEST_SESSION_DIR.with(|current| current.borrow().clone()) {
            return Self::for_session_dir(Some(&session_dir));
        }
        Self {
            agent_dir: std::env::var("PI_CODING_AGENT_DIR").ok(),
            session_dir: std::env::var("PI_CODING_AGENT_SESSION_DIR").ok(),
        }
    }

    /// One directory for every session, for tests.
    #[cfg(test)]
    pub(super) fn for_session_dir(session_dir: Option<&std::path::Path>) -> Self {
        Self {
            agent_dir: None,
            session_dir: session_dir.map(|directory| directory.display().to_string()),
        }
    }

    pub(super) fn read_variable(&self, name: &str) -> Option<String> {
        match name {
            "PI_CODING_AGENT_DIR" => self.agent_dir.clone(),
            "PI_CODING_AGENT_SESSION_DIR" => self.session_dir.clone(),
            _ => None,
        }
    }
}

#[cfg(test)]
thread_local! {
    static TEST_SESSION_DIR: std::cell::RefCell<Option<std::path::PathBuf>> =
        const { std::cell::RefCell::new(None) };
}

/// Point every pi adapter built on this thread at one session directory.
#[cfg(test)]
pub(crate) fn override_sessions_dir_for_test(session_dir: &std::path::Path) -> impl Drop {
    let previous =
        TEST_SESSION_DIR.with(|current| current.replace(Some(session_dir.to_path_buf())));
    TestSessionDirOverride { previous }
}

#[cfg(test)]
struct TestSessionDirOverride {
    previous: Option<std::path::PathBuf>,
}

#[cfg(test)]
impl Drop for TestSessionDirOverride {
    fn drop(&mut self) {
        TEST_SESSION_DIR.with(|current| {
            current.replace(self.previous.take());
        });
    }
}

/// The file name pi would give a session recorded at `timestamp`.
#[cfg(test)]
#[must_use]
pub(crate) fn session_file_name(timestamp: &str, session_id: &str) -> String {
    format!("{timestamp}_{session_id}.jsonl")
}
```

In `src/agent/pi.rs`, replace:

```rust
pub(super) mod sessions;

use std::path::{Path, PathBuf};
```

with:

```rust
pub(super) mod session_location;

use std::path::{Path, PathBuf};

use avandar_tui_kit::agent::EvidenceSources;
```

In `src/agent/pi.rs`, replace:

```rust
    direct_command::is_direct_invocation,
```

with:

```rust
    direct_command::is_direct_invocation,
    evidence::{find_evidence, is_resumable},
```

In `src/agent/pi.rs`, replace:

```rust
use sessions::ProcessSessionDirOverrides;
```

with:

```rust
use session_location::SessionLocation;
```

In `src/agent/pi.rs`, replace:

```rust
    session_dir_overrides: ProcessSessionDirOverrides,
```

with:

```rust
    session_location: SessionLocation,
```

In `src/agent/pi.rs`, replace:

```rust
            session_dir_overrides: ProcessSessionDirOverrides::from_environment(),
```

with:

```rust
            session_location: SessionLocation::from_environment(),
```

In `src/agent/pi.rs`, replace:

```rust
        self.session_dir_overrides =
            ProcessSessionDirOverrides::for_session_dir(session_dir.map(Path::to_path_buf));
```

with:

```rust
        self.session_location = SessionLocation::for_session_dir(session_dir);
```

In `src/agent/pi.rs`, replace:

```rust
    fn session_directory(&self) -> Option<PathBuf> {
        sessions::session_directory(
            &self.workspace_root,
            self.home.as_deref(),
            self.session_dir_overrides.as_overrides(),
        )
    }

    fn session_recorded(&self, session: &AgentSession) -> bool {
        let Some(directory) = self.session_directory() else {
            crate::logging::log("pi resume candidate rejected reason=no_session_dir");
            return false;
        };
        let found = sessions::session_exists(&directory, session.as_str());
        if !found {
            crate::logging::log("pi resume candidate rejected reason=missing_session_file");
        }
        found
```

with:

```rust
    /// Whether pi has a file for this session. It writes one with the first
    /// turn, so the file is the evidence.
    fn can_resume(&self, session: &AgentSession) -> bool {
        let read_variable = |name: &str| self.session_location.read_variable(name);
        let sources =
            EvidenceSources::new(&self.workspace_root, self.home.as_deref(), &read_variable);
        is_resumable(self.kind(), find_evidence(self.kind(), session, &sources))
```

In `src/agent/pi.rs`, replace:

```rust
    fn resume_candidate_exists(&self, session: &AgentSession) -> Result<bool, AgentError> {
        Ok(self.session_recorded(session))
```

with:

```rust
    fn resume_candidate_exists(&self, session: &AgentSession) -> Result<bool, AgentError> {
        Ok(self.can_resume(session))
```

In `src/agent/pi.rs`, replace:

```rust
    fn can_resume_response_session(&self, session: &AgentSession) -> Result<bool, AgentError> {
        Ok(self.session_recorded(session))
```

with:

```rust
    fn can_resume_response_session(&self, session: &AgentSession) -> Result<bool, AgentError> {
        Ok(self.can_resume(session))
```

In `src/agent/mod.rs`, replace:

```rust
mod direct_command;
```

with:

```rust
mod direct_command;
mod evidence;
```

In `src/agent/mod.rs`, replace:

```rust
pub(crate) use pi::sessions::{
```

with:

```rust
pub(crate) use pi::session_location::{
```

- [ ] **Step 4: Run OpenCode's own command for its list**

The toolkit reads the list. brain keeps the run: in a launch's time, one at a
time, and with an error a person can act on when the command fails.

Replace all of `src/agent/opencode/session.rs` with:

```rust
//! `OpenCode`'s list of sessions, from its own command.
//!
//! `OpenCode` keeps its sessions in a database, so the toolkit asks the command
//! for them and reads the answer. brain runs that command: inside a launch's
//! time and cancellation, and once at a time.

use std::{
    path::Path,
    sync::{Mutex, PoisonError},
    time::Instant,
};

use serde::de::IgnoredAny;

use crate::agent::{
    AgentError,
    command_probe::{Budget, CancelToken},
};

/// Two lists at once collide on `OpenCode`'s database, when a main and an
/// additional tab are restored together.
static ONE_LIST_AT_A_TIME: Mutex<()> = Mutex::new(());

/// What `command` prints for `arguments` in the workspace.
pub(in crate::agent) fn list_sessions(
    command: &str,
    workspace_root: &Path,
    arguments: &[&str],
    budget: Budget,
    cancel: &CancelToken,
) -> Result<String, AgentError> {
    list_with_runner(budget, cancel, || {
        super::probe::read_only_output_with(
            command,
            arguments,
            workspace_root,
            "session discovery",
            budget,
            cancel,
        )
    })
}

fn list_with_runner(
    budget: Budget,
    cancel: &CancelToken,
    run: impl FnOnce() -> Result<String, AgentError>,
) -> Result<String, AgentError> {
    ensure_active(budget, cancel)?;
    let _guard = ONE_LIST_AT_A_TIME
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    ensure_active(budget, cancel)?;
    let output = run()?;
    ensure_list(&output)?;
    Ok(output)
}

fn ensure_active(budget: Budget, cancel: &CancelToken) -> Result<(), AgentError> {
    let problem = if cancel.is_cancelled() {
        "OpenCode session discovery cancelled"
    } else if budget.effective_end() <= Instant::now() {
        "OpenCode session discovery timed out"
    } else {
        return Ok(());
    };
    Err(AgentError::Frontend(problem.to_owned()))
}

/// An answer that is no list is a problem with the command, and the person can
/// look at it. Nothing at all is an empty list. The answer never reaches the log.
fn ensure_list(output: &str) -> Result<(), AgentError> {
    if output.trim().is_empty() {
        return Ok(());
    }
    serde_json::from_str::<Vec<IgnoredAny>>(output)
        .map(drop)
        .map_err(|error| {
            crate::logging::log(format!(
                "opencode session discovery malformed JSON bytes={} error={error}",
                output.len()
            ));
            AgentError::Frontend(
                "OpenCode session discovery returned malformed JSON; run `opencode session list --format json` in the selected workspace".to_owned(),
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_and_an_empty_list_are_no_sessions_and_not_errors() {
        for output in ["", " \n", "[]"] {
            assert!(ensure_list(output).is_ok(), "{output:?}");
        }
    }

    #[test]
    fn an_answer_that_is_no_list_is_an_error_that_says_what_to_run() {
        for output in ["not json", "{}", r#"[{"id":"session"}"#] {
            let error = ensure_list(output).unwrap_err().to_string();
            assert!(error.contains("malformed JSON"), "{error}");
            assert!(error.contains("opencode session list"), "{error}");
        }
    }

    #[test]
    fn two_tabs_never_list_the_sessions_at_the_same_time() {
        use std::sync::{Barrier, atomic::AtomicBool, atomic::Ordering};

        let is_listing = AtomicBool::new(false);
        let barrier = Barrier::new(2);
        let list = || {
            barrier.wait();
            list_with_runner(Budget::default_now(), &CancelToken::new(), || {
                assert!(!is_listing.swap(true, Ordering::SeqCst), "two at once");
                std::thread::sleep(std::time::Duration::from_millis(120));
                is_listing.store(false, Ordering::SeqCst);
                Ok("[]".to_owned())
            })
        };

        std::thread::scope(|scope| {
            for worker in [scope.spawn(list), scope.spawn(list)] {
                assert_eq!(worker.join().expect("a worker").as_deref(), Ok("[]"));
            }
        });
    }
}
```

In `src/agent/opencode.rs`, replace:

```rust
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};
```

with:

```rust
use std::{cell::RefCell, path::PathBuf, sync::Mutex};

use avandar_tui_kit::agent::EvidenceSources;
```

In `src/agent/opencode.rs`, replace:

```rust
    LaunchSpec, SessionPlan,
```

with:

```rust
    LaunchSpec, SessionPlan,
    command_probe::{Budget, CancelToken},
    evidence::{find_evidence, is_resumable},
```

In `src/agent/opencode.rs`, replace:

```rust
    reference::{LaunchParts, build_launch, build_shell_line},
};

```

with:

```rust
    reference::{LaunchParts, build_launch, build_shell_line},
};

use session::list_sessions;

```

In `src/agent/opencode.rs`, replace:

```rust
    session_snapshot: Mutex<Option<Result<session::SessionSnapshot, AgentError>>>,
```

with:

```rust
    /// What the command answered, for every tab that is restored together.
    session_list: Mutex<Option<Result<String, AgentError>>>,
```

In `src/agent/opencode.rs`, replace:

```rust
            session_snapshot: Mutex::new(None),
```

with:

```rust
            session_list: Mutex::new(None),
```

In `src/agent/opencode.rs`, replace:

```rust
    fn discover_once_with(
        &self,
        command: &str,
        budget: crate::agent::command_probe::Budget,
        cancel: &crate::agent::command_probe::CancelToken,
    ) -> Result<session::SessionSnapshot, AgentError> {
        let mut snapshot = self.session_snapshot.lock().map_err(|_| {
            AgentError::Frontend("OpenCode session discovery cache is unavailable".to_owned())
        })?;
        snapshot
            .get_or_insert_with(|| {
                session::discover_with(command, &self.workspace_root, budget, cancel)
```

with:

```rust
    fn list_once_with(
        &self,
        command: &str,
        arguments: &[&str],
        budget: Budget,
        cancel: &CancelToken,
    ) -> Result<String, AgentError> {
        let mut session_list = self.session_list.lock().map_err(|_| {
            AgentError::Frontend("OpenCode session discovery cache is unavailable".to_owned())
        })?;
        session_list
            .get_or_insert_with(|| {
                list_sessions(command, &self.workspace_root, arguments, budget, cancel)
```

In `src/agent/opencode.rs`, replace:

```rust
    fn clear_discovery(&self) {
        if let Ok(mut snapshot) = self.session_snapshot.lock() {
            *snapshot = None;
```

with:

```rust
    /// Whether the list has this session as one a person can continue here.
    /// `list_sessions` runs the command. When it fails there is no evidence at
    /// all, and the person is told why.
    fn can_resume(
        &self,
        session: &AgentSession,
        list_sessions: impl Fn(&[&str]) -> Result<String, AgentError>,
    ) -> Result<bool, AgentError> {
        let failure = RefCell::new(None);
        let run_agent_command = |arguments: &[&str]| {
            list_sessions(arguments)
                .map_err(|error| failure.replace(Some(error)))
                .ok()
        };
        let read_variable = |_: &str| None;
        let mut sources = EvidenceSources::new(&self.workspace_root, None, &read_variable);
        sources.run_agent_command = Some(&run_agent_command);
        let evidence = find_evidence(self.kind(), session, &sources);
        if let Some(error) = failure.take() {
            return Err(error);
        }
        Ok(is_resumable(self.kind(), evidence))
    }

    fn clear_discovery(&self) {
        if let Ok(mut session_list) = self.session_list.lock() {
            *session_list = None;
```

In `src/agent/opencode.rs`, replace:

```rust
        let exists = self
            .discover_once_with(command, budget, cancel)
            .map(|snapshot| snapshot.contains(session))?;
        if !exists {
            crate::logging::log(
                "opencode resume candidate rejected reason=not_in_workspace_sessions",
            );
        }
        Ok(exists)
```

with:

```rust
        self.can_resume(session, |arguments| {
            self.list_once_with(command, arguments, budget, cancel)
        })
```

In `src/agent/opencode.rs`, replace:

```rust
        let exists = session::discover(command, Path::new(&self.workspace_root))
            .map(|snapshot| snapshot.contains(session))?;
        if !exists {
            crate::logging::log(
                "opencode response resume rejected reason=not_in_workspace_sessions",
            );
        }
        Ok(exists)
```

with:

```rust
        self.can_resume(session, |arguments| {
            list_sessions(
                command,
                &self.workspace_root,
                arguments,
                Budget::default_now(),
                &CancelToken::new(),
            )
        })
```

- [ ] **Step 5: Delete what the toolkit replaces**

Delete `src/agent/claude/session_registry.rs`.

Delete `src/agent/claude/transcript.rs`.

Delete `src/agent/codex/sessions.rs`.

Delete `src/agent/codex/sessions/tests.rs`.

Delete `src/agent/pi/sessions.rs`.

Delete `src/agent/pi/sessions/tests.rs`.

- [ ] **Step 6: Follow in the tests**

Codex always looks in a directory named `sessions`, so the tests give it one.

Run:

```sh
grep -rlE 'codex-(sessions|recovery-sessions|restart-sessions|recovery-matrix)"' src/tui/app_brain/tests \
  | xargs perl -pi -e 's/"(?:isolated-)?codex-(?:sessions|recovery-sessions|restart-sessions|recovery-matrix)"/"codex\/sessions"/'
perl -pi -e 's/create_dir\(sessions_dir\)/create_dir_all(sessions_dir)/' src/tui/app_brain/tests/receiver_durable_resume_completion.rs
grep -rl '"codex/sessions"' src/tui/app_brain/tests | wc -l
```

Expected: `9`.

In `src/agent/adapter_tests.rs`, replace:

```rust
    let projects = tempfile::tempdir().expect("projects dir");
    let project = projects.path().join("-workspaces-family brain");
    std::fs::create_dir(&project).expect("project dir");
```

with:

```rust
    let home = tempfile::tempdir().expect("Claude's directory");
    let projects_dir = home.path().join("projects");
    let project = projects_dir.join("-workspaces-family brain");
    std::fs::create_dir_all(&project).expect("project dir");
```

In `src/agent/adapter_tests.rs`, replace:

```rust
        projects.path().to_path_buf(),
```

with:

```rust
        projects_dir,
```

In `src/agent/adapter_tests/claude_resume.rs`, replace:

```rust
use crate::agent::{
    AgentError, AgentFrontend, AgentSession, ClaudeFrontend,
    claude::{SessionClaim, session_is_held_by_live_process, transcript_has_conversation},
};
```

with:

```rust
use crate::agent::{AgentError, AgentFrontend, AgentSession, ClaudeFrontend};
```

In `src/agent/adapter_tests/claude_resume.rs`, delete:

```rust
}

fn claim(pid: i32, session_id: &str) -> SessionClaim {
    SessionClaim {
        pid,
        session_id: session_id.to_owned(),
    }
```

In `src/agent/adapter_tests/claude_resume.rs`, delete:

```rust
}

#[test]
fn only_a_real_exchange_counts_as_a_resumable_conversation() {
    assert!(transcript_has_conversation(CONVERSATION));
    assert!(
        !transcript_has_conversation(METADATA_ONLY),
        "a title and an agent name are not a conversation"
    );
    assert!(!transcript_has_conversation(""));
    assert!(
        !transcript_has_conversation("not json at all\n"),
        "unreadable lines contribute no turn"
    );
```

In `src/agent/adapter_tests/claude_resume.rs`, delete:

```rust
fn a_session_is_held_only_when_its_own_claim_belongs_to_a_live_process() {
    let claims = [claim(94425, "held"), claim(11, "unrelated")];

    assert!(session_is_held_by_live_process(
        &claims,
        "held",
        always_alive
    ));
    assert!(
        !session_is_held_by_live_process(&claims, "held", never_alive),
        "a claim whose process has exited is stale, not a hold"
    );
    assert!(
        !session_is_held_by_live_process(&claims, "unclaimed", always_alive),
        "a live process holding some other session says nothing about this one"
    );
}

#[test]
```

In `src/agent/preflight/tests.rs`, replace:

```rust
    assert!(opencode::session::discover(&cmd, &root).is_err());
```

with:

```rust
    let session = crate::agent::AgentSession::new("ses-1").unwrap();
    assert!(
        OpenCodeFrontend::for_workspace(&cmd, &root)
            .can_resume_response_session(&session)
            .is_err()
    );
```

- [ ] **Step 7: Watch them pass**

Run:

```sh
cargo test --profile fast-test --lib agent::
cargo test --profile fast-test --lib app_brain
cargo test --profile fast-test --test pi_acceptance --test workspace_docs --test agent_registry_boundary
```

Expected: PASS.

- [ ] **Step 8: Bring the docs along**

In `docs/architecture.md`, replace:

```markdown
all. `pi/sessions.rs` reproduces pi's own working-directory encoding so resume
evidence is the session file pi would have written. `agent/command_probe.rs` (split into `budget.rs` for the copyable 30 s /
```

with:

```markdown
all. `pi/session_location.rs` holds the two variables with which a person moves pi's
sessions. `agent/evidence.rs` asks the toolkit whether an agent can still open a
conversation: each adapter says where that agent keeps its sessions on this computer,
the toolkit reads them, and brain logs why it turned one down. `agent/command_probe.rs` (split into `budget.rs` for the copyable 30 s /
```

In `docs/architecture.md`, replace:

```markdown
- `avandar-tui-kit` (`term`, `pty`, `agent`): borrows the terminal and gives it
  back, also after a crash, runs each agent in a pane, and knows how each agent is
  started and typed to. It is built on ratatui and
```

with:

```markdown
- `avandar-tui-kit` (`term`, `pty`, `agent`, `resume-evidence`): borrows the terminal and gives it
  back, also after a crash, runs each agent in a pane, and knows how each agent is
  started and typed to and which of its sessions can be resumed. It is built on
  ratatui and
```

In `docs/data-model.md`, replace:

```markdown
  (`ClaudeFrontend::resume_candidate_exists` +
  `agent::claude::project_dir_name` +
  `agent::claude::session_registry`); a session opened but never chatted in has a
```

with:

```markdown
  (`ClaudeFrontend::resume_candidate_exists`, read by the toolkit through
  `agent::evidence`); a session opened but never chatted in has a
```

In `docs/data-model.md`, replace:

```markdown
  rows are rejected. A stale DB candidate therefore falls through to the next
```

with:

```markdown
  rows are rejected, and so is an id that two rows describe differently. A stale DB candidate therefore falls through to the next
```

In `docs/decisions.md`, replace:

```markdown
  one of those flags. That changes what brain reports, never what it starts.
```

with:

```markdown
  one of those flags. That changes what brain reports, never what it starts.
- **The toolkit also reads what an agent stored.** The rules below on transcripts,
  live claims, rollouts and session files are the toolkit's now, and brain says
  where to look. What it does not recognize is no evidence, and brain starts fresh.
  Two things changed. A line of a Claude transcript that cannot be read counts for
  nothing and no longer hides the turns in the other lines. An OpenCode list with
  contradicting rows makes that session not resumable, where it was an error. An
  OpenCode command that fails or answers with no list still is one, because a person
  can repair it.
```

- [ ] **Step 9: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add -A src/agent && git add Cargo.toml Cargo.lock src docs
git commit -m "fix: resume a Claude conversation with an odd byte in it (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 5: Finish

**Files:** none.

- [ ] **Step 1: Check what is left**

```sh
rg -n 'PASTE_SETTLE|session_registry|find_rollout|SessionSnapshot|command_for_with|agent::input\b' src tests
rg -n 'avandar_tui_kit::agent' src --files-with-matches
```

Expected: nothing from the first. The second names files in `src/agent/` and
`src/open_target.rs` only.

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
  --supported-dir "$SUPPORTED" --results "$RESULTS/toolkit-agent-input-m1.jsonl"
python3 -B scripts/check_m2_sessions.py --matrix all --brain target/release/brain \
  --lease-brain target/test-leases/fast-test/brain \
  --supported-dir "$SUPPORTED" --results "$RESULTS/toolkit-agent-input-m2.jsonl"
```

Expected: every case `PASS`. For one flaky case, `--cases <name>` runs it alone.

- [ ] **Step 4: Needs a person: use it once**

This holds nothing back. The matrices use throwaway homes. Someone whose agents
are signed in opens brain with `target/release/brain -w <workspace>` and, for
each agent they use,

- sends a prompt of several lines from the tasks view while the agent works: it
  arrives whole and is queued;
- quits brain and opens it again: the conversation is back;
- starts a new session from the panel: the old text is gone.

- [ ] **Step 5: Push**

```sh
git push -u origin HEAD
git log --oneline origin/main..HEAD
```

Expected: four commits, each with its version. The repository has no CI
workflow, so Steps 2 and 3 are the checks.

Landing means brain holds no agent's keys, flags or file formats of its own, and
`m13-brain-agent-control` can put the toolkit's controller underneath.
