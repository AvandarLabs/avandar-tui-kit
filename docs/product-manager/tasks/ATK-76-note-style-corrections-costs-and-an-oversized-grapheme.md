---
id: ATK-76
title: "avandar-tui-widgets: wrapping and cutting cost more, and a very wide grapheme merges into its neighbor"
status: backlog
priority: low
assignee: jpsyx
labels: [tech-debt]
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

# ATK-76: avandar-tui-widgets: wrapping and cutting cost more, and a very wide grapheme merges into its neighbor

## Description

Found in the merge check of slice `m4-style-corrections`. `wrap_line` and `truncate_line` take about 1.5 to 3 times as long as before on ordinary styled lines (microseconds per line). A kept grapheme of exactly 65,536 cells is added to the cell before it when a `Line` is drawn directly, which `main` already did for other lengths past the limit.

## Acceptance criteria

- [ ] Each point is fixed or recorded as accepted.

## Notes

### Pointers (as of 2027-01-01)

- `crates/avandar-tui-widgets`.

### Log

- 2027-01-01 created.
