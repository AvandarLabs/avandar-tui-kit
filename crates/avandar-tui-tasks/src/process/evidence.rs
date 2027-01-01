//! What the keeper finds out about a run, and whether it may let go of a child
//! whose group was never proved empty.
//!
//! Some systems never show their list of processes, so a keeper that waited for
//! proof there would wait for as long as the app runs.

use super::{
    board::Request,
    error::ProcessesLeft,
    group::{Left, ListEvidence, SignalOutcome},
};

/// What one pass of the keeper found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finding {
    /// The child runs.
    Alive,
    /// The system says nothing clear about the child.
    Unknown,
    /// The child ended and is still ours, and this is who is left of its group.
    Ended(Left),
}

impl Finding {
    /// What the app is told is left. `None` when that is nobody.
    pub const fn to_processes_left(self) -> Option<ProcessesLeft> {
        match self {
            Self::Alive => Some(ProcessesLeft::Child),
            Self::Unknown | Self::Ended(Left::Unclear(_)) => Some(ProcessesLeft::Unknown),
            Self::Ended(Left::Somebody) => Some(ProcessesLeft::Descendants),
            Self::Ended(Left::Nobody) => None,
        }
    }
}

/// What all passes so far found out about the group of one child.
#[derive(Debug, Clone, Copy)]
pub struct CleanupEvidence {
    /// What the last signal counts for.
    signal: SignalOutcome,
    /// Whether something spoke against an empty group: a survivor, a list that
    /// was not what it should be, or a signal that reached a living process.
    ///
    /// Neither a later refusal nor a missing list takes that back. Only two
    /// clean looks in a row do, and they end the run the ordinary way, so there
    /// is nothing here that clears it. A list that was not read this time says
    /// nothing at all, so it is not one of these.
    is_contradicted: bool,
}

impl CleanupEvidence {
    /// What is known before the first signal.
    pub const fn new() -> Self {
        Self {
            signal: SignalOutcome::Ineligible,
            is_contradicted: false,
        }
    }

    /// Takes in what a signal counts for, and whether it is known to have
    /// reached a living process.
    pub const fn record_signal(&mut self, signal: SignalOutcome, has_reached_somebody: bool) {
        self.signal = signal;
        self.is_contradicted |= has_reached_somebody;
    }

    /// Takes in what a pass found.
    pub const fn record_finding(&mut self, finding: Finding) {
        self.is_contradicted |= matches!(
            finding,
            Finding::Ended(Left::Somebody | Left::Unclear(ListEvidence::Inconsistent))
        );
    }

    /// Whether the keeper may collect the child without proof, after a pass that
    /// found `finding` with this `request`.
    ///
    /// Only when nobody can ask for another try, nobody waits for this one, the
    /// group was signaled while the child was ours, and the list that the system
    /// does not show is all that is missing.
    pub const fn may_release_after_abandonment(self, request: Request, finding: Finding) -> bool {
        let is_only_the_list_missing = matches!(
            finding,
            Finding::Ended(Left::Unclear(evidence)) if evidence.is_unavailable()
        );
        request.is_abandoned
            && request.is_budget_spent
            && self.signal.is_eligible()
            && !self.is_contradicted
            && is_only_the_list_missing
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::process::decision::Order;

    const HIDDEN: Finding = Finding::Ended(Left::Unclear(ListEvidence::Unavailable));
    const UNREAD: Finding = Finding::Ended(Left::Unclear(ListEvidence::Unread));
    const INCONSISTENT: Finding = Finding::Ended(Left::Unclear(ListEvidence::Inconsistent));
    const SOMEBODY: Finding = Finding::Ended(Left::Somebody);
    const NOBODY: Finding = Finding::Ended(Left::Nobody);
    const ABANDONED: Request = Request {
        order: Order::EndSlowly,
        is_budget_spent: true,
        is_abandoned: true,
    };

    /// Whether the last of these findings lets the keeper go, when every signal
    /// counted.
    fn may_release_after(findings: &[Finding]) -> bool {
        let mut evidence = CleanupEvidence::new();
        for finding in findings {
            evidence.record_signal(SignalOutcome::Sent, false);
            evidence.record_finding(*finding);
        }
        evidence.may_release_after_abandonment(ABANDONED, *findings.last().unwrap())
    }

    #[test]
    fn only_a_list_that_is_not_shown_may_be_missing() {
        for (findings, expected) in [
            (&[HIDDEN][..], true),
            (&[INCONSISTENT], false),
            (&[SOMEBODY], false),
            // That is for the ordinary way, and takes two looks.
            (&[NOBODY], false),
            (&[Finding::Alive], false),
            (&[Finding::Unknown], false),
            // What the child did before it ended is settled by its end.
            (&[Finding::Alive, Finding::Unknown, HIDDEN], true),
            (&[NOBODY, HIDDEN], true),
            (&[SOMEBODY, HIDDEN, HIDDEN], false),
            (&[INCONSISTENT, HIDDEN, HIDDEN], false),
            (&[SOMEBODY, NOBODY, HIDDEN], false),
            (&[INCONSISTENT, NOBODY, HIDDEN], false),
            // A list that was not read says nothing, neither now nor later.
            (&[UNREAD], false),
            (&[HIDDEN, UNREAD], false),
            (&[UNREAD, HIDDEN], true),
            (&[UNREAD, UNREAD, HIDDEN], true),
            (&[SOMEBODY, UNREAD, HIDDEN], false),
            (&[INCONSISTENT, UNREAD, HIDDEN], false),
        ] {
            assert_eq!(may_release_after(findings), expected, "{findings:?}");
        }
    }

    #[test]
    fn only_an_abandoned_run_with_a_spent_budget_may_release() {
        for (is_abandoned, is_budget_spent) in
            [(false, false), (false, true), (true, false), (true, true)]
        {
            let request = Request {
                is_budget_spent,
                is_abandoned,
                ..ABANDONED
            };
            let mut evidence = CleanupEvidence::new();
            evidence.record_signal(SignalOutcome::Sent, false);

            let may_release = evidence.may_release_after_abandonment(request, HIDDEN);

            assert_eq!(may_release, is_abandoned && is_budget_spent);
        }
    }

    #[test]
    fn the_last_signal_has_to_count_and_none_may_have_reached_somebody() {
        use SignalOutcome::{Ineligible, MacPermissionDenied, Sent};

        for (signals, expected) in [
            (&[][..], false),
            (&[(Sent, false)], true),
            (&[(MacPermissionDenied, false)], true),
            (&[(Ineligible, false)], false),
            (&[(Ineligible, false), (Sent, false)], true),
            (&[(Sent, false), (Ineligible, false)], false),
            (&[(Sent, true)], false),
            (&[(Sent, true), (MacPermissionDenied, false)], false),
            (&[(Ineligible, true), (MacPermissionDenied, false)], false),
        ] {
            let mut evidence = CleanupEvidence::new();
            for (signal, has_reached_somebody) in signals {
                evidence.record_signal(*signal, *has_reached_somebody);
            }

            let may_release = evidence.may_release_after_abandonment(ABANDONED, HIDDEN);

            assert_eq!(may_release, expected, "{signals:?}");
        }
    }
}
