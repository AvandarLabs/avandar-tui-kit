---
id: ATK-91
title: "Deliver all waiting input on Linux when it exceeds one read"
status: in-progress
priority: high
assignee: jpsyx
labels: [bug]
estimate: 5
project: PROJ-1
milestone: MS-3
cycle:
parent:
github:
blocked_by: []
created: 2027-01-01
updated: 2027-01-01
---

# ATK-91: Deliver all waiting input on Linux when it exceeds one read

## Description

Found while building slice `m3-term-input`. On Linux, crossterm 0.29 reads 1,024 bytes per wakeup, so when more input is already waiting, the rest arrives only after new input. Measured on a Linux PTY, not yet in CI. A paste that arrives as keys is cut, and discarding pending input can leave input behind, including a quit key. Bracketed pastes are unaffected. The `use-dev-tty` feature of the same version is not a drop-in repair: a zero-wait poll skips a ready key.

Due before Task 14 of `m3-term-input`, its landing and the labs handoff. Input rules I2 and I3 stay intact.

## Acceptance criteria

- [ ] A test on a real raw Linux PTY in CI reproduces the stall with input already queued and no later wakeup, and passes after the repair.
- [x] Zero-wait polls see a fresh key and buffered input, directly and through the reader, and empty polls return promptly.
- [x] 4,079 bytes arrive complete and in order with paste joining off, and as one paste with it on.
- [x] Discarding with a quit key beyond byte 1,024 visits it and what follows, leaves nothing queued and keeps a key sent afterwards.
- [ ] The full Linux lab sample and the paste, discard, resize and exit checks pass in plain xterm.js and in stock and full tmux 3.3a.

## Notes

### Pointers (as of 2027-01-01)

- The input reader and event source in `crates/avandar-tui-term`, and `docs/term.md`.

### Log

- 2027-01-01 created.
- 2027-01-01 repaired in the toolkit reader. Passed locally in the Linux floor container: the PTY tests and the `term_lab` scenarios in plain xterm.js and in stock and full tmux 3.3a. Not yet run in CI. `term_lab` has no resize scenario, so resize is covered by a PTY test.
