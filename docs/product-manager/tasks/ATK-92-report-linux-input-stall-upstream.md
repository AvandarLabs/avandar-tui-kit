---
id: ATK-92
title: "Report the Linux waiting input stall to crossterm"
status: backlog
priority: low
assignee: jpsyx
labels: [chore]
estimate: 1
project: PROJ-1
milestone: MS-3
cycle:
parent:
github:
blocked_by: []
created: 2027-01-01
updated: 2027-01-01
---

# ATK-92: Report the Linux waiting input stall to crossterm

## Description

The toolkit reader works around the stall described in ATK-91. Code that calls crossterm 0.29 directly is still affected. Prepare a minimal report for the crossterm project. Posting it publishes outside this repository and needs the maintainer's approval first.

## Acceptance criteria

- [ ] A minimal reproducer and report are ready, and are posted only after approval.
- [ ] The workaround is removed once a verified upstream fix passes the same tests.

## Notes

### Pointers (as of 2027-01-01)

- ATK-91 and the input reader in `crates/avandar-tui-term`.

### Log

- 2027-01-01 created.
