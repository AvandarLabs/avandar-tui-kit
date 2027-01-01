---
id: ATK-70
title: "avandar-tui-charts: a plot axis ending at 0.1 can repeat a label"
status: backlog
priority: low
assignee: jpsyx
labels: [bug]
estimate: 1
project: PROJ-1
milestone:
cycle:
parent:
github:
blocked_by: []
created: 2027-01-01
updated: 2027-01-01
---

# ATK-70: a plot axis ending at 0.1 can repeat a label

## Description

Found while reviewing slice `m5-charts-tables`. A line plot whose axis ends at 0.1, for example when all totals are 0, can label both the top and middle rows 0.1. The first app does the same today. Decide after Huckleberry adopts the plot.

## Acceptance criteria

- [ ] The top and middle rows of such an axis never carry the same label.

## Notes

### Pointers (as of 2027-01-01)

- `crates/avandar-tui-charts` and `docs/specs/avandar-tui-charts.md`. The changes reach `main` when `m5-charts-tables` lands.

### Log

- 2027-01-01 created.
