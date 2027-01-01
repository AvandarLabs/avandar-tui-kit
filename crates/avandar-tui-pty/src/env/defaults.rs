//! What a child gets by default, per platform.

/// How variables work on one platform.
pub(super) struct PlatformVariables {
    /// Names a cleared environment lets through.
    pub(super) names: &'static [&'static str],
    /// Prefixes it lets through.
    pub(super) prefixes: &'static [&'static str],
    /// What a program finds in `TERM`, when it looks there at all.
    pub(super) terminal_name: Option<&'static str>,
    /// Whether `Path` and `PATH` are one variable.
    pub(super) is_case_ignored: bool,
}

/// macOS and Linux.
pub(super) const UNIX: PlatformVariables = PlatformVariables {
    names: &["HOME", "PATH", "SHELL", "LANG", "USER", "TMPDIR"],
    prefixes: &["LC_"],
    terminal_name: Some("xterm-256color"),
    is_case_ignored: false,
};

/// Windows. Without `SystemRoot` a program cannot even load its libraries.
pub(super) const WINDOWS: PlatformVariables = PlatformVariables {
    names: &[
        "SystemRoot",
        "PATH",
        "PATHEXT",
        "COMSPEC",
        "USERPROFILE",
        "APPDATA",
        "LOCALAPPDATA",
        "TEMP",
        "TMP",
        "USERNAME",
    ],
    prefixes: &[],
    terminal_name: None,
    is_case_ignored: true,
};

/// The platform this crate was built for.
pub(super) const CURRENT: PlatformVariables = if cfg!(windows) { WINDOWS } else { UNIX };

/// What a cleared environment lets through on this platform. A name that is
/// empty or has `=` never passes, and neither does the app's own `TERM`.
pub const DEFAULT_ENVIRONMENT_NAMES: &[&str] = CURRENT.names;
/// The prefixes it lets through on this platform.
pub const DEFAULT_ENVIRONMENT_PREFIXES: &[&str] = CURRENT.prefixes;
