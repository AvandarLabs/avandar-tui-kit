---
id: ATK-23
title: Let the Orca runner test pass when CARGO_TARGET_DIR is set
status: backlog
priority: low
assignee: jpsyx
labels: [bug]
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

# ATK-23: Let the Orca runner test pass when CARGO_TARGET_DIR is set

## Description

`mock_orca_supports_interactive_mode_custom_timeout_and_relative_target_dir` fails when `CARGO_TARGET_DIR` is set and the checkout has no `target/` directory. It failed the same way before slice `m2-publish-ready` (at `40c72186`). CI does not set the variable.

## Acceptance criteria

- [ ] The test passes with `CARGO_TARGET_DIR` set in a checkout that has no `target/` directory, and still passes without the variable.

## Notes

### Pointers (as of 2026-12-31)

- `rig/checks/tests/orca_runner_cli/mock_runs.rs`: the failing test.

### Log

- 2026-12-31 created.
