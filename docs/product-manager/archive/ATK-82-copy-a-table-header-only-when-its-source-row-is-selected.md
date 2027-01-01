---
id: ATK-82
title: "Copy a table header only when its source row is selected"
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

# ATK-82: Copy a table header only when its source row is selected

## Description

Found while building slice `m9a-document-view` (head 32a9193). A reader who selects a whole table in a narrow view does not get the header row, because stacked `Header:` labels stand for no text; in a wider grid the header row is copied. Nothing is lost from the source. The test `a_stacked_table_copies_its_cells_and_no_label` in `tests/copying.rs` pins the current behavior.

The same source range copies the same text at any width. With body records, a stacked table has no separate header row.

## Acceptance criteria

- [x] In both directions, a drag across all stacked records copies the body only, matching the same source range in a grid. Crossing the header from earlier text or selecting the whole visible header includes it once. Test one and several records and a header-only table. A triple click copies one logical record through all wraps. A generated label or border selected alone copies nothing. Keep partial selections partial, recover cut values in full when their whole cell is selected and preserve ATK-77's leading tab for an empty first cell in a whole record.

## Notes

### Pointers (as of 2027-01-01)

- `crates/avandar-tui-document/src/markdown/table.rs` (stacked layout) and `src/surface.rs`. Related: ATK-77, the same copy path.

### Log

- 2027-01-01 created.
- 2027-01-01 placed in slice `m9a-document-open` with ATK-77, to be settled before `m9a-dif-documents`.
- 2027-01-01 width rule decided; retitled.
- 2027-01-01 done: landed with slice `m9a-document-open` (e20b671).
