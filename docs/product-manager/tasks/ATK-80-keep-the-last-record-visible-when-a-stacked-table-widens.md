---
id: ATK-80
title: "Keep the last record visible when a stacked table widens"
status: backlog
priority: medium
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

# ATK-80: Keep the last record visible when a stacked table widens

## Description

Widening can replace the last visible record with a border. Found while building slice `m9a-document-view` (head 931683d). The `avandar-tui-document` crate is unpublished and no app uses it yet; fix before publication and app adoption. Paths below are relative to `crates/avandar-tui-document/`.

`src/row_window.rs:246-282`, `RowWindow::{anchor_of,row_of}` and `src/markdown/table.rs:164-165,295-301`, `TableRowLayout::{lay_out_grid,lay_out_stack}`.

I reproduced the implementation report's open minor with `has_cursor = false` and `"|File|Status|\n|-|-|\n|a|b|\n|c| |"`. After `scroll_to_end()` at 8×1 the top was row 5, `"Status: "`. At 18×1 the top was still 5 but showed only the bottom border. The logical record with `c` was at row 4. An empty last label and the bottom border both use the logical end offset.

The `7eff520` correction handles rows sharing an offset within a layout. It was too narrow for a label that disappears across layouts. Distinguish a label anchor from a true terminal border and prefer the same record's body when the stack becomes a grid. Check that row 4 is visible after this resize and that a deliberate border anchor survives a same-layout refresh.

## Acceptance criteria

- [ ] A test that fails on the behavior above passes after the fix.

## Notes

### Pointers (as of 2027-01-01)

- The source files and lines are named above. Later work on the same code is slice `m9a-document-open`.

### Log

- 2027-01-01 created.
