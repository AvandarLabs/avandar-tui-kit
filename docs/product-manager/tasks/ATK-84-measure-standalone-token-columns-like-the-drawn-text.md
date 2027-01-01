---
id: ATK-84
title: "Measure standalone token columns like the drawn text"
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

# ATK-84: Measure standalone token columns like the drawn text

## Description

Found while building slice `m9a-document-open` (head 8240dac). No app uses these APIs yet. Paths below are relative to `crates/avandar-tui-document/`.

src/target/token.rs 27-34 (token_at); compare avandar-tui-widgets src/style/portable/rewrite.rs 39-78. For "👍\u{200B}🏻 src/a.rs" the whole line draws as "👍 src/a.rs", but token_at at columns 2, 3 and 11 gives the emoji, the emoji and "src/a.rs"; expected None, "src/a.rs", None. A flag with a separated modifier also fails. Joined families, plain flags and CJK are right. Who: a caller mapping a terminal column to a token. Remedy considered: reuse the settled source-to-cell mapping or measure whole whitespace-delimited runs, keeping the one-cell tab rule and columns beyond 65535. Check: assertions at every boundary of those probes.

## Acceptance criteria

- [ ] A test that fails on the behavior above passes after the fix, covering the check described.

## Notes

### Pointers (as of 2027-01-01)

- The source files and lines are named above.

### Log

- 2027-01-01 created.
- 2027-01-01 do it before the first app that calls `token_at` (none planned). Gates no slice.
