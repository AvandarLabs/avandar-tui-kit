//! A run from its start to its result, on a thread that may wait for it.

use std::{
    process::Command,
    time::{Duration, Instant},
};

use super::{Process, ProcessError, ProcessOutput, ProcessSettings, ProcessStatus};
use crate::cancel::CancelToken;

/// How long a cancel may go unnoticed.
const TICK: Duration = Duration::from_millis(25);

/// Runs `command` to its end on the calling thread, which it blocks. For use
/// inside a [`Task`](crate::Task), a job or a watcher.
///
/// Reads the clock itself. A cancelled `cancel` starts the cleanup within
/// 25 ms. Streams set to `Lines` are read and dropped: use [`Process`] to
/// follow them.
///
/// ```
/// use avandar_tui_tasks::{ProcessSettings, Task, TaskStart, run_process};
///
/// let mut settings = ProcessSettings::default();
/// settings.timeout = Some(std::time::Duration::from_secs(10));
///
/// let mut version = Task::new();
/// let start = version.start(|token| {
///     let mut command = std::process::Command::new("rustc");
///     command.arg("--version");
///     run_process(command, settings, token)
/// });
/// assert_eq!(start, TaskStart::Started);
/// ```
///
/// # Errors
///
/// Every [`ProcessError`] except `NoRuntime`. After `CleanupIncomplete` a
/// reaper follows the rules for a run that the app let go of. On Unix it may
/// collect the ended child without proof that what it started is gone.
pub fn run_process(
    command: Command,
    settings: ProcessSettings,
    cancel: &CancelToken,
) -> Result<ProcessOutput, ProcessError> {
    if cancel.is_cancelled() {
        return Err(ProcessError::Cancelled);
    }
    run_to_end(Process::spawn(command, settings, Instant::now())?, cancel)
}

/// Follows `process` to its result, and lets go of it.
pub fn run_to_end(
    mut process: Process,
    cancel: &CancelToken,
) -> Result<ProcessOutput, ProcessError> {
    // Nobody takes lines from this run, so none are kept.
    process.board.close();
    drive(&mut process, cancel, false, || {})
}

/// Follows `process` to its result. Calls `on_news` after every look at it.
pub fn drive(
    process: &mut Process,
    cancel: &CancelToken,
    is_cancel_a_drop: bool,
    on_news: impl Fn(),
) -> Result<ProcessOutput, ProcessError> {
    loop {
        // Counted before the look, so nothing that comes after it is missed.
        let num_news = process.board.num_news();
        if cancel.is_cancelled() {
            // Nobody takes the rest, so an open stream is not waited for.
            if is_cancel_a_drop {
                process.decision.abandon();
            }
            process.kill(Instant::now());
        }
        let status = process.advance(Instant::now());
        on_news();
        match status {
            ProcessStatus::Finished(output) => return Ok(output),
            ProcessStatus::Failed(error) => return Err(error),
            _ => process.board.wait_for_news(num_news, TICK),
        }
    }
}
