//! Work that changes something, queued so that it outlives the dialog that
//! started it, and shown as done before it is.

mod lane;
mod pending;
mod request;

use std::{collections::BTreeMap, fmt, mem, sync::Arc};

use lane::{Job, Lane, WorkFunction};
pub use pending::PendingChanges;
pub use request::{JobId, JobMode, JobRequest, JobSettings, JobSettlement, JobStart};

use crate::worker::{discard, run_caught, wait_for_all};

/// Queues that each run one job at a time, side by side.
///
/// A lane is any value of the app's own type and exists once a job names it.
/// Jobs in one lane start and settle in the order they were queued. Between
/// lanes there is no order in time.
///
/// Dropping the lanes never starts what is queued. It waits up to
/// [`JobSettings::drop_wait`] for running jobs that hold quitting. Ask
/// [`Self::num_holding_quit`] first and let the person decide.
///
/// That wait covers only the workers of those jobs. Requests, targets, lane
/// names, the worker function and results nobody collected can be dropped on
/// the thread that drops the lanes, and their destructors run there. They must
/// not block.
///
/// ```
/// use avandar_tui_tasks::{JobLanes, JobMode, JobRequest, JobSettings, JobStart};
///
/// let mut lanes = JobLanes::new(JobSettings::default(), |file: String, mode| match mode {
///     JobMode::Run => format!("saved {file}"),
///     JobMode::Reconcile => format!("looked at {file}"),
/// });
/// let request = JobRequest::new("changes", "a.txt".to_owned())
///     .with_target("a.txt")
///     .holding_quit();
/// let JobStart::Accepted(id) = lanes.start(request) else {
///     panic!("nothing else works on this file");
/// };
///
/// // In an app this is one pass of its loop, which never waits here.
/// let settlement = loop {
///     match lanes.collect() {
///         Some(settlement) => break settlement,
///         None => std::thread::yield_now(),
///     }
/// };
/// assert_eq!(settlement.id, id);
/// assert_eq!(settlement.result.unwrap(), "saved a.txt");
/// ```
pub struct JobLanes<L, K, R, S> {
    settings: JobSettings,
    work_function: WorkFunction<R, S>,
    lanes: BTreeMap<L, Lane<K, R, S>>,
    num_accepted: u64,
}

impl<L, K, R, S> JobLanes<L, K, R, S>
where
    L: Ord + Clone,
    K: PartialEq,
    R: Clone + Send + 'static,
    S: Send + 'static,
{
    /// `worker` runs on a thread per job and may be called from two lanes at
    /// once.
    #[must_use]
    pub fn new(
        settings: JobSettings,
        worker: impl Fn(R, JobMode) -> S + Send + Sync + 'static,
    ) -> Self {
        Self {
            settings,
            work_function: Arc::new(worker),
            lanes: BTreeMap::new(),
            num_accepted: 0,
        }
    }

    /// Queues a job, and starts it when its lane is free.
    pub fn start(&mut self, request: JobRequest<L, K, R>) -> JobStart {
        if let Some(id) = self.id_working_on(request.target.as_ref()) {
            request.discard();
            return JobStart::DuplicateTarget(id);
        }
        self.num_accepted += 1;
        let id = JobId(self.num_accepted);
        let job = Job {
            id,
            target: request.target,
            work: request.work,
            is_holding_quit: request.is_holding_quit,
        };
        self.queue(request.lane, job);
        JobStart::Accepted(id)
    }

    /// One settled job, if there is one, and starts what was waiting behind
    /// it. Never waits. Call it until it returns `None`.
    ///
    /// Lanes are looked at in the order of `L`, so the app puts its changes
    /// before its previews.
    pub fn collect(&mut self) -> Option<JobSettlement<S>> {
        let (name, settlement) = self.lanes.iter_mut().find_map(|(name, lane)| {
            let settlement = lane.collect(&self.work_function)?;
            // A name that cannot be copied leaves its empty lane behind,
            // which the next job for it uses.
            let emptied = lane.is_empty().then(|| run_caught(|| name.clone()));
            Some((emptied.and_then(Result::ok), settlement))
        })?;
        if let Some(name) = name {
            self.remove_lane(name);
        }
        Some(settlement)
    }

    /// Jobs running or waiting.
    #[must_use]
    pub fn num_unsettled(&self) -> usize {
        self.jobs().count()
    }

    /// Jobs running or waiting that should finish before the app quits.
    #[must_use]
    pub fn num_holding_quit(&self) -> usize {
        self.count_holding_quit()
    }

    /// Puts `job` in the lane called `name`.
    fn queue(&mut self, name: L, job: Job<K, R>) {
        if let Some(lane) = self.lanes.get_mut(&name) {
            lane.push(job, &self.work_function);
            // The map has its own name. This one goes after the job is safe.
            discard(name);
        } else {
            self.lanes
                .entry(name)
                .or_insert_with(Lane::new)
                .push(job, &self.work_function);
        }
    }

    /// Takes an empty lane out. The settlement is already on its way to the
    /// app, so a panic in the app's `Ord` or `Drop` stops here. A comparison
    /// that panics leaves the map as it was.
    fn remove_lane(&mut self, name: L) {
        if let Ok(removed) = run_caught(|| self.lanes.remove_entry(&name)) {
            discard(removed);
        }
        discard(name);
    }

    fn id_working_on(&self, target: Option<&K>) -> Option<JobId> {
        let target = target?;
        self.jobs()
            .find(|job| job.target.as_ref() == Some(target))
            .map(|job| job.id)
    }
}

impl<L, K, R, S> JobLanes<L, K, R, S> {
    /// Every job that has not settled.
    fn jobs(&self) -> impl Iterator<Item = &Job<K, R>> {
        self.lanes.values().flat_map(Lane::jobs)
    }

    fn count_holding_quit(&self) -> usize {
        self.jobs().filter(|job| job.is_holding_quit).count()
    }
}

impl<L, K, R, S> Drop for JobLanes<L, K, R, S> {
    fn drop(&mut self) {
        let mut workers = Vec::new();
        for (name, mut lane) in mem::take(&mut self.lanes) {
            workers.extend(lane.let_go());
            discard(name);
        }
        wait_for_all(&workers, self.settings.drop_wait);
    }
}

impl<L, K, R, S> fmt::Debug for JobLanes<L, K, R, S> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("JobLanes")
            .field("num_unsettled", &self.jobs().count())
            .field("num_holding_quit", &self.count_holding_quit())
            .finish()
    }
}

#[cfg(test)]
mod panic_tests;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
