# `avandar-tui-tasks` spec

Background work a terminal UI needs: one task that can be cancelled, the last
good reading, a value kept fresh by a watcher, settling, queued jobs whose
changes show before they are saved, input typed ahead of a question, and child
processes that never outlive their handle.

It follows [`architecture.md`](architecture.md) for conventions and
[`roadmap.md`](roadmap.md) for what crosses a crate boundary. Its first users
are huckleberry-cli (`jpsyx/huckleberry-cli`) and dif (`AvandarLabs/avandar`,
under `apps/difit-wrapper/`), then brain (`jpsyx/brain`). It is built in two
slices: everything on threads in `m6-tasks-core`, then child processes and the
async forms in `m6-tasks-process`.

## Goals

1. **The UI never waits.** Everything the app calls on a pass of its loop
   returns at once, whatever the background work is doing.
2. **A result is always a value.** A panic, a thread that would not start, a
   child that ran too long: each comes back from the call that collects the
   work. Nothing is lost and nothing takes the app down.
3. **Work has an owner.** Dropping the owner ends the work, within a stated
   time, and leaves no child process behind.
4. **No work happens twice by accident.** A job whose worker died is checked,
   not repeated.
5. **Plain threads by default.** An app with no async runtime compiles none.

## Non-goals

- A thread pool, a scheduler, priorities or work stealing.
- A runtime. The async forms run on the runtime the app already has.
- Interactive children: writing to a child's input after it started, or a
  terminal for it. Embedded programs belong to `avandar-tui-pty`.
- A polite shutdown for background children. They are ended at once. The pane
  has a staged shutdown, because people work inside it.
- Detached processes. They are a [documented pattern](#detached-processes).
- File watching, retries with growing delays, HTTP.
- Drawing. The crate does not depend on ratatui or crossterm.

## Dependencies and features

| Dependency | When | Why |
| --- | --- | --- |
| none | always | Standard threads, channels and locks |
| `process-wrap` 11.1 | `process` | A child in a process group on Unix and in a job object on Windows, behind one API. No default features: `std`, `process-group`, `job-object`, `kill-on-drop`, `creation-flags`. |
| `rustix` 1 with `process` | `process`, Unix only | Seeing that a child exited without collecting its status. Already in the workspace for the mouse lab. |
| `tokio` 1 | `tokio` | `rt`, `sync` and `time` only |

| Feature | Adds |
| --- | --- |
| `process` | `Process`, `run_process` and their types |
| `tokio` | `AsyncTask`, `AsyncWatch` |
| both | `AsyncProcess` |

No default feature. `process` brings `nix` 0.32 on Unix through
`process-wrap`, beside the `nix` 0.28 of the pty crate, and the `windows`
crate on Windows. Neither type is public. Every dependency's own floor is at
or below Rust 1.88 with every feature on, and CI's 1.88 build checks it.

## Modules

| Module | Holds |
| --- | --- |
| `cancel` | `CancelToken` |
| `error` | `TaskError` |
| `task` | `Task<T>`, `TaskStatus<T>`, `TaskStart` |
| `last_good` | `LastGood<T>` |
| `watch` | `Watch<T>`, `LatestValue<T>`, `TakeOnce<T>` |
| `debounce` | `Debouncer`, `ValueDebouncer<T>` |
| `jobs` | `JobLanes<L, K, R, S>`, `PendingChanges<C>` |
| `input_queue` | `InputQueue<I, F>` |
| `process` | `Process`, `run_process`, settings, output, `ProcessError` |
| `asynchronous` | The three async forms |

```
src/
├── lib.rs                 re-exports, crate docs
├── cancel.rs
├── error.rs
├── worker.rs              private: a named thread, its token, a finished latch
├── task.rs
├── last_good.rs
├── watch/                 mod.rs (Watch), latest.rs, take_once.rs
├── debounce/              mod.rs (Debouncer), value.rs
├── jobs/                  mod.rs (JobLanes), request.rs, lane.rs, pending.rs
├── input_queue.rs
├── process/
│   ├── mod.rs             Process
│   ├── settings.rs  output.rs  error.rs
│   ├── decision.rs        pure: what to do next, from what is known
│   ├── capture.rs         pure: limits and line splitting
│   ├── streams.rs         reader and writer threads
│   ├── run.rs             run_process
│   └── group/             mod.rs, unix.rs, windows.rs
└── asynchronous/          mod.rs, task.rs, watch.rs, process.rs
examples/process_fixture.rs    the child the tests start
tests/                         process_children.rs, async_process.rs
```

Each file stays under 400 lines and each function under 45. `group` is the
only place with platform branches. Every public type is re-exported from the
crate root, so an app writes `avandar_tui_kit::tasks::Task`.

## Rules for every part

- **Reading a result never waits.** Methods called `collect`, `latest`, `poll`
  and `take` return at once.
- **Time is an argument**, except inside the parts whose job is a thread
  (`Watch`, `run_process`, the async forms). Their docs say so.
- **Threads are named and counted.** Each constructor or start method says how
  many threads it starts: `Task` one per start, `Watch` one, `JobLanes` one
  per running job, `Process` one per captured or streamed output and one while
  it writes input.
- **Work and results are `Send + 'static`.** The app's own state never crosses
  a thread: the work takes what it needs by value.
- **A poisoned lock is recovered**, not reported. Every shared value is
  replaced whole and app code never runs while a lock is held, so a lock can
  only be poisoned by the destructor of an old value.
- **A panic becomes a value after the panic hook has run.** See
  [what this crate needs from others](#what-this-crate-needs-from-others). In
  a build with `panic = "abort"` a panic ends the app, as it always does
  there.

## Cancelling and errors

```rust
/// A request to stop, shared between the owner of some work and the work.
///
/// Clones share one request. It cannot be taken back: new work gets a new
/// token.
#[derive(Debug, Clone, Default)]
pub struct CancelToken { /* private */ }

impl CancelToken {
    /// A token nobody has cancelled.
    pub fn new() -> Self;

    /// Asks the work to stop and wakes anything in [`Self::wait_timeout`].
    pub fn cancel(&self);

    /// Whether the work was asked to stop.
    pub fn is_cancelled(&self) -> bool;

    /// Waits for `duration`, or until cancelled. Returns whether the token is
    /// cancelled. Use it in place of a sleep inside background work.
    pub fn wait_timeout(&self, duration: Duration) -> bool;
}

/// Why background work gave no result.
#[non_exhaustive]
#[derive(Debug)]
pub enum TaskError {
    /// The system would not start a thread.
    Start { source: std::io::Error },
    /// The work panicked. The message is there when the panic carried text.
    Panicked { message: Option<String> },
    /// The runtime dropped the work before it finished.
    Cancelled,
    /// An async form was started outside a tokio runtime.
    NoRuntime,
}

impl Display for TaskError;
impl std::error::Error for TaskError; // source() is the io::Error of `Start`
```

`Cancelled` and `NoRuntime` come only from the async forms. Work the app
cancelled itself reports nothing, because the app no longer asks.

## `task`

At most one piece of work at a time, for a check or a read the app starts now
and collects later.

```rust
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
#[derive(Debug)]
pub struct Task<T> { /* private */ }

impl<T: Send + 'static> Task<T> {
    /// A task with nothing started. Dropping it waits up to 500 ms for work
    /// that was cancelled to notice.
    pub const fn new() -> Self;

    /// Changes how long a drop waits.
    pub const fn with_drop_wait(self, drop_wait: Duration) -> Self;

    /// Starts `work` on a new thread, unless earlier work is pending.
    ///
    /// `work` should look at the token between steps: a thread cannot be
    /// stopped from outside. A thread that cannot start is reported by the
    /// next [`Self::collect`].
    pub fn start(
        &mut self,
        work: impl FnOnce(&CancelToken) -> T + Send + 'static,
    ) -> TaskStart;

    /// The result, if there is one. Never waits.
    pub fn collect(&mut self) -> TaskStatus<T>;

    /// Whether work is running or its result is waiting.
    pub fn is_pending(&self) -> bool;

    /// Cancels the work and forgets its result, without waiting. New work may
    /// start at once.
    pub fn cancel(&mut self);
}

impl<T> Drop for Task<T>; // cancels, then waits within the drop wait
```

- **Cancel, then start.** The old thread may still run when the new one
  begins. Its result has nowhere to go, so an old answer can never be taken
  for a new one. Two runs can overlap: work that must not overlap with itself
  belongs in a [job lane](#jobs).
- **Drop** cancels everything this task started, including work cancelled
  earlier, and waits until those threads end or the drop wait is over. What is
  left finishes unwatched. The wait is what lets a cancelled
  `run_process` end its child before the app exits.
- `Default` is `new()`.

## `last_good`

```rust
/// The last successful reading, whether a new one is on its way, and what
/// went wrong last time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastGood<T> { /* private */ }

impl<T> LastGood<T> {
    /// Nothing read yet.
    pub const fn new() -> Self;
    /// The last good reading.
    pub const fn get(&self) -> Option<&T>;
    /// The last good reading, to change in place when a setting changes how
    /// it is read.
    pub const fn get_mut(&mut self) -> Option<&mut T>;
    /// Whether a reading is on its way.
    pub const fn is_refreshing(&self) -> bool;
    /// What the last failed reading said, until one succeeds.
    pub fn failure(&self) -> Option<&str>;

    /// A reading started. The old one and its failure note stay.
    pub const fn start_refresh(&mut self);
    /// A reading was given up with nothing to replace it.
    pub const fn cancel_refresh(&mut self);
    /// A reading succeeded: it replaces the old one and clears the failure.
    pub fn record_success(&mut self, value: T);
    /// A reading failed: the old one stays, with this note beside it.
    pub fn record_failure(&mut self, message: impl Into<String>);
}
```

A failure never takes the reading away. The holder does no reading itself: the
app calls it with what a task returned. `Default` is `new()`, with no bound on
`T`.

## `watch`

A value computed again and again on a thread, with the latest one there to
read, and a slot for one-off requests between threads.

```rust
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchSettings {
    /// Time between the end of one run and the start of the next. Default
    /// 1 s.
    pub interval: Duration,
    /// How long stopping waits for a run in progress. Default 2 s.
    pub stop_wait: Duration,
}

/// Whether a watcher still runs.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatchStatus {
    Running,
    /// Stopped by the app.
    Stopped,
    /// Its work panicked. The latest value stays readable.
    Panicked { message: Option<String> },
}

/// A thread that keeps one value fresh.
#[derive(Debug)]
pub struct Watch<T> { /* private */ }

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
    ) -> Result<Self, TaskError>;

    /// The latest value.
    pub fn latest(&self) -> Option<Arc<T>>;
    /// A handle to the latest value, for another thread.
    pub fn reader(&self) -> LatestValue<T>;
    /// Whether the thread still runs.
    pub fn status(&self) -> WatchStatus;
    /// Stops the thread, waiting up to `stop_wait`. Returns whether it ended
    /// in that time. Safe to call twice.
    pub fn stop(&mut self) -> bool;
}

impl<T> Drop for Watch<T>; // stop()

/// A shared slot holding the latest value. Clones share it.
#[derive(Debug)]
pub struct LatestValue<T> { /* private */ }

impl<T> LatestValue<T> {
    /// A slot with a starting value, which no watcher needs to feed.
    pub fn new(value: Option<T>) -> Self;
    /// The latest value.
    pub fn latest(&self) -> Option<Arc<T>>;
    /// Replaces the value.
    pub fn publish(&self, value: T);
}
impl<T> Clone for LatestValue<T>; // no bound on T
impl<T> Default for LatestValue<T>; // empty

/// A request one thread leaves and another takes, once. Clones share it.
#[derive(Debug)]
pub struct TakeOnce<T> { /* private */ }

impl<T> TakeOnce<T> {
    /// An empty slot.
    pub fn new() -> Self;
    /// Leaves a request. Returns the one it replaced, if nobody took it.
    pub fn put(&self, request: T) -> Option<T>;
    /// Leaves a request joined with one that is still waiting. `join` gets
    /// the waiting request first.
    pub fn put_joined(&self, request: T, join: impl FnOnce(T, T) -> T);
    /// Takes the request, leaving the slot empty.
    pub fn take(&self) -> Option<T>;
    /// Whether a request is waiting.
    pub fn is_waiting(&self) -> bool;
}
impl<T> Clone for TakeOnce<T>;
impl<T> Default for TakeOnce<T>;
```

- Values are handed out as `Arc<T>`, so reading a large one on every frame
  copies nothing, and two reads can be compared with `Arc::ptr_eq`.
- Runs never overlap. A slow run delays the next one.
- Stopping wakes a watcher that is waiting between runs at once. A run in
  progress gets the token and `stop_wait` to finish, and is then left behind.
- `put_joined` calls `join` after taking the waiting request out, so a panic
  inside it cannot poison the slot. The request being joined is lost then.

## `debounce`

Two pure state machines. One waits for events to go quiet. The other waits for
a value to stop changing, and paces what is done about it.

```rust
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
#[derive(Debug, Clone)]
pub struct Debouncer { /* private */ }

impl Debouncer {
    /// Settles once `window` has passed without an event.
    pub const fn new(window: Duration) -> Self;
    /// An event arrived: the window starts again.
    pub fn record_event(&mut self, now: Instant);
    /// When the window ends, or `None` with no event waiting.
    pub const fn next_deadline(&self) -> Option<Instant>;
    /// Settles when the window has ended.
    pub fn tick(&mut self, now: Instant) -> DebounceOutcome;
}

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueDebounceSettings {
    /// How long a value has to stay the same. Default 3 s.
    pub window: Duration,
    /// How long to wait after a failed attempt. Default 3 s.
    pub retry_delay: Duration,
}

/// Waits for a value to hold still, then says when to act on it and when to
/// try again.
#[derive(Debug, Clone)]
pub struct ValueDebouncer<T> { /* private */ }

impl<T: Clone + PartialEq> ValueDebouncer<T> {
    pub const fn new(settings: ValueDebounceSettings) -> Self;
    /// Records what the value is now. A different value starts the window
    /// again and is new work, even when it equals one handled before.
    pub fn observe(&mut self, value: &T, now: Instant);
    /// The value, once it has held still for the window. It stays settled
    /// until a different one is observed.
    pub fn settled_value(&self, now: Instant) -> Option<&T>;
    /// Whether the settled value still needs an attempt and no retry delay is
    /// running.
    pub fn is_due(&self, now: Instant) -> bool;
    /// Records an attempt. Success finishes this value. Failure starts the
    /// retry delay from `now`. Ignored when nothing has settled.
    pub fn record_attempt(&mut self, now: Instant, has_succeeded: bool);
    /// The next moment `is_due` can turn true.
    pub fn next_deadline(&self) -> Option<Instant>;
}
```

A window that ends exactly at `now` has ended. A deadline too far away to
represent never comes, and nothing overflows. An app that wants "time left"
subtracts `now` from `next_deadline()` with `saturating_duration_since`.

## `jobs`

Work that changes something, queued so that it outlives the dialog that
started it, and shown as done before it is.

```rust
/// Names a job. Later jobs have greater ids, across all lanes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct JobId(/* private */);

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
pub struct JobRequest<L, K, R> { /* private */ }

impl<L, K, R> JobRequest<L, K, R> {
    /// `work` for `lane`.
    pub const fn new(lane: L, work: R) -> Self;
    /// Refuses the job while another one with an equal target is unsettled.
    pub fn with_target(self, target: K) -> Self;
    /// Counts the job in [`JobLanes::num_holding_quit`]. For work that
    /// changes something.
    pub const fn holding_quit(self) -> Self;
}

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
    pub id: JobId,
    /// What the worker returned, or why there is nothing. With an error, what
    /// happened to the work is **unknown**, not undone.
    pub result: Result<S, TaskError>,
    /// Whether the answer comes from a [`JobMode::Reconcile`] run.
    pub is_reconciled: bool,
}

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobSettings {
    /// How long a drop waits for running jobs that hold quitting. Default
    /// 2 s.
    pub drop_wait: Duration,
}

/// Queues that each run one job at a time, side by side.
pub struct JobLanes<L, K, R, S> { /* private */ }

impl<L, K, R, S> JobLanes<L, K, R, S>
where
    L: Ord + Clone,
    K: PartialEq,
    R: Clone + Send + 'static,
    S: Send + 'static,
{
    /// `worker` runs on a thread per job and may be called from two lanes at
    /// once.
    pub fn new(
        settings: JobSettings,
        worker: impl Fn(R, JobMode) -> S + Send + Sync + 'static,
    ) -> Self;
    /// Queues a job, and starts it when its lane is free.
    pub fn start(&mut self, request: JobRequest<L, K, R>) -> JobStart;
    /// One settled job, if there is one, and starts what was waiting behind
    /// it. Never waits. Call it until it returns `None`.
    pub fn collect(&mut self) -> Option<JobSettlement<S>>;
    /// Jobs running or waiting.
    pub fn num_unsettled(&self) -> usize;
    /// Of those, the ones that should finish before the app quits.
    pub fn num_holding_quit(&self) -> usize;
}
```

- **Lanes.** A lane is any value of the app's own type and exists once a job
  names it. Jobs in one lane start and settle in the order they were queued.
  Between lanes there is no order in time. `collect` looks at lanes in the
  order of `L`, so the app puts its changes before its previews.
- **A worker that dies**, by a panic or a thread that would not start, is
  called once more with the same request and `JobMode::Reconcile`. Nothing is
  reported in between and the lane waits. If that one dies too, the job
  settles with the error and the lane moves on.
- **Ids outlive dialogs.** The app keeps what it needs under the id: the state
  of the dialog, the revision of the data it was looking at.
- **Dropping** the lanes never starts what is queued. It waits up to
  `drop_wait` for running jobs that hold quitting. An app asks
  `num_holding_quit()` first and lets the person decide.

```rust
/// Changes shown before they are known to be saved, laid over the last data
/// the app read.
#[derive(Debug, Clone)]
pub struct PendingChanges<C> { /* private */ }

impl<C> PendingChanges<C> {
    pub const fn new() -> Self;
    /// Shows `change` for a job that was just accepted.
    pub fn insert(&mut self, id: JobId, change: C);
    /// The job succeeded. The change stays until the data shows it.
    pub fn confirm(&mut self, id: JobId);
    /// The job failed and changed nothing: the change disappears.
    pub fn roll_back(&mut self, id: JobId);
    /// Nobody knows whether the job took effect. The change stays until the
    /// data answers.
    pub fn mark_uncertain(&mut self, id: JobId);
    /// The app read fresh data on its own. Confirmed and uncertain changes
    /// disappear, and jobs still running keep theirs.
    pub fn observe_reload(&mut self);
    /// Data arrived that was read after job `through` finished. Confirmed and
    /// uncertain changes up to that job disappear, including ones confirmed
    /// later.
    pub fn observe_snapshot(&mut self, through: JobId);
    /// `data` with every pending change applied, oldest job first.
    pub fn apply_to<D>(&self, data: D, apply: impl FnMut(D, &C) -> D) -> D;
    /// Whether no change is pending.
    pub fn is_empty(&self) -> bool;
}
```

Call `mark_uncertain` for a settlement whose result is an error. A snapshot
covers the jobs before it only when they ran one after another, so changes
that share one `PendingChanges` go through one lane. An older snapshot that
arrives late moves nothing backward. `Default` is `new()`.

## `input_queue`

```rust
/// Input kept until a question is ready for it, with the last frame kept on
/// screen between questions.
#[derive(Debug, Clone)]
pub struct InputQueue<I, F> { /* private */ }

impl<I, F> InputQueue<I, F> {
    pub const fn new() -> Self;
    /// A question is ready, and this is how it looks.
    pub fn show(&mut self, frame: F);
    /// Keeps input. A paste is one item.
    pub fn push(&mut self, input: I);
    /// The oldest input, if a question is waiting. The question is answered
    /// then, and its frame stays.
    pub fn take(&mut self) -> Option<I>;
    /// The last frame shown.
    pub const fn frame(&self) -> Option<&F>;
    /// Whether a question is waiting.
    pub const fn is_waiting(&self) -> bool;
    /// Whether input is queued. An animation asks this before its next step.
    pub fn has_input(&self) -> bool;
}
```

One `show` allows one `take`, so an answer typed for the second question never
reaches the first. Nothing typed is dropped. A finished conversation is ended
by replacing the queue with a new one. `F` is the app's: strings while its
hosted output travels as text, ratatui lines from M9.a on. `Default` is
`new()`, with no bound on either type.

## `process`

A child that belongs to the app: its output is read as it comes, it is ended
when it runs too long, and its descendants go with it.

```rust
/// What the child reads.
#[non_exhaustive]
#[derive(Clone, Default, PartialEq, Eq)]
pub enum ProcessInput {
    /// Nothing: it sees the end of its input at once.
    #[default]
    Empty,
    /// These bytes, then the end of its input.
    Bytes(Vec<u8>),
}

/// What happens to one of the child's output streams.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StreamMode {
    /// Kept, up to the limit, for [`ProcessOutput`].
    #[default]
    Capture,
    /// Handed over line by line as it comes.
    Lines,
    /// Not connected.
    Discard,
}

/// What happens when captured output passes the limit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OutputOverflow {
    /// Keep the first bytes, read and drop the rest.
    #[default]
    Truncate,
    /// End the child and report [`ProcessError::OutputLimitExceeded`].
    Fail,
}

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessSettings {
    pub stdin: ProcessInput,
    pub stdout: StreamMode,
    pub stderr: StreamMode,
    /// Bytes kept from each captured stream. Default 65,536.
    pub output_limit: usize,
    pub overflow: OutputOverflow,
    /// Bytes kept of one line. The rest of that line is dropped. Default
    /// 8,192.
    pub line_limit: usize,
    /// Lines kept until the app collects them. Older ones are dropped first.
    /// Default 1,000.
    pub num_lines_kept: usize,
    /// Time for the whole run. Default none.
    pub timeout: Option<Duration>,
    /// How long a stream may stay open after the child itself exited, because
    /// a descendant holds it. Default 2 s.
    pub stream_grace: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProcessStream { Stdout, Stderr }

/// One line, without its line ending. Bytes that are not UTF-8 are replaced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessLine { pub stream: ProcessStream, pub text: String }

/// What a finished child left.
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq)]
pub struct ProcessOutput {
    /// How the child exited. A failing status is a result, not an error.
    pub status: std::process::ExitStatus,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub is_stdout_truncated: bool,
    pub is_stderr_truncated: bool,
}

/// Why a child gave no output.
#[non_exhaustive]
#[derive(Debug)]
pub enum ProcessError {
    /// The child could not be started.
    Start { source: std::io::Error },
    /// The system could not say whether the child ended.
    Wait { source: std::io::Error },
    /// Reading the child's output failed.
    Read { stream: ProcessStream, source: std::io::Error },
    /// The child ran longer than this and was ended.
    TimedOut { timeout: Duration },
    /// The child wrote more than this and was ended.
    OutputLimitExceeded { stream: ProcessStream, limit: usize },
    /// The app ended the child.
    Cancelled,
    /// The async form was used outside a tokio runtime.
    NoRuntime,
}

#[must_use]
#[non_exhaustive]
#[derive(Debug)]
pub enum ProcessStatus {
    Running,
    /// The child exited and its output is complete. Returned once.
    Finished(ProcessOutput),
    /// The child was ended or lost. Returned once.
    Failed(ProcessError),
    /// The result was already returned.
    Settled,
}

/// What one [`Process::poll`] found.
#[must_use]
#[derive(Debug)]
pub struct ProcessReport {
    /// Lines since the last poll, in the order they were read.
    pub lines: Vec<ProcessLine>,
    /// Lines dropped since the last poll because nobody collected them.
    pub num_dropped_lines: usize,
    pub status: ProcessStatus,
}

/// A child process and everything it starts, owned by this value.
#[derive(Debug)]
pub struct Process { /* private */ }

impl Process {
    /// Starts `command` in a group of its own.
    ///
    /// The program, arguments, directory and environment are the command's.
    /// Its three streams are set here, from the settings. `now` starts the
    /// timeout.
    ///
    /// # Errors
    ///
    /// [`ProcessError::Start`] when the child or a reader thread would not
    /// start. No child is left running then.
    pub fn spawn(
        command: std::process::Command,
        settings: ProcessSettings,
        now: Instant,
    ) -> Result<Self, ProcessError>;

    /// The child's process id.
    pub const fn id(&self) -> u32;
    /// New lines, and whether the child finished. Never waits. A timeout is
    /// acted on here, so an app that stops polling has none.
    pub fn poll(&mut self, now: Instant) -> ProcessReport;
    /// When the timeout or the stream grace ends.
    pub fn next_deadline(&self) -> Option<Instant>;
    /// Ends the child and its descendants. The next poll that sees them gone
    /// reports [`ProcessError::Cancelled`].
    pub fn kill(&mut self);
}

impl Drop for Process; // ends the child and its descendants, waits up to 1 s

/// Runs `command` to its end on the calling thread, which it blocks. For use
/// inside a [`Task`], a job or a watcher.
///
/// Reads the clock itself. `cancel` ends the child within 25 ms. Streams set
/// to `Lines` are read and dropped: use [`Process`] to follow them.
///
/// # Errors
///
/// Every [`ProcessError`] except `NoRuntime`.
pub fn run_process(
    command: std::process::Command,
    settings: ProcessSettings,
    cancel: &CancelToken,
) -> Result<ProcessOutput, ProcessError>;
```

### Rules

- **Finished means all of it.** A run is finished when the child exited and
  every connected stream ended. The last lines are in the report that says
  so, or in an earlier one.
- **The child is never held up.** Both outputs are read all the time, each on
  its own thread, also past the limit and when the app polls slowly. The order
  of lines from different streams is the order they were read, which is not
  always the order they were written.
- **Input is written on a thread**, so a child that does not read cannot block
  the app. A child that closes its input early is not an error: its exit
  status says what it thought.
- **The timeout covers the run**, streams included.
- **Descendants go too.** A run that finishes, fails, is killed or dropped
  ends everything left in the child's group. When a descendant keeps a stream
  open after the child exited, it has `stream_grace`, and is then ended. A
  descendant that left the group (it made a session of its own) cannot be
  ended this way. Its stream is given up after one more second and marked
  truncated.
- **Nothing private is printed.** `Debug` for `ProcessInput` and
  `ProcessOutput` shows byte counts, and for `Process` the id and the state.
  Errors never name the command, its arguments or its environment.
- **Lines are the child's own text**, escape codes included. The app cleans
  them before it draws them.
- **No shell.** `Command` starts a program directly. A child that wants to ask
  something on the terminal has none to ask on: on Unix it is stopped by the
  system, so programs that may ask need their "never prompt" option or a
  timeout.

### Groups and jobs

| | macOS and Linux | Windows |
| --- | --- | --- |
| Started | As the leader of a new process group | In a new job object, with no console window |
| Exit seen | With `waitid` and `WNOWAIT`, which leaves the status in place | From the child itself, below the job |
| Ended | `SIGKILL` to the group, then the status is collected | The job is terminated |
| The app itself is killed | Children live on until they write to a closed stream | The job ends with its last handle, and the children with it |

The order on Unix is the point of the design. The system may give a process
id, and so a group id, to a stranger once its status is collected and the
group is empty. So the crate sees the exit without collecting it, signals the
group while the leader still holds the id, and collects last. After that it
never signals again. macOS answers "not permitted" for a group with only its
ended leader left, and Linux answers success: both mean there is nothing more
to end.

`process-wrap` waits for the whole job before it reports an exit on Windows,
and for the leader alone on Unix. The crate asks the inner child on both, so
"exited" means the same on each platform.

A drop that is not over after one second hands the child to a thread that
waits for it, so an ended child is always collected.

## The async forms

For apps that run on tokio. They are separate types, so the thread forms know
nothing of a runtime.

```rust
/// [`Task`] for a future. Runs it on the current runtime.
#[derive(Debug)]
pub struct AsyncTask<T> { /* private */ }

impl<T: Send + 'static> AsyncTask<T> {
    pub const fn new() -> Self;
    /// Spawns `work`, unless earlier work is pending. Outside a runtime the
    /// next [`Self::collect`] reports [`TaskError::NoRuntime`].
    pub fn start(&mut self, work: impl Future<Output = T> + Send + 'static) -> TaskStart;
    /// The result, if there is one. Not async, and never waits.
    pub fn collect(&mut self) -> TaskStatus<T>;
    pub fn is_pending(&self) -> bool;
    /// Aborts the future and forgets its result.
    pub fn cancel(&mut self);
}
impl<T> Drop for AsyncTask<T>; // aborts, never waits

/// [`Watch`] for an async computation.
#[derive(Debug)]
pub struct AsyncWatch<T> { /* private */ }

impl<T: Send + Sync + 'static> AsyncWatch<T> {
    /// # Errors
    ///
    /// [`TaskError::NoRuntime`] outside a runtime.
    pub fn start<Compute, Run>(
        settings: WatchSettings,
        initial: Option<T>,
        compute: Compute,
    ) -> Result<Self, TaskError>
    where
        Compute: FnMut() -> Run + Send + 'static,
        Run: Future<Output = Option<T>> + Send + 'static;
    pub fn latest(&self) -> Option<Arc<T>>;
    pub fn reader(&self) -> LatestValue<T>;
    pub fn status(&self) -> WatchStatus;
    /// Aborts the computation. `stop_wait` is not used.
    pub fn stop(&mut self);
}
impl<T> Drop for AsyncWatch<T>; // stop()

/// [`Process`] for async code. With both features.
#[derive(Debug)]
pub struct AsyncProcess { /* private */ }

impl AsyncProcess {
    /// # Errors
    ///
    /// [`ProcessError::NoRuntime`] outside a runtime, or
    /// [`ProcessError::Start`].
    pub fn spawn(
        command: std::process::Command,
        settings: ProcessSettings,
    ) -> Result<Self, ProcessError>;
    pub const fn id(&self) -> u32;
    /// The next line, or `None` once every stream has ended. Dropping this
    /// future loses no line.
    pub async fn next_line(&mut self) -> Option<ProcessLine>;
    /// Waits for the end of the run. Lines nobody read are dropped.
    ///
    /// # Errors
    ///
    /// As [`run_process`].
    pub async fn finish(self) -> Result<ProcessOutput, ProcessError>;
}
impl Drop for AsyncProcess; // cancels, never waits
```

- An aborted future is dropped at its next pause. A future that never pauses
  cannot be aborted.
- `AsyncWatch` needs the runtime's timer. Without it the computation panics,
  and `status()` says so.
- **`AsyncProcess` is `Process`**, driven on one thread of tokio's blocking
  pool. Limits, groups, order and errors are the same code. Dropping it, or a
  future that holds it, cancels the run, and the child is ended within 25 ms
  by that thread.
- A runtime that is dropped waits for its blocking threads, so the child is
  gone before the app exits. `shutdown_background` does not wait. An app that
  uses it stops its processes first.

## Detached processes

A child that should outlive the app is not a `Process`. The docs of the
`process` module show the pattern, with no code behind it:

- Start it with `std::process::Command`: input from nothing, both outputs to a
  log file, `process_group(0)` on Unix, `DETACHED_PROCESS` and
  `CREATE_NEW_PROCESS_GROUP` as creation flags on Windows.
- An app that keeps running collects its status on a thread, or an ended child
  stays in the process table until the app exits.
- The child writes its progress to a file with its process id and start time.
  The next app reads the file and trusts a "running" marker only while that
  process exists.

What the marker says and where it lives is the app's.

## What this crate needs from others

- **The panic hook runs first.** Rust calls the process's panic hook on the
  thread that panicked, before the panic becomes a value here. A hook that
  gives the terminal back must therefore not do so for a background thread,
  or the UI would go on drawing into a restored terminal. `avandar-tui-term`'s
  hook has to act for the thread that borrowed the terminal and pass every
  other panic on without restoring.
- **Nothing here is `ratatui`'s.** An app turns outcomes into frames.
- The pty crate does not use this crate, and this crate does not use it. The
  two keep separate child cleanup, because a pane's child has a terminal and a
  staged shutdown.

## Test plan

Layers 1 and 2, and layer 7 on the Windows runner. Every test runs on macOS,
Linux and Windows unless its row says otherwise. No test sleeps: threads meet
through channels, time is an `Instant` the test makes up, and a wait on a real
child waits for something the child does.

`examples/process_fixture.rs` is the child on every platform, so no test
needs a shell. Its first argument picks what it does: write given bytes, write
a number of bytes to each stream, echo its input, exit with a code, hold until
killed, or start itself as a grandchild. "Hold" connects to a socket the test
listens on. The test knows the process is gone when that connection closes,
which needs no process id and no timing. The fixture is found beside the test
binary, and a missing one fails with the command that builds it.

| Layer | Subject | Cases |
| --- | --- | --- |
| 1 | `CancelToken` | Clones share it; a wait ends on cancel; a cancelled token does not wait |
| 1 | `Task` | Starts once; refuses until collected; pending never blocks; a result is returned once; cancel then start never delivers the old result; a panic with text, with a `String` and with neither; a drop cancels and waits for work that notices; a drop gives up on work that does not; earlier cancelled work is waited for too |
| 1 | `LastGood` | A failure keeps the reading; a success clears the failure; a change in place; a cancelled refresh |
| 1 | `Watch` | The initial value; `None` keeps the last one; no overlap; a stop between runs is immediate; a stop during a run; a panic keeps the value and shows in `status`; readers outlive the watcher |
| 1 | `TakeOnce` | Taken once; replaced; joined in order; two threads, one taker; a panicking join |
| 1 | `Debouncer`, `ValueDebouncer` | A burst settles once; the exact end of a window; a value that changes back is new work; a failed attempt retries after the delay; success finishes only that value; deadlines |
| 1 | `JobLanes` | Order in a lane; lanes side by side; duplicate targets; the quit count; a panic reconciles once with the same request; two panics settle with an error and the lane goes on; a dead worker is never called twice with `Run`; a drop starts nothing queued |
| 1 | `PendingChanges` | Confirm before and after a snapshot; roll back; uncertain; an independent reload keeps running jobs; a late old snapshot; order of application |
| 1 | `InputQueue` | Typed ahead; one answer per question; the frame stays between questions; a frame type that is not text |
| 1 | `process::decision`, `capture` | Every pair of exit and stream state against timeout, grace and kill, as a table; limits at, below and above a chunk border; long lines; a line split inside a character; no final line ending; `\r\n` |
| 1, 7 | `Process` with the fixture | Status and output; a failing status; a program that does not exist; both streams far past the limit at once; both overflow modes; input larger than a pipe; a child that ignores its input; lines from both streams; dropped lines are counted; a timeout, by passing a later `now`; kill; drop |
| 1, 7 | Descendants | Kill, drop, timeout and a normal finish each end a grandchild; a grandchild that holds a stream is ended after the grace, by passing a later `now` |
| 1, 7 | `run_process` | Output; cancelled from another thread; cancelled before it starts; a timeout in real time, checked by its error only |
| 1 | macOS and Linux only | The group is signalled before the status is collected, seen through a fake group; both answers for an empty group |
| 7 | Windows only | The app's own fixture is killed with a child running, and the child's connection closes |
| 1, 7 | Async forms | The `Task` and `Watch` cases; on a current-thread and a multi-thread runtime; no runtime; an aborted future that holds an `AsyncProcess`; a dropped runtime |
| 2 | Both cross targets | `group` for each platform |

Compile-time checks: `Task<T>`, `Process` and `AsyncProcess` are `Send`, and
`LatestValue<T>` and `TakeOnce<T>` are `Send + Sync` for a `T` that is `Send`
(and `Sync` for `LatestValue`).

Feature rows: none, `process`, `tokio`, every feature.
`cargo tree -p avandar-tui-tasks -e normal --all-features` shows neither
ratatui nor crossterm, and with no features shows this crate alone.

## Adoptions

### dif, in `m6-dif-watchers`

Paths are under `apps/difit-wrapper/`. dif takes the single crate with no
features.

| Replaces | With | Stays |
| --- | --- | --- |
| The thread, stop flag and sleep loop in `src/git_watcher.rs` | `Watch<String>`, its first signature computed before the start and passed as `initial` | `git::diff_signature` |
| `SignatureSource` | `LatestValue<String>`. `SignatureSource::fixed` becomes `LatestValue::new`. | |
| The thread, stop flag and sleep loop in `src/difit/poller.rs` | `Watch<Snapshot>` | `PollerParts` and one tick, moved into the closure |
| `src/tui/app/diff_settlement.rs` | `ValueDebouncer`, both settings at 3 s: `observe`, then `settled_value` where `observe` returned true, `is_due` for `needs_dismissal`, `record_attempt` for `record_dismissal` | The warning, its author and its wording, in `src/tui/app/llm.rs` and `src/tui/change_alert.rs` |
| The "Send all" flag and the "send now" list in `src/inject/mode.rs`, the regenerate flag in `src/web/mod.rs` | `TakeOnce<()>`, and `TakeOnce<Vec<String>>` with `put_joined` | The delivery mode, the count and the JSON |

The files are `src/tui/app/diff_settlement.rs` and `src/inject/mode.rs`, not
`src/tui/change_alert.rs` and `src/tui/control.rs` as the milestone's table
says: dif moved them since. Leaving dif takes at most two seconds longer than
the running pass, where it waited without a limit before.

### huckleberry-cli, in `m6-huckleberry-tasks`

Through the umbrella, with `tasks` and `tokio`.

| Replaces | With | Stays |
| --- | --- | --- |
| `src/tui/version_task.rs` | `AsyncTask<VersionReport>`. `collect` is no longer async. `Failed` becomes the "unavailable" report where it is collected. | The report's wording |
| The join handle in `src/tui/data.rs` and its use in `src/tui/mod.rs` | `AsyncTask` over the read's result. A finished command calls `cancel`, then `start`. Refresh relies on `AlreadyPending`. | `read` and the rule that it never asks |
| The holder in `src/tui/facts.rs` | `LastGood<Reading>` inside `Facts` | `child_name`, and `apply_day_rule` through `get_mut` |
| `Exchange` in `src/tui/job.rs` | `InputQueue<Input, Vec<String>>`. `interrupted` is `has_input`, `shown` is `frame`. | `Job`, `window` and `settle` |

The type parameter for the frame becomes ratatui lines in M9.a, with no change
here.

### brain, in `m13-brain-background`

Through the umbrella, with `tasks` and `process`.

| Replaces | With | Stays |
| --- | --- | --- |
| `Debouncer` in `src/sync/watch.rs` | `Debouncer`: `on_event` is `record_event`, `poll` is `tick`, and the time left comes from `next_deadline` | The file watcher and what counts as a relevant path |
| `WorkerLane` and `NativeService` in `src/tui/task_mutation/worker.rs`, the id and duplicate bookkeeping in `coordinator.rs` | `JobLanes` with two lanes, changes before previews. The worker calls `execute` for `Run` and `reconcile` for `Reconcile`. | The requests, responses, dialogs, recovery list and refresh order |
| `Effects` in `src/tui/task_mutation/projection.rs` | `PendingChanges`, its rows changed in `apply_to` | What completing and removing a task look like |
| The child, threads and cleanup in `src/tui/share/worker.rs` | `Process`, standard error as lines, `output_limit` 65,536. The last line that is not blank is the progress text. | Reading the result, the messages |
| `src/agent/command_probe.rs` and the one-shot half of `src/agent/command_probe/io.rs` | `run_process` with `OutputOverflow::Fail` and the stage's timeout | The budget across stages, the cleaned environment, the private directory, and the interactive line protocol child |

## Decisions made in this spec

| Decision | Why | Rejected |
| --- | --- | --- |
| A started child takes `std::process::Command` | Apps already build one, and it carries the environment and the directory. The toolkit owns only the streams and the group. | A command type of its own |
| `rustix` sees an exit without collecting it, on Unix | Ending what is left of a group is safe only while its leader still holds the id. `process-wrap` collects as it looks. | Signalling after collecting, which can hit a stranger's group; a second `nix` as a direct dependency |
| The async process is the thread process on tokio's blocking pool | One implementation of limits and cleanup, and no `process` or `signal` feature of tokio | `process-wrap`'s tokio side, whose drop ends only the child on Unix |
| Past the limit, output is read and dropped by default | A child that is no longer read blocks, or dies of a closed pipe, and the reason is hard to see | Stopping to read; failing by default |
| Old lines are dropped, never the child held up | A progress line is only useful when it is new | A bounded queue that blocks the child |
| Cancelling a thread task never waits, dropping it waits up to 500 ms | The first happens on a key press, the second when the app leaves, and only then can a child be left behind | Waiting in both; waiting in neither |
| `start` returns an enum, and a thread that would not start is reported by `collect` | Every failure of the work arrives in one place | A `bool`; a `Result` as well as a status |
| Watchers hand out `Arc<T>` | Reading happens on every pass | Cloning the value |
| Two debouncers | One reacts to events with no value, the other to a value and its retries. Joined, each would carry the other's empty half. | One type with options |
| One thread per job, none while a lane is empty | An idle app has no idle threads | A standing thread per lane |
| `collect` returns one settlement at a time | The app acts on each before the next, and a job started in reaction keeps its order | A list |
| No polite stop for background children | No adopter needs one, and the pane has it | A grace period before every kill |

## Pending proofs

| Proof | Where | If it fails |
| --- | --- | --- |
| Terminating the job ends a grandchild on the hosted Windows runner, and the job ends with the app | First task of `m6-tasks-process`, on a pushed branch | The runner's own job is the likely cause. The case is run in a nested job, and the limit is documented. |
| The exit is seen below the job on Windows while a grandchild still runs | The same | The exit is known only when the job is empty, and `stream_grace` cannot start there. The docs say so. |
| `process-wrap` with these features builds at Rust 1.88 on all three platforms | The same, in CI | The version is held back to one that does |

The Unix order (see the exit, signal the group, collect the status) was
measured while this spec was written, on macOS and on Linux, with
`process-wrap` 11.1 and `rustix` 1.1. The Windows calls type-check.

## Open questions

1. **Should an app be woken when background work has news?** Every adopter
   already looks on each pass of a loop with a short timeout. *Recommendation:
   no.* A callback or a channel would have to reach into the app's loop. Add a
   waker as a setting when an app that only waits for events adopts the crate.
2. **Should `Watch` have a "run now"?** dif waits up to a second for a fresh
   signature, which nobody has asked to change. *Recommendation: not in the
   first release.* It is an added method, so it can come later.
3. **Should `ProcessError::TimedOut` carry the output so far?** It would help
   a message like "the last thing it said was". *Recommendation: no.* Set the
   stream to `Lines` and keep the last one, as brain does.
