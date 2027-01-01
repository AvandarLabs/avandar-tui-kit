//! What a run does next, decided from what is known about it and the time.
//!
//! Nothing here looks at a process, a thread or a clock.

use std::{
    process::ExitStatus,
    time::{Duration, Instant},
};

use super::{error::ProcessesLeft, output::ProcessStream, settings::ProcessSettings};

/// How long a stream that nothing attached holds is still read.
const DRAIN_TIME: Duration = Duration::from_secs(1);

/// What the last look at the child said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChildState {
    Alive,
    /// It ended and is still ours.
    Ended(ExitStatus),
    /// The system gave no clear answer.
    Unknown,
    /// Something else collected it.
    Lost,
}

/// Whether anything of the run is left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cleanup {
    /// This, by the last look.
    Left(ProcessesLeft),
    /// Nothing, on evidence, and the child is collected.
    Gone,
}

/// What ended the run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The child itself, with this status.
    Ended(ExitStatus),
    Cancelled,
    ReadFailed(ProcessStream),
    LimitExceeded(ProcessStream),
    /// It took longer than this.
    TimedOut(Duration),
    /// The system said nothing clear for a whole cleanup budget.
    NoAnswer,
}

/// What is known about a run at one moment.
#[derive(Debug, Clone, Copy)]
pub struct Known {
    pub child: ChildState,
    pub are_streams_open: bool,
    /// What went wrong with a stream.
    pub trouble: Option<Outcome>,
    pub cleanup: Cleanup,
}

/// What the keeper has to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// Look at the child, and leave it alone.
    Watch,
    /// End everything attached, and prove it.
    End,
    /// The same, less and less often.
    EndSlowly,
}

/// How the run stands after a look at it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Running,
    Unknown,
    /// Nothing attached is left, and this is what the run came to.
    Finished(Outcome),
    Lost,
    /// A cleanup budget ended without evidence. The outcome is there the first
    /// time.
    Incomplete(ProcessesLeft, Option<Outcome>),
    CleanupPending,
    Settled,
}

#[derive(Debug, Clone, Copy)]
enum Stage {
    /// The child runs, or a stream is open after its end.
    Watching {
        grace: Option<Deadline>,
        no_answer: Option<Deadline>,
    },
    /// The run is over, and what is attached is being ended.
    Ending {
        outcome: Outcome,
        budget: Deadline,
    },
    /// Nothing attached is left. A stream that is open is held by something
    /// that left the group.
    Draining {
        outcome: Outcome,
        end: Deadline,
    },
    /// The run's outcome was returned with an incomplete cleanup.
    Incomplete {
        retry: Option<Deadline>,
    },
    Settled,
}

/// A moment that never comes when the clock cannot say it.
#[derive(Debug, Clone, Copy)]
struct Deadline(Option<Instant>);

impl Deadline {
    fn after(now: Instant, duration: Duration) -> Self {
        Self(now.checked_add(duration))
    }

    fn has_passed(self, now: Instant) -> bool {
        self.0.is_some_and(|deadline| deadline <= now)
    }
}

/// Where one run stands.
#[derive(Debug)]
pub struct Decision {
    /// The time the run has, and when that is over.
    timeout: Option<(Duration, Deadline)>,
    stream_grace: Duration,
    cleanup_budget: Duration,
    stage: Stage,
    is_abandoned: bool,
}

impl Decision {
    /// A run that starts at `now`.
    pub fn new(settings: &ProcessSettings, now: Instant) -> Self {
        Self {
            timeout: settings
                .timeout
                .map(|timeout| (timeout, Deadline::after(now, timeout))),
            stream_grace: settings.stream_grace,
            cleanup_budget: settings.cleanup_budget,
            stage: Stage::Watching {
                grace: None,
                no_answer: None,
            },
            is_abandoned: false,
        }
    }

    /// Takes in what is known at `now`.
    pub fn advance(&mut self, known: Known, now: Instant) -> Step {
        if matches!(self.stage, Stage::Settled) {
            return Step::Settled;
        }
        if known.child == ChildState::Lost {
            self.stage = Stage::Settled;
            return Step::Lost;
        }
        self.watch(known, now);
        self.notice_trouble(known);
        self.end(known, now)
    }

    /// The app wants the run to end.
    pub fn kill(&mut self, now: Instant) {
        let budget = Deadline::after(now, self.cleanup_budget);
        match &mut self.stage {
            Stage::Watching { .. } => {
                self.stage = Stage::Ending {
                    outcome: Outcome::Cancelled,
                    budget,
                };
            }
            Stage::Ending { outcome, .. } | Stage::Draining { outcome, .. } => {
                replace_a_normal_end(outcome, Outcome::Cancelled);
            }
            Stage::Incomplete { retry } => {
                retry.get_or_insert(budget);
            }
            Stage::Settled => {}
        }
    }

    /// Nobody is left to take a line or the result.
    ///
    /// This only skips the wait for an open stream. `Board::abandon` is what
    /// says that the owner is gone.
    pub const fn abandon(&mut self) {
        self.is_abandoned = true;
    }

    /// What the keeper has to do at this stage.
    pub const fn order(&self) -> Order {
        match self.stage {
            Stage::Watching { .. } => Order::Watch,
            Stage::Ending { .. } | Stage::Incomplete { retry: Some(_) } => Order::End,
            Stage::Draining { .. } | Stage::Incomplete { retry: None } | Stage::Settled => {
                Order::EndSlowly
            }
        }
    }

    /// The nearest moment at which time alone changes something.
    pub fn next_deadline(&self) -> Option<Instant> {
        let deadlines = match self.stage {
            Stage::Watching { grace, no_answer } => {
                [self.timeout.map(|(_, deadline)| deadline), grace, no_answer]
            }
            Stage::Ending { budget, .. } => [Some(budget), None, None],
            Stage::Draining { end, .. } => [Some(end), None, None],
            Stage::Incomplete { retry } => [retry, None, None],
            Stage::Settled => [None; 3],
        };
        deadlines
            .into_iter()
            .flatten()
            .filter_map(|deadline| deadline.0)
            .min()
    }

    /// Decides whether the run is over, while it is not.
    fn watch(&mut self, known: Known, now: Instant) {
        let Stage::Watching { grace, no_answer } = &mut self.stage else {
            return;
        };
        if known.child == ChildState::Unknown {
            no_answer.get_or_insert_with(|| Deadline::after(now, self.cleanup_budget));
        } else {
            *no_answer = None;
        }
        let ended = match known.child {
            ChildState::Ended(status) => {
                let grace = grace.get_or_insert_with(|| Deadline::after(now, self.stream_grace));
                // A stream still open when the time was up counts as too long,
                // however late this look comes.
                let is_in_time = self
                    .timeout
                    .is_none_or(|(_, limit)| !limit.has_passed(now) || grace.0 < limit.0);
                let is_over = !known.are_streams_open || (grace.has_passed(now) && is_in_time);
                is_over.then_some(Outcome::Ended(status))
            }
            _ => None,
        };
        let timed_out = self
            .timeout
            .filter(|(_, deadline)| deadline.has_passed(now))
            .map(|(timeout, _)| Outcome::TimedOut(timeout));
        let gave_no_answer = no_answer
            .filter(|deadline| deadline.has_passed(now))
            .map(|_| Outcome::NoAnswer);
        let outcome = known.trouble.or(ended).or(timed_out).or(gave_no_answer);
        if let Some(outcome) = outcome {
            self.stage = Stage::Ending {
                outcome,
                budget: Deadline::after(now, self.cleanup_budget),
            };
        }
    }

    /// A stream can fail or pass its limit after the child ended normally.
    const fn notice_trouble(&mut self, known: Known) {
        if let (Stage::Ending { outcome, .. } | Stage::Draining { outcome, .. }, Some(trouble)) =
            (&mut self.stage, known.trouble)
        {
            replace_a_normal_end(outcome, trouble);
        }
    }

    /// Follows the cleanup to its end, once the run is over.
    fn end(&mut self, known: Known, now: Instant) -> Step {
        if let (Stage::Ending { outcome, .. }, Cleanup::Gone) = (self.stage, known.cleanup) {
            self.stage = Stage::Draining {
                outcome,
                end: Deadline::after(now, DRAIN_TIME),
            };
        }
        match (self.stage, known.cleanup) {
            (Stage::Draining { outcome, end }, _)
                if !known.are_streams_open || end.has_passed(now) || self.is_abandoned =>
            {
                self.stage = Stage::Settled;
                Step::Finished(outcome)
            }
            (Stage::Ending { outcome, budget }, Cleanup::Left(left)) if budget.has_passed(now) => {
                self.stage = Stage::Incomplete { retry: None };
                Step::Incomplete(left, Some(outcome))
            }
            (Stage::Incomplete { .. }, Cleanup::Gone) => {
                self.stage = Stage::Settled;
                Step::Settled
            }
            (Stage::Incomplete { retry: Some(retry) }, Cleanup::Left(left))
                if retry.has_passed(now) =>
            {
                self.stage = Stage::Incomplete { retry: None };
                Step::Incomplete(left, None)
            }
            (Stage::Incomplete { .. }, _) => Step::CleanupPending,
            _ if known.child == ChildState::Unknown => Step::Unknown,
            _ => Step::Running,
        }
    }
}

/// What went wrong counts more than a child that ended by itself. Of two
/// things that went wrong the first counts.
const fn replace_a_normal_end(outcome: &mut Outcome, replacement: Outcome) {
    if matches!(outcome, Outcome::Ended(_)) {
        *outcome = replacement;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIMEOUT: Duration = Duration::from_secs(60);
    const GRACE: Duration = Duration::from_secs(2);
    const BUDGET: Duration = Duration::from_secs(1);
    const ALMOST_TIMEOUT: Duration = Duration::from_millis(59_999);
    const ALMOST_GRACE: Duration = Duration::from_millis(1_999);
    const ALMOST_BUDGET: Duration = Duration::from_millis(999);
    const ALMOST_DRAIN_TIME: Duration = Duration::from_millis(999);

    const ALIVE: Known = Known {
        child: ChildState::Alive,
        are_streams_open: true,
        trouble: None,
        cleanup: Cleanup::Left(ProcessesLeft::Child),
    };
    const UNKNOWN: Known = Known {
        child: ChildState::Unknown,
        cleanup: Cleanup::Left(ProcessesLeft::Unknown),
        ..ALIVE
    };
    const LOST: Known = Known {
        child: ChildState::Lost,
        ..ALIVE
    };
    const TOO_MUCH: Outcome = Outcome::LimitExceeded(ProcessStream::Stdout);

    /// A normal end, as an outcome and as what is known of the child.
    fn create_normal_end() -> (Outcome, ChildState) {
        let status = ExitStatus::default();
        (Outcome::Ended(status), ChildState::Ended(status))
    }

    /// The child ended, and something it started holds a stream.
    fn create_held_known() -> Known {
        Known {
            child: create_normal_end().1,
            cleanup: Cleanup::Left(ProcessesLeft::Descendants),
            ..ALIVE
        }
    }

    /// The child ended and so did its streams.
    fn create_done_known() -> Known {
        Known {
            are_streams_open: false,
            ..create_held_known()
        }
    }

    /// Everything is gone and collected.
    fn create_gone_known() -> Known {
        Known {
            cleanup: Cleanup::Gone,
            ..create_done_known()
        }
    }

    fn create_run() -> (Decision, Instant) {
        let now = Instant::now();
        let settings = ProcessSettings {
            timeout: Some(TIMEOUT),
            stream_grace: GRACE,
            cleanup_budget: BUDGET,
            ..ProcessSettings::default()
        };
        (Decision::new(&settings, now), now)
    }

    /// A run that comes to `outcome` right after its start and is being ended.
    fn create_ending_run(outcome: Outcome) -> (Decision, Instant) {
        let (mut decision, now) = create_run();
        decision.stage = Stage::Ending {
            outcome,
            budget: Deadline::after(now, BUDGET),
        };
        (decision, now)
    }

    /// What is known all the time, how long, and what the run came to.
    fn build_end_rows() -> [(Known, Duration, Option<Outcome>); 12] {
        let trouble = Known {
            trouble: Some(TOO_MUCH),
            ..ALIVE
        };
        let ended = create_normal_end().0;
        let quiet = Known {
            are_streams_open: false,
            ..ALIVE
        };
        let quiet_unknown = Known {
            are_streams_open: false,
            ..UNKNOWN
        };
        [
            (ALIVE, ALMOST_TIMEOUT, None),
            (ALIVE, TIMEOUT, Some(Outcome::TimedOut(TIMEOUT))),
            (UNKNOWN, ALMOST_BUDGET, None),
            (UNKNOWN, BUDGET, Some(Outcome::NoAnswer)),
            (create_held_known(), ALMOST_GRACE, None),
            (create_held_known(), GRACE, Some(ended)),
            (create_done_known(), Duration::ZERO, Some(ended)),
            (trouble, Duration::ZERO, Some(TOO_MUCH)),
            (quiet, ALMOST_TIMEOUT, None),
            (quiet, TIMEOUT, Some(Outcome::TimedOut(TIMEOUT))),
            (quiet_unknown, ALMOST_BUDGET, None),
            (quiet_unknown, BUDGET, Some(Outcome::NoAnswer)),
        ]
    }

    #[test]
    fn what_is_known_decides_when_a_run_is_over() {
        for (known, duration, expected) in build_end_rows() {
            let (mut decision, now) = create_run();
            let _ = decision.advance(known, now);
            let step = decision.advance(known, now + duration);

            let outcome = match decision.stage {
                Stage::Ending { outcome, .. } => Some(outcome),
                _ => None,
            };
            assert_eq!(outcome, expected, "{known:?} for {duration:?}");
            let order = expected.map_or(Order::Watch, |_| Order::End);
            assert_eq!(decision.order(), order);
            let is_unknown = known.child == ChildState::Unknown;
            assert_eq!(step == Step::Unknown, is_unknown);
            assert_eq!(step == Step::Running, !is_unknown);
        }
    }

    /// The timeout comes while the grace after the child's end still runs.
    #[test]
    fn a_timeout_counts_while_the_grace_still_runs() {
        let (mut decision, now) = create_run();
        let _ = decision.advance(ALIVE, now);
        let _ = decision.advance(create_held_known(), now + ALMOST_TIMEOUT);
        assert_eq!(decision.order(), Order::Watch);
        let _ = decision.advance(create_held_known(), now + TIMEOUT);
        assert!(matches!(
            decision.stage,
            Stage::Ending {
                outcome: Outcome::TimedOut(TIMEOUT),
                ..
            }
        ));
    }

    /// A stream is open after the child's end at first. The first look after
    /// that may come late, and must come to what an early one would have.
    #[test]
    fn a_late_look_does_not_change_what_a_run_came_to() {
        let ended = create_normal_end().0;
        let closed = Known {
            cleanup: create_held_known().cleanup,
            ..create_done_known()
        };
        // Timeout, grace, second look, what it finds, outcome. In ms.
        for (timeout, grace, poll, known, expected) in [
            (1990, 2000, 2005, create_held_known(), "timed out"),
            (2000, 2000, 2000, create_held_known(), "timed out"),
            (2000, 2000, 2005, create_held_known(), "timed out"),
            (2003, 2000, 2005, create_held_known(), "ended"),
            (60000, 2000, 2005, create_held_known(), "ended"),
            (1990, 2000, 1995, create_held_known(), "timed out"),
            (1990, 2000, 2005, closed, "ended"),
        ] {
            let now = Instant::now();
            let timeout = Duration::from_millis(timeout);
            let settings = ProcessSettings {
                timeout: Some(timeout),
                stream_grace: Duration::from_millis(grace),
                ..ProcessSettings::default()
            };
            let mut decision = Decision::new(&settings, now);
            let _ = decision.advance(create_held_known(), now);

            let _ = decision.advance(known, now + Duration::from_millis(poll));

            let expected = if expected == "ended" {
                ended
            } else {
                Outcome::TimedOut(timeout)
            };
            assert!(
                matches!(decision.stage, Stage::Ending { outcome, .. } if outcome == expected),
                "{timeout:?}, {grace} ms grace, look at {poll} ms: {:?}",
                decision.stage
            );
        }
    }

    #[test]
    fn of_two_reasons_the_more_telling_one_counts() {
        let late = TIMEOUT + GRACE;
        let trouble = Some(TOO_MUCH);
        for (known, expected) in [
            (
                Known {
                    trouble,
                    ..create_done_known()
                },
                TOO_MUCH,
            ),
            (create_done_known(), create_normal_end().0),
            (UNKNOWN, Outcome::TimedOut(TIMEOUT)),
        ] {
            let (mut decision, now) = create_run();
            let _ = decision.advance(known, now + late);
            let step = decision.advance(create_gone_known(), now + late);

            assert_eq!(step, Step::Finished(expected), "{known:?}");
        }
    }

    #[test]
    fn the_grace_begins_at_the_childs_end() {
        let (mut decision, now) = create_run();
        let _ = decision.advance(ALIVE, now + GRACE);
        assert_eq!(decision.next_deadline(), Some(now + TIMEOUT));

        let _ = decision.advance(create_held_known(), now + GRACE);

        assert_eq!(decision.next_deadline(), Some(now + GRACE + GRACE));
        let _ = decision.advance(create_held_known(), now + GRACE + GRACE);
        assert_eq!(decision.order(), Order::End);
    }

    #[test]
    fn a_clear_answer_in_between_starts_the_wait_for_one_again() {
        let (mut decision, now) = create_run();
        let _ = decision.advance(UNKNOWN, now);
        assert_eq!(decision.next_deadline(), Some(now + BUDGET));
        let _ = decision.advance(ALIVE, now + ALMOST_BUDGET);
        assert_eq!(decision.next_deadline(), Some(now + TIMEOUT));

        let _ = decision.advance(UNKNOWN, now + BUDGET);

        assert_eq!(decision.order(), Order::Watch);
        assert_eq!(decision.next_deadline(), Some(now + BUDGET + BUDGET));
    }

    #[test]
    fn a_run_is_finished_once_and_only_on_evidence() {
        for outcome in [
            create_normal_end().0,
            Outcome::Cancelled,
            Outcome::TimedOut(TIMEOUT),
        ] {
            let (mut decision, now) = create_ending_run(outcome);
            assert_eq!(decision.advance(create_done_known(), now), Step::Running);

            assert_eq!(
                decision.advance(create_gone_known(), now),
                Step::Finished(outcome)
            );
            assert_eq!(decision.advance(create_gone_known(), now), Step::Settled);
            assert_eq!(decision.next_deadline(), None);
        }
    }

    #[test]
    fn evidence_counts_even_when_the_budget_is_over() {
        let (mut decision, now) = create_ending_run(create_normal_end().0);

        let step = decision.advance(create_gone_known(), now + BUDGET);

        assert_eq!(step, Step::Finished(create_normal_end().0));
    }

    #[test]
    fn a_stream_held_by_something_that_left_gets_one_more_second() {
        let left_open = Known {
            are_streams_open: true,
            ..create_gone_known()
        };
        let (mut decision, now) = create_ending_run(create_normal_end().0);
        assert_eq!(decision.advance(left_open, now), Step::Running);
        assert_eq!(decision.next_deadline(), Some(now + DRAIN_TIME));
        let step = decision.advance(left_open, now + ALMOST_DRAIN_TIME);
        assert_eq!(step, Step::Running);

        let step = decision.advance(left_open, now + DRAIN_TIME);

        assert_eq!(step, Step::Finished(create_normal_end().0));
    }

    #[test]
    fn a_run_nobody_owns_does_not_wait_for_an_open_stream() {
        let left_open = Known {
            are_streams_open: true,
            ..create_gone_known()
        };
        let (mut decision, now) = create_ending_run(Outcome::Cancelled);
        decision.abandon();

        let step = decision.advance(left_open, now);

        assert_eq!(step, Step::Finished(Outcome::Cancelled));
    }

    #[test]
    fn trouble_and_a_kill_replace_a_normal_end_and_nothing_else() {
        for (before, expected) in [
            (create_normal_end().0, TOO_MUCH),
            (Outcome::Cancelled, Outcome::Cancelled),
            (Outcome::NoAnswer, Outcome::NoAnswer),
        ] {
            let (mut decision, now) = create_ending_run(before);
            let trouble = Some(TOO_MUCH);
            let _ = decision.advance(
                Known {
                    trouble,
                    ..create_done_known()
                },
                now,
            );
            decision.kill(now);

            assert_eq!(
                decision.advance(create_gone_known(), now),
                Step::Finished(expected)
            );
        }
        let (mut decision, now) = create_ending_run(create_normal_end().0);
        decision.kill(now);
        let step = decision.advance(create_gone_known(), now);
        assert_eq!(step, Step::Finished(Outcome::Cancelled));
    }

    #[test]
    fn of_a_timeout_and_a_kill_the_first_counts() {
        let (mut decision, now) = create_run();
        let _ = decision.advance(ALIVE, now + TIMEOUT);
        decision.kill(now + TIMEOUT);
        let step = decision.advance(create_gone_known(), now + TIMEOUT);
        assert_eq!(step, Step::Finished(Outcome::TimedOut(TIMEOUT)));

        let (mut decision, now) = create_run();
        decision.kill(now);
        let step = decision.advance(create_gone_known(), now + TIMEOUT);
        assert_eq!(step, Step::Finished(Outcome::Cancelled));
    }

    #[test]
    fn a_kill_starts_the_budget_once() {
        let (mut decision, now) = create_run();
        decision.kill(now);
        assert_eq!(decision.order(), Order::End);

        decision.kill(now + ALMOST_BUDGET);

        assert_eq!(decision.next_deadline(), Some(now + BUDGET));
        let step = decision.advance(ALIVE, now + BUDGET);
        let expected = Step::Incomplete(ProcessesLeft::Child, Some(Outcome::Cancelled));
        assert_eq!(step, expected);
    }

    #[test]
    fn a_spent_budget_is_an_error_until_there_is_evidence() {
        for (known, left) in [
            (ALIVE, ProcessesLeft::Child),
            (UNKNOWN, ProcessesLeft::Unknown),
            (create_done_known(), ProcessesLeft::Descendants),
        ] {
            let (mut decision, now) = create_ending_run(create_normal_end().0);
            let step = decision.advance(known, now + BUDGET);
            assert_eq!(step, Step::Incomplete(left, Some(create_normal_end().0)));

            let later = now + BUDGET + BUDGET;
            assert_eq!(decision.advance(known, later), Step::CleanupPending);
            assert_eq!(decision.order(), Order::EndSlowly);
            assert_eq!(decision.next_deadline(), None);
            assert_eq!(decision.advance(create_gone_known(), later), Step::Settled);
        }
    }

    #[test]
    fn another_kill_tries_again_with_a_whole_budget() {
        let (mut decision, now) = create_ending_run(Outcome::Cancelled);
        let _ = decision.advance(create_done_known(), now + BUDGET);
        let later = now + TIMEOUT;

        decision.kill(later);

        assert_eq!(decision.order(), Order::End);
        assert_eq!(decision.next_deadline(), Some(later + BUDGET));
        let step = decision.advance(create_done_known(), later + ALMOST_BUDGET);
        assert_eq!(step, Step::CleanupPending);
        let step = decision.advance(create_done_known(), later + BUDGET);
        assert_eq!(step, Step::Incomplete(ProcessesLeft::Descendants, None));
        assert_eq!(
            decision.advance(create_done_known(), later + BUDGET),
            Step::CleanupPending
        );
        assert_eq!(decision.order(), Order::EndSlowly);
    }

    #[test]
    fn a_lost_child_ends_every_stage_at_once() {
        let (watching, now) = create_run();
        let (ending, _) = create_ending_run(create_normal_end().0);
        let (mut incomplete, _) = create_ending_run(create_normal_end().0);
        let _ = incomplete.advance(create_done_known(), now + TIMEOUT);
        for mut decision in [watching, ending, incomplete] {
            assert_eq!(decision.advance(LOST, now), Step::Lost);
            assert_eq!(decision.advance(LOST, now), Step::Settled);
            decision.kill(now);
            assert_eq!(decision.order(), Order::EndSlowly);
            assert_eq!(decision.next_deadline(), None);
        }
    }

    #[test]
    fn a_time_the_clock_cannot_say_never_comes() {
        let now = Instant::now();
        let settings = ProcessSettings {
            timeout: Some(Duration::MAX),
            ..ProcessSettings::default()
        };
        let mut decision = Decision::new(&settings, now);

        assert_eq!(decision.advance(ALIVE, now + TIMEOUT), Step::Running);
        assert_eq!(decision.order(), Order::Watch);
        assert_eq!(decision.next_deadline(), None);
    }
}
