//! The thread that owns the child, from its start until nothing attached to it
//! is left.
//!
//! It alone looks at the child, signals it and collects it, so the three never
//! overlap and no signal follows the collection. When the app has let go of
//! the run, the same thread goes on as the reaper.

use std::{thread, time::Duration};

use super::{
    board::Board,
    decision::{ChildState, Order},
    error::ProcessesLeft,
    group::{Group, Left, Look},
};

/// Between two looks at a child that is left alone.
const WATCH_PAUSE: Duration = Duration::from_millis(25);

/// Between two attempts to end what is left, and between the two looks that
/// have to find nobody.
const SHORT_PAUSE: Duration = Duration::from_millis(15);

/// Between two attempts in the long run, when nobody waits for them.
const LONG_PAUSE: Duration = Duration::from_secs(1);

/// Follows the orders on `board` until nothing is left or the child is lost.
pub fn keep(mut group: Box<dyn Group>, board: &Board) {
    let mut num_clean_looks = 0;
    let mut pause = SHORT_PAUSE;
    loop {
        let child = board.record_look(group.look());
        let order = board.order();
        if child == ChildState::Lost {
            return;
        }
        if order == Order::Watch {
            board.wait_for_new_order(order, WATCH_PAUSE);
            continue;
        }
        if num_clean_looks == 0 {
            group.end();
        }
        if let Some(left) = find_left(child, &mut *group) {
            num_clean_looks = 0;
            board.record_left(left);
            pause = next_pause(pause, order);
            board.wait_for_new_order(order, pause);
            continue;
        }
        num_clean_looks += 1;
        if num_clean_looks >= group.num_looks_needed() {
            return collect(&mut *group, board);
        }
        // What the pass before found is no longer so.
        board.record_left(ProcessesLeft::Unknown);
        thread::sleep(SHORT_PAUSE);
    }
}

/// Who is left after a signal, by the last look at the child and a new one at
/// its group.
fn find_left(child: ChildState, group: &mut dyn Group) -> Option<ProcessesLeft> {
    match child {
        ChildState::Alive => Some(ProcessesLeft::Child),
        ChildState::Unknown | ChildState::Lost => Some(ProcessesLeft::Unknown),
        ChildState::Ended(_) => match group.who_is_left() {
            Left::Nobody => None,
            Left::Somebody => Some(ProcessesLeft::Descendants),
            Left::Unclear(_) => Some(ProcessesLeft::Unknown),
        },
    }
}

fn collect(group: &mut dyn Group, board: &Board) {
    if group.collect().is_some() {
        board.record_gone();
    } else {
        board.record_look(Look::Lost);
    }
}

/// Short while somebody waits, and longer each time once nobody does.
fn next_pause(pause: Duration, order: Order) -> Duration {
    if order == Order::EndSlowly {
        (pause * 2).min(LONG_PAUSE)
    } else {
        SHORT_PAUSE
    }
}

#[cfg(test)]
mod tests;
