---
id: ATK-52
title: "avandar-tui-pty: The cursor position reply ignores origin mode"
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

# ATK-52: The cursor position reply ignores origin mode

## Description

Found while reviewing slice `m7-pty-encoding`. In `crates/avandar-tui-pty/src/screen/emulator.rs` and `queries.rs`, with origin mode on (`CSI ? 6 h`) the position reply counts rows from the top of the screen. With a scroll region of rows 3 to 8 (`CSI 3;8 r`) and a move to row 2 column 4 (`CSI 2;4 H`), `CSI 6 n` answers row 4 column 4, where xterm answers row 2 column 4.

## Acceptance criteria

- [ ] The reply is relative to the scroll region when origin mode is on, and absolute when it is off.

## Notes

### Pointers (as of 2027-01-01)

- The paths above reach `main` when `m7-pty-encoding` lands.

### Log

- 2027-01-01 created.
