---
id: ATK-17
title: Keep dif mouse input local while reading history
status: backlog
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
updated: 2026-12-30
---

# ATK-17: Keep dif mouse input local while reading history

## Description

An agent can request mouse events on its main screen. If a reviewer scrolls
back, a click on history reports the corresponding live row to the agent.
The wheel can also go to the agent while the displayed history stays put.

## Acceptance criteria

- [ ] Establish and document who owns the pointer while the agent pane
      shows history. Cover main-screen reporting and alternate-screen input.
- [ ] Scroll back 20 rows, then click on history. No click should reach an
      unrelated live row. Wheel down to return to live output.
- [ ] Check that the agent receives mouse events at the live edge, that a
      drag keeps its original target and that modifier overrides still work.

## Notes

### Pointers (as of 2026-12-30)

- Related to ATK-1. In `AvandarLabs/avandar`, see
  `apps/difit-wrapper/src/tui/app/select/surfaces.rs` and
  `apps/difit-wrapper/src/tui/app/select.rs`.
- Compare suppressing the surface's mouse request above offset zero with
  changing the toolkit routing table in `docs/archive/ratatui-mouse.md`.
  The former kept wheel input local in a main-screen reproduction.

### Log

- 2026-12-30 recorded during the ATK-1 adoption review.
