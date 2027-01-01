//! One queue, which runs one job at a time.

use std::{collections::VecDeque, sync::Arc};

use super::request::{JobId, JobMode, JobSettlement};
use crate::worker::{Run, Worker, discard, run_caught};

/// The app's function, called on the thread of each job.
pub type WorkFunction<R, S> = Arc<dyn Fn(R, JobMode) -> S + Send + Sync>;

/// An accepted request.
pub struct Job<K, R> {
    pub id: JobId,
    pub target: Option<K>,
    pub work: R,
    pub is_holding_quit: bool,
}

impl<K, R> Job<K, R> {
    /// Drops the job. Each of the app's values goes by itself: two that panic
    /// in one drop would end the process.
    fn discard(self) {
        discard(self.target);
        discard(self.work);
    }
}

/// The job whose turn it is.
struct RunningJob<K, R, S> {
    job: Job<K, R>,
    mode: JobMode,
    run: Run<S>,
}

/// A queue. While jobs wait, one of them runs.
pub struct Lane<K, R, S> {
    running: Option<RunningJob<K, R, S>>,
    waiting: VecDeque<Job<K, R>>,
}

impl<K, R, S> Lane<K, R, S> {
    /// A lane with no job in it.
    pub const fn new() -> Self {
        Self {
            running: None,
            waiting: VecDeque::new(),
        }
    }

    /// Every job that has not settled.
    pub fn jobs(&self) -> impl Iterator<Item = &Job<K, R>> {
        self.running
            .iter()
            .map(|running| &running.job)
            .chain(&self.waiting)
    }

    /// Whether no job is left. One always runs while others wait.
    pub const fn is_empty(&self) -> bool {
        self.running.is_none()
    }

    /// Lets go of the running job. Returns its thread when the job holds
    /// quitting. Jobs that wait are dropped without having started.
    pub fn let_go(&mut self) -> Option<Worker> {
        // One at a time: a request's destructor is the app's and may panic.
        self.waiting.drain(..).for_each(Job::discard);
        let running = self.running.take()?;
        let is_holding_quit = running.job.is_holding_quit;
        running.job.discard();
        running.run.let_go().filter(|_| is_holding_quit)
    }
}

impl<K, R: Clone + Send + 'static, S: Send + 'static> Lane<K, R, S> {
    /// Queues `job` and starts it when nothing else runs.
    pub fn push(&mut self, job: Job<K, R>, work_function: &WorkFunction<R, S>) {
        self.waiting.push_back(job);
        if self.running.is_none() {
            self.start_waiting(work_function);
        }
    }

    /// The running job, if it settled. The one behind it starts.
    ///
    /// A worker that died is followed by one that finds out what it did. That
    /// one's answer settles the job, whatever it is.
    pub fn collect(&mut self, work_function: &WorkFunction<R, S>) -> Option<JobSettlement<S>> {
        let running = self.running.as_mut()?;
        let result = running.run.take_answer()?;
        if result.is_err() && running.mode == JobMode::Run {
            running.mode = JobMode::Reconcile;
            running.run = start_run(&running.job, JobMode::Reconcile, work_function);
            return None;
        }
        let settled = self.running.take()?;
        let settlement = JobSettlement {
            id: settled.job.id,
            result,
            is_reconciled: settled.mode == JobMode::Reconcile,
        };
        self.start_waiting(work_function);
        // Last, with the lane in order again: dropping the request may panic.
        settled.job.discard();
        Some(settlement)
    }

    fn start_waiting(&mut self, work_function: &WorkFunction<R, S>) {
        self.running = self.waiting.pop_front().map(|job| RunningJob {
            run: start_run(&job, JobMode::Run, work_function),
            mode: JobMode::Run,
            job,
        });
    }
}

/// Starts a thread for `job`. The job keeps its request, in case this worker
/// dies.
fn start_run<K, R, S>(job: &Job<K, R>, mode: JobMode, work_function: &WorkFunction<R, S>) -> Run<S>
where
    R: Clone + Send + 'static,
    S: Send + 'static,
{
    // The copy is the app's code. If it panics, the run has died like any
    // other, and the lane goes on.
    match run_caught(|| job.work.clone()) {
        Ok(work) => {
            let work_function = Arc::clone(work_function);
            Run::start("tasks-job", move |_| work_function(work, mode))
        }
        Err(error) => Run::failed(error),
    }
}

#[cfg(test)]
impl<K, R, S> Lane<K, R, S> {
    /// Waits until the running job has an answer.
    pub fn wait_for_answer(&self, limit: std::time::Duration) {
        if let Some(running) = &self.running {
            assert!(running.run.has_ended_within(limit), "the job did not end");
        }
    }
}
