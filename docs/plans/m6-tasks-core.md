# `m6-tasks-core` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** A new crate, `avandar-tui-tasks`, with everything a terminal app needs
for background work except child processes and the async forms.

**Architecture:** Two private modules carry the risk: `slot.rs` hands a value
between threads without running any of the app's code under the lock, and
`worker.rs` starts a named thread whose panic becomes a value. The public parts
are thin types over those two, or plain state machines that take the time as an
argument.

**Tech Stack:** Rust 1.88, edition 2024, the standard library. No dependency.

**Repository:** `AvandarLabs/avandar-tui-kit`, from `main`.

**Specs:** [roadmap, M6](../specs/roadmap.md#m6-avandar-tui-tasks) and the tasks
spec: [rules for every part](../specs/avandar-tui-tasks.md#rules-for-every-part),
[cancelling and errors](../specs/avandar-tui-tasks.md#cancelling-and-errors),
[`task`](../specs/avandar-tui-tasks.md#task),
[`last_good`](../specs/avandar-tui-tasks.md#last_good),
[`watch`](../specs/avandar-tui-tasks.md#watch),
[`debounce`](../specs/avandar-tui-tasks.md#debounce),
[`jobs`](../specs/avandar-tui-tasks.md#jobs),
[`input_queue`](../specs/avandar-tui-tasks.md#input_queue),
[test plan](../specs/avandar-tui-tasks.md#test-plan).

---

## Before you start

Use the [toolkit checks](README.md#toolkit-checks) in the prepared worktree.
Confirm that `m2-publish-ready` has landed and the crate directory is absent:

```sh
test ! -e docs/plans/m2-publish-ready.md
test ! -e crates/avandar-tui-tasks
grep -Fc '[package.metadata.docs.rs]' crates/ratatui-mouse/Cargo.toml
cargo test --workspace --all-features
```

Expected: both path checks succeed, the count is 1 and every existing test
passes. The first build of the new crate belongs to Task 1.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| Every crate has `[package.metadata.docs.rs]` with `all-features` and `--cfg docsrs`, and its `lib.rs` has `#![cfg_attr(docsrs, feature(doc_cfg))]` | `grep -A2 docs.rs crates/ratatui-mouse/Cargo.toml; grep docsrs crates/ratatui-mouse/src/lib.rs` | Copy what `ratatui-mouse` has now into the manifest and `lib.rs` of Task 1 |
| The feature matrix includes a crate with `publish = false` | `cargo test --workspace --test windows_runner_cli check_features_covers_every_crate_under_crates_published_or_not` passes on macOS before and after the test move. The Finish log includes both the no-default and all-feature rows for `avandar-tui-tasks`. | Stop if the matrix misses the crate. A manual check alone would leave CI without coverage. |
| `docs/architecture.md` lists the crates and the docs pages in one tree, and has the heading "Public READMEs and crate docs" | `grep -n 'the umbrella crate: re-exports\|terminals.md  \|^## Public READMEs' docs/architecture.md` prints three lines | Put the rows and the section of Finish in the same places by hand |

## Interfaces

### Consumes

The standard library.

### Produces

Every type is also re-exported from the crate root. `#[must_use]` attributes
are left out here.

`cancel` and `error`:

```rust
#[derive(Debug, Clone, Default)]
pub struct CancelToken { /* private */ }

impl CancelToken {
    pub fn new() -> Self;
    pub fn cancel(&self);
    pub fn is_cancelled(&self) -> bool;
    pub fn wait_timeout(&self, duration: Duration) -> bool;
}

#[non_exhaustive]
pub enum TaskError {
    Start { source: std::io::Error },
    Panicked { message: Option<String> },
    Cancelled,
    NoRuntime,
}

impl Debug for TaskError;   // the length of a panic's message, not the message
impl Display for TaskError; // the same
impl std::error::Error for TaskError; // source() is the io::Error of `Start`
```

`task`:

```rust
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskStart {
    Started,
    AlreadyPending,
}

#[must_use]
#[non_exhaustive]
#[derive(Debug)]
pub enum TaskStatus<T> {
    Idle,
    Pending,
    Finished(T),
    Failed(TaskError),
}

pub struct Task<T> { /* private */ }

impl<T: Send + 'static> Task<T> {
    pub const fn new() -> Self;
    pub const fn with_drop_wait(self, drop_wait: Duration) -> Self;
    pub fn start(
        &mut self,
        work: impl FnOnce(&CancelToken) -> T + Send + 'static,
    ) -> TaskStart;
    pub fn collect(&mut self) -> TaskStatus<T>;
    pub fn is_pending(&self) -> bool;
    pub fn cancel(&mut self);
}

impl<T> Drop for Task<T>;  // cancels, then waits within the drop wait
impl<T> Debug for Task<T>; // whether work is pending
```

`is_pending` is a `const fn` in the code, because the workspace's lints ask for
it. Nothing changes for a caller.

`last_good`:

```rust
#[derive(Clone, PartialEq, Eq)]
pub struct LastGood<T> { /* private */ }

impl<T> LastGood<T> {
    pub const fn new() -> Self;
    pub const fn get(&self) -> Option<&T>;
    pub const fn get_mut(&mut self) -> Option<&mut T>;
    pub const fn is_refreshing(&self) -> bool;
    pub fn failure(&self) -> Option<&str>;
    pub const fn start_refresh(&mut self);
    pub const fn cancel_refresh(&mut self);
    pub fn record_success(&mut self, value: T);
    pub fn record_failure(&mut self, message: impl Into<String>);
}

impl<T: Debug> Debug for LastGood<T>; // the note as a length
```

`watch`:

```rust
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchSettings {
    pub interval: Duration,
    pub stop_wait: Duration,
}

impl Default for WatchSettings { /* the defaults above */ }

#[non_exhaustive]
#[derive(Clone, PartialEq, Eq)]
pub enum WatchStatus {
    Running,
    Stopped,
    Panicked { message: Option<String> },
}

impl Debug for WatchStatus; // the length of a panic's message

pub struct Watch<T> { /* private */ }

impl<T: Send + Sync + 'static> Watch<T> {
    pub fn start(
        settings: WatchSettings,
        initial: Option<T>,
        compute: impl FnMut(&CancelToken) -> Option<T> + Send + 'static,
    ) -> Result<Self, TaskError>;
    pub fn latest(&self) -> Option<Arc<T>>;
    pub fn reader(&self) -> LatestValue<T>;
    pub fn status(&self) -> WatchStatus;
    pub fn stop(&mut self) -> bool;
}

impl<T> Drop for Watch<T>;  // stop()
impl<T> Debug for Watch<T>; // its status

pub struct LatestValue<T> { /* private */ }

impl<T> LatestValue<T> {
    pub fn new(value: Option<T>) -> Self;
    pub fn latest(&self) -> Option<Arc<T>>;
    pub fn publish(&self, value: T);
}

impl<T> Clone for LatestValue<T>; // no bound on T
impl<T> Default for LatestValue<T>; // empty
impl<T> Debug for LatestValue<T>; // whether it holds a value

pub struct TakeOnce<T> { /* private */ }

impl<T> TakeOnce<T> {
    pub fn new() -> Self;
    pub fn put(&self, request: T) -> Option<T>;
    pub fn take(&self) -> Option<T>;
    pub fn is_waiting(&self) -> bool;
}

impl<T> TakeOnce<Vec<T>> {
    pub fn append(&self, items: Vec<T>);
}

impl<T> Clone for TakeOnce<T>;
impl<T> Default for TakeOnce<T>;
impl<T> Debug for TakeOnce<T>; // whether a request is waiting
```

`debounce`:

```rust
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DebounceOutcome {
    Ignored,
    Settled,
}

#[derive(Debug, Clone)]
pub struct Debouncer { /* private */ }

impl Debouncer {
    pub const fn new(window: Duration) -> Self;
    pub fn record_event(&mut self, now: Instant);
    pub const fn next_deadline(&self) -> Option<Instant>;
    pub fn tick(&mut self, now: Instant) -> DebounceOutcome;
}

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueDebounceSettings {
    pub window: Duration,
    pub retry_delay: Duration,
}

impl Default for ValueDebounceSettings { /* the defaults above */ }

#[derive(Debug, Clone)]
pub struct ValueDebouncer<T> { /* private */ }

impl<T: Clone + PartialEq> ValueDebouncer<T> {
    pub const fn new(settings: ValueDebounceSettings) -> Self;
    pub fn observe(&mut self, value: &T, now: Instant);
    pub fn settled_value(&self, now: Instant) -> Option<&T>;
    pub fn is_due(&self, now: Instant) -> bool;
    pub fn record_attempt(&mut self, now: Instant, has_succeeded: bool);
    pub fn next_deadline(&self) -> Option<Instant>;
}
```

`jobs`:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct JobId(/* private */);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobMode {
    Run,
    Reconcile,
}

#[derive(Debug, Clone)]
pub struct JobRequest<L, K, R> { /* private */ }

impl<L, K, R> JobRequest<L, K, R> {
    pub const fn new(lane: L, work: R) -> Self;
    pub fn with_target(self, target: K) -> Self;
    pub const fn holding_quit(self) -> Self;
}

#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobStart {
    Accepted(JobId),
    DuplicateTarget(JobId),
}

#[derive(Debug)]
pub struct JobSettlement<S> {
    pub id: JobId,
    pub result: Result<S, TaskError>,
    pub is_reconciled: bool,
}

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobSettings {
    pub drop_wait: Duration,
}

impl Default for JobSettings { /* the defaults above */ }

pub struct JobLanes<L, K, R, S> { /* private */ }

impl<L, K, R, S> JobLanes<L, K, R, S>
where
    L: Ord + Clone,
    K: PartialEq,
    R: Clone + Send + 'static,
    S: Send + 'static,
{
    pub fn new(
        settings: JobSettings,
        worker: impl Fn(R, JobMode) -> S + Send + Sync + 'static,
    ) -> Self;
    pub fn start(&mut self, request: JobRequest<L, K, R>) -> JobStart;
    pub fn collect(&mut self) -> Option<JobSettlement<S>>;
    pub fn num_unsettled(&self) -> usize;
    pub fn num_holding_quit(&self) -> usize;
}

impl<L, K, R, S> Debug for JobLanes<L, K, R, S>; // the two counts


#[derive(Debug, Clone)]
pub struct PendingChanges<C> { /* private */ }

impl<C> PendingChanges<C> {
    pub const fn new() -> Self;
    pub fn insert(&mut self, id: JobId, change: C);
    pub fn confirm(&mut self, id: JobId);
    pub fn roll_back(&mut self, id: JobId);
    pub fn mark_uncertain(&mut self, id: JobId);
    pub fn observe_reload(&mut self);
    pub fn observe_snapshot(&mut self, through: JobId);
    pub fn apply_to<D>(&self, data: D, apply: impl FnMut(D, &C) -> D) -> D;
    pub fn is_empty(&self) -> bool;
}
```

`input_queue`:

```rust
#[derive(Clone)]
pub struct InputQueue<I, F> { /* private */ }

impl<I, F> InputQueue<I, F> {
    pub const fn new() -> Self;
    pub fn show(&mut self, frame: F);
    pub fn push(&mut self, input: I);
    pub fn take(&mut self) -> Option<I>;
    pub const fn frame(&self) -> Option<&F>;
    pub const fn is_waiting(&self) -> bool;
    pub fn has_input(&self) -> bool;
}

impl<I, F> Debug for InputQueue<I, F>; // how many inputs wait, never what was typed
```

`LastGood`, `Task`, `PendingChanges` and `InputQueue` also have `Default`, which
is `new()`.

For `m6-tasks-process`, inside the crate: `worker::{Worker, Run, run_caught,
discard, wait_for_all}`, `slot::Slot`, `cancel::Flag`, and
`worker::refusal::script`, with which a test makes chosen thread starts fail.

## Files

Paths are under `crates/avandar-tui-tasks/` unless they start with `docs/`.

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `Cargo.toml` | Create | The manifest, with `publish = false` |
| `README.md` | Create | What the crate is for, with an example that is compiled |
| `src/lib.rs` | Create | Modules, re-exports, crate docs |
| `src/cancel.rs` | Create | `CancelToken`, and the private flag under it |
| `src/error.rs` | Create | `TaskError` |
| `src/slot.rs` | Create | Private: a value behind a lock |
| `src/worker.rs` | Create | Private: a named thread, its token, its end, and how a panic becomes a value |
| `src/task.rs` | Create | `Task`, `TaskStart`, `TaskStatus` |
| `src/last_good.rs` | Create | `LastGood` |
| `src/watch/mod.rs` | Create | `Watch`, `WatchSettings`, `WatchStatus` |
| `src/watch/latest.rs`, `src/watch/take_once.rs` | Create | `LatestValue` and `TakeOnce` |
| `src/debounce/mod.rs`, `src/debounce/value.rs` | Create | `Debouncer` and `ValueDebouncer` |
| `src/jobs/mod.rs` | Create | `JobLanes` |
| `src/jobs/request.rs`, `src/jobs/lane.rs`, `src/jobs/pending.rs`, `src/jobs/tests.rs` | Create | Ids, requests and settlements; one queue; `PendingChanges`; the tests of the lanes |
| `src/input_queue.rs` | Create | `InputQueue` |
| `tests/private_text.rs`, `tests/settings.rs`, `tests/send_sync.rs` | Create | What only shows from outside the crate |
| `docs/tasks.md` | Create | Which part for what, and the rules they share |
| `docs/architecture.md` | Change | Two rows in the tree and a section |

The root manifest already includes `crates/*`. The first build adds this
crate's entry to the workspace `Cargo.lock`.

## Rules for this slice

- The code style is in [the Rust rules](../rules/rust.md) and
  [the TUI rules](../rules/tui.md).
- The crate stays `publish = false`, out of the umbrella, and out of the crate
  table in the root `README.md`. `m6-tasks-process` changes all three.
- **No test sleeps.** Threads meet through channels and tokens. `LONG` is a
  minute and only ever means that a test has failed.
- **Unit tests live in the file they test.** The first step of a task creates a
  file with its docs and its tests, and a later step puts the code above them.
- Other slices may add rows to `docs/architecture.md` at the same time. Keep
  both sets.

## Tasks

In the lists of files, `src/` and `tests/` are those of
`crates/avandar-tui-tasks/`.

### Task 1: The crate, `CancelToken` and `TaskError`

**Files:**

- Create: `crates/avandar-tui-tasks/Cargo.toml`, `src/lib.rs`,
  `src/cancel.rs`, `src/error.rs`, `tests/private_text.rs`
- Change: `Cargo.lock`, by the first build

- [ ] **Step 1: Write the manifest, the root module and the failing tests**

Create `crates/avandar-tui-tasks/Cargo.toml`:

```toml
[package]
name = "avandar-tui-tasks"
description = "Background work for terminal apps: cancellable tasks, watchers, debouncers and job lanes."
readme = "README.md"
keywords = ["tui", "terminal", "background", "task", "thread"]
categories = ["command-line-interface", "concurrency"]
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true
repository.workspace = true
homepage.workspace = true
authors.workspace = true
# Not a complete capability yet: child processes and the async forms are
# missing. Nothing takes this crate from a registry until they are here.
publish = false

[package.metadata.docs.rs]
all-features = true
rustdoc-args = ["--cfg", "docsrs"]

[features]
default = []

[lints]
workspace = true
```

Create `crates/avandar-tui-tasks/src/lib.rs`:

```rust
//! Background work for terminal apps, on plain threads.

#![cfg_attr(docsrs, feature(doc_cfg))]

pub mod cancel;
pub mod error;

pub use cancel::CancelToken;
pub use error::TaskError;
```

Create `crates/avandar-tui-tasks/src/cancel.rs`:

```rust
//! A request to stop, which background work can look at and wait on.

#[cfg(test)]
mod tests {
    use std::thread;

    use super::*;

    const LONG: Duration = Duration::from_secs(60);

    #[test]
    fn clones_share_one_request() {
        let token = CancelToken::new();
        let clone = token.clone();
        assert!(!clone.is_cancelled());

        token.cancel();

        assert!(clone.is_cancelled());
    }

    #[test]
    fn a_wait_ends_when_another_thread_cancels() {
        let token = CancelToken::new();
        let waiting = token.clone();
        let waiter = thread::spawn(move || waiting.wait_timeout(LONG));

        token.cancel();

        assert!(waiter.join().unwrap());
    }

    #[test]
    fn a_cancelled_token_does_not_wait() {
        let token = CancelToken::new();
        token.cancel();

        assert!(token.wait_timeout(Duration::MAX));
    }

    #[test]
    fn a_wait_that_runs_out_says_nobody_cancelled() {
        assert!(!CancelToken::new().wait_timeout(Duration::ZERO));
    }
}
```

Create `crates/avandar-tui-tasks/src/error.rs`:

```rust
//! Why background work gave no result.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_is_described_by_the_length_of_its_message() {
        let error = TaskError::Panicked {
            message: Some("private words".to_owned()),
        };

        assert_eq!(
            error.to_string(),
            "Background work panicked with a message of 13 bytes"
        );
        assert_eq!(
            format!("{error:?}"),
            "Panicked { message_length: Some(13) }"
        );
        assert!(error.source().is_none());
    }

    #[test]
    fn a_thread_that_would_not_start_keeps_its_cause() {
        let error = TaskError::Start {
            source: io::Error::other("no room"),
        };

        assert_eq!(
            error.to_string(),
            "Could not start a background thread: no room"
        );
        assert_eq!(error.source().unwrap().to_string(), "no room");
    }
}
```

Create `crates/avandar-tui-tasks/tests/private_text.rs`:

```rust
//! Nothing this crate prints holds text that came from somewhere else.

use std::{error::Error, fmt::Debug};

use avandar_tui_tasks::TaskError;

const MARKER: &str = "private words";

fn assert_silent(value: &impl Debug) {
    let shown = format!("{value:?} {value:#?}");
    assert!(!shown.contains(MARKER), "{shown}");
}

fn create_panic() -> TaskError {
    TaskError::Panicked {
        message: Some(MARKER.to_owned()),
    }
}

#[test]
fn errors_do_not_quote_a_panic() {
    let error = create_panic();

    assert_silent(&error);
    assert!(!error.to_string().contains(MARKER));
    assert!(error.source().is_none());
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-tasks`

Expected: FAIL, does not compile: "unresolved import `cancel::CancelToken`" and
"unresolved import `error::TaskError`".

- [ ] **Step 3: Write both modules**

`Flag` is what a token and, from Task 2 on, the end of a thread have in common.

In `crates/avandar-tui-tasks/src/cancel.rs`, after:

```rust
//! A request to stop, which background work can look at and wait on.
```

add:

```rust

use std::{
    fmt,
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

/// Something that happens once and that threads can wait for.
#[derive(Default)]
pub(crate) struct Flag {
    is_set: Mutex<bool>,
    changed: Condvar,
}

impl Flag {
    /// Sets the flag and wakes every thread that waits for it.
    pub(crate) fn set(&self) {
        *self.lock() = true;
        self.changed.notify_all();
    }

    /// Whether the flag was set.
    pub(crate) fn is_set(&self) -> bool {
        *self.lock()
    }

    /// Waits until the flag is set, for at most `duration`. Returns whether it
    /// is set.
    pub(crate) fn wait_timeout(&self, duration: Duration) -> bool {
        let (is_set, _) = self
            .changed
            .wait_timeout_while(self.lock(), duration, |is_set| !*is_set)
            .unwrap_or_else(PoisonError::into_inner);
        *is_set
    }

    fn lock(&self) -> MutexGuard<'_, bool> {
        self.is_set.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl fmt::Debug for Flag {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Flag")
            .field("is_set", &self.is_set())
            .finish()
    }
}

/// A request to stop, shared between the owner of some work and the work.
///
/// Clones share one request. It cannot be taken back: new work gets a new
/// token.
#[derive(Debug, Clone, Default)]
pub struct CancelToken {
    request: Arc<Flag>,
}

impl CancelToken {
    /// A token nobody has cancelled.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Asks the work to stop and wakes anything in [`Self::wait_timeout`].
    pub fn cancel(&self) {
        self.request.set();
    }

    /// Whether the work was asked to stop.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.request.is_set()
    }

    /// Waits for `duration`, or until cancelled. Returns whether the token is
    /// cancelled. Use it in place of a sleep inside background work.
    #[must_use]
    pub fn wait_timeout(&self, duration: Duration) -> bool {
        self.request.wait_timeout(duration)
    }
}
```

In `crates/avandar-tui-tasks/src/error.rs`, after:

```rust
//! Why background work gave no result.
```

add:

```rust

use std::{error::Error, fmt, io};

/// Why background work gave no result.
#[non_exhaustive]
pub enum TaskError {
    /// The system would not start a thread.
    Start {
        /// What the system said.
        source: io::Error,
    },
    /// The work panicked. The message is there when the panic carried text.
    ///
    /// It can quote whatever the work was doing, so neither `Debug` nor
    /// `Display` shows it.
    Panicked {
        /// The panic's own text.
        message: Option<String>,
    },
    /// The runtime dropped the work before it finished.
    Cancelled,
    /// An async form was started outside a tokio runtime.
    NoRuntime,
}

impl fmt::Debug for TaskError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Start { source } => formatter
                .debug_struct("Start")
                .field("source", source)
                .finish(),
            Self::Panicked { message } => formatter
                .debug_struct("Panicked")
                .field("message_length", &message.as_ref().map(String::len))
                .finish(),
            Self::Cancelled => formatter.write_str("Cancelled"),
            Self::NoRuntime => formatter.write_str("NoRuntime"),
        }
    }
}

impl fmt::Display for TaskError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Start { source } => {
                write!(formatter, "Could not start a background thread: {source}")
            }
            Self::Panicked {
                message: Some(message),
            } => write!(
                formatter,
                "Background work panicked with a message of {} bytes",
                message.len()
            ),
            Self::Panicked { message: None } => {
                formatter.write_str("Background work panicked without a message")
            }
            Self::Cancelled => {
                formatter.write_str("The runtime dropped background work before it finished")
            }
            Self::NoRuntime => {
                formatter.write_str("Background work was started outside a tokio runtime")
            }
        }
    }
}

impl Error for TaskError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Start { source } => Some(source),
            Self::Panicked { .. } | Self::Cancelled | Self::NoRuntime => None,
        }
    }
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-tasks`

Expected: PASS, 6 tests in the crate and 1 in `private_text`.

- [ ] **Step 5: Commit**

The build added the crate to `Cargo.lock`. Read that diff: one entry, no
dependencies.

```sh
git add Cargo.lock crates/avandar-tui-tasks
git commit -m "feat(tasks): add the crate with a cancel token and a typed error"
```

### Task 2: `Task`, and the thread under it

**Files:**

- Create: `src/slot.rs`, `src/worker.rs`, `src/task.rs`, `tests/send_sync.rs`
- Change: `src/lib.rs`, `tests/private_text.rs`

- [ ] **Step 1: Write the failing tests**

Several values here have destructors that panic. A result nobody collects is
dropped by whichever side lets go of it last, so both sides have to survive it.

In `crates/avandar-tui-tasks/src/lib.rs`, after:

```rust
pub mod error;
```

add:

```rust
mod slot;
pub mod task;
mod worker;
```

In `crates/avandar-tui-tasks/src/lib.rs`, after:

```rust
pub use error::TaskError;
```

add:

```rust
pub use task::{Task, TaskStart, TaskStatus};
```

Create `crates/avandar-tui-tasks/src/slot.rs`:

```rust
//! One value behind a lock.
//!
//! Under the lock a value is only moved in or out. What a call replaces is
//! handed back, so the app's destructor runs after the lock is free. A lock is
//! therefore never poisoned halfway through a change, and a poisoned one is
//! simply used again.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_replaced_and_taken_once() {
        let slot = Slot::new(None);
        assert_eq!(slot.put(1), None);
        assert_eq!(slot.put(2), Some(1));

        assert_eq!(slot.take(), Some(2));
        assert_eq!(slot.take(), None);
    }
}
```

Create `crates/avandar-tui-tasks/src/worker.rs`:

```rust
//! A named thread, the token that asks it to stop, and a flag that says it has
//! ended. Also how a panic in the app's code becomes a value.

#[cfg(test)]
mod tests {
    use std::{panic::panic_any, sync::mpsc};

    use super::*;

    const LONG: Duration = Duration::from_secs(60);

    /// A value whose destructor panics.
    struct Bomb;

    impl Drop for Bomb {
        fn drop(&mut self) {
            panic!("dropped");
        }
    }

    fn message_of(work: impl FnOnce()) -> Option<String> {
        match run_caught(work) {
            Err(TaskError::Panicked { message }) => message,
            other => panic!("expected a panic, got {other:?}"),
        }
    }

    #[test]
    fn a_panic_becomes_its_message() {
        assert_eq!(message_of(|| panic!("text")).as_deref(), Some("text"));
        let number = 7;
        assert_eq!(
            message_of(|| panic!("number {number}")).as_deref(),
            Some("number 7")
        );
        assert_eq!(message_of(|| panic_any(7)), None);
    }

    #[test]
    fn a_panic_that_carries_a_bomb_is_a_panic_without_a_message() {
        assert_eq!(message_of(|| panic_any(Bomb)), None);
        discard(Bomb);
    }

    #[test]
    fn a_thread_has_a_name_and_says_when_it_ended() {
        let (send, receive) = mpsc::channel();
        let worker = Worker::start("tasks-test", move |token| {
            send.send(thread::current().name().map(str::to_owned))
                .unwrap();
            assert!(token.wait_timeout(LONG));
        })
        .unwrap();

        assert_eq!(receive.recv().unwrap().as_deref(), Some("tasks-test"));
        assert!(!worker.wait(Duration::ZERO));
        worker.cancel();
        assert!(worker.wait(LONG));
        assert!(worker.has_ended());
    }

    #[test]
    fn an_answer_nobody_takes_may_panic_when_it_is_dropped() {
        let (send, receive) = mpsc::channel::<()>();
        let run = Run::start("tasks-test", move |_| {
            let _ = receive.recv();
            Bomb
        });

        let worker = run.let_go().unwrap();
        drop(send);

        assert!(worker.wait(LONG));
    }

    #[test]
    fn a_thread_that_would_not_start_is_the_answer() {
        refusal::script(&[true]);
        let run = Run::start("tasks-test", |_| 1);

        assert!(run.has_ended_within(Duration::ZERO));
        assert!(matches!(
            run.take_answer(),
            Some(Err(TaskError::Start { .. }))
        ));
    }
}
```

Create `crates/avandar-tui-tasks/src/task.rs`:

```rust
//! At most one piece of background work, for a check or a read the app starts
//! now and collects later.

#[cfg(test)]
mod tests {
    use std::{
        panic::panic_any,
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
            mpsc,
        },
    };

    use super::*;
    use crate::worker::refusal;

    const LONG: Duration = Duration::from_secs(60);

    fn wait_for_answer<T>(task: &Task<T>) {
        let run = task.pending.as_ref().unwrap();
        assert!(run.has_ended_within(LONG), "the work did not end");
    }

    /// Work that ends when it is cancelled and counts that it did.
    fn count_when_cancelled(num_ended: &Arc<AtomicUsize>) -> impl FnOnce(&CancelToken) + use<> {
        let num_ended = Arc::clone(num_ended);
        move |token| {
            if token.wait_timeout(LONG) {
                num_ended.fetch_add(1, Ordering::SeqCst);
            }
        }
    }

    #[test]
    fn work_starts_once_and_its_result_is_returned_once() {
        let (send, receive) = mpsc::channel();
        let mut task = Task::new();
        assert!(matches!(task.collect(), TaskStatus::Idle));

        assert_eq!(
            task.start(move |_| receive.recv().unwrap()),
            TaskStart::Started
        );
        assert!(matches!(task.collect(), TaskStatus::Pending));
        assert!(task.is_pending());
        assert_eq!(task.start(|_| 0), TaskStart::AlreadyPending);

        send.send(7).unwrap();
        wait_for_answer(&task);
        assert_eq!(task.start(|_| 0), TaskStart::AlreadyPending);
        assert!(matches!(task.collect(), TaskStatus::Finished(7)));
        assert!(matches!(task.collect(), TaskStatus::Idle));
        assert!(!task.is_pending());
    }

    #[test]
    fn a_cancelled_answer_is_never_taken_for_a_new_one() {
        let mut task = Task::new();
        // The first answer is there already, the second is still to come.
        assert_eq!(task.start(|_| "old, ready"), TaskStart::Started);
        wait_for_answer(&task);
        task.cancel();
        assert!(matches!(task.collect(), TaskStatus::Idle));

        let (send, receive) = mpsc::channel::<()>();
        let work = move |_: &CancelToken| {
            let _ = receive.recv();
            "old, late"
        };
        assert_eq!(task.start(work), TaskStart::Started);
        task.cancel();

        assert_eq!(task.start(|_| "new"), TaskStart::Started);
        drop(send);
        wait_for_answer(&task);
        assert!(task.earlier.iter().all(|worker| worker.wait(LONG)));

        assert!(matches!(task.collect(), TaskStatus::Finished("new")));
        assert!(matches!(task.collect(), TaskStatus::Idle));
    }

    #[test]
    fn a_panic_is_a_failure_with_the_message_it_had() {
        let number = 7;
        let mut task = Task::new();
        for (kind, expected) in [("text", Some("text")), ("made", Some("7")), ("other", None)] {
            let work = move |_: &CancelToken| match kind {
                "text" => panic!("text"),
                "made" => panic!("{number}"),
                _ => panic_any(1),
            };
            assert_eq!(task.start(work), TaskStart::Started);
            wait_for_answer(&task);

            let TaskStatus::Failed(TaskError::Panicked { message }) = task.collect() else {
                panic!("a panic has to be reported");
            };
            assert_eq!(message.as_deref(), expected);
            assert!(!task.is_pending());
        }
    }

    #[test]
    fn a_thread_that_would_not_start_is_reported_once() {
        refusal::script(&[true]);
        let mut task = Task::new();

        assert_eq!(task.start(|_| 1), TaskStart::Started);

        assert!(matches!(
            task.collect(),
            TaskStatus::Failed(TaskError::Start { .. })
        ));
        assert!(matches!(task.collect(), TaskStatus::Idle));
    }

    #[test]
    fn a_drop_waits_for_all_work_that_notices() {
        let num_ended = Arc::new(AtomicUsize::new(0));
        let mut task = Task::new().with_drop_wait(LONG);
        for _ in 0..3 {
            task.cancel();
            assert_eq!(
                task.start(count_when_cancelled(&num_ended)),
                TaskStart::Started
            );
        }

        drop(task);

        assert_eq!(num_ended.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn a_drop_gives_up_on_work_that_does_not_notice() {
        let (send, receive) = mpsc::channel::<()>();
        let (say_ended, has_ended) = mpsc::channel();
        let mut task = Task::new().with_drop_wait(Duration::from_millis(1));
        let work = move |_: &CancelToken| {
            let _ = receive.recv();
            say_ended.send(()).unwrap();
        };
        assert_eq!(task.start(work), TaskStart::Started);

        drop(task);

        assert!(has_ended.try_recv().is_err());
        drop(send);
        has_ended.recv().unwrap();
    }

    #[test]
    fn a_result_nobody_takes_may_panic_when_it_is_dropped() {
        struct Bomb;
        impl Drop for Bomb {
            fn drop(&mut self) {
                panic!("dropped");
            }
        }
        let mut task = Task::new();
        assert_eq!(task.start(|_| Bomb), TaskStart::Started);
        wait_for_answer(&task);

        task.cancel();

        assert!(!task.is_pending());
    }

    #[test]
    fn debug_shows_only_whether_work_is_pending() {
        assert_eq!(
            format!("{:?}", Task::<String>::new()),
            "Task { is_pending: false, .. }"
        );
    }
}
```

In `crates/avandar-tui-tasks/tests/private_text.rs`, replace:

```rust
use avandar_tui_tasks::TaskError;
```

with:

```rust
use avandar_tui_tasks::{Task, TaskError, TaskStart, TaskStatus};
```

In `crates/avandar-tui-tasks/tests/private_text.rs`, after:

```rust
    assert!(error.source().is_none());
}
```

add:

```rust

#[test]
fn tasks_do_not_show_results_or_panics() {
    let mut task = Task::new();
    assert_eq!(task.start(|_| MARKER), TaskStart::Started);

    assert_silent(&task);
    assert_silent(&TaskStatus::<()>::Failed(create_panic()));
}
```

Create `crates/avandar-tui-tasks/tests/send_sync.rs`:

```rust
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
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-tasks`

Expected: FAIL, does not compile: "unresolved imports `task::Task`,
`task::TaskStart`, `task::TaskStatus`".

- [ ] **Step 3: Write the slot, the worker and the task**

The standard library ends the whole program when a thread's result panics while
it is dropped. That is why a `Worker` never returns a value from its thread and
catches everything, also what is dropped there.

`refusal` exists only in tests. It makes the next thread starts of the calling
test fail, which no operating system does on request.

In `crates/avandar-tui-tasks/src/slot.rs`, after:

```rust
//! simply used again.
```

add:

```rust

use std::sync::{Mutex, MutexGuard, PoisonError};

/// A value that one thread leaves and another takes.
pub struct Slot<T>(Mutex<Option<T>>);

impl<T> Slot<T> {
    /// A slot that holds `value`.
    pub const fn new(value: Option<T>) -> Self {
        Self(Mutex::new(value))
    }

    /// Leaves `value` and returns the one it replaced.
    pub fn put(&self, value: T) -> Option<T> {
        self.lock().replace(value)
    }

    /// Takes the value, leaving the slot empty.
    pub fn take(&self) -> Option<T> {
        self.lock().take()
    }

    fn lock(&self) -> MutexGuard<'_, Option<T>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
```

In `crates/avandar-tui-tasks/src/worker.rs`, after:

```rust
//! ended. Also how a panic in the app's code becomes a value.
```

add:

```rust

use std::{
    any::Any,
    io, mem,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use crate::{
    cancel::{CancelToken, Flag},
    error::TaskError,
    slot::Slot,
};

/// Runs the app's code. A panic in it becomes a value.
///
/// Whatever the code was changing is not looked at again after a panic, which
/// is why unwinding through it is safe here.
pub fn run_caught<T>(work: impl FnOnce() -> T) -> Result<T, TaskError> {
    catch_unwind(AssertUnwindSafe(work)).map_err(|payload| TaskError::Panicked {
        message: payload_to_message(payload),
    })
}

/// Drops a value whose destructor is the app's and may panic.
pub fn discard<T>(value: T) {
    drop(run_caught(move || drop(value)));
}

fn payload_to_message(payload: Box<dyn Any + Send>) -> Option<String> {
    let payload = match payload.downcast::<String>() {
        Ok(message) => return Some(*message),
        Err(payload) => payload,
    };
    match payload.downcast::<&'static str>() {
        Ok(message) => Some((*message).to_owned()),
        Err(payload) => {
            // A panic can carry any value, so its destructor can panic too.
            // The second payload is leaked: dropping it could go on forever.
            if let Err(second) = catch_unwind(AssertUnwindSafe(|| drop(payload))) {
                mem::forget(second);
            }
            None
        }
    }
}

/// Sets the flag on every way out of the thread.
struct SetOnDrop(Arc<Flag>);

impl Drop for SetOnDrop {
    fn drop(&mut self) {
        self.0.set();
    }
}

/// A thread of this crate. Dropping it leaves the thread alone.
pub struct Worker {
    token: CancelToken,
    ended: Arc<Flag>,
}

impl Worker {
    /// Starts a thread called `name` that runs `work`.
    pub fn start(name: &str, work: impl FnOnce(&CancelToken) + Send + 'static) -> io::Result<Self> {
        #[cfg(test)]
        refusal::next_start()?;
        let token = CancelToken::new();
        let ended = Arc::new(Flag::default());
        let thread_token = token.clone();
        let set_on_drop = SetOnDrop(Arc::clone(&ended));
        thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                // Declared first, so it is set after everything `work` holds
                // has been dropped.
                let _set_on_drop = set_on_drop;
                drop(run_caught(move || work(&thread_token)));
            })?;
        Ok(Self { token, ended })
    }

    /// Asks the work to stop, without waiting.
    pub fn cancel(&self) {
        self.token.cancel();
    }

    /// Whether the work and everything it held are gone.
    pub fn has_ended(&self) -> bool {
        self.ended.is_set()
    }

    /// Waits for the thread to end, for at most `limit`. Returns whether it
    /// ended.
    pub fn wait(&self, limit: Duration) -> bool {
        self.ended.wait_timeout(limit)
    }
}

/// Waits for all of `workers` to end, for at most `limit` together.
pub fn wait_for_all<'worker>(workers: impl IntoIterator<Item = &'worker Worker>, limit: Duration) {
    let started = Instant::now();
    for worker in workers {
        worker.wait(limit.saturating_sub(started.elapsed()));
    }
}

/// A thread that gives one answer.
pub struct Run<T> {
    answer: Arc<Slot<Result<T, TaskError>>>,
    /// Missing when the thread would not start. The answer says so.
    worker: Option<Worker>,
}

impl<T: Send + 'static> Run<T> {
    /// Starts `work` on a thread called `name`.
    pub fn start(name: &str, work: impl FnOnce(&CancelToken) -> T + Send + 'static) -> Self {
        let answer = Arc::new(Slot::new(None));
        let thread_answer = Arc::clone(&answer);
        let started = Worker::start(name, move |token| {
            drop(thread_answer.put(run_caught(|| work(token))));
        });
        let worker = match started {
            Ok(worker) => Some(worker),
            Err(source) => {
                drop(answer.put(Err(TaskError::Start { source })));
                None
            }
        };
        Self { answer, worker }
    }
}

impl<T> Run<T> {
    /// The answer, once.
    pub fn take_answer(&self) -> Option<Result<T, TaskError>> {
        self.answer.take()
    }

    /// Asks the work to stop, gives up its answer, and hands back the thread
    /// to wait for later.
    ///
    /// The side that lets go of an answer last drops it. That is this one when
    /// the work was faster.
    pub fn let_go(self) -> Option<Worker> {
        if let Some(worker) = &self.worker {
            worker.cancel();
        }
        discard(self.answer);
        self.worker
    }
}

#[cfg(test)]
impl<T> Run<T> {
    /// Waits for the thread to end, if there is one.
    pub fn has_ended_within(&self, limit: Duration) -> bool {
        self.worker.as_ref().is_none_or(|worker| worker.wait(limit))
    }
}

/// Lets a test say which of the next thread starts fail.
#[cfg(test)]
pub mod refusal {
    use std::{cell::RefCell, collections::VecDeque, io};

    thread_local! {
        static SCRIPT: RefCell<VecDeque<bool>> = const { RefCell::new(VecDeque::new()) };
    }

    /// The next starts from this test's thread: `true` fails one. After the
    /// last entry every start works again.
    pub fn script(is_refused: &[bool]) {
        SCRIPT.with_borrow_mut(|script| script.extend(is_refused));
    }

    /// Fails when the script says so.
    pub fn next_start() -> io::Result<()> {
        if SCRIPT.with_borrow_mut(VecDeque::pop_front) == Some(true) {
            return Err(io::Error::other("refused by the test"));
        }
        Ok(())
    }
}
```

In `crates/avandar-tui-tasks/src/task.rs`, after:

```rust
//! now and collects later.
```

add:

```rust

use std::{fmt, time::Duration};

use crate::{
    cancel::CancelToken,
    error::TaskError,
    worker::{Run, Worker, wait_for_all},
};

/// What happened to a request to start.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskStart {
    /// The work is running.
    Started,
    /// Refused: earlier work is still pending or its result was not
    /// collected.
    AlreadyPending,
}

/// What [`Task::collect`] found.
#[must_use]
#[non_exhaustive]
#[derive(Debug)]
pub enum TaskStatus<T> {
    /// Nothing was started, or the result was already collected.
    Idle,
    /// The work is still running.
    Pending,
    /// The work finished. Returned once.
    Finished(T),
    /// The work ended without a result. Returned once.
    Failed(TaskError),
}

/// One cancellable piece of work on a thread of its own.
///
/// Two runs can overlap after a [`Self::cancel`]: work that must not overlap
/// with itself belongs in a lane of [`crate::JobLanes`].
///
/// ```
/// use avandar_tui_tasks::{Task, TaskStart, TaskStatus};
///
/// let mut task = Task::new();
/// assert_eq!(task.start(|_token| 6 * 7), TaskStart::Started);
///
/// // In an app this is one pass of its loop, which never waits here.
/// let answer = loop {
///     match task.collect() {
///         TaskStatus::Pending => std::thread::yield_now(),
///         TaskStatus::Finished(answer) => break answer,
///         other => panic!("no answer: {other:?}"),
///     }
/// };
/// assert_eq!(answer, 42);
/// ```
pub struct Task<T> {
    pending: Option<Run<T>>,
    /// Threads the app asks nothing of any more, and that may still run.
    earlier: Vec<Worker>,
    drop_wait: Duration,
}

impl<T: Send + 'static> Task<T> {
    /// A task with nothing started. Dropping it waits up to 500 ms for work
    /// that was cancelled to notice.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            pending: None,
            earlier: Vec::new(),
            drop_wait: Duration::from_millis(500),
        }
    }

    /// Changes how long a drop waits.
    #[must_use]
    pub const fn with_drop_wait(mut self, drop_wait: Duration) -> Self {
        self.drop_wait = drop_wait;
        self
    }

    /// Starts `work` on a new thread, unless earlier work is pending.
    ///
    /// `work` should look at the token between steps: a thread cannot be
    /// stopped from outside. A thread that cannot start is reported by the
    /// next [`Self::collect`].
    pub fn start(&mut self, work: impl FnOnce(&CancelToken) -> T + Send + 'static) -> TaskStart {
        if self.pending.is_some() {
            return TaskStart::AlreadyPending;
        }
        self.pending = Some(Run::start("tasks-task", work));
        TaskStart::Started
    }

    /// The result, if there is one. Never waits.
    pub fn collect(&mut self) -> TaskStatus<T> {
        let Some(run) = &self.pending else {
            return TaskStatus::Idle;
        };
        let Some(answer) = run.take_answer() else {
            return TaskStatus::Pending;
        };
        self.let_go();
        match answer {
            Ok(result) => TaskStatus::Finished(result),
            Err(error) => TaskStatus::Failed(error),
        }
    }

    /// Whether work is running or its result is waiting.
    #[must_use]
    pub const fn is_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// Cancels the work and forgets its result, without waiting. New work may
    /// start at once.
    pub fn cancel(&mut self) {
        self.let_go();
    }
}

impl<T> Task<T> {
    /// Lets go of the pending work and keeps its thread for the drop.
    fn let_go(&mut self) {
        self.earlier.retain(|worker| !worker.has_ended());
        self.earlier
            .extend(self.pending.take().and_then(Run::let_go));
    }
}

impl<T: Send + 'static> Default for Task<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Drop for Task<T> {
    /// Cancels, then waits within the drop wait for every thread this task
    /// started. What is left finishes unwatched.
    fn drop(&mut self) {
        self.let_go();
        wait_for_all(&self.earlier, self.drop_wait);
    }
}

impl<T> fmt::Debug for Task<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Task")
            .field("is_pending", &self.pending.is_some())
            .finish_non_exhaustive()
    }
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-tasks`

Expected: PASS, 20 tests in the crate, 2 in `private_text`, 1 in `send_sync`, 1
in the docs. Messages about panics between them are the tests' own.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-tasks
git commit -m "feat(tasks): run one cancellable task at a time on a thread"
```

### Task 3: `LatestValue` and `TakeOnce`

**Files:**

- Create: `src/watch/mod.rs`, `src/watch/latest.rs`, `src/watch/take_once.rs`
- Change: `src/lib.rs`, `src/slot.rs`, `tests/private_text.rs`,
  `tests/send_sync.rs`

- [ ] **Step 1: Write the failing tests**

The test with two producers asks whether they are done **before** it takes, so
only a take after the last producer may find the slot empty for good.

In `crates/avandar-tui-tasks/src/lib.rs`, after:

```rust
pub mod task;
```

add:

```rust
pub mod watch;
```

In `crates/avandar-tui-tasks/src/lib.rs`, after:

```rust
pub use task::{Task, TaskStart, TaskStatus};
```

add:

```rust
pub use watch::{LatestValue, TakeOnce};
```

In `crates/avandar-tui-tasks/src/slot.rs`, after:

```rust
        let slot = Slot::new(None);
```

add:

```rust
        assert!(!slot.is_full());

```

In `crates/avandar-tui-tasks/src/slot.rs`, before:

```rust
        assert_eq!(slot.take(), Some(2));
```

add:

```rust
        assert!(slot.is_full());
```

In `crates/avandar-tui-tasks/src/slot.rs`, after:

```rust
        assert_eq!(slot.take(), None);
    }
```

add:

```rust

    #[test]
    fn a_shared_value_stays_in_the_slot() {
        let slot = Slot::new(Some(Arc::new(7)));

        assert_eq!(slot.share().as_deref(), Some(&7));
        assert!(slot.is_full());
    }

    #[test]
    fn appended_items_stand_behind_the_ones_that_wait() {
        let slot = Slot::new(None);
        slot.append(Vec::new());
        assert!(!slot.is_full());

        slot.append(vec![1, 2]);
        slot.append(vec![3]);

        assert_eq!(slot.take(), Some(vec![1, 2, 3]));
    }
```

Create `crates/avandar-tui-tasks/src/watch/mod.rs`:

```rust
//! A value computed again and again on a thread, with the latest one there to
//! read, and a slot for one-off requests between threads.

mod latest;
mod take_once;

pub use latest::LatestValue;
pub use take_once::TakeOnce;
```

Create `crates/avandar-tui-tasks/src/watch/latest.rs`:

```rust
//! A slot that always holds the newest value.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clones_see_what_one_of_them_publishes() {
        let latest = LatestValue::new(Some(1));
        let reader = latest.clone();
        assert_eq!(reader.latest().as_deref(), Some(&1));

        latest.publish(2);

        assert_eq!(reader.latest().as_deref(), Some(&2));
    }

    #[test]
    fn two_reads_without_a_change_share_one_value() {
        let latest = LatestValue::new(Some(String::from("large")));
        let first = latest.latest().unwrap();

        assert!(Arc::ptr_eq(&first, &latest.latest().unwrap()));
        latest.publish(String::from("large"));
        assert!(!Arc::ptr_eq(&first, &latest.latest().unwrap()));
    }

    #[test]
    fn an_empty_slot_has_no_value() {
        let latest = LatestValue::<i32>::default();

        assert!(latest.latest().is_none());
        assert_eq!(format!("{latest:?}"), "LatestValue { has_value: false }");
    }
}
```

Create `crates/avandar-tui-tasks/src/watch/take_once.rs`:

```rust
//! A slot for requests that one thread leaves and another takes.

#[cfg(test)]
mod tests {
    use std::{
        panic::{AssertUnwindSafe, catch_unwind},
        sync::{
            Barrier,
            mpsc::{self, TryRecvError},
        },
        thread,
    };

    use super::*;

    const NUM_BATCHES: usize = 20_000;

    /// An item of a numbered batch.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct Item {
        producer: usize,
        batch: usize,
        position: usize,
    }

    fn build_batch(producer: usize, batch: usize) -> Vec<Item> {
        (0..3)
            .map(|position| Item {
                producer,
                batch,
                position,
            })
            .collect()
    }

    /// Takes without a pause until every producer is gone, then once more.
    fn take_everything(slot: &TakeOnce<Vec<Item>>, producers: &mpsc::Receiver<()>) -> Vec<Item> {
        let mut taken = Vec::new();
        loop {
            // Asked first: only a take that comes after the last producer may
            // find the slot empty for good.
            let is_last_take = producers.try_recv() == Err(TryRecvError::Disconnected);
            match slot.take() {
                Some(mut items) => taken.append(&mut items),
                None if is_last_take => return taken,
                None => {}
            }
        }
    }

    #[test]
    fn a_request_is_taken_once_and_a_replaced_one_comes_back() {
        let slot = TakeOnce::new();
        let producer = slot.clone();
        assert!(!slot.is_waiting());

        assert_eq!(producer.put("first"), None);
        assert_eq!(producer.put("second"), Some("first"));

        assert!(slot.is_waiting());
        assert_eq!(slot.take(), Some("second"));
        assert_eq!(slot.take(), None);
    }

    #[test]
    fn put_replaces_everything_that_was_appended() {
        let slot = TakeOnce::new();
        slot.append(vec![1]);
        slot.append(vec![2]);
        slot.append(Vec::new());

        assert_eq!(slot.put(vec![3]), Some(vec![1, 2]));
        assert_eq!(slot.take(), Some(vec![3]));

        slot.append(Vec::new());
        assert!(!slot.is_waiting());
    }

    #[test]
    fn two_producers_and_a_taker_lose_and_double_nothing() {
        let slot = TakeOnce::new();
        let start = Barrier::new(3);
        let (is_producing, producers) = mpsc::channel::<()>();
        let taken = thread::scope(|scope| {
            for producer in 0..2 {
                let (slot, start) = (&slot, &start);
                let is_producing = is_producing.clone();
                scope.spawn(move || {
                    start.wait();
                    for batch in 0..NUM_BATCHES {
                        slot.append(build_batch(producer, batch));
                    }
                    drop(is_producing);
                });
            }
            drop(is_producing);
            start.wait();
            take_everything(&slot, &producers)
        });

        let mut num_batches = [0, 0];
        for batch in taken.chunks(3) {
            let producer = batch[0].producer;
            // Whole, not doubled, not lost, and in this producer's order.
            assert_eq!(batch, build_batch(producer, num_batches[producer]));
            num_batches[producer] += 1;
        }
        assert_eq!(num_batches, [NUM_BATCHES, NUM_BATCHES]);
    }

    #[test]
    fn a_producer_that_panics_while_making_its_batch_changes_nothing() {
        let slot = TakeOnce::new();
        slot.append(vec![1]);
        let producer = slot.clone();
        let build = |number: i32| {
            assert!(number < 4, "no such item");
            number
        };

        let result = thread::spawn(move || {
            producer.append((2..6).map(build).collect());
        })
        .join();

        assert!(result.is_err());
        slot.append(vec![2]);
        assert_eq!(slot.take(), Some(vec![1, 2]));
    }

    #[test]
    fn an_item_whose_destructor_panics_leaves_the_slot_usable() {
        struct Bomb(bool);
        impl Drop for Bomb {
            fn drop(&mut self) {
                assert!(!self.0, "dropped");
            }
        }
        let slot = TakeOnce::new();
        slot.append(vec![Bomb(true)]);

        let result = catch_unwind(AssertUnwindSafe(|| drop(slot.put(vec![Bomb(false)]))));

        assert!(result.is_err());
        assert_eq!(slot.take().map(|items| items.len()), Some(1));
    }

    #[test]
    fn debug_shows_only_whether_a_request_waits() {
        let slot = TakeOnce::new();
        let _ = slot.put("private words");

        assert_eq!(format!("{slot:?}"), "TakeOnce { is_waiting: true }");
    }
}
```

In `crates/avandar-tui-tasks/tests/private_text.rs`, replace:

```rust
use avandar_tui_tasks::{Task, TaskError, TaskStart, TaskStatus};
```

with:

```rust
use avandar_tui_tasks::{LatestValue, TakeOnce, Task, TaskError, TaskStart, TaskStatus};
```

In `crates/avandar-tui-tasks/tests/private_text.rs`, after:

```rust
    assert_silent(&TaskStatus::<()>::Failed(create_panic()));
}
```

add:

```rust

#[test]
fn shared_slots_and_watchers_do_not_show_what_they_hold() {
    assert_silent(&LatestValue::new(Some(MARKER)));
    let request = TakeOnce::new();
    assert_eq!(request.put(MARKER), None);
    assert_silent(&request);
}
```

In `crates/avandar-tui-tasks/tests/send_sync.rs`, replace:

```rust
use avandar_tui_tasks::{CancelToken, Task};
```

with:

```rust
use avandar_tui_tasks::{CancelToken, LatestValue, TakeOnce, Task};
```

In `crates/avandar-tui-tasks/tests/send_sync.rs`, after:

```rust
}
```

add:

```rust

#[test]
fn slots_can_be_shared_by_threads() {
    assert_send::<LatestValue<u8>>();
    assert_sync::<LatestValue<u8>>();
    assert_send::<TakeOnce<OneThreadAtATime>>();
    assert_sync::<TakeOnce<OneThreadAtATime>>();
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-tasks`

Expected: FAIL, does not compile: "unresolved import `latest::LatestValue`" and
"unresolved import `take_once::TakeOnce`".

- [ ] **Step 3: Write both slots**

`append` is one step under the lock. A request that was taken out, joined and
put back would be lost to a second producer in between.

In `crates/avandar-tui-tasks/src/slot.rs`, replace:

```rust
use std::sync::{Mutex, MutexGuard, PoisonError};
```

with:

```rust
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
```

In `crates/avandar-tui-tasks/src/slot.rs`, replace:

```rust
    fn lock(&self) -> MutexGuard<'_, Option<T>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
```

with:

```rust
    /// Whether the slot holds a value.
    pub fn is_full(&self) -> bool {
        self.lock().is_some()
    }

    fn lock(&self) -> MutexGuard<'_, Option<T>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<T> Slot<Arc<T>> {
    /// Another handle to the value. The value itself stays.
    pub fn share(&self) -> Option<Arc<T>> {
        self.lock().clone()
    }
}

impl<T> Slot<Vec<T>> {
    /// Adds `items` behind the ones that wait, in one step.
    pub fn append(&self, mut items: Vec<T>) {
        if items.is_empty() {
            return;
        }
        let mut waiting = self.lock();
        match waiting.as_mut() {
            Some(batch) => batch.append(&mut items),
            None => *waiting = Some(items),
        }
```

In `crates/avandar-tui-tasks/src/watch/latest.rs`, after:

```rust
//! A slot that always holds the newest value.
```

add:

```rust

use std::{fmt, sync::Arc};

use crate::slot::Slot;

/// A shared slot holding the latest value. Clones share it.
///
/// Values are handed out as [`Arc`], so reading a large one on every frame
/// copies nothing, and two reads can be compared with [`Arc::ptr_eq`].
pub struct LatestValue<T> {
    slot: Arc<Slot<Arc<T>>>,
}

impl<T> LatestValue<T> {
    /// A slot with a starting value, which no watcher needs to feed.
    #[must_use]
    pub fn new(value: Option<T>) -> Self {
        Self {
            slot: Arc::new(Slot::new(value.map(Arc::new))),
        }
    }

    /// The latest value.
    #[must_use]
    pub fn latest(&self) -> Option<Arc<T>> {
        self.slot.share()
    }

    /// Replaces the value.
    pub fn publish(&self, value: T) {
        drop(self.slot.put(Arc::new(value)));
    }
}

impl<T> Clone for LatestValue<T> {
    fn clone(&self) -> Self {
        Self {
            slot: Arc::clone(&self.slot),
        }
    }
}

impl<T> Default for LatestValue<T> {
    fn default() -> Self {
        Self::new(None)
    }
}

impl<T> fmt::Debug for LatestValue<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LatestValue")
            .field("has_value", &self.slot.is_full())
            .finish()
    }
}
```

In `crates/avandar-tui-tasks/src/watch/take_once.rs`, after:

```rust
//! A slot for requests that one thread leaves and another takes.
```

add:

```rust

use std::{fmt, sync::Arc};

use crate::slot::Slot;

/// A request one thread leaves and another takes, once. Clones share it.
///
/// Requests that add up travel as a list, and [`Self::append`] adds to it in
/// one step:
///
/// ```
/// use avandar_tui_tasks::TakeOnce;
///
/// let to_send = TakeOnce::new();
/// to_send.append(vec!["first", "second"]);
/// to_send.append(vec!["third"]);
///
/// assert_eq!(to_send.take(), Some(vec!["first", "second", "third"]));
/// assert_eq!(to_send.take(), None);
/// ```
pub struct TakeOnce<T> {
    slot: Arc<Slot<T>>,
}

impl<T> TakeOnce<T> {
    /// An empty slot.
    #[must_use]
    pub fn new() -> Self {
        Self {
            slot: Arc::new(Slot::new(None)),
        }
    }

    /// Leaves a request. Returns the one it replaced, if nobody took it.
    pub fn put(&self, request: T) -> Option<T> {
        self.slot.put(request)
    }

    /// Takes the request, leaving the slot empty.
    #[must_use]
    pub fn take(&self) -> Option<T> {
        self.slot.take()
    }

    /// Whether a request is waiting.
    #[must_use]
    pub fn is_waiting(&self) -> bool {
        self.slot.is_full()
    }
}

/// A slot for requests that add up.
///
/// However producers and takers interleave: a take gets all of a batch or none
/// of it, and every item is returned by exactly one take. Items keep their
/// order within a call, and calls keep theirs within a thread.
impl<T> TakeOnce<Vec<T>> {
    /// Adds `items` behind those still waiting, in one step. An empty batch
    /// changes nothing.
    pub fn append(&self, items: Vec<T>) {
        self.slot.append(items);
    }
}

impl<T> Clone for TakeOnce<T> {
    fn clone(&self) -> Self {
        Self {
            slot: Arc::clone(&self.slot),
        }
    }
}

impl<T> Default for TakeOnce<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> fmt::Debug for TakeOnce<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TakeOnce")
            .field("is_waiting", &self.is_waiting())
            .finish()
    }
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-tasks`

Expected: PASS, 31 tests in the crate, 3 in `private_text`, 2 in `send_sync`, 2
in the docs.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-tasks
git commit -m "feat(tasks): share the latest value and hand over requests once"
```

### Task 4: `Watch`

**Files:**

- Create: `tests/settings.rs`
- Change: `src/lib.rs`, `src/watch/mod.rs`, `tests/private_text.rs`,
  `tests/send_sync.rs`

- [ ] **Step 1: Write the failing tests**

`Gated` lets a test decide when a run ends. The next run begins only after the
value of the last one was published, so its "begun" message is what to wait for.

In `crates/avandar-tui-tasks/src/lib.rs`, replace:

```rust
pub use watch::{LatestValue, TakeOnce};
```

with:

```rust
pub use watch::{LatestValue, TakeOnce, Watch, WatchSettings, WatchStatus};
```

Append to `crates/avandar-tui-tasks/src/watch/mod.rs`:

```rust
#[cfg(test)]
mod tests {
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    };

    use super::*;
    use crate::worker::refusal;

    const LONG: Duration = Duration::from_secs(60);

    /// Runs follow each other at once, and a stop may take a minute.
    fn eager() -> WatchSettings {
        WatchSettings {
            interval: Duration::ZERO,
            stop_wait: LONG,
        }
    }

    /// A watcher whose every run says that it began and then waits for what
    /// the test sends.
    struct Gated {
        watch: Watch<i32>,
        has_begun: mpsc::Receiver<()>,
        answers: mpsc::Sender<Option<i32>>,
    }

    impl Gated {
        fn start(initial: Option<i32>) -> Self {
            let (say_begun, has_begun) = mpsc::channel();
            let (answers, answer) = mpsc::channel::<Option<i32>>();
            let watch = Watch::start(eager(), initial, move |_| {
                let _ = say_begun.send(());
                answer.recv().ok().flatten()
            })
            .unwrap();
            has_begun.recv().unwrap();
            Self {
                watch,
                has_begun,
                answers,
            }
        }

        /// Ends the run in progress. The next one begins only after its value
        /// is there to read.
        fn answer(&self, value: Option<i32>) {
            self.answers.send(value).unwrap();
            self.has_begun.recv().unwrap();
        }
    }

    #[test]
    fn readers_see_the_initial_value_and_then_each_new_one() {
        let gated = Gated::start(Some(1));
        assert_eq!(gated.watch.latest().as_deref(), Some(&1));

        gated.answer(Some(2));
        assert_eq!(gated.watch.latest().as_deref(), Some(&2));

        gated.answer(None);
        assert_eq!(gated.watch.latest().as_deref(), Some(&2));
        assert_eq!(gated.watch.status(), WatchStatus::Running);
        drop(gated.answers);
    }

    #[test]
    fn runs_never_overlap() {
        let is_running = AtomicBool::new(false);
        let (send, receive) = mpsc::channel();
        let mut watch = Watch::start(eager(), None, move |_| {
            assert!(!is_running.swap(true, Ordering::SeqCst));
            let _ = send.send(());
            is_running.store(false, Ordering::SeqCst);
            Some(())
        })
        .unwrap();

        for _ in 0..100 {
            receive.recv().unwrap();
        }

        assert!(watch.stop());
        assert_eq!(watch.status(), WatchStatus::Stopped);
    }

    #[test]
    fn a_stop_between_runs_does_not_wait_for_the_interval() {
        let settings = WatchSettings {
            interval: Duration::MAX,
            stop_wait: LONG,
        };
        let (send, receive) = mpsc::channel();
        let mut watch = Watch::start(settings, None::<()>, move |_| {
            let _ = send.send(());
            None
        })
        .unwrap();
        receive.recv().unwrap();

        assert!(watch.stop());
        assert!(watch.stop());
        assert_eq!(watch.status(), WatchStatus::Stopped);
    }

    #[test]
    fn a_stop_gives_up_on_a_run_that_does_not_end() {
        let mut gated = Gated::start(None);
        gated.watch.settings.stop_wait = Duration::ZERO;

        assert!(!gated.watch.stop());
        assert_eq!(gated.watch.status(), WatchStatus::Stopped);

        gated.watch.settings.stop_wait = LONG;
        drop(gated.answers);
        assert!(gated.watch.stop());
    }

    #[test]
    fn a_run_is_told_to_stop() {
        let (send, receive) = mpsc::channel();
        let watch = Watch::start(eager(), None::<()>, move |token| {
            let _ = send.send(());
            assert!(token.wait_timeout(LONG));
            None
        })
        .unwrap();
        receive.recv().unwrap();

        drop(watch);

        assert!(receive.recv().is_err(), "the closure is gone after a drop");
    }

    #[test]
    fn a_panic_keeps_the_value_and_shows_in_the_status() {
        let mut watch = Watch::start(eager(), Some(1), |_| panic!("private words")).unwrap();
        let reader = watch.reader();
        assert!(watch.worker.wait(LONG));

        assert_eq!(
            watch.status(),
            WatchStatus::Panicked {
                message: Some("private words".to_owned())
            }
        );
        assert_eq!(
            format!("{watch:?}"),
            "Watch { status: Panicked { message_length: Some(13) } }"
        );
        assert!(watch.stop());
        assert_ne!(watch.status(), WatchStatus::Stopped);
        drop(watch);
        assert_eq!(reader.latest().as_deref(), Some(&1));
    }

    #[test]
    fn a_thread_that_would_not_start_is_an_error() {
        refusal::script(&[true]);

        let result = Watch::start(eager(), None::<()>, |_| None);

        assert!(matches!(result, Err(TaskError::Start { .. })));
    }
}
```

In `crates/avandar-tui-tasks/tests/private_text.rs`, replace:

```rust
use avandar_tui_tasks::{LatestValue, TakeOnce, Task, TaskError, TaskStart, TaskStatus};
```

with:

```rust
use avandar_tui_tasks::{
    LatestValue, TakeOnce, Task, TaskError, TaskStart, TaskStatus, WatchStatus,
};
```

In `crates/avandar-tui-tasks/tests/private_text.rs`, after:

```rust
    assert_silent(&request);
```

add:

```rust
    assert_silent(&WatchStatus::Panicked {
        message: Some(MARKER.to_owned()),
    });
```

In `crates/avandar-tui-tasks/tests/send_sync.rs`, replace:

```rust
use avandar_tui_tasks::{CancelToken, LatestValue, TakeOnce, Task};
```

with:

```rust
use avandar_tui_tasks::{CancelToken, LatestValue, TakeOnce, Task, Watch};
```

In `crates/avandar-tui-tasks/tests/send_sync.rs`, after:

```rust
    assert_sync::<TakeOnce<OneThreadAtATime>>();
```

add:

```rust
    assert_send::<Watch<u8>>();
```

Create `crates/avandar-tui-tasks/tests/settings.rs`:

```rust
//! An app makes each settings type from its default and changes the fields.

use std::time::Duration;

use avandar_tui_tasks::WatchSettings;

const SHORT: Duration = Duration::from_millis(50);

#[test]
fn a_watcher_runs_every_second_unless_told_otherwise() {
    let mut settings = WatchSettings::default();
    assert_eq!(settings.interval, Duration::from_secs(1));
    assert_eq!(settings.stop_wait, Duration::from_secs(2));

    settings.interval = SHORT;

    assert_ne!(settings, WatchSettings::default());
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-tasks`

Expected: FAIL, does not compile: "unresolved imports `watch::Watch`,
`watch::WatchSettings`, `watch::WatchStatus`".

- [ ] **Step 3: Write the watcher**

In `crates/avandar-tui-tasks/src/watch/mod.rs`, replace:

```rust
pub use latest::LatestValue;
pub use take_once::TakeOnce;
```

with:

```rust
use std::{
    fmt,
    sync::{Arc, OnceLock},
    time::Duration,
};

pub use latest::LatestValue;
pub use take_once::TakeOnce;

use crate::{
    cancel::CancelToken,
    error::TaskError,
    worker::{Worker, discard, run_caught},
};

/// How a watcher runs. Change the fields of a default value.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchSettings {
    /// Time between the end of one run and the start of the next. Default
    /// 1 s.
    pub interval: Duration,
    /// How long stopping waits for a run in progress. Default 2 s.
    pub stop_wait: Duration,
}

impl Default for WatchSettings {
    fn default() -> Self {
        Self {
            interval: Duration::from_secs(1),
            stop_wait: Duration::from_secs(2),
        }
    }
}

/// Whether a watcher still runs.
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq)]
pub enum WatchStatus {
    /// The thread computes values, or waits to.
    Running,
    /// Stopped by the app.
    Stopped,
    /// Its work panicked. The latest value stays readable.
    Panicked {
        /// The panic's own text, which `Debug` does not show.
        message: Option<String>,
    },
}

impl fmt::Debug for WatchStatus {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Running => formatter.write_str("Running"),
            Self::Stopped => formatter.write_str("Stopped"),
            Self::Panicked { message } => formatter
                .debug_struct("Panicked")
                .field("message_length", &message.as_ref().map(String::len))
                .finish(),
        }
    }
}

/// A thread that keeps one value fresh.
///
/// Runs never overlap: a slow run delays the next one. Stopping wakes a
/// watcher that waits between runs at once.
///
/// ```
/// use avandar_tui_tasks::{Watch, WatchSettings};
///
/// # fn main() -> Result<(), avandar_tui_tasks::TaskError> {
/// let mut settings = WatchSettings::default();
/// settings.interval = std::time::Duration::from_secs(5);
///
/// let watch = Watch::start(settings, Some(0), |_token| Some(1))?;
/// assert!(watch.latest().is_some());
/// # Ok(())
/// # }
/// ```
pub struct Watch<T> {
    latest: LatestValue<T>,
    /// Set by the thread when its work panicked.
    panic: Arc<OnceLock<Option<String>>>,
    worker: Worker,
    is_stopped: bool,
    settings: WatchSettings,
}

impl<T: Send + Sync + 'static> Watch<T> {
    /// Starts the thread. It runs `compute` at once and then every interval.
    ///
    /// `initial` is what readers see before the first run ends: pass a value
    /// computed beforehand when the first frame needs one. `None` from
    /// `compute` keeps the value there is.
    ///
    /// # Errors
    ///
    /// [`TaskError::Start`] when the thread would not start.
    pub fn start(
        settings: WatchSettings,
        initial: Option<T>,
        compute: impl FnMut(&CancelToken) -> Option<T> + Send + 'static,
    ) -> Result<Self, TaskError> {
        let interval = settings.interval;
        let latest = LatestValue::new(initial);
        let panic = Arc::new(OnceLock::new());
        let (values, thread_panic) = (latest.clone(), Arc::clone(&panic));
        let worker = Worker::start("tasks-watch", move |token| {
            let mut compute = compute;
            let result = run_caught(|| {
                run_until_cancelled(interval, token, || {
                    if let Some(value) = compute(token) {
                        values.publish(value);
                    }
                });
            });
            if let Err(TaskError::Panicked { message }) = result {
                let _ = thread_panic.set(message);
            }
            discard(compute);
        })
        .map_err(|source| TaskError::Start { source })?;
        Ok(Self {
            latest,
            panic,
            worker,
            is_stopped: false,
            settings,
        })
    }

    /// The latest value.
    #[must_use]
    pub fn latest(&self) -> Option<Arc<T>> {
        self.latest.latest()
    }

    /// A handle to the latest value, for another thread.
    #[must_use]
    pub fn reader(&self) -> LatestValue<T> {
        self.latest.clone()
    }

    /// Whether the thread still runs.
    #[must_use]
    pub fn status(&self) -> WatchStatus {
        self.current_status()
    }

    /// Stops the thread, waiting up to `stop_wait`. Returns whether it ended
    /// in that time. Safe to call twice.
    pub fn stop(&mut self) -> bool {
        self.stop_and_wait()
    }
}

/// Runs `step` now and after every `interval`, until cancelled.
fn run_until_cancelled(interval: Duration, token: &CancelToken, mut step: impl FnMut()) {
    while !token.is_cancelled() {
        step();
        if token.wait_timeout(interval) {
            return;
        }
    }
}

impl<T> Watch<T> {
    fn current_status(&self) -> WatchStatus {
        self.panic.get().map_or_else(
            || {
                if self.is_stopped {
                    WatchStatus::Stopped
                } else {
                    WatchStatus::Running
                }
            },
            |message| WatchStatus::Panicked {
                message: message.clone(),
            },
        )
    }

    fn stop_and_wait(&mut self) -> bool {
        self.is_stopped = true;
        self.worker.cancel();
        self.worker.wait(self.settings.stop_wait)
    }
}

impl<T> Drop for Watch<T> {
    fn drop(&mut self) {
        self.stop_and_wait();
    }
}

impl<T> fmt::Debug for Watch<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Watch")
            .field("status", &self.current_status())
            .finish()
    }
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-tasks`

Expected: PASS, 38 tests in the crate, 3 in `private_text`, 2 in `send_sync`, 1
in `settings`, 3 in the docs.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-tasks
git commit -m "feat(tasks): keep a value fresh on a thread"
```

### Task 5: `LastGood` and `InputQueue`

**Files:**

- Create: `src/last_good.rs`, `src/input_queue.rs`
- Change: `src/lib.rs`, `tests/private_text.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-tasks/src/lib.rs`, after:

```rust
pub mod error;
```

add:

```rust
pub mod input_queue;
pub mod last_good;
```

In `crates/avandar-tui-tasks/src/lib.rs`, after:

```rust
pub use error::TaskError;
```

add:

```rust
pub use input_queue::InputQueue;
pub use last_good::LastGood;
```

Create `crates/avandar-tui-tasks/src/last_good.rs`:

```rust
//! The last successful reading, kept while a new one is on its way and when it
//! fails.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_keeps_the_reading_and_a_success_clears_the_failure() {
        let mut readings = LastGood::default();
        assert_eq!(readings.get(), None);

        readings.start_refresh();
        readings.record_success(1);
        assert!(!readings.is_refreshing());

        readings.start_refresh();
        readings.record_failure("no answer");
        assert_eq!(readings.get(), Some(&1));
        assert_eq!(readings.failure(), Some("no answer"));
        assert!(!readings.is_refreshing());

        readings.start_refresh();
        assert_eq!(readings.failure(), Some("no answer"));
        readings.record_success(2);
        assert_eq!(readings.get(), Some(&2));
        assert_eq!(readings.failure(), None);
    }

    #[test]
    fn a_cancelled_refresh_changes_nothing_else() {
        let mut readings = LastGood::new();
        readings.record_success(1);
        readings.record_failure("no answer");
        let before = readings.clone();

        readings.start_refresh();
        assert!(readings.is_refreshing());
        readings.cancel_refresh();

        assert_eq!(readings, before);
    }

    #[test]
    fn a_reading_can_be_changed_in_place() {
        let mut readings = LastGood::new();
        assert_eq!(readings.get_mut(), None);
        readings.record_success(vec![1, 2]);

        readings.get_mut().unwrap().reverse();

        assert_eq!(readings.get(), Some(&vec![2, 1]));
    }

    #[test]
    fn debug_shows_the_length_of_a_note() {
        let mut readings = LastGood::<i32>::new();
        readings.record_failure("words");

        assert_eq!(
            format!("{readings:?}"),
            "LastGood { value: None, is_refreshing: false, failure_length: Some(5) }"
        );
    }
}
```

Create `crates/avandar-tui-tasks/src/input_queue.rs`:

```rust
//! Input typed before the question it answers.

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame that is not text.
    #[derive(Debug, PartialEq, Eq)]
    struct Drawing(u8);

    #[test]
    fn each_question_takes_one_answer_that_was_typed_ahead() {
        let mut queue = InputQueue::default();
        queue.push("first");
        queue.push("second");
        assert!(queue.has_input());
        assert_eq!(queue.take(), None);

        queue.show(Drawing(1));
        assert_eq!(queue.take(), Some("first"));
        assert_eq!(queue.take(), None);

        queue.show(Drawing(2));
        assert_eq!(queue.take(), Some("second"));
        assert!(!queue.has_input());
    }

    #[test]
    fn a_question_waits_until_something_is_typed() {
        let mut queue = InputQueue::new();
        queue.show(Drawing(1));
        assert_eq!(queue.take(), None);
        assert!(queue.is_waiting());

        queue.push("late");

        assert_eq!(queue.take(), Some("late"));
        assert!(!queue.is_waiting());
    }

    #[test]
    fn a_frame_stays_between_questions() {
        let mut queue = InputQueue::new();
        assert_eq!(queue.frame(), None);
        queue.show(Drawing(1));
        queue.push("answer");
        assert_eq!(queue.take(), Some("answer"));

        assert_eq!(queue.frame(), Some(&Drawing(1)));
        queue.show(Drawing(2));
        assert_eq!(queue.frame(), Some(&Drawing(2)));
    }

    #[test]
    fn debug_counts_what_was_typed() {
        let mut queue = InputQueue::<_, Drawing>::new();
        queue.push("private words");

        assert_eq!(
            format!("{queue:?}"),
            "InputQueue { num_inputs: 1, is_waiting: false, .. }"
        );
    }
}
```

In `crates/avandar-tui-tasks/tests/private_text.rs`, replace:

```rust
    LatestValue, TakeOnce, Task, TaskError, TaskStart, TaskStatus, WatchStatus,
```

with:

```rust
    InputQueue, LastGood, LatestValue, TakeOnce, Task, TaskError, TaskStart, TaskStatus,
    WatchStatus,
```

In `crates/avandar-tui-tasks/tests/private_text.rs`, before:

```rust
fn shared_slots_and_watchers_do_not_show_what_they_hold() {
```

add:

```rust
fn readings_and_queues_do_not_show_notes_or_typed_text() {
    let mut readings = LastGood::<i32>::new();
    readings.record_failure(MARKER);
    assert_silent(&readings);

    let mut queue = InputQueue::new();
    queue.push(MARKER);
    queue.show(MARKER);
    assert_silent(&queue);
}

#[test]
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-tasks`

Expected: FAIL, does not compile: "unresolved import
`input_queue::InputQueue`" and "unresolved import `last_good::LastGood`".

- [ ] **Step 3: Write both holders**

In `crates/avandar-tui-tasks/src/last_good.rs`, after:

```rust
//! fails.
```

add:

```rust

use std::fmt;

/// The last successful reading, whether a new one is on its way, and what
/// went wrong last time.
///
/// A failure never takes the reading away. This type reads nothing itself: the
/// app tells it what a task returned.
///
/// ```
/// use avandar_tui_tasks::LastGood;
///
/// let mut readings = LastGood::new();
/// readings.record_success(21);
/// readings.start_refresh();
/// readings.record_failure("the server did not answer");
///
/// assert_eq!(readings.get(), Some(&21));
/// assert_eq!(readings.failure(), Some("the server did not answer"));
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct LastGood<T> {
    value: Option<T>,
    is_refreshing: bool,
    failure: Option<String>,
}

impl<T> LastGood<T> {
    /// Nothing read yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            value: None,
            is_refreshing: false,
            failure: None,
        }
    }

    /// The last good reading.
    #[must_use]
    pub const fn get(&self) -> Option<&T> {
        self.value.as_ref()
    }

    /// The last good reading, to change in place when a setting changes how
    /// it is read.
    #[must_use]
    pub const fn get_mut(&mut self) -> Option<&mut T> {
        self.value.as_mut()
    }

    /// Whether a reading is on its way.
    #[must_use]
    pub const fn is_refreshing(&self) -> bool {
        self.is_refreshing
    }

    /// What the last failed reading said, until one succeeds.
    #[must_use]
    pub fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    /// A reading started. The old one and its failure note stay.
    pub const fn start_refresh(&mut self) {
        self.is_refreshing = true;
    }

    /// A reading was given up with nothing to replace it.
    pub const fn cancel_refresh(&mut self) {
        self.is_refreshing = false;
    }

    /// A reading succeeded: it replaces the old one and clears the failure.
    pub fn record_success(&mut self, value: T) {
        *self = Self {
            value: Some(value),
            is_refreshing: false,
            failure: None,
        };
    }

    /// A reading failed: the old one stays, with this note beside it.
    pub fn record_failure(&mut self, message: impl Into<String>) {
        self.is_refreshing = false;
        self.failure = Some(message.into());
    }
}

impl<T> Default for LastGood<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: fmt::Debug> fmt::Debug for LastGood<T> {
    /// The app wrote the failure note, so only its length is shown.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LastGood")
            .field("value", &self.value)
            .field("is_refreshing", &self.is_refreshing)
            .field("failure_length", &self.failure.as_ref().map(String::len))
            .finish()
    }
}
```

In `crates/avandar-tui-tasks/src/input_queue.rs`, after:

```rust
//! Input typed before the question it answers.
```

add:

```rust

use std::{collections::VecDeque, fmt};

/// Input kept until a question is ready for it, with the last frame kept on
/// screen between questions.
///
/// One [`Self::show`] allows one [`Self::take`], so an answer typed for the
/// second question never reaches the first. Nothing typed is dropped. End a
/// finished conversation by replacing the queue with a new one.
///
/// ```
/// use avandar_tui_tasks::InputQueue;
///
/// let mut queue = InputQueue::new();
/// queue.push('y');
/// assert_eq!(queue.take(), None);
///
/// queue.show("Go on?");
/// assert_eq!(queue.take(), Some('y'));
/// assert_eq!(queue.frame(), Some(&"Go on?"));
/// ```
#[derive(Clone)]
pub struct InputQueue<I, F> {
    inputs: VecDeque<I>,
    frame: Option<F>,
    is_waiting: bool,
}

impl<I, F> InputQueue<I, F> {
    /// Nothing typed and nothing shown.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            inputs: VecDeque::new(),
            frame: None,
            is_waiting: false,
        }
    }

    /// A question is ready, and this is how it looks.
    pub fn show(&mut self, frame: F) {
        self.frame = Some(frame);
        self.is_waiting = true;
    }

    /// Keeps input. A paste is one item.
    pub fn push(&mut self, input: I) {
        self.inputs.push_back(input);
    }

    /// The oldest input, if a question is waiting. The question is answered
    /// then, and its frame stays.
    pub fn take(&mut self) -> Option<I> {
        if !self.is_waiting {
            return None;
        }
        let input = self.inputs.pop_front()?;
        self.is_waiting = false;
        Some(input)
    }

    /// The last frame shown.
    #[must_use]
    pub const fn frame(&self) -> Option<&F> {
        self.frame.as_ref()
    }

    /// Whether a question is waiting.
    #[must_use]
    pub const fn is_waiting(&self) -> bool {
        self.is_waiting
    }

    /// Whether input is queued. An animation asks this before its next step.
    #[must_use]
    pub fn has_input(&self) -> bool {
        !self.inputs.is_empty()
    }
}

impl<I, F> Default for InputQueue<I, F> {
    fn default() -> Self {
        Self::new()
    }
}

impl<I, F> fmt::Debug for InputQueue<I, F> {
    /// What was typed is never shown, only how much waits.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("InputQueue")
            .field("num_inputs", &self.inputs.len())
            .field("is_waiting", &self.is_waiting)
            .finish_non_exhaustive()
    }
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-tasks`

Expected: PASS, 46 tests in the crate, 4 in `private_text`, 2 in `send_sync`, 1
in `settings`, 5 in the docs.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-tasks
git commit -m "feat(tasks): keep the last good reading and input typed ahead"
```

### Task 6: `Debouncer` and `ValueDebouncer`

**Files:**

- Create: `src/debounce/mod.rs`, `src/debounce/value.rs`
- Change: `src/lib.rs`, `tests/settings.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-tasks/src/lib.rs`, after:

```rust
pub mod cancel;
```

add:

```rust
pub mod debounce;
```

In `crates/avandar-tui-tasks/src/lib.rs`, after:

```rust
pub use cancel::CancelToken;
```

add:

```rust
pub use debounce::{DebounceOutcome, Debouncer, ValueDebounceSettings, ValueDebouncer};
```

Create `crates/avandar-tui-tasks/src/debounce/mod.rs`:

```rust
//! Two pure state machines. One waits for events to go quiet. The other waits
//! for a value to stop changing, and paces what is done about it.

mod value;

pub use value::{ValueDebounceSettings, ValueDebouncer};

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Duration = Duration::from_millis(300);
    const ALMOST_WINDOW: Duration = Duration::from_millis(299);

    #[test]
    fn a_burst_settles_once_at_the_exact_end_of_the_window() {
        let start = Instant::now();
        let mut debouncer = Debouncer::new(WINDOW);
        assert_eq!(debouncer.tick(start), DebounceOutcome::Ignored);
        assert_eq!(debouncer.next_deadline(), None);

        debouncer.record_event(start);
        let last_event = start + ALMOST_WINDOW;
        debouncer.record_event(last_event);
        let end = last_event + WINDOW;

        assert_eq!(debouncer.next_deadline(), Some(end));
        assert_eq!(
            debouncer.tick(last_event + ALMOST_WINDOW),
            DebounceOutcome::Ignored
        );
        assert_eq!(debouncer.tick(end), DebounceOutcome::Settled);
        assert_eq!(debouncer.tick(end + WINDOW), DebounceOutcome::Ignored);
        assert_eq!(debouncer.next_deadline(), None);
    }

    #[test]
    fn a_window_too_long_to_represent_never_ends() {
        let start = Instant::now();
        let mut debouncer = Debouncer::new(Duration::MAX);

        debouncer.record_event(start);

        assert_eq!(debouncer.next_deadline(), None);
        assert_eq!(debouncer.tick(start + WINDOW), DebounceOutcome::Ignored);
    }
}
```

Create `crates/avandar-tui-tasks/src/debounce/value.rs`:

```rust
//! Waits for a value to hold still, and paces the attempts to act on it.

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Duration = Duration::from_secs(3);
    const RETRY_DELAY: Duration = Duration::from_secs(5);
    const MOMENT: Duration = Duration::from_millis(1);
    const ALMOST_WINDOW: Duration = Duration::from_millis(2_999);
    const ALMOST_RETRY_DELAY: Duration = Duration::from_millis(4_999);

    fn create_debouncer() -> ValueDebouncer<&'static str> {
        ValueDebouncer::new(ValueDebounceSettings {
            window: WINDOW,
            retry_delay: RETRY_DELAY,
        })
    }

    #[test]
    fn a_value_settles_at_the_exact_end_of_its_window() {
        let start = Instant::now();
        let mut debouncer = create_debouncer();
        assert_eq!(debouncer.next_deadline(), None);
        assert_eq!(debouncer.settled_value(start), None);

        debouncer.observe(&"a", start);
        // Seeing the same value again does not start the window again.
        debouncer.observe(&"a", start + MOMENT);

        assert_eq!(debouncer.next_deadline(), Some(start + WINDOW));
        assert_eq!(debouncer.settled_value(start + ALMOST_WINDOW), None);
        assert!(!debouncer.is_due(start + ALMOST_WINDOW));
        assert_eq!(debouncer.settled_value(start + WINDOW), Some(&"a"));
        assert!(debouncer.is_due(start + WINDOW));
    }

    #[test]
    fn a_value_that_changes_back_is_new_work() {
        let start = Instant::now();
        let mut debouncer = create_debouncer();
        debouncer.observe(&"a", start);
        let settled = start + WINDOW;
        debouncer.record_attempt(settled, true);
        assert!(!debouncer.is_due(settled));

        debouncer.observe(&"b", settled);
        debouncer.observe(&"a", settled + MOMENT);

        assert_eq!(debouncer.settled_value(settled + WINDOW), None);
        assert!(debouncer.is_due(settled + MOMENT + WINDOW));
    }

    #[test]
    fn a_failed_attempt_is_due_again_after_the_delay() {
        let start = Instant::now();
        let mut debouncer = create_debouncer();
        debouncer.observe(&"a", start);
        // Nothing has settled yet, so this attempt does not count.
        debouncer.record_attempt(start, true);
        let settled = start + WINDOW;
        assert!(debouncer.is_due(settled));

        debouncer.record_attempt(settled, false);

        assert!(!debouncer.is_due(settled + ALMOST_RETRY_DELAY));
        assert_eq!(debouncer.next_deadline(), Some(settled + RETRY_DELAY));
        assert!(debouncer.is_due(settled + RETRY_DELAY));
        assert_eq!(debouncer.settled_value(settled), Some(&"a"));

        debouncer.record_attempt(settled + RETRY_DELAY, true);
        assert_eq!(debouncer.next_deadline(), None);
        assert_eq!(debouncer.settled_value(settled + RETRY_DELAY), Some(&"a"));
    }

    #[test]
    fn times_too_far_away_never_come() {
        let start = Instant::now();
        let mut debouncer = ValueDebouncer::new(ValueDebounceSettings {
            window: Duration::MAX,
            retry_delay: Duration::MAX,
        });
        debouncer.observe(&1, start);
        assert_eq!(debouncer.next_deadline(), None);
        assert_eq!(debouncer.settled_value(start + WINDOW), None);

        debouncer.settings.window = Duration::ZERO;
        debouncer.observe(&2, start);
        assert!(debouncer.is_due(start));
        debouncer.record_attempt(start, false);
        assert!(!debouncer.is_due(start + WINDOW));
    }
}
```

In `crates/avandar-tui-tasks/tests/settings.rs`, replace:

```rust
use avandar_tui_tasks::WatchSettings;
```

with:

```rust
use avandar_tui_tasks::{ValueDebounceSettings, WatchSettings};
```

In `crates/avandar-tui-tasks/tests/settings.rs`, after:

```rust
}
```

add:

```rust

#[test]
fn a_value_settles_after_three_seconds_unless_told_otherwise() {
    let mut settings = ValueDebounceSettings::default();
    assert_eq!(settings.window, Duration::from_secs(3));
    assert_eq!(settings.retry_delay, Duration::from_secs(3));

    settings.window = SHORT;

    assert_ne!(settings, ValueDebounceSettings::default());
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-tasks`

Expected: FAIL, does not compile: "unresolved imports
`value::ValueDebounceSettings`, `value::ValueDebouncer`".

- [ ] **Step 3: Write both state machines**

`checked_add` gives `None` for a time too far away to represent. Here that means
"never".

In `crates/avandar-tui-tasks/src/debounce/mod.rs`, replace:

```rust
pub use value::{ValueDebounceSettings, ValueDebouncer};
```

with:

```rust
use std::time::{Duration, Instant};

pub use value::{ValueDebounceSettings, ValueDebouncer};

/// What [`Debouncer::tick`] found.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DebounceOutcome {
    /// Nothing is due.
    Ignored,
    /// The events went quiet. Returned once, and the debouncer is idle again.
    Settled,
}

/// Turns a burst of events into one, after they stop.
///
/// A window that ends exactly now has ended. A deadline too far away to
/// represent never comes.
///
/// ```
/// use std::time::{Duration, Instant};
/// use avandar_tui_tasks::{DebounceOutcome, Debouncer};
///
/// let start = Instant::now();
/// let mut saves = Debouncer::new(Duration::from_millis(300));
/// saves.record_event(start);
/// saves.record_event(start + Duration::from_millis(200));
///
/// let deadline = saves.next_deadline().unwrap();
/// assert_eq!(deadline, start + Duration::from_millis(500));
/// assert_eq!(saves.tick(deadline), DebounceOutcome::Settled);
/// ```
#[derive(Debug, Clone)]
pub struct Debouncer {
    window: Duration,
    deadline: Option<Instant>,
}

impl Debouncer {
    /// Settles once `window` has passed without an event.
    #[must_use]
    pub const fn new(window: Duration) -> Self {
        Self {
            window,
            deadline: None,
        }
    }

    /// An event arrived: the window starts again.
    pub fn record_event(&mut self, now: Instant) {
        self.deadline = now.checked_add(self.window);
    }

    /// When the window ends, or `None` with no event waiting.
    #[must_use]
    pub const fn next_deadline(&self) -> Option<Instant> {
        self.deadline
    }

    /// Settles when the window has ended.
    pub fn tick(&mut self, now: Instant) -> DebounceOutcome {
        if self.deadline.is_none_or(|deadline| deadline > now) {
            return DebounceOutcome::Ignored;
        }
        self.deadline = None;
        DebounceOutcome::Settled
    }
}
```

In `crates/avandar-tui-tasks/src/debounce/value.rs`, after:

```rust
//! Waits for a value to hold still, and paces the attempts to act on it.
```

add:

```rust

use std::time::{Duration, Instant};

/// How long a [`ValueDebouncer`] waits. Change the fields of a default value.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueDebounceSettings {
    /// How long a value has to stay the same. Default 3 s.
    pub window: Duration,
    /// How long to wait after a failed attempt. Default 3 s.
    pub retry_delay: Duration,
}

impl Default for ValueDebounceSettings {
    fn default() -> Self {
        Self {
            window: Duration::from_secs(3),
            retry_delay: Duration::from_secs(3),
        }
    }
}

/// Waits for a value to hold still, then says when to act on it and when to
/// try again.
///
/// ```
/// use std::time::Instant;
/// use avandar_tui_tasks::{ValueDebounceSettings, ValueDebouncer};
///
/// let settings = ValueDebounceSettings::default();
/// let start = Instant::now();
/// let settled = start + settings.window;
/// let mut signature = ValueDebouncer::new(settings);
///
/// signature.observe(&"abc", start);
/// assert!(!signature.is_due(start));
/// assert!(signature.is_due(settled));
///
/// signature.record_attempt(settled, true);
/// assert!(!signature.is_due(settled));
/// assert_eq!(signature.settled_value(settled), Some(&"abc"));
/// ```
#[derive(Debug, Clone)]
pub struct ValueDebouncer<T> {
    settings: ValueDebounceSettings,
    observed: Option<Observed<T>>,
}

/// The value there is now.
#[derive(Debug, Clone)]
struct Observed<T> {
    value: T,
    /// `None` when the window ends too far away to represent.
    settles_at: Option<Instant>,
    /// When the next attempt may be made. `None` once one has succeeded.
    due_at: Option<Instant>,
}

impl<T> Observed<T> {
    fn has_settled(&self, now: Instant) -> bool {
        self.settles_at.is_some_and(|settles_at| settles_at <= now)
    }
}

impl<T: Clone + PartialEq> ValueDebouncer<T> {
    /// A debouncer that has seen no value yet.
    #[must_use]
    pub const fn new(settings: ValueDebounceSettings) -> Self {
        Self {
            settings,
            observed: None,
        }
    }

    /// Records what the value is now. A different value starts the window
    /// again and is new work, even when it equals one handled before.
    pub fn observe(&mut self, value: &T, now: Instant) {
        if self
            .observed
            .as_ref()
            .is_some_and(|observed| observed.value == *value)
        {
            return;
        }
        let settles_at = now.checked_add(self.settings.window);
        self.observed = Some(Observed {
            value: value.clone(),
            settles_at,
            due_at: settles_at,
        });
    }

    /// The value, once it has held still for the window. It stays settled
    /// until a different one is observed.
    #[must_use]
    pub fn settled_value(&self, now: Instant) -> Option<&T> {
        self.observed
            .as_ref()
            .filter(|observed| observed.has_settled(now))
            .map(|observed| &observed.value)
    }

    /// Whether the settled value still needs an attempt and no retry delay is
    /// running.
    #[must_use]
    pub fn is_due(&self, now: Instant) -> bool {
        self.next_deadline().is_some_and(|due_at| due_at <= now)
    }

    /// Records an attempt. Success finishes this value. Failure starts the
    /// retry delay from `now`. Ignored when nothing has settled.
    pub fn record_attempt(&mut self, now: Instant, has_succeeded: bool) {
        let retry_at = now.checked_add(self.settings.retry_delay);
        if let Some(observed) = self
            .observed
            .as_mut()
            .filter(|observed| observed.has_settled(now))
        {
            observed.due_at = if has_succeeded { None } else { retry_at };
        }
    }

    /// The next moment `is_due` can turn true.
    #[must_use]
    pub fn next_deadline(&self) -> Option<Instant> {
        self.observed.as_ref()?.due_at
    }
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-tasks`

Expected: PASS, 52 tests in the crate, 4 in `private_text`, 2 in `send_sync`, 2
in `settings`, 7 in the docs.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-tasks
git commit -m "feat(tasks): settle bursts of events and changing values"
```

### Task 7: `JobLanes`

**Files:**

- Create: `src/jobs/mod.rs`, `src/jobs/request.rs`, `src/jobs/lane.rs`,
  `src/jobs/tests.rs`
- Change: `src/lib.rs`, `tests/private_text.rs`, `tests/settings.rs`,
  `tests/send_sync.rs`

- [ ] **Step 1: Write the failing tests**

A job in these tests waits for a `CancelToken` that the test uses as a gate.

In `crates/avandar-tui-tasks/src/lib.rs`, after:

```rust
pub mod input_queue;
```

add:

```rust
pub mod jobs;
```

In `crates/avandar-tui-tasks/src/lib.rs`, after:

```rust
pub use input_queue::InputQueue;
```

add:

```rust
pub use jobs::{JobId, JobLanes, JobMode, JobRequest, JobSettings, JobSettlement, JobStart};
```

Create `crates/avandar-tui-tasks/src/jobs/mod.rs`:

```rust
//! Work that changes something, queued so that it outlives the dialog that
//! started it, and shown as done before it is.

#[cfg(test)]
mod tests;
```

Create `crates/avandar-tui-tasks/src/jobs/tests.rs`:

```rust
//! Lanes with real threads. A job waits for a token the test cancels, so no
//! test depends on time.

use std::{
    sync::{Mutex, mpsc},
    time::Duration,
};

use super::*;
use crate::{CancelToken, TaskError, worker::refusal};

const LONG: Duration = Duration::from_secs(60);

/// The two lanes of an app. Changes come first in `collect`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Change,
    Preview,
}

/// What a job does.
#[derive(Clone)]
enum Work {
    Answer(&'static str),
    AnswerWhenOpen(&'static str, CancelToken),
    PanicOnRun,
    PanicAlways,
}

type Lanes = JobLanes<Kind, &'static str, Work, &'static str>;
type Calls = mpsc::Receiver<(&'static str, JobMode)>;

/// Lanes whose worker reports each call.
fn create_lanes(settings: JobSettings) -> (Lanes, Calls) {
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

fn accept(lanes: &mut Lanes, request: JobRequest<Kind, &'static str, Work>) -> JobId {
    match lanes.start(request) {
        JobStart::Accepted(id) => id,
        JobStart::DuplicateTarget(id) => panic!("{id:?} already works on this"),
    }
}

/// Waits for the running jobs and collects one.
fn settle_one(lanes: &mut Lanes) -> JobSettlement<&'static str> {
    loop {
        for lane in lanes.lanes.values() {
            lane.wait_for_answer(LONG);
        }
        if let Some(settlement) = lanes.collect() {
            return settlement;
        }
        // A worker died and the next one looks at what it did.
        assert_ne!(lanes.num_unsettled(), 0, "nothing left to settle");
    }
}

#[test]
fn a_lane_runs_and_settles_its_jobs_in_order() {
    let (mut lanes, calls) = create_lanes(JobSettings::default());
    let gate = CancelToken::new();
    let first = accept(
        &mut lanes,
        JobRequest::new(Kind::Change, Work::AnswerWhenOpen("first", gate.clone())),
    );
    let second = accept(
        &mut lanes,
        JobRequest::new(Kind::Change, Work::Answer("second")),
    );
    assert!(first < second);
    assert_eq!(calls.recv().unwrap(), ("first", JobMode::Run));
    assert!(lanes.collect().is_none());
    assert!(calls.try_recv().is_err(), "the second job has to wait");

    gate.cancel();

    let settlement = settle_one(&mut lanes);
    assert_eq!(settlement.id, first);
    assert_eq!(settlement.result.unwrap(), "first");
    assert!(!settlement.is_reconciled);
    assert_eq!(settle_one(&mut lanes).id, second);
    assert_eq!(lanes.num_unsettled(), 0);
    assert!(lanes.collect().is_none());
}

#[test]
fn lanes_run_side_by_side_and_settle_in_their_own_order() {
    let (mut lanes, calls) = create_lanes(JobSettings::default());
    let gate = CancelToken::new();
    let preview = accept(
        &mut lanes,
        JobRequest::new(Kind::Preview, Work::AnswerWhenOpen("preview", gate.clone())),
    );
    let change = accept(
        &mut lanes,
        JobRequest::new(Kind::Change, Work::AnswerWhenOpen("change", gate.clone())),
    );
    // Both have begun while neither can end.
    let mut begun = [calls.recv().unwrap().0, calls.recv().unwrap().0];
    begun.sort_unstable();
    assert_eq!(begun, ["change", "preview"]);

    gate.cancel();

    assert_eq!(settle_one(&mut lanes).id, change);
    assert_eq!(settle_one(&mut lanes).id, preview);
}

#[test]
fn a_target_is_worked_on_once_at_a_time_in_all_lanes() {
    let (mut lanes, _calls) = create_lanes(JobSettings::default());
    let gate = CancelToken::new();
    let request = |lane| {
        JobRequest::new(lane, Work::AnswerWhenOpen("done", gate.clone())).with_target("file")
    };
    let first = accept(&mut lanes, request(Kind::Change));

    assert_eq!(
        lanes.start(request(Kind::Change)),
        JobStart::DuplicateTarget(first)
    );
    assert_eq!(
        lanes.start(request(Kind::Preview)),
        JobStart::DuplicateTarget(first)
    );
    assert_eq!(lanes.num_unsettled(), 1);

    gate.cancel();
    assert_eq!(settle_one(&mut lanes).id, first);
    let second = accept(&mut lanes, request(Kind::Change));
    assert!(first < second);
}

#[test]
fn only_marked_jobs_hold_quitting() {
    let (mut lanes, _calls) = create_lanes(JobSettings::default());
    let gate = CancelToken::new();
    for _ in 0..2 {
        let work = Work::AnswerWhenOpen("change", gate.clone());
        accept(
            &mut lanes,
            JobRequest::new(Kind::Change, work).holding_quit(),
        );
    }
    accept(
        &mut lanes,
        JobRequest::new(Kind::Preview, Work::AnswerWhenOpen("preview", gate.clone())),
    );

    assert_eq!(
        format!("{lanes:?}"),
        "JobLanes { num_unsettled: 3, num_holding_quit: 2 }"
    );
    gate.cancel();
    assert_eq!(settle_one(&mut lanes).result.unwrap(), "change");
    assert_eq!(lanes.num_holding_quit(), 1);
}

#[test]
fn a_dead_worker_is_followed_by_one_that_finds_out() {
    let (mut lanes, calls) = create_lanes(JobSettings::default());
    let first = accept(
        &mut lanes,
        JobRequest::new(Kind::Change, Work::PanicOnRun).with_target("file"),
    );
    accept(
        &mut lanes,
        JobRequest::new(Kind::Change, Work::Answer("second")),
    );

    let settlement = settle_one(&mut lanes);

    assert_eq!(settlement.id, first);
    assert_eq!(settlement.result.unwrap(), "found out");
    assert!(settlement.is_reconciled);
    let settlement = settle_one(&mut lanes);
    assert!(!settlement.is_reconciled);
    drop(lanes);
    assert_eq!(
        calls.iter().collect::<Vec<_>>(),
        [
            ("panics once", JobMode::Run),
            ("panics once", JobMode::Reconcile),
            ("second", JobMode::Run)
        ]
    );
}

#[test]
fn two_dead_workers_settle_the_job_with_the_error() {
    let (mut lanes, calls) = create_lanes(JobSettings::default());
    accept(&mut lanes, JobRequest::new(Kind::Change, Work::PanicAlways));
    let second = accept(
        &mut lanes,
        JobRequest::new(Kind::Change, Work::Answer("second")),
    );

    let settlement = settle_one(&mut lanes);

    assert!(settlement.is_reconciled);
    assert!(matches!(
        settlement.result,
        Err(TaskError::Panicked { message: Some(message) }) if message == "died"
    ));
    assert_eq!(settle_one(&mut lanes).id, second);
    drop(lanes);
    let modes: Vec<_> = calls.iter().map(|(_, mode)| mode).collect();
    assert_eq!(modes, [JobMode::Run, JobMode::Reconcile, JobMode::Run]);
}

#[test]
fn a_thread_that_would_not_start_counts_as_a_dead_worker() {
    refusal::script(&[true]);
    let (mut lanes, calls) = create_lanes(JobSettings::default());
    accept(&mut lanes, JobRequest::new(Kind::Change, Work::Answer("")));

    let settlement = settle_one(&mut lanes);

    assert!(settlement.is_reconciled);
    assert_eq!(calls.recv().unwrap().1, JobMode::Reconcile);

    refusal::script(&[true, true]);
    accept(&mut lanes, JobRequest::new(Kind::Change, Work::Answer("")));
    assert!(matches!(
        settle_one(&mut lanes).result,
        Err(TaskError::Start { .. })
    ));
}

#[test]
fn a_drop_waits_for_a_running_change_and_starts_nothing() {
    let (mut lanes, calls) = create_lanes(JobSettings { drop_wait: LONG });
    let gate = CancelToken::new();
    accept(
        &mut lanes,
        JobRequest::new(Kind::Change, Work::AnswerWhenOpen("change", gate.clone())).holding_quit(),
    );
    accept(
        &mut lanes,
        JobRequest::new(Kind::Change, Work::Answer("queued")).holding_quit(),
    );
    assert_eq!(calls.recv().unwrap().0, "change");
    gate.cancel();

    drop(lanes);

    // The worker is gone, and with it the sender: the running job has ended
    // and the queued one never began.
    assert!(calls.recv().is_err());
}

#[test]
fn a_drop_does_not_wait_for_a_preview_or_past_its_limit() {
    let gate = CancelToken::new();
    let (mut lanes, calls) = create_lanes(JobSettings { drop_wait: LONG });
    accept(
        &mut lanes,
        JobRequest::new(Kind::Preview, Work::AnswerWhenOpen("preview", gate.clone())),
    );
    calls.recv().unwrap();
    drop(lanes);

    let settings = JobSettings {
        drop_wait: Duration::ZERO,
    };
    let (mut lanes, calls) = create_lanes(settings);
    accept(
        &mut lanes,
        JobRequest::new(Kind::Change, Work::AnswerWhenOpen("change", gate.clone())).holding_quit(),
    );
    calls.recv().unwrap();
    drop(lanes);

    // Neither drop could have waited for its job: the gate opens only now.
    gate.cancel();
}
```

In `crates/avandar-tui-tasks/tests/private_text.rs`, replace:

```rust
    InputQueue, LastGood, LatestValue, TakeOnce, Task, TaskError, TaskStart, TaskStatus,
    WatchStatus,
```

with:

```rust
    InputQueue, JobLanes, JobRequest, JobSettings, JobStart, LastGood, LatestValue, TakeOnce, Task,
    TaskError, TaskStart, TaskStatus, WatchStatus,
```

In `crates/avandar-tui-tasks/tests/private_text.rs`, after:

```rust
    });
}
```

add:

```rust

#[test]
fn lanes_and_settlements_do_not_show_requests_or_panics() {
    let mut lanes = JobLanes::new(JobSettings::default(), |_: &str, _| panic!("{MARKER}"));
    let request = JobRequest::<_, &str, _>::new(0, MARKER).with_target(MARKER);
    assert!(matches!(lanes.start(request), JobStart::Accepted(_)));
    assert_silent(&lanes);

    let settlement = loop {
        match lanes.collect() {
            Some(settlement) => break settlement,
            None => std::thread::yield_now(),
        }
    };
    let () = settlement.result.as_ref().copied().unwrap_or_default();
    assert_silent(&settlement);
}
```

In `crates/avandar-tui-tasks/tests/settings.rs`, replace:

```rust
use avandar_tui_tasks::{ValueDebounceSettings, WatchSettings};
```

with:

```rust
use avandar_tui_tasks::{JobSettings, ValueDebounceSettings, WatchSettings};
```

In `crates/avandar-tui-tasks/tests/settings.rs`, after:

```rust
    assert_ne!(settings, ValueDebounceSettings::default());
}
```

add:

```rust

#[test]
fn a_drop_waits_two_seconds_for_changes_unless_told_otherwise() {
    let mut settings = JobSettings::default();
    assert_eq!(settings.drop_wait, Duration::from_secs(2));

    settings.drop_wait = SHORT;

    assert_ne!(settings, JobSettings::default());
}
```

In `crates/avandar-tui-tasks/tests/send_sync.rs`, replace:

```rust
use avandar_tui_tasks::{CancelToken, LatestValue, TakeOnce, Task, Watch};
```

with:

```rust
use avandar_tui_tasks::{CancelToken, JobLanes, LatestValue, TakeOnce, Task, Watch};
```

In `crates/avandar-tui-tasks/tests/send_sync.rs`, after:

```rust
    assert_send::<Watch<u8>>();
}
```

add:

```rust

#[test]
fn lanes_can_move_to_another_thread() {
    assert_send::<JobLanes<u8, u8, OneThreadAtATime, OneThreadAtATime>>();
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-tasks`

Expected: FAIL, does not compile: "unresolved imports `jobs::JobId`,
`jobs::JobLanes`" and the other names from `jobs`.

- [ ] **Step 3: Write the lanes**

A lane keeps the request while its worker runs. When the worker dies, the lane
calls it once more with `JobMode::Reconcile`, and that answer settles the job
whatever it is, so nothing can run twice.

In `crates/avandar-tui-tasks/src/jobs/mod.rs`, before:

```rust
#[cfg(test)]
```

add:

```rust
mod lane;
mod request;

use std::{collections::BTreeMap, fmt, sync::Arc};

use lane::{Job, Lane, WorkFunction};
pub use request::{JobId, JobMode, JobRequest, JobSettings, JobSettlement, JobStart};

use crate::worker::wait_for_all;

/// Queues that each run one job at a time, side by side.
///
/// A lane is any value of the app's own type and exists once a job names it.
/// Jobs in one lane start and settle in the order they were queued. Between
/// lanes there is no order in time.
///
/// Dropping the lanes never starts what is queued. It waits up to
/// [`JobSettings::drop_wait`] for running jobs that hold quitting. Ask
/// [`Self::num_holding_quit`] first and let the person decide.
///
/// ```
/// use avandar_tui_tasks::{JobLanes, JobMode, JobRequest, JobSettings, JobStart};
///
/// let mut lanes = JobLanes::new(JobSettings::default(), |file: String, mode| match mode {
///     JobMode::Run => format!("saved {file}"),
///     JobMode::Reconcile => format!("looked at {file}"),
/// });
/// let request = JobRequest::new("changes", "a.txt".to_owned())
///     .with_target("a.txt")
///     .holding_quit();
/// let JobStart::Accepted(id) = lanes.start(request) else {
///     panic!("nothing else works on this file");
/// };
///
/// // In an app this is one pass of its loop, which never waits here.
/// let settlement = loop {
///     match lanes.collect() {
///         Some(settlement) => break settlement,
///         None => std::thread::yield_now(),
///     }
/// };
/// assert_eq!(settlement.id, id);
/// assert_eq!(settlement.result.unwrap(), "saved a.txt");
/// ```
pub struct JobLanes<L, K, R, S> {
    settings: JobSettings,
    work_function: WorkFunction<R, S>,
    lanes: BTreeMap<L, Lane<K, R, S>>,
    num_accepted: u64,
}

impl<L, K, R, S> JobLanes<L, K, R, S>
where
    L: Ord + Clone,
    K: PartialEq,
    R: Clone + Send + 'static,
    S: Send + 'static,
{
    /// `worker` runs on a thread per job and may be called from two lanes at
    /// once.
    #[must_use]
    pub fn new(
        settings: JobSettings,
        worker: impl Fn(R, JobMode) -> S + Send + Sync + 'static,
    ) -> Self {
        Self {
            settings,
            work_function: Arc::new(worker),
            lanes: BTreeMap::new(),
            num_accepted: 0,
        }
    }

    /// Queues a job, and starts it when its lane is free.
    pub fn start(&mut self, request: JobRequest<L, K, R>) -> JobStart {
        if let Some(id) = self.id_working_on(request.target.as_ref()) {
            return JobStart::DuplicateTarget(id);
        }
        self.num_accepted += 1;
        let id = JobId(self.num_accepted);
        let job = Job {
            id,
            target: request.target,
            work: request.work,
            is_holding_quit: request.is_holding_quit,
        };
        self.lanes
            .entry(request.lane)
            .or_insert_with(Lane::new)
            .push(job, &self.work_function);
        JobStart::Accepted(id)
    }

    /// One settled job, if there is one, and starts what was waiting behind
    /// it. Never waits. Call it until it returns `None`.
    pub fn collect(&mut self) -> Option<JobSettlement<S>> {
        let (name, settlement) = self.lanes.iter_mut().find_map(|(name, lane)| {
            let settlement = lane.collect(&self.work_function)?;
            Some((lane.is_empty().then(|| name.clone()), settlement))
        })?;
        if let Some(name) = name {
            self.lanes.remove(&name);
        }
        Some(settlement)
    }

    /// Jobs running or waiting.
    #[must_use]
    pub fn num_unsettled(&self) -> usize {
        self.jobs().count()
    }

    /// Of those, the ones that should finish before the app quits.
    #[must_use]
    pub fn num_holding_quit(&self) -> usize {
        self.count_holding_quit()
    }

    fn id_working_on(&self, target: Option<&K>) -> Option<JobId> {
        let target = target?;
        self.jobs()
            .find(|job| job.target.as_ref() == Some(target))
            .map(|job| job.id)
    }
}

impl<L, K, R, S> JobLanes<L, K, R, S> {
    /// Every job that has not settled.
    fn jobs(&self) -> impl Iterator<Item = &Job<K, R>> {
        self.lanes.values().flat_map(Lane::jobs)
    }

    fn count_holding_quit(&self) -> usize {
        self.jobs().filter(|job| job.is_holding_quit).count()
    }
}

impl<L, K, R, S> Drop for JobLanes<L, K, R, S> {
    fn drop(&mut self) {
        let workers: Vec<_> = self.lanes.values_mut().filter_map(Lane::let_go).collect();
        wait_for_all(&workers, self.settings.drop_wait);
    }
}

impl<L, K, R, S> fmt::Debug for JobLanes<L, K, R, S> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("JobLanes")
            .field("num_unsettled", &self.jobs().count())
            .field("num_holding_quit", &self.count_holding_quit())
            .finish()
    }
}

```

Create `crates/avandar-tui-tasks/src/jobs/request.rs`:

```rust
//! What goes into a lane and what comes out of it.

use std::time::Duration;

use crate::error::TaskError;

/// Names a job. Later jobs have greater ids, across all lanes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct JobId(pub(super) u64);

/// Why a worker is called.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobMode {
    /// Do the work.
    Run,
    /// An earlier worker for this same request died, and nobody knows how far
    /// it got. Find out what happened and report that. **Never do the work
    /// again.**
    Reconcile,
}

/// A request for a lane.
#[derive(Debug, Clone)]
pub struct JobRequest<L, K, R> {
    pub(super) lane: L,
    pub(super) target: Option<K>,
    pub(super) work: R,
    pub(super) is_holding_quit: bool,
}

impl<L, K, R> JobRequest<L, K, R> {
    /// `work` for `lane`.
    pub const fn new(lane: L, work: R) -> Self {
        Self {
            lane,
            target: None,
            work,
            is_holding_quit: false,
        }
    }

    /// Refuses the job while another one with an equal target is unsettled.
    #[must_use]
    pub fn with_target(self, target: K) -> Self {
        Self {
            target: Some(target),
            ..self
        }
    }

    /// Counts the job in [`JobLanes::num_holding_quit`]. For work that
    /// changes something.
    ///
    /// [`JobLanes::num_holding_quit`]: crate::JobLanes::num_holding_quit
    #[must_use]
    pub const fn holding_quit(mut self) -> Self {
        self.is_holding_quit = true;
        self
    }
}

/// What happened to a request.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobStart {
    /// The job runs now or waits its turn.
    Accepted(JobId),
    /// Refused: this job already works on the same target.
    DuplicateTarget(JobId),
}

/// How one job ended.
#[derive(Debug)]
pub struct JobSettlement<S> {
    /// The job.
    pub id: JobId,
    /// What the worker returned, or why there is nothing. With an error, what
    /// happened to the work is **unknown**, not undone.
    pub result: Result<S, TaskError>,
    /// Whether the answer comes from a [`JobMode::Reconcile`] run.
    pub is_reconciled: bool,
}

/// How lanes behave. Change the fields of a default value.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobSettings {
    /// How long a drop waits for running jobs that hold quitting. Default
    /// 2 s.
    pub drop_wait: Duration,
}

impl Default for JobSettings {
    fn default() -> Self {
        Self {
            drop_wait: Duration::from_secs(2),
        }
    }
}
```

Create `crates/avandar-tui-tasks/src/jobs/lane.rs`:

```rust
//! One queue, which runs one job at a time.

use std::{collections::VecDeque, sync::Arc};

use super::request::{JobId, JobMode, JobSettlement};
use crate::worker::{Run, Worker};

/// The app's function, called on the thread of each job.
pub type WorkFunction<R, S> = Arc<dyn Fn(R, JobMode) -> S + Send + Sync>;

/// An accepted request.
pub struct Job<K, R> {
    pub id: JobId,
    pub target: Option<K>,
    pub work: R,
    pub is_holding_quit: bool,
}

/// The job whose turn it is.
struct RunningJob<K, R, S> {
    job: Job<K, R>,
    mode: JobMode,
    run: Run<S>,
}

/// A queue. While jobs wait, one of them runs.
pub struct Lane<K, R, S> {
    running: Option<RunningJob<K, R, S>>,
    waiting: VecDeque<Job<K, R>>,
}

impl<K, R, S> Lane<K, R, S> {
    pub const fn new() -> Self {
        Self {
            running: None,
            waiting: VecDeque::new(),
        }
    }

    /// Every job that has not settled.
    pub fn jobs(&self) -> impl Iterator<Item = &Job<K, R>> {
        self.running
            .iter()
            .map(|running| &running.job)
            .chain(&self.waiting)
    }

    pub const fn is_empty(&self) -> bool {
        self.running.is_none()
    }

    /// Lets go of the running job. Returns its thread when the job holds
    /// quitting. Jobs that wait are dropped without having started.
    pub fn let_go(&mut self) -> Option<Worker> {
        let running = self.running.take()?;
        let is_holding_quit = running.job.is_holding_quit;
        running.run.let_go().filter(|_| is_holding_quit)
    }
}

impl<K, R: Clone + Send + 'static, S: Send + 'static> Lane<K, R, S> {
    /// Queues `job` and starts it when nothing else runs.
    pub fn push(&mut self, job: Job<K, R>, work_function: &WorkFunction<R, S>) {
        self.waiting.push_back(job);
        if self.running.is_none() {
            self.start_waiting(work_function);
        }
    }

    /// The running job, if it settled. The one behind it starts.
    ///
    /// A worker that died is followed by one that finds out what it did. That
    /// one's answer settles the job, whatever it is.
    pub fn collect(&mut self, work_function: &WorkFunction<R, S>) -> Option<JobSettlement<S>> {
        let running = self.running.as_mut()?;
        let result = running.run.take_answer()?;
        if result.is_err() && running.mode == JobMode::Run {
            running.mode = JobMode::Reconcile;
            running.run = start_run(&running.job, JobMode::Reconcile, work_function);
            return None;
        }
        let settlement = JobSettlement {
            id: running.job.id,
            result,
            is_reconciled: running.mode == JobMode::Reconcile,
        };
        self.running = None;
        self.start_waiting(work_function);
        Some(settlement)
    }

    fn start_waiting(&mut self, work_function: &WorkFunction<R, S>) {
        self.running = self.waiting.pop_front().map(|job| RunningJob {
            run: start_run(&job, JobMode::Run, work_function),
            mode: JobMode::Run,
            job,
        });
    }
}

/// Starts a thread for `job`. The job keeps its request, in case this worker
/// dies.
fn start_run<K, R, S>(job: &Job<K, R>, mode: JobMode, work_function: &WorkFunction<R, S>) -> Run<S>
where
    R: Clone + Send + 'static,
    S: Send + 'static,
{
    let (work, work_function) = (job.work.clone(), Arc::clone(work_function));
    Run::start("tasks-job", move |_| work_function(work, mode))
}

#[cfg(test)]
impl<K, R, S> Lane<K, R, S> {
    /// Waits until the running job has an answer.
    pub fn wait_for_answer(&self, limit: std::time::Duration) {
        if let Some(running) = &self.running {
            assert!(running.run.has_ended_within(limit), "the job did not end");
        }
    }
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-tasks`

Expected: PASS, 61 tests in the crate, 5 in `private_text`, 3 in `send_sync`, 3
in `settings`, 8 in the docs.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-tasks
git commit -m "feat(tasks): queue jobs in lanes and reconcile dead workers"
```

### Task 8: `PendingChanges`

**Files:**

- Create: `src/jobs/pending.rs`
- Change: `src/lib.rs`, `src/jobs/mod.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-tasks/src/lib.rs`, replace:

```rust
pub use jobs::{JobId, JobLanes, JobMode, JobRequest, JobSettings, JobSettlement, JobStart};
```

with:

```rust
pub use jobs::{
    JobId, JobLanes, JobMode, JobRequest, JobSettings, JobSettlement, JobStart, PendingChanges,
};
```

In `crates/avandar-tui-tasks/src/jobs/mod.rs`, after:

```rust
mod lane;
```

add:

```rust
mod pending;
```

In `crates/avandar-tui-tasks/src/jobs/mod.rs`, after:

```rust
use lane::{Job, Lane, WorkFunction};
```

add:

```rust
pub use pending::PendingChanges;
```

Create `crates/avandar-tui-tasks/src/jobs/pending.rs`:

```rust
//! Changes shown before they are known to be saved.

#[cfg(test)]
mod tests {
    use super::*;

    /// Three changes of three running jobs.
    fn three_changes() -> PendingChanges<&'static str> {
        let mut changes = PendingChanges::new();
        changes.insert(JobId(2), "b");
        changes.insert(JobId(1), "a");
        changes.insert(JobId(3), "c");
        changes
    }

    fn shown(changes: &PendingChanges<&'static str>) -> String {
        changes.apply_to(String::from("data"), |shown, change| {
            format!("{shown} {change}")
        })
    }

    #[test]
    fn changes_apply_from_the_oldest_job_to_the_newest() {
        assert_eq!(shown(&three_changes()), "data a b c");
        assert_eq!(shown(&PendingChanges::default()), "data");
    }

    #[test]
    fn a_confirmed_change_stays_until_a_snapshot_shows_it() {
        let mut changes = three_changes();
        changes.confirm(JobId(1));
        changes.confirm(JobId(2));
        assert_eq!(shown(&changes), "data a b c");

        changes.observe_snapshot(JobId(1));

        assert_eq!(shown(&changes), "data b c");
    }

    #[test]
    fn a_change_confirmed_after_its_snapshot_goes_at_once() {
        let mut changes = three_changes();
        changes.observe_snapshot(JobId(2));
        assert_eq!(shown(&changes), "data a b c");

        changes.confirm(JobId(1));
        changes.mark_uncertain(JobId(2));

        assert_eq!(shown(&changes), "data c");
    }

    #[test]
    fn a_failed_change_disappears_and_an_uncertain_one_waits() {
        let mut changes = three_changes();
        changes.roll_back(JobId(1));
        changes.mark_uncertain(JobId(2));
        assert_eq!(shown(&changes), "data b c");

        changes.observe_snapshot(JobId(2));

        assert_eq!(shown(&changes), "data c");
        assert!(!changes.is_empty());
    }

    #[test]
    fn a_reload_of_its_own_keeps_what_still_runs() {
        let mut changes = three_changes();
        changes.confirm(JobId(1));
        changes.mark_uncertain(JobId(2));

        changes.observe_reload();

        assert_eq!(shown(&changes), "data c");
        changes.confirm(JobId(3));
        assert_eq!(shown(&changes), "data c");
        changes.observe_reload();
        assert!(changes.is_empty());
    }

    #[test]
    fn a_late_old_snapshot_moves_nothing_backward() {
        let mut changes = three_changes();
        changes.observe_snapshot(JobId(3));
        changes.observe_snapshot(JobId(1));

        changes.confirm(JobId(3));

        assert_eq!(shown(&changes), "data a b");
    }
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-tasks`

Expected: FAIL, does not compile: "unresolved import
`pending::PendingChanges`".

- [ ] **Step 3: Write the overlay**

A snapshot can arrive before the settlement of a job it already shows. The
overlay remembers how far the data goes, so such a change disappears the moment
it is confirmed.

In `crates/avandar-tui-tasks/src/jobs/pending.rs`, after:

```rust
//! Changes shown before they are known to be saved.
```

add:

```rust

use std::collections::BTreeMap;

use super::request::JobId;

/// Changes shown before they are known to be saved, laid over the last data
/// the app read.
///
/// Call [`Self::mark_uncertain`] for a settlement whose result is an error. A
/// snapshot covers the jobs before it only when they ran one after another, so
/// changes that share one of these go through one lane.
#[derive(Debug, Clone)]
pub struct PendingChanges<C> {
    /// In the order of the jobs, oldest first.
    changes: BTreeMap<JobId, PendingChange<C>>,
    /// The newest job whose effect the data is known to show.
    shown_through: Option<JobId>,
}

#[derive(Debug, Clone)]
struct PendingChange<C> {
    change: C,
    is_running: bool,
}

impl<C> PendingChanges<C> {
    /// No change is pending.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            changes: BTreeMap::new(),
            shown_through: None,
        }
    }

    /// Shows `change` for a job that was just accepted.
    pub fn insert(&mut self, id: JobId, change: C) {
        self.changes.insert(
            id,
            PendingChange {
                change,
                is_running: true,
            },
        );
    }

    /// The job succeeded. The change stays until the data shows it.
    pub fn confirm(&mut self, id: JobId) {
        self.settle(id);
    }

    /// The job failed and changed nothing: the change disappears.
    pub fn roll_back(&mut self, id: JobId) {
        self.changes.remove(&id);
    }

    /// Nobody knows whether the job took effect. The change stays until the
    /// data answers.
    pub fn mark_uncertain(&mut self, id: JobId) {
        self.settle(id);
    }

    /// The app read fresh data on its own. Confirmed and uncertain changes
    /// disappear, and jobs still running keep theirs.
    pub fn observe_reload(&mut self) {
        self.changes.retain(|_, pending| pending.is_running);
    }

    /// Data arrived that was read after job `through` finished. Confirmed and
    /// uncertain changes up to that job disappear, including ones confirmed
    /// later.
    pub fn observe_snapshot(&mut self, through: JobId) {
        self.shown_through = self.shown_through.max(Some(through));
        let shown_through = self.shown_through;
        self.changes
            .retain(|id, pending| pending.is_running || Some(*id) > shown_through);
    }

    /// `data` with every pending change applied, oldest job first.
    pub fn apply_to<D>(&self, data: D, mut apply: impl FnMut(D, &C) -> D) -> D {
        self.changes
            .values()
            .fold(data, |data, pending| apply(data, &pending.change))
    }

    /// Whether no change is pending.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }

    /// The job ended. Its change goes when the data shows the job already,
    /// and waits for the data otherwise.
    fn settle(&mut self, id: JobId) {
        if Some(id) <= self.shown_through {
            self.changes.remove(&id);
        } else if let Some(pending) = self.changes.get_mut(&id) {
            pending.is_running = false;
        }
    }
}

impl<C> Default for PendingChanges<C> {
    fn default() -> Self {
        Self::new()
    }
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-tasks`

Expected: PASS, 67 tests in the crate, 5 in `private_text`, 3 in `send_sync`, 3
in `settings`, 8 in the docs.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-tasks
git commit -m "feat(tasks): show changes before they are known to be saved"
```

### Task 9: Finish

**Files:**

- Create: `crates/avandar-tui-tasks/README.md`, `docs/tasks.md`
- Change: `crates/avandar-tui-tasks/src/lib.rs`, `docs/architecture.md`
- Delete: `docs/plans/m6-tasks-core.md`

- [ ] **Step 1: Write the docs**

The README's example is compiled and run with the crate's doc tests.

Create `crates/avandar-tui-tasks/README.md`:

````markdown
# avandar-tui-tasks

Background work for terminal apps, on plain threads. The app owns its event
loop: it starts work, goes on drawing, and collects what is there on each pass.
Nothing it calls on that path waits.

It has no dependencies, draws nothing, and is of use to any program with a
loop. If your app already runs on an async runtime and never blocks its
drawing, you may not need it.

| To | Use |
| --- | --- |
| Run one check or read at a time, and cancel it | `Task` |
| Keep showing the last good reading while a new one is on its way | `LastGood` |
| Keep a value fresh on a thread | `Watch`, read through `LatestValue` |
| Hand a request from one thread to another, once | `TakeOnce` |
| Act after events go quiet, or after a value holds still | `Debouncer`, `ValueDebouncer` |
| Queue changes that outlive their dialog, and show them early | `JobLanes`, `PendingChanges` |
| Keep what was typed before its question is ready | `InputQueue` |

```rust
use avandar_tui_tasks::{LastGood, Task, TaskStatus};

let mut readings = LastGood::new();
let mut task = Task::new();

// The app wants a fresh reading. Asking twice starts one.
let _ = task.start(|_token| 6 * 7);
readings.start_refresh();

// One pass of the app's loop.
loop {
    match task.collect() {
        TaskStatus::Finished(value) => break readings.record_success(value),
        TaskStatus::Failed(error) => break readings.record_failure(error.to_string()),
        _ => std::thread::yield_now(), // draw, and wait for input
    }
}
assert_eq!(readings.get(), Some(&42));
```

## What holds everywhere

- **Reading a result never waits.** Time is an argument, except in the parts
  whose job is a thread.
- **Every ending is a value.** A panic in background work, and a thread that
  would not start, come back from the call that collects the work.
- **Dropping stops the work** and returns within a time the settings state. A
  thread cannot be stopped from outside, so work looks at its `CancelToken`
  between steps.
- **Nothing private is printed.** `Debug` and errors show the length of typed
  text, notes and panic messages, never the text.

Your panic hook runs before a panic becomes a value, on the thread that
panicked. If it gives the terminal back, let it do so only for the thread that
owns the terminal.

Rust 1.88 or newer. macOS, Linux and Windows are all tested.

## License

MIT.
````

In `crates/avandar-tui-tasks/src/lib.rs`, replace:

```rust

#![cfg_attr(docsrs, feature(doc_cfg))]
```

with:

```rust
//!
//! The app owns its event loop. It starts work, goes on drawing, and on each
//! pass of the loop collects what is there. Nothing it calls on that path
//! waits, and every way work can end arrives as a value.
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
//! - Time is an argument, except in parts whose job is a thread. A part with a
//!   `next_deadline` says when it wants to be called again.
//! - Threads are named, and each part's docs say how many it starts: [`Task`]
//!   one per start, [`Watch`] one, [`JobLanes`] one per running job.
//! - Work and results are `Send + 'static`. The app's state stays on its own
//!   thread.
//! - Nothing of the app's runs under a lock.
//! - `Debug` and `Display` never show text that came from somewhere else, such
//!   as typed input or a panic's message. They show its length.
//!
//! # Panics in background work
//!
//! A panic becomes a [`TaskError`] or a [`WatchStatus`] after the panic hook
//! has run, on the thread that panicked. A hook that gives the terminal back
//! must therefore do so only for the thread that owns the terminal. In a build
//! with `panic = "abort"` a panic ends the app, as it always does there.

#![cfg_attr(docsrs, feature(doc_cfg))]

/// Compiles the README's example.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;
```

Create `docs/tasks.md`:

```markdown
# Background work

`avandar-tui-tasks` runs what a terminal app must not wait for. The app keeps
its loop. It starts work, goes on drawing, and on each pass collects what is
there. The crate's types and their contracts are in its rustdoc. This page says
which part is for what, and the rules they share.

## Which part

| The app wants to | Part | What the app keeps |
| --- | --- | --- |
| Run one check or read, and refuse a second one while it is pending | `Task` | What the result means |
| Go on showing the last reading while a new one is on its way or failed | `LastGood` | Starting the reading, and its wording |
| Keep a value fresh without asking for it | `Watch` | The function that computes it |
| Read that value from another thread, or feed it by hand in a test | `LatestValue` | |
| Leave a request that another thread takes once | `TakeOnce` | What a request is |
| Act once after a burst of events | `Debouncer` | What counts as an event |
| Act once a value holds still, and try again after a failure | `ValueDebouncer` | The attempt |
| Change something without holding the dialog open | `JobLanes` | The work, and how to find out what a dead worker did |
| Show a change before it is known to be saved | `PendingChanges` | How a change alters the data |
| Let people type ahead of the next question | `InputQueue` | The question and its frame |

`Task` may overlap with itself after a cancel, because a thread cannot be
stopped from outside. Work that must not overlap goes through a lane.

## On each pass of the loop

1. Collect: `Task::collect`, `JobLanes::collect` until it returns `None`,
   `Watch::latest`.
2. Tick what waits for time: `Debouncer::tick`, `ValueDebouncer::is_due`.
3. Draw.
4. Wait for input no longer than the nearest `next_deadline()`, and no longer
   than the app is willing to leave a finished result lying there. Nothing
   wakes the app when background work has news.

## Rules every part follows

- **Nothing waits** except stopping and dropping, and those have a bound in the
  settings. A cancel never waits, because it happens on a key press.
- **Nothing of the app's runs under a lock**: no closure, destructor, clone,
  comparison or `Debug`. Values are moved in and out of `slot.rs`, and what a
  call replaces is dropped after the lock is free. So no lock is poisoned
  halfway through a change, and a poisoned one is used again.
- **A panic is a value.** `worker.rs` is the only place that starts a thread.
  It catches what the app's code does there, including a result whose
  destructor panics when nobody takes it.
- **Private text stays private.** Typed input, notes and panic messages appear
  in `Debug`, `Display` and errors as lengths. Values of the app's own types
  print through the app's own `Debug`.

## Jobs whose worker died

A worker can die after it changed something and before it said so. Running the
request again could do it twice, so the lane calls the worker once more with
the same request and `JobMode::Reconcile`: find out what happened and report
that. If that one dies too, the job settles with an error, which means
"unknown", not "undone". The matching change is then marked uncertain, and
stays on screen until fresh data answers.

## Panic hooks

Rust runs the process's panic hook before a panic becomes a value here, on the
thread that panicked. A hook that gives the terminal back must do so only for
the thread that owns the terminal, or the app goes on drawing into a restored
one.

## Tests

Layers 1 and 2 of [testing.md](testing.md): the crate neither reads nor writes
a terminal. No test sleeps. Threads meet through channels and tokens, and time
is an `Instant` the test makes up. The slot's test has two producers and a
taker at full speed, and checks that no request is lost, doubled or split.
```

In `docs/architecture.md`, after:

```text
├── avandar-tui-kit/    the umbrella crate: re-exports the others behind features
```

add:

```text
├── avandar-tui-tasks/  background work on threads: tasks, watchers, debouncers, jobs
```

In `docs/architecture.md`, before:

```text
├── terminals.md        the first-class terminals and platforms, and what each does
```

add:

```text
├── tasks.md            background work: which part for what, and the rules they share
```

In `docs/architecture.md`, before:

```markdown
## Public READMEs and crate docs
```

add:

```markdown
## avandar-tui-tasks

[Background work](tasks.md) for a UI that must never wait: a cancellable task,
the last good reading, a watcher, two debouncers, job lanes with changes shown
before they are saved, and input typed ahead. Every part is called by the app
and returns values. The ones that need time to pass take an `Instant`, and the
ones whose job is a thread say how many they start.

`slot.rs` and `worker.rs` are private and hold the two things that are easy to
get wrong: a value handed between threads without any of the app's code running
under the lock, and a thread whose panic becomes a value.

The crate uses the standard library alone. It is not published and not in the
umbrella until it can also run child processes.

```

- [ ] **Step 2: Run the mechanical checks**

Run:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps
just lint-targets
./scripts/ci/check-features.sh
```

Expected: all succeed. `avandar-tui-tasks` has 67 tests in the crate, 11 from
outside it and 9 in its docs, and `check-features.sh` lists it. If one fails,
fix what it reports, then run all of them again.

- [ ] **Step 3: Check that nothing came along**

Run: `cargo tree -p avandar-tui-tasks -e normal --all-features`

Expected: one line, the crate itself.

- [ ] **Step 4: Look for races**

Every test that uses threads is in the crate's own test binary. Run it many
times:

```sh
for run in $(seq 1 100); do
  cargo test -q -p avandar-tui-tasks --lib >/dev/null 2>&1 || echo "run $run failed"
done
```

Expected: no output. A failure here is a bug in the code or in the test. Never
run it again until it passes.

This slice touches no terminal, so layers 3 to 6 do not apply. Layer 7 is CI in
Step 6, where the same tests run on Windows.

- [ ] **Step 5: Delete this plan**

Run: `git rm docs/plans/m6-tasks-core.md`

- [ ] **Step 6: Commit, push and read CI**

```sh
git add crates/avandar-tui-tasks docs/tasks.md docs/architecture.md
git commit -m "docs(tasks): describe the background work crate"
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: every job succeeds. In the Windows job, "Clippy, tests, and docs" and
the build at Rust 1.88 both show `avandar_tui_tasks` with 67 passed.

Landing gives `m6-tasks-process` its base. No app uses the crate before that
slice has landed too.
