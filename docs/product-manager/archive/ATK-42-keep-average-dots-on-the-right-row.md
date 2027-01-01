---
id: ATK-42
title: "avandar-tui-charts: average dots can be one row too high at an exact row boundary"
status: done
priority: medium
assignee: jpsyx
labels: [bug]
estimate: 3
project: PROJ-1
milestone: MS-5
cycle:
parent:
github:
blocked_by: []
created: 2027-01-01
updated: 2027-01-01
---

# ATK-42: avandar-tui-charts: average dots can be one row too high at an exact row boundary

## Description

Found while reviewing slice `m5-charts-series`. Float rounding can put the `ColumnChart` average dots one row too high when the average falls exactly on a row boundary, for example values 10, 8, 6, 8 with average 8 on 5 plot rows. Taken by slice `m5-charts-tables`; it lands before `m5-huckleberry-plots`.

## Acceptance criteria

- [x] At an exact boundary the dots are on the top row that a bar of the same value fills, for whole, tenth, hundredth and mean-of-seven values.
- [x] Every other average keeps its row, and a test compares with whole-number arithmetic over a range.
- [x] The example shows 10.0 on row 1 and 8.0 on row 2.
- [x] The spec keeps its formula and adds one sentence: float rounding never moves the row.
- [x] The moved dots are listed as an intended change in the spec, the roadmap and the `m5-huckleberry-plots` plan, with a test there.

## Notes

### Pointers (as of 2027-01-01)

- `find_average_row` in `crates/avandar-tui-charts/src/columns/grid.rs`. The files reach `main` when `m5-charts-series` lands.

### Log

- 2027-01-01 created.
- 2027-01-01 done: delivered by slice `m5-charts-tables` (8f29cfb).
