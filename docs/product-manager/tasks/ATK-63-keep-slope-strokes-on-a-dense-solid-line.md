---
id: ATK-63
title: "avandar-tui-charts: a solid line with several points per cell loses its slope strokes"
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

# ATK-63: a solid line with several points per cell loses its slope strokes

## Description

Found while reviewing slice `m5-charts-tables`. A `Solid` line with several points per cell loses its slope strokes.

## Acceptance criteria

- [ ] A dense solid line keeps its slope strokes, with a test.

## Notes

### Pointers (as of 2027-01-01)

- `crates/avandar-tui-charts`. The changes reach `main` when `m5-charts-tables` lands.

### Log

- 2027-01-01 created.
