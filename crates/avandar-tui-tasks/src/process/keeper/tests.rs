//! The order in which the keeper does things.

use std::{
    process::ExitStatus,
    sync::{Arc, mpsc},
    time::Instant,
};

use super::*;
use crate::cancel::Flag;
use crate::process::{
    common::LONG,
    decision::Cleanup,
    fake::FakeGroup,
    group::{Left, ListEvidence, SignalOutcome},
    settings::{ProcessSettings, StreamMode},
};

const ALIVE: ChildState = ChildState::Alive;
pub const UNKNOWN: ChildState = ChildState::Unknown;
pub const LOST: ChildState = ChildState::Lost;
pub const UNAVAILABLE: Left = Left::Unclear(ListEvidence::Unavailable);
pub const UNREAD: Left = Left::Unclear(ListEvidence::Unread);
pub const INCONSISTENT: Left = Left::Unclear(ListEvidence::Inconsistent);

/// What the keeper does for a pass that has to signal, for the second
/// clean look, and at the end.
pub const SIGNAL: [&str; 3] = ["look", "end", "ask"];
pub const LOOK_AGAIN: [&str; 2] = ["look", "ask"];
pub const COLLECT: [&str; 1] = ["collect"];

pub fn create_ended_child() -> ChildState {
    ChildState::Ended(ExitStatus::default())
}

pub fn create_board(order: Order) -> Board {
    let settings = ProcessSettings {
        stdout: StreamMode::Discard,
        stderr: StreamMode::Discard,
        ..ProcessSettings::default()
    };
    let board = Board::new(&settings, 42);
    board.give_order(order);
    board
}

/// Keeps `fake` with the order to end it, until the keeper is done.
fn keep_to_the_end(fake: &FakeGroup) -> Board {
    let board = create_board(Order::End);
    keep(Box::new(fake.clone()), &board);
    board
}

#[test]
fn a_signal_two_looks_and_the_collection_come_in_that_order() {
    let fake = FakeGroup::new(&[create_ended_child()], &[Left::Nobody]);

    let started = Instant::now();
    let board = keep_to_the_end(&fake);

    assert!(started.elapsed() >= SHORT_PAUSE);
    let calls = [&SIGNAL[..], &LOOK_AGAIN, &COLLECT].concat();
    assert_eq!(fake.calls(), calls);
    assert_eq!(board.known().cleanup, Cleanup::Gone);
    assert_eq!(board.child_id(), None);
}

#[test]
fn one_clean_look_is_not_enough() {
    for in_between in [Left::Somebody, UNAVAILABLE, UNREAD, INCONSISTENT] {
        let answers = [Left::Nobody, in_between, Left::Nobody];
        let fake = FakeGroup::new(&[create_ended_child()], &answers);

        keep_to_the_end(&fake);

        let calls = [&SIGNAL[..], &LOOK_AGAIN, &SIGNAL, &LOOK_AGAIN, &COLLECT];
        assert_eq!(fake.calls(), calls.concat());
    }
}

#[test]
fn a_group_that_counts_its_processes_needs_one_look() {
    let fake = FakeGroup::new(&[create_ended_child()], &[Left::Nobody]);
    fake.need_one_look();

    keep_to_the_end(&fake);

    assert_eq!(fake.calls(), [&SIGNAL[..], &COLLECT].concat());
}

#[test]
fn a_child_is_left_alone_until_the_run_is_over() {
    let fake = FakeGroup::new(
        &[ALIVE, ALIVE, UNKNOWN, create_ended_child()],
        &[Left::Nobody],
    );
    let board = Arc::new(create_board(Order::Watch));
    let keeper_board = Arc::clone(&board);
    let group = Box::new(fake.clone());
    let keeper = thread::spawn(move || keep(group, &keeper_board));

    wait_for_child_end(&board);
    assert_eq!(fake.calls(), ["look"]);

    board.give_order(Order::End);
    keeper.join().unwrap();
    assert_eq!(fake.calls().last(), Some(&"collect"));
}

/// Waits until the keeper has said that the child ended.
fn wait_for_child_end(board: &Board) {
    let started = Instant::now();
    while board.known().child != create_ended_child() {
        assert!(started.elapsed() < LONG);
        board.wait_for_news(board.num_news(), WATCH_PAUSE);
    }
}

/// Says when it is asked a second time, and answers only once `gate` is
/// open.
struct SlowSecondAnswer {
    fake: FakeGroup,
    num_asks: u32,
    asked: mpsc::Sender<()>,
    gate: Arc<Flag>,
}

impl Group for SlowSecondAnswer {
    fn look(&mut self) -> Look {
        self.fake.look()
    }

    fn end(&mut self) -> SignalOutcome {
        self.fake.end()
    }

    fn has_reached_somebody(&self) -> bool {
        self.fake.has_reached_somebody()
    }

    fn who_is_left(&mut self) -> Left {
        self.num_asks += 1;
        if self.num_asks == 2 {
            self.asked.send(()).unwrap();
            assert!(self.gate.wait_timeout(LONG), "nobody opened the gate");
        }
        self.fake.who_is_left()
    }

    fn num_looks_needed(&self) -> u32 {
        self.fake.num_looks_needed()
    }

    fn collect(&mut self) -> Option<ExitStatus> {
        self.fake.collect()
    }
}

#[test]
fn a_child_seen_to_end_is_not_said_to_be_left() {
    let fake = FakeGroup::new(&[ALIVE, create_ended_child()], &[Left::Nobody]);
    let gate = Arc::new(Flag::default());
    fake.answer_late(&gate);
    let board = Arc::new(create_board(Order::End));
    let keeper_board = Arc::clone(&board);
    let keeper = thread::spawn(move || keep(Box::new(fake), &keeper_board));

    wait_for_child_end(&board);
    let cleanup = board.known().cleanup;
    gate.set();
    keeper.join().unwrap();

    assert_eq!(cleanup, Cleanup::Left(ProcessesLeft::Unknown));
}

#[test]
fn after_a_first_clean_look_nobody_is_known_to_be_left() {
    let (asked, was_asked) = mpsc::channel();
    let gate = Arc::new(Flag::default());
    let group = SlowSecondAnswer {
        fake: FakeGroup::new(&[create_ended_child()], &[Left::Nobody]),
        num_asks: 0,
        asked,
        gate: Arc::clone(&gate),
    };
    let board = Arc::new(create_board(Order::End));
    board.record_left(ProcessesLeft::Descendants);
    let keeper_board = Arc::clone(&board);
    let keeper = thread::spawn(move || keep(Box::new(group), &keeper_board));

    was_asked.recv_timeout(LONG).unwrap();
    let cleanup = board.known().cleanup;
    gate.set();
    keeper.join().unwrap();

    assert_eq!(cleanup, Cleanup::Left(ProcessesLeft::Unknown));
}

#[test]
fn a_child_nobody_can_say_anything_about_is_signaled_and_kept() {
    let fake = FakeGroup::new(&[UNKNOWN, UNKNOWN, create_ended_child()], &[Left::Nobody]);

    keep_to_the_end(&fake);

    let calls = [&["look", "end", "look", "end"], &SIGNAL[..], &LOOK_AGAIN];
    let calls = [&calls.concat()[..], &COLLECT].concat();
    assert_eq!(fake.calls(), calls);
}

#[test]
fn a_lost_child_is_never_signaled_again() {
    for (looks, calls) in [
        (&[LOST][..], &["look"][..]),
        (&[ALIVE, LOST], &["look", "end", "look"]),
    ] {
        let fake = FakeGroup::new(looks, &[Left::Somebody]);

        let board = keep_to_the_end(&fake);

        assert_eq!(fake.calls(), calls);
        assert_eq!(board.known().child, LOST);
        assert_eq!(board.child_id(), None);
    }
}

#[test]
fn a_child_that_is_lost_at_the_last_moment_is_not_a_clean_end() {
    let fake = FakeGroup::new(&[create_ended_child()], &[Left::Nobody]);
    fake.lose_before_the_collection();

    let board = keep_to_the_end(&fake);

    assert_eq!(board.known().child, LOST);
    assert_ne!(board.known().cleanup, Cleanup::Gone);
}

#[test]
fn what_is_left_is_told_by_the_last_look() {
    for (child, group, expected) in [
        (ALIVE, Left::Nobody, Some(ProcessesLeft::Child)),
        (UNKNOWN, Left::Nobody, Some(ProcessesLeft::Unknown)),
        (
            create_ended_child(),
            Left::Somebody,
            Some(ProcessesLeft::Descendants),
        ),
        (
            create_ended_child(),
            UNAVAILABLE,
            Some(ProcessesLeft::Unknown),
        ),
        (create_ended_child(), UNREAD, Some(ProcessesLeft::Unknown)),
        (
            create_ended_child(),
            INCONSISTENT,
            Some(ProcessesLeft::Unknown),
        ),
        (create_ended_child(), Left::Nobody, None),
    ] {
        let mut fake = FakeGroup::new(&[child], &[group]);

        let finding = find_left(child, &mut fake);

        assert_eq!(finding.to_processes_left(), expected);
    }
}

#[test]
fn pauses_grow_to_a_second_once_nobody_waits() {
    let mut pause = SHORT_PAUSE;
    assert_eq!(next_pause(pause, Order::End), SHORT_PAUSE);
    for _ in 0..10 {
        pause = next_pause(pause, Order::EndSlowly);
    }

    assert_eq!(pause, LONG_PAUSE);
    assert_eq!(next_pause(pause, Order::End), SHORT_PAUSE);
}
