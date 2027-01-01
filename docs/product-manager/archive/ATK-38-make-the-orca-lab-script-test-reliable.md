---
id: ATK-38
title: "rig: the Orca lab script test fails now and then on macOS"
status: done
priority: medium
assignee: jpsyx
labels: [bug, tests]
estimate: 2
project: PROJ-1
milestone: MS-3
cycle:
parent:
github:
blocked_by: []
created: 2027-01-01
updated: 2027-01-01
---

# ATK-38: The Orca lab script test fails now and then on macOS

## Description

`rig/orca/run.sh` sometimes exits 1 instead of 2 when a `printf` is interrupted in macOS bash 3.2: 7 of 5217 direct runs under load. One `cargo +1.88.0 test --workspace` run failed in `rig/checks/tests/orca_runner_tmux.rs`, and a second full run passed. A flaky test has to be fixed or deleted.

## Acceptance criteria

- [x] The script returns its intended exit status when a write is interrupted.
- [x] A loop of several thousand direct runs under load gives no exit status other than the intended one.

## Notes

### Pointers (as of 2027-01-01)

- `rig/orca/run.sh`: the script and its `printf` calls.
- `rig/checks/tests/orca_runner_tmux.rs`: the test that failed.

### Log

- 2027-01-01 created.
- 2027-01-01 taken into slice `m3-term-guard`.
- 2027-01-01 done: fixed in a7d7d6b with slice `m6-tasks-process`. Old script 14 wrong statuses in 4000 loaded runs, new script none. Not checked in a real Orca run.
