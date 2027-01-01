use std::sync::mpsc::{self, Receiver, Sender};

use super::*;

const LONG: Duration = Duration::from_secs(60);

// Each run ends only after a wait for its own worker has begun. A worker never
// waited on drops its sender instead, so its run cannot report true.
fn end_once_waited_for(
    waiting: Receiver<()>,
    say_result: Sender<bool>,
) -> impl FnOnce(&CancelToken) {
    move |token| {
        let finished = token.wait_timeout(LONG) && waiting.recv_timeout(LONG).is_ok();
        let _ = say_result.send(finished);
    }
}

#[test]
fn a_drop_waits_for_all_work_that_notices() {
    let (signal_earlier_wait, earlier_waiting) = mpsc::channel();
    let (signal_pending_wait, pending_waiting) = mpsc::channel();
    let (say_earlier_result, earlier_result) = mpsc::channel();
    let (say_pending_result, pending_result) = mpsc::channel();
    let mut task = Task::new().with_drop_wait(LONG);
    let earlier_work = end_once_waited_for(earlier_waiting, say_earlier_result);
    assert_eq!(task.start(earlier_work), TaskStart::Started);
    task.cancel();
    task.earlier
        .first_mut()
        .expect("cancelled worker")
        .wait_started = Some(signal_earlier_wait);
    let pending_work = end_once_waited_for(pending_waiting, say_pending_result);
    assert_eq!(task.start(pending_work), TaskStart::Started);
    task.pending
        .as_mut()
        .expect("pending run")
        .report_wait(signal_pending_wait);

    drop(task);

    assert_eq!(earlier_result.try_recv(), Ok(true));
    assert_eq!(pending_result.try_recv(), Ok(true));
}
