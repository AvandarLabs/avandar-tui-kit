# `avandar-tui-tasks` spec

Background work a terminal UI needs: one task that can be cancelled, the last
good reading, a value kept fresh by a watcher, settling, queued jobs whose
changes show before they are saved, input typed ahead of a question, and child
processes with an owner and a [cleanup contract](#process-life).

It follows [`architecture.md`](architecture.md) for conventions and
[`roadmap.md`](roadmap.md) for what crosses a crate boundary. Its first users
are huckleberry-cli (`jpsyx/huckleberry-cli`) and dif (`AvandarLabs/avandar`,
under `apps/difit-wrapper/`), then brain (`jpsyx/brain`). [Slices](#slices)
says what is built when.

## Goals

1. **The UI never waits.** Everything the app calls on a pass of its loop
   returns at once, whatever the background work is doing. This holds as long
   as the destructors of values dropped on the calling thread do not block.
2. **A result is always a value.** A panic, a thread that would not start, a
   child that ran too long: each comes back from the call that collects the
   work. No request is lost, and nothing takes the app down.
3. **Work has an owner.** Dropping the owner asks the work to end and waits
   a stated time for the workers it owns directly. A child counts as gone only on evidence that it and
   everything attached to it are gone. Anything less is reported as an error.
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
- Detached processes. They go through another call, the standard library's, by
  a [documented pattern](#detached-processes).
- File watching, retries with growing delays, HTTP.
- Drawing. The crate does not depend on ratatui or crossterm.

## Dependencies and features

| Dependency | When | Why |
| --- | --- | --- |
| none | always | Standard threads, channels and locks |
| `rustix` 1 with `process` | `process`, on Unix only | Seeing that a child ended without collecting it, and signaling its process group |
| `process-wrap` 11.1 | `process`, on Windows only | The job object: starting the child inside it, ending it, and asking whether it is empty, all without `unsafe`. No default features: `std`, `job-object`, `kill-on-drop`, `creation-flags`. |
| `tokio` 1 | `tokio` | `rt`, `sync` and `time` only |

| Feature | Adds |
| --- | --- |
| `process` | `Process`, `run_process` and their types |
| `tokio` | `AsyncTask`, `AsyncWatch` |
| both | `AsyncProcess` |

No default feature. On Unix the standard library starts a child as the leader
of a new process group and collects it, and `rustix` does the rest.
`process-wrap` would add nothing there but a copy of `nix` and the habit of
collecting a child while looking at it, which [Process life](#process-life)
forbids. So this crate has no `nix` in its tree. No type of either dependency
is public. Every dependency's own floor is at or below Rust 1.88 with every
feature on, and CI's 1.88 build checks it.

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
├── slot.rs                private: a value behind a lock, moved in and out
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
│   ├── keeper.rs          the thread that owns the child, later its reaper
│   ├── board.rs           private: what the threads know, in one place
│   ├── run.rs             run_process
│   └── group/             mod.rs, unix.rs, windows.rs,
│                          table.rs (pure: reading a process table)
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
  per running job, `Process` one that owns the child, one per captured or
  streamed output, and one while it writes input.
- **Work and results are `Send + 'static`.** The app's own state never crosses
  a thread: the work takes what it needs by value.
- **Nothing of the app's runs under a lock**: no closure, destructor, clone,
  comparison or `Debug`. Under a lock a value is only moved in or out. What a
  call replaces is dropped after the lock is free.
- **A poisoned lock is recovered**, not reported. By the rule above nothing
  can panic halfway through a change, so what is found there is whole.
- **Nothing private is printed.** `Debug` reports the number of typed items
  in an `InputQueue`. `Debug`, `Display` and errors show at most the lengths
  of a child's input, output and lines, a panic message or a failure note.
  They omit the child's command, arguments, directory and environment.
  An app that wants the text reads the field. Shared slots say
  whether they hold one, not what it is. A value of the app's own type inside
  `TaskStatus`, `JobSettlement`, `LastGood` and the like prints through the
  app's own `Debug`.
- **Settings have constructible defaults.** Each is `#[non_exhaustive]` with
  public fields and `Default`, so an app changes the fields of a default
  value:

  ```rust
  let mut settings = WatchSettings::default();
  settings.interval = Duration::from_secs(5);
  ```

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

impl Debug for TaskError;   // the length of a panic's message, not the message
impl Display for TaskError; // the same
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

    /// Cancels the work and forgets its result. It never joins the task's
    /// worker. New work may start at once.
    pub fn cancel(&mut self);
}

impl<T> Drop for Task<T>;  // cancels, then waits within the drop wait
impl<T> Debug for Task<T>; // whether work is pending
```

- **Cancel, then start.** The old thread may still run when the new one
  begins. Its result has nowhere to go, so an old answer can never be taken
  for a new one. Two runs can overlap: work that must not overlap with itself
  belongs in a [job lane](#jobs).
- **Destructors.** A result that is ready and not collected is normally
  dropped by the thread that cancels or drops the task. Any value dropped on
  the calling thread runs its destructor there, outside every configured wait,
  so such a destructor must not block.
- **Drop** cancels pending work, and waits until the closure of every thread
  this task started has finished, including those of work cancelled earlier, or
  the drop wait is over. This is not a thread join: a thread and the
  destructors of its thread-local values may not have finished yet. Work whose result was collected is over, so its token is left alone.
  What is left finishes unwatched. The wait gives a cancelled `run_process`
  time to signal its child before the app exits. It proves nothing about that
  child.
- `Default` is `new()`.

## `last_good`

```rust
/// The last successful reading, whether a new one is on its way, and what
/// went wrong last time.
#[derive(Clone, PartialEq, Eq)]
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

impl<T: Debug> Debug for LastGood<T>; // the note as a length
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

impl Default for WatchSettings { /* the defaults above */ }

/// Whether a watcher still runs.
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq)]
pub enum WatchStatus {
    Running,
    /// Stopped by the app, or the thread ended because its work cancelled
    /// the token. A stop that was asked for counts, whether or not the thread
    /// has ended.
    Stopped,
    /// Its work panicked. The latest value stays readable.
    Panicked { message: Option<String> },
}

impl Debug for WatchStatus; // the length of a panic's message

/// A thread that keeps one value fresh.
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
    /// Whether the watcher still runs. `Stopped` as soon as a stop is asked
    /// for.
    pub fn status(&self) -> WatchStatus;
    /// Asks the thread to stop, waiting up to `stop_wait`. Returns whether
    /// the worker closure finished in that time. Safe to call twice.
    pub fn stop(&mut self) -> bool;
}

impl<T> Drop for Watch<T>;  // stop()
impl<T> Debug for Watch<T>; // its status

/// A shared slot holding the latest value. Clones share it.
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
impl<T> Debug for LatestValue<T>; // whether it holds a value

/// A request one thread leaves and another takes, once. Clones share it.
pub struct TakeOnce<T> { /* private */ }

impl<T> TakeOnce<T> {
    /// An empty slot.
    pub fn new() -> Self;
    /// Leaves a request. Returns the one it replaced, if nobody took it.
    pub fn put(&self, request: T) -> Option<T>;
    /// Takes the request, leaving the slot empty.
    pub fn take(&self) -> Option<T>;
    /// Whether a request is waiting.
    pub fn is_waiting(&self) -> bool;
}

/// A slot for requests that add up.
impl<T> TakeOnce<Vec<T>> {
    /// Adds `items` behind those still waiting, in one step. An empty batch
    /// changes nothing.
    pub fn append(&self, items: Vec<T>);
}
impl<T> Clone for TakeOnce<T>;
impl<T> Default for TakeOnce<T>;
impl<T> Debug for TakeOnce<T>; // whether a request is waiting
```

- Values are handed out as `Arc<T>`, so reading a large one on every frame
  copies nothing, and two reads can be compared with `Arc::ptr_eq`.
- Runs never overlap. A slow run delays the next one.
- Stopping wakes a watcher that is waiting between runs at once. A run in
  progress gets the token and `stop_wait` to finish, and is then left behind.
  It can still publish a value or panic, although the status already reads
  `Stopped`.
- `true` from `stop` means the worker closure finished. It is not a thread
  join: the thread and the destructors of its thread-local values may not have
  finished yet.

`append` holds these, however producers and takers interleave:

- **Whole batches.** A take gets all of a batch or none of it, and every item
  is returned by exactly one take.
- **Order.** Items keep their order within a call, and calls keep their order
  within a thread. Calls from different threads are in the order in which they
  reached the slot.
- **Panics.** The items exist before the call. A producer that panics while
  making them has changed nothing, and one that panics later has left its
  whole batch.
- `put` on such a slot replaces everything that waits, and returns it.

There is no call that joins two requests with a closure. The closure would run
under the lock, or outside it while another producer or a taker gets in
between, and then a request is lost.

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

impl Default for ValueDebounceSettings { /* the defaults above */ }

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

impl Default for JobSettings { /* the defaults above */ }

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

impl<L, K, R, S> Debug for JobLanes<L, K, R, S>; // the two counts
```

- **Lanes.** A lane is any value of the app's own type and exists once a job
  names it. Jobs in one lane start and settle in the order they were queued.
  Between lanes there is no order in time. `collect` looks at lanes in the
  order of `L`, so the app puts its changes before its previews.
- **A worker that dies**, by a panic, a thread that would not start or a
  request whose `Clone` panics, is called once more with the same request and
  `JobMode::Reconcile`. Nothing is reported in between and the lane waits. If
  that one dies too, the job settles with the error and the lane moves on.
- **Ids outlive dialogs.** The app keeps what it needs under the id: the state
  of the dialog, the revision of the data it was looking at.
- **Dropping** the lanes never starts what is queued. It waits up to
  `drop_wait` for running jobs that hold quitting. An app asks
  `num_holding_quit()` first and lets the person decide. The wait covers only
  those workers: values dropped on the thread that drops the lanes, including
  results nobody collected, must have destructors that do not block.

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
#[derive(Clone)]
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

impl<I, F> Debug for InputQueue<I, F>; // how many inputs wait, never what was typed
```

One `show` allows one `take`, so an answer typed for the second question never
reaches the first. Nothing typed is dropped. A finished conversation is ended
by replacing the queue with a new one. `F` is the app's: strings while its
hosted output travels as text, ratatui lines from M9.a on. `Default` is
`new()`, with no bound on either type.

## `process`

A child that belongs to the app: its output is read as it comes, it is ended
when it runs too long, and whatever it started is ended with it.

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

impl Debug for ProcessInput; // the number of bytes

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

/// How a child is run. Change the fields of a default value.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessSettings {
    /// Default: empty.
    pub stdin: ProcessInput,
    /// Default: captured.
    pub stdout: StreamMode,
    /// Default: captured.
    pub stderr: StreamMode,
    /// Bytes kept from each captured stream. Default 65,536.
    pub output_limit: usize,
    /// Default: truncate.
    pub overflow: OutputOverflow,
    /// Bytes kept of one line. The rest of that line is dropped. Default
    /// 8,192.
    pub line_limit: usize,
    /// Lines kept until the app collects them. Older ones are dropped first.
    /// Default 1,000.
    pub num_lines_kept: usize,
    /// Time for the whole run. Default none.
    pub timeout: Option<Duration>,
    /// How long a stream may stay open after the child itself ended, because
    /// something it started holds it. Default 2 s.
    pub stream_grace: Duration,
    /// How long ending a run may take, until nothing attached to it is left.
    /// Also the longest a drop waits. Default 1 s.
    pub cleanup_budget: Duration,
}

impl Default for ProcessSettings { /* the defaults above */ }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProcessStream { Stdout, Stderr }

/// One line, without its line ending. Bytes that are not UTF-8 are replaced.
#[derive(Clone, PartialEq, Eq)]
pub struct ProcessLine { pub stream: ProcessStream, pub text: String }

impl Debug for ProcessLine; // the stream and the length

/// What a finished child left.
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq)]
pub struct ProcessOutput {
    /// How the child ended. A failing status is a result, not an error.
    pub status: std::process::ExitStatus,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub is_stdout_truncated: bool,
    pub is_stderr_truncated: bool,
    /// Something that left the child's group still held an output stream when the run stopped waiting for it.
    /// That stream is marked truncated too.
    pub has_stream_left_open: bool,
}

impl Debug for ProcessOutput; // the status, the lengths and the flags

/// What could not be proved gone.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessesLeft {
    /// The child itself is still alive.
    Child,
    /// The child ended, and something attached to it is still alive.
    Descendants,
    /// The system gave no conclusive answer.
    Unknown,
}

/// Why a run failed. No variant names the command, its arguments, its
/// environment or its output.
#[non_exhaustive]
#[derive(Debug)]
pub enum ProcessError {
    /// The child, or a thread for it, could not be started. No child is
    /// running.
    Start { source: std::io::Error },
    /// The system could not say for a whole cleanup budget whether the child
    /// still runs, so the run was ended.
    Wait { source: std::io::Error },
    /// Reading the child's output failed, so the run was ended.
    Read { stream: ProcessStream, source: std::io::Error },
    /// The child ran longer than this and was ended.
    TimedOut { timeout: Duration },
    /// The child wrote more than this and was ended.
    OutputLimitExceeded { stream: ProcessStream, limit: usize },
    /// The app ended the child.
    Cancelled,
    /// Something else in the app collected the child. How it ended is not
    /// known. Its id was not signaled after that, and what it started may
    /// still run.
    Lost,
    /// The cleanup budget ended without evidence that everything is gone. The
    /// caller can retry while it still holds the process.
    CleanupIncomplete {
        left: ProcessesLeft,
        /// What the run itself came to. `None` when an earlier error of this
        /// kind carried it.
        run: Option<Box<Result<ProcessOutput, ProcessError>>>,
    },
    /// The async form was used outside a tokio runtime.
    NoRuntime,
}

impl Display for ProcessError;
impl std::error::Error for ProcessError; // source() is the io::Error, or the run's error

#[must_use]
#[non_exhaustive]
#[derive(Debug)]
pub enum ProcessStatus {
    /// The child runs, or what is left of the run is being read and ended.
    Running,
    /// The system gave no clear answer about the child. It is still owned and
    /// may still be running. A later poll may know more.
    Unknown,
    /// The child ended, its output is complete, and nothing attached to it is
    /// left. Returned once.
    Finished(ProcessOutput),
    /// The run failed. Returned once. Nothing attached is left, except after
    /// `Lost` and `CleanupIncomplete`.
    Failed(ProcessError),
    /// The run came back as [`ProcessError::CleanupIncomplete`], and there is
    /// still no evidence that everything is gone.
    CleanupPending,
    /// The result was returned, and there is nothing more to do. Unless that
    /// result was [`ProcessError::Lost`], nothing attached is left.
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

/// A child process and everything attached to it, owned by this value.
pub struct Process { /* private */ }

impl Process {
    /// Starts `command` in a group of its own.
    ///
    /// The program, arguments, directory and environment are the command's.
    /// Its three streams, its process group and its creation flags are set
    /// here. `now` starts the timeout.
    ///
    /// # Errors
    ///
    /// [`ProcessError::Start`]. Every thread is started before the child, so
    /// no child is left running then.
    pub fn spawn(
        command: std::process::Command,
        settings: ProcessSettings,
        now: Instant,
    ) -> Result<Self, ProcessError>;

    /// The child's process id, until it has ended and been collected, or was
    /// lost. For showing and logging: only this value may signal it.
    pub fn child_pid(&self) -> Option<u32>;
    /// New lines, and how the run stands. Never waits. The timeout, the grace
    /// and the budget are acted on here, so an app that stops polling has
    /// none of them.
    pub fn poll(&mut self, now: Instant) -> ProcessReport;
    /// When the timeout, the stream grace or the cleanup budget ends.
    pub fn next_deadline(&self) -> Option<Instant>;
    /// Asks for the end of the child and of everything attached to it. `now`
    /// starts the cleanup budget. A run that had no result yet comes back as
    /// [`ProcessError::Cancelled`], unless it was already being ended for
    /// another error, which it keeps.
    ///
    /// After [`ProcessError::CleanupIncomplete`] this tries again, with the
    /// whole budget. Otherwise it does nothing once a result was returned.
    pub fn kill(&mut self, now: Instant);
}

impl Drop for Process;  // asks for the end, waits at most the cleanup budget
impl Debug for Process; // the id and the state

/// Runs `command` to its end on the calling thread, which it blocks. For use
/// inside a [`Task`], a job or a watcher.
///
/// Reads the clock itself. A cancelled `cancel` starts the cleanup within
/// 25 ms. Streams set to `Lines` are read and dropped: use [`Process`] to
/// follow them.
///
/// # Errors
///
/// Every [`ProcessError`] except `NoRuntime`. After `CleanupIncomplete`
/// the keeper follows the rules for an abandoned run.
pub fn run_process(
    command: std::process::Command,
    settings: ProcessSettings,
    cancel: &CancelToken,
) -> Result<ProcessOutput, ProcessError>;
```

### Rules

- **Finished means all of it**: the child ended, every connected stream ended,
  and nothing attached is left. The last lines are in the report that says so,
  or in an earlier one.
- **The child is never held up.** Both outputs are read all the time, each on
  its own thread, also past the limit and when the app polls slowly. The order
  of lines from different streams is the order they were read, which is not
  always the order they were written.
- **Input is written on a thread**, so a child that does not read cannot block
  the app. A child that closes its input early is not an error: its exit
  status says what it thought.
- **The timeout covers the run**, streams included.
- **Lines are the child's own text**, escape codes included. The app cleans
  them before it draws them.
- **No shell.** `Command` starts a program directly. A child that wants to ask
  something on the terminal has none to ask on: on Unix it is stopped by the
  system, so programs that may ask need their "never prompt" option or a
  timeout.

### Process life

These are the roadmap's rules for [process life](roadmap.md#process-life), in
the same words as a pane's.

**Attached** means in the child's process group on Unix, and in its job object
on Windows. Everything the child starts is attached unless it leaves. On Unix
a process leaves by making a group or a session of its own. It is then not
counted and never signaled. On Windows nothing can leave this job. A pane
counts its child's whole session, because the child leads one and is often an
interactive shell, which gives every command a group. A child here is one
program, started without a shell, and shares the app's session.

| Known about the child | Means | The crate | `poll` returns |
| --- | --- | --- | --- |
| Alive | It runs | Waits, or signals once the run has to end | `Running` |
| Ended and still ours | It ended and nobody has collected it, so its id cannot be reused | Signals what is left of its group, then collects it | `Running`, until there is evidence |
| Unknown | The system gave no clear answer. We still own it. | Asks again. Signals only when the run has to end. Never takes it for ended. | `Unknown` |
| Lost | Something else collected it | Never signals its id again | `Failed(Lost)` |

When the system gives no clear answer for a whole cleanup budget, the run is
ended like one that timed out, with `Wait` as its result. That result too needs
evidence before it is more than `CleanupIncomplete`.

**One owner.** Signaling, asking who is left and the final collection are done
by one thread, the keeper, which alone holds the child. That is the roadmap's
one lock with nobody to share it: the three cannot overlap, and no signal can
follow the collection. `kill` and `poll` only leave it a request and read what
it found, so they never wait for the system.

**From the end of the child to the end of the run:**

1. The keeper sees the end and leaves the child uncollected. Its id, and with
   it the id of its group, stays taken.
2. Streams that are still open get `stream_grace`.
3. Whatever is attached is ended, after a normal end as well as after a
   timeout: `SIGKILL` to the group, or the end of the job. On Unix the keeper
   asks `waitid` again right before every signal. "No such child" means lost,
   and nothing is sent, now or later. An id of 0 or 1 is never signaled.
4. The keeper looks who is left. While something is, or the answer is not
   conclusive, it goes back to step 3 every 15 ms.
5. On evidence that nobody is left it collects the child, and `poll` returns
   the result.

An output stream that is open after step 5 is held by something that left. The
run waits for it one more second, and `has_stream_left_open` says so. After that
its thread goes on reading and drops what comes, because a closed pipe can end
what left at its next write. The thread and the handle stay until the stream
closes. So do those of input that nobody reads, with its bytes. Input alone gets
no extra wait or flag.

**The evidence:**

| | macOS | Linux | Windows |
| --- | --- | --- | --- |
| Who is asked | `/bin/ps -A`, for the id, group and state of every process | `/proc/<id>/stat` of every process | The job, for the number of processes in it |
| Nobody is left | The list has the ended child and no living member of its group, twice in a row at least 15 ms apart | The same | The child's end was seen, and the job is empty |
| No conclusive answer | `ps` did not run, failed, or left out the ended child. Or the signal still reached somebody. | `/proc` is missing, hides the processes of other users, or has an entry that cannot be read | The query failed |

The answer to a signal is not evidence. Linux reports success for as long as
the ended child is uncollected, also when the one living member belongs to
another user and survived the signal. macOS says "not permitted" when only the
ended child is left, and says the same when what lives on belongs to another
user. A process that ended and waits for its own parent to collect it counts
as gone. The list is read twice because it is not read in one instant: a
process can start another behind the reader's back and end.

Reading it once takes about 10 ms on macOS, so both looks and the pause add
less than 50 ms to a run. They happen on the keeper's thread, and only after a
child ended. On a busy machine `ps` can take seconds. Its list counts all the
same: only members of a group start new ones, so a group that was empty once
stays empty, and only the keeper waits for the list.

On Windows the child starts suspended, is put into the job, and only then runs,
so nothing it starts can miss the job. The child's own end is asked below the
job. `process-wrap` reports an end only once the whole job is empty, which
would hide a stream held by a grandchild.

**A spent budget is an error.** A survivor and an answer that is not conclusive
come back as `CleanupIncomplete` when `cleanup_budget` ends, never as
`Finished`. The error carries what the run itself came to, so no output is lost
and the app decides what it is worth. A live `Process` keeps ownership. The keeper goes
on with steps 3 to 5, less and less often, down to once a second, and `kill`
starts over with a whole budget. Once there is evidence, `poll` returns
`Settled`, and no line comes after that report.

**Dropping** a `Process` asks for the end, waits at most the cleanup budget,
and claims nothing. The keeper continues as the reaper until it proves
cleanup, loses the child, meets the Unix exception below or the app exits.
The blocking helper and the async driver also relinquish their `Process`
when they return. A slow retry, a closed line queue or a budget expiring
while the caller retains the handle does not relinquish it.

**Abandonment on Unix (ATK-34).** Only once the owner has let go and the
cleanup budget is spent may the keeper stop without proving an empty group.
All of the following must hold together.

- The direct child has ended and still belongs to the keeper, confirmed
  again immediately before collection.
- The keeper issued `SIGKILL` to the group with confirmed ownership.
  The call succeeded or returned `EPERM` on macOS. A skipped signal, an
  unknown answer, Linux `EPERM` and every other error do not qualify.
- A restricted or unavailable process list is the only missing evidence.
  No observation of a survivor or inconsistent state remains unresolved.
  On macOS, reaching a live member requires an independent recheck.
  Neither a later refusal nor a missing list clears that observation.
  A list that was not read this time, as when too many files are open, is no
  such observation and no restriction either. The keeper tries again.

Collect the direct child once and stop. Leave `CleanupIncomplete` with
`Unknown` and the original run result intact. A hidden descendant may
survive. Never inspect or signal the released id. Otherwise retry as
before, stopping immediately on loss of ownership. Windows jobs and
ordinary proof of cleanup keep their existing rules.

**When the app itself ends** without dropping, nothing runs any more that could
clean up. On Windows the job's last handle closes, and the job ends with
everything in it. On Unix children live on until they write to a closed stream.

An app must not collect children it did not start, and must not ignore
`SIGCHLD`: either loses the child.

## The async forms

For apps that run on tokio. They are separate types, so the thread forms know
nothing of a runtime.

```rust
/// [`Task`] for a future. Runs it on the current runtime.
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
impl<T> Drop for AsyncTask<T>;  // aborts without joining
impl<T> Debug for AsyncTask<T>; // whether work is pending

/// [`Watch`] for an async computation.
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
impl<T> Drop for AsyncWatch<T>;  // stop()
impl<T> Debug for AsyncWatch<T>; // its status

/// [`Process`] for async code. With both features.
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
    /// As [`Process::child_pid`].
    pub fn child_pid(&self) -> Option<u32>;
    /// The next line, or `None` once every stream has ended. Dropping this
    /// future loses no line.
    pub async fn next_line(&mut self) -> Option<ProcessLine>;
    /// Waits for the end of the run. Lines nobody read are dropped.
    ///
    /// # Errors
    ///
    /// As with [`run_process`], the keeper treats an incomplete run as abandoned.
    pub async fn finish(self) -> Result<ProcessOutput, ProcessError>;
}
impl Drop for AsyncProcess;  // cancels, never waits, claims nothing
impl Debug for AsyncProcess; // the id and the state
```

- An aborted future is dropped at its next pause. A future that never pauses
  cannot be aborted.
- As with [`Task`](#task), cancelling or dropping an `AsyncTask` after its
  future has finished drops a ready, uncollected result on the caller's
  thread. Its destructor must not block. If it panics, the hook runs on that
  thread before the panic is caught. During a race the last owner drops it.
- `AsyncWatch` needs the runtime's timer. Without it the computation panics,
  and `status()` says so.
- **`AsyncProcess` is `Process`**, driven on a thread of its own, which is
  started before the child. Limits, process life, order and errors are the same
  code. The timeout runs from `spawn`. Dropping it, or a future that holds it,
  cancels the run: that thread starts the cleanup within 25 ms and waits at most
  the cleanup budget, and the reaper takes over what is left. None of this needs
  a free thread of tokio's blocking pool.
- Each run also submits one blocking task to its Tokio runtime. That task may
  queue. Once running, it occupies one blocking thread until the run ends. If
  the runtime discards the task, it cancels the run. Only the wake-up for
  `next_line` and the result of `finish` may wait for that thread. Do not block
  the last pool thread on them.
- A runtime that is dropped waits for its blocking threads, so for that budget
  as well. `shutdown_background` does not wait. An app that uses it finishes
  its processes first.

## Detached processes

A child that should outlive the app goes through another call: the standard
library's `Command::spawn`. This crate never counts, signals or waits for such
a process. `Process` in turn has no way to let its child go, so an owned child
cannot turn into a detached one by accident. The docs of the `process` module
show the pattern, with no code behind it:

- Start it with `std::process::Command`: input from nothing, both outputs to a
  log file, `process_group(0)` on Unix, `DETACHED_PROCESS` and
  `CREATE_NEW_PROCESS_GROUP` as creation flags on Windows.
- Start it from the app, not from a child the app owns. What an owned child
  starts is attached to it, and on Windows it cannot leave.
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
  hook restores only for the thread that owns the terminal. The hook prints a
  panic's message, which this crate never does.
- **Nothing here is `ratatui`'s.** An app turns outcomes into frames.
- The pty crate does not use this crate, and this crate does not use it. The
  two follow the same rules for process life and keep separate code for them,
  because a pane's child has a terminal and a staged shutdown.

## Test plan

Layers 1, 2 and 7. Nothing here reads or writes a terminal, so there is no lab
program. Every test runs on macOS, Linux and Windows unless its row says
otherwise. No test sleeps: threads meet through channels, time is an `Instant`
the test makes up, and a wait on a real child waits for something the child
does. No test fails because a machine is slow: one that needs a result from a
real child sets `stream_grace` and `cleanup_budget` to ten minutes.

`examples/process_fixture.rs` is the child on every platform, so no test
needs a shell. Its first argument picks what it does: write given bytes, write
a number of bytes to each stream, echo its input, exit with a code, hold until
killed, or start itself as a grandchild. "Hold" connects to a socket the test
listens on. The fixture is found by going up from the test program until a
directory has `examples/process_fixture`, because cargo versions put test
programs in different places. A missing one fails with the command that builds
it.

**The child and a grandchild are checked one by one.** Each holds a connection
of its own, and a process is gone when its connection closes. That needs no
process id and no timing, and a test can tell a dead child with a living
grandchild from both being gone.

**The keeper talks to the system through a private trait**: look at the child,
signal, ask who is left, collect. A fake records the calls and plays any
answer. A gate in front of the real one answers "not conclusive" until the test
opens it, which makes an incomplete cleanup of real processes repeatable.

| Layer | Subject | Cases |
| --- | --- | --- |
| 1 | `CancelToken` | Clones share it; a wait ends on cancel; a cancelled token does not wait |
| 1 | `Task` | Starts once; refuses until collected; pending never blocks; a result is returned once; cancel then start never delivers the old result; a panic with text, with a `String` and with neither; a drop cancels and waits for work that notices; a drop gives up on work that does not; earlier cancelled work is waited for too; a result nobody takes whose destructor panics |
| 1 | `LastGood` | A failure keeps the reading; a success clears the failure; a change in place; a cancelled refresh |
| 1 | `Watch` | The initial value; `None` keeps the last one; no overlap; a stop between runs is immediate; a stop during a run; a panic keeps the value and shows in `status`; readers outlive the watcher |
| 1 | `TakeOnce` | Taken once; replaced; appended in order; an empty batch; a producer that panics while making its batch; an item whose destructor panics leaves the lock clean |
| 1 | `TakeOnce`, two producers and a taker | Each producer appends 20,000 numbered batches of three while a taker takes without pause. Both producers close a channel when they are done, and only a take after that may find the slot empty for good. Every id is there exactly once, every batch is whole, and each producer's ids are in order. |
| 1 | `Debouncer`, `ValueDebouncer` | A burst settles once; the exact end of a window; a value that changes back is new work; a failed attempt retries after the delay; success finishes only that value; deadlines |
| 1 | `JobLanes` | Order in a lane; lanes side by side; duplicate targets; the quit count; a panic reconciles once with the same request; two panics settle with an error and the lane goes on; a dead worker is never called twice with `Run`; a drop starts nothing queued |
| 1 | `PendingChanges` | Confirm before and after a snapshot; roll back; uncertain; an independent reload keeps running jobs; a late old snapshot; order of application |
| 1 | `InputQueue` | Typed ahead; one answer per question; the frame stays between questions; a frame type that is not text |
| 1 | Nothing private is printed | A marker as typed input, a line, output, input, an argument, a directory, a variable's value, a panic's message and a failure note, in every type and error that can hold it, also inside `CleanupIncomplete`: neither `Debug` nor `Display` shows it |
| 1 | Settings | From outside the crate, each settings type is made from its default and changed |
| 1 | `process::decision`, `capture` | Every pair of what is known about the child and its streams against timeout, grace, budget and kill, as a table; limits at, below and above a chunk border; long lines; a line split inside a character; no final line ending; `\r\n` |
| 1 | `process::group::table` | Recorded output of `ps` and of `/proc`: only the ended child; a living member; a member that ended too; the ended child missing; hidden processes; a name with spaces and brackets; text that cannot be read |
| 1 | The keeper with a fake | Ordinary cleanup requires a signal and two clean looks before collection. Cover an unknown child, loss before and after a signal, a survivor, an inconclusive answer, a live owner's second `kill`, a bounded drop and a reaper that finishes later. Count late answers and forbid any use of the id after collection. |
| 1 | Abandoned runs | Repeated and concurrent eligible cases return to zero retained keepers and children. Exercise every excluded outcome, the independent macOS recheck and the retry after a live owner's budget expires. Count looks through the async driver with an open output stream (ATK-39). |
| 1, 7 | Restricted visibility | With a readable same-owner PID 1 the Linux lister must still reject a restricted list. Compare real ordinary and restricted runs in an isolated Linux environment. |
| 1, 7 | `Process` with the fixture | Status and output; a failing status; a program that does not exist; both streams far past the limit at once; both overflow modes; input larger than a pipe; a child that ignores its input; lines from both streams; dropped lines are counted; a timeout, by passing a later `now` |
| 1, 7 | Cleanup with the fixture | For a normal end, a timeout, `kill` and a drop: the child's connection closes, and so does the grandchild's. A normal end with a stream held by a grandchild: `Running` until a later `now` passes the grace, then `Finished` with the whole output. |
| 1, 7 | Incomplete cleanup with the gate | `CleanupIncomplete` with the run's output, then `CleanupPending`; `kill` again with the gate open, then `Settled`; the same with a drop, where the reaper closes both connections |
| 1, 7 | `run_process` | Output; cancelled from another thread; cancelled before it starts; a timeout in real time, checked by its error only |
| 1 | macOS and Linux only | A child collected by the test: `Lost`, and the grandchild's connection stays open, because nothing signaled it. A descendant that made its own session keeps running and holds a stream: `has_stream_left_open`. |
| 1 | macOS and Linux only, in CI | A grandchild that belongs to another user: `CleanupIncomplete` with `Descendants` |
| 7 | Windows only | The test program starts itself again as the app, which starts a child and a grandchild and is killed: both connections close |
| 1, 7 | Async forms | The `Task` and `Watch` cases on both runtime types. Cancel a finished task whose result panics on drop and verify the hook runs on the caller and cancel returns. Check a missing runtime, an aborted future holding an `AsyncProcess` and a dropped runtime. |
| 2 | Both cross targets | `group` for each platform |

Compile-time checks: `Task<T>`, `Process` and `AsyncProcess` are `Send`, and
`LatestValue<T>` and `TakeOnce<T>` are `Send + Sync` for a `T` that is `Send`
(and `Sync` for `LatestValue`).

Feature rows: none, `process`, `tokio`, every feature.
`cargo tree -p avandar-tui-tasks -e normal --all-features` shows neither
ratatui nor crossterm, on Unix neither `nix` nor `process-wrap`, and with no
features this crate alone.

## Slices

| Slice | Needs | Adds | Proved in |
| --- | --- | --- | --- |
| `m6-tasks-core` | `m2-publish-ready` | The crate with every module but `process` and `asynchronous`, and `docs/tasks.md`. The crate is `publish = false` and not in the umbrella. | Layers 1 and 2 |
| `m6-tasks-process` | `m6-tasks-core` | `process`, the async forms, the fixture, the rest of `docs/tasks.md`, and the umbrella's `tasks`, `process` and `tokio`. Removes `publish = false`. | Layers 1, 2 and 7, with every [process proof](#process-proofs) |
| `m6-tasks-reaping` | `m6-tasks-process` | The Unix abandonment exception and Linux lister test (ATK-34), async look count (ATK-39) and output flag wording (ATK-40). Required before any first release. | Layers 1, 2 and 7 |
| `m6-dif-watchers` | `m6-tasks-process`, `m4-dif-theme` | dif's watchers, take-once slots and settling | dif's own tests |
| `m6-huckleberry-tasks` | `m6-tasks-process`, `m5-huckleberry-data-table` | huckleberry-cli's check, reads, facts and input queue | huckleberry-cli's own tests |
| `m13-brain-background` | `m6-tasks-process`, `m6-tasks-reaping`, `m13-brain-documents` | brain's debouncer, job lanes, share worker and probe | brain's own tests |

`m6-dif-watchers` uses nothing of `process`. It waits because no app adopts a
crate before its first complete capability has passed.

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
| The "Send all" flag and the "send now" list in `src/inject/mode.rs`, the regenerate flag in `src/web/mod.rs` | `TakeOnce<()>` for the flags, and `TakeOnce<Vec<String>>` for the list: `append` per request, `take` per pass | The delivery mode, the count and the JSON |

Two browser requests that arrive together, or while the app takes the list,
lose no message id and deliver none twice. Leaving dif waits at most two
seconds for each of its two watchers that is in the middle of a pass, where it
waited without a limit before.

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

brain ignores a cleanup that fails today. With `CleanupIncomplete` it logs what
is left, and answers the probe or the share from the `run` in the error.

## Decisions

### Made in this spec

| Decision | Why | Rejected |
| --- | --- | --- |
| Requests that add up are appended to a list in the slot | The one step needs no code of the app's, so it can run under the lock whole | Joining with a closure, which loses a request to a second producer or a taker, or runs the app's code under the lock |
| `append` belongs to `TakeOnce<Vec<T>>` | One slot type to learn, and `take` and `is_waiting` mean the same | A type of its own for lists |
| A started child takes `std::process::Command` | Apps already build one, and it carries the environment and the directory. The toolkit owns only the streams and the group. | A command type of its own |
| One thread owns the child, and later becomes its reaper | The order of signal, question and collection holds by construction, and nothing is handed over when a value is dropped | A lock shared by the app's thread and a waiting one; a second thread that takes over |
| The process table decides who is left on Unix | The answer to a signal is the same with and without a survivor, on both systems | Trusting the signal's answer; collecting the child first and asking afterwards, which gives up its id |
| `ps` reads the table on macOS | It is part of the system, and it runs only after a child ended | A new dependency for one call |
| `process-wrap` only on Windows | The standard library and `rustix` do all of it on Unix, and `process-wrap` collects as it looks | Both on Unix |
| An incomplete cleanup is an error with the run's result inside | A finished run must mean that everything is gone, and the output must not be lost | A finished run with a flag that nobody reads; an error without the output |
| Detached processes stay with the standard library | Nothing about them needs this crate, and an owned child can never slip out | A `detach` method; a second kind of `Process` |
| The async process is the thread process on a thread of its own, tied to its runtime by a Tokio blocking task | One implementation of limits and cleanup, no `process` or `signal` feature of tokio, and a timeout and a cancel that do not wait for a busy pool | `process-wrap`'s tokio side, whose drop ends only the child on Unix; driving the run on the blocking pool, which leaves a child without its timeout while the pool is busy; refusing a start because no blocking thread appears free, which a call that does not wait cannot decide |
| Past the limit, output is read and dropped by default | A child that is no longer read blocks, or dies of a closed pipe, and the reason is hard to see | Stopping to read; failing by default |
| Old lines are dropped, never the child held up | A progress line is only useful when it is new | A bounded queue that blocks the child |
| A panic's message is a field and is not printed | A message can quote the value that caused it. The app's panic hook has printed it already. | Printing it in the error |
| Cancelling a thread task never joins its worker, dropping it waits up to 500 ms for its workers | The first happens on a key press, the second when the app leaves | Waiting in both; waiting in neither |
| `start` returns an enum, and a thread that would not start is reported by `collect` | Every failure of the work arrives in one place | A `bool`; a `Result` as well as a status |
| Watchers hand out `Arc<T>` | Reading happens on every pass | Cloning the value, which would also run under the lock |
| Two debouncers | One reacts to events with no value, the other to a value and its retries. Joined, each would carry the other's empty half. | One type with options |
| One thread per job, none while a lane is empty | An idle app has no idle threads | A standing thread per lane |
| `collect` returns one settlement at a time | The app acts on each before the next, and a job started in reaction keeps its order | A list |
| No polite stop for background children | No adopter needs one, and the pane has it | A grace period before every kill |

### Made for the user, not by them

| ID | What it settles here |
| --- | --- |
| [PX6](roadmap.md#made-for-the-user-not-by-them) | `InputQueue` is generic over its frame, so huckleberry-cli queues against strings now and against ratatui lines from M9.a on, with no change to this crate. |
| [PX10](roadmap.md#made-for-the-user-not-by-them) | `process-wrap` stays at 11.1, whose floor is Rust 1.88. As amended by PX15, this crate has no direct `nix`. |
| [PX14](roadmap.md#made-for-the-user-not-by-them) | The design was approved for drafting only: this crate and the other toolkit crates do not depend on each other, and its platform proofs stay pending. |
| [PX15](roadmap.md#made-for-the-user-not-by-them) | On Unix, `rustix` 1 with `process` sees an exit without collecting the child and signals its group, and its types stay private. |
| [PX19](roadmap.md#made-for-the-user-not-by-them) | The crate is `publish = false` and out of the umbrella until `m6-tasks-process` has passed everything, and no app adopts it before that. |
| [PX20](roadmap.md#made-for-the-user-not-by-them) | The first version of this spec was sent back for changes, which this version has. |
| [PX23](roadmap.md#made-for-the-user-not-by-them) | `process-wrap` 11.1 is a dependency on Windows only, behind `process`, and Unix uses `rustix` 1 alone. A limit that ran out or a closed stream is never taken as proof of a cleanup: the end of the child and an empty job are. |
| [PX24](roadmap.md#made-for-the-user-not-by-them) | This version was approved for the user as the basis for the plans. Its platform proofs stay pending. |
| [PX69 and PX79](roadmap.md#made-for-the-user-not-by-them) | A keeper may release an abandoned Unix run's ended child only under the conditions in [Process life](#process-life). The group stays unproved. |
| [PX72](roadmap.md#made-for-the-user-not-by-them) | The stream flag says that the wait ended. The reader can go on draining the pipe. |

## Process proofs

`m6-tasks-process` landed these checks in the
[three-platform run](https://github.com/AvandarLabs/avandar-tui-kit/actions/runs/53112585419).
Keep them alongside the separate tests for abandoned runs.

| Proof | It has passed when |
| --- | --- |
| On the hosted Windows runner, ending the job ends the child and a grandchild | After a timeout, a `kill`, a drop and the death of the app, both connections close. In the first three, the job is also seen to be empty. |
| On Windows, the child's own end is seen while a grandchild holds its stream | `stream_grace` starts at the child's end, the grandchild runs until the grace is over, and the run is `Finished` with the whole output |
| A cleanup that came back incomplete succeeds when it is asked for again | With the gate in front of real processes, on all three platforms: an error first, then `Settled`, with both connections closed |
| A survivor that belongs to another user is not taken for an empty group on macOS | On the hosted macOS runner, with a grandchild started as another user: `ps` shows it, and the run is `CleanupIncomplete` with `Descendants` |
| The crate builds at Rust 1.88 with every feature on all three platforms | CI's 1.88 build is green |

Measured while this spec was written, with `rustix` 1.1:

- On macOS and Linux, a child that ended is seen without collecting it, its
  living grandchild is found in the process table, one signal ends it, and the
  child's status is still there to collect afterwards.
- On Linux, a grandchild that belongs to root survives a signal to the group
  that reports success. `/proc` shows it. With `/proc` set to hide other
  users' processes, the answer is not conclusive, as it should be.
- On both, a child collected by someone else is seen as lost while its
  grandchild is still alive.
- Two producers and a taker on the slot above, in 30 runs: no id lost, none
  doubled.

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
