---
id: ATK-78
title: "Measure long table cells beyond 65535 columns"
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

# ATK-78: Measure long table cells beyond 65535 columns

## Description

Long cells break natural alignment and truncate too early. Found while building slice `m9a-document-view` (head 931683d). The `avandar-tui-document` crate is unpublished and no app uses it yet; fix before publication and app adoption. Paths below are relative to `crates/avandar-tui-document/`.

`src/markdown/table_builder.rs:67-73,84-93`, `TableBuilder::{build,widest_cells}` and `src/markdown/table.rs:43,86-88,145-165,197-226,231-265`, `Table::natural_widths` and `TableRowLayout::{lay_out_grid,lay_out_cells,cell_cells,push_cell}`. Spec 811-815.

For `format!("| h |\n|-|\n|a {}|", "b".repeat(65536))`, `Document::to_lines(WidthLimit::Natural, ...)` produced cell widths `[65539,65539,65539,65542,65539]`. The body extends past the border. With `WidthLimit::Cells(20)` the body was `"│ a…               │"`. The expected content from `truncate_to_width(text, 16)` is `"a bbbbbbbbbbbbb…"`. These are ordinary ASCII graphemes.

Natural width saturates at `u16::MAX` while the complete text is emitted. The bounded path takes only the first wrapped row at that same artificial limit, which can end at the first space. Keep natural widths and padding in `usize`. For bounded cells, map the fitting prefix of the unwrapped portable text and give the ellipsis the rest. Check equal natural widths of 65,542, the bounded prefix and exact source recovery from the cut.

## Acceptance criteria

- [ ] A test that fails on the behavior above passes after the fix.

## Notes

### Pointers (as of 2027-01-01)

- The source files and lines are named above. Later work on the same code is slice `m9a-document-open`.

### Log

- 2027-01-01 created.
