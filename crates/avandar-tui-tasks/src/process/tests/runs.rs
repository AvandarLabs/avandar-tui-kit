//! Runs whose keepers are counted, and which a failed test leaves to end by
//! themselves.

use std::{process::ExitStatus, sync::Arc, thread};

use super::{super::*, BUDGET, create_silent_settings};
use crate::{
    cancel::Flag,
    process::{
        common::{LONG, create_fixture_command},
        decision::ChildState,
        fake::{FakeGroup, GatedGroup, census::Census},
        group::{Left, ListEvidence},
    },
};

/// The runs of one test.
///
/// Dropping this proves every cleanup that was held back, so that no keeper and
/// no child outlives the test, also when it failed. A test declares it before
/// its processes, which are dropped first then.
#[derive(Default)]
pub struct Runs {
    pub census: Census,
    fakes: Vec<FakeGroup>,
    gates: Vec<Arc<Flag>>,
}

impl Runs {
    /// Starts a run of `fake` without any stream.
    pub fn start(&mut self, fake: &FakeGroup, budget: Duration, now: Instant) -> Process {
        self.fakes.push(fake.clone());
        self.start_counted(fake.to_started(), budget, now)
    }

    /// Starts a child that exits with 7, on a system that seems not to show its
    /// list.
    pub fn start_real(&mut self, budget: Duration, now: Instant) -> Process {
        let mut command = create_fixture_command(&["exit", "7"]);
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let gate = Arc::new(Flag::default());
        self.gates.push(Arc::clone(&gate));
        let started = group::start(command).unwrap();
        let group = Box::new(GatedGroup {
            group: started.group,
            is_open: gate,
            evidence: ListEvidence::Unavailable,
        });
        self.start_counted(Started { group, ..started }, budget, now)
    }

    fn start_counted(&self, started: Started, budget: Duration, now: Instant) -> Process {
        let settings = ProcessSettings {
            cleanup_budget: budget,
            ..create_silent_settings()
        };
        let group = self.census.count(started.group);
        Process::start(settings, now, || Ok(Started { group, ..started })).unwrap()
    }

    /// From now on every list shows that nobody is left.
    pub fn show_lists(&self) {
        let ended = ChildState::Ended(ExitStatus::default());
        for fake in &self.fakes {
            fake.answer(ended, Left::Nobody);
        }
        for gate in &self.gates {
            gate.set();
        }
    }
}

impl Drop for Runs {
    fn drop(&mut self) {
        self.show_lists();
        let is_empty = self.census.wait_until(|counts| counts.live_keepers == 0);
        assert!(is_empty || thread::panicking(), "a keeper never ended");
    }
}

/// Polls a run without streams past the end of its first budget, by times made
/// up from `now`. Returns what was left, and what the run itself came to.
pub fn spend_budget(
    process: &mut Process,
    now: Instant,
) -> (ProcessesLeft, Option<Result<ProcessOutput, ProcessError>>) {
    let started = Instant::now();
    while process.next_deadline() != Some(now + BUDGET) {
        let status = process.poll(now).status;
        assert!(matches!(status, ProcessStatus::Running), "{status:?}");
        assert!(started.elapsed() < LONG, "the child never ended");
        thread::yield_now();
    }
    match process.poll(now + BUDGET).status {
        ProcessStatus::Failed(ProcessError::CleanupIncomplete { left, run }) => {
            (left, run.map(|run| *run))
        }
        status => panic!("a cleanup without evidence is an error, not {status:?}"),
    }
}
