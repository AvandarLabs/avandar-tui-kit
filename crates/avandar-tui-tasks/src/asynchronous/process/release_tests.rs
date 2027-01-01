//! How the async form lets go of a run that is never proved to be cleaned up.

use std::time::Duration;

use tokio::{runtime::Builder, task::spawn_blocking, time::timeout};

use super::*;
use crate::{
    asynchronous::testing::LONG,
    process::{fake::FakeGroup, tests::runs::Runs},
};

/// Runs a test on a runtime whose only blocking thread is taken until the test
/// is over.
fn without_a_free_blocking_thread<Test: Future<Output = ()>>(test: impl FnOnce() -> Test) {
    let mut builder = Builder::new_current_thread();
    let runtime = builder
        .enable_time()
        .max_blocking_threads(1)
        .build()
        .unwrap();
    runtime.block_on(async {
        let (say_taken, was_taken) = oneshot::channel();
        let (give_back, until_returned) = mpsc::channel::<()>();
        drop(spawn_blocking(move || {
            say_taken.send(()).unwrap();
            // Ends with the sender, also when the test fails.
            let _ = until_returned.recv();
        }));
        was_taken.await.unwrap();
        timeout(LONG, test()).await.expect("gave up");
        drop(give_back);
    });
}

fn start_fake(runs: &mut Runs, fake: &FakeGroup) -> AsyncProcess {
    // The first look at the time is already past this budget.
    let process = runs.start(fake, Duration::ZERO, Instant::now());
    let supervision = start_supervision(&Handle::current()).unwrap();
    AsyncProcess::supervise(process, supervision)
}

#[test]
fn a_finished_run_lets_go_without_a_free_blocking_thread() {
    without_a_free_blocking_thread(|| async {
        let mut runs = Runs::default();

        let result = start_fake(&mut runs, &FakeGroup::hidden()).finish().await;

        let Err(ProcessError::CleanupIncomplete { left, run }) = result else {
            panic!("a cleanup without evidence is an error, not {result:?}");
        };
        assert_eq!(left, crate::ProcessesLeft::Unknown);
        assert!(run.unwrap().unwrap().status.success());
        runs.census.wait_until_empty();
        assert_eq!(runs.census.counts().num_collected, 1);
    });
}

#[test]
fn a_dropped_run_lets_go_without_a_free_blocking_thread() {
    without_a_free_blocking_thread(|| async {
        let mut runs = Runs::default();
        // Only the drop ends this child.
        let fake = FakeGroup::hidden();
        fake.live_until_signaled();
        let run = start_fake(&mut runs, &fake);
        assert!(runs.census.wait_until(|counts| counts.live_keepers == 1));
        assert_eq!(runs.census.counts().num_signals, 0);

        drop(run);

        runs.census.wait_until_empty();
        assert_eq!(runs.census.counts().num_collected, 1);
    });
}
