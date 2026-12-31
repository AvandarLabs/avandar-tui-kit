//! Background work for terminal apps, on plain threads.

#![cfg_attr(docsrs, feature(doc_cfg))]

pub mod cancel;
pub mod debounce;
pub mod error;
pub mod input_queue;
pub mod jobs;
pub mod last_good;
mod slot;
pub mod task;
pub mod watch;
mod worker;

pub use cancel::CancelToken;
pub use debounce::{DebounceOutcome, Debouncer, ValueDebounceSettings, ValueDebouncer};
pub use error::TaskError;
pub use input_queue::InputQueue;
pub use jobs::{
    JobId, JobLanes, JobMode, JobRequest, JobSettings, JobSettlement, JobStart, PendingChanges,
};
pub use last_good::LastGood;
pub use task::{Task, TaskStart, TaskStatus};
pub use watch::{LatestValue, TakeOnce, Watch, WatchSettings, WatchStatus};
