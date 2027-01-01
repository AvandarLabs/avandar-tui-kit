---
id: ATK-59
title: "avandar-tui-charts: a table frame measures every row three times"
status: backlog
priority: low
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

# ATK-59: a table frame measures every row three times

## Description

Found while reviewing slice `m5-charts-tables`. A table frame measures every row three times, about 35 to 50 ms at 100,000 rows.

## Acceptance criteria

- [ ] A frame measures each row at most once, or the cost is recorded as accepted.

## Notes

### Pointers (as of 2027-01-01)

- `crates/avandar-tui-charts`. The changes reach `main` when `m5-charts-tables` lands.

### Log

- 2027-01-01 created.
- 2027-01-01 correction: only row labels are measured for every row; 1.3 ms at 3650 rows, 36 to 44 ms at 100000.
