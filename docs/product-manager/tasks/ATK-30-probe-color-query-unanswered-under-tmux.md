---
id: ATK-30
title: Find why the capability probe sometimes gets no color answer under tmux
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
updated: 2027-01-01
---

# ATK-30: Find why the capability probe sometimes gets no color answer under tmux

## Description

Found while building slice `m3-lab-files`. In live Orca under tmux, a background color query went unanswered when several terminals started at once: 2 of 16 runs at `637aa7d`, 2 of 20 with slice `m3-lab-files`, and 0 of 6 in full tmux runs alone. Once in iTerm2 under full tmux, a palette query got no answer through tmux and one rerun passed. The cause is not established, and the two may not share one. The project rule is no flaky tests.

## Acceptance criteria

- [ ] The cause is found, and at least 20 repeated probe runs under tmux in Orca with parallel load, and in iTerm2 full tmux, all get answers.

## Notes

### Pointers (as of 2026-12-31)

- The probe drivers under `rig/`, and the iTerm2 guest script.

### Log

- 2026-12-31 created.
- 2026-12-31 must be fixed before slice `m3-term-input` starts.
- 2026-12-31 fixed in slice `m3-term-guard`, before input work.
- 2027-01-01 stays open after `m3-term-guard`: neither failure cause is shown well enough. It must close before `m3-term-input` starts, with both failures reproduced by tests and repaired, then 20 of 20 Orca and 20 of 20 iTerm2 full tmux probes with replies.
