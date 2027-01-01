---
id: ATK-64
title: "avandar-tui-charts: two chart recipes are wrong in narrow panels"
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

# ATK-64: two chart recipes are wrong in narrow panels

## Description

Found while reviewing slice `m5-charts-tables`. The sparkline recipe shows the oldest values in a narrow panel, and the version modal recipe clips without an ellipsis.

## Acceptance criteria

- [ ] The sparkline recipe shows the newest values and the modal recipe ends a cut line with an ellipsis.

## Notes

### Pointers (as of 2027-01-01)

- `crates/avandar-tui-charts`. The changes reach `main` when `m5-charts-tables` lands.

### Log

- 2027-01-01 created.
- 2027-01-01 correction: the version modal recipe also clips at 80 columns. Worth doing before `m2-first-release`, without holding it.
