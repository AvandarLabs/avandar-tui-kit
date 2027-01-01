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
