---
id: ATK-55
title: "avandar-tui-tasks: contradictory Linux process metadata counts as a restriction"
status: backlog
priority: low
assignee: jpsyx
labels: [bug]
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

# ATK-55: contradictory Linux process metadata counts as a restriction

## Description

Found while reviewing slice `m6-tasks-reaping`. A malformed group map, or a missing `/proc` while process records were read, is classed as a restriction, so it can allow the release of an abandoned run. Found with made-up inputs only, and no run reports success.

Inputs that show it, with `hidepid=invisible` and the app in the exempt group: a group map of `not a map` or `0 0`, or `/proc/1` and the mounts file both not found while the child's record was read. A missing mounts file with no process record read, an empty group map and a renumbering map must keep their present result. Fits the same change as ATK-53 and ATK-54.

## Acceptance criteria

- [ ] Contradictory metadata counts as inconsistent evidence and keeps the retries, with a test.

## Notes

### Pointers (as of 2027-01-01)

- `crates/avandar-tui-tasks/src/process/group/mount.rs`. The changes reach `main` when `m6-tasks-reaping` lands.

### Log

- 2027-01-01 created.
- 2027-01-01 stays a tracker task; added the inputs.
