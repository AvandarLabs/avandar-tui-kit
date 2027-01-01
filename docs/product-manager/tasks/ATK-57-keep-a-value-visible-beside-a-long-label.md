---
id: ATK-57
title: "avandar-tui-charts: one long label leaves a browsed table with labels only"
status: backlog
priority: medium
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

# ATK-57: one long label leaves a browsed table with labels only

## Description

Found while reviewing slice `m5-charts-tables`. One long label leaves a browsed table showing labels only, so no value or selection is visible on a narrow panel.

## Acceptance criteria

- [ ] A narrow panel shows at least one value and the selection.

## Notes

### Pointers (as of 2027-01-01)

- `crates/avandar-tui-charts`. The changes reach `main` when `m5-charts-tables` lands.

### Log

- 2027-01-01 created.
- 2027-01-01 `docs/charts.md` and the spec disagree, and the repair must pick one. Due before the first app that labels rows with free text.
