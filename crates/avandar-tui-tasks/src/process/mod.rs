//! A child that belongs to the app: its output is read as it comes, it is
//! ended when it runs too long, and whatever it started is ended with it.

pub(crate) mod board;
mod capture;
mod decision;
mod error;
#[cfg(test)]
mod fake;
mod group;
mod keeper;
mod output;
pub(crate) mod run;
mod settings;
mod streams;

#[cfg(test)]
#[path = "../../tests/common/mod.rs"]
mod common;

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
/// `cleanup_budget`, and claims nothing. What is left is followed by a reaper,
/// under the same rules, until nothing is left or the app exits.
///
/// The [module](self) says what that covers.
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
        self.board.give_order(self.decision.order());
        if matches!(step, Step::Finished(_) | Step::Lost) {
            self.board.close();
        }
        match step {
            Step::Running => ProcessStatus::Running,
            Step::Unknown => ProcessStatus::Unknown,
            Step::Finished(outcome) => match self.build_result(outcome) {
                Ok(output) => ProcessStatus::Finished(output),
                Err(error) => ProcessStatus::Failed(error),
            },
            Step::Lost => ProcessStatus::Failed(ProcessError::Lost),
            Step::Incomplete(left, outcome) => {
                let run = outcome.map(|outcome| Box::new(self.build_result(outcome)));
                ProcessStatus::Failed(ProcessError::CleanupIncomplete { left, run })
            }
            Step::CleanupPending => ProcessStatus::CleanupPending,
            Step::Settled => ProcessStatus::Settled,
        }
    }

    fn build_result(&self, outcome: Outcome) -> Result<ProcessOutput, ProcessError> {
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
    /// Asks for the end and waits at most the cleanup budget, unless an
    /// earlier wait already took one. The keeper goes on with what is left.
    fn drop(&mut self) {
        self.board.close();
        if self.decision.order() != Order::EndSlowly {
            self.board.give_order(Order::End);
            self.board.wait_for_cleanup(self.cleanup_budget);
        }
        self.board.give_order(Order::EndSlowly);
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
mod tests;
