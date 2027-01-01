---
id: ATK-83
title: "Keep a log's layout through a zero-height pass"
status: backlog
priority: medium
assignee: jpsyx
labels: [bug]
estimate: 3
project: PROJ-1
milestone:
cycle:
parent:
github:
blocked_by: []
created: 2027-01-01
updated: 2027-01-01
---

# ATK-83: Keep a log's layout through a zero-height pass

## Description

Found while building slice `m9a-document-open` (head 8240dac). No app uses these APIs yet. Paths below are relative to `crates/avandar-tui-document/`.

src/log/mod.rs 170-214 (LogState::lay_out, hold_shown_row, forget_dropped_lines), src/surface.rs 61-84 and 137-163. With max_lines = 4, push line0..line3, lay out 12x2, push line4, lay out, select row 1 ("line1"), lay out 12x0 then 12x2 with no content change: the same range now copies "line2". With a 5-line cap, evicting the selected line while hidden copies "line3" instead of nothing. A paused log also shifts one row if a line arrives while it has zero height. Who: a host that collapses a pane and restores it; it can copy unrelated text and lose its place. Expected: a height-only collapse keeps the last usable layout privately, shows no rows, and applies eviction and growth against it on return; width, theme, clear and replacement still invalidate. Avoid: dropping the row map at height 0. Check: retained, partly and fully evicted ranges in both directions, wrapped lines, hidden versus visible growth. Land before the first log-surface consumer.

## Acceptance criteria

- [ ] A test that fails on the behavior above passes after the fix, covering the check described.

## Notes

### Pointers (as of 2027-01-01)

- The source files and lines are named above.

### Log

- 2027-01-01 created.
- 2027-01-01 a paused view can move by as many rows as the pane had grown, not only one. Do it before the first app that selects text in a log. Gates no slice.
