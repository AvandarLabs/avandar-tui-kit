//! What goes into a lane and what comes out of it.

use std::time::Duration;

use crate::{error::TaskError, worker::discard};

/// Names a job. Later jobs have greater ids, across all lanes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct JobId(pub(super) u64);

/// Why a worker is called.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobMode {
    /// Do the work.
    Run,
    /// An earlier worker for this same request died, and nobody knows how far
    /// it got. Find out what happened and report that. **Never do the work
    /// again.**
    Reconcile,
}

/// A request for a lane.
#[derive(Debug, Clone)]
pub struct JobRequest<L, K, R> {
    pub(super) lane: L,
    pub(super) target: Option<K>,
    pub(super) work: R,
    pub(super) is_holding_quit: bool,
}

impl<L, K, R> JobRequest<L, K, R> {
    /// `work` for `lane`.
    pub const fn new(lane: L, work: R) -> Self {
        Self {
            lane,
            target: None,
            work,
            is_holding_quit: false,
        }
    }

    /// Refuses the job while another one with an equal target is unsettled.
    #[must_use]
    pub fn with_target(self, target: K) -> Self {
        Self {
            target: Some(target),
            ..self
        }
    }

    /// Counts the job in [`JobLanes::num_holding_quit`]. For work that
    /// changes something.
    ///
    /// [`JobLanes::num_holding_quit`]: crate::JobLanes::num_holding_quit
    #[must_use]
    pub const fn holding_quit(mut self) -> Self {
        self.is_holding_quit = true;
        self
    }
}

impl<L, K, R> JobRequest<L, K, R> {
    /// Drops a request that was refused, one of the app's values at a time.
    pub(super) fn discard(self) {
        discard(self.lane);
        discard(self.target);
        discard(self.work);
    }
}

/// What happened to a request.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobStart {
    /// The job runs now or waits its turn.
    Accepted(JobId),
    /// Refused: this job already works on the same target.
    DuplicateTarget(JobId),
}

/// How one job ended.
#[derive(Debug)]
pub struct JobSettlement<S> {
    /// The job.
    pub id: JobId,
    /// What the worker returned, or why there is nothing. With an error, what
    /// happened to the work is **unknown**, not undone.
    pub result: Result<S, TaskError>,
    /// Whether the answer comes from a [`JobMode::Reconcile`] run.
    pub is_reconciled: bool,
}

/// How lanes behave. Change the fields of a default value.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobSettings {
    /// How long a drop waits for running jobs that hold quitting. Default
    /// 2 s.
    pub drop_wait: Duration,
}

impl Default for JobSettings {
    fn default() -> Self {
        Self {
            drop_wait: Duration::from_secs(2),
        }
    }
}
