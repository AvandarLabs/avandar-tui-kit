//! What the environment says about the terminal, read once.

use std::ffi::{OsStr, OsString};
use std::io::IsTerminal;
use std::{env, fmt, io};

#[cfg(test)]
mod tests;

/// `NO_COLOR` is present and not empty. Ask it, for example, before picking a
/// theme.
#[must_use]
pub fn is_color_disabled(no_color: Option<&OsStr>) -> bool {
    no_color.is_some_and(|value| !value.is_empty())
}

/// The system the app runs on, as far as terminals and clipboards differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum HostSystem {
    /// macOS.
    MacOs,
    /// Linux with a system of its own.
    Linux,
    /// Linux inside Windows, where the terminal and the clipboard are Windows's.
    Wsl,
    /// Windows.
    Windows,
    /// Any other Unix.
    OtherUnix,
}

impl HostSystem {
    /// The system this build is for. WSL looks like Linux to the compiler.
    const fn from_build() -> Self {
        if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(target_os = "linux") {
            Self::Linux
        } else if cfg!(windows) {
            Self::Windows
        } else {
            Self::OtherUnix
        }
    }
}

/// Which standard streams are terminals.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct TerminalStreams {
    /// Standard input is a terminal.
    pub is_stdin_terminal: bool,
    /// Standard output is a terminal.
    pub is_stdout_terminal: bool,
    /// Standard error is a terminal.
    pub is_stderr_terminal: bool,
}

/// Which display servers the environment names.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DisplayServers {
    /// `WAYLAND_DISPLAY` is set.
    pub has_wayland: bool,
    /// `DISPLAY` is set.
    pub has_x11: bool,
}

/// What the environment says about the terminal. A snapshot: nothing here is
/// read again. An empty variable counts as absent. `Debug` shows the flags,
/// and for the three texts only whether they are set.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct TerminalEnvironment {
    /// The system the app runs on.
    pub host: HostSystem,
    /// `TERM`.
    pub term: Option<String>,
    /// `TERM_PROGRAM`. Nothing here decides by it.
    pub term_program: Option<String>,
    /// `TERM_PROGRAM_VERSION`. Nothing here decides by it.
    pub term_program_version: Option<String>,
    /// `TMUX` is set.
    pub is_tmux: bool,
    /// `SSH_CONNECTION`, `SSH_CLIENT` or `SSH_TTY` is set.
    pub is_ssh: bool,
    /// `NO_COLOR` is set. See [`is_color_disabled`].
    pub is_color_disabled: bool,
    /// The display servers the environment names.
    pub displays: DisplayServers,
    /// Which standard streams are terminals.
    pub streams: TerminalStreams,
}

impl TerminalEnvironment {
    /// Reads the process's environment and standard streams.
    #[must_use]
    pub fn detect() -> Self {
        Self {
            streams: TerminalStreams {
                is_stdin_terminal: io::stdin().is_terminal(),
                is_stdout_terminal: io::stdout().is_terminal(),
                is_stderr_terminal: io::stderr().is_terminal(),
            },
            ..Self::from_lookup(|name| env::var_os(name))
        }
    }

    /// The same decisions over any lookup, with every stream not a terminal.
    ///
    /// `host` is the build's own system, or [`HostSystem::Wsl`] on Linux when
    /// `WSL_DISTRO_NAME` is set.
    #[must_use]
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<OsString>) -> Self {
        let find = |name| lookup(name).filter(|value| !value.is_empty());
        let find_text = |name| find(name).map(|value| value.to_string_lossy().into_owned());
        let is_set = |name| find(name).is_some();
        let host = match HostSystem::from_build() {
            HostSystem::Linux if is_set("WSL_DISTRO_NAME") => HostSystem::Wsl,
            host => host,
        };
        Self {
            host,
            term: find_text("TERM"),
            term_program: find_text("TERM_PROGRAM"),
            term_program_version: find_text("TERM_PROGRAM_VERSION"),
            is_tmux: is_set("TMUX"),
            is_ssh: ["SSH_CONNECTION", "SSH_CLIENT", "SSH_TTY"]
                .into_iter()
                .any(is_set),
            is_color_disabled: is_color_disabled(lookup("NO_COLOR").as_deref()),
            displays: DisplayServers {
                has_wayland: is_set("WAYLAND_DISPLAY"),
                has_x11: is_set("DISPLAY"),
            },
            streams: TerminalStreams::default(),
        }
    }

    /// `TERM` is `dumb`. An app can use it, for example, to print plain lines
    /// instead of opening a screen.
    #[must_use]
    pub fn is_dumb(&self) -> bool {
        self.term.as_deref() == Some("dumb")
    }
}

impl fmt::Debug for TerminalEnvironment {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TerminalEnvironment")
            .field("host", &self.host)
            .field("has_term", &self.term.is_some())
            .field("has_term_program", &self.term_program.is_some())
            .field(
                "has_term_program_version",
                &self.term_program_version.is_some(),
            )
            .field("is_tmux", &self.is_tmux)
            .field("is_ssh", &self.is_ssh)
            .field("is_color_disabled", &self.is_color_disabled)
            .field("displays", &self.displays)
            .field("streams", &self.streams)
            .finish()
    }
}
