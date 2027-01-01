//! What tmux does with a clipboard sequence, as it says itself.

use std::env;
use std::io::Read;
use std::process::{Command, Stdio};
use std::time::Duration;

use super::tools::wait_for_child;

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
