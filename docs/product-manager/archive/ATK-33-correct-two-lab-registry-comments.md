---
id: ATK-33
title: Correct two comments in the lab registry that overstate the code
status: done
priority: low
assignee: jpsyx
labels: [docs]
estimate: 1
project: PROJ-1
milestone: MS-3
cycle:
parent:
github:
blocked_by: []
created: 2026-12-31
updated: 2027-01-01
---

# ATK-33: Correct two comments in the lab registry that overstate the code

## Description

Two comments added by slice `m3-lab-files` overstate what the code does. No behavior depends on them. Above `checkCiConfigurations` in `rig/xterm/src/lab_registry.mjs`, a configuration no CI job can run is said to be dropped "without a word", but `run_labs.mjs` logs a `skipped` line: the true point is that nothing fails. On `createLabDescription` in `rig/xterm/src/describe_lab.mjs`, the Orca and iTerm2 drivers are said to build from it, but both pass `--cargo-args`, which uses `buildCargoExampleArgs`.

## Acceptance criteria

- [x] Both comments describe what the code does.

## Notes

### Pointers (as of 2026-12-31)

- The two files above. The fix for ATK-25 is a convenient place.

### Log

- 2026-12-31 created.
- 2026-12-31 taken into slice `m3-term-guard`.
- 2027-01-01 landed with slice `m3-term-guard` on main at d5502fd.
