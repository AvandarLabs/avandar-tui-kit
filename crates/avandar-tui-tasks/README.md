# avandar-tui-tasks

Background work for terminal apps on plain threads, on tokio, and in child
processes. The app owns its event loop. It starts work, goes on drawing, and
collects what is there on each pass without waiting for background work.

Without features it has no dependencies. It draws nothing and is of use to any
program with a loop.

| To | Use |
| --- | --- |
| Run one check or read at a time, and cancel it | `Task` |
| Keep showing the last good reading while a new one is on its way | `LastGood` |
| Keep a value fresh on a thread | `Watch`, read through `LatestValue` |
| Hand a request from one thread to another, once | `TakeOnce` |
| Act after events go quiet, or after a value holds still | `Debouncer`, `ValueDebouncer` |
| Queue changes that outlive their dialog, and show them early | `JobLanes`, `PendingChanges` |
| Keep what was typed before its question is ready | `InputQueue` |
| Run a program, read what it writes, and end it with all it started | `Process`, `run_process` |
| Do the same for a future | `AsyncTask`, `AsyncWatch`, `AsyncProcess` |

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

## Features

None is on by default.

| Feature | Adds | Brings |
| --- | --- | --- |
| `process` | `Process`, `run_process` and their types | `rustix` on Unix, `process-wrap` on Windows |
| `tokio` | `AsyncTask` and `AsyncWatch`, and with `process` also `AsyncProcess` | `tokio`, on the runtime your app already has |

## Child processes

A `Process` owns its child and everything the child starts. It reads both
outputs all the time, whole or line by line, with a limit on what it keeps. A
timeout, a `kill` or a drop ends the child and what it started, and so does the
child's own end. The crate sets the child's process group (Unix) or creation
flags (Windows), replacing any set on the command.

- **Finished means gone.** The result comes only on evidence: the system's list
  of processes on Unix, a job object's count on Windows. When the cleanup
  budget ends without it, the error says what is left and carries the run's
  output, and `kill` tries again.
- **A failing exit status is a result**, not an error.
- **No shell, and no terminal to ask on.** Give a program that may prompt its
  "never prompt" option, or a timeout.
- **On Unix a program can leave**, by making a process group of its own. It is
  then not ended.
- **On Windows a descendant holds the output open**, even one started with null
  standard streams, so a normal end waits for the `stream_grace`.
- **A child that should outlive the app** is started with
  `std::process::Command`. The docs of the `process` module show how.

Your app must not collect children it did not start, and must not ignore
`SIGCHLD`.

## What holds everywhere

- **Reading a result never waits.** Time is an argument, except in the parts
  whose job is a thread.
- **A panic in background work is a value**, and so is a thread that would not
  start. The app gets them from the part it asked.
- **Dropping waits a bounded time** for threads. A task and a watcher ask their
  work to stop. A thread cannot be stopped from outside, so that work looks at
  its `CancelToken` between steps. A job is not asked to stop: one that is
  still running finishes unwatched. A cancel never joins the task's worker,
  and the bound applies to the workers an owner started itself.
- **Destructors must not block** for values dropped on the calling thread,
  including a result that is ready and not collected. A cancel or a drop runs
  them there, outside every configured wait.
- **Private text stays out of print.** `Debug` shows typed input in an
  `InputQueue` as a count. For failure notes, panic messages and a child's
  input, output and lines, `Debug` and errors show at most the lengths.
  They omit the command, its arguments, directory and environment. Values you
  hand over, such as a job's request, a task's result or a debounced value,
  print through their own `Debug`, and a `String` prints in full.

Your panic hook runs before a panic becomes a value, on the thread that
panicked. If it gives the terminal back, let it do so only for the thread that
owns the terminal.

Rust 1.88 or newer. macOS, Linux and Windows are all tested.

## License

MIT.
