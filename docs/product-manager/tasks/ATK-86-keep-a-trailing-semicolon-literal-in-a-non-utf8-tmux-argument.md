---
id: ATK-86
title: "Keep a trailing semicolon literal in a non-UTF-8 tmux argument"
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

# ATK-86: Keep a trailing semicolon literal in a non-UTF-8 tmux argument

## Description

Found while building slice `m9a-document-open` (head 8240dac). No app uses these APIs yet. Paths below are relative to `crates/avandar-tui-document/`.

src/open/command_line.rs 49-54 and 112-120 (CommandLine::from_tmux_window, escape_final_semicolon). The escape goes through to_str(), so an argument that is not UTF-8 and ends in ';' stays unescaped and tmux reads the ';' as its command separator. Text read from a document is always UTF-8, so this needs a native path or editor argument from the app. Expected: escape the final ASCII byte on the platform string without a UTF-8 conversion, with the platform code isolated. Check: ordinary, embedded, final, backslash-final and non-UTF-8 suffixes, and the received bytes in the private tmux fixture. Land before app adoption.

## Acceptance criteria

- [ ] A test that fails on the behavior above passes after the fix, covering the check described.

## Notes

### Pointers (as of 2027-01-01)

- The source files and lines are named above.

### Log

- 2027-01-01 created.
