---
id: ATK-53
title: "avandar-tui-tasks: some runs still keep a thread and an ended child until the app exits"
status: backlog
priority: low
assignee: jpsyx
labels: [bug]
estimate: 3
project: PROJ-1
milestone:
cycle:
parent:
github:
blocked_by: []
created: 2027-01-01
updated: 2027-01-01
---

# ATK-53: some runs still keep a thread and an ended child until the app exits

## Description

Found while reviewing slice `m6-tasks-reaping`. On restricted Linux, a run where any process list showed a surviving or still dying descendant keeps its keeper and ended child until the app exits; only a slow-to-die descendant was measured. On macOS without a usable process list, runs whose child was alive when signaled stay kept too. Both are what the approved spec and plan require.

Seen on macOS with the process list refused and a 200 ms budget (10 runs each, head 1004052): a timeout, a drop, and a child that ended with a descendant still alive each left 10 ended children and 11 threads; a normal end left none. The cause is that evidence against release is never cleared (`process/evidence.rs`), which the spec asks for. This is one spec question with ATK-54.

A possible remedy is to count a successful signal only after the child has ended, which needs a spec change. A remedy that looks again has a risk: a seen descendant can become hidden under `hidepid=2` by running a setuid program.

## Acceptance criteria

- [ ] The spec says whether these cases may release, and the code and tests follow it.
- [ ] A test covers each of the three macOS cases with the result the spec gives.

## Notes

### Pointers (as of 2027-01-01)

- `crates/avandar-tui-tasks/src/process/group/`. The changes reach `main` when `m6-tasks-reaping` lands.

### Log

- 2027-01-01 created.
- 2027-01-01 stays a tracker task; added the reproduction and the remedy notes.
