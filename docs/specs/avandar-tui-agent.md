# `avandar-tui-agent` spec

Frontends for coding agents that run in a terminal: how each one is started,
resumed, typed into and stopped, behind one set of calls. An app that embeds
Claude Code, Codex, OpenCode or pi in a pane says "send this prompt" and does
not need to know which key submits it, how long to wait before pressing it, or
which flag resumes a session.

It follows [`architecture.md`](architecture.md) for conventions and
[`roadmap.md`](roadmap.md) for the signatures shared with other crates. Its
users are `dif` (`AvandarLabs/avandar`, in M8) and `brain` (`jpsyx/brain`, in
M13). [Slices](#slices) lists the work in order.

## Goals

1. **One vocabulary for every agent.** An intent (type, submit, send a prompt,
   run a command, start over) becomes the bytes and pauses that agent needs.
2. **A prompt goes out whole, and the app learns when it did not.** Text is one
   paste, the submit key a separate, later write, and two prompts never mix.
   Each prompt gets a result: written, not sent, or partly sent.
3. **Launching is data.** A launch is a value the app can read, change, check
   and hand over, with the app's own checks right before and right after the
   start.
4. **Resume only what can be resumed.** A saved session is resumed when the
   agent's own storage shows it, and given up only on proof that the agent
   refused it.
5. **Open to other agents.** The registry and the adapter trait take agents
   this crate has never heard of.
6. **No terminal needed.** The core knows nothing about panes. A pane is one
   transport, behind a feature.

## Non-goals

- Skipping an agent's permission prompts. No adapter adds such a flag, and an
  app that wants one writes it into its own configured command.
- Lifecycle hooks, progress observation, single-prompt tabs and a session
  store, which the architecture spec leaves out.
- Drawing the pane, encoding keys and stopping process groups. Those are the
  pty crate's.
- Checking whether an agent is installed, signed in or new enough.
- Driving an agent without its interactive interface (print modes, SDKs, app
  servers).
- The words of a prompt. The app writes them.
- Following each agent's releases automatically. See
  [Reference adapters](#reference-adapters).

## Dependencies and features

| Feature | Brings in | Adds |
| --- | --- | --- |
| None: the core | Nothing. The standard library only. | Everything not named below |
| `pty` | `avandar-tui-pty` | `PaneTransport`, and `InputWrite` to `PaneWrite` |
| `resume-evidence` | `serde_json` | `resume::evidence`: reading each agent's session storage |
| `uuid` | `uuid` with `v4` | `SessionId::new_random` |

There is no default feature. No signature needs a key event or a color, so the
core takes neither ratatui nor crossterm: an app encodes keys with the pty
crate and hands this crate the bytes. Dev-dependencies: `serde`, `serde_json`,
and `crossterm` for the stub agent.

A test keeps the core that way. `tests/core_dependencies.rs` runs
`cargo metadata --no-deps --offline` and fails when a dependency that is not a
dev-dependency is not optional, for any target, or when a `default` feature
turns something on. The feature check builds and tests the crate without
features.

The README says what the crate is not: an app that only wants to run one agent
in a pane, with a command line it writes itself, needs the pty crate and not
this one.

## Modules

| Module | File | Holds | Slice |
| --- | --- | --- | --- |
| `error` | `error.rs` | `AgentError` | core |
| `input` | `input.rs` | `InputWrite`, `InputSequence`, `PasteMode` | core |
| `quote` | `quote/{mod,posix,windows}.rs` | Quoting for POSIX shells and for Windows | core |
| `launch` | `launch/{mod,request,spec,build,shape,words,redact}.rs` | `LaunchRequest`, `LaunchSpec`, building one from the other, the plain-command check | core |
| `adapter` | `adapter.rs` | `AgentAdapter`, `AgentIntent`, `CompletionSignal`, `AgentEnvironment` | core |
| `adapters` | `adapters/{mod,composer,claude_code,codex,opencode,pi}.rs` | The four reference adapters | core |
| `resume` | `resume/{mod,session,plan,refusal}.rs` | `SessionId`, `SessionPlan`, the plan, the proof of a refusal | core |
| `resume::evidence` | `resume/evidence/{mod,claude_code,codex,opencode,pi}.rs` | Evidence per agent, behind `resume-evidence` | core |
| `registry` | `registry.rs` | `AgentRegistry<T>` | core |
| `status` | `status.rs` | `AgentStatus`, `AgentExit` | core |
| `transport` | `transport.rs` | `AgentTransport`, `SendId`, `SendResult`, `SendOutcome` | control |
| `controller` | `controller/{mod,readiness,submissions}.rs` | `AgentController<T>`, and when text can be sent | control |
| `queue` | `queue/{mod,reply_watcher}.rs` | `PromptQueue`, `ReplyWatcher` | control |
| `pane` | `pane/{mod,launch,ledger}.rs` | `PaneTransport` and `PaneLaunch`, behind `pty` | control |

The crate root re-exports every public type. Each file stays under 400 lines
of production code and each function under 45 lines. Tests of one agent sit
beside that agent.

## Slices

| Slice | Needs | Adds | Proved in |
| --- | --- | --- | --- |
| `m8-agent-core` | `m7-pty-render` | The modules marked core, their features, and `docs/agent.md`. The crate is `publish = false` and not in the umbrella. | Layers 1 and 2. Nothing in it reads or writes a terminal. |
| `m8-agent-control` | `m8-agent-core`, `m10-keys` | The modules marked control, the stub agent, its scenarios, the umbrella's `agent`, `resume-evidence` and `uuid`, and `agent` with `pty`. Removes `publish = false`. | Layers 1, 2, 3, 4, 6 and 7, all of them, with both Windows proofs |
| `m8-dif-agent` | `m8-agent-control`, `m7-dif-panes` | dif launches, resumes, types and queues through the toolkit | dif's own tests |
| `m13-brain-agent-input` | `m13-brain-pane`, `m8-agent-control` | brain's input, quoting, launch specs, adapters and evidence | brain's own tests |
| `m13-brain-agent-control` | `m13-brain-agent-input` | brain's controller, transport and registry | brain's own tests |

`m8-agent-control` uses nothing of `m10-keys`. The need only orders their edits
to `docs/testing.md`, `docs/terminals.md` and `ci.yml`.

## Input

A terminal agent treats a paste and a key press differently. The paste goes to
its composer, the key goes straight to its handler. When both arrive in one
write, the key can be handled before the text is in the composer: nothing is
submitted, or the key becomes one more line of text. Both source apps met this
and both fixed it with a pause.

| # | Rule | Why |
| --- | --- | --- |
| I1 | Text is one bracketed paste, `CSI 200~` to `CSI 201~`, in one write | The agent inserts it as text. Nothing in it can act as a key, even with a vim-style composer. |
| I2 | A line break becomes `CR` inside the paste | That is what a terminal sends for a pasted line break. `CRLF` and a lone `CR` count as one line break. |
| I3 | Every other control character is removed, except a tab | An escape inside the text could end the paste early, and the rest would run as keys |
| I4 | The key that acts on the text is its own write, 400 ms later | Measured against a real agent: one write loses the submit, and a separate later one lands |
| I5 | When the agent does not ask for bracketed paste, text is typed: one write without markers, I3 applies, and a line break is `LF` | Without the mode, the markers would show up as text. `LF` is Ctrl+J, which all four agents bind to "insert a line" by default. It holds no escape, so it cannot take a vim-style composer out of insert mode. |
| I6 | Text that is blank, or blank after I3, is an error, never an empty paste followed by a submit | Otherwise whatever the user had typed would be submitted |
| I7 | The wait for the agent to ask is bounded: see [When text can be sent](#when-text-can-be-sent) | An agent or a console that never asks would hold a prompt back forever |

```rust
/// How long an agent gets to apply a paste before the key that acts on it.
pub const DEFAULT_SUBMIT_SETTLE: Duration = Duration::from_millis(400);

/// One write, and how long to leave the agent alone before making it. `Debug`
/// shows the wait and the number of bytes, never the bytes.
#[derive(Clone, PartialEq, Eq)]
pub struct InputWrite {
    /// The wait before these bytes are written.
    pub settle: Duration,
    /// The bytes.
    pub bytes: Vec<u8>,
}

/// How text is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasteMode {
    /// The agent asked for bracketed paste: text is one marked paste.
    Bracketed,
    /// It did not: text is typed, without markers.
    Typed,
}

/// Writes in order. Built from text and keys, never from raw bytes the app
/// has not cleaned.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputSequence { /* private */ }

impl InputSequence {
    /// `text` as one write, cleaned by the rules above. Empty when nothing
    /// is left after cleaning.
    #[must_use]
    pub fn from_text(text: &str, paste_mode: PasteMode) -> Self;

    /// The bytes of keys a person or an adapter pressed, as one write with no
    /// wait. Meant for bytes from the pty crate's key, paste and mouse
    /// encoders, and for an adapter's own fixed keys.
    #[must_use]
    pub fn from_keys(key_bytes: impl Into<Vec<u8>>) -> Self;

    /// Adds a key as its own write, `settle` after the write before it.
    #[must_use]
    pub fn then_key(self, key_bytes: impl Into<Vec<u8>>, settle: Duration) -> Self;

    /// Adds another sequence. Its first write waits at least `settle`.
    #[must_use]
    pub fn then(self, following: Self, settle: Duration) -> Self;

    /// The writes, in order.
    #[must_use]
    pub fn writes(&self) -> &[InputWrite];

    /// The writes, for a transport to deliver.
    #[must_use]
    pub fn into_writes(self) -> Vec<InputWrite>;

    /// Whether there is nothing to write.
    #[must_use]
    pub fn is_empty(&self) -> bool;
}
```

`then_key` on an empty sequence still adds the key: an adapter uses it for a
submit with no text. I6 is checked by the controller and by
`AgentAdapter::input_for`, before a sequence exists.

## Sessions

```rust
/// An agent's own id for a conversation. `Debug` never shows it.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct SessionId { /* private */ }

impl SessionId {
    /// Trims and checks an id from storage or from an agent.
    ///
    /// # Errors
    ///
    /// [`AgentError::InvalidSessionId`] when it is blank, holds a control
    /// character or white space, or starts with `-`, which an agent would
    /// read as a flag.
    pub fn new(id: impl Into<String>) -> Result<Self, AgentError>;

    /// A new random UUID.
    #[cfg(feature = "uuid")]
    #[must_use]
    pub fn new_random() -> Self;

    /// The id, for storing it.
    #[must_use]
    pub fn as_str(&self) -> &str;
}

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
```

## Launching

### From a request to a spec

```rust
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
    pub fn new(working_directory: impl Into<PathBuf>, session: SessionPlan) -> Self;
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
    /// [`build_launch_spec`] sets it from the request, however the command is
    /// started. An app that puts a prompt in the command itself sets it too.
    pub has_first_prompt: bool,
}

impl LaunchSpec {
    /// A spec from its parts, with an empty environment, no session id and no
    /// first prompt.
    #[must_use]
    pub fn new(command: LaunchCommand, working_directory: impl Into<PathBuf>) -> Self;

    /// The bytes the operating system gets as a command line, after quoting.
    #[must_use]
    pub fn command_length(&self) -> usize;
}

/// The longest command line [`build_launch_spec`] accepts.
/// 96 KiB on macOS and Linux, where one argument stops at 128 KiB.
/// 30,000 on Windows, where a whole command line stops at 32,767 characters.
pub const MAX_COMMAND_LENGTH: usize;

/// Turns a request into a spec for the current platform. Starts nothing,
/// reads no file and writes none.
///
/// # Errors
///
/// - [`AgentError::NotPlainCommand`] when the method is `Direct`, or the
///   platform is Windows, and the command needs a shell.
/// - [`AgentError::CommandTooLong`] past [`MAX_COMMAND_LENGTH`].
/// - [`AgentError::Unsupported`] when this agent cannot do what was asked.
pub fn build_launch_spec(
    adapter: &dyn AgentAdapter,
    request: &LaunchRequest,
) -> Result<LaunchSpec, AgentError>;
```

None of these types shows a command, a prompt, a path or a value when it is
printed: see [What is never printed](#what-is-never-printed).

| # | Rule | Why |
| --- | --- | --- |
| L1 | The order is: configured command, `extra_arguments`, the adapter's arguments, prompt last | An app's flags stay together, and a prompt after `--` cannot be read as a flag |
| L2 | The configured command is used as written. Only what is added gets quoted. | It is the user's own line, with its own quoting |
| L3 | With `UserShell`, the line starts with `cd -- <working directory> &&` | A profile may have changed it. dif's line does this today. |
| L4 | `$SHELL` is read once, in `launch/build.rs`. Unset or empty means `/bin/sh`. | The rest stays pure and is tested with values |
| L5 | An argument with a NUL character is `Unsupported` | No system can pass one |
| L6 | The crate writes no file, so a failed launch leaves nothing to clean up here | What an app prepared for a launch, it removes itself |
| L7 | `has_first_prompt` follows the request, for `Shell`, `UserShell` and `Direct` alike. Nothing reads the finished command to find out. | A shell line cannot be parsed reliably, and an app may have changed it |

### Is the command a plain call?

An app may need to know whether the flags it adds will reach the agent
unchanged. With a wrapper script or a shell expression in between, it cannot
promise that.

```rust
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
    pub const fn current() -> Self;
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

/// What `command` is to `adapter`. Pure: nothing is run or looked up.
#[must_use]
pub fn inspect_command(
    command: &str,
    adapter: &dyn AgentAdapter,
    syntax: CommandSyntax,
) -> CommandShape;
```

- The program is compared by file name, without `.exe`, `.cmd` or `.bat` in
  Windows syntax.
- A blank command is the adapter's default, as everywhere.
- `--flag=value` counts as `--flag`, and `-cname=value` as `-c`. The adapter's own
  flags include the agent's other names for them (`-r`, `--config`, `-s`). A bare
  `--` always counts as one of them: nothing can be added behind it.
- POSIX words follow `sh`: single quotes, double quotes, backslashes. An
  unquoted `~`, `#`, glob or brace is `NeedsShell`, and so is `$` or a
  backtick outside single quotes.
- Windows words follow the argument parser: a backslash is ordinary unless it
  comes before a quote. An unquoted `%`, `^`, `&`, `|`, `<` or `>` is
  `NeedsShell`.
- `Direct` accepts `Plain` and `Wrapped` commands, but not a word that sets a
  variable: without a shell, nothing reads it.

### Quoting

```rust
/// `text` as one word for `/bin/sh`: single or double quotes, whichever is
/// shorter.
#[must_use]
pub fn quote_for_sh(text: &str) -> String;

/// `text` as one word for sh, bash, zsh and fish.
#[must_use]
pub fn quote_for_user_shell(text: &str) -> String;

/// `argument` as the Windows argument parser reads it. Quoted only when it
/// has to be.
#[must_use]
pub fn quote_for_windows(argument: &str) -> String;

/// `argument` for a `.cmd` or `.bat` that `cmd.exe /D /S /C` runs and that
/// forwards `%*` to a program.
///
/// # Errors
///
/// [`AgentError::Unsupported`] for a line break or a NUL character. They end
/// the command line, and dropping them would change a prompt silently.
pub fn quote_for_cmd_shim(argument: &str) -> Result<String, AgentError>;
```

| Target | Rules |
| --- | --- |
| `sh` | Single quotes, with `'` as `'\''`. Or double quotes with a backslash before `\`, `"`, `$` and a backtick, when that is shorter. |
| User's shell | Always single quotes. `'` becomes `'\''`, and a backslash is written outside them as `'\\'`, because fish gives it a meaning inside single quotes. |
| Windows program | Backslashes double only before a quote and at the end. A quote is `\"`. An empty argument is `""`. |
| `.cmd` shim | As measured in [`../terminals.md`](../terminals.md): always in double quotes, backslashes doubled before a quote and at the end, a quote as `"\^^^""`, and a percent sign as `%%cd:~,%` |

The `.cmd` rules survive two passes of `cmd.exe` and one of the argument
parser. `^`, `&`, `|`, `<`, `>`, parentheses, `!` and `%NAME%` arrive as
typed. On Windows a `LaunchSpec` is always `Direct` and carries unquoted
arguments, so the pty crate decides whether the program it found is a shim and
quotes for it. `quote_for_cmd_shim` is here for other transports, and for an
app that shows the user a command to copy. A `cmd.exe` line stops at 8,191
characters, so a shim's limit is lower than `MAX_COMMAND_LENGTH`. The
transport reports it.

An app that gets `Unsupported` or `CommandTooLong` for a first prompt starts
the agent without it, then sends it with [`send_prompt`](#the-controller) as
soon as [text can be sent](#when-text-can-be-sent).

## The adapter

```rust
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
    pub const fn new(
        names: &'static [&'static str],
        prefixes: &'static [&'static str],
    ) -> Self;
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

    /// The program name [`inspect_command`] compares with.
    fn program_name(&self) -> &str;

    /// Every flag [`AgentAdapter::launch_arguments`] can add.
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

`RunCommand` sends the name and a space as keys, waits, pastes the text, waits,
and presses the key `SendPrompt` uses. The first wait lets the agent's command
menu settle, and the second is I4. Without text it is the name, a wait and the
key. The name must have no white space or control characters, or it is
`Unsupported`.

### Reference adapters

```rust
/// Claude Code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaudeCodeAdapter { /* private */ }

impl ClaudeCodeAdapter {
    /// The adapter with [`DEFAULT_SUBMIT_SETTLE`].
    #[must_use]
    pub const fn new() -> Self;
    /// The same adapter with another wait before the key that submits.
    #[must_use]
    pub const fn with_submit_settle(self, submit_settle: Duration) -> Self;
}
impl Default for ClaudeCodeAdapter { /* new() */ }
impl AgentAdapter for ClaudeCodeAdapter { /* ... */ }

// The same constructors, `Default` and trait for each of these:
/// Codex.
pub struct CodexAdapter { /* private */ }
/// OpenCode.
pub struct OpenCodeAdapter { /* private */ }
/// pi.
pub struct PiAdapter { /* private */ }

impl PiAdapter {
    /// The same adapter with the keys pi uses on Windows. `new` picks them on
    /// Windows by itself. Meant for a Linux app inside WSL, where pi uses them
    /// too.
    #[must_use]
    pub const fn with_windows_keys(self) -> Self;
}

/// The four, in this order: Claude Code, Codex, OpenCode, pi.
#[must_use]
pub fn reference_adapters() -> Vec<Arc<dyn AgentAdapter>>;
```

Identity and environment:

| | Claude Code | Codex | OpenCode | pi |
| --- | --- | --- | --- | --- |
| `key` | `claude` | `codex` | `opencode` | `pi` |
| Default command and program | `claude` | `codex` | `opencode` | `pi` |
| Variables | `CLAUDE_CONFIG_DIR` | `CODEX_HOME` | `OPENCODE_*`, `NPM_CONFIG_REGISTRY`, `npm_config_registry` | `PI_CODING_AGENT_DIR`, `PI_CODING_AGENT_SESSION_DIR` |
| Takes a session id | Yes, a UUID | No | No | Yes |
| Completion | Hook | Hook | Hook | Hook |

API keys are not on these lists. An app that starts from a cleared environment
and signs in through a variable adds it itself.

Arguments, in order:

| | Claude Code | Codex | OpenCode | pi |
| --- | --- | --- | --- | --- |
| System prompt | `--append-system-prompt <text>` | `-c developer_instructions=<text as a TOML string>` | `Unsupported` | `--append-system-prompt <text>` |
| Fresh | `--session-id <uuid>`, or nothing without an id | Nothing | Nothing | `--session-id <id>`, or nothing without an id |
| Resume | `--resume <id>` | `resume <id>` | `--session <id>` | `--session-id <id>` |
| First prompt | `-- <text>` | `-- <text>` | `--prompt <text>` | `-- <text>` |

Input. The key after text always comes 400 ms later, in either paste mode:

| Intent | Claude Code | Codex | OpenCode | pi |
| --- | --- | --- | --- | --- |
| `Submit` | `CR` | `CR` | `CR` | `CR` |
| `SendPrompt` | text, `CR` | text, `HT` | text, `CR` | text, `ESC [13;3u`. On Windows and WSL: text, `DC1`. |
| `StartNewSession` | `/new CR` in one write | `/new HT` in one write | `/new`, 400 ms, `CR` | `/new CR` in one write |

Per agent:

- **Claude Code** refuses a `--session-id` that is not a UUID, so the adapter
  returns `Unsupported` for one. A refused resume prints "No conversation
  found with session ID". For a session that is open in the background it ends
  with the hint to add a flag "to branch off a copy". A prompt that arrives while
  it works is read between two steps of the running turn.
- **Codex** queues with Tab and steers with Enter. It picks its own session id
  and offers no way to choose one, so a fresh launch has no `session_id` in its
  spec. Its help calls `-c` a legacy way to set configuration, which still
  works. A refused resume prints "No saved session found with ID".
- **OpenCode** takes a system prompt only through an agent in its
  configuration, which the app would own. `--prompt` together with
  `--session` is only known to work with `--mini`, in version 1.19.6. The
  adapter therefore returns `Unsupported` for a resume with a first prompt,
  unless the command or `extra_arguments` has `--mini`. Its command menu needs
  the pause in `/new`.
- **pi** opens the session with that id and creates it when it is missing, so
  one flag serves both plans and a resume is never refused. It reads an
  argument starting with `@` as a file, even after `--`, so a first prompt
  that starts with `@` is `Unsupported`. Alt+Enter queues, and is sent as
  `CSI 13;3u` because pi can read `ESC CR` as Shift+Enter. On Windows and in
  WSL pi queues with Ctrl+Q instead, which is `DC1`. The adapter adds neither
  `--approve` nor `--no-approve`: whether to trust project files is the app's
  decision.

An agent's flags and keys change with its releases. Each adapter's docs name
the version it was last checked against. The check is the installed command's
`--help` and the agent's own list of keys, and starts no session. A wrong flag
is fixed here, in one place, as a patch release.

**Permission prompts.** A test builds a spec for every adapter with every
session plan, with and without prompts, and fails if an argument is one of the
flags in this list: `--dangerously-skip-permissions`,
`--allow-dangerously-skip-permissions`, `--permission-mode`,
`--permission-prompts`,
`--dangerously-bypass-approvals-and-sandbox`, `--dangerously-bypass-hook-trust`,
`--approve-for-me`, `--ask-for-approval`, `-a`, `--sandbox`, `-s`, `--approve`,
`--no-approve`, `--auto`.

## Resuming

### Evidence

Behind `resume-evidence`. Every agent keeps its conversations in its own
format, and none promises to keep that format. So evidence can only say yes on
something it recognizes, and everything else starts fresh.

```rust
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
) -> SessionPlan;

/// Runs the agent's own command with these arguments and returns what it
/// printed, within the app's time and size limits.
#[cfg(feature = "resume-evidence")]
pub type RunAgentCommand<'a> = dyn Fn(&[&str]) -> Option<String> + 'a;

/// What evidence is read from. The app supplies everything that touches the
/// system besides files.
#[cfg(feature = "resume-evidence")]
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

#[cfg(feature = "resume-evidence")]
impl<'a> EvidenceSources<'a> {
    /// Sources with no process check and no command.
    #[must_use]
    pub fn new(
        working_directory: &'a Path,
        home: Option<&'a Path>,
        read_variable: &'a dyn Fn(&str) -> Option<String>,
    ) -> Self;
}

/// Evidence for one of the four reference agents. `Missing` for any other
/// key. Reads files, so call it off the drawing thread.
#[cfg(feature = "resume-evidence")]
#[must_use]
pub fn find_resume_evidence(
    agent_key: &str,
    session_id: &SessionId,
    sources: &EvidenceSources<'_>,
) -> ResumeEvidence;
```

| Agent | Where | `Resumable` when |
| --- | --- | --- |
| Claude Code | `projects/<directory name>/<id>.jsonl` under `CLAUDE_CONFIG_DIR` or `~/.claude`. The name is the working directory with separators, colons and dots as `-`. If it is not there, every directory under `projects` is tried. | A line is a `user` or `assistant` record. `HeldElsewhere` when a `sessions/*.json` file names this session and a live process. |
| Codex | `sessions/<year>/<month>/<day>` under `CODEX_HOME` or `~/.codex`, newest first, three levels at most | A file is named `rollout-<time>-<id>.jsonl`, with the whole id at the end |
| OpenCode | `session list --format json --pure`, run by the app | The list has the id as a session with no parent, not archived or deleted, for this directory |
| pi | `sessions/--<directory name>--` under `PI_CODING_AGENT_DIR` or `~/.pi/agent`, or all of `PI_CODING_AGENT_SESSION_DIR` | A file is named `<time>_<id>.jsonl` |

- An unreadable file, unknown record or missing directory is `Missing`, never
  an error. A process claim that cannot be read claims nothing.
- The Codex row was checked against version 0.180.0. When an agent changes its
  format, its reader is corrected and tested with the new names. Until then its
  sessions start fresh.
- Ids are matched whole. A part of an id never matches.
- File names and session lists are parsed by pure functions, tested with
  fixtures that hold no real conversation.
- OpenCode's list reads a database that two readers can block. An app runs one
  at a time.

### A refused resume

An agent that ends soon after a resume has not necessarily refused it: it may
be missing a login, or have crashed. Giving up a session on that alone loses a
conversation.

```rust
/// What the app knows about a resumed agent that ended. `Debug` shows how much
/// output there was, never the output.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub struct ResumeFacts<'a> {
    /// How it ended.
    pub status: AgentStatus,
    /// How long it ran.
    pub ran_for: Duration,
    /// Whether anything was submitted to it, a first prompt included:
    /// [`AgentController::has_submitted`]. From then on its output can hold
    /// the user's own words.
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
    ) -> Self;
}

/// How long a started agent counts as starting. Default for `grace`.
pub const DEFAULT_START_GRACE: Duration = Duration::from_secs(5);

/// Whether the agent refused to resume. True only when it is known to have
/// ended with a failure within `grace`, nothing was submitted, and `adapter`
/// knows its last output as a refusal.
#[must_use]
pub fn is_resume_refused(
    adapter: &dyn AgentAdapter,
    facts: &ResumeFacts<'_>,
    grace: Duration,
) -> bool;
```

The function keeps nothing. Remembering refused ids for the rest of a run is
the job of the pty crate's `supervise`, which takes this answer as its proof,
or of an app without a pane.

## Registry

```rust
/// One agent and whatever the app keeps with it.
pub struct AgentEntry<T> { /* private */ }

impl<T> AgentEntry<T> {
    /// The agent's adapter.
    #[must_use]
    pub fn adapter(&self) -> &Arc<dyn AgentAdapter>;
    /// What the app stored with it.
    #[must_use]
    pub const fn payload(&self) -> &T;
}

/// The agents an app offers, in the order it added them.
pub struct AgentRegistry<T = ()> { /* private */ }

impl<T> AgentRegistry<T> {
    /// A registry with no agent.
    #[must_use]
    pub const fn new() -> Self;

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
    ) -> Result<(), AgentError>;

    /// The agent with exactly this key.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&AgentEntry<T>>;

    /// Every agent, in order.
    pub fn iter(&self) -> impl Iterator<Item = &AgentEntry<T>>;

    /// How many agents there are.
    #[must_use]
    pub fn len(&self) -> usize;
    /// Whether there is none.
    #[must_use]
    pub fn is_empty(&self) -> bool;
}

/// The same as [`AgentRegistry::new`], for any payload.
impl<T> Default for AgentRegistry<T> { /* ... */ }
```

Keys are compared exactly, because apps store them. A stored key whose agent
is gone is `None`, and the app decides what to do with its sessions. The
payload holds what one app needs per agent, such as a settings key or health
checks. There is no global registry, and nothing is registered by itself.

## Status and transport

```rust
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

/// Names one sequence. Counts up within one transport, across every agent it
/// starts, and is never used twice there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SendId(/* private */);

impl SendId {
    /// The id with this number, for a transport that hands out its own.
    #[must_use]
    pub const fn new(number: u64) -> Self;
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
    /// this platform cannot do.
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

impl<T: AgentTransport + ?Sized> AgentTransport for Box<T> { /* forwards */ }
```

The screen is not in the trait, because its type belongs to the pty crate. The
controller is generic over its transport and lends it out, so an app draws
`controller.transport().pane()`. An app with several kinds of transport uses
its own trait on top of this one.

### Queued, written, processed

These are three different facts.

| Fact | How the app learns it |
| --- | --- |
| Queued | `send` returned a `SendId` |
| Written | A `SendResult` with `Written`: the terminal took every byte, the submit key included |
| Processed by the agent | Never from this crate. An app that needs to know installs a hook of the agent's own. |

An agent can die, hang or ignore a key after everything was written. So nothing
here promises that a prompt was received once, only that this crate never
writes one twice by itself.

## The controller

One adapter and one transport, with the rules that hold for every agent.

```rust
/// Drives one agent through one transport.
pub struct AgentController<T> { /* private */ }

impl<T: AgentTransport> AgentController<T> {
    /// A controller with nothing started.
    #[must_use]
    pub fn new(adapter: Arc<dyn AgentAdapter>, transport: T) -> Self;

    /// The same controller with another bound on the wait for bracketed
    /// paste. Default: [`DEFAULT_PASTE_WAIT`].
    #[must_use]
    pub fn with_paste_wait(self, paste_wait: Duration) -> Self;

    /// The first half of a launch: builds the spec and starts nothing.
    ///
    /// # Errors
    ///
    /// Those of [`build_launch_spec`].
    pub fn prepare(&self, request: &LaunchRequest) -> Result<LaunchSpec, AgentError>;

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
    pub fn spawn(&mut self, spec: &LaunchSpec, now: Instant) -> Result<(), AgentError>;

    /// `prepare`, then `spawn`, for an app with no checks of its own.
    ///
    /// # Errors
    ///
    /// Those of the two halves. Returns the spec, for its `session_id`.
    pub fn launch(
        &mut self,
        request: &LaunchRequest,
        now: Instant,
    ) -> Result<LaunchSpec, AgentError>;

    /// How text would be written at `now`. `None` when nothing runs, and while
    /// the agent may still ask for bracketed paste.
    #[must_use]
    pub fn paste_mode(&self, now: Instant) -> Option<PasteMode>;

    /// When to ask [`AgentController::paste_mode`] again, if nothing else
    /// wakes the app before: the end of the wait. `None` when nothing waits,
    /// and once `paste_mode` was asked at that moment or later.
    #[must_use]
    pub fn next_deadline(&self) -> Option<Instant>;

    /// Puts text in the composer without submitting it.
    pub fn type_text(&mut self, text: &str, now: Instant) -> Result<SendId, AgentError>;
    /// Submits what the composer holds.
    pub fn submit(&mut self) -> Result<SendId, AgentError>;
    /// Sends text as a turn of its own, after a running one.
    pub fn send_prompt(&mut self, text: &str, now: Instant) -> Result<SendId, AgentError>;
    /// Runs one of the agent's commands, with text after it.
    pub fn run_command(
        &mut self,
        name: &str,
        text: &str,
        now: Instant,
    ) -> Result<SendId, AgentError>;
    /// Starts an empty conversation in the same process.
    pub fn start_new_session(&mut self, now: Instant) -> Result<SendId, AgentError>;
    /// Passes on bytes from the pty crate's key, paste or mouse encoder. They
    /// have no result.
    pub fn forward_input(&mut self, bytes: Vec<u8>) -> Result<(), AgentError>;

    /// The transport's results since the last call. Take them here and not
    /// from the transport: the controller reads them on the way.
    pub fn take_send_results(&mut self) -> Vec<SendResult>;

    /// Stops the agent. Calling it again, or before a launch, is `Ok`.
    ///
    /// # Errors
    ///
    /// The transport's error. The agent may still run, no other can start,
    /// and this can be called again.
    pub fn shutdown(&mut self) -> Result<(), AgentError>;

    /// Whether a shutdown failed and must be tried again before a start.
    #[must_use]
    pub fn has_pending_cleanup(&self) -> bool;
    /// Whether something was submitted to the latest agent: by a first prompt
    /// ([`LaunchSpec::has_first_prompt`]), by a method that submits, or by a
    /// forwarded write that is only `CR`. A sequence counts from the moment it
    /// is queued, and stops counting when its result is
    /// [`SendOutcome::NotSent`].
    #[must_use]
    pub fn has_submitted(&self) -> bool;
    /// What the transport reports now.
    #[must_use]
    pub fn status(&self) -> AgentStatus;
    /// The adapter it was made with.
    #[must_use]
    pub fn adapter(&self) -> &Arc<dyn AgentAdapter>;
    /// The transport, for drawing and reading.
    #[must_use]
    pub const fn transport(&self) -> &T;
    /// The transport, for resizing and scrolling.
    #[must_use]
    pub const fn transport_mut(&mut self) -> &mut T;
}

/// How long a started agent gets to ask for bracketed paste before text is
/// typed without it.
pub const DEFAULT_PASTE_WAIT: Duration = Duration::from_secs(5);
```

Each input method also documents: [`AgentError::NotRunning`] when nothing runs,
[`AgentError::EmptyText`] for blank text, [`AgentError::NotReady`] for the ones
that take `now`, and the adapter's or transport's error. After any of them,
nothing was queued.

| State | `spawn` | The methods that take `now` | `submit`, `forward_input` | `shutdown` |
| --- | --- | --- | --- | --- |
| Nothing started, or shut down | Starts | `NotRunning` | `NotRunning` | `Ok` |
| Running or `Unknown`, and `paste_mode` is `None` | `AlreadyRunning` | `NotReady` | Queued | Stops it |
| Running or `Unknown`, and `paste_mode` is known | `AlreadyRunning` | Queued | Queued | Stops it |
| Exited or `Lost` | Starts, in the same screen. `CleanupPending` when something the old one started may be alive. | `NotRunning` | `NotRunning` | Ends what is left |
| A shutdown failed | `CleanupPending` | `NotRunning` | `NotRunning` | Tries again |

- **A `Lost` agent ends with the shutdown that finds it.** `shutdown` returns the
  error once and leaves nothing pending: trying again would change nothing, and no
  agent could ever start.
- **The app's checks go between the halves.** `prepare` returns, the app looks
  at the spec, adds its variables and writes what it must, then calls `spawn`.
  When `spawn` returns, the app checks again and calls `shutdown` if something
  changed. No callback is needed, and nothing hides between the check and the
  start.
- **Every input method scrolls the transport to the end first**, so a person
  sees what was sent.
- **Enter is the app's to route.** An app that forwards keys sends a plain
  Enter through `submit` when it wants the adapter's key, and everything else
  through `forward_input`. A multi-line paste by a person goes through the pty
  crate's paste encoder, then `forward_input`.
- **A dead agent loses nothing silently.** `NotRunning` comes back before
  anything is queued, and what was queued before it died gets a result.
- **Dropping the controller drops the transport and proves nothing.** A pane
  then ends its processes within a bound and does not say whether it could. An
  app that has to know calls `shutdown`.

### When text can be sent

An agent asks for bracketed paste when its composer is ready. Text sent before
that can be lost or taken as keys. But some never ask, and a console between
the two can keep the request to itself. So the wait has an end:

| Since the start | The agent has asked | It has not |
| --- | --- | --- |
| Less than the paste wait | `Bracketed`, at once | `None`. The text methods return `NotReady`. |
| The paste wait or more | `Bracketed` | `Typed`: rule I5 |

- It is a pure function of the start, `now` and the transport's answer, asked
  again for each text. An agent that asks late gets marked pastes from then on.
- `NotReady` queues nothing. An app with a queue simply selects later: see
  [The queue](#the-queue). One without a queue tries again at `next_deadline`.
- `submit` and `forward_input` never wait. They are a person's own keys.
- 5 seconds is how long an agent counts as starting everywhere in this crate.
  An app that knows its agents to be slower sets more.

## The queue

An app often has items that should become prompts: review comments, messages,
tasks. The queue decides which, and when. It holds no text and no thread.

```rust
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
#[derive(Debug, Clone, Default)]
pub struct PromptQueue { /* private */ }

impl PromptQueue {
    /// A queue with nothing held.
    #[must_use]
    pub fn new() -> Self;

    /// A queue that remembers what was held when the app last quit.
    #[must_use]
    pub fn from_held(held_ids: impl IntoIterator<Item = String>) -> Self;

    /// Marks everything that exists when the app starts as already handled,
    /// except what was held. Only the first call does anything.
    pub fn seed_baseline(&mut self, existing_ids: impl IntoIterator<Item = String>);

    /// Asks for these items at once, even while the others are held. An id
    /// that is not open yet waits for its item. One that was sent, or is on
    /// its way, is ignored.
    pub fn request_now(&mut self, item_ids: impl IntoIterator<Item = String>);

    /// Picks from the items that are open now, except those that were sent or
    /// are on their way. Selects nothing before the baseline is set.
    pub fn select<'a, T>(
        &self,
        open_items: &'a [T],
        to_id: impl Fn(&T) -> &str,
        mode: DeliveryMode,
    ) -> QueueSelection<'a, T>;

    /// Records that a prompt with these items was queued as `send_id`. They
    /// are out of every selection until its result.
    pub fn mark_pending(
        &mut self,
        send_id: SendId,
        item_ids: impl IntoIterator<Item = String>,
    );

    /// Applies one result to the prompt it belongs to. `None`, and no change,
    /// for a sequence that is not one of this queue's prompts, such as text a
    /// person sent.
    pub fn settle(&mut self, result: SendResult) -> Option<PromptOutcome>;

    /// Makes items selectable again although the agent may have them. Only
    /// for a person who asked for it.
    pub fn put_back(&mut self, item_ids: impl IntoIterator<Item = String>);

    /// Gives up on every result that is still missing, because the transport
    /// was dropped. Its prompts count as [`PromptOutcome::Uncertain`], and
    /// these are their items. Call it before using the queue with another
    /// transport, whose ids start over.
    pub fn abandon_pending(&mut self) -> Vec<String>;
}

/// Notices replies that arrived since the app started, each one once.
#[derive(Debug, Clone, Default)]
pub struct ReplyWatcher { /* private */ }

impl ReplyWatcher {
    /// A watcher with no baseline yet.
    #[must_use]
    pub fn new() -> Self;

    /// The replies not seen before, in order. The first call only takes the
    /// baseline and returns none.
    pub fn observe<'a, T>(
        &mut self,
        replies: &'a [T],
        to_id: impl Fn(&T) -> &str,
    ) -> Vec<&'a T>;
}
```

An app's turn of the loop, with `queue` and `controller` as its own state:

```rust
for result in controller.take_send_results() {
    if let Some(PromptOutcome::Uncertain { item_ids }) = queue.settle(result) {
        show_uncertain(&item_ids);
    }
}
if controller.paste_mode(now).is_some() {
    let selection = queue.select(&open_comments, |comment| &comment.id, mode);
    for items in &selection.prompts {
        let item_ids = items.iter().map(|comment| comment.id.clone());
        // On an error the items were never marked, so they are still queued.
        let Ok(send_id) = controller.send_prompt(&build_wording(items), now) else {
            break;
        };
        queue.mark_pending(send_id, item_ids);
    }
}
```

| An item is | Selected again | Until |
| --- | --- | --- |
| Queued | Yes | Its prompt is queued with the transport |
| On its way | No, in any mode | Its own `SendResult` arrives |
| Sent (`Written`) | Never | |
| Returned (`NotSent`) | Yes, with a request to send it now still standing | Its next prompt |
| Uncertain (`PartlySent`) | No | A person asks, and the app calls `put_back` |

- **What is promised:** the queue never selects an item again by itself once a
  byte of its prompt may have left. **What is not:** that the agent received it,
  or received it once.
- Results are matched by `SendId` alone. One that arrives after the agent was
  replaced still settles its own prompt and touches no other.
- At exit, the app shuts the agent down, settles the last results, calls
  `select` with `Hold`, and saves the ids in `prompts` and in `held_ids`. An app
  that crashes with a prompt on its way forgets that the item was waiting. It
  never sends it twice.
- A held item is not a copy. The app passes the open items each time, so an
  edit made while it waits is sent as edited, and a deleted one is not sent.
- The baseline holds every existing id, not only the open ones. An item that
  was closed at the start and opened again is therefore not new.
- `held_ids` is a plain list. The app stores it when it changes.
- A "send all" request crossing from another thread is the app's flag.
  `avandar-tui-tasks` has a take-once slot for it.

## The pane transport

Behind `pty`.

```rust
/// An agent in an embedded terminal.
pub struct PaneTransport { /* private */ }

impl PaneTransport {
    /// `pane` has the size it is drawn at and no child yet. `environment` is
    /// where the child's variables start from. A launch adds the agent's
    /// names, prefixes and values.
    #[must_use]
    pub fn new(pane: Pane, environment: PaneEnvironment) -> Self;

    /// The pane, for drawing and for its modes.
    #[must_use]
    pub const fn pane(&self) -> &Pane;
    /// The pane, for selection and for the app's own lines.
    #[must_use]
    pub const fn pane_mut(&mut self) -> &mut Pane;
}

impl AgentTransport for PaneTransport { /* ... */ }

impl From<InputWrite> for PaneWrite { /* same settle, same bytes */ }

/// A [`LaunchSpec`] as a pane starts it. For an app that runs the pane itself
/// and does not use [`PaneTransport`].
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
    pub fn from_spec(spec: &LaunchSpec, environment: &PaneEnvironment) -> Self;
}
```

- **Status.** `PaneStatus` maps one to one: `Unknown` stays `Unknown`, and
  `Lost` stays `Lost`. The transport itself reports `NotStarted` before a
  launch and after a shutdown.
- **Results.** `send` is `Pane::write_tracked`, `forward` is `Pane::write`.
  The transport keeps which `WriteId` belongs to which `SendId` and turns each
  `WriteResult` into the `SendResult` with the same outcome. Its `SendId`s count
  on across agents, so an old agent's result never carries a new one's name.
- **After a result that is not `Written`,** `send` fails until the next start.
  Half a prompt may sit in the composer, and the next one must not join it.
- **Errors.** A pty error becomes `AgentError::Transport` with the error as its
  source. `Unsupported` keeps its text. From `spawn`, the pane's `StillRunning`
  and `CleanupUncertain` are `CleanupPending`. From `shutdown` they are
  `Transport { action: Shutdown }` with the pane's error as the source.
- **Environment.** With a cleared one, the agent's names and prefixes join the
  allowlist. With an inherited one they change nothing. Values win in both.
- An app draws, resizes and scrolls the pane as it likes. It leaves
  `write_tracked` and `take_write_results` to the transport.

### What the `pty` feature needs from the pty crate

Names here are what this spec assumes. The pty spec is right where they
differ.

| # | Need | Used by |
| --- | --- | --- |
| P1 | `PaneWrite { settle, bytes }` and `PaneStatus::{Running, Exited(PaneExit), Unknown, Lost}`, as the roadmap has them. `PaneExit` says whether the exit was a success, and its code when there is one. | `send`, `status` |
| P2 | `Pane` can exist, with a size, before its first child, and can start another child in the same screen after one ended | `spawn` |
| P3 | A pane starts from a program, a list of unquoted argument strings, a working directory and an environment. `Pane` is `Send`. | `spawn` |
| P4 | On Windows it finds the program through `PATH` and `PATHEXT`. For a `.cmd` or `.bat` it quotes every argument itself, and returns its `Unsupported` for a line break, a NUL character or a line that is too long. | `spawn` |
| P5 | `PaneEnvironment` is either cleared with an allowlist or inherited with exclusions, and takes more names, prefixes and explicit pairs, which win | `spawn` |
| P6 | `write` and `write_tracked` queue a list of `PaneWrite` as a unit and return at once. No other write lands between them, and each settle time is honored. `take_write_results` gives one result per tracked list, in order, also for lists still waiting when the child ends or is shut down, and also after another child was started. `WriteId` counts on across children. Writing to an ended child is an error. | `send`, `forward`, `take_send_results` |
| P7 | Shutdown stops the whole group or console within a budget and succeeds only on evidence. It can be called again, and is `Ok` when nothing runs. Starting while something of the earlier child may be alive is its own error. | `shutdown`, `spawn` |
| P8 | Resize that does nothing when unchanged, the four scroll methods, the visible text as a string, the child's process id as an `Option` | The rest of the trait |
| P9 | Whether the child has turned on bracketed paste | `is_paste_bracketed` |
| P10 | `pane_lab` takes the child to run, `--child <program> [arguments]`, and `--writes <path>`: a file of writes it queues as one unit on a documented key, logging when it made each one | The harness runs |

That a pane has new output is reported by the pane itself. This crate does not
pass it on: the app asks `transport().pane()`.

## Errors

```rust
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
        /// [`MAX_COMMAND_LENGTH`].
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
        source: Box<dyn std::error::Error + Send + Sync>,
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
```

`Display` is one sentence, such as "could not start the agent". `source()` is
the transport's error.

## What is never printed

Typed text, prompts, command lines, arguments, session ids, variable values,
paths and an agent's output reach no `Debug`, no `Display` and no error. Counts,
lengths, `SendId`s, item ids, agent keys, program names and variable names may.

| Type | Its `Debug` shows |
| --- | --- |
| `InputWrite`, and `InputSequence` through it | The wait and the number of bytes |
| `AgentIntent` | Which one, and the length of its text and name |
| `SessionId`, and `SessionPlan` through it | That there is one |
| `LaunchRequest`, `LaunchSpec`, `LaunchCommand` | The method, the program's file name, whether there is a session and a first prompt, how many arguments, how long the line |
| `LaunchEnvironment` | Names and prefixes |
| `CommandShape` | Which one, and how many arguments |
| `ResumeFacts` | The status, the time, `has_submitted`, and the length of the output |
| `EvidenceSources` | Which of its sources are set |
| `QueueSelection` | How many prompts, how many items in each, and the held ids. It needs no `T: Debug`. |
| `AgentRegistry`, `AgentEntry` | Agent keys, and never the payload |
| `AgentController`, `PaneTransport`, `PaneLaunch` | The agent's key, the status, and what the pty crate's own redacted types show |
| `AgentError` | The variant, its counts and the action. Of a source, only that there is one. |

One test per row builds the type with the same marker text in every field that
can hold any, formats it with `{:?}`, `{:#?}` and, for errors, `{}`, and fails
if the marker is there. For `AgentError` the marker is also in the source.

## Making a non-exhaustive type

An app outside the crate cannot write these as a literal, so each has a value
to start from. Their fields are public.

| Type | Starts from |
| --- | --- |
| `LaunchRequest` | `LaunchRequest::new(directory, session)`: the adapter's default command, `LaunchMethod::Shell`, nothing else |
| `LaunchSpec` | `LaunchSpec::new(command, directory)`, or `build_launch_spec` |
| `LaunchEnvironment` | `Default`: no names, prefixes or values |
| `LaunchMethod` | `Default`: `Shell`. Each variant can be written directly. |
| `AgentEnvironment` | `Default`, or `AgentEnvironment::new` |
| `ResumeFacts` | `ResumeFacts::new`, with all four facts |
| `EvidenceSources` | `EvidenceSources::new`: no process check and no command runner |
| `PaneLaunch` | `PaneLaunch::from_spec`. It is only read. |

`tests/public_api.rs` makes each of them from outside the crate.

## Test plan

No test starts a real agent, needs a login or uses the network.

### The stub agent

`crates/avandar-tui-agent/examples/stub_agent.rs`, with its parts in
`examples/stub_agent/`: a small program that behaves
like an agent's terminal side and records what it gets.

- It turns on raw mode and bracketed paste, writes a prompt line, then a
  `ready` line in its log and the file `<log>.ready`.
- `--log <path>`, or the variable `STUB_AGENT_LOG` when its arguments belong to
  an adapter. One JSON object per line: its arguments, the names of its
  variables, and each read with its bytes.
- `STUB_AGENT_MODE` picks a behavior: `refuse-resume` prints a known refusal
  and fails, `exit` ends after the first submit, `exit-on-text` ends after the
  text and before the key, `deaf` never reads, `no-paste` never turns on
  bracketed paste, `spawn-child` starts a second process that outlives it.
- `--mode` says the same as `STUB_AGENT_MODE`, and `PANE_LAB_CHILD_LOG` the same
  as `STUB_AGENT_LOG`.
- On Windows it asks the console for escape sequences when it asks for bracketed
  paste, as the agents do, and logs the bytes. With `no-paste` it reads key
  events, and logs each with the bytes the key stands for. It writes the request
  for bracketed paste itself on every platform, because crossterm refuses to on
  Windows.
- Ctrl+D ends it.

`examples/input_script.rs` takes an agent key, an intent and a text, and prints
the sequence as the file `pane_lab --writes` reads. That is how the pty
crate's lab types what this crate decided, without depending on it.

### Layer 1: `cargo test` on three platforms

| Area | Proves |
| --- | --- |
| Input | I1 to I6, in both paste modes. A text holding the end-of-paste marker stays inside its paste. Typed text holds no escape. CJK and emoji arrive whole. `then` and `then_key` keep order and waits. |
| Quoting | Each table row. Words quoted for `sh` come back unchanged from a real `sh`. The `.cmd` rules come back unchanged through a simulated double pass, and on Windows through a real shim. A line break is refused. |
| Command shape | Each bullet, in both syntaxes, on every platform |
| Launch | The argument order for every adapter and plan. L1 to L6. L7 for every adapter and every method, with a prompt, a blank one and none. |
| Printing | One marker test per row of [What is never printed](#what-is-never-printed) |
| Outside the crate | Every type in [Making a non-exhaustive type](#making-a-non-exhaustive-type), and an adapter and a transport of the app's own |
| Dependencies | The core brings in nothing |
| Adapters | Every cell of the three tables. The permission test. `owned_flags` covers every flag that `launch_arguments` can return. Each `Unsupported`. |
| Evidence | A fixture tree per agent: present, no turn, a longer id that contains this one, an unknown record, no directory. A held Claude Code session with a live and a dead process. |
| Refusal | Each condition alone is not enough. A resumed launch with a first prompt is never a refusal, `Unknown` and `Lost` never are. |
| Registry | Order, exact keys, a duplicate refused, an adapter from outside the crate |
| Controller | Each cell of the state table with a recording transport, a failed spawn that cleans up, a failed cleanup that can be retried, `Unknown` never treated as exited. `has_submitted` after a first prompt, a method, a lone `CR`, and a submit that came back `NotSent`. |
| Paste wait | With made-up times: `NotReady` before the end, `Bracketed` the moment the agent asks, `Typed` exactly at the end, `Bracketed` again when it asks late, the next deadline in each case |
| Queue | dif's rules: nothing at the start, held and flushed as one, one sent at once, a held item restored. Items on their way are in no selection, in any mode. Each row of the item table. |
| `PaneLaunch` | `has_first_prompt` and every argument, for a direct and a shell start |
| `pty` feature, with real children | The stub gets every argument of every adapter. A prompt arrives as one paste, then the key. A second launch uses the same screen. Shutdown leaves neither the stub nor the process of `spawn-child`, each checked by itself. |

Delivery has its own tests, first with a recording transport, then with a pane
and the stub:

| Case | How | Asserts |
| --- | --- | --- |
| The agent dies during the settle wait | `exit-on-text`, with a settle time of a minute, so the key cannot win | `PartlySent`. The items are `Uncertain`, and no later selection has them. |
| It dies before a byte left | A second prompt queued behind that one | `NotSent` for the second. Its items are `Returned` and selected next. |
| Overlapping prompts | Two prompts queued at once, and `select` in all three modes before any result | No selection has an item of either. The stub gets text, key, text, key. Two `Written`, in order, each settling its own items. |
| The session was replaced | A prompt waiting, shutdown, another launch, another prompt, and only then the results | The first result settles the first prompt alone. The ids differ. The second prompt is `Written`. |
| The transport was replaced | `abandon_pending`, then a transport whose ids start over | The old items are uncertain. A result with the same number settles only the new prompt. |
| Written is not processed | `deaf` | `Written`, while the stub's log has no read |
| Never asked for bracketed paste | `no-paste`, and a `now` past the wait | The text without markers, `LF` for its line break, then the key. No test waits 5 seconds. |

The tests find the stub in the build's `examples` directory, which
`cargo test -p avandar-tui-agent --all-features` builds. They wait for its
ready file or for a log line, never for a time.

### Layer 2: cross-target lint

The Windows and Unix branches of `launch` and `quote` type-check and lint for
both targets.

### Layers 3, 4, 6 and 7: `pane_lab` with the stub

Layer 3 is xterm.js on macOS, Linux and Windows, layer 4 tmux with both
configurations, layer 6 iTerm2, layer 7 the Windows console. The scenarios are
this crate's own file beside the lab's, with the stub as the child. All of them
pass before `m8-agent-control` lands.

| # | Scenario | Asserts |
| --- | --- | --- |
| A1 | `SendPrompt` with two lines, for each agent | One bracketed paste with both lines, then that agent's key. `pane_lab` logs two writes, the second at least 400 ms after the first. |
| A2 | `RunCommand` with text | The name as plain keys, the text as a paste, the key: three writes in order |
| A3 | Keys typed at the outer terminal while A1's submit waits | They reach the stub after the submit key |
| A4 | `StartNewSession` for OpenCode | `/new`, then `CR` as a later write |
| A5 | A1 in the typed form, with `no-paste` | Both lines, `LF` between them and no marker, then the key |

The 400 ms is asserted on the writer's own clock. The stub's side asserts order
and content only, joined across reads, since a loaded runner may read late. The
stub's log has the bytes on Windows too.

### Proof 1: an agent installed as a `.cmd` shim

On the Windows runner. The requirement is that such an agent starts, gets every
argument, and stops. `m7-pty-pane` proves the route with its own child, and
`m8-agent-control` proves it for agents, through `AgentController` and
`PaneTransport`. It has passed when all of these hold:

1. The shim is found by its bare name through `PATH` and `PATHEXT`, and by its
   path. Both have a space in the directory.
2. For each adapter, fresh and resumed, the stub logs exactly the arguments of
   `LaunchCommand::Direct`: the same number, the same text, in order.
3. Between them, those arguments hold: an empty one, spaces,
   `say "hello & world"`, `a\"b`, a trailing backslash, `%PATH%`, `100%`, `%1`,
   `^`, `&`, `|`, `<`, `>`, `(`, `)`, `!PATH!`, and CJK and emoji text. The
   system prompt and the first prompt each hold all of them at once.
4. 1 to 3 hold for a one-line shim that forwards `%*`, and for one that npm
   itself wrote, from a package made in the test's directory and installed
   without the network.
5. A line break, a NUL character, or a line longer than `cmd.exe` takes gives
   `Unsupported`, and no process was started. The same prompt then arrives
   whole through `send_prompt`.
6. After `shutdown`, neither `cmd.exe` nor the agent below it is alive, each
   checked by itself.

### Proof 2: a prompt arrives whole on Windows

A console sits between the pane and the agent. It may keep the agent's request
for bracketed paste to itself, or change what is written. The requirement is
the prompt, not the markers. It has passed when, on the Windows runner:

1. [`../terminals.md`](../terminals.md) records whether the pane sees the
   request, measured by `m7-pty-pane`, and the test expects that answer.
2. With the paste mode that follows from it, the stub logs every character of a
   two-line prompt with CJK and emoji, once and in order.
3. The line break does not reach it as a plain Enter, which would submit half
   the prompt.
4. The submit key arrives last, as that agent's key: Enter, Tab, or Ctrl+Q for
   pi.
5. A5 passes with the wait ended, whatever 1 says.

### Feature checks

No features, `pty`, `resume-evidence`, `uuid`, every feature.

## How the apps adopt it

### dif, `m8-dif-agent`

Paths are relative to `apps/difit-wrapper/` in `AvandarLabs/avandar`.

| Today | Then |
| --- | --- |
| `send_prompt_to_pty` and its submit thread in `src/tui/keymap.rs` | `send_prompt`, or `run_command` for wording that starts with a skill. The app's comparison wording stays. |
| `Plan`, `shell_quote`, `build_llm_command`, `project_dir_name` in `src/session.rs` | `ClaudeCodeAdapter` and `CodexAdapter`, `SessionPlan`, `LaunchRequest` with `UserShell { is_login: false, is_interactive: true }`. The file goes. `AgentKind` moves to a file of its own: it holds dif's short names and the sign it puts before a skill. |
| `src/tui/startup/llm_command.rs` | `find_resume_evidence`, `plan_session` and `launch`. dif saves `spec.session_id` when there is one, which keeps Codex ids out of storage as today. |
| The LLM pane and its respawn in `src/tui/app/` | `AgentController<PaneTransport>`: Ctrl+N is `shutdown`, then `launch` with the orientation prompt |
| `src/inject/dispatcher.rs` | `PromptQueue`. `held.json` stays and stores `held_ids`. The status line and the log say how many comments the agent may have in part. Their ids stay apart from the held ones. After Ctrl+N started another session, a "Send all" in bulk mode calls `put_back` with those still open, when its click names the offer that is current. |
| `src/inject/reply_watcher.rs` | `ReplyWatcher`, over the replies dif picks from its snapshot |
| `src/inject/{dispatch,mode,prompt}.rs` | Stay: which comments are open, the browser's switches, the words |

What a dif user sees: the submit comes 400 ms after the text instead of 200 ms.
A prompt that arrives while another waits for its submit no longer lands inside
it. A comment stays in the queue if the agent dies before any of it was
written, and is counted in a warning if the agent may have half of it. After
Ctrl+N such a comment waits for a "Send all" from a page that shows the present
offer: the page sends back the count and the version it shows. When dif quits
inside a prompt, the warning is also printed after the terminal is given back.
When Ctrl+N could not confirm the end of the old session, it may be pressed
again. A comment sent right after a start waits until the agent asks for
pastes, 5 seconds after the launch at most, and is typed then. A saved Claude
Code session without a single turn starts fresh, and so does a saved Codex id
without its session file.

A person may also check, with their own signed-in agent, whether a pasted
command name runs as a command. It is optional, needs separate authorization
for anyone else, and blocks nothing: `run_command` types the name either way.

### brain, `m13-brain-agent-input` and `m13-brain-agent-control`

| Today | Then | Slice |
| --- | --- | --- |
| `src/agent/input.rs` | `InputSequence`. brain's adapters return the toolkit's. | input |
| `shell_quote` in `src/agent/frontend.rs` and the private copy in `open_target.rs` | `quote_for_sh`, which quotes the same way, so stored command texts do not change. `open_target.rs` uses `quote_for_user_shell`: its line is typed into the shell a person has open, which may be fish. | input |
| The command builders in `src/agent/{claude,codex,opencode,pi}.rs` | The reference adapters' arguments. brain's own flags (tool servers, skills, extensions, `--agent`, `--mini`, trust) go in `extra_arguments`, and its default command keeps its own permission flag. | input |
| `LaunchSpec` in `src/agent/frontend.rs` | brain's type wraps the toolkit's and keeps its hook and capability records. Its own controller starts `PaneLaunch::from_spec` until the next slice. | input |
| `is_direct_invocation` in `src/agent/direct_command.rs` | `inspect_command`. The wrapper grammars stay. | input |
| `src/agent/claude/{session_registry,transcript}.rs`, `codex/sessions.rs`, `opencode/session.rs`, `pi/sessions.rs` | `find_resume_evidence`. brain supplies its process check and its bounded command runner. `opencode/session.rs` stays as that runner: inside a launch's time, one list at a time, with an error for an answer that is no list. | input |
| `AgentTransport` and the inner part of `AgentController` in `src/agent/controller/mod.rs` | brain's `AgentController` keeps its name and methods and holds the toolkit's. `prepare`, its own checks and grant, `spawn`, its own check again. A prompt sent before the agent is ready waits in brain's tab until `paste_mode` answers. | control |
| `static REGISTRATIONS` in `src/agent/registry.rs` | `AgentRegistry<T>` with brain's record as the payload. Stored keys stay the same. | control |

The preparation pipeline, launch bundles, grants, probes, observation and
readiness stay in brain. Its adapters keep their own trait and call the
toolkit's inside. brain registers the agents it has when the slice starts.

## Pending proofs

Each is settled inside its slice. One that fails is fixed and proved again. If
it cannot be, that one requirement is held, and changing it is a change to this
spec that needs its own approval. Writing the failure down does not pass it.

| Proof | Where | Passes when | What it holds if it fails |
| --- | --- | --- | --- |
| A `.cmd` shim gets every argument | `m7-pty-pane`, then `m8-agent-control` | The six points of [proof 1](#proof-1-an-agent-installed-as-a-cmd-shim) | Agents installed as shims on Windows, and with them the crate's first release |
| A prompt arrives whole on Windows | `m7-pty-pane`, then `m8-agent-control` | The five points of [proof 2](#proof-2-a-prompt-arrives-whole-on-windows) | Sending prompts on Windows, and with it the crate's first release |
| Each agent's flags and keys | First task of `m8-agent-core`, from the installed `--help` and the agent's own list of keys | Every cell of the adapter tables was read from the agent's current version. One that is not installed is put in a temporary directory for it. | That adapter |

All four were read while the plan was written. The first task of `m8-agent-core`
reads them again.

## Decisions

### Made for the user, not by them

| ID | What it settles here |
| --- | --- |
| [PX12](roadmap.md#made-for-the-user-not-by-them) | The crate has four reference adapters and an open registry keyed by the names apps already store, and brain adopts it with whichever agents it has when its slice starts. |
| [PX14](roadmap.md#made-for-the-user-not-by-them) | The design was approved for drafting only: the core depends on nothing, `pty` is the one edge to another toolkit crate, and the Windows proofs stay pending. |
| [PX17](roadmap.md#made-for-the-user-not-by-them) | The key that submits comes 400 ms after the text, for every agent and in both paste modes, which in dif replaces 200 ms. |
| [PX19](roadmap.md#made-for-the-user-not-by-them) | The crate is `publish = false` and out of the umbrella until `m8-agent-control` has passed every layer and both Windows proofs. |
| [PX20](roadmap.md#made-for-the-user-not-by-them) | The first version of this spec was sent back for changes, which this version has. |
| [PX24](roadmap.md#made-for-the-user-not-by-them) | This version was approved for the user as the basis for the plans. Its pending proofs stay pending. |
| [PX28](roadmap.md#made-for-the-user-not-by-them) | What dif's prompts do differently is wanted: one paste, no prompt inside another, one wait from the launch, held and uncertain comments apart, and fresh starts without evidence. |
| [PX29](roadmap.md#made-for-the-user-not-by-them), [PX36](roadmap.md#made-for-the-user-not-by-them) | In dif only a "Send all" that names the current offer puts an uncertain comment back, once another session runs. |

### Made in this spec

| Decision | Rejected | Why |
| --- | --- | --- |
| The core has no crossterm dependency | Taking `&KeyEvent` in the controller | Encoding keys is the pty crate's, and bytes are enough here |
| The controller is generic over its transport | A boxed transport with an optional screen in the trait | The screen type stays in the pty crate, and an app gets its real pane back |
| `prepare` and `spawn` are two calls with a public spec between them | A launch with before and after callbacks | No part takes a callback into the app, and the app sees exactly what runs |
| `PaneLaunch` is public | Only `PaneTransport` can turn a spec into a pane's command | brain uses the launch specs one slice before the controller |
| Adapters hold no command and touch no file | Adapters built from a command and directories | One value serves every pane, and tests need no setup |
| Sending and forwarding are two methods | A result for every key | Results nobody takes would pile up |
| A queue item is settled by its prompt's own result | Marking it when it is selected, or when it is queued | Between queueing and the last byte the agent can die |
| A partly sent prompt goes to a person | Sending it again, or dropping it silently | Again could run it twice, and silence loses a comment |
| Text that comes too early is `NotReady` | The controller holds the text and sends it later | One place keeps waiting text: the app or its queue. A held text would need its own order, limit and cancelling. |
| The wait for bracketed paste is measured from the start of the agent | A wait for each prompt | Where the request never arrives, only the first prompts wait |
| A typed line break is `LF` | `ESC CR`, which dif sends today | The escape takes a vim-style composer out of insert mode, and pi can read the pair as its queue key |
| `RunCommand` is its own intent | Looking for a leading `/` or `$` in a prompt | Guessing would turn a pasted path into a command |
| `sh` gets the shorter quoting, a user's shell gets single quotes | One function | brain's size limits rely on the first, and fish needs the second |
| A line break for a `.cmd` shim is an error | Dropping it, as the measurement code did | A silent change to a prompt is worse than an error the app can work around |
| Evidence takes a process check and a command runner from the app | Running them here | Time limits, cancelling and threads are the app's, and the crate starts nothing but the agent |
| Refusals are judged here and remembered in the pty crate's `supervise` | Remembering in both | One place decides what counts as proof |

## Open questions

1. **Should Codex prompts go through its `queue` command?** Codex can now queue
   a message for a session from outside. *Recommendation: no.* It needs a known
   session id and Codex's own background server, and the other three agents
   have nothing like it. Look again if typing into its interface breaks.
2. **Should a launch hold a first prompt back by itself when a shim cannot take
   it?** *Recommendation: no, not in the first release.* It would be the one
   text the controller holds. The app launches without it and sends it at
   `next_deadline` or before.
3. **Do the two copies of the `.cmd` rules stay?** The pty crate needs them to
   start a shim, and this crate's core cannot depend on it. *Recommendation:
   yes, both small, each with the argument list of proof 1 in its test.*
