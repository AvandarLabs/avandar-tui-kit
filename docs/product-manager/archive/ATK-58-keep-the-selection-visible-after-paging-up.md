---
id: ATK-58
title: "avandar-tui-charts: next row can scroll while the selection stays off screen"
status: cancelled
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

# ATK-58: next row can scroll while the selection stays off screen

## Description

Found while reviewing slice `m5-charts-tables`. On the last row after paging up, `NextRow` scrolls one line while the selection stays off screen. This follows the spec wording.

## Acceptance criteria

- [ ] The spec and code keep the selection in view after `NextRow`.

## Notes

### Pointers (as of 2027-01-01)

- `crates/avandar-tui-charts`. The changes reach `main` when `m5-charts-tables` lands.

### Log

- 2027-01-01 created.
- 2027-01-01 cancelled: the spec asks for this and the app does the same.
