---
id: ATK-75
title: "rig: the harness waits for the outer paste mode only under tmux 3.3"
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

# ATK-75: rig: the harness waits for the outer paste mode only under tmux 3.3

## Description

Found while building slice `m3-term-guard`. CI runs tmux 3.3a and 3.8. Versions 3.4 to 3.7 are not measured.

## Acceptance criteria

- [ ] Versions 3.4 to 3.7 are measured, and the harness waits wherever the outer mode follows the pane.

## Notes

### Pointers (as of 2027-01-01)

- The tmux waits in the lab harness. The paths reach `main` when `m3-term-guard` lands.

### Log

- 2027-01-01 created.
