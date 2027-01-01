---
id: ATK-90
title: "Remove the temporary directory each iTerm2 Python suite run leaves behind"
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
created: 2027-01-01
updated: 2027-01-01
---

# ATK-90: Remove the temporary directory each iTerm2 Python suite run leaves behind

## Description

Each run of the iTerm2 Python suite leaves one empty `tuikit-iterm2-*` directory in the temporary directory.

## Acceptance criteria

- [ ] A suite run leaves no new `tuikit-iterm2-*` directory behind.

## Notes

### Pointers (as of 2027-01-01)

- The suite lives under `rig/iterm2/tests/`.

### Log

- 2027-01-01 created from the final check of slice `m3-term-input`.
