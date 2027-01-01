---
id: ATK-24
title: Bring two background task files within the 400-line limit, or align the spec
status: backlog
priority: low
assignee: jpsyx
labels: [tech-debt]
estimate: 1
project: PROJ-1
milestone:
cycle:
parent:
github:
blocked_by: []
created: 2026-12-31
updated: 2027-01-01
---

# ATK-24: Bring two background task files within the 400-line limit, or align the spec

## Description

`docs/specs/avandar-tui-tasks.md` says each file stays under 400 lines, while `docs/rules/rust.md` counts about 400 lines of production code. In `crates/avandar-tui-tasks`, `src/task.rs` is 409 lines (about 180 production) and `src/watch/mod.rs` 438 (about 230). Found while building slice `m6-tasks-core`.

## Acceptance criteria

- [ ] Either the tests move out so both files are under 400 lines, or the spec's wording matches `docs/rules/rust.md`.

## Notes

### Pointers (as of 2026-12-31)

- `crates/avandar-tui-tasks/src/task.rs`, `crates/avandar-tui-tasks/src/watch/mod.rs`.

### Log

- 2026-12-31 created.
- 2027-01-01 `src/process/decision.rs` is 740 lines and `src/process/group/table.rs` 404 (within the Rust rule on production lines, over the spec's 400); `src/task.rs` is 381.
- 2027-01-01 `process/mod.rs` is 404 lines against the 400 line guidance, mostly comments.
