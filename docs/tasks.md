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
   wakes the app when background work has news. Leave a `ValueDebouncer`
   whose attempt is running out of the wait: its deadline stays in the past.

## Rules every part follows

- **Nothing waits for a thread** except stopping and dropping, and those
  waits have a bound the app can change. The bound applies to the workers the
  owner started itself. A cancel never joins the task's worker, because it
  happens on a key press.
- **Destructors of values dropped on the calling thread must not block.** That
  includes a result that is ready and not collected: a cancel or a drop runs
  its destructor on the thread that called it, outside every configured wait.
- **A stop is a request.** `WatchStatus::Stopped` includes a stop that was
  asked for, so a run that outlived `stop_wait` can still publish a value or
  panic. `true` from `Watch::stop` means the worker closure finished. Neither
  it nor a task's drop joins the thread: the thread and the destructors of its
  thread-local values may not have finished yet.
- **Only pending work is cancelled.** A task whose result was collected leaves
  that work's token alone, because a clone of it may still be in use. Job work
  gets no token: a lane never stops a running job.
- **Nothing of the app's runs under a lock**: no closure, destructor, clone,
  comparison or `Debug`. Values are moved in and out of `slot.rs`, and what a
  call replaces is dropped after the lock is free. So no lock is poisoned
  halfway through a change, and a poisoned one is used again.
- **A panic is a value.** `worker.rs` is the only place that starts a thread.
  It catches what the app's code does there, including a result whose
  destructor panics when nobody takes it.
- **Private text stays private.** Input in an `InputQueue` appears in `Debug`
  as a count, and failure notes and panic messages appear in `Debug`, `Display`
  and errors as lengths. Values the app hands over print through the app's own
  `Debug`.

## Jobs whose worker died

A worker can die after it changed something and before it said so. Running the
request again could do it twice, so the lane calls the worker once more with
the same request and `JobMode::Reconcile`: find out what happened and report
that. A request whose `Clone` panics when the lane copies it for a worker
counts as a dead worker too. If the second one dies, the job settles with an
error, which means "unknown", not "undone". The app then marks the matching
change uncertain, and it stays on screen until fresh data answers.

## Panic hooks

Rust runs the process's panic hook before a panic becomes a value here, on the
thread that panicked. A hook that gives the terminal back must do so only for
the thread that owns the terminal, or the app goes on drawing into a restored
one.

Some panics run the hook on that very thread while the app goes on. A task's
result that is ready and not collected is dropped by whichever side lets go of
it last, normally the thread that cancels or drops the task. If its destructor
panics there, the panic is swallowed, but the hook has run on that thread. If
the app's hook gives the terminal back, the app must set it up again
afterwards. The same holds for what the lanes do with a job on the app's
thread: copying its request, and dropping its request, target or lane name.

## What is not contained

- A second panic while the first is still unwinding aborts the process.
- The lanes keep the worker function. If what it captured panics when it is
  dropped, and dropping the lanes is what drops it, the panic comes out of that
  drop.
- Other values of the app's are dropped like any value. If a `LatestValue`,
  `Watch`, `TakeOnce`, `LastGood`, `InputQueue`, `ValueDebouncer` or
  `PendingChanges` replaces or lets go of one on the app's thread, and its
  destructor panics, the panic reaches the app. So does one from the destructor
  of work that `Task::start` refused, or from a comparison of job targets or
  lane names when a job is queued.

## Tests

Layers 1 and 2 of [testing.md](testing.md): the crate neither reads nor writes
a terminal. No test sleeps. Threads meet through channels and tokens, and time
is an `Instant` the test makes up. One lane test uses the real clock, to check
that a drop waits at least its limit. The slot's test has two producers and a
taker at full speed, and checks that no request is lost, doubled or split.
