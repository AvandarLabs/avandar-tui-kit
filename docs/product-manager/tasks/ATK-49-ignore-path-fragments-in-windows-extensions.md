---
id: ATK-49
title: "avandar-tui-pty: A path fragment counts as a usable Windows program extension"
status: backlog
priority: low
assignee: jpsyx
labels: [bug]
estimate: 1
project: PROJ-1
milestone:
cycle:
parent:
github:
blocked_by: []
created: 2027-01-01
updated: 2027-01-01
---

# ATK-49: A path fragment counts as a usable Windows program extension

## Description

Found while reviewing slice `m7-pty-encoding`. Paths are under `crates/avandar-tui-pty/src/`.

Where: lookup/windows_programs.rs:12-28 split_path_extensions; lookup.rs:54-63.

Reproduction: PATHEXT ".\invalid" or "./invalid" yields that entry instead of the default four, so find("tool") misses tool.EXE.

## Acceptance criteria

- [ ] Entries with a path separator are discarded before the fallback; ".CMD;./invalid;.EXE" gives .CMD and .EXE; ".PY" still works.

## Notes

### Pointers (as of 2027-01-01)

- The paths in the description reach `main` when `m7-pty-encoding` lands.

### Log

- 2027-01-01 created.
