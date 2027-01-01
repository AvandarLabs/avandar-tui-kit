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
updated: 2026-12-31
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
