---
id: ATK-88
title: "Read the line from grep-style path:12:text tokens"
status: backlog
priority: medium
assignee: jpsyx
labels: [bug]
estimate: 2
project: PROJ-1
milestone: MS-9
cycle:
parent:
github:
blocked_by: []
created: 2027-01-01
updated: 2027-01-01
---

# ATK-88: Read the line from grep-style path:12:text tokens

## Description

Found while building slice `m9a-document-open` (head 528fcd4d02d97531007e69e1349610cd98a1144a). No app uses these APIs yet. Paths below are relative to `crates/avandar-tui-document/`.

src/target/line_reference.rs (split_line_reference, read_line). `src/a.rs:12:use` (`grep -rn` output) is read as one path with no line, so the editor gets a file that does not exist. The spec lists the accepted line forms and keeps unknown suffixes whole, so the fix changes the spec too. Expected: decide the form and pin it with a table, including paths with literal colons, `a.rs:twelve` and Windows drives.

Due before slice `m9a-dif-documents`.

## Acceptance criteria

- [ ] A test that fails on the behavior above passes after the fix, covering the check described.

## Notes

### Pointers (as of 2027-01-01)

- `src/target/line_reference.rs` splits the line suffix; the document opening spec under `docs/` lists the accepted forms.

### Log

- 2027-01-01 created.
