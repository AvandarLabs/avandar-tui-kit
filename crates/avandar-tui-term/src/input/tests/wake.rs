//! When queued input is woken, and what a wake that brings nothing means.

use std::collections::VecDeque;

use super::super::wake::{QueuedTerminal, wake_queued};
use super::*;

/// A terminal with scripted counts, which records whether it was rewritten.
struct FakeTerminal {
    counts: VecDeque<io::Result<u64>>,
    rewrite: Option<io::Result<bool>>,
    num_rewrites: usize,
}

fn create_terminal(
    counts: impl IntoIterator<Item = u64>,
    rewrite: io::Result<bool>,
) -> FakeTerminal {
    FakeTerminal {
        counts: counts.into_iter().map(Ok).collect(),
        rewrite: Some(rewrite),
        num_rewrites: 0,
    }
}

impl QueuedTerminal for FakeTerminal {
    fn count_queued(&mut self) -> io::Result<u64> {
        self.counts
            .pop_front()
            .expect("one count more than scripted")
    }

    fn rewrite_settings(&mut self) -> io::Result<bool> {
        self.num_rewrites += 1;
        self.rewrite.take().expect("the settings are written once")
    }
}

fn wake(terminal: &mut FakeTerminal, has_event: bool) -> io::Result<bool> {
    let mut num_polls = 0;
    let result = wake_queued(terminal, || {
        num_polls += 1;
        Ok(has_event)
    });
    assert!(num_polls <= 1, "crossterm is asked again once at most");
    result
}

#[test]
fn an_empty_queue_leaves_the_terminal_alone() {
    let mut terminal = create_terminal([0], Ok(true));
    assert!(!wake(&mut terminal, true).expect("no error"));
    assert_eq!(terminal.num_rewrites, 0);
}

#[test]
fn a_terminal_that_may_not_be_touched_is_not_asked_again() {
    let mut terminal = create_terminal([5], Ok(false));
    assert!(!wake(&mut terminal, true).expect("no error"));
}

#[test]
fn a_wake_that_brings_an_event_says_so() {
    let mut terminal = create_terminal([5], Ok(true));
    assert!(wake(&mut terminal, true).expect("no error"));
    assert_eq!(terminal.num_rewrites, 1);
}

#[test]
fn bytes_taken_without_an_event_are_progress() {
    let mut terminal = create_terminal([5, 0], Ok(true));
    assert!(!wake(&mut terminal, false).expect("no error"));
}

#[test]
fn a_queue_that_does_not_shrink_is_an_error_and_not_an_empty_terminal() {
    let mut terminal = create_terminal([5, 5], Ok(true));
    let error = wake(&mut terminal, false).expect_err("a stall");
    assert_eq!(
        error.to_string(),
        "Input is waiting on the terminal and was not read"
    );
}

#[test]
fn a_failure_to_write_the_settings_is_reported() {
    let mut terminal = create_terminal([5], Err(io::Error::other("refused")));
    let error = wake(&mut terminal, true).expect_err("the setter failed");
    assert_eq!(error.to_string(), "refused");
}

#[test]
fn a_failure_to_count_or_to_ask_again_is_reported() {
    let mut terminal = create_terminal([], Ok(true));
    terminal.counts.push_back(Err(io::Error::other("gone")));
    assert_eq!(
        wake(&mut terminal, true).expect_err("count").to_string(),
        "gone"
    );
    let mut terminal = create_terminal([5], Ok(true));
    let result = wake_queued(&mut terminal, || Err(io::Error::other("closed")));
    assert_eq!(result.expect_err("poll").to_string(), "closed");
}

#[test]
fn discarding_reports_a_stall_as_a_read_error() {
    struct StalledEvents;
    impl EventSource for StalledEvents {
        fn poll(&mut self, _wait: Duration) -> io::Result<bool> {
            let mut terminal = create_terminal([5, 5], Ok(true));
            wake(&mut terminal, false)
        }

        fn read(&mut self) -> io::Result<Event> {
            unreachable!("nothing was promised")
        }
    }
    let mut reader = InputReader::with_source(StalledEvents, InputSettings::default());
    let result = reader.discard_pending(|_| false);
    assert!(matches!(result, Err(TermError::Read { .. })));
}
