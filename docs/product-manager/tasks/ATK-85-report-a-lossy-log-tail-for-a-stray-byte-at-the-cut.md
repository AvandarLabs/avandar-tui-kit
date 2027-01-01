---
id: ATK-85
title: "Report a lossy log tail for a stray byte at the cut"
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

# ATK-85: Report a lossy log tail for a stray byte at the cut

## Description

Found while building slice `m9a-document-open` (head 8240dac). No app uses these APIs yet. Paths below are relative to `crates/avandar-tui-document/`.

src/log/tail.rs 78-93 and 108-132 (LogTail::from_bytes, read_end, drop_partial_line). With max_bytes = 4, b"A\x80abc" returns "abc", truncated and not lossy, from both the file and byte-slice methods, although the preceding byte is ASCII so 0x80 cannot continue a split character. 0xFF in the same place is reported lossy. Who: a host that relies on is_lossy. Expected: drop continuation bytes only when a character really crosses the cut (look back at most three bytes). Check: b"A\x80abc", the 0xFF case, "éabc", "€abc", and a stray continuation right after a split character. Land before the M13 strict log export consumer.

## Acceptance criteria

- [ ] A test that fails on the behavior above passes after the fix, covering the check described.

## Notes

### Pointers (as of 2027-01-01)

- The source files and lines are named above.

### Log

- 2027-01-01 created.
