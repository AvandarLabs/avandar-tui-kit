---
id: ATK-26
title: Reject lab file names that cannot name a log directory
status: cancelled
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
created: 2026-12-31
updated: 2026-12-31
---

# ATK-26: Reject lab file names that cannot name a log directory

## Description

Found while building slice `m3-lab-files`. A lab file's name becomes a log directory name without a check. A file named `...mjs` loads as `..`, and the runner then removes `report.json` one directory above the chosen log directory.

## Acceptance criteria

- [ ] An empty stem, `.`, `..` and a stem that starts like an option are rejected before any log operation, a report in the parent directory survives, and names with underscores and hyphens still load.

## Notes

### Pointers (as of 2026-12-31)

- `rig/xterm/src/lab_registry.mjs` (`readLabFile`, `loadLabs`) and `rig/xterm/src/run_labs.mjs` (`runLab`). The files reach `main` when `m3-lab-files` lands.

### Log

- 2026-12-31 created.
- 2026-12-31 closed as not planned: it needs an unusual file name committed to a trusted checkout, which is already code the runner imports.
