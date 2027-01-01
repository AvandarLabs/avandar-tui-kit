---
id: ATK-44
title: "avandar-tui-pty: Curses line drawing arrives as letters in a pane"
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

# ATK-44: Curses line drawing arrives as letters in a pane

## Description

Found while reviewing slice `m7-pty-encoding`. Paths are under `crates/avandar-tui-pty/src/`.

Where: env/defaults.rs:41 sets the name; screen/scanner.rs:172-173 passes ESC ( 0 on and vt100 ignores it. docs/pty.md limits table does not say so.

Actual: `ESC ( 0 lqqk ESC ( B` shows `lqqk`; expected box characters. Same cause: CSI Z does not move the cursor, CSI ? 7 l still wraps, CSI 3 J keeps the history.

Who: anyone running a curses program with borders in a pane. Due before m7-pty-render makes the crate publishable.

Remedy: first one docs row per dropped sequence; then translate the 31 line-drawing characters in the scanner while ESC ( 0 is on (own state, tested table).

`CSI Ps b` (repeat the last character) is dropped too, and that loses text: with the current ncurses `xterm-256color` description and the `C` locale, sixteen `a` arrive as one and a border of 28 as `lqk`.

## Acceptance criteria

- [ ] `ESC ( 0 lqqk ESC ( B` gives the box characters, also when cut at every byte; a new child starts without it.
- [ ] `CSI Ps b` repeats the last printed character in its current style, also while `ESC ( 0` is on and when cut at every byte.
- [ ] Its count is cut to what the screen can hold, so a count of 65535 takes no noticeable time.
- [ ] `CSI Z`, `CSI ? 7 l` and `CSI 3 J` have rows in the limits table of `docs/pty.md`; implementing them can wait.

## Notes

### Pointers (as of 2027-01-01)

- The paths in the description reach `main` when `m7-pty-encoding` lands.

### Log

- 2027-01-01 created.
- 2027-01-01 placed in slice `m7-pty-render`, before its Task 5; added `CSI Ps b`.
