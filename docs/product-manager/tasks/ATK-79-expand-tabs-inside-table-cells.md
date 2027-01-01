---
id: ATK-79
title: "Expand tabs inside table cells"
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

# ATK-79: Expand tabs inside table cells

## Description

A tab inside a Markdown cell gets one space. Found while building slice `m9a-document-view` (head 931683d). The `avandar-tui-document` crate is unpublished and no app uses it yet; fix before publication and app adoption. Paths below are relative to `crates/avandar-tui-document/`.

`src/markdown/table_builder.rs:67-73`, `TableBuilder::build`, `src/markdown/table.rs:237-259,285-294`, `TableRowLayout::{push_cell,lay_out_stack}` and `src/document/line_map.rs:69-94`, `PreparedLine::{push_copied,push_with_tabs}`. Spec 313-319, 372 and 694.

`"|cc|\n|-|\n|a\tb|"` at width 20 produced `"│ a b │"`. Column 3 mapped to byte `1..2` and column 4 already to `2..3`. `"| a | b |\n|-|-|\n|a\tb|c|"` at width 8 produced `"a: a b"` in the stack. Readers and hit tests both lose two spaces. The logical source still contains the tab.

Use the same four-cell tab expansion and byte map as normal text for measuring and drawing actual cell content. Exclude synthetic labels, borders and intercell separators. Assert `"│ a   b │"` and `"a: a   b"` for those fixtures with every tab space mapping to `1..2`. Include `&#9;` as well as a literal tab. `tests/markdown_tables/main.rs:188-195` only checks equal grid widths.

## Acceptance criteria

- [ ] A test that fails on the behavior above passes after the fix.

## Notes

### Pointers (as of 2027-01-01)

- The source files and lines are named above. Later work on the same code is slice `m9a-document-open`.

### Log

- 2027-01-01 created.
