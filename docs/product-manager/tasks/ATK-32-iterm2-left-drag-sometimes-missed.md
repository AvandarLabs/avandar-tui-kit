---
id: ATK-32
title: Find why the iTerm2 probe sometimes misses the left drag
status: backlog
priority: medium
assignee: jpsyx
labels: [bug, testing]
estimate: 3
project: PROJ-1
milestone: MS-3
cycle:
parent:
github:
blocked_by: []
created: 2026-12-31
updated: 2026-12-31
---

# ATK-32: Find why the iTerm2 probe sometimes misses the left drag

## Description

Found while building slice `m3-lab-files`. In one of four plain (no tmux) iTerm2 runs of the capability probe in the virtual machine, mode `direct` reported no `left_drag down:left@(12,6)` or `left_drag up:left@(18,6)`, while `drag:left` was reported and `left_click` was correct. Three further runs passed. The cause is not established. The project rule is no flaky tests.

## Acceptance criteria

- [ ] The cause is found, and at least 20 consecutive plain iTerm2 probe runs pass.
- [ ] At least 20 consecutive complete full tmux VM probes pass, each with the press, the motion with the left button down and the release at the expected cells in one step.

## Notes

### Pointers (as of 2026-12-31)

- `rig/iterm2`: `build_drag_tokens` and `assert_iterm2_pointer_results`.

### Log

- 2026-12-31 created.
- 2026-12-31 must be fixed before slice `m3-term-labs` starts.
- 2026-12-31 assigned to slice `m3-term-input`, to be fixed before the terminal labs.
- 2027-01-01 one of 44 full tmux VM runs at `100661e` recorded the drag from (7,7) to (12,7) instead of (12,6) to (18,6). A common cause with the plain case is not established.
- 2027-01-01 no longer has to close before the terminal labs. The input slice traces both drag paths, lands a check that requires press, held motion and release in order, and repairs every demonstrated cause before its 20 plain and 20 full tmux runs. Stays open with the terminal input owner, then the roadmap, due before the earlier of roadmap acceptance or any first release. This replaces the earlier timing entries.
