---
id: ATK-28
title: List the rig's prerequisites in the agent rule files
status: backlog
priority: low
assignee: jpsyx
labels: [docs]
estimate: 1
project: PROJ-1
milestone:
cycle:
parent:
github:
blocked_by: []
created: 2026-12-31
updated: 2026-12-31
---

# ATK-28: List the rig's prerequisites in the agent rule files

## Description

Found while building slice `m3-lab-files`. `CLAUDE.md` ("Build, test, lint") and `AGENTS.md` say a Rust toolchain is the only prerequisite, but the rig's tests also need Node 22 and Python 3, as `README.md` says.

## Acceptance criteria

- [ ] Both rule files state the same prerequisites as `README.md`.

## Notes

### Pointers (as of 2026-12-31)

- `CLAUDE.md`, `AGENTS.md`, `README.md`. The files reach `main` when `m3-lab-files` lands.

### Log

- 2026-12-31 created.
