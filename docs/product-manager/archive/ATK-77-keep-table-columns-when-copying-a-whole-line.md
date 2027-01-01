---
id: ATK-77
title: "Keep table columns when copying a whole line"
status: done
priority: medium
assignee: jpsyx
labels: [bug]
estimate: 3
project: PROJ-1
milestone: MS-9
cycle:
parent:
github:
blocked_by: []
created: 2027-01-01
updated: 2027-01-01
---

# ATK-77: Keep table columns when copying a whole line

## Description

Whole-line copy can move a value into the wrong table column. Found while building slice `m9a-document-view` (head 931683d). The `avandar-tui-document` crate is unpublished and no app uses it yet; fix before publication and app adoption. Paths below are relative to `crates/avandar-tui-document/`.

`src/surface.rs:169-186`, `DocumentSurface::{line_at,text}`, `src/row_window.rs:209-233`, `RowWindow::positions_between` and `src/markdown/table.rs:148-165,275-301`, `TableRowLayout::{lay_out_grid,lay_out_stack}`. Spec 377, 391-399, 696-697 and `crates/ratatui-mouse/src/surface.rs:24-29`.

For each input, select the row containing `xyz` with `let range = surface.line_at(row); surface.text(range)`. The logical line is `"\txyz"` in every case.

| Markdown | Width 14, grid | Width 8, stack |
| --- | --- | --- |
| `"\| a \| b \|\n\|-\|-\|\n\| \|xyz\|\n\|a\|b\|"` | Row 3 gives `"\txyz"` | Row 1 gives `"xyz"` |
| `"\| a \| b \|\n\|-\|-\|\n\|x\|y\|\n\|\|xyz\|"` | Row 4 gives `"xyz"` | Row 4 gives `"\txyz"` |

A border or spacer at the start preserves offset zero. Otherwise the first visible value or the empty label's `next_start` skips the first tab. A user copying an entire row to a tabular destination gets different columns depending on width and row order. Recognize complete logical-line extents when deriving the start offset and retain leading field separators in that case. Test both orders of endpoints and both layouts. Keep partial drags on padding, isolated borders and labels, trailing trimming and genuinely absent cells unchanged. The interaction with partial cell selection warrants a separate task.

## Acceptance criteria

- [x] For a row with an empty first cell, in the first, a middle and the last body row, `text(line_at(row))` is the whole logical line, leading tab included, in the grid and in the stacked layout, with the two end points in either order.
- [x] Partial drags, a lone border, a lone label and trailing trimming behave as before.

## Notes

### Pointers (as of 2027-01-01)

- The source files and lines are named above. Later work on the same code is slice `m9a-document-open`.

### Log

- 2027-01-01 created.
- 2027-01-01 placed in slice `m9a-document-open`, to land before its Task 8 removes `publish = false`. Wider than first reported: at 60 columns too, every grid row with an empty first cell except the first body row loses its tab.
- 2027-01-01 done: landed with slice `m9a-document-open` (e20b671).
