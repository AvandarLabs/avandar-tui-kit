---
id: ATK-69
title: "avandar-tui-term: each Windows guard gives back the console input mode it found"
status: backlog
priority: medium
assignee: jpsyx
labels: [bug]
estimate: 3
project: PROJ-1
milestone: MS-3
cycle:
parent:
github:
blocked_by: []
created: 2027-01-01
updated: 2027-01-01
---

# ATK-69: Each Windows guard gives back the console input mode it found

## Description

Found while reviewing slice `m3-term-guard`. Due before the crate is first published.

## Acceptance criteria

- [ ] Each guard gives back the console input mode it found, also in a late retry, without forcing echo and line input on a caller that is already in raw mode.
- [ ] A test on a Windows runner holds two guards (mouse with raw mode, then mouse only) and compares the mode.

## Notes

### Pointers (as of 2027-01-01)

- `crates/avandar-tui-term`, the Windows screen and guard code. It reaches `main` when `m3-term-guard` lands.

### Log

- 2027-01-01 created.
