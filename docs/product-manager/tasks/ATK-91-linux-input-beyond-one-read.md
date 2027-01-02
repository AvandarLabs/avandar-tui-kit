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
- [ ] Every read and discard returns within its wait when only part of an event has arrived, completes that event once when the rest arrives, and reports lost input without spinning.
- [x] Zero-wait polls see a fresh key and buffered input, directly and through the reader, and empty polls return promptly.
- [ ] 4,079 bytes arrive complete and in order with paste joining off, and as one paste with it on.
- [ ] Discarding with a quit key beyond byte 1,024 visits it and what follows, leaves nothing queued and keeps a key sent afterwards.
- [ ] The full Linux lab sample and the paste, discard, resize and exit checks pass in plain xterm.js and in stock and full tmux 3.3a.

## Notes

### Pointers (as of 2027-01-01)

- The input reader and event source in `crates/avandar-tui-term`, and `docs/term.md`.

### Log

- 2027-01-01 created.
- 2027-01-01 repaired in the toolkit reader. Passed locally in the Linux floor container: the PTY tests and the `term_lab` scenarios in plain xterm.js and in stock and full tmux 3.3a. Not yet run in CI. `term_lab` has no resize scenario, so resize is covered by a PTY test.
- 2027-01-01 the wake is withheld from landing. `tests/linux_incomplete_input.rs` withholds the rest of an event until the call returns. With the wake 21 of its 25 cases fail, and without it 11: partial events on a fresh read and hangups, which crossterm 0.29 has on its own. An empty hung-up terminal spins. The rest block.
- 2027-01-01 no repair found at the reader boundary. Queued bytes can be counted but not looked at, and crossterm reads a blocking descriptor until an event is complete.
- 2027-01-01 no release after 0.29.0, and crossterm's main branch keeps the same loop. Open and unmerged there: pull request 1225 (one read per wakeup) and 1067 (end of input is an error). `use-dev-tty` fails 22 of the 25 cases.
- 2027-01-01 throwaway trials on copies of crossterm, not adopted. The read loop of pull request 1225 under the toolkit's wake passed all 25 cases and the 16 queued-input tests. A loop that reads only what is ready, without the wake, passed all 25 and 15 of 16: it reads queued input from the background, where the read fails. Either one changes the dependency, which needs a ruling. Labs, macOS and Windows were not run with them.
- 2027-01-01 `term_lab` has a resize scenario now. It passed on Linux in plain xterm.js and in stock and full tmux 3.3a.
- 2027-01-01 a resize can be lost: when a key and `SIGWINCH` reach crossterm 0.29 in the same wait, it returns the key and drops the resize readiness, so `InputReader` never delivers that `Resize`. The PTY test covers only a resize between two reads.
- 2027-01-01 criteria 4 and 5 (4,079 bytes complete, discard past byte 1,024) were shown only with the withheld wake. They are unticked and must be proven again by the eventual fix.
