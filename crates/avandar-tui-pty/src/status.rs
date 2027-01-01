//! What is known about a child.

/// What is known about a child.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaneStatus {
    /// It runs.
    Running,
    /// The child ended with this status.
    Exited(PaneExit),
    /// The system could not say. The child may still be running.
    Unknown,
    /// Something else collected the child. How it ended is not known, and the
    /// pane never signals it again.
    Lost,
}

/// How a child ended.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaneExit {
    /// Its exit code. `None` when a signal ended it.
    pub code: Option<u32>,
    /// The signal that ended it. Always `None` on Windows.
    pub signal: Option<i32>,
}

impl PaneExit {
    /// An end with this exit code or signal, for an app that has to build one
    /// itself, as when it tests what it does with an ended child.
    #[must_use]
    pub const fn new(code: Option<u32>, signal: Option<i32>) -> Self {
        Self { code, signal }
    }

    /// Whether it ended by itself with code 0.
    #[must_use]
    pub const fn is_success(&self) -> bool {
        matches!(self.code, Some(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_code_zero_is_a_success() {
        let exit = |code, signal| PaneExit { code, signal };

        assert!(exit(Some(0), None).is_success());
        assert!(!exit(Some(1), None).is_success());
        assert!(!exit(None, Some(9)).is_success());
    }
}
