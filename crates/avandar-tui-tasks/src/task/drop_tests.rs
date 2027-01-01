use std::sync::mpsc;

use super::*;

const LONG: Duration = Duration::from_secs(60);

#[test]
fn a_drop_waits_for_all_work_that_notices() {
    let (signal_wait, waiting) = mpsc::channel();
    let (send_flag, later) = mpsc::channel::<std::sync::Arc<crate::cancel::Flag>>();
    let (send_result, result) = mpsc::channel();
    let mut task = Task::new().with_drop_wait(LONG);
    let first = move |token: &CancelToken| {
        let finished = token.wait_timeout(LONG)
            && waiting.recv_timeout(LONG).is_ok()
            && later
                .recv_timeout(LONG)
                .is_ok_and(|flag| flag.wait_timeout(LONG));
        let _ = send_result.send(finished);
    };
    assert_eq!(task.start(first), TaskStart::Started);
    task.cancel();
    task.earlier
        .first_mut()
        .expect("cancelled worker")
        .wait_started = Some(signal_wait);
    let (send_cancel, cancelled) = mpsc::channel();
    let last = move |token: &CancelToken| {
        let _ = send_cancel.send(token.wait_timeout(LONG));
    };
    assert_eq!(task.start(last), TaskStart::Started);
    send_flag
        .send(task.pending.as_ref().unwrap().end_flag())
        .unwrap();

    drop(task);

    assert_eq!(cancelled.try_recv(), Ok(true));
    assert_eq!(result.try_recv(), Ok(true));
}
