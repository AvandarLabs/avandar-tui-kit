---
id: ATK-51
title: "avandar-tui-pty: A height shrink does not move a saved cursor"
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

# ATK-51: A height shrink does not move a saved cursor

## Description

Found while reviewing slice `m7-pty-encoding`. In `Emulator::resize` and `keep_cursor_row` (`crates/avandar-tui-pty/src/screen/emulator.rs`), when rows scroll off the top because the pane got lower, a cursor saved with `ESC 7` stays at its old row, so `ESC 8` returns below the text it belonged to. Reproduction: in 10x6, print `r0` to `r5` with `ESC 7` after `r2`, shrink to 10x5, `ESC 8`, `X` gives `r3X`, expected `r2X`.

## Acceptance criteria

- [ ] A test of the reproduction above fails first.
- [ ] The saved cursor moves up with its rows, clamped to the top.

## Notes

### Pointers (as of 2027-01-01)

- The paths above reach `main` when `m7-pty-encoding` lands.

### Log

- 2027-01-01 created.
- 2027-01-01 kept only the saved cursor; the scroll region behaves as the library does.
