# Collecting an abandoned run's child when the system hides its process list

<small>Prepared January 1, 2027</small>

<small>

> <table border="0">
> <tr><th colspan="2">Files</th><th colspan="2">Lines</th></tr>
> <tr><td>Changed (total)</td><td>30</td><td>Insertions (+)</td><td>3,544</td></tr>
> <tr><td>Added</td><td>15</td><td>Deletions (-)</td><td>808</td></tr>
> <tr><td>Deleted</td><td>0</td><td>Net change</td><td>+2,736</td></tr>
> </table>

</small>

## 1. Purpose

A terminal app built on this toolkit can run a child program through `Process`,
`run_process` or `AsyncProcess`. Before reporting success, the crate asks the
operating system who is still running in the child's process group<sup> G11</sup>. Some Unix
systems never say: Linux with `/proc` mounted to hide other users' processes, or
macOS inside a sandbox that may not start `/bin/ps`. There, even a run of `true`
ends as `CleanupIncomplete`, and before this change each such run also kept one
thread until the app exited. It kept the ended child too, uncollected<sup>G2</sup>: the
app had not taken its exit status for good, so the system could not discard its
process entry. An app that polls a program every few seconds would pile them up
without limit.

This change:

- Records why the system's process list did not say who is left: hidden from the
  app, wrong, or not read this time (§4).
- Records whether the kill signal to the process group<sup> G11</sup> was sent while the child
  was still there to be collected<sup>G2</sup> (§5).
- Collects<sup>G2</sup> the ended child and ends the run's thread when the app has dropped
  the run and only a hidden process list is missing, without claiming the group
  is empty (§6).
- Adds tests for reading Linux's process list under a restricted `/proc`, and for
  a dropped async run not waiting on an open output stream (§7).

## 2. Background technical context

```text
crates/avandar-tui-tasks/                   (changed)
└── src/
    ├── asynchronous/process.rs             (changed)
    └── process/                            (changed)
        ├── mod.rs                          (changed)
        ├── run.rs                          (changed)
        ├── decision.rs                     (changed)
        ├── board.rs                        (changed)
        ├── keeper.rs                       (changed)
        └── group/                          (changed)
            ├── unix.rs                     (changed)
            └── windows.rs                  (changed)
```

<small>

| Unit | What it is |
| --- | --- |
| `avandar-tui-tasks` | The toolkit's library for work a terminal app must not wait for, on threads, on tokio and in child programs. The app keeps its own event loop and takes results from it. |
| `asynchronous/process.rs` | `AsyncProcess`, the form of `Process` for apps that run on tokio. It drives a `Process` on a thread of its own and hands the app the result. |
| `process/` | Runs a child program and owns what that program starts: its process group<sup> G11</sup> on Unix, its job object<sup> G7</sup> on Windows. |
| `mod.rs` | `Process`, the value an app holds for one run and checks on each pass of its loop. A run that fails ends in a `ProcessError`, such as `CleanupIncomplete`, which says in `ProcessesLeft` what is still there. |
| `run.rs` | `run_process`, which follows a `Process` to its result on a thread that may block. |
| `decision.rs` | Picks a run's next step from what is known and the time. It sets the `Order` (watch, end, or end slowly) that `Process` sends to the thread that owns the child. |
| `board.rs` | `Board`, the state a run's threads share with its `Process`. Orders go to the thread that owns the child, and what that thread finds comes back. |
| `keeper.rs` | The code of that owning thread, one per run. It alone looks at the child, signals its group and collects<sup>G2</sup> it once it has ended. |
| `group/` | The platform-specific code, behind the `Group` interface that the keeper<sup>G8</sup> calls. Tests put a fake behind the same interface. |
| `unix.rs` | `Group` for Linux and macOS. It signals the child's process group<sup> G11</sup> and reads the system's process list, from `/proc` or `/bin/ps`. |
| `windows.rs` | `Group` for Windows. A job object<sup> G7</sup> holds the child and what it starts, and counts them itself. |

</small>

## 3. Shape of the solution

Each run has one thread, the **keeper<sup>G8</sup>**, that alone looks at the child, signals
its process group<sup> G11</sup> and collects<sup>G2</sup> it. The group's id is the child's id, and the
system gives it to no other process while the child is uncollected. Once the run
has to end, the keeper repeats a pass: signal the group, ask who is left, and
collect the child once nobody is. On Unix that takes two passes in a row that
find nobody, the second without a signal. On Windows one is enough. This change
keeps that path and adds a third way for the thread to end, next to "nobody is left" and
"something else collected the child". This document calls it a release<sup>G12</sup>: the
keeper collects the child and ends although nothing showed that the group is
empty.

A release<sup>G12</sup> needs two facts the keeper<sup>G8</sup> did not keep before: why the process list
did not answer (§4), and whether the kill signal was sent while the child was
still there to be collected<sup>G2</sup>, which the signal needs in order to count (§5).
What the keeper has to carry from one pass to the next is in a new value,
`CleanupEvidence`. The keeper also reads from the shared `Board` whether the app
has dropped the run, and whether the cleanup budget<sup> G1</sup> is spent: the time a
cleanup gets before the run is reported as `CleanupIncomplete` (§6).

```mermaid
%%{init: {'flowchart': {'wrappingWidth': 360, 'rankSpacing': 25}}}%%
flowchart TD
    look["Keeper looks at the child"] --> signal["Sends SIGKILL to the process group<br/>and notes whether the signal counts"]
    signal --> ask["Reads the system's process list<br/>once the child has ended"]
    ask --> clean{"Nobody left,<br/>twice in a row?"}
    clean -- yes --> proved["Collects the child.<br/>Board says: nothing is left"]
    clean -- no --> remember["Remembers any sign of a survivor<br/>or of a wrong list"]
    remember --> may{"App dropped the run, cleanup time used up,<br/>signal counted, no sign of a survivor or wrong list,<br/>and only a hidden list missing?"}
    may -- yes --> released["Looks at the child once more, collects it.<br/>Board still says: group unknown"]
    may -- no --> pause["Pauses, then starts<br/>another pass"]
```

> *The lower "yes" branch is the new one. It ends the thread without changing
> what the app was told about the group.*
>
> **Diagram key**
>
> | | |
> | --- | --- |
> | **Keeper<sup>G8</sup>** | The one thread per run that watches, signals and collects<sup>G2</sup> the child. |
> | **SIGKILL** | The Unix signal that ends a process at once. |
> | **Board** | The state the run's threads share with the app's `Process`. |

## 4. An unclear process list now says why it is unclear

This strand supplies the first fact the release<sup>G12</sup> rule needs. Before, "the list
does not say who is left" was a single value, so a keeper<sup>G8</sup> could not tell a system
that will never answer from one that answered badly once.

`Left::Unclear` now carries a `ListEvidence`. The app still sees only
`ProcessesLeft::Unknown` for all three.

| Reason | What happened | Effect on whether the keeper may release |
| --- | --- | --- |
| `Unavailable` | The system is known to keep the list, or part of it, from the app | The only reason that permits it |
| `Unread` | A read failed for a passing reason, such as too many open files | Does not permit a release<sup>G12</sup>, and does not rule out a later one |
| `Inconsistent` | What was read is wrong, or nothing explains what was refused | Rules out a release<sup>G12</sup> for good |

When one pass meets several reasons, the last in the table's order wins, so a
list is `Unavailable` only when nothing else went wrong with it.

### 4.1 A partial process list is kept instead of thrown away

The Linux and macOS readers used to return no list at all after the first entry
they could not read or understand. They now return a `Listing`: the entries they
did read, the ids of processes that were not read this time, and the reason for
the gap<sup>G5</sup>. A survivor<sup>G13</sup> that a partial list shows must count against release<sup>G12</sup>, so the
entries cannot be dropped.

**File: `crates/avandar-tui-tasks/src/process/group/table.rs`**

```rust {5,7}
pub fn who_is_left(listing: &Listing, child: i32) -> Left {
    ...
    match listing.gap {
        None if !has_child => Left::Unclear(ListEvidence::Inconsistent),
        _ if members.any(|entry| !entry.has_ended) => Left::Somebody,
        None => Left::Nobody,
        Some(gap) if is_child_listed || listing.entries.is_empty() => Left::Unclear(gap),
        Some(_) => Left::Unclear(ListEvidence::Inconsistent),
    }
}
```

A living member of the group wins over any gap<sup>G5</sup>. Without one, a gapped list keeps
its gap's reason only when the ended child appears in it (or the child's own
entry is among those not read this time), or when it shows nobody at all. A list that shows other
processes but not the child is wrong, because nothing ties the child's absence
to the gap.

With an ended child of id 4242 under a restricted `/proc`:

| The list shows | Answer |
| --- | --- |
| 4242, ended | `Unclear(Unavailable)` |
| 4242, ended, and a living 4243 in group 4242 | `Somebody` |
| Other processes, not 4242 | `Unclear(Inconsistent)` |

### 4.2 On Linux, an unreadable process entry counts as lack of access only when the `/proc` mount options explain it

A process entry that is refused or missing does not alone show that the app
lacks access. The new `group/mount.rs` reads the options of the `/proc` mount and
the user groups the app belongs to (not process groups<sup> G11</sup>), and answers what that
mount hides or refuses.

**File: `crates/avandar-tui-tasks/src/process/group/mount.rs`**

```rust {7,8}
pub fn explain_unread_entry(error: &io::Error, mount: Mount) -> ListEvidence {
    ...
    if may_pass(error) {
        return ListEvidence::Unread;
    }
    match (error.kind(), mount) {
        (NotFound, Mount::Hiding | Mount::Absent)
        | (PermissionDenied, Mount::Refusing | Mount::Hiding) => ListEvidence::Unavailable,
        // The mount might account for it, and was not read either.
        (NotFound, Mount::Unread) | (PermissionDenied, Mount::MaybeRefusing | Mount::Unread) => {
            ListEvidence::Unread
        }
        _ => ListEvidence::Inconsistent,
    }
}
```

A "permission denied" on a mount that refuses nothing is therefore
`Inconsistent`. So is a refusal when the app belongs to the one user group the
mount exempts from hiding, or when the system does not say whether it does. A second function, `find_gap`, judges the whole
list by the entry of process 1. If that entry belongs to another user and can be
read, everybody is listed. In a container process 1 often belongs to the app's
own user, and then the mount options decide.

The mount is read at most once per list, and only when process 1 belongs to the
app's own user or an entry cannot be read.

### 4.3 On macOS, the app lacks access to the process list only when `/bin/ps` is refused or missing

`/bin/ps` that is refused or does not exist makes the list `Unavailable`. Once
`ps` has started, the app has access: a failed wait or a failing exit status
makes the list `Unread`, and output that is not plain `id group state` lines
makes it `Inconsistent`.

On Windows a job object<sup> G7</sup> counts its own processes. A failed query there is
`Inconsistent`, and ending the job never counts as a signal to a group. Either
one alone keeps a Windows keeper<sup>G8</sup> from releasing<sup>G12</sup>.

## 5. The kill signal to the process group counts only if the keeper thread had just found the child uncollected

This strand supplies the second fact: whether the keeper's<sup>G8</sup> last kill signal to
the group was sent while the child was still there to be collected<sup>G2</sup>. `Group::end`, which sends `SIGKILL` to the group, now returns a
`SignalOutcome`.

**File: `crates/avandar-tui-tasks/src/process/group/signal.rs`**

```rust {8-11}
pub const fn classify_signal(
    result: Result<(), i32>,
    not_permitted: i32,
    is_macos: bool,
    is_ours: bool,
) -> SignalOutcome {
    match result {
        Ok(()) if is_ours => SignalOutcome::Sent,
        Err(error) if is_ours && is_macos && error == not_permitted => {
            SignalOutcome::MacPermissionDenied
        }
        _ => SignalOutcome::Ineligible,
    }
}
```

On every pass the keeper<sup>G8</sup> first checks whether the child is running, ended or
already collected<sup>G2</sup> by something else; the code calls this check a look. `is_ours`
is true only when the look right before this signal found the child, running or
ended. A signal sent after a look that the system could not answer is
`Ineligible`, and a later look does not change that. The keeper sends the signal
again on its next pass, and the newest outcome is the one it keeps. Process group<sup> G11</sup>
1 is never signaled, because to the system it means every process.

macOS answers "not permitted" when the only member left is the ended child, so
refusing that answer would keep every successful run on a restricted Mac. On macOS, a
*successful* signal means that it reached a living process. The new `has_reached_somebody` reports that, and the keeper<sup>G8</sup>
treats it as evidence against an empty group<sup> G3</sup> (§6.2). Linux reports success for
a group that holds only the ended child, so success there says nothing either
way.

No outcome says that the group is empty.

## 6. The keeper thread can now end without proof that the group is empty

This strand is the release<sup>G12</sup> itself: when the keeper<sup>G8</sup> may release, and what the
app sees afterwards.

### 6.1 That the app dropped a run is recorded apart from how often the keeper thread retries

The app and the keeper<sup>G8</sup> share a `Board`. It held one instruction for the keeper,
an `Order`: watch, end, or end slowly. "End slowly" also covers a run whose
budget<sup>G1</sup> ran out while the app still holds the `Process` and may call `kill` for
another try, so it cannot mean that nobody is left to ask. The board now holds a
`Request`: the order, whether a cleanup budget is spent, and whether the owner
has let go<sup> G9</sup>. `Process` marks the budget spent when it reports
`CleanupIncomplete`, and a new try clears that. Nothing clears the abandonment.

Only dropping a `Process` lets go<sup> G9</sup>. `run_process` drops its `Process` when it
returns, and so does the thread that drives an `AsyncProcess`, even while the
app still holds the `AsyncProcess` value.

**File: `crates/avandar-tui-tasks/src/process/mod.rs`**

```rust {4,6,7}
impl Drop for Process {
    fn drop(&mut self) {
        ...
        self.board.abandon();
        if self.decision.order() != Order::EndSlowly {
            self.board.wait_for_cleanup(self.cleanup_budget);
            self.board.record_spent_budget();
        }
    }
}
```

Dropping a run whose budget<sup>G1</sup> is not spent yet first waits for the cleanup, for
at most the whole budget as before, and only then records it as spent. The keeper<sup>G8</sup> cannot release<sup>G12</sup> while the drop still waits.

### 6.2 A surviving process or a wrong list seen once rules out collecting without proof

A restricted system can show a survivor<sup>G13</sup> in one pass and nothing in the next. A
rule that considered only the latest pass would release<sup>G12</sup> then.

**File: `crates/avandar-tui-tasks/src/process/evidence.rs`**

```rust {5,9-12}
impl CleanupEvidence {
    ...
    pub const fn record_signal(&mut self, signal: SignalOutcome, has_reached_somebody: bool) {
        self.signal = signal;
        self.is_contradicted |= has_reached_somebody;
    }

    pub const fn record_finding(&mut self, finding: Finding) {
        self.is_contradicted |= matches!(
            finding,
            Finding::Ended(Left::Somebody | Left::Unclear(ListEvidence::Inconsistent))
        );
    }
    ...
}
```

`is_contradicted` is only ever set. The single thing that overrides it is the
ordinary success path, two passes in a row that find nobody, which end the
keeper<sup>G8</sup> before this rule is consulted. The signal is different: the newest one replaces the
older one.

### 6.3 When the keeper thread may collect the child without proof, and its last check before it does

The facts from §4, §5, §6.1 and §6.2 meet in one function.

**File: `crates/avandar-tui-tasks/src/process/evidence.rs`**

```rust {8-12}
impl CleanupEvidence {
    ...
    pub const fn may_release_after_abandonment(self, request: Request, finding: Finding) -> bool {
        let is_only_the_list_missing = matches!(
            finding,
            Finding::Ended(Left::Unclear(evidence)) if evidence.is_unavailable()
        );
        request.is_abandoned
            && request.is_budget_spent
            && self.signal.is_eligible()
            && !self.is_contradicted
            && is_only_the_list_missing
    }
}
```

Some sequences of passes, each with a counted signal<sup> G4</sup>, for an abandoned<sup>G9</sup> run
with a spent budget<sup>G1</sup>:

| Passes, oldest first | Released after the last one |
| --- | --- |
| hidden list<sup> G6</sup> | Yes |
| unread list | No |
| unread list, then hidden list<sup> G6</sup> | Yes |
| survivor<sup>G13</sup>, then hidden list<sup> G6</sup> | No |
| wrong list, then one pass that found nobody, then hidden list<sup> G6</sup> | No |

The answer to "who is left" can take seconds on a busy machine, so the keeper<sup>G8</sup>
looks at the child again before it collects<sup>G2</sup>.

**File: `crates/avandar-tui-tasks/src/process/keeper.rs`**

```rust {2,4}
fn release(group: &mut dyn Group, board: &Board) -> bool {
    match board.record_look(group.look()) {
        ChildState::Ended(_) => {
            collect(group, board, Board::record_released);
            true
        }
        ChildState::Lost => true,
        ChildState::Alive | ChildState::Unknown => false,
    }
}
```

If something else collected<sup>G2</sup> the child in the meantime, the keeper<sup>G8</sup> ends without
touching it. If the system cannot say, the keeper stays and tries again.
`record_released` clears the child's id and deliberately nothing else: the board
still says `Unknown`, the run's result and error are unchanged, and no signal or
list query follows, because after the collection the id may be given to another
process.

### 6.4 The keeper thread's states, and the dropped runs that still keep a thread and an ended child

```mermaid
stateDiagram-v2
    Watching: Watching the child
    Ending: Ending the group
    Slowly: Budget spent,<br/>retrying slowly
    Proved: Child collected,<br/>nothing is left
    Released: Child collected,<br/>the rest unknown
    Lost: Child lost to somebody else
    [*] --> Watching
    Watching --> Ending: run is over,<br/>or owner lets go
    Ending --> Slowly: budget spent without proof
    Slowly --> Ending: owner calls kill again
    Ending --> Proved: two passes in a row<br/>find nobody
    Slowly --> Proved: two passes in a row<br/>find nobody
    Slowly --> Released: app dropped the run,<br/>all conditions of §6.3 hold
    Watching --> Lost
    Ending --> Lost
    Slowly --> Lost
```

> *"Child collected<sup>G2</sup>, the rest unknown" is the new state, called a release<sup>G12</sup>. It is
> reachable only from the slow retries, and only for a run whose owner let go<sup> G9</sup>.*

The release<sup>G12</sup> rule is narrow on purpose, so these abandoned<sup>G9</sup> runs still keep a thread and
an ended child on a system that never shows its list:

| Run | Why it stays | Tracked as |
| --- | --- | --- |
| Linux, a list ever showed a living or still dying descendant | Contrary evidence<sup> G3</sup> is never cleared | `ATK-53` |
| macOS, the group had a living process when signaled, including every run ended by a timeout, `kill` or drop while the child ran | Contrary evidence<sup> G3</sup> is never cleared | `ATK-53` |
| Linux, a setuid or setgid child hidden from the app by `hidepid=2` | The list misses the child, so it is `Inconsistent` | `ATK-54` |
| Linux, the mount cannot be told, or does not account for a refusal | The list is `Inconsistent` | Documented in `docs/tasks.md` |
| `ps` that starts and always fails | `Unread` is no known restriction | Documented in `docs/tasks.md` |

The tracked items are under `docs/product-manager/tasks/`. One more,
`ATK-55`, runs the other way: some contradictory Linux metadata is currently
classed as a restriction and so can permit a release<sup>G12</sup>.

### 6.5 What was measured on restricted systems

Twenty runs of `true` in a row through `run_process`, with a 200 ms cleanup
budget<sup> G1</sup> and discarded streams, counted after they had returned. "Kept" is threads
beyond the idle count and ended, uncollected<sup>G2</sup> children, after the keepers<sup>G8</sup> had
been given a few seconds to finish.

| System | Result of each run | Kept before this change | Kept now |
| --- | --- | --- | --- |
| Linux, ordinary `/proc` | Success | 0 and 0 | 0 and 0 |
| Linux, `hidepid=2` or `ptraceable`, process 1 owned by the app's user | `CleanupIncomplete` | 20 and 20 | 0 and 0 |
| Linux, `hidepid=2`, process 1 owned by root | `CleanupIncomplete` | 20 and 20 | 0 and 0 |
| macOS, sandbox that denies starting `/bin/ps` | `CleanupIncomplete` | 20 and 20 | 0 and 0 |

The Linux cases ran as a non-root user in a container with a private process
namespace and its own `/proc` mount.

## 7. New tests for the restricted Linux process list and the dropped async run

Both tests are independent of the release<sup>G12</sup> rule and guard behavior that nothing
failed on before.

### 7.1 The code that lists Linux processes is tested on a restricted mount

The parsing and mount rules had tests of their own, but no test ran the function
that reads `/proc` and applies them on a restricted mount.
`group/unix/fake_proc.rs` now answers that function's system reads from a
per-test fixture, while the real lister<sup>G10</sup> code runs.
`lister_rejects_hidden_users_with_same_owner_init` fails if the lister reports a
complete list under `hidepid=2`, `invisible` or `ptraceable` when process 1
belongs to the app's own user.

### 7.2 A dropped async run must not wait for an open output stream

A run whose owner is gone skips the one-second wait for an output stream that
something outside the group still holds. `abandoned_async_run_skips_extra_stream_wait`
drives the real `Driver::run` and counts how many times the thread that drives
the run checks on it before it has a result: two, the same as for any dropped
owner, and fewer than for an owner that is still there. It counts checks instead
of measuring time, so it does not depend on how busy the machine is. The count is taken through an
`after_look` hook that exists only in test builds.

## 8. Interface changes

No public type or signature changed, nothing is stored on disk, and no screen
exists to capture. An app can
observe four differences, all on Unix:

- A restricted system no longer accumulates a thread and an ended child for each
  run the app let go<sup> G9</sup> of, within the limits of §6.4. The run still returns
  `CleanupIncomplete` with `ProcessesLeft::Unknown`, carrying what the run came
  to: its output, or the error that ended it.
- On such a system, `child_pid` on an `AsyncProcess` that the app still holds
  turns to `None` once the keeper<sup>G8</sup> has collected<sup>G2</sup> the child without proof. Before,
  it kept returning the ended child's id.
- A partial list that shows a survivor<sup>G13</sup> now reports
  `ProcessesLeft::Descendants`, where the same system reported `Unknown` before.
- On a Linux kernel without user namespaces, which has no `/proc/self/gid_map`,
  an app in the user group that `hidepid=invisible` exempts can now succeed when
  process 1 belongs to its own user. Before, the missing file made the app count
  as not exempt, and its runs ended as `CleanupIncomplete`.

## 9. Decisions

- **The keeper<sup>G8</sup> thread collects<sup>G2</sup> the child once and leaves the group unknown.** The
  rejected alternative was to collect and then probe the group id to learn
  whether anybody is left. The id of a collected child can be reused, so the probe could answer
  for a stranger (`docs/specs/roadmap.md`, decision PX69). A way to ask about the
  group that cannot reach a reused id would reverse this.
- **macOS "not permitted" counts as a signal sent.** Requiring success was
  rejected because macOS gives that answer for a lone ended child (decision
  PX79). The cost is that a hidden survivor<sup>G13</sup> of another user gives the same answer
  and may go on running. A macOS answer that tells the two apart would reverse
  this.
- **Evidence against an empty group<sup> G3</sup> is never cleared by a missing list.** Letting
  the latest pass decide was rejected: a list that cannot be read cannot show
  that a survivor<sup>G13</sup> seen earlier is gone. The cost is the first two rows of the
  table in §6.4. A spec decision on `ATK-53` could reverse this.
- **A list that was not read this time counts neither for nor against an empty
  group.** Treating it as a restriction would release<sup>G12</sup> on a passing error such as too many open files.
  Treating it as a wrong list would let one such error keep the child for good.
  Restricted systems that fail this way on every try would reverse this.
- **The `Board` records that the app dropped a run separately from how often the
  keeper<sup>G8</sup> retries.** Reading it from the
  "end slowly" order was rejected, because an app that still holds a `Process`
  gets that order too and can still call `kill`. Removing that retry would reverse
  this.
- **A blocking or async run counts as let go<sup> G9</sup> once it has its result.** Waiting
  for the app to drop the `AsyncProcess` value was rejected: that type offers no
  second try after `CleanupIncomplete`, so holding it changes nothing the keeper<sup>G8</sup>
  could do for the app. Adding a retry to it would reverse this.
- **The reason a list was unclear stays private to the crate.** A new public
  variant was rejected so that the public API stays unchanged; no further reason
  is recorded. An app that has to act differently on the three reasons would
  reverse this.

## 10. Deliberately not handled

- The three tracked cases in §6.4 (`ATK-53`, `ATK-54`) and the metadata
  classing in `ATK-55`.
- A run whose list fails on every try for a reason that is no known restriction
  keeps its thread and child. So does one on Linux when the system does not tell
  how `/proc` is mounted, or refuses an entry that the mount does not account
  for.
- A descendant that leaves the child's process group<sup> G11</sup> is neither counted nor
  signaled, as before.
- Windows keepers<sup>G8</sup> never end without proof.
- Two later pieces of planned work wait for this change: the background work of
  brain, one of the apps built on the toolkit (`m13-brain-background`), and the
  first publication of the crates (`m2-first-release`). Neither is part of it,
  and nothing is published by it. None of `ATK-53`, `ATK-54` or `ATK-55` is
  listed as holding back
  either of those.

## 11. Open questions

There are no open questions for the reviewer.

<div style="page-break-before: always"></div>

## Appendix A. Manual testing

<small>

1. From a fresh checkout with a Rust toolchain, run the crate's suite on macOS
   or Linux. Every target passes. No database, app or sign-in is involved.

   ```sh
   cargo test --locked -p avandar-tui-tasks --all-features
   ```

2. Check that 128 abandoned<sup>G9</sup> runs in a row, then 16 together, leave no keeper<sup>G8</sup> and
   no child behind. One test passes.

   ```sh
   cargo test --locked -p avandar-tui-tasks --all-features -- abandoned_runs_collect_once_when_listing_is_unavailable
   ```

   - **Before this change:** each such run kept its thread and ended child until
     the app exited.
   - **Now:** each child is collected<sup>G2</sup> once and its thread ends.

3. Check the cases that must keep their keeper<sup>G8</sup>: a live owner, a living child, a
   survivor<sup>G13</sup>, a wrong list and a signal that does not count.

   ```sh
   cargo test --locked -p avandar-tui-tasks --all-features -- a_live_owner_or_conflicting_evidence_keeps_retries
   ```

4. Check the async look count.

   ```sh
   cargo test --locked -p avandar-tui-tasks --all-features -- abandoned_async_run_skips_extra_stream_wait
   ```

5. With Docker running and `just` installed, check the Linux lister<sup>G10</sup> on a `/proc`
   that hides other users.

   ```sh
   just linux cargo test --locked -p avandar-tui-tasks --all-features -- lister_rejects_hidden_users_with_same_owner_init
   ```

6. On macOS, check that a `ps` that may not start counts as a lack of access.

   ```sh
   cargo test --locked -p avandar-tui-tasks --all-features -- only_a_ps_that_may_not_start_or_does_not_exist_is_a_lack_of_access
   ```

7. With `just` installed, run the checks that must pass before the change lands,
   then the cross-platform lint. The lint needs the Rust targets
   `x86_64-pc-windows-msvc` and `x86_64-unknown-linux-gnu`, which
   `rustup target add` installs.

   ```sh
   just check
   ```

   ```sh
   just lint-targets
   ```

</small>

<div style="page-break-before: always"></div>

## Appendix B. Glossary

<small>

| Term | Meaning |
| --- | --- |
| **G1** Cleanup budget (budget) | How long a run's cleanup may take before the app is told it is incomplete, with the error `CleanupIncomplete`. |
| **G2** Collect (collection, uncollected) | To take an ended child program's exit status for good, after which the system discards its process entry and may give its id to another process. |
| **G3** Contrary evidence (evidence against an empty group) | Any sign that something may still run in the child's process group<sup> G11</sup>: a survivor<sup>G13</sup>, a process list that is wrong, or on macOS a kill signal that reached a living process. |
| **G4** Counted signal | A kill signal to the process group<sup> G11</sup> that was sent right after the keeper<sup>G8</sup> found the child uncollected<sup>G2</sup>, and that the system took, or that macOS answered with "not permitted". |
| **G5** Gap (gapped list) | What is missing from a process list that could only partly be read, together with the reason. |
| **G6** Hidden list | A process list, or part of one, that the system is known to keep from the app. |
| **G7** Job object | The Windows container that holds a child program and what it starts, and that counts those processes. |
| **G8** Keeper | The one thread per run that checks on the child program, signals its process group<sup> G11</sup> and collects<sup>G2</sup> it. Once the run has to end, it repeats a pass: signal, ask who is left, and collect or wait. |
| **G9** Let go (lets go, letting go, abandoned, abandonment) | The app dropping a run's `Process`, by itself or inside `run_process` or `AsyncProcess`, so that nobody can ask for another cleanup attempt. |
| **G10** Lister | The code that reads the system's list of processes to find who is in the child's process group<sup> G11</sup>. |
| **G11** Process group | The set of processes that a Unix system signals together: the child program and what it starts, unless that leaves the group. |
| **G12** Release (released) | The keeper<sup>G8</sup> collecting<sup>G2</sup> the ended child and ending although nothing showed that the process group<sup> G11</sup> is empty. |
| **G13** Survivor | A process in the child's group that still runs after the child program has ended. |

</small>
