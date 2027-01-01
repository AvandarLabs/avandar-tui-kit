---
id: ATK-50
title: "avandar-tui-pty: The pane error text rules are not fully tested"
status: backlog
priority: medium
assignee: jpsyx
labels: [tech-debt, tests]
estimate: 2
project: PROJ-1
milestone: MS-7
cycle:
parent:
github:
blocked_by: []
created: 2027-01-01
updated: 2027-01-01
---

# ATK-50: The pane error text rules are not fully tested

## Description

Found while reviewing slice `m7-pty-encoding`. Paths are under `crates/avandar-tui-pty/src/`.

Where: `error.rs`; spec `docs/specs/avandar-tui-pty.md`. The test the spec asks for is missing. `Debug` of a `PtyError` prints the whole message of a custom `io::Error` source, which `Display` leaves out. No current path puts app or child data in a source.


Remedy: `Debug` shows the source's kind and raw OS number, the real error stays reachable through `Error::source`, and marker tests cover every variant. Land before `m7-pty-pane` builds errors from external failures.

## Acceptance criteria

- [ ] Marker absent from Display and Debug for all six source variants and for the rejected-script path.

## Notes

### Pointers (as of 2027-01-01)

- The paths in the description reach `main` when `m7-pty-encoding` lands.

### Log

- 2027-01-01 created.
- 2027-01-01 placed in slice `m7-pty-pane`, before its Task 3.
