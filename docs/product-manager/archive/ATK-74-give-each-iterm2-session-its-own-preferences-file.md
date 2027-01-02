---
id: ATK-74
title: "rig: the iTerm2 preferences file is reused under one name per session"
status: done
priority: low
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

# ATK-74: rig: the iTerm2 preferences file is reused under one name per session

## Description

Found while building slice `m3-term-guard`. `rig/iterm2` rewrites the preferences config under one name per session, so a matrix or clipboard run may read a stale value. Inferred from the code, not observed.

## Acceptance criteria

- [x] Consecutive sessions with different settings each see their own.

## Notes

### Pointers (as of 2027-01-01)

- `rig/iterm2`. The paths reach `main` when `m3-term-guard` lands.

### Log

- 2027-01-01 created.
- 2027-01-01 fixed in slice `m3-term-input`: each launch writes its own preferences file.
- 2027-01-01 proved in iTerm2 with `just iterm2 term_lab clipboard`. One run kept two preferences files, with clipboard access off and on. `clipboard-not-allowed` left the guest clipboard untouched, then `clipboard-allowed` delivered the exact text.
