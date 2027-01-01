---
id: ATK-54
title: "avandar-tui-tasks: a setuid or setgid child hidden by hidepid keeps its keeper"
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

# ATK-54: a setuid or setgid child hidden by hidepid keeps its keeper

## Description

Found while reviewing slice `m6-tasks-reaping`. With `/proc` mounted `hidepid=2`, a setuid or setgid child is hidden from the app itself, so the list counts as inconsistent and the keeper stays. The behavior is the same before this slice. It needs a spec rule on what a restricted list may leave unsettled, and can share that decision with ATK-53.

This is one spec question with ATK-53: what a restricted list may leave unsettled. A limit to check: a program that changes its real user id, as `sudo` does, should answer the group signal with `EPERM` on Linux, which does not qualify for release.

## Acceptance criteria

- [ ] A spec rule covers the case, with a test.

## Notes

### Pointers (as of 2027-01-01)

- `crates/avandar-tui-tasks/src/process/group/`. The changes reach `main` when `m6-tasks-reaping` lands.

### Log

- 2027-01-01 created.
- 2027-01-01 stays a tracker task; decide with ATK-53.
