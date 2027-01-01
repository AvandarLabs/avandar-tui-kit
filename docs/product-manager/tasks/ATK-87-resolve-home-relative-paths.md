---
id: ATK-87
title: "Resolve a path that starts with ~/ from the home directory"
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

# ATK-87: Resolve a path that starts with ~/ from the home directory

## Description

Found while building slice `m9a-document-open` (head 528fcd4d02d97531007e69e1349610cd98a1144a). No app uses these APIs yet. Paths below are relative to `crates/avandar-tui-document/`.

src/target/mod.rs (Target::from_token, resolved_against). `~/notes.md` resolved against a directory gives `<directory>/~/notes.md`, not the reader's file. A reader hits this when opening a home-relative path printed in a text. Expected: the home directory is used, or the path is refused, and it is never joined to the app directory. Remedy to weigh: the app supplies the home directory; the crate reads no environment. Check: a table with `~/a`, `~user/a`, a literal directory named `~`, and an ordinary relative path.

Due before slice `m9a-dif-documents`.

## Acceptance criteria

- [ ] A test that fails on the behavior above passes after the fix, covering the check described.

## Notes

### Pointers (as of 2027-01-01)

- `src/target/mod.rs` builds and resolves targets; add the case table beside its tests.

### Log

- 2027-01-01 created.
