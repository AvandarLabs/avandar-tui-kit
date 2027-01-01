---
id: ATK-81
title: "Keep WordBack moving left from a cursor stranded on a blank table row"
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

# ATK-81: Keep WordBack moving left from a cursor stranded on a blank table row

## Description

Found while building slice `m9a-document-view` (head b5d5485). A reader whose cursor is on the last table row, which `replace_document` then blanks, sees the cursor drawn at the start of the last row with text, and `WordBack(1)` jumps right on screen. Nothing is lost.

Reproduced at 30x20: table `| a b c | x |`, `|-|-|`, `| d e f | y |`, `| zz | q |`; `WordForward` to the end, replace the last row with `|  |  |`; position (2,1) cell (3,2), `WordBack` gives (1,6) cell (3,10).

Caution: starting `WordBack` from the shown place moves forward when a document starts with a stacked header.

## Acceptance criteria

- [ ] The sequence above ends with a drawn column no greater than 2, in the same row or an earlier one.

## Notes

### Pointers (as of 2027-01-01)

- `crates/avandar-tui-document/src/document/motion/cursor.rs`, `CursorSpace::land_on_earlier_word`. Related word motion fix: commit b87df05. Slice `m9a-document-open` touches the same crate.

### Log

- 2027-01-01 created.
