---
id: ATK-67
title: "rig: restoring a large clipboard in the virtual machine exceeds the argument limit"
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

# ATK-67: rig: restoring a large clipboard in the virtual machine exceeds the argument limit

## Description

Found while reviewing slice `m3-term-guard`. `rig/iterm2/driver/tart_vm/__init__.py` passes base64 text as a command argument, and clipboard restores in `driver/labs/term_scenarios` and `driver/mouse_scenarios` are unbounded. A 1 MiB clipboard fails with `Errno 7`. Test rig only, on the guest's clipboard.

## Acceptance criteria

- [ ] The content is streamed, or written to a unique shared file that is removed after use.
- [ ] Alternating small and large UTF-8 contents work with a bounded command size.

## Notes

### Pointers (as of 2027-01-01)

- The paths above reach `main` when `m3-term-guard` lands.

### Log

- 2027-01-01 created.
