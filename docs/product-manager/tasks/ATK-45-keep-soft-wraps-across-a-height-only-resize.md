---
id: ATK-45
title: "avandar-tui-pty: A height-only resize loses soft wraps"
status: backlog
priority: medium
assignee: jpsyx
labels: [bug]
estimate: 3
project: PROJ-1
milestone: MS-7
cycle:
parent:
github:
blocked_by: []
created: 2027-01-01
updated: 2027-01-01
---

# ATK-45: A height-only resize loses soft wraps

## Description

Found while reviewing slice `m7-pty-encoding`. Paths are under `crates/avandar-tui-pty/src/`.

Where: screen/emulator.rs Emulator::resize; screen/view.rs ScreenView::is_row_wrapped. Cause: vt100 0.16.2 grid.rs:77-99 clamps a pending cursor and calls Row::resize at unchanged width; row.rs:73-76 clears the wrap bit.

Reproduction: feed `ab` + U+4E2D into 4x4, grow to 4x5, feed `e`: actual "ab e", expected "ab<U+4E2D>\ne". With `abcd` the result is `abce`. A wrapped emoji cluster (`ab` thumb skin-tone x) loses its wrap flag and find_clusters returns nothing. Both grids.

## Acceptance criteria

- [ ] Retained rows keep wrap flags and the pending end-of-line position on growth and on a shrink that cuts only blank rows.
- [ ] Checked on both grids, shown and hidden, on growth and on a shrink that cuts only blank rows, for a full narrow row, a wide character that did not fit and the wrapped emoji cluster. A change of width still drops the flags.

## Notes

### Pointers (as of 2027-01-01)

- The paths in the description reach `main` when `m7-pty-encoding` lands.

### Log

- 2027-01-01 created.
- 2027-01-01 placed in slice `m7-pty-render`, before its Task 1; check tightened.
