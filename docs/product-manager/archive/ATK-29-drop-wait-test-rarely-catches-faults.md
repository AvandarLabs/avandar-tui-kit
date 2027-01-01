---
id: ATK-29
title: Make the drop-waits test catch a forgotten cancelled task every time
status: done
priority: low
assignee: jpsyx
labels: [testing]
estimate: 2
project: PROJ-1
milestone: MS-6
cycle:
parent:
github:
blocked_by: []
created: 2026-12-31
updated: 2027-01-01
---

# ATK-29: Make the drop-waits test catch a forgotten cancelled task every time

## Description

`a_drop_waits_for_all_work_that_notices` in `crates/avandar-tui-tasks/src/task.rs` caught a deliberately planted fault (forgetting work cancelled earlier) in only 14 of 300 runs. The production code is correct. Found while building slice `m6-tasks-core`.

## Acceptance criteria

- [x] With that fault planted the test fails on every run, without a sleep and without a production change.

## Notes

### Pointers (as of 2026-12-31)

- `crates/avandar-tui-tasks/src/task.rs`: make the earlier run end after the later one. The slice `m6-tasks-process` can take this in.

### Log

- 2026-12-31 created.
- 2026-12-31 taken into slice `m6-tasks-process` as a test-only change.
- 2027-01-01 done: delivered by slice `m6-tasks-process` (770d26e, ceb63df); 300 negative and 300 positive control runs.
