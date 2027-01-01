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

Found while reviewing slice `m7-pty-encoding`. In `Emulator::resize` and `keep_cursor_row` (`crates/avandar-tui-pty/src/screen/emulator.rs`), when rows scroll off the top because the pane got lower, a cursor saved with `ESC 7` stays at its old row, so `ESC 8` returns below the text it belonged to. A one-row scroll region also becomes the full screen. Not yet reproduced by a test.

## Acceptance criteria

- [ ] A test first saves, shrinks, restores and prints, and shows the fault.
- [ ] The saved cursor moves up with its rows, clamped to the top.
- [ ] A scroll region set by the child stays as narrow as the new height allows.

## Notes

### Pointers (as of 2027-01-01)

- The paths above reach `main` when `m7-pty-encoding` lands.

### Log

- 2027-01-01 created.
