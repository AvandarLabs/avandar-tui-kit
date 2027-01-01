---
id: ATK-68
title: "rig: the Orca color gate accepts an incomplete color answer"
status: in-review
priority: medium
assignee: jpsyx
labels: [bug]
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

# ATK-68: rig: the Orca color gate accepts an incomplete color answer

## Description

Found while reviewing slice `m3-term-guard`. `rig/orca/labs/support/color_gate.mjs` accepts the `OSC 11` color prefix without a complete value or terminator. Shown with constructed input only. It must land with or before the ATK-30 work that precedes `m3-term-input`.

## Acceptance criteria

- [x] A table test covers split valid replies, both terminators, missing components, a prefix only, and a device reply without a color.

## Notes

### Pointers (as of 2027-01-01)

- The paths above reach `main` when `m3-term-guard` lands.

### Log

- 2027-01-01 created.
- 2027-01-01 fixed on the feature branch in `19c3371`, not yet landed. The gate requires a complete three-channel OSC 11 value ended by BEL or ST, plus the device reply. The tests "a valid color reply split at any byte passes the gate", "the gate asks again after <case>" and "a bad color value is queried again until a complete one arrives" in `rig/orca/test/terminal_session.test.mjs` failed before the fix and pass after it.
