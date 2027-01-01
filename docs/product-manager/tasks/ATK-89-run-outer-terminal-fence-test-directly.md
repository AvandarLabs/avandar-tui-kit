---
id: ATK-89
title: "Let the outer terminal fence test file run directly, or drop its main block"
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

# ATK-89: Let the outer terminal fence test file run directly, or drop its main block

## Description

`rig/iterm2/tests/test_outer_terminal_fence_unit/test_outer_terminal_fence_unit.py` keeps a `__main__` block that raises `ImportError` when the file is run directly. The documented commands work. Introduced by slice `m3-term-input`.

## Acceptance criteria

- [ ] Running the file directly either runs its tests or the block is gone.

## Notes

### Pointers (as of 2027-01-01)

- The suite lives under `rig/iterm2/tests/`.

### Log

- 2027-01-01 created from the final check of slice `m3-term-input`.
