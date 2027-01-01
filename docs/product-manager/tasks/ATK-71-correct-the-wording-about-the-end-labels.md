---
id: ATK-71
title: "avandar-tui-charts: the tick rows text says both end labels are always on the first row"
status: backlog
priority: low
assignee: jpsyx
labels: [tech-debt, docs]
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

# ATK-71: the tick rows text says both end labels are always on the first row

## Description

Found while reviewing slice `m5-charts-tables`. The spec's tick rows text and the `build_tick_rows` comment say both end labels are always on the first row, but when the two would collide the last one goes to a later row.

## Acceptance criteria

- [ ] The spec text and the comment describe the collision case.

## Notes

### Pointers (as of 2027-01-01)

- `crates/avandar-tui-charts` and `docs/specs/avandar-tui-charts.md`. The changes reach `main` when `m5-charts-tables` lands.

### Log

- 2027-01-01 created.
- 2027-01-01 do it before `roadmap-acceptance` archives the spec.
