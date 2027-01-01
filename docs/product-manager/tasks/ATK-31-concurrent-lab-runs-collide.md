---
id: ATK-31
title: Stop two lab runs in one target directory from colliding
status: backlog
priority: low
assignee: jpsyx
labels: [bug, testing]
estimate: 2
project: PROJ-1
milestone:
cycle:
parent:
github:
blocked_by: []
created: 2026-12-31
updated: 2026-12-31
---

# ATK-31: Stop two lab runs in one target directory from colliding

## Description

Found while building slice `m3-lab-files`. Each lab run's `cargo build` replaces the program file that another run is about to start. Seen once with two runs at the same time. CI and the documented commands run one after another.

## Acceptance criteria

- [ ] Two concurrent runs of the same lab both pass, or the second fails with a clear message.

## Notes

### Pointers (as of 2026-12-31)

- `rig/xterm/src/run_labs.mjs` and the harness that builds each lab.

### Log

- 2026-12-31 created.
