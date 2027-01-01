//! What a signal to the whole group counts for.

/// What became of a signal to the whole group. None of these says who is left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignalOutcome {
    /// The system took it. On macOS it reached a living process then.
    #[cfg(any(unix, test))]
    Sent,
    /// macOS did not permit it. That is its answer when only the ended child is
    /// left, and when what lives on belongs to another user.
    #[cfg(any(unix, test))]
    MacPermissionDenied,
    /// It counts for nothing: it failed or was skipped, the child was not known
    /// to be ours, or there is a job and no group.
    Ineligible,
}

impl SignalOutcome {
    /// Whether the group was signaled while the child was known to be ours.
    pub const fn is_eligible(self) -> bool {
        match self {
            #[cfg(any(unix, test))]
            Self::Sent | Self::MacPermissionDenied => true,
            Self::Ineligible => false,
        }
    }
}

/// What a signal to the group counts for. `result` is the system's answer, with
/// its number for an error, and `not_permitted` is the number that says so.
/// `is_ours` tells whether the look right before the signal found the child.
#[cfg(any(unix, test))]
pub const fn classify_signal(
    result: Result<(), i32>,
    not_permitted: i32,
    is_macos: bool,
    is_ours: bool,
) -> SignalOutcome {
    match result {
        Ok(()) if is_ours => SignalOutcome::Sent,
        Err(error) if is_ours && is_macos && error == not_permitted => {
            SignalOutcome::MacPermissionDenied
        }
        _ => SignalOutcome::Ineligible,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_signal_counts_by_the_system_and_its_answer() {
        use SignalOutcome::{Ineligible, MacPermissionDenied, Sent};

        const NOT_PERMITTED: i32 = 1;
        const NO_SUCH_PROCESS: i32 = 3;
        const MACOS: bool = true;
        const LINUX: bool = false;

        for (result, is_macos, expected) in [
            (Ok(()), LINUX, Sent),
            (Ok(()), MACOS, Sent),
            (Err(NOT_PERMITTED), MACOS, MacPermissionDenied),
            (Err(NOT_PERMITTED), LINUX, Ineligible),
            (Err(NO_SUCH_PROCESS), MACOS, Ineligible),
            (Err(NO_SUCH_PROCESS), LINUX, Ineligible),
        ] {
            let classify = |is_ours| classify_signal(result, NOT_PERMITTED, is_macos, is_ours);

            assert_eq!(classify(true), expected, "{result:?} {is_macos}");
            assert_eq!(classify(false), Ineligible);
        }
    }
}
