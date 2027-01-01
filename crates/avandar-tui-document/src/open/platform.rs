//! The system this was built for. The only place in this crate that asks.

/// The systems whose commands this crate knows.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    /// macOS.
    MacOs,
    /// Linux, and any other Unix.
    Linux,
    /// Windows.
    Windows,
}

impl Platform {
    /// The system this was built for. Any other Unix counts as Linux.
    #[must_use]
    pub const fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else {
            Self::Linux
        }
    }
}
