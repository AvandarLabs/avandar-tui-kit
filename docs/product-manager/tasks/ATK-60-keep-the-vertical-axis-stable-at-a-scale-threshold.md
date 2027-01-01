---
id: ATK-60
title: "avandar-tui-charts: rounding at a scale threshold can double the vertical axis"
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

# ATK-60: rounding at a scale threshold can double the vertical axis

## Description

Found while reviewing slice `m5-charts-tables`. Floating-point rounding at a scale threshold can double the vertical axis.

## Acceptance criteria

- [ ] A value at a threshold gives the smaller scale, with a test.

## Notes

### Pointers (as of 2027-01-01)

- `crates/avandar-tui-charts`. The changes reach `main` when `m5-charts-tables` lands.

### Log

- 2027-01-01 created.
- 2027-01-01 it also happens without a cutoff: 0.2 + 4.4 + 0.4 sums just above 5 and the axis ends at 10.
