---
id: ATK-72
title: "rig: Orca probe runs under tmux sometimes exit without recording a status"
status: backlog
priority: medium
assignee: jpsyx
labels: [bug]
estimate: 3
project: PROJ-1
milestone: MS-3
cycle:
parent:
github:
blocked_by: []
created: 2027-01-01
updated: 2027-01-01
---

# ATK-72: rig: Orca probe runs under tmux sometimes exit without recording a status

## Description

Found while building slice `m3-term-guard`. Six loaded Orca capability probe runs under tmux ended with "exited without recording an exit status", cause unknown. One recurrence would abort the ATK-30 proof series, so this lands before or with that work.

## Acceptance criteria

- [ ] The cause is found, and a deterministic regression fails before the fix.

## Notes

### Pointers (as of 2027-01-01)

- The Orca runner under `rig/orca`. The paths reach `main` when `m3-term-guard` lands.

### Log

- 2027-01-01 created.
- 2027-01-01 cause not found, stays open. In all six earlier failures the terminal's shell ran a damaged command line, so the program never started. The 1024-byte line limit is ruled out. The runner now records diagnostics (`4312f9e`, `5b9dd01`), and 200 loaded runs at `cee2c0d` passed, which does not show a fix. Details and the next step: [what is known](../../tmux-color-answers.md).
- 2027-01-01 no longer blocks the start of the ATK-30 proof series, which requires evidence that each counted run started and recorded its own status. Stays open with the terminal input owner, due before the earlier of roadmap acceptance or the first release. This replaces the ordering in the description.
