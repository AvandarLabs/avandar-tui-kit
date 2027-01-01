---
id: ATK-56
title: "avandar-tui-charts: a dashed line can hide a whole series"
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

# ATK-56: a dashed line can hide a whole series

## Description

Found while reviewing slice `m5-charts-tables`. The dash mask in the spec can hide a whole series, or a diagonal with one row per column. The app's piped output depends on the mask. Decide after Huckleberry adopts the plot.

## Acceptance criteria

- [ ] No series or diagonal is invisible because of the dash pattern, and the spec says how.

## Notes

### Pointers (as of 2027-01-01)

- `crates/avandar-tui-charts`. The changes reach `main` when `m5-charts-tables` lands.

### Log

- 2027-01-01 created.
- 2027-01-01 lands after `m5-huckleberry-plots`, preferably with ATK-56 or ATK-63, because it can change piped output the app compares byte for byte. Name the change in the plan of the app slice that next moves its pin and in the roadmap's intentional behavior changes. A gap there reads as missing data, so this is the most useful to repair; the `PlotPattern::Dashed` comment is also untrue on a one-row-per-column diagonal.
