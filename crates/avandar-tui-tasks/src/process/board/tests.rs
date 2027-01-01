//! What the board keeps, drops and calls news.

use std::{
    sync::{Arc, mpsc},
    thread,
};

use super::*;
use crate::process::common::LONG;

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

#[test]
fn an_owner_that_lets_go_wakes_the_keeper_though_its_order_stays() {
    let board = Arc::new(create_board(10));
    board.record_spent_budget();
    let known = board.request();
    let (say_waiting, was_waiting) = mpsc::channel();
    let keeper_board = Arc::clone(&board);
    let keeper = thread::spawn(move || {
        // Without a condition, which would also be met after a wait in vain.
        let waited = keeper_board.has_new_order.wait_timeout(
            {
                // Said with the lock held, so a change can only come once this
                // waits.
                let state = keeper_board.lock();
                say_waiting.send(()).unwrap();
                state
            },
            LONG,
        );
        waited.map(|(_, wait)| wait.timed_out()).unwrap()
    });
    was_waiting.recv_timeout(LONG).unwrap();

    board.abandon();

    assert!(!keeper.join().unwrap(), "nothing woke the keeper");
    let abandoned = Request {
        is_abandoned: true,
        ..known
    };
    assert_eq!(board.request(), abandoned);
    // To say it again is nothing new, and the keeper sleeps on.
    board.abandon();
    board.record_spent_budget();
    assert_eq!(board.request(), abandoned);
}

#[test]
fn a_keeper_that_comes_late_does_not_wait_for_what_it_missed() {
    let board = Arc::new(create_board(10));
    board.record_spent_budget();
    let known = board.request();
    board.abandon();
    let (say_done, was_done) = mpsc::channel();

    thread::spawn(move || {
        board.wait_for_new_request(known, Duration::MAX);
        say_done.send(())
    });

    assert_eq!(was_done.recv_timeout(LONG), Ok(()));
}

#[test]
fn letting_go_ends_what_was_only_watched() {
    for (order, expected) in [
        (Order::Watch, Order::End),
        (Order::End, Order::End),
        (Order::EndSlowly, Order::EndSlowly),
    ] {
        let board = create_board(10);
        board.give_order(order);

        board.abandon();

        let expected = Request {
            order: expected,
            is_budget_spent: false,
            is_abandoned: true,
        };
        assert_eq!(board.request(), expected);
    }
}

#[test]
fn only_another_try_gives_a_spent_budget_back() {
    let board = create_board(10);
    board.give_order(Order::End);
    board.record_spent_budget();
    assert_eq!(board.request().order, Order::EndSlowly);

    board.give_order(Order::EndSlowly);
    assert!(board.request().is_budget_spent);

    board.give_order(Order::End);
    assert!(!board.request().is_budget_spent);
    board.give_order(Order::EndSlowly);
    assert!(!board.request().is_budget_spent);
}
