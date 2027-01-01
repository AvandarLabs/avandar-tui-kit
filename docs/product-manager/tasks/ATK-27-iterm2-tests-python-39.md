---
id: ATK-27
title: Make the iTerm2 tests pass on Python 3.9 or raise the floor
status: backlog
priority: low
assignee: jpsyx
labels: [bug, testing]
estimate: 2
project: PROJ-1
milestone:
cycle:
parent:
github:
blocked_by: []
created: 2026-12-31
updated: 2026-12-31
---

# ATK-27: Make the iTerm2 tests pass on Python 3.9 or raise the floor

## Description

Found while building slice `m3-lab-files`. Five Python unit tests of the iTerm2 rig fail under Python 3.9.6, the floor the rig states, and pass on 3.15. They failed the same way before slice `m3-lab-files` (at `637aa7d`).

## Acceptance criteria

- [ ] The suite passes on 3.9, or the stated floor is raised to the version it needs.

## Notes

### Pointers (as of 2026-12-31)

- `rig/iterm2`; run the tests with `/usr/bin/python3` to get the failing names. The files reach `main` when `m3-lab-files` lands.

### Log

- 2026-12-31 created.
- 2026-12-31 correction: the fault is in `rig/iterm2/driver/agent_probe.py` (line 52) and `rig/iterm2/driver/vnc_input.py` (line 97), so real runs, not only tests, can fail on Python 3.9. No 3.9 floor is stated outside later plans.
