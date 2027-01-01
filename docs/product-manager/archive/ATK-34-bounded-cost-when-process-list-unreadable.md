---
id: ATK-34
title: Bound the cost of a run where the process list cannot be read
status: done
priority: medium
assignee: jpsyx
labels: [bug]
estimate: 3
project: PROJ-1
milestone: MS-6
cycle:
parent:
github:
blocked_by: []
created: 2026-12-31
updated: 2027-01-01
---

# ATK-34: Bound the cost of a run where the process list cannot be read

## Description

Found while building slice `m6-tasks-process` of `avandar-tui-tasks`. Where the process list cannot be read (Linux with `/proc` mounted `hidepid=2`, or a macOS sandbox that may not start `/bin/ps`), every successful run takes the whole cleanup budget and returns `CleanupIncomplete` with `Unknown`, as the spec asks. The keeper never gets an answer, so the child is never collected and the thread never ends: one thread and one ended child per run until the app exits.

In a Linux container as a non-root user, 10 runs of `true` leave 1 thread and no ended children with a normal `/proc`, and 11 threads and 10 ended children with `hidepid=2`.

The same happens on Linux when PID 1 belongs to the app's own user and `/proc` hides other users (`hidepid=invisible` or `ptraceable`). Once the slice's repair lands, such runs end `CleanupIncomplete` with `Unknown` instead of reporting success, so they also keep a thread and an ended child each.

No app uses `Process` yet. This must land before the crate is published or slice `m13-brain-background` starts, whichever is first.

Two remedies were considered: tell "the list could not be read" apart from "the list shows something odd", and for a run that was let go collect the child and end the keeper with the result still `Unknown`. Or ask `kill(-group, 0)` after collection, where `ESRCH` means nobody is left. Both give up the child id, which the spec's decision table rejects as the normal path, so the spec needs a decision first.

## Acceptance criteria

- [x] Many runs with a fake whose `who_is_left` is always `Unclear` and whose child has ended, each dropped after its error, leave a bounded number of live keepers, and their children are collected.
- [x] Before the repair changes the code: an automatic Linux test fails if the process lister (`list_processes` in `crates/avandar-tui-tasks/src/process/group/unix.rs`) gives a list although `/proc` may hide other users and the first process belongs to the app's own user. Today the suite stays green if `has_every_user` gives a wrong yes.

## Notes

### Pointers (as of 2026-12-31)

- `crates/avandar-tui-tasks/src/process/keeper.rs` (`keep`) and `src/process/group/unix.rs` (`who_is_left`, `list_processes`). The files reach `main` when `m6-tasks-process` lands.

### Log

- 2026-12-31 created.
- 2027-01-01 placed in the next milestone; added the lister test as a first step.
- 2027-01-01 done: delivered by slice `m6-tasks-reaping` (38e2ced).
