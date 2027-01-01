---
id: ATK-46
title: "avandar-tui-pty: The largest pane widths panic in overflow-checked builds"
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

# ATK-46: The largest pane widths panic in overflow-checked builds

## Description

Found while reviewing slice `m7-pty-encoding`. Paths are under `crates/avandar-tui-pty/src/`.

Where: screen/emulator.rs limit_size and Emulator::apply; screen/clusters.rs:99-108 join_cells. The spec says unusual sizes never panic; the random test samples sizes 0 to 11.

Reproduction: 65535x2 feed "\x1b[65529G\t" panics in vt100 grid.rs:669; also a tab after a full row at width 65528 (65527 passes). 65535x2 with `a` thumb skin-tone then find_clusters panics in join_cells.

Remedy: zip the finite cells first; guard the last tab stop, or limit the width to 65527 if the contract allows.

## Acceptance criteria

- [ ] Construction, resize, a tab after a full row and a two-text-cell cluster do not panic at 65527, 65528 and 65535.

## Notes

### Pointers (as of 2027-01-01)

- The paths in the description reach `main` when `m7-pty-encoding` lands.

### Log

- 2027-01-01 created.
