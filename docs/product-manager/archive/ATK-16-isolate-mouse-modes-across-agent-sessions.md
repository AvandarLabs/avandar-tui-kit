---
id: ATK-16
title: Isolate mouse modes across dif agent sessions
status: done
priority: medium
assignee: jpsyx
labels: [bug, terminal, adoption]
estimate:
project: PROJ-1
milestone:
cycle:
parent:
github:
blocked_by: []
created: 2026-12-30
updated: 2026-12-31
---

# ATK-16: Isolate mouse modes across dif agent sessions

## Description

When a mouse-aware agent exits without resetting its terminal, the next
session can inherit mouse reporting and alternate-screen mode. A drag that
should copy text can then send terminal escape sequences to the new agent.

## Acceptance criteria

- [ ] Cover both Ctrl+N and the review prompt restart. Have the first process
      enable 1049, 1000 and 1006, then exit without disabling them.
- [ ] In the replacement process, dragging over `file.rs:12` copies that text
      locally and sends no bytes until that process requests mouse input.
- [ ] Prove that delayed output from the old process cannot restore its
      modes after reset. Check that the new process can opt in normally.

## Notes

### Pointers (as of 2026-12-30)

- Related to ATK-1. In `AvandarLabs/avandar`, start at
  `apps/difit-wrapper/src/tui/app/review_surface.rs` and
  `apps/difit-wrapper/src/tui/start_review/control.rs`.
- The parser in `apps/difit-wrapper/src/pty_pane.rs` outlives its child.
  A mode reset alone addresses the immediate reproduction. Compare waiting
  for the old reader to finish with giving each process a fresh parser.

### Log

- 2026-12-30 recorded during the ATK-1 adoption review.
- 2026-12-30 [AvandarLabs/avandar#420](https://github.com/AvandarLabs/avandar/pull/420)
  includes the repair. On Ctrl+N and prompt restart a held button sent its
  release to the replacement even when tracking was off. Both paths now
  clear that gesture. Each child has an independent parser and receives
  the old main screen and history with default input modes. Real PTY tests
  passed on macOS and Linux. A separate probe preserved history across
  360 combinations of terminal modes with no leaked settings.
- 2026-12-31 closed. [AvandarLabs/avandar#420](https://github.com/AvandarLabs/avandar/pull/420)
  merged into `develop` as
  [8a25af00](https://github.com/AvandarLabs/avandar/commit/8a25af00cb8f5905196c85d9bda7c87e141d0035).
