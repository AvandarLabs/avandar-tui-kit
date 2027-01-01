---
id: ATK-39
title: "avandar-tui-tasks: no test fails if an abandoned async run waits for an open stream again"
status: done
priority: low
assignee: jpsyx
labels: [tech-debt, tests]
estimate: 2
project: PROJ-1
milestone: MS-6
cycle:
parent:
github:
blocked_by: []
created: 2027-01-01
updated: 2027-01-01
---

# ATK-39: avandar-tui-tasks: no test fails if an abandoned async run waits for an open stream again

## Description

Found while building slice `m6-tasks-process`. Behavior is right today: if it broke, a dropped run would take at most one second longer. Passing `false` instead of `true` to `drive` in `Driver::run` leaves the whole crate suite passing on macOS and Linux.

## Acceptance criteria

- [x] An automatic test fails in that case. It counts looks as `count_looks_of_a_cancelled_run` in `src/process/tests.rs` does, without measuring time.

## Notes

### Pointers (as of 2027-01-01)

- `crates/avandar-tui-tasks/src/asynchronous/process.rs`, `Driver::run`. The files reach `main` when `m6-tasks-process` lands.

### Log

- 2027-01-01 created.
- 2027-01-01 taken into slice `m6-tasks-reaping`.
- 2027-01-01 done: delivered by slice `m6-tasks-reaping` (38e2ced).
