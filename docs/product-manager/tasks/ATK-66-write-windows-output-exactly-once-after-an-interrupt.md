---
id: ATK-66
title: "avandar-tui-term: Windows output can repeat or lose bytes after an interrupted write"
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

# ATK-66: avandar-tui-term: Windows output can repeat or lose bytes after an interrupted write

## Description

Found while reviewing slice `m3-term-guard`. In `crates/avandar-tui-term/src/screen/whole_text.rs` and `screen/windows.rs`, with injected sink errors, `write_all` of 4097 ASCII bytes returned `Ok` and sent 8193, and a two-byte character split across writes failed as `InvalidData` after one interruption.

## Acceptance criteria

- [ ] Progress is reported once per accepted chunk, an incomplete character is kept on failure, and flush errors stay separate.
- [ ] Under those injections exactly 4097 bytes and one complete character are sent.

## Notes

### Pointers (as of 2027-01-01)

- The paths above reach `main` when `m3-term-guard` lands.

### Log

- 2027-01-01 created.
