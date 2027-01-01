---
id: ATK-48
title: "avandar-tui-pty: Converting a replacement cell drops the combining marks after it"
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

# ATK-48: Converting a replacement cell drops the combining marks after it

## Description

Found while reviewing slice `m7-pty-encoding`. Paths are under `crates/avandar-tui-pty/src/`.

Where: screen/view.rs:13-21 and 50-64, visible_text and ScreenView::cell.

Reproduction: feed "a<U+FFFD><U+0301>b" into 8x3: live_text is "a<U+FFFD>b". Same for U+FDD0, U+17D8 and byte 0xff followed by the accent. Control "a e<U+0301> b" keeps it.

## Acceptance criteria

- [ ] The suffix stays on the same cell in cell and live_text at every byte split, column positions unchanged, filler rule unchanged.

## Notes

### Pointers (as of 2027-01-01)

- The paths in the description reach `main` when `m7-pty-encoding` lands.

### Log

- 2027-01-01 created.
- 2027-01-01 for triage: `PaneCell::text` is a public `&str` into the emulator's cell, so the repair probably needs another type; cheapest before the first release.
