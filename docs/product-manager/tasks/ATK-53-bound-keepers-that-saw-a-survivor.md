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

## Acceptance criteria

- [ ] The spec says whether these cases may release, and the code and tests follow it.

## Notes

### Pointers (as of 2027-01-01)

- `crates/avandar-tui-tasks/src/process/group/`. The changes reach `main` when `m6-tasks-reaping` lands.

### Log

- 2027-01-01 created.
