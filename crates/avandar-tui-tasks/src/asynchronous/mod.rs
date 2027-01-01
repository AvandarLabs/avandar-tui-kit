//! [`Task`](crate::Task), [`Watch`](crate::Watch) and, with the `process`
//! feature, `Process` for apps that run on tokio.
//!
//! `AsyncTask` and `AsyncWatch` run on the runtime the app already has.
//! `AsyncProcess` is driven on a thread of its own and tied to that runtime.
//! All are types of their own, so the forms on threads know nothing of a
//! runtime.
//!
//! An aborted future is dropped at its next pause. One that never pauses
//! cannot be aborted.

#[cfg(feature = "process")]
mod process;
mod task;
#[cfg(test)]
mod testing;
mod watch;

use std::{future::poll_fn, task::Poll};

#[cfg(feature = "process")]
pub use process::AsyncProcess;
pub use task::AsyncTask;
pub use watch::AsyncWatch;

use crate::{
    error::TaskError,
    worker::{discard, run_caught},
};

/// Runs the app's future. A panic in it becomes a value.
async fn run_future_caught<T>(work: impl Future<Output = T>) -> Result<T, TaskError> {
    let mut work = Box::pin(work);
    let result = poll_fn(|context| {
        run_caught(|| work.as_mut().poll(context))
            .map_or_else(|error| Poll::Ready(Err(error)), |poll| poll.map(Ok))
    })
    .await;
    discard(work);
    result
}
