//! Which types may cross threads. A test here fails to compile, not to run.

use std::cell::Cell;

use avandar_tui_tasks::{CancelToken, Task};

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
