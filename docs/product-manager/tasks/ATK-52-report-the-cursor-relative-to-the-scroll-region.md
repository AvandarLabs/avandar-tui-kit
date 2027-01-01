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

Found while reviewing slice `m7-pty-encoding`. In `Emulator::apply` (`crates/avandar-tui-pty/src/screen/emulator.rs`), with origin mode on (`CSI ? 6 h`) the position reply counts rows from the top of the screen. With a scroll region of rows 3 to 8 (`CSI 3;8 r`) and a move to row 2 column 4 (`CSI 2;4 H`), `CSI 6 n` answers row 4 column 4, where xterm and iTerm2 answer row 2 column 4. xterm.js 6.0.0 and tmux 3.8a answer as the pane does today; the pane should follow xterm, because that is the name it gives the child. `queries.rs` formats the position it is given and is right, and `Emulator::cursor` stays absolute, because app text, resizing and a new child use it.

## Acceptance criteria

- [ ] The reply is relative to the scroll region when origin mode is on, and absolute when it is off.
- [ ] Asking changes nothing: not the cursor, the region, the mode or a cursor waiting after a full last column (a probe that moves the cursor and back turns `abcd` then `e` in 4 columns into `abce`).
- [ ] The reported row is never below 1: `CSI 1 d` ignores origin mode in the library and puts the cursor above the region.
- [ ] The mode is the current screen's own, also after `ESC 8` and after a switch to the alternate screen and back.

## Notes

### Pointers (as of 2027-01-01)

- The paths above reach `main` when `m7-pty-encoding` lands.

### Log

- 2027-01-01 created.
- 2027-01-01 stays a tracker task; corrected the place, the terminal comparison and the checks.
