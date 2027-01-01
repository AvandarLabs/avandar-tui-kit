//! How the keeper of an abandoned run lets go of its child without proof.
//!
//! The list comes back at the end of every script, so a keeper that does not
//! let go ends the ordinary way, and no test waits for it in vain.

use super::{
    tests::{
        COLLECT, INCONSISTENT, LOOK_AGAIN, LOST, SIGNAL, UNAVAILABLE, UNKNOWN, UNREAD,
        create_board, create_ended_child,
    },
    *,
};
use crate::process::{
    decision::Cleanup,
    fake::{FakeGroup, System},
    group::{
        Left,
        SignalOutcome::{Ineligible, MacPermissionDenied, Sent},
    },
};

/// What the keeper does once it may let go: it looks again, and collects.
const RELEASE: [&str; 2] = ["look", "collect"];

/// Keeps `fake` for an owner that let go after a spent budget, until the keeper
/// is done.
fn keep_abandoned(fake: &FakeGroup) -> Board {
    let board = create_board(Order::End);
    board.abandon();
    board.record_spent_budget();
    keep(Box::new(fake.clone()), &board);
    board
}

fn assert_released(fake: &FakeGroup, num_passes: usize) {
    let board = keep_abandoned(fake);

    let calls = [&SIGNAL.repeat(num_passes)[..], &RELEASE].concat();
    assert_eq!(fake.calls(), calls);
    let unproved = Cleanup::Left(ProcessesLeft::Unknown);
    assert_eq!(board.known().cleanup, unproved);
    assert_eq!(board.child_id(), None);
}

/// Nothing but two clean looks in a row ends this, after as many other passes.
fn assert_proved(fake: &FakeGroup, num_passes: usize) {
    let board = keep_abandoned(fake);

    let passes = SIGNAL.repeat(num_passes + 1);
    assert_eq!(fake.calls(), [&passes[..], &LOOK_AGAIN, &COLLECT].concat());
    assert_eq!(board.known().cleanup, Cleanup::Gone);
}

#[test]
fn a_signal_counts_by_the_system_it_was_sent_on() {
    for (system, signal, is_enough) in [
        (System::Linux, Sent, true),
        (System::Linux, Ineligible, false),
        (System::MacOs, MacPermissionDenied, true),
        (System::MacOs, Sent, false),
        (System::MacOs, Ineligible, false),
    ] {
        let fake = FakeGroup::new(&[create_ended_child()], &[UNAVAILABLE, Left::Nobody]);
        fake.answer_signals(system, &[signal]);

        if is_enough {
            assert_released(&fake, 1);
        } else {
            assert_proved(&fake, 1);
        }
    }
}

#[test]
fn macos_signal_requires_an_independent_recheck() {
    let lists = [UNAVAILABLE, UNAVAILABLE, Left::Nobody];
    let signals = [Sent, MacPermissionDenied];
    let reached = FakeGroup::new(&[create_ended_child()], &lists);
    reached.answer_signals(System::MacOs, &signals);
    assert_proved(&reached, 2);

    // The signal counts for nothing here, but it reached somebody all the same.
    let uncertain = FakeGroup::new(&[UNKNOWN, create_ended_child()], &lists);
    uncertain.answer_signals(System::MacOs, &signals);
    let board = keep_abandoned(&uncertain);
    assert_eq!(board.known().cleanup, Cleanup::Gone);

    let alone = FakeGroup::new(&[create_ended_child()], &lists);
    alone.answer_signals(System::MacOs, &[MacPermissionDenied]);
    assert_released(&alone, 1);
}

#[test]
fn a_signal_to_a_child_nobody_was_sure_of_is_sent_again() {
    let looks = [UNKNOWN, create_ended_child()];
    let fake = FakeGroup::new(&looks, &[UNAVAILABLE, Left::Nobody]);

    let board = keep_abandoned(&fake);

    let calls = [&["look", "end"][..], &SIGNAL, &RELEASE].concat();
    assert_eq!(fake.calls(), calls);
    assert_eq!(board.child_id(), None);
}

#[test]
fn after_contrary_evidence_a_missing_list_or_one_clean_look_settles_nothing() {
    for contrary in [Left::Somebody, INCONSISTENT] {
        let lists = [contrary, UNAVAILABLE, UNAVAILABLE, Left::Nobody];
        assert_proved(&FakeGroup::new(&[create_ended_child()], &lists), 3);

        let lists = [contrary, Left::Nobody, UNAVAILABLE, Left::Nobody];
        let fake = FakeGroup::new(&[create_ended_child()], &lists);
        let board = keep_abandoned(&fake);

        assert_eq!(board.known().cleanup, Cleanup::Gone);
        let calls = [
            &SIGNAL.repeat(2)[..],
            &LOOK_AGAIN,
            &SIGNAL,
            &LOOK_AGAIN,
            &COLLECT,
        ];
        assert_eq!(fake.calls(), calls.concat());
    }
}

#[test]
fn a_list_that_was_not_read_once_does_not_keep_the_child() {
    for num_failed in 1..=2 {
        let lists = [
            &[UNREAD].repeat(num_failed)[..],
            &[UNAVAILABLE, Left::Nobody],
        ]
        .concat();
        assert_released(
            &FakeGroup::new(&[create_ended_child()], &lists),
            num_failed + 1,
        );
    }
}

#[test]
fn a_list_that_was_not_read_is_never_a_reason_to_let_go() {
    let lists = [UNREAD, UNREAD, UNREAD, Left::Nobody];
    assert_proved(&FakeGroup::new(&[create_ended_child()], &lists), 3);

    for contrary in [Left::Somebody, INCONSISTENT] {
        let lists = [contrary, UNREAD, UNAVAILABLE, Left::Nobody];
        assert_proved(&FakeGroup::new(&[create_ended_child()], &lists), 3);
    }
}

#[test]
fn a_clean_look_before_the_list_was_gone_does_no_harm() {
    let lists = [Left::Nobody, UNAVAILABLE, Left::Nobody];
    let fake = FakeGroup::new(&[create_ended_child()], &lists);

    let board = keep_abandoned(&fake);

    let calls = [&SIGNAL[..], &LOOK_AGAIN, &RELEASE].concat();
    assert_eq!(fake.calls(), calls);
    assert_ne!(board.known().cleanup, Cleanup::Gone);
}

#[test]
fn a_child_lost_on_the_way_out_is_never_touched_again() {
    let ended = create_ended_child();
    for (looks, left, calls) in [
        // Right before the next signal.
        (
            &[ended, LOST][..],
            INCONSISTENT,
            &["look", "end", "ask", "look"][..],
        ),
        // Right before the collection.
        (&[ended, LOST], UNAVAILABLE, &["look", "end", "ask", "look"]),
        (&[LOST], UNAVAILABLE, &["look"]),
    ] {
        let fake = FakeGroup::new(looks, &[left, Left::Nobody]);

        let board = keep_abandoned(&fake);

        assert_eq!(fake.calls(), calls);
        assert_eq!(board.known().child, LOST);
        assert_eq!(board.child_id(), None);
    }

    // So late that only the collection says it.
    let fake = FakeGroup::new(&[ended], &[UNAVAILABLE, Left::Nobody]);
    fake.lose_before_the_collection();

    let board = keep_abandoned(&fake);

    assert_eq!(fake.calls(), [&SIGNAL[..], &RELEASE].concat());
    assert_eq!(board.known().child, LOST);
    assert_ne!(board.known().cleanup, Cleanup::Gone);
    assert_eq!(board.child_id(), None);
}

#[test]
fn a_child_that_cannot_be_seen_at_the_last_moment_is_kept() {
    let ended = create_ended_child();
    let lists = [UNAVAILABLE, UNAVAILABLE, Left::Nobody];
    let fake = FakeGroup::new(&[ended, UNKNOWN, ended], &lists);

    let board = keep_abandoned(&fake);

    // The second pass begins with a look of its own, and lets go.
    let calls = [&SIGNAL[..], &SIGNAL, &RELEASE].concat();
    assert_eq!(fake.calls(), calls);
    assert_eq!(board.child_id(), None);
}

#[test]
fn an_owner_that_is_still_there_or_still_waits_gets_proof() {
    let give_nothing: fn(&Board) = |_| {};
    for prepare in [give_nothing, Board::abandon, Board::record_spent_budget] {
        let fake = FakeGroup::new(&[create_ended_child()], &[UNAVAILABLE, Left::Nobody]);
        let board = create_board(Order::End);
        prepare(&board);

        keep(Box::new(fake), &board);

        assert_eq!(board.known().cleanup, Cleanup::Gone);
    }
}
