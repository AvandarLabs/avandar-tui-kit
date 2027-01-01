# Background work for terminal apps: the `avandar-tui-tasks` crate

<small>Prepared December 31, 2026</small>

<small>

> <table border="0">
> <tr><th colspan="2">Files</th><th colspan="2">Lines</th></tr>
> <tr><td>Changed (total)</td><td>30</td><td>Insertions (+)</td><td>4,437</td></tr>
> <tr><td>Added</td><td>29</td><td>Deletions (-)</td><td>0</td></tr>
> <tr><td>Deleted</td><td>0</td><td>Net change</td><td>+4,437</td></tr>
> </table>

</small>

## 1. Purpose

Terminal apps built on this toolkit have to keep drawing while something slow
happens: reading a repository's state, checking a version, saving an edit.
The apps this toolkit was extracted from wrote that machinery themselves, each
app its own part of it: threads with stop flags and sleep loops, timers that
wait for files to stop changing, and hand-built queues. Such code has to get the same things right
every time. Quitting should not wait on a stuck thread without limit, a panic on
a background thread should reach the screen as a failure, and two requests that
other threads hand to the app's loop at the same moment should both be served. This
change adds one crate of parts that an app calls from its own event loop. No app
calls it yet.

This change:

- Adds the crate, with one way to pass a value between threads and one way to
  turn a background panic into a value (§4).
- Gives an app a cancellable task, a value that refreshes itself, and a
  one-time hand-over of requests between threads (§5).
- Adds timers that wait for events to stop or a value to stop changing, and a
  queue for answers typed before their question appears (§6).
- Queues the app's saves and other edits, and if one's thread crashes, checks
  what happened instead of repeating it (§7).
- Lets an app show a change before it knows the change was saved (§8).

## 2. Background technical context

```text
crates/
├── avandar-tui-kit/
└── avandar-tui-tasks/      (new)
    └── src/
        ├── task.rs         (new)
        ├── last_good.rs    (new)
        ├── watch/          (new)
        ├── debounce/       (new)
        ├── input_queue.rs  (new)
        └── jobs/           (new)
```

<small>

| Unit | What it is |
| --- | --- |
| `avandar-tui-kit` | The umbrella crate<sup> G21</sup> an app can depend on to get the toolkit's other crates, each behind a cargo feature. This change does not add the new crate to it. |
| `avandar-tui-tasks` | The new crate for work that would otherwise stall an app's screen. The app calls it from its own event loop. |
| `task.rs` | `Task`, one run of a slow function at a time, such as a version check. The app can cancel it and collects<sup>G4</sup> the result later. |
| `last_good.rs` | `LastGood`, which keeps the last successful reading<sup> G18</sup> on hand while a new one is pending or has failed. The app feeds it, often from a `Task`. |
| `watch/` | `Watch`, which recomputes a value on its own thread, and `LatestValue`, which reads it. Also `TakeOnce`, which hands a request from one thread to another. |
| `debounce/` | `Debouncer`, which waits for events to stop arriving, and `ValueDebouncer`, which waits for a value to stop changing. The app passes each the current time from its loop. |
| `input_queue.rs` | `InputQueue`, which holds what a person types before the question it answers is on screen. The app takes inputs from it one at a time. |
| `jobs/` | `JobLanes`, which queues changes such as saves and runs them on threads. `PendingChanges` lays each change over the data the app last read, so the app can draw it before a new read includes it. |

</small>

## 3. Shape of the solution

The crate is a set of parts, not a framework. The app keeps its loop and its
state. On each pass it collects<sup>G4</sup> what has arrived, ticks<sup>G20</sup> whatever is waiting
for time, and draws. It starts work whenever it needs some. The crate uses the standard library alone: no
async runtime and no terminal library. §5 and §7 both build on the threads of
§4. The timers and input queue of §6 start no thread and depend on none of the
others. §8 displays the changes that §7 queues.

```mermaid
flowchart TD
    app["App thread: its own loop<br/>starts work, draws<br/>and collects"]
    parts["Task, Watch and JobLanes: the parts that start threads"]
    worker["worker.rs (private): starts<br/>a named thread, catches<br/>its panic, records<br/>that it ended"]
    thread["Background thread: runs<br/>the function<br/>the app passed in"]
    slot["slot.rs (private): one value behind a lock, only moved in or out"]
    app -- "start" --> parts
    parts -- "ask for a thread" --> worker
    worker -- "spawns" --> thread
    thread -- "leaves its result" --> slot
    slot -- "collect or latest reads it<br/>without waiting<br/>for the work" --> app
```

> *Only `Task`, `Watch` and `JobLanes` start threads, and a result returns to
> the app only when the app asks for it. Nothing wakes the app's loop.*
>
> **Diagram key**
>
> | | |
> | --- | --- |
> | **start** | The app calls `start` on one of these three parts. |
> | **spawns** | `worker.rs` creates the background thread. |

| Part | Threads it starts | How the app gets the outcome |
| --- | --- | --- |
| `Task` | One per start | `collect` |
| `Watch` | One, for its whole life | `latest`, `status` |
| `JobLanes` | One per running job<sup>G8</sup> | `collect` |
| `LatestValue`, `TakeOnce` | None | `latest`, `take` |
| `Debouncer`, `ValueDebouncer` | None | `tick`, `is_due` |
| `LastGood`, `InputQueue`, `PendingChanges` | None | `get`, `take`, `apply_to` |

The parts without a thread do something only when the app calls them. The two timers take the current
time as an argument, so their tests make up the time instead of sleeping.

## 4. The parts that start threads share how they pass values, catch panics and limit waits

`Task`, `Watch` and `JobLanes` are the three parts that start threads, and this
section covers how each starts one, catches its panic and stops waiting for it.

### 4.1 While a shared value is locked, the crate only moves it in or out

`slot.rs` is an `Option<T>` behind a mutex. While the lock is held, a value is
moved in or out and nothing of the app's runs: no closure, destructor, clone,
comparison or `Debug`. A value that a call replaces is returned to the caller
and dropped<sup>G5</sup> after the lock is free.

That rule is why a poisoned lock<sup> G14</sup> is simply used again. A panic cannot interrupt
a change halfway, so whatever the slot<sup>G16</sup> holds is whole. Reading the
latest value copies only the shared handle (`Arc`) to it. The one operation
that does more than that, or than swapping a value, is adding to a waiting list:

**File: `crates/avandar-tui-tasks/src/slot.rs`**

```rust {6-10}
impl<T> Slot<Vec<T>> {
    pub fn append(&self, mut items: Vec<T>) {
        if items.is_empty() {
            return;
        }
        let mut waiting = self.lock();
        match waiting.as_mut() {
            Some(batch) => batch.append(&mut items),
            None => *waiting = Some(items),
        }
    }
}
```

The items already exist when `append` is called, so a producer that panics while
building them has changed nothing. Moving them is one step under one lock, so a
thread that calls `take` gets all the items of one `append` call or none of
them.

### 4.2 A panic in a background thread comes back as `TaskError::Panicked`

`worker.rs` is the only place in the crate that starts a thread. It runs the
app's function inside `catch_unwind` and keeps the panic's text, when it has
any, for the app to read.

**File: `crates/avandar-tui-tasks/src/worker.rs`**

```rust {10,11}
impl Worker {
    ...
    fn spawn(name: &str, work: impl FnOnce(&CancelToken) + Send + 'static) -> io::Result<Self> {
        ...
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
    ...
}
```

The first highlighted line sets an "ended" flag on the way out of the thread.
Because it is declared first it runs last, so the `Task`, `Watch` or `JobLanes`
that started the thread, on seeing the flag, knows that the app's function has
returned or panicked and that the thread has let go of everything it was given. This is not a thread join<sup>G9</sup>: the
thread itself, and its thread-local destructors, may still be running.

When the system refuses to start a thread, the app also gets an error value,
`TaskError::Start`.

A panic can carry any object, not only text, and destroying
that object can panic again. The crate deliberately never destroys (leaks) what
the second panic carries, because that could panic a third time.

Two limits follow from how Rust panics work:

- **The process's panic hook<sup> G13</sup> runs first, on the thread that panicked.** A hook
  that restores the terminal must act only for the thread that owns the
  terminal, or the app goes on drawing into a restored screen.
- **A panic can surface on the app's own thread.** When the app
  cancels a task, or drops<sup>G5</sup> a task or job<sup>G8</sup> queue, a result that is ready but not
  collected<sup>G4</sup> normally runs its destructor there. A panic in it is swallowed, but the hook
  has already run on that thread.

Error values keep the panic's text in a field, and print only its length in
`Debug` and `Display`, because the text can quote whatever the work was doing.

### 4.3 Background work is asked to stop, and destroying a task, watcher or job queue waits a limited time for its own threads only

A thread cannot be stopped from outside. `CancelToken` is the request: work
looks at it between steps, or calls `wait_timeout` on it where it would have
slept, and wakes as soon as the owner cancels. A cancel never joins<sup>G9</sup> a thread,
because it happens on a key press.

A drop<sup>G5</sup> does wait, up to a limit:

| What is dropped | What it asks of running work | Threads it waits for | Default limit |
| --- | --- | --- | --- |
| `Task` | Cancels the pending run's token<sup>G3</sup> | Every thread this task started that is still running | 500 ms in total |
| `Watch` | Cancels the watcher's<sup>G22</sup> token<sup>G3</sup> | The watcher's<sup>G22</sup> thread | 2 s |
| `JobLanes` | Nothing: a job<sup>G8</sup> receives no cancel request | Running jobs<sup>G8</sup> marked `holding_quit` | 2 s in total |

The limit does not cover destructors of the app's own values that run on the
dropping<sup>G5</sup> thread, such as a task result that is ready and not collected<sup>G4</sup>. Those
must not block, or the drop blocks with them. A result that owns a `Watch`, for
example, waits out that watcher's<sup>G22</sup> own limit on top.

This change also edits the spec, `docs/specs/avandar-tui-tasks.md`, to promise
only this. Dropping<sup>G5</sup> the owner "returns within a stated time" became "waits a
stated time for the workers<sup>G24</sup> it owns directly", "the UI never waits" gained the
condition that destructors do not block, and `Task::cancel` changed from
"without waiting" to "never joins<sup>G9</sup> the task's worker".

## 5. Results are collected on the app's loop and never waited for

This section covers `Task`, `LastGood`, `Watch`, `TakeOnce` and `LatestValue`:
how the app learns, without waiting, whether background work is done and what
came back.

### 5.1 A cancelled task can never deliver its old result to a newer run

A `Task` holds at most one pending run. `start` while one is pending, or while
its result is uncollected, returns `AlreadyPending`.

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Pending : start returns Started
    Pending --> Pending : start returns AlreadyPending
    Pending --> Idle : collect returns Finished or Failed, once
    Pending --> Idle : cancel forgets the result
```

> *A cancel returns the task to Idle at once, although the old thread may still
> be running.*
>
> **Diagram key**
>
> | | |
> | --- | --- |
> | **Idle** | The task holds no run. |
> | **Pending** | A run has started, and the app has neither collected<sup>G4</sup> its result nor cancelled it. |

Each run has its own slot<sup>G16</sup> for its answer. `cancel` cancels that run's token<sup>G3</sup> and
gives up the task's handle on the slot, so the old thread writes into a slot
nobody reads. Two runs of one task can therefore overlap. Work that must not
overlap with itself belongs in a job lane<sup> G10</sup> (§7).

**File: `crates/avandar-tui-tasks/src/task.rs`**

```rust {12}
impl<T: Send + 'static> Task<T> {
    ...
    pub fn collect(&mut self) -> TaskStatus<T> {
        let Some(run) = &self.pending else {
            return TaskStatus::Idle;
        };
        let Some(answer) = run.take_answer() else {
            return TaskStatus::Pending;
        };
        // The work is over, so it is not cancelled: a clone of its token may
        // still be in use.
        self.keep_for_drop(Run::finish);
        ...
    }
    ...
}
```

Collecting<sup>G4</sup> a result keeps the thread's handle for the drop wait<sup> G6</sup> and leaves the
token<sup>G3</sup> alone. Only work that is still pending is ever cancelled.

An app usually pairs a `Task` with a `LastGood`. `LastGood` holds the last successful reading<sup> G18</sup>, whether a
new one is on its way, and the last failure's note, so a failed refresh leaves
the old reading on screen.

### 5.2 A watcher recomputes a value on one thread until it is stopped or panics

`Watch` runs the app's function at once and then again one interval (1 s by
default) after the previous run ends, so runs never overlap. Returning `None`
keeps the current value. Readers get the value as an `Arc`, which makes reading
a large one on every redraw free of copies.

A panic ends the watcher<sup>G22</sup> for good. The last value stays readable and `status`
reports `Panicked`. `status` checks whether the thread has ended before it
checks for a stored panic, so a panic never shows up as an ordinary stop:

**File: `crates/avandar-tui-tasks/src/watch/mod.rs`**

```rust {5,6}
impl<T> Watch<T> {
    fn current_status(&self) -> WatchStatus {
        // Read before the panic: the thread stores a panic before it ends, so
        // a panic is never shown as stopped.
        let has_ended = self.worker.has_ended();
        match self.panic.get() {
            ...
            None if self.is_stopped || has_ended => WatchStatus::Stopped,
            None => WatchStatus::Running,
        }
    }
    ...
}
```

`Stopped` means a stop was asked for, or the thread ended because its function
cancelled the token<sup>G3</sup>. After a stop was asked for, it does not mean the thread has
ended. `stop` waits up to
2 s, by default, for a run in progress and returns `false` if the run outlives that. Such a
run can still publish a value, or panic and turn the status into `Panicked`.

### 5.3 A request handed between threads is taken at most once

`TakeOnce` is a shared slot<sup>G16</sup> for one-off requests, such as "regenerate" sent by a
server thread to the app's loop. `put` replaces a request nobody took and
returns it. `take` empties the slot.

Requests that add up use `TakeOnce<Vec<T>>` and `append` (§4.1). Every appended
item is returned by exactly one take, unless a `put` replaces it first and
returns it. Items keep their order within a call, and calls keep their order
within a thread. A test runs two producers of 20,000 batches<sup>G2</sup> each against a
taker that never pauses, and checks that no batch ever arrives in two pieces.

`LatestValue` is the holder that `Watch` publishes its value into and that
readers read from. Its clones share one value, and an app or a test can also use
it without a watcher<sup>G22</sup> and publish into it by hand.

## 6. Timers and typed input are plain values the app drives

This section is independent of §4 and §5: its timers and input queue start no
thread.

### 6.1 `Debouncer` turns a burst of events into one

Each `record_event` restarts the window<sup>G23</sup>. The app calls `tick` with the current
time, and it returns `Settled` once, when the window has ended, including when
it ends exactly now.

### 6.2 `ValueDebouncer` waits for a value to hold still, then paces the attempts to act on it

The app calls `observe` with the current value on each pass. A different value
restarts the window<sup>G23</sup> (3 s by default) and counts as new work, even if it equals
one handled earlier. With the default settings, where the second argument of
`record_attempt` says whether the attempt succeeded:

| Time | Call | Effect |
| --- | --- | --- |
| 0 s | `observe("abc")` | Due at 3 s |
| 2 s | `observe("abd")` | The value changed, so now due at 5 s |
| 5 s | `is_due` is true; `record_attempt(now, false)` | Due again at 8 s |
| 8 s | `is_due` is true; `record_attempt(now, true)` | Finished. `settled_value` still returns `"abd"` |

`record_attempt` takes no value. It applies to whatever value is observed at the
moment of the call, provided that value has held still:

**File: `crates/avandar-tui-tasks/src/debounce/value.rs`**

```rust {5-8}
impl<T: Clone + PartialEq> ValueDebouncer<T> {
    ...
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
    ...
}
```

This is safe when the attempt finishes before the app observes a new value, as
an attempt made directly in the loop does. An app whose attempt runs on a thread
has two things to handle:

- **A slow attempt can mark the wrong value done.** If an attempt on `"abd"`
  starts at 5 s, the value becomes `"abe"` at 6 s and the attempt succeeds at
  11 s, the call marks `"abe"` finished although nothing was done for it. The
  app has to record only if every value it observed since the attempt started
  equals the one it acted on. Comparing `settled_value` at the end misses a value
  that changed and changed back.
- **The deadline stays in the past while the attempt runs.** `next_deadline`, the
  time at which the next attempt falls due, changes only on `record_attempt` or
  a new value, so a loop that sleeps until
  the deadline has to leave it out while an attempt is in flight.

No call tells the debouncer that an attempt has started, so the crate can check
neither rule, and the docs leave both to the app. The rustdoc of
`record_attempt` states the first. For the second, the rustdoc of `next_deadline`
says that the deadline stays in the past, and step 4 of the loop in
`docs/tasks.md` says to leave the timer out of the wait.

A window<sup>G23</sup> or delay too long to represent as an instant never ends, in both
timers.

### 6.3 Each question on screen takes at most one typed input from `InputQueue`

`InputQueue` is for a program that asks a person questions one after another:
what they type before a question is ready is kept. `show` marks a question as
waiting and stores how it looks, `take` returns the oldest input only while a
question waits, and the last frame<sup>G7</sup> stays on screen between questions. Once a
question has its answer, the next input stays queued until another question is
shown. The frame type is the app's choice, and `Debug` shows how many inputs are
queued and whether a question waits, never what was typed.

## 7. `JobLanes` runs queued saves and edits in order, and never asks the app to redo one whose thread crashed

This section is for work that changes something and has to outlive the dialog
that started it. It uses the threads of §4 and is independent of §5 and §6.

### 7.1 Each queue of jobs (a lane) runs one job at a time, and separate lanes run side by side

A lane<sup>G10</sup> is a queue of jobs<sup>G8</sup>, named by any value of the app's own type, such as
`Change` or `Preview`, and it exists while a job names it. A job may also name a
target<sup>G19</sup>, the thing it works on, such as a file. `start` returns `Accepted` with a
`JobId`, or `DuplicateTarget` with the id of a job, in any lane, that names
the same target and whose result the app has not collected<sup>G4</sup> yet. Jobs in one lane start and settle<sup>G15</sup> in the order they were queued.

`collect` returns at most one settlement<sup>G15</sup> per call, looking at lanes<sup>G10</sup> in their
sort order, so an app calls it until it returns `None` and gives the lane it
cares most about the name that sorts first. The call does not wait for a job<sup>G8</sup>. It does copy the next
job's request and start its thread, on the app's thread.

### 7.2 When a job's thread crashes, the app's function is called once more, in `Reconcile` mode, to find out what happened

The thread running a job<sup>G8</sup> (its worker<sup>G24</sup>) can panic after it changed something and
before it returned an answer. Running the
request again could apply the change twice, so the lane<sup>G10</sup> calls the app's function
once more with the same request and `JobMode::Reconcile`, which means: find out
what happened and report it, and never do the work.

**File: `crates/avandar-tui-tasks/src/jobs/lane.rs`**

```rust {6-9}
impl<K, R: Clone + Send + 'static, S: Send + 'static> Lane<K, R, S> {
    ...
    pub fn collect(&mut self, work_function: &WorkFunction<R, S>) -> Option<JobSettlement<S>> {
        let running = self.running.as_mut()?;
        let result = running.run.take_answer()?;
        if result.is_err() && running.mode == JobMode::Run {
            running.mode = JobMode::Reconcile;
            running.run = start_run(&running.job, JobMode::Reconcile, work_function);
            return None;
        }
        let settled = self.running.take()?;
        ...
    }
}
```

Take a lane<sup>G10</sup> holding job<sup>G8</sup> 1, "save `a.txt`", and job 2 behind it:

1. Job<sup>G8</sup> 1's worker<sup>G24</sup> writes the file and then panics.
2. The next `collect` sees the error, starts a second worker<sup>G24</sup> for job<sup>G8</sup> 1 in
   `Reconcile` mode and reports nothing. Job 2 keeps waiting.
3. The second worker<sup>G24</sup> reads the file and returns "saved".
4. The next `collect` returns job<sup>G8</sup> 1 with that result and
   `is_reconciled: true`, and starts job 2.

```mermaid
stateDiagram-v2
    [*] --> Waiting : start accepts the job
    Waiting --> Running : its lane is free
    Running --> Settled : collect takes the result
    Running --> Reconciling : collect finds<br/>the worker died
    Reconciling --> Settled : collect takes the second result or error
    Waiting --> Discarded : lanes are dropped
    Running --> Uncollected : lanes are dropped
    Reconciling --> Uncollected : lanes are dropped
```

> *A job<sup>G8</sup> gets at most one second worker<sup>G24</sup>. If that one dies too, the job settles<sup>G15</sup>
> with an error and the lane<sup>G10</sup> moves on.*
>
> **Diagram key**
>
> | | |
> | --- | --- |
> | **Waiting** | The job<sup>G8</sup> is queued in its lane<sup>G10</sup>. |
> | **Running** | The job's<sup>G8</sup> first worker<sup>G24</sup> has not been collected<sup>G4</sup>. |
> | **Reconciling** | A second worker<sup>G24</sup> is finding out what happened. |
> | **Settled<sup>G15</sup>** | The app has the job's<sup>G8</sup> result or an error. |
> | **Discarded** | The job<sup>G8</sup> never started. |
> | **Uncollected** | The job<sup>G8</sup> started, and the app never collects<sup>G4</sup> its result. |

Three things count as a dead worker<sup>G24</sup>: a panic, a thread the system would not
start, and a request whose `Clone` panics when the lane<sup>G10</sup> copies it for the
worker. In the last two the app's function never ran in `Run` mode, so a
`Reconcile` call can be the first call it receives for a job<sup>G8</sup>. The function has to
answer correctly in `Reconcile` mode when nothing was done.

An error in a settlement<sup>G15</sup> means the outcome is unknown. It does not mean the
change was not made.

### 7.3 Destroying `JobLanes` never starts queued jobs, and waits only for running jobs marked `holding_quit`

A job<sup>G8</sup> built with `holding_quit` counts in `num_holding_quit`, whether it is
running or waiting, so an app can ask the person before quitting. A drop<sup>G5</sup> never
starts a queued job, including a marked one<sup> G11</sup>. It waits up to 2 s in total, by default, for
running marked jobs, and leaves the rest to finish unwatched. A running job is
not asked to stop, because the app's job function receives no token<sup>G3</sup>.

### 7.4 A panic while the crate copies, compares or destroys the app's values does not lose a queued job or jam a lane

The lanes<sup>G10</sup> copy, compare and drop<sup>G5</sup> values of the app's types, on the app's thread.
Each of those can panic:

| What panics | What happens |
| --- | --- |
| Copying a request for its worker<sup>G24</sup> | Counts as a dead worker<sup>G24</sup> (§7.2) |
| Dropping<sup>G5</sup> a request, target<sup>G19</sup> or lane<sup>G10</sup> name | Swallowed, after the job<sup>G8</sup> is safely stored, settled<sup>G15</sup> or refused |
| Copying or comparing a lane<sup>G10</sup> name while removing an empty lane | The settlement<sup>G15</sup> is still returned, and the empty lane<sup>G10</sup> stays for the next job<sup>G8</sup> |
| Comparing targets<sup>G19</sup> or lane<sup>G10</sup> names inside `start` | The panic reaches the code that called `start`, and the queued jobs<sup>G8</sup> are unchanged |

Each value is dropped<sup>G5</sup> by its own call, because two destructors that panic during
one drop abort the process.

## 8. A change shows on screen until the app withdraws it, or reports newer data once its job is over

A job<sup>G8</sup> from §7 can take a while, and the app should not look unchanged
meanwhile. `PendingChanges` holds what the app has asked a lane<sup>G10</sup> to do and
overlays<sup>G12</sup> it on the data the app last read, so a completed item looks completed before the save
returns. It knows jobs only by their `JobId`.

```mermaid
stateDiagram-v2
    state "Job still running" as Running
    state "Job over, data<br/>not read since" as Awaiting
    state "No longer shown" as Gone
    [*] --> Running : insert
    Running --> Awaiting : confirm or mark_uncertain
    Running --> Gone : roll_back
    Running --> Gone : confirm or mark_uncertain, snapshot already covers the job
    Awaiting --> Gone : observe_snapshot covers the job, or observe_reload
```

> *A change leaves the screen when the app says it failed, or when it
> reports fresh data and the job<sup>G8</sup> is over. A running job's change is never removed by new
> data.*
>
> **Diagram key**
>
> | | |
> | --- | --- |
> | **insert** | The app adds the change to `PendingChanges`. |
> | **roll_back** | The app says that nothing changed. |

The app calls `confirm` for success, `roll_back` when the worker<sup>G24</sup> reports that
nothing changed, and `mark_uncertain` for a settlement<sup>G15</sup> with an error.
`observe_snapshot(through)` says that data read after job<sup>G8</sup> `through` finished has
arrived. `observe_reload` says the app read data for some other reason,
and removes every change the app has confirmed or marked uncertain. It names no
job, so the app has to make sure that data was read after those jobs ended, as
its rustdoc says.

**File: `crates/avandar-tui-tasks/src/jobs/pending.rs`**

```rust {4,7,11,12}
impl<C> PendingChanges<C> {
    ...
    pub fn observe_snapshot(&mut self, through: JobId) {
        self.shown_through = self.shown_through.max(Some(through));
        let shown_through = self.shown_through;
        self.changes
            .retain(|id, pending| pending.is_running || Some(*id) > shown_through);
    }
    ...
    fn settle(&mut self, id: JobId) {
        if Some(id) <= self.shown_through {
            self.changes.remove(&id);
        } else if let Some(pending) = self.changes.get_mut(&id) {
            pending.is_running = false;
        }
    }
}
```

`shown_through` remembers the newest job<sup>G8</sup> any snapshot<sup>G17</sup> has covered. It handles a
snapshot that arrives before the app has
collected<sup>G4</sup> the job's settlement<sup>G15</sup>, and `max` stops an older snapshot that arrives
late from moving it backward. With changes `a`, `b` and `c` for jobs 1 to 3:

| Call | Changes still laid over the data |
| --- | --- |
| `insert` for jobs<sup>G8</sup> 1, 2 and 3 | a b c |
| `confirm(1)`, `mark_uncertain(2)` | a b c |
| `observe_snapshot(3)` | c, because the app has not confirmed job<sup>G8</sup> 3 yet |
| `confirm(3)` | none, because the snapshot<sup>G17</sup> already covered job<sup>G8</sup> 3 |

Two more conditions are left to the app. The rustdoc of `PendingChanges` states
the first, and the rustdoc of `apply_to` the second:

- **The app has to send all changes held in one `PendingChanges` through one lane<sup>G10</sup>.** "Data read
  after job<sup>G8</sup> 3 covers jobs 1 and 2" holds only when the jobs ran one after
  another.
- **Fresh data can already include a change that is still laid over<sup> G12</sup> it.** This
  happens when a reload runs while the job<sup>G8</sup> is running or not yet collected<sup>G4</sup>. An
  `apply` function that adds a row, for example, has to check that the row is
  not there already.

## 9. Decisions

- **Background work runs on plain threads, with no async runtime required.** The
  alternative was to build on an async runtime, which every app would then
  compile. Apps that already run one get async forms in a later change; if no
  adopter<sup>G1</sup> runs without a runtime, the thread forms could be reconsidered.
- **Cancelling never waits for a thread, and destroying a task, watcher<sup>G22</sup> or job<sup>G8</sup>
  queue waits a limited time.**
  Waiting in both would freeze a key press, and waiting in neither would let the
  app exit while a child process or a change is mid-way. An adopter<sup>G1</sup> whose work routinely
  needs longer than the limit would change the default.
- **A task or job<sup>G8</sup> thread that will not start is reported by `collect`, not by
  `start`.** A `bool` or a `Result` from `start` would give failures two places
  to arrive. `Watch::start` differs and returns a `Result`; the reason is not
  recorded.
- **Requests that pile up between threads are added to one waiting list in a
  single locked step.** Combining them
  with a closure would run app code under the lock, or lose a request to a
  second producer between reading and writing.
- **A job<sup>G8</sup> whose thread crashes is followed by a check of what happened, never
  by a retry.** A retry could
  make one change twice. The docs of `JobMode::Reconcile` forbid doing the work
  again for every app, including one whose changes are all safe to repeat.
- **The app's job<sup>G8</sup> function gets no cancel token<sup> G3</sup>.** The alternative is to pass
  one, as `Task` and `Watch` do. The reason is not recorded; a long-running job
  that an adopter<sup>G1</sup> needs to abandon would reverse it.
- **`Debouncer` and `ValueDebouncer` are two separate timer types rather than
  one with options.** One reacts to events that
  carry no value, the other to a value and its retries.
- **`ValueDebouncer`, the timer that waits for a value to stop changing, does
  not keep track of an attempt that runs on a thread: its docs say what the app
  has to do.** The alternative was a call that starts
  an attempt and returns a ticket: `next_deadline` would give no time while the
  ticket is out, and `record_attempt` would ignore a ticket for an earlier value,
  so an app could make neither mistake of §6.2. That API would differ from the
  spec's, and the one planned use of the timer, in
  `docs/plans/m6-dif-watchers.md`, makes its attempt on the app's own loop. An
  adopter<sup>G1</sup> that runs the attempt on a thread could reverse it.
- **Reading the latest value from a watcher<sup>G22</sup> or a `LatestValue` returns a shared
  handle (`Arc`) to it, not a copy of the value.** The alternative was to clone
  the value for each reader. The app reads on every pass of its loop, and a
  clone would also run the app's code while the value is locked, against the
  rule in §4.1.
- **A job<sup>G8</sup> gets its own thread, and an empty lane<sup>G10</sup> has none.** A standing thread
  per lane would leave an idle app with idle threads.
- **The text of a background panic is kept in the error for the app to read,
  and the crate never prints it.** The alternative was to print it as part of
  the error. The text can quote the value that caused the panic, and the panic
  hook<sup> G13</sup>, which runs first, has already had the chance to print it.

## 10. Decisions made for you

These entries record choices made for the whole toolkit plan that bear on this
change.

### PX1 Size of a change

Keep each change independently testable. Split large crates by module family and move real callers early so interface gaps surface in time. Each app’s changes run in order because they share files.

### PX2 Shared edits

Only disjoint registration rows and derived lockfile updates may overlap. Order shared code, feature keys, glue and tests explicitly. Rebase the later change, reconcile both sets of rows, regenerate and inspect the lockfile, and rerun checks on the combined result.

### PX6 Native lines for hosted prompts

Huckleberry’s input queue keeps its frame<sup>G7</sup> type generic. From M9.a, hosted frames, ordinary output, notices and summaries use owned ratatui lines. Convert older senders at one app boundary until the last sender and consumer move in M12. Then delete the ANSI parser. This preserves styles and queued input.

### PX14 Crate boundaries

The design uses one roadmap and seven crate specifications with shared interfaces. Apps move after the capabilities they use, with Rust 1.88. The brain upgrade can start independently. Platform behavior and the editor choice require evidence in the slices that own them.

### PX19 Complete capabilities only

Keep a new crate at `publish = false` and outside the umbrella until its first complete capability passes its checks. Style and read-only documents qualify separately from later extensions. Test features in every crate and package publishable crates with their dependencies. Publication requires separate approval.

### PX20 Verification and integration

Append each send-now batch<sup>G2</sup> atomically with `TakeOnce<Vec<T>>::append`. No caller code runs under the lock. Check whole batches, per-producer order, panic behavior and exactly one take per ID with two producers and a concurrent taker.

### PX24 Approval for planning

The revised roadmap and seven crate specifications are approved for the user as the basis for writing plans. This covers technical design only. Releases, merges, signed-in access, changes to recorded user choices and closeout retain their separate approval requirements.

## 11. Deliberately not handled

- **Child processes and the async forms** come in the next change.
  `TaskError::Cancelled` and `TaskError::NoRuntime` are already declared, and
  nothing here returns them.
- **Publishing** is off: the crate is `publish = false`, is not part of the
  `avandar-tui-kit` umbrella crate<sup> G21</sup> and has no row in the root README.
- **No app calls the crate yet.** Each app adopts it in a later change.
- **Nothing wakes the app's loop** when a result arrives. The app decides how
  long it waits for input.
- **A running job<sup>G8</sup> is never stopped**, and a result nobody collects<sup>G4</sup> at exit is
  dropped<sup>G5</sup>.
- **Some panics are not contained.** A second panic during unwinding aborts the
  process, and so does any panic in a build with `panic = "abort"`. A destructor
  that panics while `LatestValue`, `Watch`, `TakeOnce`, `LastGood`,
  `InputQueue`, `ValueDebouncer` or `PendingChanges` lets a value go on the
  app's thread reaches the app. So can one in the work that a refused
  `Task::start` drops<sup>G5</sup>, or in what the app's job<sup>G8</sup> function captured when the
  lanes<sup>G10</sup> are dropped.

## 12. Open questions

There are no open questions for the reviewer.

<div style="page-break-before: always"></div>

## Appendix A. Manual testing

<small>

The crate has no screen and no binary, so testing it means running its tests and
examples. A Rust toolchain of version 1.88 or newer is the only prerequisite.
Run every command from the repository root.

1. Run everything in the crate, including the examples in its docs. Every test
   binary and the doc tests report `0 failed`.

   ```sh
   cargo test -p avandar-tui-tasks
   ```

2. Run the dead-worker<sup>G24</sup> cases of §7.2 on their own. Three tests pass: a check
   after one death, an error after two, and a refused thread.

   ```sh
   cargo test -p avandar-tui-tasks --lib dead_workers
   ```

3. Run the hand-over slot<sup>G16</sup> of §5.3, including the two-producer test. Every test
   passes.

   ```sh
   cargo test -p avandar-tui-tasks --lib watch::take_once
   ```

4. Check from outside the crate that typed input, failure notes and panic
   messages are not printed.

   ```sh
   cargo test -p avandar-tui-tasks --test private_text
   ```

5. Confirm the crate has no dependency. The output is one line, the crate
   itself.

   ```sh
   cargo tree -p avandar-tui-tasks -e normal --all-features
   ```

6. Look for races: run the threaded tests 100 times. No line is printed.

   ```sh
   for run in $(seq 1 100); do cargo test -q -p avandar-tui-tasks --lib >/dev/null 2>&1 || echo "run $run failed"; done
   ```

</small>

<div style="page-break-before: always"></div>

## Appendix B. Glossary

<small>

| Term | Meaning |
| --- | --- |
| **G1** Adopter | An app that starts using this crate. |
| **G2** Batch | The list of items passed in one `append` call. |
| **G3** Cancel token (token) | A shared flag, `CancelToken`, by which the app asks background work to stop. The work has to look at it; nothing forces it to stop. |
| **G4** Collect | The app asking, without waiting, whether a task or job<sup>G8</sup> has a result, and taking it if so. |
| **G5** Drop (dropped, dropping) | Rust destroying a value when the program is done with it, which runs its cleanup code (destructor). |
| **G6** Drop wait | The longest that destroying a task, watcher<sup>G22</sup> or job<sup>G8</sup> queue waits for its background work to finish. The code calls it `drop_wait`, or `stop_wait` for a watcher. |
| **G7** Frame | The app's record of how a question looks on screen, kept so that it stays visible between questions. |
| **G8** Job | One piece of work placed in a queue, usually one that changes something, such as saving a file. |
| **G9** Join | Waiting until a thread has completely exited. |
| **G10** Lane (job lane) | A named queue of jobs<sup>G8</sup> that run one at a time, in the order they were added. |
| **G11** Marked job (marked one) | A job<sup>G8</sup> the app flagged, with `holding_quit`, as one that should finish before the app exits. |
| **G12** Overlay (laid over) | Applying not-yet-reread changes on top of the data the app last read, so the screen shows them. |
| **G13** Panic hook | A function the program registers that runs whenever any thread panics, before the panic is caught. |
| **G14** Poisoned lock | A lock that Rust has flagged because a thread panicked while holding it. |
| **G15** Settle (settlement) | A job<sup>G8</sup> ending, with its result or an error handed to the app. The handed-over record is the settlement. |
| **G16** Slot | A place, guarded by a lock, that holds at most one value for one thread to leave and another to read or take. |
| **G17** Snapshot | Data the app read after a given job<sup>G8</sup> finished, so it shows whether that job's change was made. |
| **G18** Successful reading (old reading) | The result of the latest check or read that worked, such as a version check, kept on hand while a newer one is pending or failed. |
| **G19** Target | What a job<sup>G8</sup> works on, such as one file. A second job on the same target is refused until the app has collected<sup>G4</sup> the first one's result. |
| **G20** Tick | A call the app makes from its loop, with the current time, so a timer can say whether its wait is over. |
| **G21** Umbrella crate | The one package, `avandar-tui-kit`, that re-exports the toolkit's other packages so an app can depend on it alone. |
| **G22** Watcher | A background thread, owned by a `Watch`, that recomputes one value again and again. |
| **G23** Window | The length of quiet a timer waits for before it acts. |
| **G24** Worker | A background thread the crate starts to run one of the app's functions. A dead worker is one that gave no answer, including one that never started. |

</small>
