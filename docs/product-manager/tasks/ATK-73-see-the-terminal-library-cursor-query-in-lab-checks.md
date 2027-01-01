---
id: ATK-73
title: "rig: the lab checks cannot see a cursor query written by crossterm"
status: backlog
priority: low
assignee: jpsyx
labels: [tech-debt, tests]
estimate: 2
project: PROJ-1
milestone:
cycle:
parent:
github:
blocked_by: []
created: 2027-01-01
updated: 2027-01-01
---

# ATK-73: rig: the lab checks cannot see a cursor query written by crossterm

## Description

Found while building slice `m3-term-guard`. The `term_lab` checks for "no cursor query" read only the logged writer, so a query that crossterm writes itself passes them.

## Acceptance criteria

- [ ] A run in which crossterm queries the cursor fails.

## Notes

### Pointers (as of 2027-01-01)

- `rig/xterm/src/labs/term_lab`. The paths reach `main` when `m3-term-guard` lands.

### Log

- 2027-01-01 created.
