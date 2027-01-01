---
id: ATK-62
title: "avandar-tui-charts: smooth_curve returns NaN for extreme finite inputs"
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

# ATK-62: smooth_curve returns NaN for extreme finite inputs

## Description

Found while reviewing slice `m5-charts-tables`. `smooth_curve` returns NaN, losing samples, for extreme finite inputs.

## Acceptance criteria

- [ ] Finite inputs give finite samples.

## Notes

### Pointers (as of 2027-01-01)

- `crates/avandar-tui-charts`. The changes reach `main` when `m5-charts-tables` lands.

### Log

- 2027-01-01 created.
- 2027-01-01 cancelled: it needs slopes no measured quantity reaches; the plot draws a gap and does not panic.
