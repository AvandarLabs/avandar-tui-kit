# `m6-tasks-reaping` Implementation Plan

**Goal:** Bound the number of keepers and ended children retained after
abandoned Unix runs whose process list cannot be read (ATK-34). Also
protect async abandonment (ATK-39) and correct the output flag comment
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
in [the roadmap](../specs/roadmap.md), decision PX69.

## Before you start

**Wait for `m6-tasks-process` on main.** This plan amends its landed spec
and implementation. It gates `m13-brain-background` and `m2-first-release`
even if publishing is authorized early. Other tasks adoptions need only the
original process slice.

Run the [toolkit checks](README.md#toolkit-checks). Use a checkout with
the landed process fixture. Paths below starting at `process/` are under
`crates/avandar-tui-tasks/src/`.

```sh
test ! -e docs/plans/m6-tasks-process.md || exit 1
git grep -nE 'who_is_left|fn keep\(|EndSlowly|record_gone|CleanupIncomplete' -- crates/avandar-tui-tasks/src
cargo test --locked -p avandar-tui-tasks --all-features
```

Confirm the keeper, group trait, fake, live-owner retry and drop paths
and the real descendant tests. Match the private names below to the
landed files. Reconcile any change to ownership, signals or collection
before proceeding. Keep the synchronous and asynchronous supervision,
deadlines and runtime rules that landed. A test filter for this crate
goes **after** `--` so the fixture is built.

### Task 0. Test the landed paths before changing any production code

- [ ] **ATK-34 first.** In the Linux tests of `process/group/unix.rs`,
  call the actual `list_processes` with a process table that may hide other
  users and a visible PID 1 owned by the caller. Use the landed test
  fixtures if possible. Otherwise substitute only external reads under
  `#[cfg(test)]`. Feed the Linux reader mount information, ownership,
  directory entries and process records from a per-test fixture. Keep
  the real parser, `has_every_user`, lister control flow and return value.
  No change to production logic, host mounts or process-wide globals.

  Use a non-root UID for both the reader and PID 1. Include a second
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
  Hold an output stream open independently, synchronize on driver entry,
  then abandon the owner. Compare the number of looks with the no-extra-drain
  path under the same fake clock and schedule. Keep an owned control that
  takes the drain path. If the counter is private to the synchronous
  tests, extract that test-only helper for reuse. Assert the exact
  recorded number of looks in both controls and the async case on all
  platforms. No elapsed-time assertions or sleeps.

```sh
cargo test --locked -p avandar-tui-tasks --all-features -- abandoned_async_run_skips_extra_stream_wait
```

  Verify it passes on the landed behavior and fails in a disposable copy
  with `Driver::run` passing `false` in place of `true` to `drive`. A direct
  call to `drive` would bypass the regression. Commit the two automatic
  tests before making the behavioral change. Do not commit either mutation.

### Task 1. Amend the spec and distinguish the evidence

- [ ] For ATK-40 (PX72), in the landed tasks spec's `ProcessOutput` code
  block replace only the first sentence above `has_stream_left_open`.
  Keep the second sentence exactly. Verify this hunk against the public
  field docs and the after-step-5 paragraph.

```rust
/// Something that left the child's group still held an output stream when the run stopped waiting for it.
/// That stream is marked truncated too.
pub has_stream_left_open: bool,
```

- [ ] In `docs/specs/avandar-tui-tasks.md`, update Process life (evidence,
  spent budget and dropping), the keeper test matrix and the process-table
  decision. Keep the ordinary two consistent observations before successful
  collection. Add the following exceptional transition.

  | Condition | Action |
  | --- | --- |
  | A caller can still retry, even after a budget expired | Keep ownership and the current retry behavior |
  | Dropped or otherwise relinquished, but the budget remains | Continue bounded cleanup |
  | Child alive or uncertain, a known survivor, an inconsistent listing or unconfirmed signaling | Keep retrying. An unreadable list cannot clear earlier contrary evidence. |
  | Lost child | Stop without collection or further signals |
  | Unix only, explicitly abandoned, budget spent, group signaled while owned, direct child confirmed ended and still owned, only missing evidence is an unavailable or restricted list | Collect the direct child once and end the keeper. Leave `CleanupIncomplete` with `Unknown` and its run result unchanged. |
  | Empty group proven normally | Preserve the existing success or later settlement path |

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
  Windows query failures remain ineligible. Record the signal attempt
  and its result while the id is owned. A signal result alone never proves
  an empty group.
- [ ] Repeat the group tests. Commit the classification, tests and spec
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
  Release each negative fixture to normal cleanup. Inject loss just before
  the signal and before final collection. Require the lost path and no
  operation on the released id.
- [ ] Run both named tests with
  `cargo test --locked -p avandar-tui-tasks --all-features -- process`.
  Require the new exit check to fail for the intended reason. Make failure
  teardown release every gate and reap the test children.
- [ ] In `process/board.rs`, record the last owner's explicit relinquishment
  and the spent cleanup budget separately. Follow the drop and completion
  paths in `process/mod.rs`, `process/run.rs` and the async adapter. A
  slower retry order, a pending delivery or a queued runtime task says
  nothing about whether a caller still owns the run. Wake the keeper on
  relinquishment. Keep one budget and the existing drop bound.
- [ ] In `process/keeper.rs` apply the following decision to a consistent
  snapshot after the normal lost and proven-empty paths. Express child
  and list evidence as enums. The ordinary retry interval stays separate.

```rust
fn may_release_after_abandonment(state: &CleanupEvidence) -> bool {
    state.is_abandoned
        && state.is_budget_spent
        && state.has_signaled_group
        && state.has_ended_owned_child
        && state.is_unix_list_unavailable
        && !state.has_unresolved_survivor
        && !state.has_inconsistent_evidence
}
```

  Derive this private view from actual observations. Keep unresolved
  contrary evidence until positive observations clear it. Check ownership
  immediately before collecting. End on loss. On successful direct
  collection clear the stored id and exit the keeper without using the
  success transition (`record_gone`), settling the group or replacing
  the run's outcome. Treat a failed collection according to the landed
  ownership rules. No thread besides the keeper touches the child.
- [ ] Exercise the blocking helper's implicit relinquishment on return,
  async finish and abandoned async runs. Confirm a live handle can still
  retry and that pool saturation cannot delay supervision. Repeat the two
  regressions, the existing dropped-owner, lost-child, survivor and normal
  cleanup tests and the full tasks suite. Commit the behavior and tests.

### Task 3. Verify the integrated contract

- [ ] In `docs/tasks.md` and the public process documentation explain the
  direct-child exception and the uncertainty left about descendants. In
  the process section of `docs/architecture.md` describe the keeper's
  separate exit paths. Leave shared specs in place through acceptance.
- [ ] Run the following sequentially. Reserve the Linux volume before the
  container run. Require the named tests on both Unix systems, the real
  process fixtures and existing platform checks on all three systems.

```sh
cargo test --locked -p avandar-tui-tasks --features process
cargo test --locked -p avandar-tui-tasks --all-features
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
  other users, including a same-user PID 1.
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
