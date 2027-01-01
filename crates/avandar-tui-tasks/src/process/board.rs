//! What is known about a run, in one place.
//!
//! The keeper and the readers write here and the app reads, so nobody waits
//! for anybody longer than it takes to move a value. The order for the keeper
//! goes the other way.

use std::{
    collections::VecDeque,
    io, mem,
    process::ExitStatus,
    sync::{Condvar, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use super::{
    capture::Capture,
    decision::{ChildState, Cleanup, Known, Order, Outcome},
    error::ProcessesLeft,
    group::Look,
    output::{ProcessLine, ProcessOutput, ProcessStream},
    settings::{OutputOverflow, ProcessSettings, StreamMode},
};

/// Shared by the threads of a run and its owner.
pub struct Board {
    state: Mutex<State>,
    has_news: Condvar,
    has_new_order: Condvar,
    is_overflow_a_failure: bool,
    num_lines_kept: usize,
}

struct State {
    order: Order,
    child: ChildState,
    /// Until the child is collected or lost.
    child_id: Option<u32>,
    /// What the system said when it last gave no clear answer.
    no_answer: Option<io::Error>,
    cleanup: Cleanup,
    stdout: Stream,
    stderr: Stream,
    lines: VecDeque<ProcessLine>,
    num_dropped_lines: usize,
    /// Whether lines that come now are for nobody.
    is_closed: bool,
    /// Counts what the threads have said.
    num_news: u64,
}

struct Stream {
    is_open: bool,
    capture: Capture,
    error: Option<io::Error>,
}

impl State {
    const fn stream(&mut self, stream: ProcessStream) -> &mut Stream {
        match stream {
            ProcessStream::Stdout => &mut self.stdout,
            ProcessStream::Stderr => &mut self.stderr,
        }
    }

    const fn are_streams_open(&self) -> bool {
        self.stdout.is_open || self.stderr.is_open
    }
}

/// What a reader that waits for lines finds.
#[cfg(feature = "tokio")]
pub enum NextLine {
    Line(ProcessLine),
    NotYet,
    /// Every stream has ended, or nobody reads them any more.
    Over,
}

/// The app's side.
impl Board {
    /// The board of a run that just started.
    pub fn new(settings: &ProcessSettings, child_id: u32) -> Self {
        let create_stream = |mode| Stream {
            is_open: mode != StreamMode::Discard,
            capture: Capture::new(settings.output_limit),
            error: None,
        };
        Self {
            state: Mutex::new(State {
                order: Order::Watch,
                child: ChildState::Alive,
                child_id: Some(child_id),
                no_answer: None,
                cleanup: Cleanup::Left(ProcessesLeft::Unknown),
                stdout: create_stream(settings.stdout),
                stderr: create_stream(settings.stderr),
                lines: VecDeque::new(),
                num_dropped_lines: 0,
                is_closed: false,
                num_news: 0,
            }),
            has_news: Condvar::new(),
            has_new_order: Condvar::new(),
            is_overflow_a_failure: settings.overflow == OutputOverflow::Fail,
            num_lines_kept: settings.num_lines_kept,
        }
    }

    /// What the next decision is made from.
    pub fn known(&self) -> Known {
        let state = self.lock();
        let trouble = [
            (ProcessStream::Stdout, &state.stdout),
            (ProcessStream::Stderr, &state.stderr),
        ]
        .into_iter()
        .find_map(|(name, stream)| {
            let is_too_much = self.is_overflow_a_failure && stream.capture.is_truncated();
            (stream.error.is_some().then_some(Outcome::ReadFailed(name)))
                .or_else(|| is_too_much.then_some(Outcome::LimitExceeded(name)))
        });
        Known {
            child: state.child,
            are_streams_open: state.are_streams_open(),
            trouble,
            cleanup: state.cleanup,
        }
    }

    /// The child's id, until it is collected or lost.
    pub fn child_id(&self) -> Option<u32> {
        self.lock().child_id
    }

    /// Tells the keeper what to do, and wakes it when that is new.
    pub fn give_order(&self, order: Order) {
        let mut state = self.lock();
        if state.order != order {
            state.order = order;
            drop(state);
            self.has_new_order.notify_all();
        }
    }

    /// The lines that wait, and how many were dropped.
    pub fn take_lines(&self) -> (Vec<ProcessLine>, usize) {
        let mut state = self.lock();
        let lines = mem::take(&mut state.lines);
        let num_dropped_lines = mem::take(&mut state.num_dropped_lines);
        drop(state);
        (lines.into(), num_dropped_lines)
    }

    /// The oldest line that waits.
    #[cfg(feature = "tokio")]
    pub fn next_line(&self) -> NextLine {
        let mut state = self.lock();
        match state.lines.pop_front() {
            Some(line) => NextLine::Line(line),
            None if state.is_closed || !state.are_streams_open() => NextLine::Over,
            None => NextLine::NotYet,
        }
    }

    /// Drops the lines that come from now on.
    pub fn close(&self) {
        self.change(|state| state.is_closed = true);
    }

    /// What was captured, for a child that ended with `status`.
    pub fn take_output(&self, status: ExitStatus) -> ProcessOutput {
        let mut state = self.lock();
        let stdout = mem::take(&mut state.stdout.capture);
        let stderr = mem::take(&mut state.stderr.capture);
        ProcessOutput {
            status,
            is_stdout_truncated: stdout.is_truncated() || state.stdout.is_open,
            is_stderr_truncated: stderr.is_truncated() || state.stderr.is_open,
            has_stream_left_open: state.are_streams_open(),
            stdout: stdout.into_bytes(),
            stderr: stderr.into_bytes(),
        }
    }

    /// Why reading this stream failed.
    pub fn take_read_error(&self, stream: ProcessStream) -> io::Error {
        let error = self.lock().stream(stream).error.take();
        error.unwrap_or_else(|| io::ErrorKind::Other.into())
    }

    /// What the system said when it last gave no clear answer.
    pub fn take_no_answer(&self) -> io::Error {
        let error = self.lock().no_answer.take();
        error.unwrap_or_else(|| io::ErrorKind::Other.into())
    }

    /// How often the threads have said something new.
    pub fn num_news(&self) -> u64 {
        self.lock().num_news
    }

    /// Waits until there is more than `num_known` news, for at most `limit`.
    pub fn wait_for_news(&self, num_known: u64, limit: Duration) {
        drop(
            self.has_news
                .wait_timeout_while(self.lock(), limit, |state| state.num_news == num_known),
        );
    }

    /// Waits until nothing is left or the child is lost, for at most `limit`.
    pub fn wait_for_cleanup(&self, limit: Duration) {
        drop(
            self.has_news
                .wait_timeout_while(self.lock(), limit, |state| {
                    state.cleanup != Cleanup::Gone && state.child != ChildState::Lost
                }),
        );
    }
}

/// The keeper's side.
impl Board {
    /// What the keeper has to do now.
    pub fn order(&self) -> Order {
        self.lock().order
    }

    /// Waits until the order is another one, for at most `limit`.
    pub fn wait_for_new_order(&self, order: Order, limit: Duration) {
        drop(
            self.has_new_order
                .wait_timeout_while(self.lock(), limit, |state| state.order == order),
        );
    }

    /// Records what a look at the child said.
    pub fn record_look(&self, look: Look) -> ChildState {
        let (child, error) = match look {
            Look::Alive => (ChildState::Alive, None),
            Look::Ended(status) => (ChildState::Ended(status), None),
            Look::Unknown(error) => (ChildState::Unknown, Some(error)),
            Look::Lost => (ChildState::Lost, None),
        };
        if error.is_some() {
            self.lock().no_answer = error;
        }
        // The same answer again is no news.
        if self.lock().child != child {
            self.change(|state| {
                state.child = child;
                // A child seen to end is no longer what is left.
                if matches!(child, ChildState::Ended(_))
                    && state.cleanup == Cleanup::Left(ProcessesLeft::Child)
                {
                    state.cleanup = Cleanup::Left(ProcessesLeft::Unknown);
                }
                if child == ChildState::Lost {
                    state.child_id = None;
                }
            });
        }
        child
    }

    /// Records what is still left of the run.
    pub fn record_left(&self, left: ProcessesLeft) {
        self.change(|state| state.cleanup = Cleanup::Left(left));
    }

    /// Nothing is left, and the child is collected.
    pub fn record_gone(&self) {
        self.change(|state| {
            state.cleanup = Cleanup::Gone;
            state.child_id = None;
        });
    }
}

/// The readers' side.
impl Board {
    /// Captures what a reader read.
    pub fn keep_bytes(&self, stream: ProcessStream, chunk: &[u8]) {
        self.change(|state| state.stream(stream).capture.push(chunk));
    }

    /// Queues lines for the app and drops the oldest past the limit.
    pub fn keep_lines(&self, stream: ProcessStream, lines: Vec<String>) {
        self.change(|state| {
            if state.is_closed {
                return;
            }
            let lines = lines.into_iter().map(|text| ProcessLine { stream, text });
            state.lines.extend(lines);
            let num_too_many = state.lines.len().saturating_sub(self.num_lines_kept);
            state.lines.drain(..num_too_many);
            state.num_dropped_lines += num_too_many;
        });
    }

    /// Nothing more comes from this stream, by itself or because of `error`.
    pub fn end_stream(&self, stream: ProcessStream, error: Option<io::Error>) {
        self.change(|state| {
            let stream = state.stream(stream);
            stream.is_open = false;
            stream.error = error;
        });
    }
}

impl Board {
    fn change(&self, change: impl FnOnce(&mut State)) {
        let mut state = self.lock();
        change(&mut state);
        state.num_news += 1;
        drop(state);
        self.has_news.notify_all();
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_board(num_lines_kept: usize) -> Board {
        let settings = ProcessSettings {
            stdout: StreamMode::Lines,
            stderr: StreamMode::Discard,
            num_lines_kept,
            ..ProcessSettings::default()
        };
        Board::new(&settings, 42)
    }

    fn write_lines(board: &Board, lines: &[&str]) {
        let lines = lines.iter().map(|line| (*line).to_owned()).collect();
        board.keep_lines(ProcessStream::Stdout, lines);
    }

    fn take_text(board: &Board) -> (Vec<String>, usize) {
        let (lines, num_dropped_lines) = board.take_lines();
        let text = lines.into_iter().map(|line| line.text).collect();
        (text, num_dropped_lines)
    }

    #[test]
    fn the_oldest_lines_are_dropped_and_counted() {
        let board = create_board(2);
        write_lines(&board, &["1", "2", "3"]);
        write_lines(&board, &["4"]);

        assert_eq!(take_text(&board), (vec!["3".into(), "4".into()], 2));
        assert_eq!(take_text(&board), (vec![], 0));
    }

    #[test]
    fn a_closed_board_keeps_the_lines_it_has_and_takes_no_more() {
        let board = create_board(10);
        write_lines(&board, &["before"]);

        board.close();
        write_lines(&board, &["after"]);

        assert_eq!(take_text(&board), (vec!["before".into()], 0));
    }

    #[test]
    fn the_same_answer_again_is_no_news() {
        let board = create_board(10);
        let num_news = board.num_news();

        board.record_look(Look::Alive);
        assert_eq!(board.num_news(), num_news);

        board.record_look(Look::Unknown(io::Error::other("first")));
        board.record_look(Look::Unknown(io::Error::other("second")));
        assert_eq!(board.num_news(), num_news + 1);
        assert_eq!(board.take_no_answer().to_string(), "second");
    }
}
