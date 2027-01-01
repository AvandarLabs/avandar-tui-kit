# `m6-tasks-reaping` Implementation Plan

**Goal:** Bound the number of keepers and ended children retained after
abandoned Unix runs whose process list cannot be read (ATK-34). Also
protect async abandonment (ATK-39) and verify the corrected output flag comment
(ATK-40).

**Architecture:** The keeper remains the sole owner of signaling, group
inspection and child collection. Distinguish lack of access from contradictory
evidence. Track abandonment independently of the retry interval. Release an
ended child under the narrow exception without declaring its group empty.

**Tech Stack:** Rust 1.88, the existing process feature, Unix process support
and Tokio adapter. No public API or dependency change.

**Repository:** `AvandarLabs/avandar-tui-kit`, from `main`.

**Specs:** [Process life](../specs/avandar-tui-tasks.md#process-life),
[M6](../specs/roadmap.md#m6-avandar-tui-tasks) and the ATK-34 exception
in [the roadmap](../specs/roadmap.md#process-life), decisions PX69 and PX79.

## Before you start

**Base.** `m6-tasks-process` landed on main. This plan implements the
approved extension to its spec. It gates `m13-brain-background` and `m2-first-release`
even if publishing is authorized early. Other tasks adoptions need only the
original process slice.

Run the [toolkit checks](README.md#toolkit-checks). Use a checkout with
the landed process fixture. Paths below starting at `process/` are under
`crates/avandar-tui-tasks/src/`.

```sh
test ! -e docs/plans/m6-tasks-process.md || exit 1
test -f crates/avandar-tui-tasks/examples/process_fixture.rs || exit 1
git grep -nE 'fn (count_looks_of_a_cancelled_run|only_a_dropped_owner_does_not_wait_for_an_open_stream|list_processes|has_every_user|drive)\(' -- crates/avandar-tui-tasks/src
git grep -nE 'who_is_left|fn keep\(|EndSlowly|record_gone|CleanupIncomplete' -- crates/avandar-tui-tasks/src
cargo test --locked -p avandar-tui-tasks --all-features
```

Confirm the keeper, group trait, fake, live-owner retry and drop paths
and the real descendant tests. Match the private names below to the
landed files. Reconcile any change to ownership, signals or collection
before proceeding. Keep the synchronous and asynchronous supervision,
deadlines and runtime rules that landed. A test filter for this crate
goes **after** `--` so the fixture is built.

The reference macOS run has 178 unit tests, 60 integration tests and
14 doc tests. Check the names and any changes in counts. The two
other-user cases need the hosted macOS job. On Linux reserve the shared
build volume before **each** `just linux` session, including Task 0.
Tests in `process` need the `process` feature. Tests of `Driver` also need
`tokio`. Keep `tokio` alone and `process` alone building.

### Task 0. Test the landed paths before changing any production code

- [ ] **ATK-34 first.** Add Linux-only tests beside `list_processes` in
  `process/group/unix.rs` or its child test module. In
  `lister_rejects_hidden_users_with_same_owner_init`,
  call the actual `list_processes` with a process table that may hide other
  users and a visible PID 1 owned by the caller. The landed fixtures
  exercise only the table functions. Substitute only external reads under
  `#[cfg(test)]`. Route the Linux read calls through one per-test source
  of `/proc/1/stat`, PID 1 metadata, effective UID, `self/mounts`,
  `self/gid_map`, effective and supplementary groups,
  directory entries and process records from a per-test fixture. Keep
  the real parser, `has_every_user`, lister control flow and return value.
  No change to production logic, host mounts or process-wide globals.

  Use UID and GID 1500 for both the reader and PID 1, no supplementary
  groups and the identity group map `0 0 4294967295`. Include a second
  user's visible process in the ordinary case, then hide that process
  and set the mount option to `hidepid=2`, `hidepid=invisible` and
  `hidepid=ptraceable` in turn. Assert the lister returns the full list
  for the ordinary case and refuses every restricted list even with
  readable PID 1. Calling `has_every_user` directly or using the keeper
  fake cannot catch a missing check in the lister. Run automatically
  with Linux CI, without privileges, skips or a separate mount namespace.
  Task 3 separately exercises the real restricted environment.

```sh
git grep -nE 'list_processes|has_every_user|count_looks_of_a_cancelled_run|fn drive' -- crates/avandar-tui-tasks/src
just linux cargo test --locked -p avandar-tui-tasks --all-features -- lister_rejects_hidden_users_with_same_owner_init
```

  Run the test before the repair, then in a disposable copy with
  `has_every_user` forced to answer true. Require a real named pass on
  the guarded version and a failure on the wrong answer. If the landed
  version already fails the assertion, save that failure as the red case.
  Preserve the failing evidence before changing the lister.
- [ ] **ATK-39.** Exercise the real `Driver::run` in
  `src/asynchronous/process.rs` through the async tests. Reuse the
  `count_looks_of_a_cancelled_run` counting technique in `process/tests.rs`.
  Hold an output stream open independently. Compare the number of looks
  with both controls in `only_a_dropped_owner_does_not_wait_for_an_open_stream`.
  Use the same gate sequence on all platforms, with no elapsed-time
  assertions or sleeps.

```sh
cargo test --locked -p avandar-tui-tasks --all-features -- abandoned_async_run_skips_extra_stream_wait
```

  Use the fixture from `process/tests.rs` with `StreamMode::Lines` and
  no stdout reader. Share a `cfg(test)` helper through the private
  `process` module that returns a started `Process` and its control
  callback. Leave the fake and board wait helpers in their own module.
  `drive` uses the real clock. Count the callback after each `advance`,
  independently of the coalescing `Notify`. For example, add this field
  to the private `Driver` and initialize it to `None` in both existing
  constructors. At the top of its `drive` callback invoke it as shown.

```rust
#[cfg(test)]
after_look: Option<Box<dyn Fn() + Send>>,

// In the callback, before notify_one:
#[cfg(test)]
if let Some(after_look) = &self.after_look {
    after_look();
}
```

  Use a shared atomic counter and an already cancelled token, like the
  discarded-runtime test. At look one open the answer gate and wait
  for `Cleanup::Gone`. Leave stdout open through look two. At look
  three end stdout so the control can finish. The drop path stops at
  exactly two and the waiting control takes **at least three**. The
  deadline can elapse before the third callback, so a fixed higher
  count is not portable. Verify the received result is `Cancelled`.
  Verify it passes on the landed behavior and fails in a disposable copy
  with `Driver::run` passing `false` in place of `true` to `drive`. A direct
  call to `drive` would bypass the regression. Commit the two automatic
  tests before making the behavioral change. Do not commit either mutation.

### Task 1. Check the spec and distinguish the evidence

- [ ] For ATK-40 (PX72), check the corrected `ProcessOutput` comment in
  `docs/specs/avandar-tui-tasks.md` against `process/output.rs` and the
  paragraph after step 5. Only the first sentence changed.

```rust
/// Something that left the child's group still held an output stream when the run stopped waiting for it.
/// That stream is marked truncated too.
pub has_stream_left_open: bool,
```

- [ ] Check [Process life](../specs/avandar-tui-tasks.md#process-life)
  and the keeper test matrix against these transitions. Preserve the two
  consistent Unix observations before ordinary successful collection.

  | Condition | Action |
  | --- | --- |
  | A caller can still retry, even after a budget expired | Keep ownership and the current retry behavior |
  | Dropped or otherwise relinquished, but the budget remains | Continue bounded cleanup |
  | Child alive or uncertain, a known survivor, an inconsistent listing or unconfirmed signaling | Keep retrying. An unreadable list cannot clear earlier contrary evidence. |
  | Lost child | Stop without collection or further signals |
  | Unix only, explicitly abandoned, budget spent, group signaled while owned, direct child confirmed ended and still owned, only missing evidence is an unavailable or restricted list | Collect the direct child once and end the keeper. Leave `CleanupIncomplete` with `Unknown` and its run result unchanged. |
  | Empty group proven normally | Preserve the existing success or later settlement path |

  `Group::end` currently returns `()`. On Unix `UnixGroup::end` tracks
  whether the signal succeeded, separately needed by `discount_early_list`.
  Test the signal condition of PX79 **independently** of group emptiness.

  | Group call under confirmed ownership | Eligible for the signal condition only |
  | --- | --- |
  | Success on Linux | Yes |
  | Success on macOS | Yes, but a live member was reached. Require an independent recheck before release. |
  | macOS `EPERM` | Yes. Clears no outstanding recheck or survivor evidence. |
  | Linux `EPERM`, any other failure, unknown result, skipped signal, Windows job | No |

  Never query or signal a released id. No post-collection group probe.
  Windows jobs, panes, detached processes, stream draining and the
  delivery of pending lines keep their own contracts.
- [ ] In `process/group/tests.rs` and the table tests, provide an access
  refusal, a restricted Linux mount with a visible same-user PID 1,
  malformed output, a listing missing the known child, a positive
  survivor and two clean observations. Require distinct internal outcomes
  for lost visibility and inconsistent evidence, with the same public
  `Unknown` for both uncertain answers. An unreadable individual record
  or an ambiguous failure alone cannot establish restricted access.
  Include a known-denied macOS `/bin/ps` start, missing procfs, a
  restricted mount with PID 1 hidden and a restricted mount with PID 1
  visible. Preserve the existing group exemptions. Distinguish unreadable
  mount metadata from a positively identified restriction. Keep a
  malformed list, a missing expected child and the deliberately closed
  `GatedGroup` test gate ineligible.
- [ ] Run `cargo test --locked -p avandar-tui-tasks --all-features -- process::group`.
  See the classification fail before changing it.
- [ ] In `process/group/mod.rs`, keep the public status separate from a
  private reason for an unclear answer. For example, replace the unit
  variant by `Left::Unclear(ListEvidence)` with these two cases, adapting
  the fake and all matches including those on Windows.

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListEvidence {
    Unavailable,
    Inconsistent,
}
```

  Keep the type as visible as its private consumers. In `group/unix.rs`
  and `group/table.rs` classify access failures before discarding their
  cause. Only confirmed lack of access to the list qualifies. Preserve
  survivor information even when part of the listing cannot be read.
  Windows query failures remain ineligible. Return a private signal outcome
  from `Group::end` and propagate it through `UnixGroup`, `JobGroup`,
  `FakeGroup`, `GatedGroup` and `SlowSecondAnswer`. Classify the actual
  `kill_process_group` result before losing its error. Keep the skipped
  init guard. Do not use the eligibility flag for `has_reached_somebody`.

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalOutcome {
    Sent,
    MacPermissionDenied,
    Ineligible,
}
```

  Map only `Err(Errno::PERM)` on macOS to `MacPermissionDenied`. Keep
  platform-specific construction behind the existing target checks and
  exercise the decision with a platform argument in the table tests.
  Record eligibility only with confirmed ownership at the time of that
  call. A later observation cannot qualify an earlier uncertain call.
  A signal result alone never proves an empty group.
- [ ] Repeat the group tests. Commit the classification and tests
  together after the existing process suite also passes.

### Task 2. Bound abandoned runs without ending a caller's retry

- [ ] Extend `process/fake.rs` with a script for an ended, owned child,
  a successful group signal and persistent unavailable-list responses.
  Record a trace per run. Count live keepers with a test-owned guard that
  decrements on thread exit. Notify a waiting test on entry, collection
  and exit. Use a condition variable or channels with a failure deadline,
  and deterministic budget advancement where the fake supports it.
- [ ] Add Unix tests in the keeper tests and `process/tests.rs`. Include
  `abandoned_runs_collect_once_when_listing_is_unavailable`. For 128
  successive runs wait for the incomplete result, assert the recorded run
  and `Unknown`, explicitly drop the handle, then observe keeper exit.
  Verify the child was collected exactly once, the last operation was
  collection, the number of live keepers returns to baseline each time
  and no child is outstanding. Also start a bounded group of runs before
  dropping them together and use the same counters after all exits.
  Use only counters belonging to this fixture, never a process-wide
  thread count in a parallel test.
- [ ] In `a_live_owner_or_conflicting_evidence_keeps_retries`, fence
  another scan after the spent budget **before** drop. Assert zero
  collections and retry with `kill` after restoring visibility. Require
  ordinary settlement. Check the same guard for a live child, an unknown
  child, drop before deadline, a missing signal, a survivor followed by
  denied access, and an inconsistent listing followed by denied access.
  For `macos_signal_requires_an_independent_recheck` script a macOS
  success followed by an unavailable list, then `EPERM` and another
  unavailable list. Forbid collection until independent observations
  resolve the prior evidence. In a separate case with no contrary
  evidence, a lone ended child, macOS `EPERM` and denied access qualify.
  Run the platform decision table with fakes on both Unix systems.
  Release each negative fixture to normal cleanup. Inject loss just before
  the signal and before final collection. Require the lost path and no
  operation on the released id.
- [ ] Run all three named keeper tests with
  `cargo test --locked -p avandar-tui-tasks --all-features -- process`.
  Require the new exit check to fail for the intended reason. Make failure
  teardown release every gate and reap the test children.
- [ ] In `process/board.rs`, record the last owner's explicit relinquishment
  and the spent cleanup budget separately. Follow the drop and completion
  paths in `process/mod.rs`, `process/run.rs` and the async adapter.
  Publish relinquishment from `Process::drop`. Both `run_process` and
  `Driver::run` own a `Process` which drops on return. `Board::close`
  also runs **before** a blocking run and `Decision::abandon` only
  suppresses the extra drain. Neither releases ownership. `EndSlowly`
  also covers an incomplete run between retries, draining and settlement.
  Distinguish a spent `Step::Incomplete` budget from an active retry.
  A drop during active cleanup must finish its bounded wait before
  enabling the exception. Wake `has_new_order` even if the order was
  already `EndSlowly`. Include the ownership change in the wait predicate
  so the wake is observed exactly once without busy looping.
- [ ] In `process/keeper.rs` apply the following decision to a consistent
  snapshot after the normal lost and proven-empty paths. Express child
  and list evidence as enums. The ordinary retry interval stays separate.

```rust
fn may_release_after_abandonment(state: &CleanupEvidence) -> bool {
    state.is_abandoned
        && state.is_budget_spent
        && matches!(state.signal, SignalOutcome::Sent | SignalOutcome::MacPermissionDenied)
        && !state.needs_macos_recheck
        && state.has_ended_owned_child
        && state.is_unix_list_unavailable
        && !state.has_unresolved_survivor
        && !state.has_inconsistent_evidence
}
```

  Derive this private view from actual observations. Keep unresolved
  contrary evidence until positive observations clear it. Check ownership
  immediately before collecting. End on loss. On successful direct
  collection clear `Board`'s `child_id` and exit the keeper without using the
  success transition (`record_gone`), settling the group or replacing
  the run's outcome. Treat a failed collection according to the landed
  ownership rules. No thread besides the keeper touches the child.
- [ ] Exercise the blocking helper's implicit relinquishment on return,
  async finish and abandoned async runs. Confirm a live handle can still
  retry and that pool saturation cannot delay supervision. Repeat the new
  regressions, the existing dropped-owner, lost-child, survivor and normal
  cleanup tests and the full tasks suite. Commit the behavior and tests.

### Task 3. Verify the integrated contract

- [ ] In `docs/tasks.md`, `process/mod.rs`, `process/error.rs` and
  `process/run.rs` explain the direct-child exception and the uncertainty
  left about descendants. Update the keeper's module comment and the
  async `finish` docs. Replace the blanket lifetime statement about
  restricted systems in both the guide and the module. In
  the process section of `docs/architecture.md` describe the keeper's
  separate exit paths. Leave shared specs in place through acceptance.
- [ ] Run the following sequentially. Reserve the Linux volume before the
  container run. Require the lister test on Linux, keeper tests on both
  Unix systems, and the async test and process fixtures on all three.
  Cross-linting is local. Use the Windows CI job for runtime evidence
  and the hosted macOS job for both other-user cases.

```sh
cargo test --locked -p avandar-tui-tasks --features process
cargo test --locked -p avandar-tui-tasks --features tokio
cargo test --locked -p avandar-tui-tasks --all-features
cargo test --locked -p avandar-tui-kit --features process,tokio
cargo +1.88.0 test --locked -p avandar-tui-tasks --all-features
just linux cargo test --locked -p avandar-tui-tasks --all-features
just check
just lint-targets
./scripts/ci/check-features.sh
git diff --check
```

- [ ] Use an isolated Linux test environment for the restricted-list case
  with a non-root caller in a disposable PID and mount namespace.
  Repeat short-lived children with ordinary visibility and with hidden
  other users, including a same-user PID 1. The standard Linux runner
  uses an init process and ordinary procfs. Use a separate container
  with its own procfs for this comparison. Start the non-root test
  executable as PID 1 with `exec` after preparing that private mount.
  Verify its effective UID, PID 1 ownership and actual mount flags in
  the fixture. Use a batch of short-lived children with discarded
  streams. Wait for explicit keeper-exit events with a failure deadline.
  Compare the number of task threads and uncollected children with the
  fixture's idle baseline. Ordinary visibility must give normal results,
  and restricted visibility must preserve `Unknown` with the child's
  successful result inside the error, without retaining the child.
  Record child collection and keeper exits using the fixture, the run's
  outcome and the number retained after each batch. Do not change the
  host's process visibility. Keep fake and real evidence separate.
  Require the Windows job tests to stay green, with no new early exit.
- [ ] Delete this plan only. Record evidence for ATK-34, ATK-39 and
  ATK-40 before clearing either gate.

```sh
git rm docs/plans/m6-tasks-reaping.md
git add docs/tasks.md docs/architecture.md crates/avandar-tui-tasks
git commit -m "docs(tasks): describe collection after abandonment"
```
