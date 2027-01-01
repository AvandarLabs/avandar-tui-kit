---
id: ATK-65
title: "avandar-tui-term: a panic of an old guard owner can restore a newer guard"
status: backlog
priority: medium
assignee: jpsyx
labels: [bug]
estimate: 3
project: PROJ-1
milestone:
cycle:
parent:
github:
blocked_by: []
created: 2027-01-01
updated: 2027-01-01
---

# ATK-65: avandar-tui-term: a panic of an old guard owner can restore a newer guard

## Description

Found while reviewing slice `m3-term-guard`. `crates/avandar-tui-term/src/panic/response.rs` reads the owner separately from `guard/active.rs`. In a narrow handover window, where one guard was restored and another entered between the decision and the lock, the new holder loses its screen and modes. Shown with a synchronization barrier; distinct from the documented busy-lock fallback.

## Acceptance criteria

- [ ] The decision is tied to a session and ownership generation and checked again when the session is taken, with no ownership lock held across app writes.
- [ ] Barrier tests for replacement and claim changes keep the new guard active.

## Notes

### Pointers (as of 2027-01-01)

- The paths above reach `main` when `m3-term-guard` lands.

### Log

- 2027-01-01 created.
