//! Which types may cross threads. A test here fails to compile, not to run.

use std::cell::Cell;

use avandar_tui_tasks::{CancelToken, JobLanes, LatestValue, TakeOnce, Task, Watch};

/// Can be sent, and cannot be shared.
type OneThreadAtATime = Cell<u8>;

const fn assert_send<T: Send>() {}
const fn assert_sync<T: Sync>() {}

#[test]
fn a_task_can_move_to_another_thread() {
    assert_send::<Task<OneThreadAtATime>>();
    assert_send::<CancelToken>();
    assert_sync::<CancelToken>();
}

#[test]
fn slots_can_be_shared_by_threads() {
    assert_send::<LatestValue<u8>>();
    assert_sync::<LatestValue<u8>>();
    assert_send::<TakeOnce<OneThreadAtATime>>();
    assert_sync::<TakeOnce<OneThreadAtATime>>();
}

#[test]
fn a_watcher_can_move_to_another_thread() {
    assert_send::<Watch<u8>>();
}

#[test]
fn lanes_can_move_to_another_thread() {
    assert_send::<JobLanes<u8, u8, OneThreadAtATime, OneThreadAtATime>>();
}

#[cfg(feature = "process")]
#[test]
fn a_process_can_move_to_another_thread() {
    assert_send::<avandar_tui_tasks::Process>();
}

#[cfg(feature = "tokio")]
#[test]
fn async_forms_can_be_held_by_a_future_that_moves() {
    use avandar_tui_tasks::{AsyncTask, AsyncWatch};

    assert_send::<AsyncTask<OneThreadAtATime>>();
    assert_send::<AsyncWatch<u8>>();
    #[cfg(feature = "process")]
    assert_send::<avandar_tui_tasks::AsyncProcess>();
}
