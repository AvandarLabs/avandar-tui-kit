//! The thread that owns the child, from its start until it is collected or
//! lost.
//!
//! It alone looks at the child, signals it and collects it, so the three never
//! overlap and no signal follows the collection. When the app has let go of
//! the run, the same thread goes on as the reaper.
//!
//! It ends in one of three ways:
//!
//! - Nothing attached is left, on evidence. The child is collected, and the run
//!   is settled.
//! - The child is lost. Nothing is signaled or collected any more.
//! - On Unix, the run is abandoned with its budget spent, and only a list that
//!   the system does not show is missing. The child is collected, and who is
//!   left of its group stays unknown. `evidence.rs` decides that. What once
//!   spoke against an empty group rules it out for good.

use std::{thread, time::Duration};

use super::{
    board::Board,
    decision::{ChildState, Order},
    error::ProcessesLeft,
    evidence::{CleanupEvidence, Finding},
    group::{Group, Look},
};

/// Between two looks at a child that is left alone.
const WATCH_PAUSE: Duration = Duration::from_millis(25);

/// Between two attempts to end what is left, and between the two looks that
/// have to find nobody.
const SHORT_PAUSE: Duration = Duration::from_millis(15);

/// Between two attempts in the long run, when nobody waits for them.
const LONG_PAUSE: Duration = Duration::from_secs(1);

/// Follows the orders on `board` until nothing is left, the child is lost, or
/// nobody waits for a proof that the system never gives.
pub fn keep(mut group: Box<dyn Group>, board: &Board) {
    let mut evidence = CleanupEvidence::new();
    let mut num_clean_looks = 0;
    let mut pause = SHORT_PAUSE;
    loop {
        let child = board.record_look(group.look());
        let request = board.request();
        if child == ChildState::Lost {
            return;
        }
        if request.order == Order::Watch {
            board.wait_for_new_request(request, WATCH_PAUSE);
            continue;
        }
        if num_clean_looks == 0 {
            let signal = group.end();
            evidence.record_signal(signal, group.has_reached_somebody());
        }
        let finding = find_left(child, &mut *group);
        evidence.record_finding(finding);
        if let Some(left) = finding.to_processes_left() {
            num_clean_looks = 0;
            board.record_left(left);
            if evidence.may_release_after_abandonment(request, finding)
                && release(&mut *group, board)
            {
                return;
            }
            pause = next_pause(pause, request.order);
            board.wait_for_new_request(request, pause);
            continue;
        }
        num_clean_looks += 1;
        if num_clean_looks >= group.num_looks_needed() {
            return collect(&mut *group, board, Board::record_gone);
        }
        // What the pass before found is no longer so.
        board.record_left(ProcessesLeft::Unknown);
        thread::sleep(SHORT_PAUSE);
    }
}

/// Who is left after a signal, by the last look at the child and a new one at
/// its group.
fn find_left(child: ChildState, group: &mut dyn Group) -> Finding {
    match child {
        ChildState::Alive => Finding::Alive,
        ChildState::Unknown | ChildState::Lost => Finding::Unknown,
        ChildState::Ended(_) => Finding::Ended(group.who_is_left()),
    }
}

/// Collects an ended child without proof about its group. Asking for the list
/// can take long, so this looks again whether the child is still ours. Returns
/// whether the keeper is done.
fn release(group: &mut dyn Group, board: &Board) -> bool {
    match board.record_look(group.look()) {
        ChildState::Ended(_) => {
            collect(group, board, Board::record_released);
            true
        }
        ChildState::Lost => true,
        ChildState::Alive | ChildState::Unknown => false,
    }
}

/// Collects the child, once, and has that recorded with `record`. Nothing may
/// be asked of the group after this.
fn collect(group: &mut dyn Group, board: &Board, record: fn(&Board)) {
    if group.collect().is_some() {
        record(board);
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
mod release_tests;
#[cfg(test)]
mod tests;
