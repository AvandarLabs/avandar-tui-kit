---
id: ATK-25
title: Make the Orca signal tests fail fast when run.sh stops early
status: done
priority: medium
assignee: jpsyx
labels: [bug, testing]
estimate: 2
project: PROJ-1
milestone: MS-3
cycle:
parent:
github:
blocked_by: []
created: 2026-12-31
updated: 2027-01-01
---

# ATK-25: Make the Orca signal tests fail fast when run.sh stops early

## Description

Found while building slice `m3-lab-files`. When `run.sh` stops before calling Orca, `startHeldRun` in `rig/orca/test/signals.test.mjs` never returns from reading the `started` FIFO, Node stays alive and `ci.yml` sets no timeout. To reproduce, copy the tree without the root `Cargo.toml` and run the signal tests. One remedy: when the child closes, open and close `started` with `r+`.

## Acceptance criteria

- [x] The broken copy exits non-zero within seconds, and the intact copy passes all four tests.

## Notes

### Pointers (as of 2026-12-31)

- `rig/orca/test/signals.test.mjs`; `rig/checks/tests/orca_runner_cli/node_suite.rs` runs it under `cargo test`. The files reach `main` when `m3-lab-files` lands.

### Log

- 2026-12-31 created.
- 2026-12-31 raised to medium: an invalid lab file in `rig/xterm/src/labs` also hangs the tests. Best fixed before slice `m3-term-guard`.
- 2026-12-31 recommended before slice `m3-term-guard`.
- 2026-12-31 taken into slice `m3-term-guard`.
- 2027-01-01 landed with slice `m3-term-guard` on main at d5502fd.
