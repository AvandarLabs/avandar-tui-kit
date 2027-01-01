---
id: ATK-61
title: "avandar-tui-charts: half-cell ties can place a mark one cell early"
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

# ATK-61: half-cell ties can place a mark one cell early

## Description

Found while reviewing slice `m5-charts-tables`. Half-cell ties can place a stroke, mark or label one cell early.

## Acceptance criteria

- [ ] Ties land in the cell the spec names, with a test.

## Notes

### Pointers (as of 2027-01-01)

- `crates/avandar-tui-charts`. The changes reach `main` when `m5-charts-tables` lands.

### Log

- 2027-01-01 created.
- 2027-01-01 cancelled: both cells are equally close at an exact tie, and everything shares one function.
