//! A child that belongs to the app: its output is read as it comes, it is
//! ended when it runs too long, and whatever it started is ended with it.
//!
//! [`Process`] is polled on each pass of the app's loop. [`run_process`] waits
//! for the result, for work that already has a thread. With the `tokio`
//! feature there is `AsyncProcess` as well.
//!
//! ```
//! use std::{process::Command, thread, time::Instant};
//!
//! use avandar_tui_tasks::{Process, ProcessSettings, ProcessStatus, StreamMode};
//!
//! # fn main() -> Result<(), avandar_tui_tasks::ProcessError> {
//! let mut command = Command::new("rustc");
//! command.arg("--version");
//! let mut settings = ProcessSettings::default();
//! settings.stderr = StreamMode::Lines;
//! # // This example is also a test, which has to pass on a machine that is busy.
//! # settings.cleanup_budget = std::time::Duration::from_secs(600);
//!
//! let mut process = Process::spawn(command, settings, Instant::now())?;
//! // In an app this is one pass of its loop.
//! let output = loop {
//!     let report = process.poll(Instant::now());
//!     for line in report.lines {
//!         println!("{}", line.text); // the child's own text: clean it before drawing
//!     }
//!     match report.status {
//!         ProcessStatus::Finished(output) => break output,
//!         ProcessStatus::Failed(error) => return Err(error),
//!         _ => thread::yield_now(), // draw, and wait for input
//!     }
//! };
//! assert!(output.status.success());
//! # Ok(())
//! # }
//! ```
//!
//! # What ends with the child
//!
//! Everything attached to it: its process group on Unix, and its job object on
//! Windows. What the child starts is attached, unless it makes a group or a
//! session of its own, which only Unix allows. That is then not counted and
//! never signaled.
//!
//! The crate sets that group, or on Windows the creation flags, and replaces
//! any the app set on the command.
//!
//! On Windows a descendant inherits the handles of the child's output streams,
//! also when it was started with null standard streams. Those streams stay open
//! until the job ends, so such a run lasts until the `stream_grace` is over.
//!
//! A run is over when the child has ended and its streams are closed or were
//! open for the `stream_grace`. It is also over on a timeout, a
//! [`Process::kill`], a drop, a failed read, output past the limit under
//! [`OutputOverflow::Fail`], or when the system gives no clear answer about
//! the child for a whole `cleanup_budget`. Then everything attached is ended,
//! also after a normal end.
//!
//! # What counts as gone
//!
//! Only evidence does: the system's own list of processes on Unix, and the
//! job's count on Windows. A result other than [`ProcessError::Lost`] and
//! [`ProcessError::CleanupIncomplete`] means that nothing attached is left.
//! The second says that the budget ran out without evidence. It carries what
//! the run came to, a live [`Process`] keeps what is left, and
//! [`Process::kill`] tries again.
//!
//! Some systems never show that list: Linux with `/proc` mounted so that it
//! hides other users' processes (`hidepid=2`), and macOS inside a sandbox that
//! may not start `/bin/ps`. There every run takes the whole budget and ends as
//! [`ProcessError::CleanupIncomplete`], with its output inside. What is left is
//! [`ProcessesLeft::Unknown`], unless the last look still showed a survivor.
//!
//! # Once the app has let go
//!
//! A drop lets go of a run, and so does [`run_process`] when it returns. The
//! thread that owns the child goes on until nothing is left or the child is
//! lost. On Unix it also ends without proof when the `cleanup_budget` is spent,
//! the group was signaled while the child was ours, the child has ended, and
//! only a list that the system keeps from the app is missing. It then collects
//! the child, and nothing else changes: the result stays as it was, and what
//! the child started may still run. It is never signaled again.
//!
//! The thread still stays when something spoke against an empty group: a
//! survivor seen once, a list that was wrong, or on macOS a signal that reached
//! a living process. A list that is refused or was not read never takes that
//! back. So on a system that never shows its list, such a run keeps a thread
//! and its ended child until the app exits:
//!
//! - On Linux, when a list shows a descendant in the child's group that is
//!   alive or still dying, even once. Also when the child itself is hidden from
//!   the app, as a setuid or setgid program is under `hidepid=2`.
//! - On macOS, when the group still had a living process as it was signaled.
//!   That includes every run whose child was still alive when a timeout, a
//!   [`Process::kill`] or a drop ended it.
//!
//! A run whose list fails on every try for a reason that is no known
//! restriction, such as a `ps` that starts and always exits with an error,
//! keeps its thread and child too, even when nothing spoke against an empty
//! group.
//!
//! An app must not collect children it did not start and must not ignore
//! `SIGCHLD`. Either loses the child.
//!
//! When the app itself is killed, Windows ends the job with everything in it.
//! On Unix children go on until they write to a closed stream.
//!
//! # Children that may ask something
//!
//! No shell is involved, and the child has no terminal to ask on. On Unix it is
//! stopped by the system when it tries. Give such a program its "never prompt"
//! option, or a timeout.
//!
//! # Children that outlive the app
//!
//! They are not for this module. Start them with [`std::process::Command`]
//! alone, from the app itself: what an owned child starts is attached to it.
//!
//! ```no_run
//! use std::{fs::File, process::{Command, Stdio}, thread};
//!
//! # fn main() -> std::io::Result<()> {
//! let log = File::create("update.log")?;
//! let mut command = Command::new("updater");
//! command.stdin(Stdio::null()).stdout(log.try_clone()?).stderr(log);
//! #[cfg(unix)]
//! std::os::unix::process::CommandExt::process_group(&mut command, 0);
//! // DETACHED_PROCESS and CREATE_NEW_PROCESS_GROUP.
//! #[cfg(windows)]
//! std::os::windows::process::CommandExt::creation_flags(&mut command, 0x8 | 0x200);
//! let mut child = command.spawn()?;
//!
//! // Collects the status for as long as the app runs. Without this an ended
//! // child stays in the process table until the app exits.
//! thread::spawn(move || child.wait());
//! # Ok(())
//! # }
//! ```
//!
//! Let the child write its progress to a file, with its process id and the time
//! it started. The next run of the app reads that file, and trusts a "running"
//! in it only while that process exists.

pub(crate) mod board;
mod capture;
mod decision;
mod error;
mod evidence;
#[cfg(test)]
pub(crate) mod fake;
mod group;
mod keeper;
mod output;
pub(crate) mod run;
mod settings;
pub(crate) mod streams;

#[cfg(test)]
#[path = "../../tests/common/mod.rs"]
pub(crate) mod common;

use std::{
    fmt, io,
    process::{Command, Stdio},
    sync::Arc,
    time::{Duration, Instant},
};

pub use error::{ProcessError, ProcessesLeft};
pub use output::{ProcessLine, ProcessOutput, ProcessReport, ProcessStatus, ProcessStream};
pub use run::run_process;
pub use settings::{OutputOverflow, ProcessInput, ProcessSettings, StreamMode};

use board::Board;
use decision::{Decision, Order, Outcome, Step};
use group::Started;
use streams::{IdleThread, Reader};

/// A child process and everything attached to it, owned by this value.
///
/// Dropping it asks for the end of all of it, waits at most the
/// `cleanup_budget`, and claims nothing. A reaper goes on with what is left. On
/// Unix it may end without proof that nothing is, where the system does not
/// show its processes.
///
/// The [module](self) says what that covers, and when the reaper stays.
pub struct Process {
    board: Arc<Board>,
    decision: Decision,
    output_limit: usize,
    cleanup_budget: Duration,
}

impl Process {
    /// Starts `command` in a group of its own.
    ///
    /// The program, arguments, directory and environment are the command's.
    /// Its three streams are set here. So is its process group (Unix) or its
    /// creation flags (Windows), replacing any the app set on the command.
    /// `now` starts the timeout.
    ///
    /// Starts one thread that owns the child, one for each output that is not
    /// discarded, and one while there is input to write.
    ///
    /// A run waits one more second for an output stream that something that
    /// left the group holds, except under a dropped `AsyncProcess`. After that
    /// its thread goes on reading and drops what comes, because a closed pipe
    /// can end that process at its next write. The thread and the handle stay
    /// until it closes the stream, also after a drop. So do those of input
    /// nobody reads, with its bytes, and input alone gets no extra wait or
    /// flag. Where a stream is not needed, use [`StreamMode::Discard`] for the
    /// output and [`ProcessInput::Empty`] for the input.
    ///
    /// # Errors
    ///
    /// [`ProcessError::Start`]. Every thread is started before the child, so
    /// no child is left running then.
    pub fn spawn(
        mut command: Command,
        settings: ProcessSettings,
        now: Instant,
    ) -> Result<Self, ProcessError> {
        let has_input = matches!(settings.stdin, ProcessInput::Bytes(_));
        command
            .stdin(if has_input {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(to_stdio(settings.stdout))
            .stderr(to_stdio(settings.stderr));
        Self::start(settings, now, || group::start(command))
            .map_err(|source| ProcessError::Start { source })
    }

    /// Starts the threads, then the child, and hands it to them.
    fn start(
        settings: ProcessSettings,
        now: Instant,
        start_child: impl FnOnce() -> io::Result<Started>,
    ) -> io::Result<Self> {
        let keeper = IdleThread::start("tasks-keeper")?;
        let stdout = Reader::start(ProcessStream::Stdout, &settings)?;
        let stderr = Reader::start(ProcessStream::Stderr, &settings)?;
        let writer = match settings.stdin {
            ProcessInput::Empty => None,
            ProcessInput::Bytes(_) => Some(IdleThread::start("tasks-stdin")?),
        };
        let child = start_child()?;

        let board = Arc::new(Board::new(&settings, child.id));
        let keeper_board = Arc::clone(&board);
        keeper.give(move || keeper::keep(child.group, &keeper_board));
        for (reader, source) in [(stdout, child.stdout), (stderr, child.stderr)] {
            if let (Some(reader), Some(source)) = (reader, source) {
                reader.read(source, Arc::clone(&board));
            }
        }
        let decision = Decision::new(&settings, now);
        if let (Some(writer), Some(input), ProcessInput::Bytes(bytes)) =
            (writer, child.stdin, settings.stdin)
        {
            writer.give(move || streams::write_input(input, &bytes));
        }
        Ok(Self {
            board,
            decision,
            output_limit: settings.output_limit,
            cleanup_budget: settings.cleanup_budget,
        })
    }

    /// The child's process id, until it has ended and been collected, or was
    /// lost. For showing and logging: only this value may signal it.
    #[must_use]
    pub fn child_pid(&self) -> Option<u32> {
        self.board.child_id()
    }

    /// New lines, and how the run stands. Never waits. The timeout, the grace
    /// and the budget are acted on here, so an app that stops polling has
    /// none of them.
    pub fn poll(&mut self, now: Instant) -> ProcessReport {
        // The status is read first. When it says that every stream has ended,
        // their last lines are among the ones taken after it.
        let status = self.advance(now);
        let (lines, num_dropped_lines) = self.board.take_lines();
        ProcessReport {
            lines,
            num_dropped_lines,
            status,
        }
    }

    /// When the timeout, the stream grace or the cleanup budget ends. Also
    /// when a system that gives no clear answer, or a stream that something
    /// outside the group holds, is given up.
    #[must_use]
    pub fn next_deadline(&self) -> Option<Instant> {
        self.decision.next_deadline()
    }

    /// Asks for the end of the child and of everything attached to it. `now`
    /// starts the cleanup budget. A run that has no result yet comes back as
    /// [`ProcessError::Cancelled`], even when its child has already ended by
    /// itself. A run that is already being ended for another error, such as a
    /// timeout, the output limit or a failed read, keeps that result.
    ///
    /// After [`ProcessError::CleanupIncomplete`] this tries again, with the
    /// whole budget. Otherwise it does nothing once a result was returned.
    pub fn kill(&mut self, now: Instant) {
        self.decision.kill(now);
        self.board.give_order(self.decision.order());
    }

    /// What the threads of this run know.
    #[cfg(feature = "tokio")]
    pub(crate) const fn board(&self) -> &Arc<Board> {
        &self.board
    }

    /// Decides what comes next and tells the keeper.
    fn advance(&mut self, now: Instant) -> ProcessStatus {
        let step = self.decision.advance(self.board.known(), now);
        if matches!(step, Step::Incomplete(..)) {
            self.board.record_spent_budget();
        } else {
            self.board.give_order(self.decision.order());
        }
        if matches!(step, Step::Finished(_) | Step::Lost | Step::Settled) {
            self.board.close();
        }
        match step {
            Step::Running => ProcessStatus::Running,
            Step::Unknown => ProcessStatus::Unknown,
            Step::Finished(outcome) => match self.build_result_from_outcome(outcome) {
                Ok(output) => ProcessStatus::Finished(output),
                Err(error) => ProcessStatus::Failed(error),
            },
            Step::Lost => ProcessStatus::Failed(ProcessError::Lost),
            Step::Incomplete(left, outcome) => {
                let run = outcome.map(|outcome| Box::new(self.build_result_from_outcome(outcome)));
                ProcessStatus::Failed(ProcessError::CleanupIncomplete { left, run })
            }
            Step::CleanupPending => ProcessStatus::CleanupPending,
            Step::Settled => ProcessStatus::Settled,
        }
    }

    fn build_result_from_outcome(&self, outcome: Outcome) -> Result<ProcessOutput, ProcessError> {
        Err(match outcome {
            Outcome::Ended(status) => return Ok(self.board.take_output(status)),
            Outcome::Cancelled => ProcessError::Cancelled,
            Outcome::ReadFailed(stream) => ProcessError::Read {
                stream,
                source: self.board.take_read_error(stream),
            },
            Outcome::LimitExceeded(stream) => ProcessError::OutputLimitExceeded {
                stream,
                limit: self.output_limit,
            },
            Outcome::TimedOut(timeout) => ProcessError::TimedOut { timeout },
            Outcome::NoAnswer => ProcessError::Wait {
                source: self.board.take_no_answer(),
            },
        })
    }
}

impl Drop for Process {
    /// Lets go, and waits at most the cleanup budget for the end, unless an
    /// earlier wait already took one. The keeper goes on with what is left.
    fn drop(&mut self) {
        self.board.close();
        // Nobody takes the output any more, so nothing more is kept of it.
        drop(self.board.take_output(std::process::ExitStatus::default()));
        self.board.abandon();
        if self.decision.order() != Order::EndSlowly {
            self.board.wait_for_cleanup(self.cleanup_budget);
            self.board.record_spent_budget();
        }
    }
}

impl fmt::Debug for Process {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Process")
            .field("child_pid", &self.child_pid())
            .field("state", &self.board.known().child)
            .finish_non_exhaustive()
    }
}

fn to_stdio(mode: StreamMode) -> Stdio {
    if mode == StreamMode::Discard {
        Stdio::null()
    } else {
        Stdio::piped()
    }
}
#[cfg(test)]
pub(crate) mod tests;
