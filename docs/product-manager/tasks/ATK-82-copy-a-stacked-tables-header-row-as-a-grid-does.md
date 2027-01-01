---
id: ATK-82
title: "Copy a stacked table's header row as a grid's does"
status: backlog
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

# ATK-82: Copy a stacked table's header row as a grid's does

## Description

Found while building slice `m9a-document-view` (head 32a9193). A reader who selects a whole table in a narrow view does not get the header row, because stacked `Header:` labels stand for no text; in a wider grid the header row is copied. Nothing is lost from the source. The test `a_stacked_table_copies_its_cells_and_no_label` in `tests/copying.rs` pins the current behavior.

The expected behavior is still to be settled: the document spec says a stacked label copies nothing, while the roadmap spec says a copy is the same at any width. Decide it before slice `m9a-dif-documents`.

## Acceptance criteria

- [ ] Selecting a whole table copies the same text in both layouts.

## Notes

### Pointers (as of 2027-01-01)

- `crates/avandar-tui-document/src/markdown/table.rs` (stacked layout) and `src/surface.rs`. Related: ATK-77, the same copy path.

### Log

- 2027-01-01 created.
- 2027-01-01 placed in slice `m9a-document-open` with ATK-77, to be settled before `m9a-dif-documents`.
