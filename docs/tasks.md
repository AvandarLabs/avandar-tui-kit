# Background work

`avandar-tui-tasks` runs what a terminal app must not wait for: on threads, on
tokio, and in child processes. The app keeps its loop. It starts work, goes on
drawing, and on each pass collects what is there. The crate's types and their
contracts are in its rustdoc. This page says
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
| Run a program and follow it from the loop | `Process` | The command, and what its output means |
| Run a program inside work that has a thread already | `run_process` | The same |
| Do one of these on the runtime it already has | `AsyncTask`, `AsyncWatch`, `AsyncProcess` | The runtime |

`Task` may overlap with itself after a cancel, because a thread cannot be
stopped from outside. Work that must not overlap goes through a lane.

## On each pass of the loop

1. Collect: `Task::collect`, `JobLanes::collect` until it returns `None`,
   `Watch::latest`, `Process::poll`.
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
- **A panic is a value.** `worker.rs` is the only place where the crate starts
  a thread of its own. `AsyncTask` and `AsyncWatch` use the runtime's. A panic
  in the app's code there is caught, including one from a result whose
  destructor panics when nobody takes it.
- **Private text stays private.** Input in an `InputQueue` appears in `Debug`
  as a count. `Debug`, `Display` and errors show at most the lengths of failure
  notes, panic messages and a child's input, output and lines. They omit the
  command, its arguments, directory and environment. Values the app hands
  over print through the app's own `Debug`.

## Jobs whose worker died

A worker can die after it changed something and before it said so. Running the
request again could do it twice, so the lane calls the worker once more with
the same request and `JobMode::Reconcile`: find out what happened and report
that. A request whose `Clone` panics when the lane copies it for a worker
counts as a dead worker too. If the second one dies, the job settles with an
error, which means "unknown", not "undone". The app then marks the matching
change uncertain, and it stays on screen until fresh data answers.

## Child processes

A `Process` owns its child and everything attached to it. Attached means in the
child's process group on Unix and in its job object on Windows. A program can
leave the group on Unix by making its own. It is then neither counted nor
signaled. The crate sets the group, or on Windows the creation flags, and
replaces any the app set on the command. On Windows a descendant inherits the
handles of the child's output streams, also when it was started with null
standard streams, so they stay open until the job ends.

**`kill` on a run with no result yet** makes it come back `Cancelled`, even if
the child had already ended by itself. A run already being ended for another
error keeps that result.

**One thread owns the child**, the keeper. Looking, signaling, asking who is
left and collecting happen there and nowhere else, so none of them overlap and
no signal can follow the collection, after which the id may belong to somebody
else. `poll` and `kill` only leave an order and read what the keeper found.

| The last look says | The run |
| --- | --- |
| The child is alive | Goes on, or signals once it has to end |
| It ended and is still ours | Ends what is attached, then collects the child |
| Nothing clear | Asks again. For a whole cleanup budget, that ends the run |
| Something else collected it | Is lost. Nothing is signaled any more |

**From the child's end to the result:**

1. The child is left uncollected, which keeps its id and its group's id taken.
2. Streams that are still open get the `stream_grace`.
3. Everything attached is ended, after a normal end too.
4. The system is asked who is left. While somebody is, or the answer is not
   conclusive, step 3 is done again every 15 ms.
5. On evidence that nobody is left the child is collected and the result is
   there. An output stream that is open even now is held by something that
   left the group. The run waits for it one more second, and
   `has_stream_left_open` says so. A dropped `AsyncProcess` gets no extra wait.
   After that the stream's thread goes on reading and drops what comes, because
   a closed pipe can end that process at its next write. The thread and the
   handle stay until the stream closes. So do those of input nobody reads, with
   its bytes, and input alone gets no extra wait or flag. Where a stream is not
   needed, discard the output and give no input.

**The evidence is a list, not the answer to a signal.** Linux reports success
for a signal to a group that has only its ended child left, and also when the
one survivor belongs to another user. macOS says "not permitted" in both cases.
So on Unix the system's list of processes is read, with `ps` on macOS and from
`/proc` on Linux, and has to show nobody twice, because a list is not read in
one instant. A job object counts its processes itself, so on Windows one look
is enough. A late list counts like any other. On a busy machine `ps` takes
seconds, but only members of a group start new ones, so a group that was empty
once stays empty.

**A `/proc` that hides other users' processes from the app gives no conclusive
answer**, because a survivor could be one of them. Root is taken to see
everybody. For other users it depends on the mount:

| `hidepid=` of `/proc` | No conclusive answer for |
| --- | --- |
| `ptraceable` | Everybody but root |
| `invisible` | Everybody but root and the members of one group: the one `gid=` names, or else group 0 |
| `noaccess` | The same, for as long as a process of another user is listed, such as root's PID 1 |

Linux before 5.8 writes `1` for `noaccess` and `2` for `invisible`. An entry of
PID 1 that the app can read is proof enough, unless PID 1 belongs to the app's
own user, as it does in many containers. Then the options of the last mount on
`/proc` decide, and what they do not tell counts as hidden. Inside a user
namespace that renumbers groups nobody is known to be in the exempt group,
because the mount names it by its number outside. Such a list can still show a
survivor, and that one is reported as `ProcessesLeft::Descendants`.

**A budget that runs out is an error**, `CleanupIncomplete`, never a finished
run. It says what is left and carries what the run came to. The keeper goes on,
down to once a second, and `kill` starts over with a whole budget.

Where the system never shows its list, every run takes the whole budget and ends
as `CleanupIncomplete`, with its output inside. What is left is
`ProcessesLeft::Unknown`, unless the last look still showed a survivor. That is
so under a `/proc` that hides other users' processes from the app, and on macOS
inside a sandbox that may not start `/bin/ps`.

**Once the app has let go, the keeper goes on as a reaper nobody waits for.** A
drop lets go. So does `run_process` when it returns, and an `AsyncProcess` when
its run has a result, also while the app still holds it. A `Process` that the
app holds is never let go of, however long ago its budget ran out, because
`kill` can ask for another try. A reaper ends when nobody is left or the child
is lost. On Unix it also ends without proof, when all of this holds:

- The cleanup budget is spent.
- The last signal to the group was sent while the child was known to be ours,
  and the system took it. On macOS "not permitted" counts too.
- The child has ended and is still ours. The keeper looks once more right before
  it collects it.
- The only thing missing is a list that the system is known to keep from the
  app. One that was not read this time, as when too many files are open, is no
  such restriction, and nothing that speaks against an empty group either. The
  keeper tries again.

It then collects the child, once, and ends. That proves nothing: the error the
app got stays as it was, and who is left of the group stays `Unknown`. A
descendant that the app cannot see may still run. Nobody asks about the group or
signals it any more, because its id may belong to somebody else.

**A keeper still stays when something spoke against an empty group**: a survivor
seen once, a list that was wrong, or on macOS a signal that reached a living
process. A list that is refused or was not read never takes that back. Only two
lists in a row that show nobody do. Where the system never gives those, such a
run keeps a thread and its ended child until the app exits:

- On Linux, when a list shows a descendant in the child's group that is alive or
  still dying, even once. Also when the system does not tell how `/proc` is
  mounted, or refuses something that the mount does not account for. Either
  makes the list a wrong one. Also when the child itself is hidden from the
  app, as a setuid or setgid program is under `hidepid=2`.
- On macOS, when the group still had a living process as it was signaled. That
  includes every run whose child was still alive when a timeout, a `kill` or a
  drop ended it. So where `/bin/ps` may not start, each of those runs keeps its
  thread and child.

A run whose list fails on every try for a reason that is no known restriction,
such as a `ps` that starts and always exits with an error, keeps its thread and
child too, even when nothing spoke against an empty group.

On Windows a job counts its processes itself, and a keeper never ends without
proof.

A child that should outlive the app is not for this crate. The docs of the
`process` module show how to start one.

## On tokio

The async forms are types of their own. `AsyncTask` and `AsyncWatch` spawn on
the current runtime and are read without waiting, like the thread forms.
Cancelling or dropping a finished `AsyncTask` drops its uncollected result
on the calling thread. As for `Task`, the destructor must not block. If it
panics, the hook runs on that thread before the panic is caught.

`AsyncProcess` is a `Process` driven on a thread of its own, which is started
before the child, so limits, cleanup and errors are the same code. The timeout
runs from `spawn`. Dropping it, or a future that holds it, cancels the run: that
thread starts the cleanup within 25 ms and waits at most the cleanup budget, and
the reaper takes over what is left. None of this needs a free thread of tokio's
blocking pool, and a busy pool alone never refuses a start.

Each run also submits one blocking task to its Tokio runtime, which ties the two
together. That task may queue. Once running, it occupies one thread of the
blocking pool until the run ends. If the runtime discards the task, it cancels
the run. While the task survives, a shutdown alone does not cancel a run that is
owned outside the runtime. Only the wake-up for `next_line` and the result of
`finish` may wait for a free thread of that pool. Do not block its last thread
on them. A reader more than `num_lines_kept` lines behind misses the oldest
lines.

An app drops it before the runtime: a runtime that is dropped waits for its
blocking threads.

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
The same holds for `AsyncProcess::spawn` when the system refuses tokio a
thread: the hook runs on the calling thread, and the app gets
`ProcessError::Start`.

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

Layers 1, 2 and 7 of [testing.md](testing.md): the crate neither reads nor
writes a terminal. No test sleeps. Threads meet through channels and tokens,
and pure tests supply their own `Instant`. One lane test uses the real clock
to check that a drop waits at least its limit. The slot's test has two
producers and a taker at full speed, and checks that no request is lost,
doubled or split.

The child in the tests is `examples/process_fixture.rs` on every platform, so
none needs a shell. The child and the grandchild it starts each hold a
connection to the test, and a process is gone when its connection closes. Cargo
builds examples for `cargo test`, but not when a test's name stands before the
`--`. Put it behind:

```sh
cargo test -p avandar-tui-tasks --all-features -- process::
```

The keeper talks to the system through a private trait. A fake behind it plays
answers and writes down the order of calls, and a gate in front of a real child
makes an incomplete cleanup repeatable. Two tests need a second user, for a
survivor that a signal does not reach. They run in CI on macOS, where the user
can become root. On Linux they run by hand, in a container that allows it:

```sh
docker run --rm --init -v "$PWD":/source:ro -w /source \
  -e CI=1 -e CARGO_HOME=/tmp/cargo -e CARGO_TARGET_DIR=/tmp/target \
  rust:1.88-bookworm sh -c '
    apt-get update -q && apt-get install -qy sudo && useradd tester &&
    echo "tester ALL=(ALL) NOPASSWD: ALL" > /etc/sudoers.d/tester &&
    su tester -c "export PATH=$PATH; sudo -n true &&
      cargo test --locked -p avandar-tui-tasks --all-features -- another_user"'
```
