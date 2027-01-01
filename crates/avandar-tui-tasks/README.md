# avandar-tui-tasks

Background work for terminal apps, on plain threads. The app owns its event
loop: it starts work, goes on drawing, and collects what is there on each pass.
Nothing it calls on that path waits for background work.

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
- **Private text stays out of print.** This covers input in an `InputQueue`,
  failure notes and panic messages. `Debug` shows typed input as a count, and
  `Debug` and errors show notes and panic messages as lengths. Values you hand
  over, such as a job's request, a task's result or a debounced value, print
  through their own `Debug`, and a `String` prints in full.

Your panic hook runs before a panic becomes a value, on the thread that
panicked. If it gives the terminal back, let it do so only for the thread that
owns the terminal.

Rust 1.88 or newer. macOS, Linux and Windows are all tested.

## License

MIT.
