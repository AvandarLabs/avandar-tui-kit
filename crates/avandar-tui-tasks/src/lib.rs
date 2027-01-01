//! Background work for terminal apps, on plain threads.
//!
//! The app owns its event loop. It starts work, goes on drawing, and on each
//! pass of the loop collects what is there. Nothing it calls on that path
//! waits for background work, and every way work can end arrives as a value.
//!
//! | To | Use |
//! | --- | --- |
//! | Run one check or read at a time, and cancel it | [`Task`] |
//! | Keep showing the last good reading while a new one is on its way | [`LastGood`] |
//! | Keep a value fresh on a thread | [`Watch`], read through [`LatestValue`] |
//! | Hand a request from one thread to another, once | [`TakeOnce`] |
//! | Act after events go quiet, or after a value holds still | [`Debouncer`], [`ValueDebouncer`] |
//! | Queue changes that outlive their dialog, and show them early | [`JobLanes`], [`PendingChanges`] |
//! | Keep what was typed before its question is ready | [`InputQueue`] |
//!
//! # What holds everywhere
//!
//! - Reading a result never waits.
//! - A cancel never joins the task's worker. A drop's configured wait applies
//!   to the workers that its owner started itself.
//! - A value dropped on the calling thread, including a result that is ready
//!   and not collected, runs its destructor there. Such a destructor must not
//!   block, or the caller waits for it, outside every configured wait.
//! - Time is an argument, except in parts whose job is a thread. A part with a
//!   `next_deadline` says when it wants to be called again.
//! - Threads are named, and each part's docs say how many it starts: [`Task`]
//!   one per start, [`Watch`] one, [`JobLanes`] one per running job.
//! - Work and results are `Send + 'static`. The app's state stays on its own
//!   thread.
//! - Nothing of the app's runs under a lock.
//! - `Debug` and `Display` never show input in an [`InputQueue`], failure
//!   notes or panic messages. Typed input appears as a count, notes and panic
//!   messages as lengths. Values you hand over, such as a job's request, a
//!   task's result or a debounced value, print through their own `Debug`, and a
//!   `String` prints in full.
//!
//! # Panics in background work
//!
//! A panic becomes a [`TaskError`] or a [`WatchStatus`] after the panic hook
//! has run, on the thread that panicked. A hook that gives the terminal back
//! must therefore do so only for the thread that owns the terminal. In a build
//! with `panic = "abort"` a panic ends the app, as it always does there. A
//! second panic while the first is still unwinding ends it in any build.

#![cfg_attr(docsrs, feature(doc_cfg))]

/// Compiles the README's example.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;

#[cfg(feature = "tokio")]
pub mod asynchronous;
pub mod cancel;
pub mod debounce;
pub mod error;
pub mod input_queue;
pub mod jobs;
pub mod last_good;
#[cfg(feature = "process")]
pub mod process;
mod slot;
pub mod task;
pub mod watch;
mod worker;

#[cfg(all(feature = "tokio", feature = "process"))]
pub use asynchronous::AsyncProcess;
#[cfg(feature = "tokio")]
pub use asynchronous::{AsyncTask, AsyncWatch};
pub use cancel::CancelToken;
pub use debounce::{DebounceOutcome, Debouncer, ValueDebounceSettings, ValueDebouncer};
pub use error::TaskError;
pub use input_queue::InputQueue;
pub use jobs::{
    JobId, JobLanes, JobMode, JobRequest, JobSettings, JobSettlement, JobStart, PendingChanges,
};
pub use last_good::LastGood;
#[cfg(feature = "process")]
pub use process::{
    OutputOverflow, Process, ProcessError, ProcessInput, ProcessLine, ProcessOutput, ProcessReport,
    ProcessSettings, ProcessStatus, ProcessStream, ProcessesLeft, StreamMode, run_process,
};
pub use task::{Task, TaskStart, TaskStatus};
pub use watch::{LatestValue, TakeOnce, Watch, WatchSettings, WatchStatus};
