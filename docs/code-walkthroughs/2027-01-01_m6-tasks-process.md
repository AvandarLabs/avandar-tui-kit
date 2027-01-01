# Child processes and tokio forms for the `avandar-tui-tasks` crate

<small>Prepared January 1, 2027</small>

<small>

> <table border="0">
> <tr><th colspan="2">Files</th><th colspan="2">Lines</th></tr>
> <tr><td>Changed (total)</td><td>50</td><td>Insertions (+)</td><td>7,193</td></tr>
> <tr><td>Added</td><td>34</td><td>Deletions (-)</td><td>69</td></tr>
> <tr><td>Deleted</td><td>0</td><td>Net change</td><td>+7,124</td></tr>
> </table>

</small>

## 1. Purpose

A terminal app often runs another program: a version check, a `git` read, a
helper that does some work. The app has to keep drawing while that program runs,
end it when it takes too long, and not leave behind whatever the program started
in turn. Ending only the program the app started is not enough: a helper that
starts a server and exits leaves the server running after the app has reported
success. The `avandar-tui-tasks` crate could run functions on threads but could
not run programs, and had nothing for an app whose background work is written as
futures on the tokio runtime. No app calls the new parts yet.

This change:

- Lets an app start a program, read what it writes as it comes, limit its time
  and output, and cancel it (§4).
- Reports the program as finished only once the system shows that it, and
  everything still in its process group<sup> G13</sup> (Unix) or job object<sup> G9</sup> (Windows), is gone
  (§5).
- Gives apps built on the tokio async runtime their own forms of the one-off
  background function, the repeated one and the child<sup>G4</sup> process (§6).
- Also ships: the crate, added to the umbrella crate<sup> G18</sup> and marked publishable, a test that
  now reliably fails if dropping a task stops waiting for its cancelled work, and
  a fix to the exit status of the script that runs the repository's tests in the
  Orca app (§7).

## 2. Background technical context

```text
crates/
├── avandar-tui-kit/                 (changed)
└── avandar-tui-tasks/               (changed)
    └── src/
        ├── task.rs                  (changed)
        ├── watch/
        ├── cancel.rs
        ├── worker.rs                (changed)
        ├── process/                 (new)
        └── asynchronous/            (new)
docs/
├── specs/                           (changed)
├── rules/
└── product-manager/                 (changed)
```

<small>

| Unit | What it is |
| --- | --- |
| `avandar-tui-kit` | The umbrella crate<sup> G18</sup> of this workspace of terminal-app libraries. An app depends on it and turns on the parts it wants as cargo features. |
| `avandar-tui-tasks` | The crate for background work: the app starts something, keeps drawing, and collects the result from its own loop. |
| `task.rs` | `Task`, which runs a function on a thread of its own, such as a check or a read, and refuses a second one until the app has cancelled the first or taken its result with `Task::collect`. |
| `watch` | `Watch`, which runs a function again and again on a thread. The app reads the latest value, and `WatchSettings` sets the timing. |
| `cancel.rs` | `CancelToken`, the request to stop that running work can look at or wait on. |
| `worker.rs` | The crate's internal handle on a named thread, with its cancel token and a record that it ended. `Task` and `Watch` run their functions through it. |
| `process` | Runs other programs as child<sup>G4</sup> processes of the app, behind the `process` feature. |
| `asynchronous` | The forms for apps that run on the tokio async runtime, behind the `tokio` feature. |
| `docs/specs` | What each crate is to do, and in `roadmap.md` the plan and its recorded decisions. |
| `docs/rules` | How code in this repository is written, including the Rust rules. |
| `docs/product-manager` | The repository's own task tracker, whose tasks have ids such as `ATK-29`. |

</small>

## 3. Shape of the solution

The new code is two additions to one crate, each behind a cargo feature that is
off by default. The `process` feature adds `Process`, which the app starts and
then polls from its own loop. The `tokio` feature adds `AsyncTask` and
`AsyncWatch`, and with `process` also `AsyncProcess`, which is a `Process`
polled by a thread of its own. The two async forms for functions do not use
the child<sup>G4</sup> process code.

Three kinds of thread serve one `Process`. One thread, called the **keeper<sup>G10</sup>**,
owns the child<sup>G4</sup>: nothing else looks at it, ends it or collects it<sup> G19</sup>. To *collect* a
child here means to take its exit status from the operating system, which frees
its process id. It is unrelated to `Task::collect`, where the app takes a
result. One **reader** thread per connected output stream reads what the child
writes. A **writer** thread feeds its input when there is any, and reports nothing. The
keeper, the readers and the app meet at the **board<sup>G3</sup>**, a struct behind one lock,
so `poll` and `kill` only move values in and out and never wait for the operating
system.

```mermaid
%%{init: {'flowchart': {'wrappingWidth': 320}}}%%
flowchart TD
    app["App thread: its loop calls<br/>spawn, poll and kill"]
    decide["Process and its rules (decision.rs):<br/>say when the run is over"]
    board["Board: one lock over what is known<br/>about the run, and the keeper's order"]
    keeper["Keeper thread: the only one that<br/>looks at, ends and collects the child"]
    readers["Stream threads: one reader per connected<br/>output, one writer for any input"]
    system["Operating system: process group and<br/>process list (Unix), job object (Windows)"]
    child["Child process and<br/>everything it starts"]
    app -- "poll, kill" --> decide
    decide <-- "order down,<br/>state and lines up" --> board
    board <-- "order read,<br/>findings written" --> keeper
    board --- |"readers write bytes<br/>and lines here"| readers
    keeper -- "look, end, ask who is left, collect" --> system
    system -- "signals or ends" --> child
    readers <-- "output in,<br/>input out" --> child
```

> *Once the child<sup>G4</sup> has started, the app's thread does not ask the system about
> it: the app leaves an order on the board<sup>G3</sup>, and the keeper<sup>G10</sup> carries it out.*

## 4. An app starts a program, follows it from its own loop and gets one result

This section covers what an app sees of a child<sup>G4</sup> process: starting it, reading
it, and ending it. How the crate knows that a run is really over is §5.

### 4.1 `Process::spawn` starts every thread before the child, so a failed start leaves no child running

The app passes a `std::process::Command`, which names the program, its arguments,
directory and environment. No shell is involved. The crate sets the child's<sup>G4</sup>
three standard streams itself, and its process group<sup> G13</sup> on Unix or creation flags
on Windows, replacing any the app set.

**File: `crates/avandar-tui-tasks/src/process/mod.rs`**

```rust {8-10,12}
impl Process {
    ...
    fn start(
        settings: ProcessSettings,
        now: Instant,
        start_child: impl FnOnce() -> io::Result<Started>,
    ) -> io::Result<Self> {
        let keeper = IdleThread::start("tasks-keeper")?;
        let stdout = Reader::start(ProcessStream::Stdout, &settings)?;
        let stderr = Reader::start(ProcessStream::Stderr, &settings)?;
        ...
        let child = start_child()?;
        ...
    }
    ...
}
```

The keeper<sup>G10</sup> thread and a reader thread<sup> G14</sup> for each connected output stream (the
first three highlighted lines), and the writer thread when there is input, are
started first and wait to be given their work. The last highlighted line then
starts the child<sup>G4</sup>. If the system refuses one of
those threads, the threads already started get no work and end, and no child was
ever running. Starting the child first would leave a child
that no thread owns when a later thread fails to start. The failure reaches the
app as `ProcessError::Start`.

The app tunes a run through `ProcessSettings`:

| Setting | Default | What it limits |
| --- | --- | --- |
| `timeout` | none | The whole run, output streams included |
| `stream_grace` | 2 s | How long the run waits, after the child<sup>G4</sup> ended, for an output stream that a process the child started still holds open |
| `cleanup_budget` | 1 s | How long ending the run may take, and the longest a drop waits |
| `output_limit` | 65,536 bytes | What is kept of each captured stream |
| `overflow` | truncate | Whether output past the limit is dropped or fails the run |
| `line_limit` | 8,192 bytes | What is kept of one line |
| `num_lines_kept` | 1,000 | How many lines can wait for the app to take them |

### 4.2 Output is read all the time and kept within limits, so the child never waits for the app

Each output stream is captured whole (the default), handed over line by line, or
discarded. A reader thread<sup> G14</sup> reads a connected stream to its end whatever is kept,
because a child<sup>G4</sup> that fills a pipe nobody reads stops until somebody does. Past
`output_limit` the bytes are read and dropped and the result marks the stream
truncated. Under `OutputOverflow::Fail` the run is ended instead. That setting
applies to captured streams only: a stream read as lines is bounded by
`line_limit` and `num_lines_kept`.

Lines that the app has not taken are bounded by count, and the oldest go first:

**File: `crates/avandar-tui-tasks/src/process/board.rs`**

```rust {9-11}
impl Board {
    ...
    pub fn keep_lines(&self, stream: ProcessStream, lines: Vec<String>) {
        self.change(|state| {
            if state.is_closed {
                return;
            }
            ...
            let num_too_many = state.lines.len().saturating_sub(self.num_lines_kept);
            state.lines.drain(..num_too_many);
            state.num_dropped_lines += num_too_many;
        });
    }
    ...
}
```

The app's next `poll` carries the number of dropped lines, so an app can say
that lines are missing. `is_closed` is set by the `poll` that returns the run's
last report, just before it takes the lines, or when the app drops the `Process`.
`run_process` sets it right after the start (§4.4). From then on nothing is
queued. Input given as bytes is written on the writer thread, so a child<sup>G4</sup>
that does not read it cannot block the app.

Lines are the child's<sup>G4</sup> own text, escape codes included. An app cleans them before
it draws them.

### 4.3 The app learns how the run stands from `poll`, which is also what acts on the time limits

`poll` takes the current time as an argument, never waits, and returns a
`ProcessReport`: the new lines, how many were dropped, and a status. It reads
the status before it takes the lines: when the status says every stream has
ended, their last lines are then in this report or an earlier one.

| Status | What it tells the app |
| --- | --- |
| `Running` | The child<sup>G4</sup> runs, or what is left of the run is being read and ended |
| `Unknown` | The system gave no clear answer about the child<sup>G4</sup>, which is still owned |
| `Finished(output)` | The child<sup>G4</sup> ended and nothing attached<sup>G1</sup> to it is left. `output` is a `ProcessOutput`. Returned once. |
| `Failed(error)` | The run failed: timed out, cancelled, over its output limit, a read failed, the system gave no clear answer for a whole cleanup budget<sup> G6</sup>, the child was lost<sup> G11</sup>, or the cleanup<sup>G5</sup> was incomplete |
| `CleanupPending` | After an incomplete cleanup<sup>G5</sup>, there is still no proof that everything is gone |
| `Settled` | There is nothing more to report |

The timeout, the stream grace<sup> G8</sup> and the cleanup budget<sup> G6</sup> are applied inside `poll`.
An app that stops polling has none of them: its child<sup>G4</sup> can run past its timeout
until the app polls, kills or drops the `Process`. `next_deadline` says when one
of those limits next falls, so the app's loop can wait for input no longer than
that.

A child<sup>G4</sup> that ends with a failing exit status is a `Finished` run, not a failed
one: the status is in the output for the app to judge.

A program that may ask a question needs its "never prompt" option or a timeout,
because the child<sup>G4</sup> has no terminal to ask on.

### 4.4 A kill, a cancelled token or a drop ends the run, and the first cause of failure is the one reported

`Process::kill` asks for the end of the child<sup>G4</sup> and everything attached<sup>G1</sup> to it. A
run with no result yet then comes back as `Cancelled`, even when the child had
already ended by itself. A run that is already being ended for a timeout, an
output limit or a failed read keeps that error:

**File: `crates/avandar-tui-tasks/src/process/decision.rs`**

```rust {2}
const fn replace_a_normal_end(outcome: &mut Outcome, replacement: Outcome) {
    if matches!(outcome, Outcome::Ended(_)) {
        *outcome = replacement;
    }
}
```

So a `poll` that has ended the run for its timeout, followed by a kill, gives
`TimedOut`. The two calls in the other order give `Cancelled`.

Dropping a `Process` asks for the same end and waits at most `cleanup_budget`.
It returns nothing and claims nothing: whatever is not proved gone by then stays
with the keeper<sup>G10</sup> (§5.5).

`run_process` is the form for code that already has a thread, such as the
function inside a `Task`, or the worker function of a `JobLanes` job (the
crate's job queues). It blocks until the result is there, reads
the clock itself, and looks at a `CancelToken` at least every 25 ms. It keeps no
lines, so a stream set to `StreamMode::Lines` is read and its content dropped.

## 5. A run is reported `Finished` only once the system shows that the child and everything still in its group or job are gone

This section is about the rule behind `Finished`. **Attached<sup>G1</sup>** means in the
child's<sup>G4</sup> process group<sup> G13</sup> on Unix, and in its job object<sup> G9</sup> on Windows: both are how
the operating system names "this process and what it starts". A process can
leave its group on Unix by making a group or session of its own, and is then
neither counted nor ended. On Windows nothing leaves the job.

### 5.1 Only one thread, the keeper, signals the child and frees its process id, so the crate never signals an id it has freed

On Unix an ended child<sup>G4</sup> keeps its process id, and its group's id, until its
parent collects it<sup> G19</sup>. After that the system may give the same number to an
unrelated process, and a signal sent to the old number would hit a stranger.
The crate therefore leaves an ended child uncollected until nothing is left, and
gives looking, signaling and collecting to one thread:

**File: `crates/avandar-tui-tasks/src/process/keeper.rs`**

```rust {4,6-8,11,16}
pub fn keep(mut group: Box<dyn Group>, board: &Board) {
    ...
    loop {
        let child = board.record_look(group.look());
        let order = board.order();
        if child == ChildState::Lost {
            return;
        }
        ...
        if num_clean_looks == 0 {
            group.end();
        }
        ...
        num_clean_looks += 1;
        if num_clean_looks >= group.num_looks_needed() {
            return collect(&mut *group, board);
        }
        ...
    }
}
```

`poll` and `kill` only leave an order on the board<sup>G3</sup>: watch, end, or end slowly.
Every signal comes right after a look, and a look that finds the child<sup>G4</sup> **lost**,
meaning something else in the app already collected it, returns before any
signal. On Unix the look is `waitid` with `WNOWAIT`, which reports an exit without
collecting the child [1]. A run whose child is lost<sup> G11</sup> fails with `ProcessError::Lost`: its exit
status is unknown and what it started may still run. An app causes this when
its own code collects children it did not start itself, which takes this crate's
children with them, or when it ignores `SIGCHLD`. The crate's docs forbid both,
because one thread can order only the crate's own signals and collections.

The keeper<sup>G10</sup> looks every 25 ms while it only watches and every 15 ms while it ends
a run somebody waits for. Once nobody waits, the pause doubles up to one second.

The last look decides what may be done:

| The last look says | The run |
| --- | --- |
| The child<sup>G4</sup> is alive | Goes on, or is signaled once it has to end |
| It ended and is still uncollected<sup>G19</sup> | Ends what is attached<sup>G1</sup>, then collects the child<sup> G19</sup> |
| Nothing clear | The keeper<sup>G10</sup> looks again. If this lasts a whole cleanup budget<sup> G6</sup>, the run is ended with `ProcessError::Wait` |
| Something else collected it | Is lost. Nothing is signaled any more |

### 5.2 `decision.rs` decides from the keeper's findings and the current time when a run is over

The keeper<sup>G10</sup> reports facts and carries out orders. Whether the run is over, and
what it came to, is decided in one file that touches no process, thread or
clock, so its tests make up both the facts and the time.

```mermaid
%%{init: {'themeVariables': {'fontSize': '14px'}}}%%
stateDiagram-v2
    [*] --> Watching : spawn
    Watching --> Ending : the run is over<br/>or has to end
    Ending --> Draining : nothing attached is left
    Draining --> Settled : the result is returned
    Ending --> Incomplete : cleanup budget spent,<br/>error returned
    Incomplete --> Settled : nothing attached is left
    Watching --> Settled : child lost
    Ending --> Settled : child lost
    Incomplete --> Settled : child lost
```

> *`poll` returns what the run came to from two places in this state machine:
> `Draining`, after proof, or the edge to `Incomplete`, inside an error without
> proof. On a "child<sup>G4</sup> lost" edge it returns `Failed(Lost)` instead.*
>
> **Diagram key**
>
> | | |
> | --- | --- |
> | **Watching** | The child<sup>G4</sup> runs, or a stream is still open after its end. The keeper<sup>G10</sup> only looks. |
> | **Ending** | The keeper<sup>G10</sup> ends everything attached<sup>G1</sup> and asks who is left. |
> | **Draining** | Nothing attached<sup>G1</sup> is left. A stream that is still open gets one more second. |
> | **Incomplete** | The budget ran out without proof. The keeper<sup>G10</sup> goes on. |
> | **Settled<sup>G16</sup>** | Nothing more is reported. |

Unless its child is lost<sup> G11</sup>, a run leaves `Watching` on a kill, a stream that failed
or, under `OutputOverflow::Fail`, passed its limit, the child's<sup>G4</sup> end, the timeout,
or a whole budget without a clear answer. When two of
these are true at one `poll`, they count in this order: stream trouble, then the
child's end, then the timeout, then no answer.

The child's<sup>G4</sup> exit ends the run once its output streams are closed, or once they
have stayed open for `stream_grace` after it. If the timeout passes
before that grace<sup>G8</sup> is over and a stream is still open at the next `poll`, the run
is `TimedOut`, however late that `poll` comes. If the streams have closed by then,
it is a normal end:

**File: `crates/avandar-tui-tasks/src/process/decision.rs`**

```rust {9-12}
impl Decision {
    ...
    fn watch(&mut self, known: Known, now: Instant) {
        ...
        let ended = match known.child {
            ChildState::Ended(status) => {
                let grace = grace.get_or_insert_with(|| Deadline::after(now, self.stream_grace));
                ...
                let is_in_time = self
                    .timeout
                    .is_none_or(|(_, limit)| !limit.has_passed(now) || grace.0 < limit.0);
                let is_over = !known.are_streams_open || (grace.has_passed(now) && is_in_time);
                is_over.then_some(Outcome::Ended(status))
            }
            _ => None,
        };
        ...
    }
    ...
}
```

The grace<sup>G8</sup> is counted from the first `poll` that sees the child's<sup>G4</sup> end. Take a
grace of 2 s and a process the child started that still holds its output. A
`poll` at second 5 sees the end, and the app's next one comes late, at second 9:

| Timeout | Grace ends | At second 9 | Run comes to |
| --- | --- | --- | --- |
| 8 s | second 7 | The grace<sup>G8</sup> ran out before the timeout | A normal end, with the output |
| 6 s | second 7 | The stream was still open when the timeout ran out | `TimedOut` |

Without the highlighted comparison, the answer would depend on when the app
happened to poll.

### 5.3 Which processes are left is read from the system's process list on Unix and from the job object's count on Windows

The obvious test, sending a signal and reading the answer, proves nothing on
either Unix. Linux reports success for a group whose only member is the ended,
uncollected<sup>G19</sup> child<sup>G4</sup>, and also when the one survivor belongs to another user, whom
the signal did not reach. macOS answers "not permitted" in both cases. So the
keeper<sup>G10</sup> asks for the list instead:

| | macOS | Linux | Windows |
| --- | --- | --- | --- |
| Who is asked | `/bin/ps -A` | `/proc/<id>/stat` of every process | The job object<sup> G9</sup> [2] |
| Nobody is left | The list shows the ended child<sup>G4</sup> and no living member of its group, twice in a row | The same | The child's<sup>G4</sup> end was seen and the job is empty |
| No clear answer | `ps` did not run or failed, the list lacks the child<sup>G4</sup>, or the last kill signal still found a living process although the list shows none | `/proc` is missing, hides other users, or has an entry that cannot be read | The query failed |

**File: `crates/avandar-tui-tasks/src/process/group/table.rs`**

```rust {3,4}
pub fn who_is_left(entries: &[Entry], child: i32) -> Left {
    let mut members = entries.iter().filter(|entry| entry.group == child);
    if !members.clone().any(|entry| entry.id == child) {
        Left::Unclear
    } else if members.any(|entry| !entry.has_ended) {
        Left::Somebody
    } else {
        Left::Nobody
    }
}
```

The ended child<sup>G4</sup> is uncollected<sup>G19</sup>, so a complete list has to show it. A list without
it hides something, and counts as no answer. With child 4242, the columns being
process id, group id and state, this list means somebody is left:

```text
 4242  4242 Z
 4243  4242 S
```

The keeper<sup>G10</sup> signals the group again, 15 ms apart, until the list shows no living
member, for example only `4242 4242 Z`. It needs that answer twice in a row, because a list is not read in
one instant: while the list is being read, a process can start another that the
list misses, and then exit.
`Z` means ended and waiting to be collected, which counts as gone. A Linux
process whose first thread ended also reads `Z` while its other threads run, so
the thread count is checked too.

The Windows child<sup>G4</sup> starts suspended, is put into a new job, and only then runs,
so nothing it starts can miss the job. Descendants there inherit the handles of
the child's output streams, even ones started with null streams, so a run whose
child left a descendant behind waits out `stream_grace` before it ends the job.

A separate macOS hazard could keep a child's<sup>G4</sup> output stream open. A new pipe
exists there for a moment before it is marked as not inherited, so on Unix the
crate starts one child at a time. Without that, a second child started in
that moment would hold the first child's stream open for its whole life. The
lock covers this crate's own starts, not those the app makes itself.

### 5.4 A Linux `/proc` that hides other users' processes gives no clear answer

Linux can mount `/proc` so that a user sees only their own processes [3]. A
survivor could be one of the hidden ones, for example a helper started through
`sudo`, so such a list proves nothing. Root is taken to see everybody. For
others it depends on the mount:

| `hidepid=` of `/proc` | No clear answer for |
| --- | --- |
| `ptraceable` | Everybody but root |
| `invisible` | Everybody but root and the members of one user group: the one `gid=` names, or else group 0 |
| `noaccess` | Everybody but root and that user group, while a process of another user is listed |

Reading PID 1's entry settles most systems: when it can be read and belongs to
another user, nothing is hidden, and when it cannot be read there is no answer.
In many containers PID 1 belongs to the app's
own user, and then the options of the last mount on `/proc` decide. A `hidepid`
value the code does not know counts as hiding, and so does a group number seen inside
a user namespace that renumbers groups.

### 5.5 If cleanup outlasts `cleanup_budget`, the app gets a `CleanupIncomplete` error that carries the run's own result

When the budget ends and something is left, or the system will not say, `poll`
returns `Failed(CleanupIncomplete { left, run })`. `left` says what is left: the
child<sup>G4</sup>, something it started, or unknown. `run` holds what the run itself came
to: after a normal end its captured output, otherwise the error that ended it. So
an unproved cleanup<sup>G5</sup> does not cost the app that result, and the app decides what it
is worth. If the app calls `kill` to try again and that budget also runs
out, the second error has no `run`, because the first one carried it.

An answer that comes late uses up the budget just as no answer does. On macOS
the process list comes from running `ps`, which can be slow on a busy machine,
and the keeper<sup>G10</sup> needs two lists in a row that show nobody left. With the default
budget of 1 s, a run that ended normally and left nothing behind can then come
back as `CleanupIncomplete` with its output inside, and reach `Settled` later.

The keeper<sup>G10</sup> goes on, less and less often, down to once a second. `poll` returns
`CleanupPending` until there is proof and `Settled` once there is. That first
`Settled` report can still carry lines that were queued, and no line comes after
it. `kill` starts again with a whole budget. After a drop the same keeper
carries on as a **reaper<sup>G15</sup>**, a thread that finishes the cleanup<sup>G5</sup> while nobody
waits for it.

### 5.6 An output stream held open by a process that left the group is waited on for one more second, then read and discarded

Once nothing attached<sup>G1</sup> is left, an output stream that is still open belongs to a
process that left the group. The run waits at most one more second for it. If
it is still open then, the output of a run that ended normally has
`has_stream_left_open` and that stream's truncated flag set. A dropped
`AsyncProcess` gets no extra second, because nobody will take the result.

The reader thread<sup> G14</sup> then goes on reading and dropping what comes. Closing the pipe
could end that outside process at its next write. The price is that the thread
and the handle stay until the stream closes. Input that nobody reads keeps its
thread, handle and bytes the same way. An app that does not need a stream uses
`StreamMode::Discard` for output and `ProcessInput::Empty` for input.

## 6. The tokio forms give an async app the same parts without making it wait, unless its runtime has already shut down

This section is for apps whose background work is futures. `AsyncTask` and
`AsyncWatch` mirror `Task` and `Watch`. `AsyncProcess` mirrors `Process`. All are
separate types, so the thread forms know nothing of a runtime. The async forms
for functions report through the same `TaskStart`, `TaskStatus`, `LatestValue`
and `WatchStatus` as `Task` and `Watch`, and `AsyncTask` keeps its answer in the
same internal holder as `Task`, in `slot.rs`.

### 6.1 `AsyncTask` and `AsyncWatch` spawn on the app's runtime and are read from its loop

`AsyncTask::start` spawns a future, and `collect`, which is not `async`, returns
the result if there is one. A panic in the future becomes
`TaskError::Panicked`, no runtime becomes `TaskError::NoRuntime`, and a future
that ended without an answer, as when its runtime is gone, becomes
`TaskError::Cancelled`. Cancelling aborts the future, which happens at its next
pause: a future that never pauses cannot be aborted. As with `Task`, a result
that is ready and not taken is destroyed on the thread that cancels, so its
destructor must not block.

`AsyncWatch` runs an async computation again and again, an interval after the
last run ended, and readers take the latest value. It needs the runtime's timer.
`stop` aborts it and ignores `WatchSettings::stop_wait`.

### 6.2 `AsyncProcess` polls its `Process` from its own thread, so the timeout and cleanup still happen when every tokio blocking thread is busy

The usual way to run waiting code from tokio is `spawn_blocking`, which runs it
on a limited pool of threads. When every thread of that pool is taken, the
closure queues while the child<sup>G4</sup>, already started, runs on with nobody applying
its timeout. The crate instead starts one **driver<sup>G7</sup>** thread per run, before the
child:

**File: `crates/avandar-tui-tasks/src/asynchronous/process.rs`**

```rust {3,4}
impl Driver {
    fn run(mut self) {
        let result = drive(&mut self.process, &self.cancel, true, || {
            self.has_news.0.notify_one();
        });
        drop(self.sender.send(result));
    }
}
```

`drive` is the loop `run_process` uses, so limits, cleanup<sup>G5</sup> and errors are the
same code. The highlighted call advances the run until it has a result, leaves its
lines queued for `next_line`, and wakes a waiting `next_line` after each look. The third argument says that a
cancel here is a drop, so an open stream is not waited for.

The app reads with `next_line`, which can be dropped mid-wait without losing a
line, and `finish`, which waits for the result. Dropping the `AsyncProcess`, or
a future that holds it, cancels the run and returns at once. The driver<sup>G7</sup> starts
the cleanup<sup>G5</sup> within 25 ms.

### 6.3 One tokio blocking task per run cancels the run if the runtime discards that task

A thread of the crate's own does not notice when the app's runtime goes away.
Each run therefore also submits one blocking task that holds a **tie<sup>G17</sup>**: dropping
the tie cancels the run and waits for the driver<sup>G7</sup> to end. The task just waits for
the run to end. When the runtime discards the task instead, the run is cancelled.

**File: `crates/avandar-tui-tasks/src/asynchronous/process.rs`**

```rust {3-6,8}
fn release_tied(hand_over: &mpsc::Sender<RuntimeTie>, tie: RuntimeTie, release: impl FnOnce()) {
    ...
    let sent = hand_over
        .send(tie)
        .inspect_err(|error| error.0.cancel.cancel());
    release();
    // Dropped last, because dropping a tie waits for the end of the run.
    drop(sent);
}
```

A runtime that has already shut down discards the task at once, so handing over
the tie<sup>G17</sup> fails. The highlighted order matters: the cancel is set before the
driver<sup>G7</sup> is released, so no other outcome, such as a timeout that has passed, can
come before `Cancelled`, and the failed tie is dropped after the release, because
dropping it waits for a driver that has to be running. In that one case `spawn`
itself waits on the calling thread until the cleanup<sup>G5</sup> is over or its budget is
spent.

What follows for an app:

- Dropping a runtime waits for its blocking threads, so drop the `AsyncProcess`
  first, and the runtime then waits only for the cleanup<sup>G5</sup>. If the app still holds
  a run's `AsyncProcess` outside the runtime's tasks, a dropped runtime waits until
  that run ends, or cancels it if its blocking task had not started yet.
- `shutdown_background` does not wait. A run whose `AsyncProcess` is held
  outside the runtime's tasks goes on if its blocking task had already started.
- Once running, the task occupies one thread of the blocking pool<sup> G2</sup> for the length
  of the run.
- The crate's docs do not promise that the wake-up for `next_line` or the result
  of `finish` arrives while the pool is full, although the code sends both from
  the driver thread<sup> G7</sup>, through a `Notify` and a `oneshot` channel.

## 7. The crate joins the umbrella, and the test for dropping a `Task` now catches a missing wait every time

These three are separate from each other and from the process rules above.

### 7.1 What an app turns on

| Feature of `avandar-tui-kit` | What it adds under `avandar_tui_kit::tasks` | What it compiles |
| --- | --- | --- |
| `tasks` | The thread forms | The crate, standard library only |
| `process` (turns on `tasks`) | `Process`, `run_process` and their types | `rustix` on Unix, `process-wrap` on Windows |
| `tokio` (turns on `tasks`) | `AsyncTask`, `AsyncWatch`, and with `process` also `AsyncProcess` | `tokio`, with `rt`, `sync` and `time` |

`docs/specs/roadmap.md` names this change as the one that completes the crate,
and a crate stays at `publish = false` until it has a complete capability that
passes its checks (PX19 in §9). The manifest therefore no longer says
`publish = false`. Nothing is published by this change. The README, the
crate docs, `docs/tasks.md` and `docs/architecture.md` describe the new parts,
and the spec records the dedicated driver thread<sup> G7</sup> of §6.2.

### 7.2 The test that dropping a `Task` waits for its cancelled work no longer depends on thread timing

A `Task` can have an earlier run that was cancelled and is still winding down,
and a later one. A drop has to wait for both. The old test counted runs that had
ended after the drop, and an earlier run that the drop forgot usually finished
in time anyway: with that fault planted it failed in 14 of 300 runs, as the
tracker task `ATK-29` records. In the new test, each cancelled run reports
success only if the drop has started waiting for that run's own thread:

**File: `crates/avandar-tui-tasks/src/task/drop_tests.rs`**

```rust {6}
fn end_once_waited_for(
    waiting: Receiver<()>,
    say_result: Sender<bool>,
) -> impl FnOnce(&CancelToken) {
    move |token| {
        let finished = token.wait_timeout(LONG) && waiting.recv_timeout(LONG).is_ok();
        let _ = say_result.send(finished);
    }
}
```

The signal comes from a field of the thread handle that exists only in test
builds. A run that is never waited for sees that channel close and reports
failure, whatever the timing. With `task.earlier.clear()` added before the drop,
300 of 300 runs on macOS failed, and 300 of 300 passed without it. The
production build is unchanged.

### 7.3 The script that runs the Orca tests no longer exits with status 1 in place of its own on macOS

`rig/orca/run.sh` runs one of the repository's test programs in a live terminal of
the Orca app. It could exit with status 1 where it meant another, such as 2 for a
command line it rejects. The bash that macOS ships, 3.2, does not restart a write
that `SIGCHLD` interrupts, the signal a shell gets when a process it started
ends, and `set -e` turned the failed write into status 1. The signal came from
three process substitutions (`<(...)`) that the script read program names and
build arguments from. All three are gone: the script now reads the names in its
own shell, and gets the build arguments from a command that has ended before the
script writes again. This is tracked as `ATK-38`.

A test that reads the usage text one byte at a time, so that the script waits in
its writes, covers the fault on macOS. Linux bash restarts the write, so the only
guard there is a text check that the script holds no process substitution. A real
run inside Orca was not verified.

## 8. Decisions

- **Only the process list or the Windows job object's<sup> G9</sup> count says that a process is gone.** The
  alternative was to trust the answer to a signal, which both Unixes make
  ambiguous (§5.3). A system call that reliably reports an empty group would
  reverse this.
- **One thread owns the child<sup>G4</sup>, and the app leaves it orders.** The alternative
  was a lock shared by `poll`, `kill` and drop. With one owner `poll` and
  `kill` never wait for the system, and no signal of the crate can follow its
  collection<sup>G19</sup>. A caller
  that needed a signal's result synchronously would reopen it.
- **The rules for when a run is over are a pure state machine.** The alternative
  was to decide inside the keeper<sup>G10</sup>. A pure function takes made-up facts and
  times, which `docs/rules/rust.md` asks for, so grace<sup>G8</sup> against timeout is tested
  without a child<sup>G4</sup>. No condition for reversing this is recorded.
- **When cleanup<sup>G5</sup> takes longer than its budget, the app gets an error that carries the run's own result.** The
  alternatives were a finished run with a flag nobody may read, or an error that
  loses the output. Evidence that apps always ignore the difference would argue
  for the flag.
- **Output past the limit is read and dropped by default.** The alternatives
  were to stop reading, which blocks the child<sup>G4</sup> or kills it on a closed pipe, or
  to fail the run by default. Apps that mostly set `OutputOverflow::Fail` would
  argue for changing the default.
- **An output stream held open by a process outside the child's<sup>G4</sup> group is read and thrown away, never closed.** Closing it
  would free a thread but can end a process the app did not ask to end. Threads
  piling up in a real app would reopen this.
- **Unix calls go through `rustix`, and `process-wrap` is used on Windows only.**
  The alternative, `process-wrap` on both, collects the child<sup> G19</sup> as it looks at it,
  which §5.1 rules out. No condition for reversing this is recorded.
- **A child<sup>G4</sup> meant to outlive the app is started with the standard library.** The
  alternative was a `detach` method or a second kind of `Process`, either of
  which would let an owned child slip out by mistake. An app that must let go of
  a child it already owns would reopen this.
- **Each `AsyncProcess` is polled by a thread of its own.** The alternatives were to
  drive it on the blocking pool<sup> G2</sup>, which leaves a started child<sup>G4</sup> without its
  timeout while the pool is busy; to refuse a start when no pool thread appears
  free, which a call that does not wait cannot tell; or to use `process-wrap`'s
  tokio side, whose drop ends only the child on Unix. The price is one more
  thread per run. A tokio call that reserves a blocking thread or fails at once
  would reverse it.
- **A value of the `/proc` mount option `hidepid` that the code does not know counts as hiding processes.**
  The alternative, assuming a full view, could report success with a survivor. A
  documented new value that hides nothing would be added to the accepted ones.
- **The crate starts one child<sup>G4</sup> at a time on Unix.** The alternative, starting
  them at once, lets one child inherit another's new pipe on macOS (§5.3). A
  system that creates pipes already marked as not inherited would make the lock
  unnecessary.
- **The test that dropping a `Task` waits for its cancelled work orders its threads with a signal that exists only in test builds.** The alternative, a
  sleep or a deadline as proof, depends on scheduling. The signal would go if the
  fault could be observed through the public API.

## 9. Decisions made for you

The entries numbered up to PX24 record choices made for the whole roadmap, so
some bear only on other changes and are listed for completeness. In the entries
below, the root is the child<sup>G4</sup> process and the supervisor<sup>G7</sup>
is the driver thread of §6.2. The entries numbered up to PX24, and PX72, are in
the decision tables of `docs/specs/roadmap.md`. PX63 to PX68 and PX72 were made
while this change was built. PX63 to PX68 are not in those tables: the behavior
they chose is described in `docs/specs/avandar-tui-tasks.md`. The row for PX72
assigns the fix of the spec's comment to `m6-tasks-reaping`. Two entries differ from the code as it
stands. PX15 says `rustix` tests the group, while the code reads the process
list instead (§5.3). The sentence PX72 gives is in the code's documentation but
not yet in the spec's code block (§10).

### PX1 Size of a change

Keep each change independently testable. Split large crates by module family and move real callers early so interface gaps surface in time. Each app’s changes run in order because they share files.

### PX2 Shared edits

Only disjoint registration rows and derived lockfile updates may overlap. Order shared code, feature keys, glue and tests explicitly. Rebase the later change, reconcile both sets of rows, regenerate and inspect the lockfile, and rerun checks on the combined result.

### PX6 Native lines for hosted prompts

Huckleberry’s input queue keeps its frame type generic. From M9.a<sup>G12</sup>, hosted frames, ordinary output, notices and summaries use owned ratatui lines. Convert older senders at one app boundary until the last sender and consumer move in M12. Then delete the ANSI parser. This preserves styles and queued input.

### PX10 Dependency choices as amended by PX15 and PX23

Use `vt100` 0.16 with the existing mouse screen exception and `walkdir` 2 for the tree walker. Keep process dependencies private. `process-wrap` 11.1 is for Windows tasks only, and the toolkit has no direct `nix` dependency. Check Rust 1.88 with all features.

### PX14 Crate boundaries

The design uses one roadmap and seven crate specifications with shared interfaces. Apps move after the capabilities they use, with Rust 1.88. The brain upgrade can start independently. Platform behavior and the editor choice require evidence in the slices that own them.

### PX15 Unix process calls

Use `rustix` 1 with its `process` feature to observe an exit without collecting the child<sup>G4</sup>, test the group and send signals. A direct `nix` dependency is unnecessary. Check retry and final collection<sup>G19</sup> on macOS and Linux.

### PX19 Complete capabilities only

Keep a new crate at `publish = false` and outside the umbrella until its first complete capability passes its checks. Style and read-only documents qualify separately from later extensions. Test features in every crate and package publishable crates with their dependencies. Publication requires separate approval.

### PX20 Verification and integration

A process cleanup<sup>G5</sup> succeeds only after the root and its attached<sup>G1</sup> descendants are gone. A survivor, unknown membership or spent budget is incomplete. Keep ownership for retry, never signal after losing it, and leave bounded drop’s remaining work to a reaper<sup>G15</sup>.

### PX23 Choose process libraries by platform

Use private `win32job` 2.1 for Windows panes because `portable-pty` creates the child<sup>G4</sup>. Use `process-wrap` 11.1 only for Windows tasks with the process feature. On Unix use `rustix` 1 in both crates, with no direct `nix`. This amends PX10 and PX15. Verify Rust 1.88 and prove containment before the child can run, then verify root and descendant exit and an empty job. Check a held stream, termination, drop and retry. A timeout or a closed console alone proves no cleanup<sup>G5</sup>.

### PX24 Approval for planning

The revised roadmap and seven crate specifications are approved for the user as the basis for writing plans. This covers technical design only. Releases, merges, signed-in access, changes to recorded user choices and closeout retain their separate approval requirements. The umbrella’s `full` test in `m12-form` depends on this change so it covers all three tasks features.

### PX63 Supervise an async child while its driver waits

A request for a Tokio blocking worker can queue even though the child<sup>G4</sup> has already started. A full pool can then leave the child alive indefinitely after a timeout or drop. Keep the timeout measured from spawn and begin cleanup<sup>G5</sup> within 25 ms of cancellation for every started child, including while the driver<sup>G7</sup> waits. Drop must return without waiting. Keep the cleanup budget<sup> G6</sup> and the reaper<sup>G15</sup>. Pending line notifications and the result of `finish` can wait for runtime progress. Do not block the last worker on them.

Verify timeout and drop separately with the only blocking worker held. The child<sup>G4</sup> and its attached<sup>G1</sup> descendants must end without releasing that worker, or the start must fail before a child runs. Keep the shutdown checks. Waiting for capacity on the caller’s thread would block the app.

### PX64 Pipe workers may outlive the result

A process outside the group can hold an output pipe open. Closing the read end can terminate that writer on its next write. A run collecting the result waits up to one extra second for output after cleanup<sup>G5</sup> is proved. If the output is still open, the returned output marks the stream truncated and sets `has_stream_left_open`. The reader can continue discarding later output until the pipe closes. A dropped async owner gets no extra wait.

A blocked input writer can also retain a thread, handle and input buffer until the write completes or fails. Input alone neither sets the output flag nor extends the wait. These resources can accumulate across runs. Use discarded output and empty input when those streams are unnecessary.

### PX65 Settlement ends line delivery

After an incomplete cleanup<sup>G5</sup>, the first `Settled` report can include lines already queued and their drop count. Admit no new lines after that cutoff. Further polls return no lines or new drops. Callers can stop at settlement even when an outside writer keeps a pipe open.

### PX66 Preserve the cause of failure

A kill normally returns `Cancelled`, including during an unreported normal end. A run already ending for an error keeps that error. A poll that has acted on a timeout followed by a kill gives `TimedOut`. Reversing those calls gives `Cancelled`. This keeps the original cause visible without changing cleanup<sup>G5</sup> retries or ownership checks.

### PX67 Keep supervision independent of the runtime’s blocking pool

Start one supervisor<sup>G7</sup> thread for each `AsyncProcess` before launching the child<sup>G4</sup>. It drives the same process decisions even when every Tokio blocking worker is busy. The timeout runs from spawn. Dropping the owner returns immediately and starts cleanup<sup>G5</sup> within 25 ms. The cleanup budget<sup> G6</sup> bounds the wait and the reaper<sup>G15</sup> continues what remains. A delayed result still reports the true outcome.

Each run also submits one blocking task to its runtime. It can queue and occupies a blocking thread only once running. Discarding that task cancels the run. A run owned elsewhere can continue through shutdown when the blocking task survives. Only a pending `next_line` wake-up and delivery of `finish` may wait for pool capacity. Do not block the last pool worker on either.

### PX68 Choose the dedicated driver over a pool availability check

The extra thread per run keeps deadlines independent of the pool while the keeper<sup>G10</sup> alone signals and collects. A nonblocking start cannot reserve a worker by checking whether one appears available. Refusing on that basis would reject ordinary starts. Waiting for a worker could freeze the app. A real failure to start the supervisor<sup>G7</sup> still returns `ProcessError::Start` before any child<sup>G4</sup> runs. This selects the supervision option in PX63 and keeps one implementation of limits and group cleanup<sup>G5</sup>.

### PX72 When the run stops waiting for output

Use “Something that left the child's<sup>G4</sup> group still held an output stream when the run stopped waiting for it. That stream is marked truncated too.” for `has_stream_left_open` in the tasks spec.

After cleanup<sup>G5</sup>, the run waits up to one second for output. The reader can keep reading and discarding later bytes. Input alone cannot set the flag. The flag describes the stream’s state. During incomplete cleanup, even an attached<sup>G1</sup> process can still hold it.

## 10. Deliberately not handled

- **Where the process list can never be read, every run ends as
  `CleanupIncomplete`.** Each takes the whole budget, returns its own result
  inside the error, and keeps a thread and its ended child<sup>G4</sup> until the app exits. This
  happens under a `/proc` that hides other users, and on macOS in a sandbox that
  may not start `/bin/ps`. The tracker task `ATK-34` holds the repair, in the
  roadmap change `m6-tasks-reaping`, due before
  the crate is published or the roadmap's `m13-brain-background` change starts,
  whichever is first.
- **A program that leaves its process group<sup> G13</sup> on Unix is not ended or counted.**
- **An app that is itself killed cleans nothing up on Unix.** Its children<sup>G4</sup> run on
  until they write to a closed stream. On Windows the job ends with the app.
- **Held streams and unread input can accumulate** threads across runs (§5.6).
- **`AsyncProcess` has no `kill` and does not report dropped lines.** To cancel
  it the app drops it, and then gets no result. A reader that falls behind
  misses the oldest lines without being told how many.
- **No test fails if a dropped async run waits for an open stream again.** The
  code is right today, and `ATK-39` tracks the test.
- **One comment in the spec's code block is out of date** about
  `has_stream_left_open`: it says reading was given up. `ATK-40` tracks it, and
  the roadmap change `m6-tasks-reaping` holds that fix.
- **No app calls the new parts, and nothing is published.** Each app adopts the
  crate in a later change, so the spec stays in `docs/specs/`. App adoption
  belongs to the roadmap changes `m6-huckleberry-tasks` (the huckleberry-cli app)
  and `m6-dif-watchers` (the dif app).

## 11. Open questions

There are no open questions for the reviewer.

## 12. Sources

[1] The Open Group, "waitid", *POSIX.1-2017*.
    https://pubs.opengroup.org/onlinepubs/9699919799/functions/waitid.html

[2] Microsoft, "Job Objects".
    https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects

[3] Linux man-pages project, "proc(5)", the `hidepid` mount option.
    https://man7.org/linux/man-pages/man5/proc.5.html

<div style="page-break-before: always"></div>

## Appendix A. Manual testing

<small>

The crate has no program to run and no app calls it, so these steps use its
tests. A Rust toolchain is needed. Run everything from the repository root. The
tests start a small example program as their child<sup>G4</sup>, which Cargo builds only when
no test name stands before the `--`.

1. Run the crate with every feature. Every target should pass.

   ```sh
   cargo test --locked -p avandar-tui-tasks --all-features
   ```

2. Watch a normal end take a grandchild with it (§5). It passes only once both
   processes have closed their connections to the test.

   ```sh
   cargo test --locked -p avandar-tui-tasks --all-features -- a_normal_end_ends_what_the_child_started
   ```

3. Make a cleanup<sup>G5</sup> unprovable and then ask again (§5.5).

   ```sh
   cargo test --locked -p avandar-tui-tasks --all-features -- a_cleanup_that_came_back_incomplete_succeeds_when_asked_again
   ```

4. Run the cases of a child<sup>G4</sup> collected by someone else and of processes that left
   the group (§5.1, §5.6). These tests exist on macOS and Linux only.

   ```sh
   cargo test --locked -p avandar-tui-tasks --all-features -- escapes::
   ```

5. Run the async cases with the only blocking thread taken (§6.2).

   ```sh
   cargo test --locked -p avandar-tui-tasks --all-features -- busy_pool::
   ```

6. On Linux, check a survivor that belongs to another user, in a container that
   allows it. The tests named `another_user` should run and pass.

   ```sh
   docker run --rm --init -v "$PWD":/source:ro -w /source \
     -e CI=1 -e CARGO_HOME=/tmp/cargo -e CARGO_TARGET_DIR=/tmp/target \
     rust:1.88-bookworm sh -c '
       apt-get update -q && apt-get install -qy sudo && useradd tester &&
       echo "tester ALL=(ALL) NOPASSWD: ALL" > /etc/sudoers.d/tester &&
       su tester -c "export PATH=$PATH; sudo -n true &&
         cargo test --locked -p avandar-tui-tasks --all-features -- another_user"'
   ```

7. Check that the drop test catches its fault (§7.2). Add this line above
   `drop(task);` in `crates/avandar-tui-tasks/src/task/drop_tests.rs`:

   > `task.earlier.clear();`

   Run the test. It should fail. Remove the line and run it again: it should
   pass.

   - **Before this change:** with that fault planted, the old test usually
     passed.
   - **Now:** the test fails.

   ```sh
   cargo test --locked -p avandar-tui-tasks --lib -- task::drop_tests::
   ```

8. Check that the umbrella's features reach the crate, and that on macOS or
   Linux the dependency tree holds `rustix` and `tokio` and no `process-wrap`.

   ```sh
   cargo test --locked -p avandar-tui-kit --features process,tokio --test tasks
   ```

   ```sh
   cargo tree -p avandar-tui-tasks -e normal --all-features
   ```

</small>

<div style="page-break-before: always"></div>

## Appendix B. Glossary

<small>

| Term | Meaning |
| --- | --- |
| **G1** Attached | In the child's<sup>G4</sup> process group<sup> G13</sup> on Unix, or in its job object<sup> G9</sup> on Windows. A run ends and counts only these processes. |
| **G2** Blocking pool | The limited set of threads the tokio runtime keeps for code that makes its thread wait. |
| **G3** Board | The one locked structure of a run where its threads write what they find and where the app's calls leave instructions for the keeper<sup>G10</sup>. |
| **G4** Child (children) | A program the app starts through this crate, as a separate process. |
| **G5** Cleanup | Ending the child<sup>G4</sup> and everything attached<sup>G1</sup> to it, and getting proof that they are gone. |
| **G6** Cleanup budget | The time ending a run may take before the app is told it is incomplete, set by `cleanup_budget`. |
| **G7** Driver thread (driver, supervisor, supervisor thread) | The extra thread that polls an `AsyncProcess`'s run, so the app does not have to. |
| **G8** Grace (stream grace) | How long a run waits, after the child<sup>G4</sup> ended, for an output stream that something the child started still holds. |
| **G9** Job object | The Windows object that holds a process and everything it starts, so they can be counted and ended together. |
| **G10** Keeper (keeper thread) | The one thread per run that checks on the child<sup>G4</sup>, ends it and frees its process id. |
| **G11** Lost child (child is lost, child was lost) | A child<sup>G4</sup> that something else in the app already collected, so its exit status is unknown and it can no longer be safely signaled. |
| **G12** M9.a (M12) | Later steps of this project's roadmap. |
| **G13** Process group | The Unix grouping of a process and what it starts, which can all be signaled at once. A process can leave it. |
| **G14** Reader thread | A thread that reads one of the child's<sup>G4</sup> output streams. |
| **G15** Reaper | The keeper<sup>G10</sup> once the app no longer waits for it: it goes on trying to finish a cleanup<sup>G5</sup>. |
| **G16** Settled | The state of a run that has nothing more to report to the app. |
| **G17** Tie | A value held by a run's tokio blocking task. Dropping it cancels the run and waits for it to end. |
| **G18** Umbrella crate | `avandar-tui-kit`, the one crate an app depends on to turn on the toolkit parts it wants. |
| **G19** Uncollected (collect the child, collects the child, collects it, collection) | An ended child<sup>G4</sup> whose exit status its parent has not yet taken, so the system still reserves its process id. Collecting it frees the id. |

</small>
