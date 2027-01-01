---
id: ATK-43
title: "avandar-tui-charts: joined labels can make a later label start left of its slot"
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
blocked_by: [ATK-37]
created: 2027-01-01
updated: 2027-01-01
---

# ATK-43: avandar-tui-charts: joined labels can make a later label start left of its slot

## Description

Found while reviewing slice `m5-charts-series`. On screens, neighboring column or ruler labels can join into a smaller cluster (a thumbs up and a lone skin tone, for example), so a later label starts left of its slot. Best done after the style corrections.

## Acceptance criteria

- [ ] Each label starts at its own slot.
- [ ] The row stays portable.
- [ ] Natural output is unchanged.

## Notes

### Pointers (as of 2027-01-01)

- Column and ruler label drawing in `crates/avandar-tui-charts/src`. The files reach `main` when `m5-charts-series` lands.

### Log

- 2027-01-01 created.
