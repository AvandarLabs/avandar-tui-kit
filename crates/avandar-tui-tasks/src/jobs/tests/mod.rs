//! Lanes with real threads. A job waits for a token the test cancels, so no
//! test depends on time. The one exception checks that a drop takes at least
//! its limit, a lower bound that correct code cannot fail.

mod dead_workers;
mod drop;
mod fragile;
mod queueing;

use std::sync::{Mutex, mpsc};

use super::{test_support::LONG, *};
use crate::CancelToken;

/// The two lanes of an app. Changes come first in `collect`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LaneName {
    Change,
    Preview,
}

/// What a job does.
#[derive(Clone)]
pub enum Work {
    Answer(&'static str),
    AnswerWhenOpen(&'static str, CancelToken),
    PanicOnRun,
    PanicAlways,
}

pub type Lanes = JobLanes<LaneName, &'static str, Work, &'static str>;
pub type Calls = mpsc::Receiver<(&'static str, JobMode)>;

/// Lanes whose worker reports each call.
pub fn create_lanes(settings: JobSettings) -> (Lanes, Calls) {
    let (send, calls) = mpsc::channel();
    let send = Mutex::new(send);
    let lanes = JobLanes::new(settings, move |work: Work, mode| {
        let name = match &work {
            Work::Answer(name) | Work::AnswerWhenOpen(name, _) => name,
            Work::PanicOnRun => "panics once",
            Work::PanicAlways => "panics always",
        };
        let _ = send.lock().unwrap().send((name, mode));
        match work {
            Work::Answer(answer) => answer,
            Work::AnswerWhenOpen(answer, gate) => {
                assert!(gate.wait_timeout(LONG), "the test never opened the gate");
                answer
            }
            Work::PanicOnRun if mode == JobMode::Reconcile => "found out",
            Work::PanicOnRun | Work::PanicAlways => panic!("died"),
        }
    });
    (lanes, calls)
}
